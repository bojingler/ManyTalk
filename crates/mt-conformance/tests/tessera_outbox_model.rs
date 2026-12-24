//! The executable model of TESSERA's outbox lifecycle under §7.8 on `stateright` (TM6's slice 6l;
//! the branch's decision T27), beside the 0a model `tessera_model.rs`, the staging model and the
//! query model: the quotas, an item's life from its enqueue to its compaction, the test journal and
//! the test recipient with their faults, reconciliation, and the deliberate faults of §7.8 that
//! concern them. Written from the specification alone (v1.6, its ninth draft), never from the
//! implementation.
//!
//! # What is modelled
//!
//! One home, or two homes of one group, each with its outbox and its leader. A home's callers
//! send keyed requests, which the leader admits, evaluates and commits (§1.2): an effect-producing
//! request whose completion enqueues one or two items (§6.4.1 L1598–L1602: one transition records
//! a key's complete association), a mutation whose turn enqueues an effect only on a condition
//! that it finds false (§7.3 L2503), and a mutation without effects; a strict read and a retry
//! answered from a key's record. Each item is charged at its full size, in bytes, to the outbox
//! quota of its home and of the group when its transition is admitted, and the charge is released
//! when the item is compacted (§1.5 L884; §2.4 L1017, L1028). An effect-producing request whose
//! items do not fit what is left of either quota is refused with `NotAdmitted(…,
//! OutboxBacklogExceeded)` after its evaluation, and nothing is recorded against its key (§2.4
//! L1030). A general normal budget, apart from the outbox quota (§2.4 L1017: "strictly smaller"),
//! holds each completion until it is retired, and a read, a retry and an admission need room in it.
//!
//! The leader takes an item through the home-side lifecycle of §6.4.1 L1616–L1624, each change an
//! `OutboxControl` transition of its own, except that a key's items are registered in one entry and
//! a change that follows the journal past `Dispatching` carries `Dispatching` with it: it registers
//! the key's complete association with the test journal from the outbox item alone (§1.5 L881–L883;
//! §6.4.1 L1604), commits `Registered`, alone, and only once that change is committed asks the
//! journal to authorize an attempt (L1624: "No attempt is authorized for an item until the home has
//! committed its change to `Registered`"), dispatches it to the test recipient (`createIfAbsent`,
//! or a recipient without idempotency, §6.4.2), reports the recipient's answer, or that it is
//! unknown, to the journal, asks the journal to acknowledge the resolution, and compacts the item
//! on that acknowledgement, the compaction evidence of §6.4.5 L1788. The journal and the recipient
//! are abstract dependencies: the journal's rules are modelled, and what it keeps, and the
//! recipient's contract, are assumptions (L2811, below). Their faults are events: the journal or
//! the recipient unavailable for a while (§6.4.5 L1790), a journal call whose answer is lost or
//! ambiguous (it took effect; the leader learns nothing, so the two are one event here), a dispatch
//! lost before it arrives, a dispatch handled whose reply is lost or ambiguous (L1791), a timer
//! that fires while a dispatch may still arrive (§6.4.2 L1646: "A worker lease expiring does not
//! prove its earlier packet cannot arrive"), and, for the recipient that marks an effect ID seen
//! before it creates the order, a crash between the two (§6.4.2 L1644; §7.6 L2669). Where the
//! journal answers an unknown outcome at a recipient without idempotency it records
//! `UnresolvedDelivery`, and only the operator's reconciliation, through the test journal's
//! interface (§6.4.5 L1793), leaves it, on its finding (§6.4.2 L1646). It resolves the effect where
//! the recipient holds its order, which needs nothing more (L1648: "One that rests on an order
//! found needs none: at most one order can be made for the item, and that one is found"). Where the
//! recipient holds none, which shows that no attempt made one, and none can still be dispatched or
//! arrive, "none that a leader or a worker holds unsent, and none in flight", it authorizes one
//! further attempt or resolves the effect as not ordered, as it chooses (L1624, L1648: "A
//! resolution stating that no order was made needs the finding above that a further attempt needs,
//! since an attempt that arrived after it would make the order that it denies"); until then it
//! leaves the item as it is. It records what it decides at the journal, and the leader learns it
//! there by lookup (L1624: "Reconciliation records what it decides at the journal, and the home
//! learns it there by lookup, as it learns any outcome"); a leader takes an item resolved as not
//! ordered to `Resolved` and compacts it on the journal's acknowledgement, as any other. The gate's
//! attempt to replace a journaled key's effect set is an event (§7.6 L2671). Raft is abstract: each
//! home's committed log is its state, a change commits when the leader takes it, and a change of
//! leader is an event that loses what the leader had learned and not committed; a new leader
//! resumes from the committed state, looking each item up at the journal. A dispatch in flight
//! survives its sender's deposition, and a change of leader may leave a worker of the deposed
//! leader holding an authorization that the leader held unsent, which it sends later (L1646: "A
//! worker lease expiring does not prove its earlier packet cannot arrive"; "for a worker of a
//! deposed leader among them"): an event of its own. Retirement of a completion, closure of a
//! session once its keys are decided, and its compaction once its completions are retired are
//! events whose conditions of §1.5 (checkpoints, delays, the ledger) are abstracted; they never
//! inspect the outbox (§1.5 L885).
//!
//! **An attempt held unsent** (§6.4.2 L1648, since v1.6's eighth draft). The leader's timer may
//! fire for an attempt that it was authorized and that it, or a worker of it, has not sent (budget
//! `HELD`). The leader takes the outcome for unknown and reports it, and at a recipient without
//! idempotency the item goes to `UnresolvedDelivery` with the attempt still held; at either kind of
//! recipient a leader that finds the registration lost may hold one (below). The leader may send it
//! until its home holds the item so, and reconciliation waits for it, held unreported or in flight.
//! Then the leader gives it up for good, and reports it to reconciliation, a step of its own, which
//! is part of the finding ("An attempt that a leader holds unsent when its item enters
//! `UnresolvedDelivery` is never sent: the leader gives it up and reports it to reconciliation"). A
//! leader deposed before its report leaves the attempt to a worker of it, or to no one, as any it
//! holds unsent, and the deployment's statement covers it (L1646). A further attempt is one that
//! the journal authorizes anew, under a number of its own.
//!
//! **A journal that does not know an item** (§6.4.1 L1628, L1630, as of v1.6's ninth draft). The
//! journal's loss of a key's registration, its association and everything under it (authorizations,
//! reports, the resolution and its acknowledgement), is an event, at any point after the
//! registration took effect while an item of the key is still at its home. From then the journal
//! answers for the key as for one it never registered: a lookup finds no registration, an
//! authorization, a report and an acknowledgement are refused, and a registration of the key takes
//! effect as a first one. The leader notices at its next call or lookup for an item of the key, or
//! at a lookup it makes while it holds an authorization unsent: a lookup that finds no registration
//! for an item its home holds `Registered` or later. It never registers the key again on its own
//! (L1628: "an attempt may have been authorized and dispatched under the registration that was
//! lost"). It takes an item not yet `Resolved` to `UnresolvedDelivery`, from `Registered` under no
//! attempt (L1624: "An item enters it from `Registered` as well") and from `Dispatching(n)` under
//! n. An attempt that it holds unsent for the item goes as above, item by item (L1628: "Its leader
//! gives up the attempts that it holds unsent and reports them, as for any item that enters that
//! state (§6.4.2)"): the leader may send it between the lookup that finds the loss and the home's
//! change to `UnresolvedDelivery`, and a leader that stops at the lookup is one of the model's
//! behaviours. The leader holds a `Resolved` item as it is, and compacts it only if it already
//! holds the journal's acknowledgement (L1626, L1630: "A leader that already holds the journal's
//! acknowledgement compacts it as above"). An item its home still holds `Pending` it registers as
//! any pending item: it has had no attempt (L1624). Only the operator's reconciliation, through the
//! test journal's interface (§6.4.5 L1793), takes the key's items further. It reconciles the key
//! once its home holds each of its items `UnresolvedDelivery`, `Resolved` or compacted, and finds
//! for each, by the one rule of §6.4.2 L1646 (L1628: "A further attempt needs what §6.4.2 requires
//! of reconciliation, unless the recipient's idempotency makes a repeated attempt safe"), what it
//! finds before a loss: the order at the recipient, or that the recipient holds none and that no
//! attempt can still be dispatched or arrive, none in flight and none held unsent. After the loss
//! the finding covers the attempts authorized under "each registration that was lost" (L1628),
//! which the journal no longer shows and the home may not have recorded: the leader's reports are
//! part of it, one that a leader holds unsent and has not reported keeps it from the finding, and
//! one held by a worker of a deposed leader as well (L1628: "The leader's report is part of it, and
//! the deployment's statement covers the rest, as it does without a loss (§6.4.2)"; L1646: "the
//! deployment states how its reconciliation establishes it, for a worker of a deposed leader among
//! them"). An attempt that an earlier reconciliation's finding covered stays answered, and a later
//! finding leaves it out (`Item::answered`): what can no longer arrive never can. One is not
//! answered where the operator opened its item on the recipient's idempotency alone, "since it can
//! still arrive, and a later finding covers it" (L1628), which matters after a second loss. The
//! finding rests on what the recipient holds, not on whether an attempt was dispatched, so an
//! attempt dispatched and lost on its way no longer quarantines its item for ever, as the fourth
//! draft's proof that none was dispatched did. The operator records its decisions in a new
//! registration, which it makes once it has one to record, and later decisions for the key go into
//! it (L1630: "After a loss, reconciliation records its decisions in such a registration, as it
//! records them at the journal otherwise: it makes one once it resolves an item of the key, records
//! an earlier resolution again, or opens an item to a further attempt"); until then it records
//! nothing, and the items stay quarantined. The new registration is the key's complete association,
//! from the outbox item, carrying each item's state as reconciliation found it. An unresolved item
//! whose order the recipient holds is resolved (§6.4.4 L1782: "confirming an existing order"); one
//! open to one further attempt, at an idempotent recipient whatever may still arrive
//! (`createIfAbsent` makes it safe), and at one without idempotency on the finding, is allowed it
//! under the new registration; one without the finding is carried quarantined (L1628: "Without the
//! finding or the idempotency, the item stays quarantined"), and the journal authorizes nothing for
//! it, nor for a resolved one (L1630). On the finding the operator may resolve an item as not
//! ordered instead, and the new registration carries it so; it needs the finding for that at an
//! idempotent recipient as well (L1648: "two rules hold at either kind of recipient"; "idempotency
//! prevents a second order, not the first"). What the operator found and resolved before the loss
//! it knows from a record of its own, which the loss does not touch (L1628: "A resolution that an
//! earlier reconciliation made stands, and reconciliation records it again in a new registration
//! (below). Reconciliation keeps a record of its own findings and resolutions apart from the
//! journal, so that they stand after a loss"): `Item::record` holds the resolution and
//! `Item::answered` the attempts that a finding covered, each written in one step with what the
//! journal records. The home may hold an item so resolved `UnresolvedDelivery` still, and neither
//! the journal nor, where no order was made, the recipient shows the resolution any more. The
//! operator then carries it resolved again, as it was, and that alone has it make the new
//! registration (L1630). The leader learns it by lookup, commits `Resolved`, and compacts it on the
//! journal's acknowledgement, as any other. A later reconciliation, once it has its finding,
//! resolves a quarantined item or opens it to a further attempt, as it does an `UnresolvedDelivery`
//! (L1624: "A later reconciliation may resolve an item that an earlier one left quarantined, or
//! open it to a further attempt, once it has the evidence that the earlier one lacked"). A
//! `Resolved` item counts as resolved: the new registration carries it so, and the leader, learning
//! it by lookup, asks the journal to acknowledge it, and compacts it on that acknowledgement
//! (L1630: "A `Resolved` item whose resolution the journal had not acknowledged before the loss is
//! compacted once the journal acknowledges it in the new registration"); one the journal had
//! acknowledged before the loss it carries acknowledged, and a leader that holds that
//! acknowledgement compacts it as above (L1626, L1630).
//!
//! # What is checked
//!
//! In every reachable state (`stateright`'s breadth-first search), each a property of its own:
//!
//! - **(G)** the association the journal holds for a key is the key's complete association, its
//!   items and no others (§6.4.1 L1604, L1606): a replacement is quarantined;
//! - **(B)** an item is dispatched only once the journal has registered the key's complete
//!   association and authorized the attempt, which is open (neither a definite outcome nor a
//!   reconciliation's finding has closed it since, below), and after its home has committed
//!   `Registered` (§6.4.1 L1608–L1614: "durable registration of complete association → authorized
//!   external dispatch"; L1624; §7.6 L2741: "no dispatch before registration"); at an idempotent
//!   recipient a worker of a deposed leader may send an attempt that a later one has replaced
//!   (§6.4.2's automatic retries), which `createIfAbsent` makes harmless;
//! - **(N)** at a recipient without idempotency, at most one attempt outstanding: no dispatch while
//!   another of the effect is in flight, no more dispatches than one and one for each
//!   reconciliation that authorized a further attempt, and no automatic authorization of a
//!   replacement attempt (§6.4.2 L1646);
//! - **(O)** at most one order for an effect ID at the recipient (§6.4.2 L1641–L1644);
//! - **(V)** the journal resolves an effect on an attempt's outcome only while the recipient holds
//!   its order: "one durable recipient order" (§6.4.2 L1644; §6.4.5 L1797: an instruction leaves
//!   only by being resolved); a resolution without an order is reconciliation's alone, and says so;
//! - **(D)** the recipient holds no order for an effect that reconciliation resolved as not
//!   ordered, neither then nor ever after, at either kind of recipient (§6.4.2 L1648: "an attempt
//!   that arrived after it would make the order that it denies"; L2872, L2874);
//! - **(H)** a leader never sends an attempt that it held unsent when its item entered
//!   `UnresolvedDelivery`, or that it reported from there, at either kind of recipient (§6.4.2
//!   L1648: "is never sent: the leader gives it up"; L2873); a worker of a deposed leader is
//!   outside it, under the deployment's statement;
//! - **(U)** a home leaves `UnresolvedDelivery` only after a reconciliation of that attempt, and,
//!   where it entered it on a lost registration, only after a reconciliation of the loss that
//!   resolved it or opened it to a further attempt, not one that kept it quarantined (§6.4.1
//!   L1624, L1628; §6.4.2 L1646);
//! - **(C)** an item is compacted only after its resolution is acknowledged: by the journal, or,
//!   where the journal lost the registration before it acknowledged it, by the journal in the new
//!   registration (§1.5 L886; §6.4.5 L1788; §2.4 L1028; §6.4.1 L1630);
//! - **(L)** each home-side change follows the lifecycle of L1619–L1622 and an answer of the
//!   journal that allows it: `Registered` once the journal holds the association, `Dispatching(n)`
//!   once it authorized attempt n, `UnresolvedDelivery(n)` once it answered n unresolved, or, on a
//!   lookup that found no registration, while the journal has lost it (L1628), `Resolved` once it
//!   resolved the effect;
//! - **(Q)** the outbox quota of each home and of the group is never exceeded (§2.4 L1017, L1030;
//!   §1.5 L884);
//! - **(K)** `OutboxBacklogExceeded` only after evaluation, and only for a request whose items do
//!   not fit what is left of a quota (§2.4 L1030, L1087); a mutation that adds no item is never
//!   refused for the quota (L1031; L2887);
//! - **(R)** a registration of a key takes effect at a journal that holds none for it (none yet,
//!   or one it lost) only while the home holds the key's items `Pending`: a key whose items the
//!   home holds `Registered` or later is registered again only by a reconciliation (§6.4.1 L1628:
//!   "The home MUST NOT register the item again on its own");
//! - **(P)** the journal authorizes an attempt for an item only once its home has committed
//!   `Registered`, so that an item its home holds `Pending` has had no attempt (§6.4.1 L1624), on
//!   which (R)'s registration of a pending key again rests;
//! - **(A)** after the new registration that reconciliation makes on a lost one, the journal
//!   authorizes no attempt for an item that reconciliation found resolved, nor for one it found
//!   quarantined until a later reconciliation opens it (§6.4.1 L1630: "the journal authorizes
//!   nothing for an item that it shows resolved or quarantined"); nor, at any time, for one that
//!   reconciliation resolved as not ordered.
//!
//! A lost registration is the journal's failure (§6.3), not the home's: a leader acts on answers
//! the journal gave before it lost them. The model keeps what the journal held when it lost a key
//! (its association, and each item's state) as the record by which (G), (B), (C) and (L) judge what
//! the home did, until a registration of the key takes effect again; the journal itself answers
//! from it no longer. An authorization stays open for (B) until the journal answers a definite
//! outcome of it or a reconciliation's finding covers it, which then stays answered (L1628); one
//! that reconciliation let stand on the recipient's idempotency alone stays open until another is
//! authorized, and so does one beside an order that it found. An unknown outcome does not close it:
//! the attempt may still be dispatched, by a worker of a deposed leader, or by the leader until its
//! item is `UnresolvedDelivery` (L1646, L1648). Nor does a loss, nor a new registration that
//! carries its item quarantined.
//!
//! And **progress**, over the reachable graph that the same model enumerates, for each obligation a
//! configuration owes: in every strongly connected component in which the obligation stays
//! undischarged, some fair action enabled throughout is never taken inside, so no weakly fair
//! behaviour leaves it undischarged (every obligation is monotone, so a component is wholly owed or
//! not; exact under weak fairness, as in the staging model). The obligations are a key decided
//! (rows 1 and 2 of §2.5), a strict read and a retry lookup answered (row 1), an item compacted
//! (row 3: outbox headroom returns), a completion retired and a session compacted (row 5). Each
//! configuration states which it owes: where a delivery is left unresolved for ever, because
//! reconciliation never comes, row 3 is suspended for its item and row 2 for a key that the full
//! quota refuses, and nothing else is (L1086, L2815). Where reconciliation comes, every obligation
//! is owed, a lost registration and a lost dispatch included: reconciliation keeps an item
//! quarantined only while an attempt of it may still be dispatched or arrive, which ends under the
//! fairness below (L1628, L1630; §6.4.2 L1646). Witnesses (`stateright`'s `sometimes`) show each
//! configuration reaching the case it is for: §7.3's drain test (L2499–L2506: a refusal, work
//! without effects going on while the quota is full, admission resumed once items drain, retirement
//! and compaction while an item is pending or unresolved), §7.6's two effects in one request
//! (L2670: the complete association registered after the result is retired, the session compacted
//! and the leader replaced), a new leader that finds at the journal an attempt it did not get, an
//! item left `UnresolvedDelivery` and resolved after a further attempt that a reconciliation
//! allowed, a worker of a deposed leader that sends its attempt after the new leader reported it
//! unknown, an attempt held past its leader's timer and sent before its item was
//! `UnresolvedDelivery`, one withheld from then on and its item resolved after a further attempt or
//! as not ordered; and, for a lost registration (L1628, L1630), an item taken to
//! `UnresolvedDelivery` from `Registered` and from `Dispatching`, one resolved on the order that
//! reconciliation found, one resolved under the new registration that reconciliation made, one
//! resolved so after its leader withheld and reported an authorization it held, one resolved so
//! after an attempt of it was dispatched and lost, one compacted there as not ordered, one resolved
//! so before the loss and compacted once that resolution was recorded again, a `Resolved` item
//! compacted once the journal acknowledged it in the new registration, and one compacted on the
//! acknowledgement its leader held from before the loss, at each recipient; and, at a recipient
//! without idempotency, for a key of two items, an item that the new registration, made for the
//! other, carries quarantined while its dispatch may still arrive, and that a later reconciliation
//! resolves. Where reconciliation never comes, an item whose registration was lost is never
//! compacted, even at an idempotent recipient (row 3 suspended for it, as for an
//! `UnresolvedDelivery`), and L2815's scoped progress holds with the loss as well.
//!
//! # Fairness and dependencies, published (§7.8, L2809–L2813)
//!
//! **Fairness.** These are weakly fair: every step of a home's leader (a caller's delivery and its
//! admission, evaluation and commit or refusal; each call to the journal; each dispatch; each
//! `OutboxControl` change; a lookup at the journal; the timer that fires once a dispatch and its
//! reply can no longer arrive); the dispatch of an authorization that a worker of a deposed leader
//! holds; the recipient's handling of a dispatch in flight while it is up; the journal's and the
//! recipient's recovery from unavailability; a strict read and a retry; retirement, session closure
//! and compaction once their conditions hold; and, where a configuration says so, the operator's
//! reconciliation of an `UnresolvedDelivery`, of an item a new registration carries quarantined,
//! and of a lost registration once it has a decision to record, by an order, a further attempt or
//! an earlier resolution: a resolution as not ordered is a choice, and so is a send of an attempt
//! that the leader's timer gave up. Not assumed, and bounded in number by each configuration, so
//! that leadership and the dependencies are stable after the last of them (the point that L2809
//! asks to publish): a change of leader, one that leaves a worker of the deposed leader holding an
//! authorization, the journal or the recipient going down, a journal answer lost or ambiguous, a
//! dispatch lost, a reply lost or ambiguous, a timer that fires early, one that fires for an
//! attempt still held unsent, a crash between seen and create, the gate's replacement attempt, and
//! the journal's loss of an authorization or of a registration. No premise says that a key is
//! admitted, an item resolved or a delivery reconciled (L2809): the model asserts what is owed, and
//! a configuration in which the operator never reconciles owes no resolution of an unresolved item,
//! nor the compaction of an item whose registration was lost. The model has no clock: the retry
//! delays, the staging deadline, `T_retire` and the other delays of the profile (§1.3, §1.5) are
//! events that come.
//!
//! **Dependencies, as assumptions** (L2811, by name). *The journal* keeps what it has registered:
//! the association and with it the dispatch and reconciliation state (§6.4.1 L1604), outside image
//! rollback (L1795). Its rules are modelled, and the faults that break them are checked: it is
//! keyed by the request key, re-registration of the same association is idempotent and another one
//! is quarantined (L1606); it authorizes a further attempt of an effect only from a state that
//! allows one (registered, an unknown outcome at an idempotent recipient, or a reconciliation that
//! allowed another), records `UnresolvedDelivery` for an unknown outcome at a recipient without
//! idempotency (L1646), resolves on a definite outcome of the latest attempt, and acknowledges a
//! resolved effect. What is assumed is that it keeps all of it:
//! `the_journal_assumption_and_its_failing_variant` runs the journal that loses an authorization it
//! gave, and shows (N) and (O) falling ("An effect is dispatched twice", §6.3 L1550). A journal
//! that loses a key's whole registration fails the same assumption in a way the home can see: a
//! lookup finds no registration (§6.4.1 L1628). The model runs it as an event with the home's and
//! the operator's answers that L1628 and L1630 prescribe, under which no property falls, and row 3
//! waits for reconciliation; the tests `a_lost_registration_*` and the sweep run it, and nine
//! faults of the home, the operator or the new registration show (R), (B), (N), (O), (C), (A), (D),
//! (H) and (L) falling without those answers, and a tenth row 3 left undischarged. An eleventh, an
//! attempt authorized while the home holds its item `Pending` (L1624, L2877), shows (P) and (B)
//! falling, and with the loss (N) and (O) as well. *The recipient*: `createIfAbsent` atomically
//! creates one order or recognizes it (§6.4.2), a recipient without idempotency makes one order for
//! each dispatch it handles (a crash of it is a dispatch lost, with no order, or handled with its
//! reply lost or ambiguous), and a dispatch in flight may arrive at any time until it is handled or
//! lost. `the_recipient_assumption_and_its_failing_variant` runs the recipient that writes "seen"
//! before it creates the order and crashes between, and shows (V) falling (§7.6 L2669). *The
//! operator*, through the reconciliation interface, sees the recipient's orders, and decides by one
//! rule before a loss and after one (§6.4.2 L1646; §6.4.1 L1628): it resolves an item on its order,
//! and opens it to one further attempt, or resolves it as not ordered, only where the recipient
//! holds none and none can still be dispatched or arrive, none in flight, none that a leader holds
//! unsent and has not reported, and none that a worker of a deposed leader holds; at an idempotent
//! recipient after a loss it opens it whatever may still arrive, and needs the finding only to
//! resolve it as not ordered. The journal does not show what a leader or a worker holds unsent,
//! before a loss or after one, nor, after a loss, what each registration that was lost authorized;
//! the leader's reports and, for the rest, the model's knowledge stand for the means that the
//! deployment states (L1646: "The journal does not show the second either, and the deployment
//! states how its reconciliation establishes it, for a worker of a deposed leader among them
//! (§6.3)"; L1628: "the deployment's statement covers the rest, as it does without a loss"). One
//! that a leader has reported it has given up (L1648), so that a finding once made stays true: runs
//! in which the operator's finding and its decision are two steps, with others' steps between
//! (`Config::apart`), hold as well. The operator records its decisions at the journal, from which
//! the leader learns them by lookup (L1624), and its findings and resolutions in a record of its
//! own, which no loss touches (L1628); it waits for its finding, and after a loss makes the new
//! registration once it resolves an item of the key, records an earlier resolution again, or opens
//! an item, carrying another item without the finding quarantined, and takes that one further later
//! (L1624, L1630). `fault_a_reconciliation_on_a_timeout` runs an operator that does not wait for
//! what is in flight, `fault_a_reconciliation_over_an_attempt_held_unsent` one that does not look
//! for what a leader or a deposed leader's worker holds (L1646),
//! `fault_no_order_resolved_on_what_the_recipient_holds_alone` one that resolves an item as not
//! ordered without looking at either (L2872), `fault_a_send_of_an_attempt_given_up` a leader that
//! reports an attempt it holds and still sends it (L2873),
//! `fault_a_new_registration_over_an_unseen_authorization` one that after a loss looks only at what
//! the recipient holds and what is in flight (L2871), `fault_a_new_registration_on_no_finding` one
//! that looks at nothing, `fault_a_send_after_the_loss_was_found` L2873's leader after a loss,
//! `fault_a_resolution_of_no_order_forgotten_after_a_loss` an operator with no record of what it
//! resolved before the loss (L2874), `fault_a_standing_resolution_not_recorded_again` one that does
//! not make the new registration for such a resolution (L2875),
//! `fault_an_attempt_let_stand_on_idempotency_left_out_of_the_finding` one that leaves out of a
//! later finding an attempt that no finding covered (L2876),
//! `fault_a_new_registration_without_the_state_found` a new registration that does not carry what
//! reconciliation found (L1630), and `fault_compaction_on_evidence_outside_the_journal` an operator
//! that hands a `Resolved` item's compaction evidence to the leader with no new registration
//! (L1630). *The identity authority*: effect IDs are unique and given with each item (allocation
//! from reservations is the 0a model's). *The directory* names one group for the homes and a
//! caller's delivery reaches the current leader. *A voter's storage* keeps what it acknowledged: a
//! home's committed state is never lost. *The old lineage is fenced*: there is one lineage and no
//! restoration. *The timer* plays no part (no delay is measured). *Machine trust* (L2813): every
//! answer comes from the true journal, recipient or leader.
//!
//! # Not modelled
//!
//! `Production` mode and the dispatch mode an item records (§6.4.5 L1786): every item is
//! `NonProduction`, with the test journal and recipient. Restoration, and dispatch after it (§6.4.1
//! L1634; §6.4.3, §6.4.4; §7.6's restoration cases, L2699): `P0-default-23` enables none. Moves
//! (§3): an item moves with its home's state, and L2815's "a move" is left to a model of migration.
//! The allocation of effect IDs from reservations and `AllocationExhausted` (§6.4.1 L1598): the 0a
//! model's. Raft, readiness and batching (the 0a model's), and the batching of several
//! `OutboxControl` changes beyond a key's registration, which L1624 allows except for `Registered`
//! with a change that follows an authorization (the fault of L2877). Workers apart from the leader,
//! while its term lasts: the leader and the workers that dispatch for it are one actor, and what a
//! worker holds and has not sent is what the leader holds. A deposed leader dispatches nothing
//! itself: its dispatch is one sent before the change of leader and still in flight, which may
//! arrive at any time, or one that a worker of it holds unsent (budget `WORKER`: at a change of
//! leader the worker keeps every authorization the leader held unsent, and sends each later, once).
//! L1646's "none that a leader or a worker holds unsent" is the leader's held authorization and the
//! deposed leader's worker's, and its "none in flight" a dispatch in flight. A leader's timer fires
//! for an attempt held unsent at a recipient without idempotency only (`HELD`): at an idempotent
//! one it does not take the item to `UnresolvedDelivery`, and the leader goes on to the next
//! attempt (§6.4.2's automatic retries); after a loss a leader holds one at each. A crash of the
//! operator between its own record and the journal's is not run: the two are one step. An
//! authorization whose answer comes late, to a leader that has meanwhile found the attempt open at
//! the journal and its item `UnresolvedDelivery`, is not run: an answer lost or ambiguous never
//! comes. A worker that never sends, which the deployment's statement would have to rule out
//! (L1646), is not run: its dispatch is weakly fair. Staging, the attempt queue and `QueueFull`
//! (the staging model's). The binding inside an association (another binding under the same effect
//! set is another association, as a replacement is). Dispatch order and the triple `(homeId,
//! revision, ordinal)` (L1634). Object references in instruction data as GC roots (§1.5 L886). The
//! checkpoint, the ledger, `T_retire`, inclusion and the session records of §1.5 (the reclamation
//! model's, `tessera_reclaim_model.rs`), here abstracted as retirement, closure and compaction that
//! come. The answers of §2.4 L1033–L1037 when the general budget is full (a home that has no room
//! makes the delivery wait for it here). A recipient's `rejected` answer (other instruction data
//! under an ID): no instruction is ever presented twice with other data.
//!
//! Of a lost registration (L1628, L1630): a loss once every item of the key is compacted (nothing
//! at the home acts on it; the unsafe reuse that the journal's record refuses, L1626 and L1632, is
//! not modelled: no instruction is presented again); the gate's replacement attempt on a key the
//! journal has lost (L2671 names a journaled key); the reconciliation of one item of a lost key
//! apart from the others (the operator reconciles the key's items together, with one new
//! registration); the journal's numbering of attempts
//! after a loss: attempts keep their numbers across it, the model naming each attempt by its
//! number; and the content of the leader's reports to reconciliation, which the model's operator
//! reads as the true state of what the leader holds.
//!
//! # Deliberate faults
//!
//! Each [`Fault`] is a switch whose run yields a counterexample, each asserted by a test of its own
//! (`fails`, naming the properties it breaks, or `stuck`, finding the obligation that a fair
//! behaviour leaves undischarged): L2869 (a pending item that blocks retirement and session
//! compaction, by progress alone); L2887 (a refusal for the outbox quota at the slot's checks); a
//! second automatic authorization at a recipient without idempotency (§6.4.2 L1646); a dispatch
//! before registration (L1610, L2741); compaction before the journal's acknowledgement; a home that
//! leaves `UnresolvedDelivery` without a reconciliation (L1624); the quota check skipped, at the
//! home and at the group (§2.4 L1026, L1030); a new leader that dispatches under an attempt it
//! found at the journal (L1646; §7.6 L2669's concurrent dispatch); a reconciliation on a timeout
//! (L1646: "none in flight"); a reconciliation before any loss on a finding of what the recipient
//! holds and what is in flight alone, leaving out an attempt that a worker of a deposed leader
//! holds unsent, or that the leader itself holds (L1646: "none that a leader or a worker holds
//! unsent"); L2872's resolution that no order was made on a finding of what the recipient holds
//! alone, with a dispatch in flight, or an attempt that a deposed leader's worker or the leader
//! itself holds, before a loss, and after one at each recipient, which breaks (D); L2873's send of
//! an attempt that a leader held unsent when its item entered `UnresolvedDelivery` and has
//! reported, at each recipient, which breaks (H), after a resolution that no order was made (D),
//! and beside a further attempt at a recipient without idempotency (B), (N) and (O); a registration
//! of each item on its own, which is not the complete association (L1604); a journal that accepts a
//! replacement association (L1606, L2671); outbox items charged to the general budget (§2.4
//! L1014–L1017, L1031: no isolation; by progress alone, L2815); and, for a journal that has lost a
//! registration (§6.4.1 L1628, L1630), a home that registers the key again on its own, a home that
//! compacts a `Resolved` item on no evidence, an operator that gives it compaction evidence of its
//! own outside the journal, with no new registration (the fifth draft's path, which L1630 removed),
//! a leader that still sends an attempt it held under the lost registration after it reported it
//! (L2873's fault again, where the item was unresolved by a loss: L1628's "gives up"), a
//! reconciliation that opens an item to a further attempt at a recipient without idempotency on no
//! finding, L2871's, which opens it on a finding of what the recipient holds and what is in flight
//! alone, leaving out an attempt that a leader holds unsent (L1628, L1646), and a new registration
//! that does not carry the state reconciliation found, so that the journal authorizes an item found
//! resolved (L1630), L2874's operator that, after a loss, opens an item to a further attempt that
//! it had resolved as not ordered before it, at each recipient, which breaks (A), (D) and (L),
//! L2875's, that makes no new registration to record such a resolution again, at each recipient, by
//! progress alone, and L2876's, that after a second loss leaves out of its finding that no order
//! was made an attempt which it had let stand on the recipient's idempotency alone (D); and L2877's
//! attempt authorized while the home holds its item `Pending` (L1624), which a loss turns into a
//! second order once the home registers the item again as any pending item. Of the other faults of
//! L2850–L2995 none involves an outbox item: they concern staging and queries, the session records
//! and the ledger, allocation, restoration and fences, and are left to the models of those (the
//! staging, query, 0a and reclamation models). L2867's second half (work that allocates nothing
//! refused for a spent reservation) touches effect-ID reservations (§6.4.1 L1598), which the 0a
//! model's allocation covers; L2985–L2989 and §7.6 L2699 (no dispatch after a restoration) need a
//! restoration, which this model has not.

use std::collections::hash_map::DefaultHasher;
use std::collections::{HashMap, HashSet, VecDeque};
use std::hash::{Hash, Hasher};
use std::sync::atomic::{AtomicUsize, Ordering};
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
const PA: u16 = 1 << 12;
const PD: u16 = 1 << 13;
const PH: u16 = 1 << 14;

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
const A_: &str = "(A) no attempt for an item a new registration carries resolved or quarantined";
const D_: &str = "(D) no order for an effect resolved as not ordered";
const H_: &str = "(H) no send by a leader of an attempt it gave up at UnresolvedDelivery";

const WB_REFUSED: u8 = 1;
const WB_GOES_ON: u8 = 1 << 1;
const WB_RESTORED: u8 = 1 << 2;
const WB_REG_AFTER: u8 = 1 << 3;
const WB_RESUMED: u8 = 1 << 4;
const WB_WORKER_LATE: u8 = 1 << 5;
const WB_SENT_BEFORE: u8 = 1 << 6;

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
    "witness: a Resolved item of a lost registration compacted, acknowledged in the new one";
const W_LOST_HELD_ACK: &str =
    "witness: a Resolved item compacted after the loss on the acknowledgement its leader held";
const W_LOST_WITHHELD: &str =
    "witness: an authorization withheld on a lost registration, then a further attempt resolved";
const W_LOST_QUARANTINED: &str =
    "witness: an item of a lost registration kept quarantined by reconciliation";
const W_LOST_REOPENED: &str =
    "witness: an item kept quarantined after a loss, resolved after a later reconciliation";
const W_LOST_AFTER_SENT: &str =
    "witness: an item of a lost registration with an attempt sent, resolved after another";
const W_LOST_DENIED: &str =
    "witness: an item of a lost registration compacted on a resolution that no order was made";
const W_LOST_AGAIN: &str =
    "witness: an item compacted on a resolution of no order recorded again after a loss";
const W_WORKER_LATE: &str =
    "witness: a deposed leader's worker sends an attempt the journal shows unresolved";
const W_DENIED: &str = "witness: an item compacted on a resolution that no order was made";
const W_SENT_BEFORE: &str =
    "witness: an attempt held past its leader's timer sent before its item became unresolved";
const W_WITHHELD: &str =
    "witness: an attempt withheld from an unresolved item, then a further attempt resolved";
const W_WITHHELD_DENIED: &str =
    "witness: an attempt withheld from an unresolved item, then no order resolved";
const W_TWO_OPEN: &str =
    "witness: two orders of one effect, each dispatch under its open authorization";

// An item's ghosts of a registration that the journal lost (`Item::loss`).

/// The home entered `UnresolvedDelivery` on the loss, and no reconciliation has resolved it or
/// opened it to a further attempt since: one that kept it quarantined has not decided on it.
const LG_NEED: u16 = 1;
/// Reconciliation resolved it on finding its order at the recipient: at the new registration it
/// made, or later, of an item it had kept quarantined.
const LG_FOUND: u16 = 1 << 1;
/// Reconciliation opened it to one further attempt: at the new registration it made, or later,
/// of an item it had kept quarantined.
const LG_ANOTHER: u16 = 1 << 2;
/// The new registration carried a `Resolved` item whose resolution the journal had not
/// acknowledged before the loss, for the journal to acknowledge in it (§6.4.1 L1630).
const LG_ACK_NEW: u16 = 1 << 3;
/// The leader that found the loss held an attempt of the lost registration unsent once the item was
/// `UnresolvedDelivery`: it reported it to reconciliation and never sends it (§6.4.1 L1628).
const LG_WITHHELD: u16 = 1 << 4;
/// Reconciliation of the loss, at a recipient without idempotency, found no order and could not
/// establish that no attempt can still be dispatched or arrive: the new registration carries the
/// item quarantined (§6.4.1 L1628: "Without the finding or the idempotency, the item stays
/// quarantined"; L1630; §6.4.4 L1782: "maintaining quarantine").
const LG_QUARANTINED: u16 = 1 << 5;
/// The leader compacted the `Resolved` item after the loss on the journal's acknowledgement that
/// it held from before it (L1630: "compacts it as above", L1626).
const LG_HELD_ACK: u16 = 1 << 6;
/// Reconciliation opened the item to a further attempt although an attempt of it had been sent:
/// the fourth draft's proof, that none was dispatched, would have kept it quarantined for ever.
const LG_AFTER_SENT: u16 = 1 << 7;
/// Reconciliation of the loss resolved the item as not ordered: at the new registration it made, or
/// later, of an item it had kept quarantined.
const LG_DENIED: u16 = 1 << 8;
/// Reconciliation had resolved the item as not ordered before the loss, and recorded that
/// resolution again in the new registration (§6.4.1 L1628).
const LG_AGAIN: u16 = 1 << 9;

// ----- the fault budgets -------------------------------------------------------------------------

/// A change of leader at a home.
const ELECT: usize = 0;
/// The journal goes down (§6.4.5 L1790).
const JDOWN: usize = 1;
/// The recipient goes down.
const RDOWN: usize = 2;
/// A journal call takes effect and its answer is lost or ambiguous (L1791).
const JLOST: usize = 3;
/// A dispatch is handled and its reply lost.
const RLOST: usize = 4;
/// A dispatch is handled and its reply ambiguous.
const AMBIG: usize = 5;
/// A dispatch is lost before it arrives.
const PLOST: usize = 6;
/// The leader's timer fires while a dispatch may still arrive (L1646).
const EARLY: usize = 7;
/// The recipient that writes "seen" first crashes before it creates the order (L1644).
const CRASH: usize = 8;
/// The gate's attempt to replace a journaled key's effect set (§7.6 L2671).
const REPLACE: usize = 9;
/// The journal loses an authorization it gave (the failing variant of L2811).
const FORGET: usize = 10;
/// The journal loses a key's whole registration (§6.4.1 L1628).
const LOSE: usize = 11;
/// A change of leader at which a worker of the deposed leader keeps an authorization that the
/// leader held unsent, and may still send it (§6.4.2 L1646: "none that a leader or a worker holds
/// unsent ... for a worker of a deposed leader among them").
const WORKER: usize = 12;
/// The leader's timer fires for an attempt it was authorized and has not sent: it takes the outcome
/// for unknown while it, or a worker of it, holds the attempt unsent (§6.4.2 L1648: "An attempt
/// that a leader holds unsent when its item enters `UnresolvedDelivery`").
const HELD: usize = 13;
const BUDGETS: usize = 14;

// ----- the configuration -------------------------------------------------------------------------

/// What a key's request does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Kind {
    /// Its completion enqueues one item for each of its sizes.
    Effect,
    /// A mutation whose turn enqueues an effect only on a condition that it finds false (§7.3
    /// L2503): nothing shows before its evaluation that it adds no item.
    Conditional,
    /// A mutation without effects.
    Plain,
}

/// The test recipient (§6.4.2, §6.4.5).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Recipient {
    /// `createIfAbsent`: one order created, or the same one recognized, atomically.
    Idempotent,
    /// Each dispatch it handles makes an order (§6.4.5 L1792: "a non-idempotent mode").
    NonIdempotent,
    /// The broken recipient of §7.6 L2669: it offers `createIfAbsent`, but writes the effect ID
    /// seen before it creates the order (§6.4.2 L1644: "not equivalent"), and answers `exists` for
    /// an ID it has seen.
    SeenBeforeCreate,
}

/// A deliberate fault (the module's comment, 'Deliberate faults').
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Fault {
    /// L2869: retirement and session compaction wait until the completion's items have left the
    /// outbox (an item that is not self-contained, §1.5 L881–L885).
    PendingBlocksRetirement,
    /// The journal answers an unknown outcome at a recipient without idempotency as retryable and
    /// authorizes a replacement attempt automatically (§6.4.2 L1646).
    SecondAuthorization,
    /// The leader dispatches an item as soon as it is committed, before its registration
    /// (§6.4.1 L1608–L1614; §7.6 L2741).
    DispatchBeforeRegistration,
    /// The leader compacts a resolved item without the journal's acknowledgement (§1.5 L886;
    /// §6.4.5 L1788).
    CompactBeforeAcknowledgement,
    /// The leader leaves `UnresolvedDelivery` on its own and dispatches the attempt again
    /// (§6.4.1 L1624: "left only by reconciliation"; L1646: "suspends blind retry").
    LeaveUnresolved,
    /// The evaluation admits an effect-producing request whatever is left of the quotas (§2.4
    /// L1030; §1.5 L884).
    QuotaUnchecked,
    /// The evaluation checks the home's quota and not the group's (§2.4 L1016, L1026:
    /// "Accounting must include concurrent work across homes in the group").
    GroupQuotaUnchecked,
    /// L2887: the quota checked at the slot, before the evaluation: a mutation that may add items
    /// is refused while the quota is exhausted.
    QuotaAtTheSlot,
    /// A leader that finds at the journal an open attempt it did not get takes it for its own and
    /// dispatches under it (L1646: a predecessor's dispatch may still arrive).
    ResumeAsOwn,
    /// The operator reconciles an `UnresolvedDelivery` while a dispatch may still arrive, on a
    /// timeout (L1646: "A worker lease expiring does not prove its earlier packet cannot
    /// arrive"; "none in flight").
    BlindReconciliation,
    /// The operator's reconciliation of an `UnresolvedDelivery` before any loss, at a recipient
    /// without idempotency, allows a further attempt on a finding of what the recipient holds and
    /// what is in flight alone: it does not look for an attempt that a worker of a deposed leader
    /// holds unsent (§6.4.2 L1646: "none that a leader or a worker holds unsent ... What the
    /// recipient holds shows the first, and not the second").
    ReconcileOverHeldAttempt,
    /// Each item registered on its own, not the key's complete association (§6.4.1 L1604).
    PartialAssociation,
    /// A journal that accepts another association for a journaled key (L1606: "it cannot
    /// authorize a second set"; §7.6 L2671).
    ReplacementAccepted,
    /// Outbox items charged to the general normal budget, with no quota of their own (§2.4
    /// L1014–L1017, L1031).
    NoIsolation,
    /// A leader that finds no registration at the journal for an item its home holds
    /// `Registered` or later registers the key again on its own and goes on (§6.4.1 L1628: "The
    /// home MUST NOT register the item again on its own").
    RegisterAgain,
    /// A leader that finds no registration at the journal for a `Resolved` item compacts it
    /// on no evidence (L1630: "compacted once the journal acknowledges it in the new
    /// registration").
    CompactWithoutEvidence,
    /// The operator's reconciliation of a lost registration at a recipient without idempotency
    /// opens each unresolved item to a further attempt under the new registration on no finding:
    /// without looking at the recipient's orders, while a dispatch may still arrive (L1628: "A
    /// further attempt needs what §6.4.2 requires of reconciliation, unless the recipient's
    /// idempotency makes a repeated attempt safe"; §6.4.2 L1646).
    BlindReregistration,
    /// L2871: the same reconciliation on a finding of what the recipient holds and what is in
    /// flight alone. It does not look for an attempt that the lost registration authorized and a
    /// leader holds unsent and unreported, which the journal no longer shows and its leader may
    /// still dispatch, nor for one that a worker of a deposed leader holds (L1628: "After a loss
    /// that finding covers every attempt authorized under each registration that was lost, which
    /// the journal no longer shows"; L1646: "What the recipient holds shows the first, and not the
    /// second").
    UnseenAuthorization,
    /// The operator gives a `Resolved` item of a lost registration compaction evidence of its own,
    /// with no new registration, and the leader compacts it on that, without the journal's
    /// acknowledgement (the fifth draft's path; §6.4.1 L1630 of the sixth: "compacted once the
    /// journal acknowledges it in the new registration").
    EvidenceOutsideTheJournal,
    /// L2877: the leader asks for an authorization while its home still holds the item `Pending`:
    /// its change to `Registered` is batched with the `Dispatching` change that follows the
    /// authorization, and it dispatches before that batch commits (§6.4.1 L1624: "No attempt is
    /// authorized for an item until the home has committed its change to `Registered`").
    AuthorizeWhilePending,
    /// `SendGivenUp` after a loss alone: a leader that has found the registration lost still sends
    /// an attempt it held unsent when the item was `UnresolvedDelivery`, which it has reported to
    /// reconciliation (L1628: "Its leader gives up the attempts that it holds unsent and reports
    /// them, as for any item that enters that state (§6.4.2)").
    SendAfterLoss,
    /// L2873: a leader that has reported to reconciliation an attempt it held unsent when its item
    /// entered `UnresolvedDelivery` still sends it, before an answer of reconciliation or after it
    /// (§6.4.2 L1648: "is never sent: the leader gives it up and reports it to reconciliation").
    SendGivenUp,
    /// L2872: the operator resolves an item as not ordered on a finding of what the recipient holds
    /// alone, whatever is in flight or held unsent, at either kind of recipient (§6.4.2 L1648: "A
    /// resolution stating that no order was made needs the finding above that a further attempt
    /// needs").
    NoOrderOnRecipientAlone,
    /// L2874: an operator that keeps no record of its own resolutions (§6.4.1 L1628), and after a
    /// loss does not know that it had resolved an item as not ordered: the journal has lost that
    /// resolution, the item's home holds it `UnresolvedDelivery` still, and the recipient shows no
    /// order. It opens the item to a further attempt, which makes the order that it had denied.
    NoOrderForgotten,
    /// L2875: an operator that records a resolution of its own, which stands after a loss, again in
    /// no new registration: it makes one only once it resolves an item of the key or opens one to a
    /// further attempt (§6.4.1 L1630: "it makes one once it resolves an item of the key, records an
    /// earlier resolution again, or opens an item to a further attempt").
    NoRegistrationForARecord,
    /// L2876: an operator that leaves out of a finding each attempt after which an earlier
    /// reconciliation decided, one let stand on the recipient's idempotency alone among them, and
    /// not only those that an earlier finding covered (§6.4.1 L1628: "One is not answered where
    /// reconciliation opened its item to a further attempt on the recipient's idempotency alone,
    /// since it can still arrive, and a later finding covers it").
    AnsweredLeftOut,
    /// The new registration that reconciliation makes after a loss records each item that its
    /// home holds `UnresolvedDelivery` as a first registration would, registered, and not as
    /// reconciliation found it: the journal authorizes an attempt for an item reconciliation found
    /// resolved or quarantined (§6.4.1 L1630: "It carries each item's state as reconciliation
    /// found it ... and the journal authorizes nothing for an item that it shows resolved or
    /// quarantined").
    RegistrationWithoutState,
}

/// What reconciliation establishes of an item (§6.4.2 L1646, one rule before a loss and after
/// one, §6.4.1 L1628).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Finding {
    /// The recipient holds the item's order: resolved (§6.4.4 L1782: "confirming an existing
    /// order").
    Order,
    /// No attempt authorized for the item made an order, which what the recipient holds shows, and
    /// none can still be dispatched or arrive: the item may be opened to one further attempt, or
    /// resolved as not ordered (L1648: "needs the finding above that a further attempt needs").
    Open,
    /// No order, and an attempt may still be dispatched or arrive: at a recipient without
    /// idempotency, the item stays quarantined; at none is it resolved as not ordered.
    Undecided,
}

/// A resolution that reconciliation made, in its own record (§6.4.1 L1628).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Resolution {
    /// On the order that the recipient held.
    Ordered,
    /// That no order was made.
    NotOrdered,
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
    /// Each home's outbox quota, in bytes (§2.4 L1017).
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
    /// Whether the operator's finding on an item before a loss and its decision on it are two
    /// steps, between which others act (§6.4.2 L1646), and not one.
    apart: bool,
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
            apart: false,
            journal_up: true,
            budget: [0; BUDGETS],
            fault: None,
        }
    }

    fn with(mut self, budget: usize, n: u8) -> Config {
        self.budget[budget] = n;
        self
    }

    /// The operator's finding and its decision two steps.
    fn apart(mut self) -> Config {
        self.apart = true;
        self
    }

    fn faulty(mut self, fault: Fault) -> Config {
        self.fault = Some(fault);
        self
    }
}

// ----- the state ---------------------------------------------------------------------------------

/// An item's home-side state (§6.4.1 L1619–L1622), `None` before its completion commits.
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
    /// Charged to the outbox quota: enqueued and not compacted (§2.4 L1028).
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

/// The journal's state of an effect (§6.4.1 L1604: "dispatch and reconciliation state").
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum J {
    None,
    Registered,
    /// Attempt n authorized, and no outcome reported.
    Open(u8),
    /// Attempt n's outcome unknown at an idempotent recipient: another may be authorized.
    Retryable(u8),
    /// Attempt n's outcome unknown at a recipient without idempotency (§6.4.2 L1646).
    Unresolved(u8),
    /// A reconciliation of attempt n authorized one further attempt (L1624).
    Another(u8),
    Resolved,
    /// The resolution acknowledged: the compaction evidence (§6.4.5 L1788).
    Acked,
    /// The new registration that the reconciliation of a lost registration made carries the
    /// effect quarantined: no order found, and an attempt may still be dispatched or arrive
    /// (§6.4.1 L1628, L1630; §6.4.4 L1782). The journal authorizes nothing for it; only a later
    /// reconciliation, on its finding, resolves it or opens it to a further attempt (L1624).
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
    /// The journal quarantined the key's registration (another association, L1606): nothing
    /// further; or a new registration carries the effect quarantined (L1628, L1630): nothing
    /// until a later reconciliation, which the leader looks up.
    Quarantined,
    /// A lookup found no registration of an item its home holds `Registered` or later: the
    /// journal has lost it (§6.4.1 L1628).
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
    /// The highest attempt authorized when a reconciliation last decided on the item (0: none): it
    /// resolved it or opened it to a further attempt.
    reconciled: u8,
    /// The highest attempt that a reconciliation's finding covered (0: none), in the record that
    /// reconciliation keeps of its own findings and resolutions apart from the journal: it and
    /// those before it stay answered, after a loss as well (§6.4.1 L1628). One that reconciliation
    /// let stand on the recipient's idempotency alone is above it.
    answered: u8,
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
    loss: u16,
    /// An attempt (0: none) that the leader, or a worker of it, holds unsent although the leader no
    /// longer counts on it: its timer fired for it, or a lookup found the registration lost; and
    /// whether the leader has reported it to reconciliation. It may send it until its home holds
    /// the item `UnresolvedDelivery`; then it gives it up and reports it (§6.4.2 L1648). Only the
    /// faults of L2873 keep a reported one, and send it.
    held: (u8, bool),
    /// A ghost: the leader withheld and reported such an attempt, other than after a loss.
    withheld: bool,
    /// A ghost: the last attempt (0: none) that a leader held unsent when its home took the item to
    /// `UnresolvedDelivery`, or reported while it was there: it is given up, for good (L1648).
    given_up: u8,
    /// Where the operator's finding and its decision are apart (`Config::apart`), what it has found
    /// and not yet decided on.
    found: Option<Finding>,
    /// The resolution that reconciliation made of the item, in the same record as `answered`
    /// (§6.4.1 L1628): a loss of the registration takes neither. The journal's resolution says the
    /// same of the order while the journal holds it.
    record: Option<Resolution>,
    /// An authorization (attempt, the deposed leader's term) that a worker of a deposed leader
    /// holds unsent and may still send (attempt 0: none; §6.4.1 L1628, §6.4.2 L1646).
    stray: (u8, u8),
}

impl Item {
    /// The home holds the item `UnresolvedDelivery` and no reconciliation has decided on it: none
    /// since the attempt it entered under, or none since it entered on a lost registration (§6.4.1
    /// L1624, L1628).
    fn unreconciled(&self) -> bool {
        matches!(self.home, Life::Unresolved(m) if self.reconciled < m || self.loss & LG_NEED != 0)
    }

    /// The attempt that the leader, or a worker of it, holds unsent and has not reported to
    /// reconciliation.
    fn unsent(&self) -> Option<u8> {
        match (self.know, self.held) {
            (Know::Auth(n), _) => Some(n),
            (_, (n, false)) if n > 0 => Some(n),
            _ => None,
        }
    }

    /// Resolved on its order, or compacted after that.
    fn ordered(&self) -> bool {
        matches!(self.home, Life::Resolved | Life::Compacted) && !self.denied()
    }

    /// Reconciliation resolved the item as not ordered (§6.4.2 L1648: "A resolution stating that no
    /// order was made").
    fn denied(&self) -> bool {
        self.record == Some(Resolution::NotOrdered)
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
    /// Each key whose registration the journal has lost (§6.4.1 L1628): it answers for the key as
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
    ReportHeld(u8),
    SendStray(u8),
    Deliver(u8, u8, u8),
    DeliverReplyLost(u8, u8, u8),
    DeliverAmbiguous(u8, u8, u8),
    PacketLost(u8, u8, u8),
    Crash(u8, u8, u8),
    Timeout(u8),
    EarlyTimeout(u8),
    TimeoutHeld(u8),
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
    /// The operator finds what it needs, where its decision is a step apart (`Config::apart`).
    Find(u8),
    /// It resolves the item on its order, or opens it to one further attempt.
    Reconcile(u8),
    /// It resolves the item as not ordered.
    ReconcileNoOrder(u8),
    Retire(u8),
    Close(u8),
    CompactSession(u8),
    JournalDown,
    JournalUp,
    RecipientDown,
    RecipientUp,
    Elect(u8),
    ElectKeeping(u8),
    Replace(u8),
    Forget(u8),
    Lose(u8),
    /// The new registration of a key, and the items, as a mask, that it carries resolved as not
    /// ordered.
    ReconcileLost(u8, u8),
    EvidenceLost(u8),
}

impl Action {
    /// Weakly fair (the module's comment, 'Fairness'); the faults are not, nor what a leader or the
    /// operator may do and need not: a send of an attempt that the leader's timer gave up, and a
    /// resolution that no order was made.
    fn fair(&self) -> bool {
        if let Action::ReconcileLost(_, denied) = self {
            return *denied == 0;
        }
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
                | Action::TimeoutHeld(_)
                | Action::SendHeld(_)
                | Action::ReconcileNoOrder(_)
                | Action::JournalDown
                | Action::RecipientDown
                | Action::Elect(_)
                | Action::ElectKeeping(_)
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
        assert!(
            cfg.budget[HELD] == 0 || cfg.recipient == Recipient::NonIdempotent,
            "a timer that fires for an attempt held unsent runs at a recipient without \
             idempotency (the module's comment, 'Not modelled')"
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
    /// the complete association, taken from the outbox item alone (§1.5 L881–L883).
    fn registrable(&self, s: &State, k: usize) -> Option<u8> {
        if self.cfg.fault == Some(Fault::RegisterAgain)
            && s.lost[k]
            && self.items_of(k).any(|i| s.items[i].know == Know::Lost)
        {
            // The fault: the leader registers a key the journal lost, its items past `Pending`.
            return Some(self.key_mask[k]);
        }
        // A pending item that the leader has not registered in its term. It knows nothing else of
        // a pending item, which has had no attempt (L1624), but under the faults that dispatch it.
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

    /// The ways in which the operator may reconcile key `k`, whose registration the journal lost
    /// (§6.4.1 L1628, L1630), each the mask of the items that it resolves as not ordered; none
    /// until the key's home holds each of its items `UnresolvedDelivery`, `Resolved` or compacted,
    /// and the operator has a decision to record. It records its decisions in a new registration,
    /// which it makes then (L1630: "it makes one once it resolves an item of the key, records an
    /// earlier resolution again, or opens an item to a further attempt"): a `Resolved` item it
    /// finds resolved, for the journal to acknowledge, one that it resolved itself before the loss
    /// it records so again, and an unresolved one it resolves or opens on its order or its finding.
    /// Until then it records nothing, and the items stay quarantined (L1628). The new registration
    /// carries another item without the finding quarantined, and later decisions for the key go
    /// into it.
    fn lost_decisions(&self, s: &State, k: usize) -> Vec<u8> {
        let fault = self.cfg.fault;
        let idempotent = self.cfg.recipient != Recipient::NonIdempotent;
        let blind = fault == Some(Fault::BlindReregistration);
        let sees = fault != Some(Fault::UnseenAuthorization);
        let mut decides = false;
        let mut deniable = 0u8;
        for i in self.items_of(k) {
            match s.items[i].home {
                // It records an earlier resolution of its own again.
                Life::Resolved | Life::Unresolved(_) if self.stands(&s.items[i]) => {
                    decides |= fault != Some(Fault::NoRegistrationForARecord);
                }
                // It resolves an item that its home holds `Resolved` on an attempt's outcome.
                Life::Resolved => decides = true,
                // It resolves the item, or opens it to a further attempt.
                Life::Unresolved(_) => {
                    decides |=
                        blind || idempotent || self.finding(s, i, sees) != Finding::Undecided;
                    if self.deniable(s, i, sees) {
                        deniable |= 1 << i;
                    }
                }
                Life::Compacted => {}
                _ => return Vec::new(),
            }
        }
        (0..=deniable)
            .filter(|mask| mask & !deniable == 0 && (decides || *mask != 0))
            .collect()
    }

    /// Whether reconciliation's own record holds a resolution of the item, which stands after a
    /// loss (§6.4.1 L1628: "A resolution that an earlier reconciliation made stands, and
    /// reconciliation records it again in a new registration"). L2874's operator keeps no such
    /// record and goes by what it finds: an order again, and of one that it denied nothing.
    fn stands(&self, it: &Item) -> bool {
        it.record.is_some() && self.cfg.fault != Some(Fault::NoOrderForgotten)
    }

    /// Whether the operator may resolve item `i` as not ordered: on the finding that a further
    /// attempt needs (§6.4.2 L1648: "A resolution stating that no order was made needs the finding
    /// above that a further attempt needs"), at either kind of recipient ("idempotency prevents a
    /// second order, not the first"). L2872's fault looks at what the recipient holds alone.
    fn deniable(&self, s: &State, i: usize, sees: bool) -> bool {
        if self.cfg.fault == Some(Fault::NoOrderOnRecipientAlone) {
            s.items[i].orders == 0
        } else {
            self.finding(s, i, sees) == Finding::Open
        }
    }

    /// The fault `EvidenceOutsideTheJournal` only: the operator would give key `k`'s `Resolved`
    /// items their compaction evidence without a new registration, its leader not holding the
    /// journal's acknowledgement (the fifth draft's path, which the sixth draft removed).
    fn evidence_apart(&self, s: &State, k: usize) -> bool {
        let mut gives = false;
        for i in self.items_of(k) {
            let it = &s.items[i];
            match it.home {
                Life::Resolved => gives |= it.know != Know::Acked,
                Life::Compacted | Life::Unresolved(_) => {}
                _ => return false,
            }
        }
        gives
    }

    /// What reconciliation establishes of item `i`, one rule before a loss and after one (§6.4.2
    /// L1646; §6.4.1 L1628: "A further attempt needs what §6.4.2 requires of reconciliation"): the
    /// recipient holds its order; or it holds none, which shows that no attempt authorized for the
    /// item made one, and none can still be dispatched or arrive: none in flight, none that a
    /// leader holds unsent and has not reported, none that a worker of a deposed leader holds
    /// unsent (L1646: "none that a leader or a worker holds unsent, and none in flight"). The
    /// journal does not show the second half, nor, after a loss, the attempts of each registration
    /// that was lost; the leader's report is part of the finding, before a loss as after one
    /// (L1648: "the leader gives it up and reports it to reconciliation"; L1628), and for the rest,
    /// a deposed leader's worker among them, the model's knowledge stands for the means that the
    /// deployment states (L1646: "the deployment states how its reconciliation establishes it, for
    /// a worker of a deposed leader among them"). One that a leader has reported it has given up.
    /// `sees`: whether it looks for an attempt held unsent, which the faults of L2871 and of L1646
    /// do not. An attempt that an earlier finding covered stays answered, and this one leaves it
    /// out: what can no longer arrive never can. One let stand on the recipient's idempotency alone
    /// is not answered, "since it can still arrive, and a later finding covers it" (L1628).
    fn finding(&self, s: &State, i: usize, sees: bool) -> Finding {
        let it = &s.items[i];
        // What an earlier finding covered stays answered and is left out; L2876's fault leaves out
        // each attempt that an earlier reconciliation decided after, let stand or not.
        let answered = if self.cfg.fault == Some(Fault::AnsweredLeftOut) {
            it.reconciled
        } else {
            it.answered
        };
        let held = it.unsent().is_some_and(|n| n > answered) || it.stray.0 > answered;
        if it.orders > 0 {
            Finding::Order
        } else if it.packets.iter().all(|&(n, _)| n <= answered) && !(sees && held) {
            Finding::Open
        } else {
            Finding::Undecided
        }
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
            // L1624: an authorization only once the home has committed `Registered`; the fault
            // asks for it while the home still holds the item `Pending` (L2877).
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
            // it only then. A leader that knows an item quarantined looks again, for a later
            // reconciliation's answer.
            if (it.home.in_flight() || it.home == Life::Resolved)
                && (matches!(
                    it.know,
                    Know::Nothing | Know::Unres(_) | Know::Lost | Know::Quarantined
                ) || (lost && matches!(it.know, Know::Auth(_))))
            {
                out.push(Action::JournalLookup(i8));
            }
            // The operator's reconciliation of an `UnresolvedDelivery`, or of an item a new
            // registration carries quarantined, once it has its finding (§6.4.2 L1646): the order,
            // or that none was made and none can still be dispatched or arrive, on which it opens
            // the item to a further attempt or resolves it as not ordered. The faults decide on
            // less.
            if cfg.reconcile && !lost && matches!(it.journal, J::Unresolved(_) | J::Quarantined) {
                let sees = fault != Some(Fault::ReconcileOverHeldAttempt);
                let finding = self.finding(s, i, sees);
                if cfg.apart {
                    match it.found {
                        None if finding != Finding::Undecided => out.push(Action::Find(i8)),
                        None => {}
                        Some(found) => {
                            out.push(Action::Reconcile(i8));
                            if found == Finding::Open {
                                out.push(Action::ReconcileNoOrder(i8));
                            }
                        }
                    }
                } else {
                    if finding != Finding::Undecided
                        || (fault == Some(Fault::BlindReconciliation)
                            && matches!(it.journal, J::Unresolved(_)))
                    {
                        out.push(Action::Reconcile(i8));
                    }
                    if self.deniable(s, i, sees) {
                        out.push(Action::ReconcileNoOrder(i8));
                    }
                }
            }
            if s.budget[FORGET] > 0 && !lost && it.journal == J::Open(1) {
                out.push(Action::Forget(i8));
            }
        }
        // Dispatch, and the timer.
        if let Know::Auth(_) = it.know {
            out.push(Action::Send(i8));
            if s.budget[HELD] > 0 {
                out.push(Action::TimeoutHeld(i8));
            }
        }
        // §6.4.2 L1648: an attempt held unsent may be sent until the home holds the item
        // `UnresolvedDelivery`; then the leader gives it up for good and reports it. The faults
        // send one that it has reported.
        if it.held.0 > 0 {
            let unresolved = matches!(it.home, Life::Unresolved(_));
            if it.held.1 || !unresolved {
                out.push(Action::SendHeld(i8));
            }
            if unresolved && !it.held.1 {
                out.push(Action::ReportHeld(i8));
            }
        }
        if it.stray.0 > 0 {
            out.push(Action::SendStray(i8));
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
        // L1628: "An item not yet `Resolved` goes to `UnresolvedDelivery`".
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
            // `NotAdmitted(…, OutboxBacklogExceeded)`: nothing recorded against the key (L1030),
            // conforming only after the evaluation, and only while its items do not fit (L1087).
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
            // later, only reconciliation registers the key again (§6.4.1 L1628).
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
                }
            }
            // (G): the first association that takes effect is the key's (§6.4.1 L1604).
            if mask != self.key_mask[k] {
                s.broke |= PG;
            }
            let h = usize::from(self.cfg.keys[k].home);
            if self.session_compacted(s, k) && s.term[h] > 0 {
                s.witness |= WB_REG_AFTER;
            }
            true
        } else {
            // The same association again is idempotent; another is quarantined (L1606).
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

    /// The leader of item `i`'s home in term `t`, or a worker of it, dispatches it under attempt
    /// `n` (0: under none).
    fn dispatch(&self, s: &mut State, i: usize, n: u8, t: u8) {
        let k = self.item_key[i];
        let worker = t != s.term[usize::from(self.home(i))];
        let it = &mut s.items[i];
        // (B): registered, under the open authorization of this attempt, after the home committed
        // `Registered` (L1610, L1624). An unknown outcome leaves it open: the attempt may still be
        // dispatched, by a deposed leader's worker (L1646). At an idempotent recipient such a
        // worker's attempt may have been replaced since, without harm.
        if s.assoc[k] != self.key_mask[k]
            || n == 0
            || !(it.open == n
                || (worker && n <= it.last && self.cfg.recipient != Recipient::NonIdempotent))
            || matches!(it.home, Life::None | Life::Pending)
        {
            s.broke |= PB;
        }
        // (N): one attempt outstanding (L1646).
        if self.cfg.recipient == Recipient::NonIdempotent
            && (it.sent > it.again || !it.packets.is_empty())
        {
            s.broke |= PN;
        }
        it.sent = (it.sent + 1).min(3);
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
        // (D): the order that a resolution denied (L1648).
        if it.denied() && it.orders > 0 {
            s.broke |= PD;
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
            // not: the leader looks it up (§6.4.1 L1628).
            Know::Nothing
        } else if it.journal == J::Open(n) {
            if definite {
                // (V): resolved on the recipient's answer that it made or found the order.
                if it.orders == 0 {
                    s.broke |= PV;
                }
                it.open = 0;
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
            answered: 0,
            know: Know::Nothing,
            packets: Vec::new(),
            orders: 0,
            seen: false,
            sent: 0,
            again: 0,
            loss: 0,
            held: (0, false),
            withheld: false,
            given_up: 0,
            found: None,
            record: None,
            stray: (0, 0),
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
            // §6.4.1 L1628: the journal loses the key's registration, at any point after it took
            // effect while an item of the key is still at its home.
            if s.budget[LOSE] > 0 && s.assoc[k] != 0 && !s.lost[k] && !self.drained(s, k) {
                out.push(Action::Lose(k8));
            }
            if cfg.reconcile && s.journal_up && s.lost[k] {
                for denied in self.lost_decisions(s, k) {
                    out.push(Action::ReconcileLost(k8, denied));
                }
            }
            if cfg.fault == Some(Fault::EvidenceOutsideTheJournal)
                && cfg.reconcile
                && s.lost[k]
                && self.evidence_apart(s, k)
            {
                out.push(Action::EvidenceLost(k8));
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
                if s.budget[WORKER] > 0
                    && (0..s.items.len())
                        .any(|i| self.home(i) == h && s.items[i].unsent().is_some())
                {
                    out.push(Action::ElectKeeping(h));
                }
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
                    // (N): no automatic replacement attempt without idempotency (L1646).
                    if self.cfg.recipient == Recipient::NonIdempotent
                        && matches!(it.journal, J::Retryable(_))
                    {
                        s.broke |= PN;
                    }
                    // (P): no attempt before the home has committed `Registered` (L1624).
                    if matches!(it.home, Life::None | Life::Pending) {
                        s.broke |= PP;
                    }
                    // (A): none for an item that reconciliation found resolved, or quarantined
                    // and has not opened since (§6.4.1 L1630).
                    if it.denied()
                        || it.loss & LG_FOUND != 0
                        || it.loss & (LG_QUARANTINED | LG_ANOTHER) == LG_QUARANTINED
                    {
                        s.broke |= PA;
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
                let t = s.term[usize::from(self.home(i))];
                // (H): no attempt that a leader gave up as its item was unresolved (L1648).
                if n > 0 && s.items[i].given_up == n {
                    s.broke |= PH;
                }
                self.dispatch(&mut s, i, n, t);
                s.items[i].know = Know::Sent(n);
            }
            Action::SendHeld(i) => {
                // An attempt the leader's timer gave up, or that it held when it found the
                // registration lost, sent before its home holds the item `UnresolvedDelivery`; or,
                // the faults, after that and after it reported it (L1648, L1628). The leader awaits
                // no reply: it has taken the outcome for unknown.
                let i = usize::from(i);
                let (n, _) = s.items[i].held;
                s.items[i].held = (0, false);
                if n > 0 && s.items[i].given_up == n {
                    s.broke |= PH;
                }
                if !matches!(s.items[i].home, Life::Unresolved(_)) {
                    s.witness |= WB_SENT_BEFORE;
                }
                let t = s.term[usize::from(self.home(i))];
                self.dispatch(&mut s, i, n, t);
            }
            Action::ReportHeld(i) => {
                // §6.4.2 L1648: the leader gives up the attempt it holds unsent and reports it.
                // Only the faults keep it.
                let it = &mut s.items[usize::from(i)];
                let after_loss = it.know == Know::Lost;
                let keeps = match fault {
                    Some(Fault::SendGivenUp) => true,
                    Some(Fault::SendAfterLoss) => after_loss,
                    _ => false,
                };
                it.given_up = it.held.0;
                it.held = if keeps { (it.held.0, true) } else { (0, false) };
                if after_loss {
                    it.loss |= LG_WITHHELD;
                } else {
                    it.withheld = true;
                }
            }
            Action::SendStray(i) => {
                // A worker of a deposed leader sends the attempt it held: no one awaits its reply.
                let i = usize::from(i);
                let (n, t) = s.items[i].stray;
                s.items[i].stray = (0, 0);
                if s.items[i].journal == J::Unresolved(n) {
                    s.witness |= WB_WORKER_LATE;
                }
                self.dispatch(&mut s, i, n, t);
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
                        // Seen written, and no order: the crash between the two (L1644).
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
            Action::TimeoutHeld(i) => {
                s.budget[HELD] -= 1;
                let it = &mut s.items[usize::from(i)];
                let Know::Auth(n) = it.know else {
                    return None;
                };
                it.know = Know::Unknown(n);
                it.held = (n, false);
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
                // What the leader holds unsent as the item enters it is given up (§6.4.2 L1648).
                if let Some(n) = it.unsent() {
                    it.given_up = n;
                }
                match it.know {
                    Know::Unres(n) => {
                        if it.unresolved < n {
                            s.broke |= PL;
                        }
                        it.home = Life::Unresolved(n);
                    }
                    Know::Lost => {
                        // §6.4.1 L1628 (and L1624: "An item enters it from `Registered` as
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
                let it = &mut s.items[i];
                if lost {
                    // `unknown`: no registration for an item its home holds `Registered` or later
                    // (§6.4.1 L1628). An attempt that the leader holds unsent for it goes the way
                    // of any such attempt: "Its leader gives up the attempts that it holds unsent
                    // and reports them, as for any item that enters that state (§6.4.2)".
                    if let Know::Auth(n) = it.know {
                        it.held = (n, false);
                    }
                    it.know = Know::Lost;
                } else {
                    if resumed && matches!(it.journal, J::Open(_)) {
                        s.witness |= WB_RESUMED;
                    }
                    it.know = self.learned(it.journal);
                    // Reconciliation has decided on the item, at an idempotent recipient perhaps
                    // before the leader's report: there is nothing left to report, and the attempt
                    // it gave up stays given up. Only the faults keep one that they reported.
                    if matches!(it.know, Know::Again(_) | Know::Resolved | Know::Acked)
                        && !it.held.1
                    {
                        it.held = (0, false);
                    }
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
            Action::Find(i) => {
                // Where its decision is a step apart, the operator establishes its finding first,
                // on which it then decides, whatever has happened since.
                let sees = fault != Some(Fault::ReconcileOverHeldAttempt);
                let i = usize::from(i);
                let finding = self.finding(&s, i, sees);
                let it = &mut s.items[i];
                it.found = Some(finding);
                if finding == Finding::Open {
                    it.answered = it.last;
                }
            }
            Action::Reconcile(i) | Action::ReconcileNoOrder(i) => {
                // The operator, through the test journal's reconciliation interface (§6.4.5 L1793),
                // on its finding (§6.4.2 L1646): the order resolves the item, and none made with
                // none that can still be dispatched or arrive opens it to one further attempt, or
                // resolves it as not ordered. The attempts that the finding covers stay answered
                // (§6.4.1 L1628), and their authorization closes.
                let denies = matches!(action, Action::ReconcileNoOrder(_));
                let sees = fault != Some(Fault::ReconcileOverHeldAttempt);
                let i = usize::from(i);
                let finding = self.finding(&s, i, sees);
                let it = &mut s.items[i];
                let finding = it.found.take().unwrap_or(finding);
                let quarantined = match it.journal {
                    J::Unresolved(_) => false,
                    J::Quarantined => true,
                    _ => return None,
                };
                it.reconciled = it.last;
                if finding == Finding::Open {
                    it.answered = it.last;
                    it.open = 0;
                }
                if quarantined {
                    // The later reconciliation of an item that a new registration carried
                    // quarantined (§6.4.1 L1628, L1630).
                    it.loss &= !LG_NEED;
                }
                if denies {
                    it.journal = J::Resolved;
                    it.record = Some(Resolution::NotOrdered);
                    if quarantined {
                        it.loss |= LG_DENIED;
                    }
                    // (D): an order that the operator's finding did not show.
                    if it.orders > 0 {
                        s.broke |= PD;
                    }
                } else if finding == Finding::Order {
                    it.journal = J::Resolved;
                    it.record = Some(Resolution::Ordered);
                    if quarantined {
                        it.loss |= LG_FOUND;
                    }
                } else {
                    it.journal = J::Another(it.last);
                    it.again = (it.again + 1).min(3);
                    if quarantined {
                        it.loss |= LG_ANOTHER;
                        if it.sent > 0 {
                            it.loss |= LG_AFTER_SENT;
                        }
                    }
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
            Action::Elect(h) | Action::ElectKeeping(h) => {
                // A change of leader ends what the leader learned. With `ElectKeeping`, a worker
                // of the deposed leader keeps each authorization the leader held unsent, and may
                // still send it (L1646: "for a worker of a deposed leader among them").
                let keeping = matches!(action, Action::ElectKeeping(_));
                s.budget[ELECT] -= 1;
                if keeping {
                    s.budget[WORKER] -= 1;
                }
                let deposed = s.term[usize::from(h)];
                s.term[usize::from(h)] += 1;
                for (i, it) in s.items.iter_mut().enumerate() {
                    if self.home(i) == h {
                        if keeping && let Some(n) = it.unsent() {
                            it.stray = (n, deposed);
                        }
                        it.know = Know::Nothing;
                        it.held = (0, false);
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
                // The journal loses the authorization it gave (L2811's failing variant).
                s.budget[FORGET] -= 1;
                let it = &mut s.items[usize::from(i)];
                it.journal = J::Registered;
                it.last = 0;
            }
            Action::Lose(k) => {
                // The journal loses the key's registration and everything under it (§6.4.1
                // L1628): from now on it answers for the key as for one it never registered.
                s.budget[LOSE] -= 1;
                let k = usize::from(k);
                s.lost[k] = true;
                for i in self.items_of(k) {
                    s.items[i].found = None;
                }
            }
            Action::EvidenceLost(k) => {
                // The fault: the operator gives each `Resolved` item of a lost key compaction
                // evidence of its own, handed to the home's leader, with no new registration and
                // no acknowledgement of the journal (the fifth draft's path; §6.4.1 L1630 of the
                // sixth: "compacted once the journal acknowledges it in the new registration").
                for i in self.items_of(usize::from(k)) {
                    let it = &mut s.items[i];
                    if it.home == Life::Resolved {
                        it.know = Know::Acked;
                    }
                }
            }
            Action::ReconcileLost(k, denied) => {
                // The operator, through the test journal's reconciliation interface (§6.4.5 L1793),
                // records its decisions in a new registration, which it makes once it resolves an
                // item of the key or opens one to a further attempt (`lost_decisions`): the key's
                // complete association, from the outbox item, carrying each item's state as
                // reconciliation found it, resolved, on its order or as not ordered, quarantined,
                // or open to one further attempt (§6.4.1 L1630). The leader learns each by lookup
                // at the journal (L1624).
                let k = usize::from(k);
                let blind = fault == Some(Fault::BlindReregistration);
                let sees = fault != Some(Fault::UnseenAuthorization);
                let idempotent = self.cfg.recipient != Recipient::NonIdempotent;
                let found: Vec<(usize, Finding)> = self
                    .items_of(k)
                    .map(|i| (i, self.finding(&s, i, sees)))
                    .collect();
                s.lost[k] = false;
                s.assoc[k] = self.key_mask[k];
                for (i, finding) in found {
                    let it = &mut s.items[i];
                    let stands = self.stands(it);
                    let denied = denied & (1 << i) != 0 || (stands && it.denied());
                    // A resolution on its order that stands: the finding shows the order again.
                    if finding == Finding::Open && matches!(it.home, Life::Unresolved(_)) {
                        // The attempts that the finding covers stay answered (L1628).
                        it.answered = it.last;
                        it.open = 0;
                    }
                    match it.home {
                        Life::Resolved => {
                            // Carried resolved, for the journal to acknowledge in the new
                            // registration (L1630: "A `Resolved` item whose resolution the
                            // journal had not acknowledged before the loss is compacted once the
                            // journal acknowledges it in the new registration"); one it had
                            // acknowledged, whose acknowledgement a leader may hold, acknowledged.
                            if it.journal != J::Acked {
                                it.loss |= LG_ACK_NEW;
                                it.journal = J::Resolved;
                            }
                        }
                        Life::Unresolved(_) if denied => {
                            // Resolved as not ordered, on the finding that a further attempt needs,
                            // whatever the recipient (`deniable`).
                            it.reconciled = it.last;
                            it.loss = it.loss & !LG_NEED | LG_DENIED;
                            if stands {
                                it.loss |= LG_AGAIN;
                            }
                            it.journal = J::Resolved;
                            it.record = Some(Resolution::NotOrdered);
                            if it.orders > 0 {
                                s.broke |= PD;
                            }
                            if fault == Some(Fault::RegistrationWithoutState) {
                                it.journal = J::Registered;
                            }
                        }
                        Life::Unresolved(_) => {
                            // L1628: "A further attempt needs what §6.4.2 requires of
                            // reconciliation, unless the recipient's idempotency makes a repeated
                            // attempt safe"; the fault opens it on no finding.
                            let finding = match finding {
                                _ if blind => Finding::Open,
                                Finding::Undecided if idempotent => Finding::Open,
                                f => f,
                            };
                            if finding != Finding::Undecided {
                                // On idempotency alone it answers no attempt (L1628).
                                it.reconciled = it.last;
                                it.loss &= !LG_NEED;
                            }
                            match finding {
                                Finding::Order => {
                                    it.journal = J::Resolved;
                                    it.record = Some(Resolution::Ordered);
                                    it.loss |= LG_FOUND;
                                }
                                Finding::Open => {
                                    it.journal = J::Another(it.last);
                                    it.again = (it.again + 1).min(3);
                                    it.loss |= LG_ANOTHER;
                                    if it.sent > 0 {
                                        it.loss |= LG_AFTER_SENT;
                                    }
                                }
                                Finding::Undecided => {
                                    // An attempt may still be dispatched or arrive: the item
                                    // stays quarantined until a later reconciliation has its
                                    // finding (L1628).
                                    it.journal = J::Quarantined;
                                    it.loss = it.loss & !LG_ANOTHER | LG_QUARANTINED;
                                }
                            }
                            if fault == Some(Fault::RegistrationWithoutState) {
                                // The fault: recorded as a first registration would.
                                it.journal = J::Registered;
                            }
                        }
                        _ => {}
                    }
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
            Property::always(A_, |_, s: &State| s.broke & PA == 0),
            Property::always(D_, |_, s: &State| s.broke & PD == 0),
            Property::always(H_, |_, s: &State| s.broke & PH == 0),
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
                s.items.iter().any(|it| it.again > 0 && it.ordered())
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
                s.items
                    .iter()
                    .any(|it| it.loss & LG_FOUND != 0 && it.ordered())
            }),
            Property::sometimes(W_LOST_ANOTHER, |_, s: &State| {
                s.items
                    .iter()
                    .any(|it| it.loss & LG_ANOTHER != 0 && it.ordered())
            }),
            Property::sometimes(W_LOST_EVIDENCE, |_, s: &State| {
                s.items
                    .iter()
                    .any(|it| it.loss & LG_ACK_NEW != 0 && it.home == Life::Compacted)
            }),
            Property::sometimes(W_LOST_HELD_ACK, |_, s: &State| {
                s.items.iter().any(|it| it.loss & LG_HELD_ACK != 0)
            }),
            Property::sometimes(W_LOST_WITHHELD, |_, s: &State| {
                s.items.iter().any(|it| {
                    it.loss & (LG_WITHHELD | LG_ANOTHER) == LG_WITHHELD | LG_ANOTHER && it.ordered()
                })
            }),
            Property::sometimes(W_LOST_QUARANTINED, |_, s: &State| {
                s.items.iter().any(|it| {
                    it.loss & LG_QUARANTINED != 0 && matches!(it.home, Life::Unresolved(_))
                })
            }),
            Property::sometimes(W_LOST_REOPENED, |_, s: &State| {
                s.items
                    .iter()
                    .any(|it| it.loss & LG_QUARANTINED != 0 && it.ordered())
            }),
            Property::sometimes(W_LOST_AFTER_SENT, |_, s: &State| {
                s.items
                    .iter()
                    .any(|it| it.loss & LG_AFTER_SENT != 0 && it.ordered())
            }),
            Property::sometimes(W_LOST_DENIED, |_, s: &State| {
                s.items
                    .iter()
                    .any(|it| it.loss & LG_DENIED != 0 && it.home == Life::Compacted)
            }),
            Property::sometimes(W_LOST_AGAIN, |_, s: &State| {
                s.items
                    .iter()
                    .any(|it| it.loss & LG_AGAIN != 0 && it.home == Life::Compacted)
            }),
            Property::sometimes(W_WORKER_LATE, |_, s: &State| {
                s.witness & WB_WORKER_LATE != 0
            }),
            Property::sometimes(W_DENIED, |_, s: &State| {
                s.items
                    .iter()
                    .any(|it| it.denied() && it.home == Life::Compacted)
            }),
            Property::sometimes(W_SENT_BEFORE, |_, s: &State| {
                s.witness & WB_SENT_BEFORE != 0
            }),
            Property::sometimes(W_WITHHELD, |_, s: &State| {
                s.items
                    .iter()
                    .any(|it| it.withheld && it.again > 0 && it.ordered())
            }),
            Property::sometimes(W_WITHHELD_DENIED, |_, s: &State| {
                s.items
                    .iter()
                    .any(|it| it.withheld && it.denied() && it.home == Life::Compacted)
            }),
            Property::sometimes(W_TWO_OPEN, |_, s: &State| {
                s.broke & PB == 0 && s.items.iter().any(|it| it.orders > 1)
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
const PROPERTIES: [(u16, &str); 15] = [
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
    (PA, A_),
    (PD, D_),
    (PH, H_),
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

/// §7.3's drain test (L2499–L2504): the journal unavailable at the start, a quota of one item,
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

/// L2815: a recipient without idempotency, one ambiguous reply, and no reconciliation ever: the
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

/// What L2815 owes with the delivery unresolved for ever: work without effects, the read, the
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

/// Two homes of one group (L1104): key 0 at home 0 with an item, key 1 at home 1 with an item,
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
/// `createIfAbsent` (§6.4.2 L1644), and the item is resolved and compacted.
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
/// while, a lost reply and a change of leader (§6.4.5 L1790, L1791).
#[test]
fn the_lifecycle_with_dependencies_down() {
    let cfg = one_item(Recipient::Idempotent)
        .with(ELECT, 1)
        .with(JDOWN, 1)
        .with(RDOWN, 1)
        .with(RLOST, 1);
    holds("dependencies down", cfg, None, &[W_COMPACTED_PENDING]);
}

/// The lifecycle at a recipient without idempotency (§6.4.2 L1646, §7.6 L2669: "an ambiguous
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

/// §7.6 L2670: two effects in one request committed with the journal unavailable; the result
/// retired and the session compacted; a change of leader; the journal back; then the original
/// complete association registered from the outbox items alone, and both items resolved and
/// compacted. With L2671's attempt to replace the journaled key's effect set, quarantined.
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

/// §7.3's drain test (L2499–L2504): with the journal unavailable, the first item fills the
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

/// §7.3 L2506: the drain test repeated with an `UnresolvedDelivery`, during which completions are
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

/// L2815, scoped progress: with one `UnresolvedDelivery` left unresolved for ever, work without
/// effects, the strict read, the retry, and the retirement of the completion that produced the
/// item and the compaction of its session all complete (L1086: it never suspends rows 1 or 5).
#[test]
fn scoped_progress_with_a_delivery_unresolved_for_ever() {
    holds(
        "scoped",
        scoped(),
        Some(&SCOPED_OWED[..]),
        &[W_COMPACTED_UNRESOLVED, W_REFUSED, W_GOES_ON, W_UNRESOLVED],
    );
}

/// Two homes of one group (L1104, §2.4 L1016): home 0's item holds the group's quota, home 1's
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

/// One configuration of the sweep: every property holds and every obligation is discharged. Its
/// states.
fn sweep_one(cfg: &Config) -> usize {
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
    let model = Outbox::new(cfg.clone());
    let p = progress(&model, &model.every_obligation());
    assert!(
        p.stuck.is_empty(),
        "{name}: progress fails:\n{}",
        p.stuck.join("\n")
    );
    p.states
}

/// Every combination of up to three of the lifecycle's faults, once each, for a key with one item,
/// and of up to two for a key with two items: at an idempotent recipient, of ten faults (139 and
/// 47), a deposed leader's worker that keeps an authorization among them, with a change of leader,
/// which it needs, and at one without idempotency, of eleven, with a leader's timer that fires for
/// an attempt it holds unsent (186 and 57): 429 configurations, each of which holds, every
/// obligation owed. The journal's loss of a registration (§6.4.1 L1628) is one of them, with the
/// leader's and the operator's answers to it, and in each the operator may resolve an item as not
/// ordered on its finding. Row 3 is owed with it, a lost dispatch included: reconciliation keeps an
/// item quarantined only while an attempt may still be dispatched or arrive (L1628, L1630; §6.4.2
/// L1646).
#[test]
fn every_combination_of_faults_holds() {
    let started = Instant::now();
    let faults = [
        ELECT, JDOWN, RDOWN, JLOST, RLOST, AMBIG, PLOST, EARLY, LOSE, WORKER, HELD,
    ];
    let mut configs = Vec::new();
    for recipient in [Recipient::Idempotent, Recipient::NonIdempotent] {
        let kinds = if recipient == Recipient::NonIdempotent {
            faults.len()
        } else {
            faults.len() - 1
        };
        for (sizes, most) in [(&[1u8][..], 3), (&[1u8, 1][..], 2)] {
            for mask in 0u32..(1 << kinds) {
                if mask.count_ones() > most {
                    continue;
                }
                let mut c = Config::new(recipient, vec![effect(0, sizes, Some(0))]);
                for (b, &f) in faults.iter().enumerate() {
                    if mask & (1 << b) != 0 {
                        c.budget[f] = 1;
                    }
                }
                // A worker keeps an authorization only at a change of leader.
                if c.budget[WORKER] > 0 && c.budget[ELECT] == 0 {
                    continue;
                }
                configs.push(c);
            }
        }
    }
    let n = configs.len();
    // Four threads share the configurations, each taking the next one left.
    let next = AtomicUsize::new(0);
    let check = || {
        let mut states = 0;
        while let Some(cfg) = configs.get(next.fetch_add(1, Ordering::Relaxed)) {
            states += sweep_one(cfg);
        }
        states
    };
    let states: usize = std::thread::scope(|scope| {
        let threads: Vec<_> = (0..4).map(|_| scope.spawn(check)).collect();
        threads
            .into_iter()
            .map(|t| t.join().expect("every configuration of the sweep holds"))
            .sum()
    });
    assert_eq!(n, 429, "the sweep's count of fault combinations");
    eprintln!(
        "{n} configurations, {states} states in all, every property holds, every obligation \
         discharged ({:.1?})",
        started.elapsed()
    );
}

// ----- the dependencies' assumptions and their failing variants (L2811) --------------------------

/// The journal keeps what it has registered, its dispatch state included (§6.4.1 L1604). A journal
/// that loses an authorization it gave lets a second attempt be authorized and dispatched while the
/// first may still arrive: (N) and (O) fall at a recipient without idempotency, as §6.3's row for
/// the journal (L1550) says: "An effect is dispatched twice".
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

/// The recipient's `createIfAbsent` is atomic (§6.4.2 L1641–L1644). The recipient that writes
/// "seen" before it creates the order and crashes between answers the retry `exists`, and the
/// effect is resolved with no order (§7.6 L2669): (V) falls.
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

// ----- an attempt held unsent, and a resolution that no order was made (§6.4.2 L1648) ------------

/// §6.4.2 L1648, before any loss: a leader's timer fires for an attempt that it holds unsent, and
/// its item goes to `UnresolvedDelivery`. The leader may send the attempt before its home holds the
/// item so, and reconciliation waits for it; then it gives it up and reports it, and on that report
/// the operator opens the item to a further attempt or resolves it as not ordered. With a lost
/// dispatch; with the operator's finding and its decision two steps, between which nothing makes
/// the finding false; with a change of leader, at which a worker may keep the attempt; with a lost
/// registration; and for one of two items of a key. At an idempotent recipient a loss is the way
/// in, and (H) and (D) hold there as well.
#[test]
fn an_attempt_held_unsent_when_its_item_becomes_unresolved() {
    let held = |sizes: &[u8]| {
        Config::new(Recipient::NonIdempotent, vec![effect(0, sizes, Some(0))]).with(HELD, 1)
    };
    let witnesses = [W_SENT_BEFORE, W_WITHHELD, W_WITHHELD_DENIED];
    holds(
        "an attempt held unsent",
        held(&[1]).with(PLOST, 1),
        None,
        &witnesses,
    );
    holds(
        "an attempt held unsent, the finding apart",
        held(&[1])
            .with(PLOST, 1)
            .with(EARLY, 1)
            .with(ELECT, 1)
            .with(WORKER, 1)
            .with(LOSE, 1)
            .apart(),
        None,
        &witnesses,
    );
    holds(
        "an attempt held unsent, a change of leader",
        held(&[1]).with(ELECT, 1).with(WORKER, 1).with(JLOST, 1),
        None,
        &[W_SENT_BEFORE, W_WITHHELD, W_WITHHELD_DENIED, W_WORKER_LATE],
    );
    holds(
        "an attempt held unsent, a lost registration",
        held(&[1]).with(LOSE, 1).with(EARLY, 1),
        None,
        &[
            W_SENT_BEFORE,
            W_WITHHELD,
            W_LOST_WITHHELD,
            W_LOST_DENIED,
            W_LOST_FOUND,
        ],
    );
    holds(
        "an attempt held unsent, two effects",
        held(&[1, 1]).with(AMBIG, 1),
        None,
        &[W_SENT_BEFORE, W_WITHHELD, W_WITHHELD_DENIED, W_TWO],
    );
    holds(
        "an attempt held unsent, idempotent",
        one_item(Recipient::Idempotent)
            .with(LOSE, 1)
            .with(EARLY, 1)
            .with(ELECT, 1)
            .with(WORKER, 1),
        None,
        &[W_SENT_BEFORE, W_LOST_WITHHELD, W_LOST_DENIED],
    );
}

/// §6.4.2 L1648: "A resolution stating that no order was made needs the finding above that a
/// further attempt needs". The operator resolves an item whose dispatch was lost as not ordered,
/// once nothing can still be dispatched or arrive, and the leader compacts it as any resolved item;
/// no order is ever made for it (D). After a loss the new registration carries it so, on the same
/// finding, at an idempotent recipient as well: there a further attempt is safe while the first
/// dispatch may still arrive, and the resolution is not ("idempotency prevents a second order, not
/// the first").
#[test]
fn a_resolution_that_no_order_was_made() {
    holds(
        "no order was made",
        one_item(Recipient::NonIdempotent)
            .with(PLOST, 1)
            .with(EARLY, 1)
            .with(ELECT, 1),
        None,
        &[W_DENIED, W_ANOTHER],
    );
    holds(
        "no order was made, the finding apart",
        one_item(Recipient::NonIdempotent)
            .with(PLOST, 2)
            .with(EARLY, 1)
            .with(AMBIG, 1)
            .apart(),
        None,
        &[W_DENIED, W_ANOTHER],
    );
    for recipient in [Recipient::Idempotent, Recipient::NonIdempotent] {
        holds(
            &format!("no order was made, a lost registration, {recipient:?}"),
            one_item(recipient)
                .with(LOSE, 1)
                .with(PLOST, 1)
                .with(EARLY, 1),
            None,
            &[W_DENIED, W_LOST_DENIED, W_LOST_FOUND, W_LOST_ANOTHER],
        );
    }
}

/// §6.4.1 L1628: "A resolution that an earlier reconciliation made stands, and reconciliation
/// records it again in a new registration". The journal loses the registration after the operator
/// resolved the item as not ordered and before the item's home has committed it. The operator knows
/// the resolution from its own record and makes the new registration for it alone, and the item
/// reaches `Resolved` and its compaction, no order ever made: at a recipient without idempotency,
/// where the first resolution needs no loss, and at an idempotent one, where a first loss led to it
/// and a second takes it; and for a key of two items, where the registration carries the other one
/// quarantined while its attempt may still arrive.
#[test]
fn a_resolution_stands_after_a_loss() {
    for recipient in [Recipient::Idempotent, Recipient::NonIdempotent] {
        holds(
            &format!("a resolution stands, two losses, {recipient:?}"),
            Config::new(recipient, vec![effect(0, &[1], None)])
                .with(LOSE, 2)
                .with(PLOST, 1)
                .with(EARLY, 1)
                .with(ELECT, 1),
            None,
            &[W_LOST_AGAIN, W_LOST_FOUND, W_LOST_ANOTHER],
        );
    }
    holds(
        "a resolution stands, two effects",
        Config::new(Recipient::NonIdempotent, vec![effect(0, &[1, 1], None)])
            .with(LOSE, 1)
            .with(HELD, 1)
            .with(EARLY, 1),
        None,
        &[W_LOST_AGAIN, W_LOST_QUARANTINED, W_LOST_REOPENED, W_TWO],
    );
}

// ----- a journal that does not know an item (§6.4.1 L1628) --------------------------------------

/// L1628 at an idempotent recipient, with a change of leader and a lost journal answer: the journal
/// loses the key's registration once, at any point after it took effect. The home never registers
/// the key again on its own; its leader, once a lookup finds the loss, takes the item to
/// `UnresolvedDelivery` from `Registered` or from `Dispatching`, and then reports what it holds
/// unsent and never sends it; the operator's reconciliation makes a new registration that carries
/// it resolved, on the order it finds or, on its finding, as not ordered, or open to one further
/// attempt, which `createIfAbsent` makes safe whatever may still arrive (L1628, L1630); the leader
/// learns each by lookup at the journal (L1624). A `Resolved` item the journal had not acknowledged
/// is carried resolved and compacted once the journal acknowledges it in the new registration, and
/// one whose acknowledgement the leader already held is compacted on that (L1626, L1630).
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

/// L1628 at a recipient without idempotency, with an ambiguous reply and a change of leader: as
/// at an idempotent recipient, except that the operator opens an item to a further attempt under
/// the new registration only on the finding that §6.4.2 L1646 requires before a loss as well: no
/// order at the recipient, and none that can still be dispatched or arrive, none in flight and
/// none that a leader holds unsent and has not reported. Where it cannot yet find that, it
/// records nothing and makes no new registration, and the item stays quarantined (L1628, L1630);
/// the loss meets the journal's own `UnresolvedDelivery`.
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

/// L1628 at a recipient without idempotency where a dispatch may be lost. The fourth draft's
/// proof, that no attempt under the lost registration was dispatched, kept such an item
/// quarantined for ever, row 3 suspended for it. The fifth draft's finding is what the recipient
/// holds, no order, and that nothing can still be dispatched or arrive: the item whose dispatch
/// was lost is opened to a further attempt and resolved, every obligation owed. With a timer that
/// fires while the dispatch is still in flight, reconciliation records nothing until the dispatch
/// is lost, and opens the item then, or resolves it on its order.
#[test]
fn a_lost_registration_whose_dispatch_was_lost() {
    holds(
        "lost registration, a lost dispatch",
        one_item(Recipient::NonIdempotent)
            .with(LOSE, 1)
            .with(PLOST, 1),
        None,
        &[
            W_LOST_AFTER_SENT,
            W_LOST_FOUND,
            W_LOST_ANOTHER,
            W_LOST_WITHHELD,
        ],
    );
    holds(
        "lost registration, a lost dispatch, an early timer",
        one_item(Recipient::NonIdempotent)
            .with(LOSE, 1)
            .with(PLOST, 1)
            .with(EARLY, 1),
        None,
        &[W_LOST_AFTER_SENT, W_LOST_FOUND],
    );
}

/// §6.4.2 L1646 before any loss: a worker of a deposed leader keeps an authorization that the
/// leader held unsent, and sends it after the new leader found the attempt open at the journal
/// and reported it unknown. The operator reconciles the `UnresolvedDelivery` only once nothing
/// can still be dispatched or arrive: it waits for the worker's dispatch, and resolves the item on
/// its order or, the dispatch lost, opens it to a further attempt; the deployment's statement
/// covers the worker (L1646: "for a worker of a deposed leader among them"). After a loss the
/// same finding covers it, as it does without a loss (L1628): reconciliation records nothing
/// while the worker holds its attempt, and resolves the item on the order the worker's dispatch
/// makes.
#[test]
fn a_worker_of_a_deposed_leader() {
    holds(
        "a deposed leader's worker",
        one_item(Recipient::NonIdempotent)
            .with(ELECT, 1)
            .with(WORKER, 1)
            .with(PLOST, 1),
        None,
        &[W_WORKER_LATE, W_UNRESOLVED, W_ANOTHER],
    );
    holds(
        "a deposed leader's worker, a lost registration",
        one_item(Recipient::NonIdempotent)
            .with(ELECT, 1)
            .with(WORKER, 1)
            .with(LOSE, 1),
        None,
        &[W_LOST_REGISTERED, W_LOST_FOUND],
    );
}

/// L1628 for a key with two items (§7.6 L2670's request; without a session, whose reclamation the
/// runs of one item cover), at each recipient, with a change of leader: the journal loses the
/// association of both, each item goes its own way at the home, what the leader holds unsent for it
/// reported once it is `UnresolvedDelivery`, and one reconciliation of the key records the complete
/// association anew with what it found for each (L1630). At a recipient without idempotency with a
/// timer that fires early, the new registration that the resolution of one item makes carries the
/// other quarantined while its dispatch may still arrive, and a later reconciliation, which records
/// its decision there, resolves it on its order or opens it (L1624: "A later reconciliation may
/// resolve an item that an earlier one left quarantined, or open it to a further attempt, once it
/// has the evidence that the earlier one lacked").
#[test]
fn a_lost_registration_of_two_effects_in_one_request() {
    for recipient in [Recipient::Idempotent, Recipient::NonIdempotent] {
        let cfg = Config::new(recipient, vec![effect(0, &[1, 1], None)])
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
    holds(
        "lost registration, two effects, an early timer",
        Config::new(Recipient::NonIdempotent, vec![effect(0, &[1, 1], Some(0))])
            .with(LOSE, 1)
            .with(EARLY, 1),
        None,
        &[W_LOST_QUARANTINED, W_LOST_REOPENED, W_LOST_EVIDENCE],
    );
}

/// L1628 with no reconciliation ever. L2815's scoped progress holds with the journal's loss of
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

/// L2869: a pending outbox item that blocks retirement and session compaction. With the delivery
/// unresolved for ever, the completion is never retired and its session never compacted, and no
/// safety property tells it: the progress check finds it.
#[test]
fn fault_a_pending_item_blocks_retirement() {
    stuck(
        "PendingBlocksRetirement",
        scoped().faulty(Fault::PendingBlocksRetirement),
        &[Owed::Retired(0), Owed::SessionCompacted(0)],
        true,
    );
}

/// L2887: a refusal for the outbox quota at the slot's checks, before the evaluation. The
/// conditional mutation is refused while the quota is full (K), and, with the delivery
/// unresolved for ever, is never decided.
#[test]
fn fault_a_quota_refusal_at_the_slot() {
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

/// A second authorization at a recipient without idempotency (§6.4.2 L1646): an ambiguous reply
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

/// A dispatch before registration (L1610, L2741).
#[test]
fn fault_a_dispatch_before_registration() {
    fails(
        "DispatchBeforeRegistration",
        one_item(Recipient::Idempotent).faulty(Fault::DispatchBeforeRegistration),
        &[B_],
    );
}

/// Compaction before the journal's acknowledgement (§1.5 L886, §6.4.5 L1788).
#[test]
fn fault_compaction_before_acknowledgement() {
    fails(
        "CompactBeforeAcknowledgement",
        one_item(Recipient::Idempotent).faulty(Fault::CompactBeforeAcknowledgement),
        &[C_],
    );
}

/// `UnresolvedDelivery` left without reconciliation (L1624): a blind retry, a second dispatch and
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

/// The quota check skipped (§2.4 L1030, §1.5 L884): at the home, in the drain test; at the group,
/// with two homes (L1026).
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

/// A new leader that takes an open attempt it found at the journal for its own (L1646; §7.6 L2669:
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

/// A reconciliation on a timeout (L1646: "none in flight"): the operator allows another attempt
/// while the first dispatch is in flight, and both arrive.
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

/// §6.4.2 L1646, before any loss: a reconciliation of an `UnresolvedDelivery` that allows a further
/// attempt on a finding of what the recipient holds and what is in flight alone ("What the
/// recipient holds shows the first, and not the second"). A worker of a deposed leader holds
/// attempt 1 unsent; the new leader finds it open at the journal and reports it unknown; the
/// operator finds no order and nothing in flight and allows attempt 2; the worker's attempt 1 is
/// sent beside it, outside its closed authorization, and the two make two orders; or it resolves
/// the item as not ordered, and the worker's attempt makes the order. The same with an attempt that
/// the leader itself holds, its timer fired for it, and has not yet reported.
#[test]
fn fault_a_reconciliation_over_an_attempt_held_unsent() {
    for (name, budgets) in [
        ("a deposed leader's worker", &[ELECT, WORKER][..]),
        ("the leader", &[HELD][..]),
    ] {
        let mut cfg = one_item(Recipient::NonIdempotent).faulty(Fault::ReconcileOverHeldAttempt);
        for &b in budgets {
            cfg = cfg.with(b, 1);
        }
        fails(
            &format!("ReconcileOverHeldAttempt, {name}"),
            cfg,
            &[B_, N_, O_, D_],
        );
    }
}

/// L2872 (§6.4.2 L1648): the operator resolves an item as not ordered on a finding of what the
/// recipient holds alone, and an attempt arrives after it and makes the order that it denies, (D):
/// one in flight when a timer fired early, one that a worker of a deposed leader held unsent, and
/// one that the leader itself held, and sent before its home held the item `UnresolvedDelivery`.
/// After a loss the new registration that carries the item so breaks (D) too, at either kind of
/// recipient: with the first dispatch in flight, sent before the home held the item so or given up
/// by a timer that fired early, and with one that a deposed leader's worker held unsent.
#[test]
fn fault_no_order_resolved_on_what_the_recipient_holds_alone() {
    for (name, recipient, budgets) in [
        ("in flight", Recipient::NonIdempotent, &[EARLY][..]),
        (
            "a deposed leader's worker",
            Recipient::NonIdempotent,
            &[ELECT, WORKER][..],
        ),
        ("the leader", Recipient::NonIdempotent, &[HELD][..]),
        ("lost", Recipient::NonIdempotent, &[LOSE][..]),
        ("lost, idempotent", Recipient::Idempotent, &[LOSE][..]),
        (
            "lost, in flight, idempotent",
            Recipient::Idempotent,
            &[LOSE, EARLY][..],
        ),
        (
            "lost, a deposed leader's worker, idempotent",
            Recipient::Idempotent,
            &[LOSE, ELECT, WORKER][..],
        ),
    ] {
        let mut cfg = one_item(recipient).faulty(Fault::NoOrderOnRecipientAlone);
        for &b in budgets {
            cfg = cfg.with(b, 1);
        }
        fails(&format!("NoOrderOnRecipientAlone, {name}"), cfg, &[D_]);
    }
}

/// L2874 (§6.4.1 L1628): the operator resolves an item as not ordered, its finding made, and the
/// journal loses the registration, that resolution with it, before the item's home has committed
/// it. The home holds the item `UnresolvedDelivery`, and the recipient no order, as if nothing had
/// been decided. An operator that keeps no record of its own resolutions and goes by its finding
/// alone opens the item to a further attempt under the new registration, (A), which makes the order
/// that it had denied, (D), while a leader that learned the resolution before the loss commits it,
/// (L). A resolution on an order needs no record: the order is found again. At an idempotent
/// recipient, where only a loss leads to such a resolution, a second loss takes it.
#[test]
fn fault_a_resolution_of_no_order_forgotten_after_a_loss() {
    for (recipient, losses) in [(Recipient::NonIdempotent, 1), (Recipient::Idempotent, 2)] {
        fails(
            &format!("NoOrderForgotten, {recipient:?}"),
            one_item(recipient)
                .with(LOSE, losses)
                .with(PLOST, 1)
                .faulty(Fault::NoOrderForgotten),
            &[A_, D_, L_],
        );
    }
}

/// L2875 (§6.4.1 L1628, L1630): an operator that records a resolution which stands from before the
/// loss again in no new registration. For a key of one item it never makes one, and the item stays
/// `UnresolvedDelivery` for good: nothing breaks, and the progress check finds row 3 undischarged.
/// At an idempotent recipient, where only a loss leads to a resolution, after a second loss.
#[test]
fn fault_a_standing_resolution_not_recorded_again() {
    for (recipient, losses) in [(Recipient::NonIdempotent, 1), (Recipient::Idempotent, 2)] {
        stuck(
            &format!("NoRegistrationForARecord, {recipient:?}"),
            one_item(recipient)
                .with(LOSE, losses)
                .with(PLOST, 1)
                .faulty(Fault::NoRegistrationForARecord),
            &[Owed::Compacted(0)],
            true,
        );
    }
}

/// L2876 (§6.4.1 L1628, §6.4.2 L1648): at an idempotent recipient a first loss leads to a
/// reconciliation that opens the item to a further attempt with attempt 1 still in flight, which
/// idempotency makes safe and which answers nothing; after a second loss an operator that leaves
/// attempt 1 out of its finding, as answered, resolves the item as not ordered, and attempt 1
/// arrives and makes the order (D). At a recipient without idempotency each decision but on an
/// order rests on the finding, and the same operator breaks nothing.
#[test]
fn fault_an_attempt_let_stand_on_idempotency_left_out_of_the_finding() {
    let cfg = |recipient| {
        one_item(recipient)
            .with(LOSE, 2)
            .with(EARLY, 1)
            .with(PLOST, 1)
            .faulty(Fault::AnsweredLeftOut)
    };
    fails("AnsweredLeftOut", cfg(Recipient::Idempotent), &[D_]);
    let found = safety(cfg(Recipient::NonIdempotent));
    assert!(
        found.broken.is_empty(),
        "AnsweredLeftOut without idempotency: {:?}\n{}",
        found.broken,
        found.paths.join("\n")
    );
}

/// L2873 (§6.4.2 L1648): a leader holds an attempt unsent when its item enters
/// `UnresolvedDelivery`, reports it to reconciliation, and still sends it, (H). The operator, on
/// that report, opens the item to a further attempt, and the withheld one arrives beside it, a
/// second order; or it resolves the item as not ordered, and the withheld one makes the order that
/// this denies. Where the operator finds and decides in one step, the send that does the harm comes
/// after its decision, whether the leader has learned it or not, and so outside the authorization
/// that this closed, (B); one that comes before it is seen in flight. Where the two are apart, a
/// send between them, before any answer and under an open authorization, does it too: the operator
/// has relied on the report. At an idempotent recipient, after a loss, the attempt makes no second
/// order, and makes the one that the operator denied.
#[test]
fn fault_a_send_of_an_attempt_given_up() {
    let cfg = one_item(Recipient::NonIdempotent)
        .with(HELD, 1)
        .faulty(Fault::SendGivenUp);
    fails("SendGivenUp", cfg.clone(), &[H_, B_, N_, O_, D_]);
    let apart = cfg.clone().apart();
    fails(
        "SendGivenUp, the finding apart",
        apart.clone(),
        &[H_, B_, N_, O_, D_],
    );
    assert!(
        !safety(cfg).witnessed.contains(&W_TWO_OPEN),
        "found and decided in one step, two orders need a send after the answer"
    );
    assert!(
        safety(apart).witnessed.contains(&W_TWO_OPEN),
        "found and decided in two steps, a send before the answer makes a second order"
    );
    fails(
        "SendGivenUp, lost, idempotent",
        one_item(Recipient::Idempotent)
            .with(LOSE, 1)
            .faulty(Fault::SendGivenUp),
        &[H_, B_, D_],
    );
}

/// Each item registered on its own (L1604): the journal holds an association that is not the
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

/// A journal that accepts a replacement association for a journaled key (L1606, §7.6 L2671).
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

/// Outbox items charged to the general budget (§2.4 L1014–L1017, L1031): with the delivery
/// unresolved for ever, the read, the retry and work without effects are refused for good, and no
/// safety property tells it (L2815).
#[test]
fn fault_no_isolation_of_the_outbox() {
    stuck(
        "NoIsolation",
        scoped().faulty(Fault::NoIsolation),
        &[Owed::Read, Owed::Lookup, Owed::Decided(2), Owed::Decided(3)],
        true,
    );
}

/// L1628: a home that registers again on its own a key whose registration the journal lost. At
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

/// L1630: a home that compacts a `Resolved` item on no evidence, once the journal has lost its
/// registration before it acknowledged the resolution ("compacted once the journal acknowledges
/// it in the new registration").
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

/// L1630 of the sixth draft: an operator that gives a `Resolved` item of a lost registration
/// compaction evidence of its own, with no new registration (the fifth draft's "evidence that
/// reconciliation gives in place of the journal's", which the sixth removed), and a leader that
/// compacts it on that, without the journal's acknowledgement in a new registration.
#[test]
fn fault_compaction_on_evidence_outside_the_journal() {
    fails(
        "EvidenceOutsideTheJournal",
        one_item(Recipient::Idempotent)
            .with(LOSE, 1)
            .faulty(Fault::EvidenceOutsideTheJournal),
        &[C_],
    );
}

/// L1628, §6.4.2 L1646: a reconciliation that opens an item to a further attempt under a new
/// registration at a recipient without idempotency on no finding: with the first dispatch in
/// flight after a timer that fired early, or with its order made, and both arrive.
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

/// L2871 (§6.4.1 L1628, §6.4.2 L1646): a new registration at a recipient without idempotency on
/// a finding of what the recipient holds and what is in flight alone, and not that no attempt
/// authorized under the lost registration can still be dispatched, which the journal no longer
/// shows. A new leader finds attempt 1 open and unresolved, a reconciliation allows attempt 2,
/// which the leader gets and has not yet sent (nor found the loss) when the journal loses the
/// key; the new registration opens the item to attempt 3, where the correct one carries it
/// quarantined, and the two dispatches make two orders.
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

/// L2877 (§6.4.1 L1624): an attempt authorized for an item that its home still holds `Pending`,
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

/// L1628: a leader that finds the registration lost while it holds an authorization of it unsent
/// takes the item to `UnresolvedDelivery`, reports the attempt to reconciliation, and still sends
/// it. The operator, on that report, finds no order and nothing that can still be dispatched or
/// arrive, and opens the item to a further attempt under the new registration, beside which the
/// withheld one arrives, or resolves it as not ordered. It is L2873's fault where the item is
/// unresolved by a loss, and breaks what that breaks.
#[test]
fn fault_a_send_after_the_loss_was_found() {
    fails(
        "SendAfterLoss",
        one_item(Recipient::NonIdempotent)
            .with(LOSE, 1)
            .faulty(Fault::SendAfterLoss),
        &[H_, B_, N_, O_, D_],
    );
}

/// §6.4.1 L1630: a new registration that does not carry each item's state as reconciliation
/// found it records an item it found resolved, its order at the recipient, as registered; the
/// journal authorizes an attempt for it, (A), and at a recipient without idempotency the
/// attempt makes a second order.
#[test]
fn fault_a_new_registration_without_the_state_found() {
    fails(
        "RegistrationWithoutState",
        one_item(Recipient::NonIdempotent)
            .with(LOSE, 1)
            .faulty(Fault::RegistrationWithoutState),
        &[A_, N_, O_],
    );
}
