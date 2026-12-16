//! Version 9 of the format (TM6's slice 6h): the outbox lifecycle against the test journal and the
//! test recipient of NonProduction mode (TESSERA v1.6 §6.4.1, §6.4.2, §6.4.5; §1.5 'Retirement
//! releases only the completion record's duties'; §2.4 'Outbox backlog isolation'), judged over
//! the whole history in the order of its events ([`check`]).
//!
//! **What the history shows.** An item is pending from the committed completion that enqueued
//! it (its `effects`, each an item), and its home's `outboxControl` changes take it through the
//! lifecycle of L1606: Pending → Registered → Dispatching (attempt n) → Resolved → compacted,
//! with UnresolvedDelivery beside Dispatching, which "is left only by reconciliation, which either
//! resolves the item or authorizes one further attempt" (L1615). The leader's calls to the journal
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
//!   L1601: "home commit and atomic application → durable registration of complete association");
//! - `dispatching` under attempt n before an `authorize` of the item answered `authorized` with
//!   n, or a `lookup` found n its last attempt ("→ authorized external dispatch"); n above the
//!   item's last attempt;
//! - leaving `unresolvedDelivery`, to `dispatching` or to `resolved`, with no reconciliation of
//!   the item after the authorization of its attempt (L1615, §6.4.2 L1631); and, for a recipient
//!   without idempotency, a further attempt from `dispatching` with none (L1631: "Do not
//!   authorize concurrent or replacement attempts automatically");
//! - `resolved` before a `report` answered `resolved`, a `reconcile` resolved it or a `lookup`
//!   found it resolved; `compacted` before an `acknowledge` answered `acknowledged` (the
//!   compaction evidence) or a `lookup` found it acknowledged;
//! - an item compacted other than from `resolved`: there is no discard (§6.4.5 L1780: "a
//!   committed instruction leaves the outbox only by being resolved"; §1.5: "The item itself is
//!   compacted only under §6.4.1"; §2.4 L1019). The format has no other record that removes an
//!   item, so a discard can show itself only so;
//! - a `register` of other than its key's complete association, the key's effect IDs in ordinal
//!   order (§6.4.1 L1595, L1597; §7.6 L2650: "register the original complete association"), or of
//!   a key no committed completion of the home holds; a call naming an effect ID of no item, or
//!   of another home's;
//! - an attempt authorized for an effect that no registration that took effect holds, once the
//!   effect is resolved, or numbered at or below an attempt the journal had already given or
//!   shown ("one more than the effect's last"); for a recipient without idempotency, attempt n
//!   authorized with fewer than n − 1 reconciliations allowing another (§6.4.2 L1631: "durably
//!   authorize at most one outbound attempt"): a second attempt while one is outstanding, or after
//!   an unknown outcome without a reconciliation;
//! - a dispatch to the recipient that is not under the effect's latest authorization still open:
//!   no authorization answered before it, or one whose attempt a `report` or a reconciliation has
//!   since closed (a blind retry, L1631: "suspends blind retry"); for a recipient without
//!   idempotency, a second call under one attempt that may have made a second order;
//! - from an idempotent recipient (or the defect), a second `created` for one effect ID after a
//!   call that made the order or may have, and an `exists` for an effect ID that no earlier call
//!   created: the defect "seen before create" of §7.6 L2649 shows itself so (§6.4.2 L1623 to
//!   L1629: `createIfAbsent` "atomically creates one durable order or recognizes the same one ...
//!   Writing 'seen' before creating the order is not equivalent");
//! - an op the profile's recipient does not have (`createIfAbsent` from an idempotent recipient
//!   or the defect, `create` from one without idempotency), `crashed` from any but the defect,
//!   and an instruction's `[homeId, revision, ordinal]` that is not its item's (L1619);
//! - in a run whose profile dispatches nothing, any `outboxControl`, journal call or dispatch.
//!
//! The refusal `OutboxBacklogExceeded` is judged by each home's oracle (`Oracle::outbox_refusal`)
//! from what [`Backlog`] gathers of each group's log.

use std::collections::HashMap;

use super::super::history::{
    Body, Dispatch, Entry, Fault, History, ItemState, JournalAnswer, JournalCall, JournalState,
    Key, Oid, OutboxChange, Outcome, RecipientAnswer, RecipientKind, Record, Resolution,
};
use super::{Check, Finding, Verdict};

/// What each group's log shows of its outbox (§2.4 L1021: a home's or its group's quota), by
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
/// completion's revision and the instruction's ordinal (§6.4.1 L1619: `(homeId, home revision,
/// ordinal)`).
#[derive(Clone)]
struct Item {
    home: u64,
    key: Key,
    revision: u64,
    ordinal: u64,
}

/// An item's home-side state as its home's changes have taken it so far (§6.4.1 L1606).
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
    /// A recipient without idempotency: the dispatches under the latest attempt that may have
    /// made an order (any but one answered `unavailable`).
    calls: u32,
    /// An idempotent recipient (or the defect): whether a dispatch made the order or may have.
    ordered: bool,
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
        }
    }

    /// The latest attempt closed by an answer that took effect on attempt `n`.
    fn close(&mut self, n: Option<u64>) {
        if n.is_none() || n == self.latest {
            self.open = false;
        }
    }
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

struct Lifecycle {
    kind: RecipientKind,
    items: HashMap<Oid, Item>,
    /// Each key's complete association at its home: its effect IDs in ordinal order.
    associations: HashMap<(u64, Key), Vec<Oid>>,
    shown: HashMap<Oid, Shown>,
    at_home: HashMap<Oid, HomeItem>,
    v: Verdict,
}

/// The outbox lifecycle of a version 9 history (the module's comment).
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
    let mut l = Lifecycle {
        kind,
        items,
        associations,
        shown: HashMap::new(),
        at_home: HashMap::new(),
        v: Verdict::default(),
    };
    for ev in &h.events {
        match &ev.body {
            Body::Journal { home, call, answer } => l.journal(ev.seq, *home, call, *answer),
            Body::Recipient {
                home,
                create_if_absent,
                effect_id,
                order,
                answer,
            } => l.recipient(
                ev.seq,
                *home,
                *create_if_absent,
                *effect_id,
                *order,
                *answer,
            ),
            Body::Entry(e) => {
                if let Record::OutboxControl { changes } = &e.record {
                    for c in changes {
                        l.change(ev.seq, e, c);
                    }
                }
            }
            _ => {}
        }
    }
    l.v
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

    /// A call to the journal and its answer: checked against what was shown before it, then
    /// recorded.
    fn journal(&mut self, seq: u64, home: Option<u64>, call: &JournalCall, answer: JournalAnswer) {
        if let JournalCall::Register { key, effect_ids } = call {
            let home = home.unwrap_or_default();
            match self.associations.get(&(home, key.clone())) {
                None => {
                    let msg = format!(
                        "home {home}'s leader registers key {key}, of which no committed \
                         completion with instructions is at the home: the order is home commit, \
                         then durable registration of the complete association (§6.4.1 L1601)"
                    );
                    self.reject(Check::Journal, seq, msg);
                }
                Some(ids) if ids != effect_ids => {
                    let msg = format!(
                        "home {home}'s leader registers key {key} with {} effect ID(s) {}, where \
                         its complete association is {} in ordinal order (§6.4.1 L1595, L1597: \
                         the journal registers the complete association; §7.6 L2650)",
                        effect_ids.len(),
                        hexes(effect_ids),
                        hexes(ids)
                    );
                    self.reject(Check::Journal, seq, msg);
                }
                Some(_) => {}
            }
            let took = match answer {
                JournalAnswer::Registered => true,
                JournalAnswer::Fault(f) => took_effect(f),
                _ => false,
            };
            for id in effect_ids {
                let s = self.shown.entry(*id).or_default();
                s.registration |= took;
                if answer == JournalAnswer::Registered {
                    s.registered.push((seq, home, key.clone()));
                }
            }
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
        let kind = self.kind;
        let s = self.shown.entry(id).or_default();
        let mut wrong = Vec::new();
        match (call, answer) {
            (JournalCall::Authorize { .. }, JournalAnswer::Authorized(n)) => {
                if !s.registration {
                    wrong.push(format!(
                        "the journal authorizes attempt {n} of effect ID {id}, which no \
                         registration that took effect holds: the order is durable registration, \
                         then authorized external dispatch (§6.4.1 L1601)"
                    ));
                }
                if let Some(at) = s.resolved.first() {
                    wrong.push(format!(
                        "the journal authorizes attempt {n} of effect ID {id}, resolved at seq \
                         {at}: a resolved effect has no further attempt (§6.4.1 L1606)"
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
                         (§6.4.2 L1631)"
                    ));
                }
                s.authorize(seq, n);
            }
            (JournalCall::Report { attempt, .. }, answer) => {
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
                if closes {
                    s.close(Some(*attempt));
                }
            }
            (JournalCall::Acknowledge { .. }, JournalAnswer::Acknowledged) => {
                s.acknowledged.push(seq);
            }
            (JournalCall::Lookup { .. }, JournalAnswer::State(state, last)) => {
                if state != JournalState::Unknown {
                    s.registration = true;
                    s.looked.push(seq);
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
                        }
                        if state != JournalState::Dispatching {
                            s.close(Some(n));
                        }
                    }
                }
            }
            (JournalCall::Reconcile { resolution, .. }, answer) => {
                let allows = match answer {
                    JournalAnswer::Resolved => {
                        s.resolved.push(seq);
                        Some(Resolution::Resolve)
                    }
                    JournalAnswer::Retryable => Some(Resolution::Another),
                    JournalAnswer::Fault(f) if took_effect(f) => Some(*resolution),
                    _ => None,
                };
                if let Some(r) = allows {
                    s.reconciled.push((seq, r));
                    s.close(None);
                }
            }
            _ => {}
        }
        for msg in wrong {
            self.reject(Check::Journal, seq, msg);
        }
    }

    /// A dispatch to the recipient: checked against the profile, the item and what the journal
    /// has shown of the effect's authorization, then recorded.
    fn recipient(
        &mut self,
        seq: u64,
        home: u64,
        create_if_absent: bool,
        id: Oid,
        order: (u64, u64, u64),
        answer: RecipientAnswer,
    ) {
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
                 format's 'Events'; §7.6 L2649)",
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
                         the completion that enqueued it (§6.4.1 L1619)"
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
        let s = self.shown.entry(id).or_default();
        match (s.latest, s.open) {
            (None, _) => wrong.push(format!(
                "a dispatch of effect ID {id} that no answer of the journal authorized before \
                 it: the order is durable registration, then authorized external dispatch \
                 (§6.4.1 L1601), and each dispatch is under an authorized attempt (the format)"
            )),
            (Some(n), false) => wrong.push(format!(
                "a dispatch of effect ID {id} once its latest attempt {n} is reported or \
                 reconciled, before another is authorized: a dispatch is under the effect's \
                 latest authorization, and uncertainty \"suspends blind retry\" (§6.4.2 L1631)"
            )),
            (Some(_), true) => {}
        }
        if idempotent {
            match answer {
                RecipientAnswer::Created if s.ordered => wrong.push(format!(
                    "a second order created for effect ID {id} by an idempotent recipient, after \
                     a dispatch that made it or may have: createIfAbsent \"atomically creates \
                     one durable order or recognizes the same one\" (§6.4.2 L1625)"
                )),
                RecipientAnswer::Exists if !s.ordered => wrong.push(format!(
                    "exists for effect ID {id}, which no earlier dispatch created: the recipient \
                     marked the ID seen before it created the order, which \"is not \
                     equivalent\" to createIfAbsent (§6.4.2 L1629; §7.6 L2649)"
                )),
                _ => {}
            }
            let ordered = match answer {
                RecipientAnswer::Created | RecipientAnswer::Exists => true,
                RecipientAnswer::Fault(f) => took_effect(f),
                RecipientAnswer::Rejected | RecipientAnswer::Crashed => false,
            };
            s.ordered |= ordered;
        } else if let (Some(n), true) = (s.latest, s.open) {
            if s.calls >= 1 {
                wrong.push(format!(
                    "a second dispatch of effect ID {id} under attempt {n}, to a recipient \
                     without idempotency, after one that made an order or may have: \"durably \
                     authorize at most one outbound attempt\" (§6.4.2 L1631)"
                ));
            }
            if answer != RecipientAnswer::Fault(Fault::Unavailable) {
                s.calls += 1;
            }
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
        let kind = self.kind;
        let empty = Shown::default();
        let s = self.shown.get(&id).unwrap_or(&empty);
        let cur = self.at_home.entry(id).or_insert(HomeItem {
            at: At::Pending,
            last: 0,
            authorized_at: 0,
        });
        let n = c.attempt;
        let from = cur.at;
        let to = c.state.name();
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
                         registration, then authorized dispatch (§6.4.1 L1601)",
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
                        "UnresolvedDelivery is left only by reconciliation (§6.4.1 L1615)"
                    } else {
                        "without recipient idempotency, \"Do not authorize concurrent or \
                         replacement attempts automatically\" (§6.4.2 L1631)"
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
                             (§6.4.1 L1601)"
                        ));
                        cur.authorized_at = seq;
                    }
                }
                cur.last = cur.last.max(n);
            }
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
                         reconciliation resolved it (§6.4.1 L1606)"
                    ));
                }
                at_last(&mut wrong, cur.last);
            }
            (At::Unresolved(_), ItemState::Resolved) => {
                if !s.reconciled_after(cur.authorized_at, Resolution::Resolve) {
                    wrong.push(format!(
                        "resolved from unresolvedDelivery with no reconciliation resolving it \
                         after the authorization of attempt {}: UnresolvedDelivery is left only \
                         by reconciliation (§6.4.1 L1615)",
                        cur.last
                    ));
                }
                at_last(&mut wrong, cur.last);
            }
            (At::Resolved, ItemState::Compacted) => {
                if s.acknowledged.is_empty() {
                    wrong.push(format!(
                        "compacted before an acknowledge of effect ID {id} was answered \
                         acknowledged, the journal's compaction evidence (§6.4.5; the format)"
                    ));
                }
                at_last(&mut wrong, cur.last);
            }
            (from, ItemState::Compacted) => wrong.push(format!(
                "compacted while {}: there is no discard, and a committed instruction leaves \
                 the outbox only by being resolved (§6.4.5 L1780; §1.5: \"The item itself is \
                 compacted only under §6.4.1\")",
                from.name()
            )),
            (from, _) => wrong.push(format!(
                "{to} from {}, which the lifecycle does not allow: Pending → Registered → \
                 Dispatching → Resolved → compacted, UnresolvedDelivery beside Dispatching \
                 (§6.4.1 L1606)",
                from.name()
            )),
        }
        if cur.at != At::Compacted {
            cur.at = At::of(c.state, n);
        }
        let home = e.home;
        for msg in wrong {
            let msg = format!("home {home}, effect ID {id}: {msg}");
            self.reject(Check::Outbox, seq, msg);
        }
    }
}

fn hexes(ids: &[Oid]) -> String {
    let all: Vec<String> = ids.iter().map(Oid::hex).collect();
    format!("[{}]", all.join(", "))
}
