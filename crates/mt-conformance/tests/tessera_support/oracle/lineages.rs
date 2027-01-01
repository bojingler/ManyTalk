//! Version 13 of the format (TM9): a history of several recovery lineages (TESSERA v1.6 §6.4.3,
//! §6.4.4, §2.3 'Across a restoration', §1.4 'What a restored table does not determine'), and what
//! the administrator decided for the edition after 18 (findings 42 to 50).
//!
//! **What the history shows.** It holds the whole committed log of every group of every lineage, so
//! what each lineage carried out is known: [`Ran`] is every completion of a home in the lineages
//! before. A restored group began with the state that another had at a position of its log. The
//! history of a lineage is therefore the inherited part of each home's log followed by the
//! lineage's own events ([`check`]), and the oracle of [`super::check_group`] judges it as it
//! judges any: a home's revisions go on, its completions, retirements, compactions, credited time
//! and kept state are those of the position. The inherited entries stand at `seq` 0, before every
//! event of the lineage, and what is found there is dropped, since the earlier lineage's own judgement
//! holds it. What does not go on is the allocation ([`Oracle::cross`]).
//!
//! **What the entries do not show is when they committed.** An entry is written once it is known
//! committed, which may be at the end of the run. What a home may say at a time is therefore judged by
//! the identity authority's events, which have their time: no home holds its `fence` before the
//! authority fenced the lineage before, and none is in service before the authority said so. An
//! answer that names a position is judged by the log besides. A refusal or an unknown outcome in
//! between, when the authority had declared the return to service and the home had perhaps not
//! committed it, is taken.
//!
//! Each rule stands at the function that checks it.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};

use super::super::history::{
    Began, Binding, Body, EffectRecord, Entry, Event, GroupSpec, Header, History, Initial,
    JournalAnswer, JournalCall, Key, Observation, Oid, Op, Outcome, RangeKind, Record, Response,
    Step, UNRECONCILED, hex,
};
use super::super::sha384::sha384;
use super::super::tce::{self, Tce};
use super::shop2::{Kept, NodeKey, Target, World};
use super::{
    Check, Completion, Disposition, Earlier, End, Finding, Oracle, Reserved, State, Status,
    Verdict, check_group, describe, holds, ids_of, kind_name, less, outbox, record_type, within,
};

/// A fence that the identity authority recorded: every session up to `up_to` that no fence before
/// it holds was issued in `lineage`. `session` is the `S_fence` as the event gives it.
#[derive(Clone, Copy)]
pub(super) struct Fenced {
    lineage: u64,
    session: u64,
    up_to: u64,
    by: u64,
    seq: u64,
}

/// The identity authority's steps, in order, with the first lineage of the history.
struct Steps {
    first: u64,
    fences: Vec<Fenced>,
    /// Each return to service: the lineage, its event's `seq` and its `time`.
    service: Vec<(u64, u64, Option<u64>)>,
}

/// A part of a home's log that one lineage wrote: from its entry `at` on, after revision `began`.
#[derive(Clone)]
pub(super) struct Segment {
    at: usize,
    began: u64,
    lineage: u64,
    /// The home began here with another group's state, and this is not the history's first lineage.
    restored: bool,
    /// A group of an earlier lineage has the home too: with `restored`, or lost with that lineage and
    /// begun anew here. Only without one is it new, and its table complete for the sessions of
    /// before (§6.4.3: "That home did not exist in the old lineage").
    known: bool,
    later: bool,
    /// The index of the position that the group began from; `None` for one that began with nothing.
    /// It is the cut of the group's first checkpoint. Every home of such a group records its `fence`
    /// and its `inService`, dispatches nothing, and names lineages beside its answers, one created
    /// there too; the format has the records "in a restored group alone", so a home of a later
    /// lineage's other groups holds the fence from its creation on (§6.4.3: "at `HomeCreate`").
    from: Option<u64>,
    /// The first reservations of its allocation in the lineage.
    oids: (u64, u64),
    effect_ids: (u64, u64),
    /// Every fence before the lineage.
    fences: Vec<Fenced>,
}

/// A completion of the home in an earlier lineage.
#[derive(Clone)]
struct Ran {
    lineage: u64,
    revision: u64,
    key: Key,
    digest: Option<Vec<u8>>,
    binding: Binding,
    outcome: Outcome,
    effects: Vec<EffectRecord>,
}

/// What a `late` entry adds to a completion: the lineage that completed the key with the revision
/// there, the receipt of then, and the lineage and revision of the finding.
pub(super) struct LateAt {
    pub completed: (u64, u64),
    receipt: Vec<u8>,
    found: (u64, u64),
}

/// What one home's oracle needs of the lineages before its own, and of the identity authority.
pub(super) struct Past {
    lineage: u64,
    segments: Vec<Segment>,
    fences: Vec<Fenced>,
    newest: u64,
    /// The `seq` of the fence that this lineage took the place of, of its return to service, and
    /// of the first return to service of a later lineage, with that lineage.
    fenced_at: Option<u64>,
    service_at: Option<u64>,
    ended: Option<(u64, u64)>,
    ran: Vec<Ran>,
    /// The first receipt that a caller got of each key from a machine of an earlier lineage.
    pub receipts: HashMap<Key, (u64, Vec<u8>)>,
    pub earlier: Earlier,
    /// After each inherited entry the home's state, and the outcome of each key it completed, as
    /// the earlier lineage's oracle computed them.
    pub states: Vec<State>,
    outcomes: HashMap<Key, Outcome>,
    /// The OIDs of objects of inherited graphs that an earlier lineage's results named.
    names: Vec<(NodeKey, Oid)>,
}

/// A range reserved to a home in some lineage, `seq` its event's or the entry's that installed it.
struct Range {
    home: u64,
    lineage: u64,
    kind: RangeKind,
    number: u64,
    range: (u64, u64),
    seq: Option<u64>,
}

/// A judged lineage: each of its homes at the end of its log, and the objects its results named.
type Ended = (HashMap<u64, End>, BTreeMap<NodeKey, Oid>);

fn finding(check: Check, seq: Option<u64>, message: String) -> Finding {
    Finding {
        check,
        seq,
        message,
    }
}

impl Steps {
    /// The steps of the history, each checked against those before it (§6.4.3, the procedure's
    /// steps 2 and 6; §6.4.1): the lineage that serves is fenced, once, by a later one, with a
    /// session fence that does not fall ("only increases"); and the return to service is of the
    /// lineage that took the last one's place, once.
    fn of(h: &History, v: &mut Verdict) -> Steps {
        let lineages: BTreeSet<u64> = h.header.groups.iter().map(|g| g.lineage).collect();
        let mut s = Steps {
            first: lineages.first().copied().unwrap_or(1),
            fences: Vec::new(),
            service: Vec::new(),
        };
        for ev in &h.events {
            let Body::Lineage(step) = &ev.body else {
                continue;
            };
            let newest = s.newest();
            let mut wrong = None;
            match *step {
                Step::Fenced {
                    lineage,
                    session,
                    by,
                } => {
                    let last = s.fences.last().map_or(0, |f| f.up_to);
                    if lineage != newest || by <= lineage {
                        wrong = Some(format!(
                            "lineage {lineage} is fenced and lineage {by} takes its place, where \
                             lineage {newest} is the one to be fenced, once, by a later one: a \
                             restoration creates a new recovery lineage (§6.4.3)"
                        ));
                    } else {
                        if session < last {
                            wrong = Some(format!(
                                "lineage {lineage} is fenced at session {session}, below the fence \
                                 {last} before it: session IDs are issued in increasing order, and \
                                 S_fence \"only increases\" (§6.4.3 'The session fence')"
                            ));
                        }
                        s.fences.push(Fenced {
                            lineage,
                            session,
                            up_to: session.max(last),
                            by,
                            seq: ev.seq,
                        });
                    }
                }
                Step::InService { lineage } => {
                    if s.fences.is_empty() || lineage != newest {
                        wrong = Some(format!(
                            "lineage {lineage} returns to service, where {}: the recovered \
                             baseline is declared of the lineage that takes a fenced one's place \
                             (§6.4.3 steps 2 and 6)",
                            match s.fences.last() {
                                Some(f) =>
                                    format!("lineage {} takes lineage {}'s", f.by, f.lineage),
                                None => "no lineage is fenced yet".to_string(),
                            }
                        ));
                    } else if s.service.iter().any(|x| x.0 == lineage) {
                        wrong = Some(format!(
                            "lineage {lineage} returns to service again (§6.4.3 step 6)"
                        ));
                    } else {
                        s.service.push((lineage, ev.seq, ev.time));
                    }
                }
            }
            if let Some(msg) = wrong {
                v.rejections
                    .push(finding(Check::Lineage, Some(ev.seq), msg));
            }
        }
        s
    }

    fn newest(&self) -> u64 {
        self.fences.last().map_or(self.first, |f| f.by)
    }

    fn before(&self, lineage: u64) -> Vec<Fenced> {
        let earlier = |f: &&Fenced| f.lineage < lineage;
        self.fences.iter().filter(earlier).copied().collect()
    }
}

/// The history of each lineage in turn, the earliest first, judged by [`check_group`]; and what
/// binds them: the header's `from`, the numbers of connections, the reservations and the IDs given
/// out across lineages, the outbox's lifecycle over the whole history, and that nothing is
/// dispatched after a return to service.
pub(super) fn check(h: &History) -> Verdict {
    let mut top = Oracle::new(h);
    if !top.profile() {
        return top.v;
    }
    let mut v = Verdict::default();
    let steps = Steps::of(h, &mut v);
    let mut groups: Vec<&GroupSpec> = h.header.groups.iter().collect();
    groups.sort_by_key(|g| (g.lineage, g.group));
    let own = route(h, &groups, &mut v);
    let Some(begun) = begin(&groups, &own, &steps, &mut v) else {
        return v;
    };
    let ran = carried_out(h, &groups, &own);
    let receipts = receipts(h, &own.events);
    let ranges = ranges(&groups, &own, h);
    reserved_once(&ranges, &mut v);
    given_out_once(&groups, &own, &mut v);
    let mut ends: HashMap<u64, Ended> = HashMap::new();
    let lineages: BTreeSet<u64> = groups.iter().map(|g| g.lineage).collect();
    for &lineage in &lineages {
        let here: Vec<&GroupSpec> = groups
            .iter()
            .filter(|g| g.lineage == lineage)
            .copied()
            .collect();
        let cut = |home: u64| -> u64 {
            here.iter()
                .find_map(|g| begun.segments.get(&(g.group, home)))
                .and_then(|s| s.last())
                .map_or(0, |s| s.began)
        };
        let mut pasts: BTreeMap<u64, Past> = BTreeMap::new();
        for g in &here {
            for spec in &g.homes {
                let segments = begun.segments[&(g.group, spec.home)].clone();
                let last = segments.last().expect("a home's own segment");
                let before = g
                    .from
                    .filter(|_| last.restored)
                    .and_then(|f| groups.iter().find(|o| o.group == f.group))
                    .and_then(|o| ends.get(&o.lineage));
                let (mut states, mut outcomes, mut names) =
                    (Vec::new(), HashMap::new(), Vec::new());
                if let Some((homes, named)) = before {
                    let end = &homes[&spec.home];
                    let inherited = end.states.iter().skip(1).take(last.at);
                    states = inherited
                        .map(|st| without_later_objects(st, spec.home, &cut, named))
                        .collect();
                    outcomes = end.outcomes.clone();
                    names = named
                        .iter()
                        .filter(|(n, _)| !n.path.is_empty() && n.home == spec.home)
                        .filter(|(n, _)| n.revision <= last.began)
                        .map(|(n, oid)| (n.clone(), *oid))
                        .collect();
                }
                let earlier = |x: &&Range| x.home == spec.home && x.lineage < lineage;
                let held = begun.held.get(&(g.group, spec.home)).cloned();
                let held = held.unwrap_or_default();
                let unseen = ranges
                    .iter()
                    .filter(earlier)
                    .filter(|x| x.kind == RangeKind::Oids && !held.contains(&x.range))
                    .map(|x| x.range)
                    .collect();
                let home_ran = ran.get(&spec.home).into_iter().flatten();
                pasts.insert(
                    spec.home,
                    Past {
                        lineage,
                        fences: steps.fences.clone(),
                        newest: steps.newest(),
                        fenced_at: steps
                            .fences
                            .iter()
                            .rfind(|f| f.by == lineage)
                            .map(|f| f.seq),
                        service_at: steps.service.iter().find(|s| s.0 == lineage).map(|s| s.1),
                        ended: steps
                            .service
                            .iter()
                            .find(|s| s.0 > lineage)
                            .map(|s| (s.0, s.1)),
                        ran: home_ran.filter(|r| r.lineage < lineage).cloned().collect(),
                        receipts: receipts
                            .iter()
                            .filter(|(n, l, _, _, _)| *n == spec.home && *l < lineage)
                            .rev()
                            .map(|(_, _, seq, key, bytes)| (key.clone(), (*seq, bytes.clone())))
                            .collect(),
                        earlier: Earlier {
                            began: last.began,
                            held,
                            unseen,
                        },
                        segments,
                        states,
                        outcomes,
                        names,
                    },
                );
            }
        }
        let found = check_group(&of_lineage(h, lineage, &here, &begun, &own), Some(&pasts));
        v.rejections.extend(found.v.rejections);
        v.notes.extend(found.v.notes);
        ends.insert(lineage, (found.ends, found.names));
    }
    let found = outbox::check(h);
    v.rejections.extend(found.rejections);
    v.notes.extend(found.notes);
    nothing_dispatched_after(h, &steps, &own, &mut v);
    let mut once = HashSet::new();
    v.rejections
        .retain(|f| once.insert((f.check, f.seq, f.message.clone())));
    v
}

/// Each event's lineage, and each group's own log.
struct Own<'h> {
    /// The lineage whose history an event belongs to; `None` for one of the whole history, one that
    /// names what the header does not list, and an entry that changed nothing.
    events: Vec<Option<u64>>,
    logs: HashMap<u64, Vec<(u64, &'h Entry)>>,
    /// The group and the position of each entry that changed nothing.
    idle: HashSet<(u64, u64, u64)>,
}

/// The lineage of each event: an invocation's as it says, a reply's its invocation's, an entry's and
/// a reservation's its group's. "A connection's number is used once in the whole history", so one
/// that reached the machines of two lineages is two. A `fence` or an `inService` that a home has
/// committed already "changes nothing": the entry stands at its index and leaves the home's
/// revision, and is taken out here, so that every entry of a home's history advances it by one.
fn route<'h>(h: &'h History, groups: &[&GroupSpec], v: &mut Verdict) -> Own<'h> {
    let mut own = Own {
        events: Vec::with_capacity(h.events.len()),
        logs: groups.iter().map(|g| (g.group, Vec::new())).collect(),
        idle: HashSet::new(),
    };
    let mut open: HashMap<(u64, &str), VecDeque<Option<u64>>> = HashMap::new();
    let mut connections: HashMap<u64, u64> = HashMap::new();
    let mut revisions: HashMap<(u64, u64), u64> = HashMap::new();
    let mut reject = |check: Check, seq: u64, msg: String| {
        v.rejections.push(finding(check, Some(seq), msg));
    };
    for ev in &h.events {
        let seq = ev.seq;
        let lineage = match &ev.body {
            Body::Invoke {
                connection,
                attempt,
                home,
                lineage,
                ..
            } => {
                let (home, lineage) = (home.unwrap_or_default(), lineage.unwrap_or_default());
                let known = groups
                    .iter()
                    .any(|g| g.lineage == lineage && g.homes.iter().any(|s| s.home == home));
                if !known {
                    let msg = format!(
                        "an invocation addressed to home {home} of lineage {lineage}, of which \
                         the header lists no group"
                    );
                    reject(Check::Delivery, seq, msg);
                }
                let first = *connections.entry(*connection).or_insert(lineage);
                if known && first != lineage {
                    let msg = format!(
                        "connection {connection} reaches a machine of lineage {lineage}, after one \
                         of lineage {first}: a connection's number is used once in the whole \
                         history (the format, version 13)"
                    );
                    reject(Check::Delivery, seq, msg);
                }
                let to = known.then_some(lineage);
                open.entry((*connection, attempt.as_str()))
                    .or_default()
                    .push_back(to);
                to
            }
            Body::Reply {
                connection,
                attempt,
                ..
            } => match open
                .get_mut(&(*connection, attempt.as_str()))
                .and_then(VecDeque::pop_front)
            {
                Some(to) => to,
                None => {
                    let msg = format!(
                        "a reply on connection {connection} for attempt {attempt}, which no \
                         unanswered delivery carried there (§1.4: each connection carries the \
                         response to its own delivery)"
                    );
                    reject(Check::Delivery, seq, msg);
                    None
                }
            },
            Body::Reservation { home, group, .. } => {
                let of = groups.iter().find(|g| Some(g.group) == *group);
                if of.is_none_or(|g| g.homes.iter().all(|s| s.home != *home)) {
                    let msg = format!(
                        "a reservation to home {home} of group {}, which the header does not list",
                        group.unwrap_or_default()
                    );
                    reject(Check::Reservation, seq, msg);
                    None
                } else {
                    of.map(|g| g.lineage)
                }
            }
            Body::Entry(e) => {
                let group = e.group.unwrap_or_default();
                match groups.iter().find(|g| g.group == group) {
                    None => {
                        let msg = format!(
                            "an entry of group {group}, which the header's groups do not list (the \
                             format, 'Several groups')"
                        );
                        reject(Check::LogOrder, seq, msg);
                        None
                    }
                    Some(g) => {
                        let log = own.logs.get_mut(&group).expect("a listed group");
                        let again = matches!(
                            e.record,
                            Record::SessionFence { .. } | Record::ReturnToService { .. }
                        ) && revisions.get(&(group, e.home)) == Some(&e.revision)
                            && log
                                .iter()
                                .any(|(_, x)| x.home == e.home && x.record == e.record);
                        revisions.insert((group, e.home), e.revision);
                        if again {
                            own.idle.insert((group, e.index, e.term));
                            None
                        } else {
                            log.push((seq, e));
                            Some(g.lineage)
                        }
                    }
                }
            }
            Body::Dropped { .. }
            | Body::Fault
            | Body::Lineage(_)
            | Body::Journal { .. }
            | Body::Recipient { .. } => None,
        };
        own.events.push(lineage);
    }
    own
}

/// What each group began with.
struct Begun<'h> {
    /// The inherited part of a group's log: the entries of the homes that it restores, in order.
    inherited: HashMap<u64, Vec<&'h Entry>>,
    /// A home's segments, by group and home, the last one the group's own.
    segments: HashMap<(u64, u64), Vec<Segment>>,
    /// The ranges of OIDs that a restored home's inherited state holds.
    held: HashMap<(u64, u64), Vec<(u64, u64)>>,
    /// The starting state of the home's operation specification, from where its log began.
    initial: HashMap<(u64, u64), Initial>,
}

/// Where each group begins, by the header and the log of the group it names, in the order of the
/// lineages; `None` where the header is not true of them, and nothing can be judged. The position is
/// an entry of that group's log, at or after its own beginning; a home's `initial` is `null` exactly
/// where that log had created it by there; and a restored home runs the operation specification it
/// ran. "The entries of a restored group begin at the index after the position's, in terms not below
/// the position's": the terms are judged with the inherited log before them.
fn begin<'h>(
    groups: &[&'h GroupSpec],
    own: &Own<'h>,
    steps: &Steps,
    v: &mut Verdict,
) -> Option<Begun<'h>> {
    let mut b = Begun {
        inherited: HashMap::new(),
        segments: HashMap::new(),
        held: HashMap::new(),
        initial: HashMap::new(),
    };
    let mut wrong: Vec<String> = Vec::new();
    for g in groups {
        let mut inherited: Vec<&'h Entry> = Vec::new();
        let source = g
            .from
            .and_then(|f| groups.iter().find(|o| o.group == f.group).map(|o| (f, *o)));
        if let Some((Began { group, index, term }, o)) = source {
            let whole = b.inherited[&group].iter().copied();
            let whole = whole.chain(own.logs[&group].iter().map(|(_, e)| *e));
            inherited = whole.filter(|e| e.index <= index).collect();
            let begins = o.from.map_or((0, 0), |f| (f.index, f.term));
            let at = inherited.last().map_or(begins, |e| (e.index, e.term));
            let there = at == (index, term) || own.idle.contains(&(group, index, term));
            if index < begins.0 || !there {
                wrong.push(format!(
                    "group {} began from group {group} at the position [{index}, {term}], which its \
                     log does not hold",
                    g.group
                ));
            }
            if let Some((seq, e)) = own.logs[&g.group].first()
                && e.index != index + 1
            {
                let msg = format!(
                    "group {} began at the position [{index}, {term}], and its first entry has \
                     index {}: a restored group's entries begin at the next one (the format, version \
                     13)",
                    g.group, e.index
                );
                v.rejections.push(finding(Check::LogOrder, Some(*seq), msg));
            }
        }
        for spec in &g.homes {
            let at = (g.group, spec.home);
            let mine: Vec<&Entry> = inherited
                .iter()
                .filter(|e| e.home == spec.home)
                .copied()
                .collect();
            let created = mine
                .iter()
                .any(|e| matches!(e.record, Record::HomeCreate { .. }));
            if created != (spec.initial == Initial::Inherited) {
                wrong.push(format!(
                    "home {} of group {} {}: its \"initial\" is null exactly where the group it \
                     began from had created it by the position (the format, version 13)",
                    spec.home,
                    g.group,
                    if created {
                        "has an \"initial\", though the group it began from had created it"
                    } else {
                        "has none, though no group had created it"
                    }
                ));
                continue;
            }
            let mut segments = Vec::new();
            let mut initial = spec.initial.clone();
            if created && let Some((f, o)) = source {
                let Some(ran) = o.homes.iter().find(|s| s.home == spec.home) else {
                    wrong.push(format!(
                        "home {} of group {} began in group {}, which does not list it",
                        spec.home, g.group, f.group
                    ));
                    continue;
                };
                segments = b.segments[&(f.group, spec.home)].clone();
                initial = b.initial[&(f.group, spec.home)].clone();
                if ran.operations != spec.operations {
                    wrong.push(format!(
                        "home {} runs {:?} in group {}, and ran another operation specification \
                         in group {}",
                        spec.home, spec.operations, g.group, f.group
                    ));
                }
                let mut held: Vec<(u64, u64)> = segments.iter().map(|s| s.oids).collect();
                held.extend(mine.iter().filter_map(|e| match e.record {
                    Record::RangeReservation {
                        kind: RangeKind::Oids,
                        range,
                        ..
                    } => Some(range),
                    _ => None,
                }));
                b.held.insert(at, held);
            }
            segments.push(Segment {
                at: if created { mine.len() } else { 0 },
                began: if created {
                    mine.last().map_or(0, |e| e.revision)
                } else {
                    0
                },
                lineage: g.lineage,
                restored: created,
                known: created
                    || groups.iter().any(|o| {
                        o.lineage < g.lineage && o.homes.iter().any(|s| s.home == spec.home)
                    }),
                later: g.lineage > steps.first,
                from: g.from.map(|f| f.index),
                oids: spec.oids,
                effect_ids: spec.effect_ids,
                fences: steps.before(g.lineage),
            });
            b.segments.insert(at, segments);
            b.initial.insert(at, initial);
        }
        inherited.retain(|e| {
            b.segments
                .get(&(g.group, e.home))
                .is_some_and(|s| s.last().is_some_and(|s| s.restored))
        });
        b.inherited.insert(g.group, inherited);
        if !wrong.is_empty() {
            let found = wrong.into_iter().map(|m| finding(Check::Header, None, m));
            v.rejections.extend(found);
            return None;
        }
    }
    Some(b)
}

/// The history of one lineage: its groups, each home with the starting state its log began from, and
/// its events, before which stand the entries that its groups inherited, at `seq` 0.
fn of_lineage(h: &History, lineage: u64, here: &[&GroupSpec], begun: &Begun, own: &Own) -> History {
    let mut events: Vec<Event> = Vec::new();
    let mut groups: Vec<GroupSpec> = Vec::new();
    for g in here {
        let mut spec = (*g).clone();
        for s in &mut spec.homes {
            s.initial = begun.initial[&(g.group, s.home)].clone();
        }
        groups.push(spec);
        events.extend(begun.inherited[&g.group].iter().map(|e| Event {
            seq: 0,
            time: None,
            line: 0,
            body: Body::Entry(Entry {
                group: Some(g.group),
                ..(*e).clone()
            }),
        }));
    }
    groups.sort_by_key(|g| g.group);
    let mine = h.events.iter().zip(&own.events);
    events.extend(
        mine.filter(|(_, to)| **to == Some(lineage))
            .map(|(ev, _)| ev.clone()),
    );
    History {
        header: Header {
            groups,
            ..h.header.clone()
        },
        events,
    }
}

/// Every completion of each home, by the lineage whose log holds it, the earliest first.
fn carried_out(h: &History, groups: &[&GroupSpec], own: &Own) -> HashMap<u64, Vec<Ran>> {
    let mut out: HashMap<u64, Vec<Ran>> = HashMap::new();
    for g in groups {
        for (_, e) in &own.logs[&g.group] {
            if let Record::MutationCompletion {
                key,
                binding,
                outcome,
                effects,
                ..
            } = &e.record
            {
                let digest = tce::key(key, h.header.timeline, e.home);
                out.entry(e.home).or_default().push(Ran {
                    lineage: g.lineage,
                    revision: e.revision,
                    key: key.clone(),
                    digest: digest.map(|t| sha384(&tce::encode(&t)).to_vec()),
                    binding: binding.clone(),
                    outcome: outcome.clone(),
                    effects: effects.clone(),
                });
            }
        }
    }
    out
}

/// The home and key of the unanswered deliveries on a connection, `None` for one without a key.
type Asked = VecDeque<Option<(u64, Key)>>;

/// A receipt that a caller got: the home, the lineage of the machine, the reply's `seq`, the key.
type Received = (u64, u64, u64, Key, Vec<u8>);

fn receipts(h: &History, lineages: &[Option<u64>]) -> Vec<Received> {
    let mut open: HashMap<(u64, &str), Asked> = HashMap::new();
    let mut out = Vec::new();
    for (ev, lineage) in h.events.iter().zip(lineages) {
        match &ev.body {
            Body::Invoke {
                connection,
                attempt,
                home,
                op,
                ..
            } => {
                let of = match op {
                    Op::Request { key, .. } | Op::Lookup { key, .. } => {
                        home.map(|n| (n, key.clone()))
                    }
                    _ => None,
                };
                open.entry((*connection, attempt.as_str()))
                    .or_default()
                    .push_back(of);
            }
            Body::Reply {
                connection,
                attempt,
                response,
                ..
            } => {
                let of = open
                    .get_mut(&(*connection, attempt.as_str()))
                    .and_then(VecDeque::pop_front)
                    .flatten();
                if let (
                    Some((home, key)),
                    Some(lineage),
                    Response::Committed { receipt, .. } | Response::Rejected { receipt, .. },
                ) = (of, lineage, response)
                {
                    out.push((home, *lineage, ev.seq, key, receipt.clone()));
                }
            }
            _ => {}
        }
    }
    out
}

/// Every range reserved to a home in any lineage: a group's first ones, which its home's `fence`
/// installs, and those of the `reservation` events.
fn ranges(groups: &[&GroupSpec], own: &Own, h: &History) -> Vec<Range> {
    let mut out = Vec::new();
    for g in groups {
        for s in &g.homes {
            let installed = own.logs[&g.group]
                .iter()
                .find(|(_, e)| e.home == s.home && matches!(e.record, Record::SessionFence { .. }));
            for (kind, range) in [
                (RangeKind::Oids, s.oids),
                (RangeKind::EffectIds, s.effect_ids),
            ] {
                out.push(Range {
                    home: s.home,
                    lineage: g.lineage,
                    kind,
                    number: 1,
                    range,
                    seq: installed.map(|(seq, _)| *seq),
                });
            }
        }
    }
    for (ev, lineage) in h.events.iter().zip(&own.events) {
        if let (
            Body::Reservation {
                home,
                kind,
                number,
                range,
                ..
            },
            Some(lineage),
        ) = (&ev.body, lineage)
        {
            out.push(Range {
                home: *home,
                lineage: *lineage,
                kind: *kind,
                number: *number,
                range: *range,
                seq: Some(ev.seq),
            });
        }
    }
    out
}

/// No range is reserved to a home in two lineages (§1.1.1: the identity authority "reserves disjoint
/// ranges before use and assigns each range to one home and allocation incarnation"; what an
/// abandoned incarnation did not give out "stays burned"). Within a lineage
/// [`super::Authority`] judges it.
fn reserved_once(ranges: &[Range], v: &mut Verdict) {
    for b in ranges {
        let first = ranges.iter().find(|a| {
            a.home == b.home
                && a.kind == b.kind
                && a.lineage < b.lineage
                && a.range.0 <= b.range.1
                && b.range.0 <= a.range.1
        });
        if let Some(a) = first {
            let msg = format!(
                "reservation {} of {} to home {} in lineage {}, {:?}, overlaps reservation {} of \
                 lineage {}, {:?}: a range is reserved to one allocation incarnation and never given \
                 out again, and no allocation goes on from an abandoned one's (§1.1.1)",
                b.number,
                kind_name(b.kind),
                b.home,
                b.lineage,
                b.range,
                a.number,
                a.lineage,
                a.range
            );
            v.rejections.push(finding(Check::Reservation, b.seq, msg));
        }
    }
}

/// No OID is published and no effect ID recorded in two lineages (§1.1.1: "An OID MUST NOT be
/// allocated twice across ... recovery lineages").
fn given_out_once(groups: &[&GroupSpec], own: &Own, v: &mut Verdict) {
    let mut first: HashMap<(bool, Oid), (u64, u64)> = HashMap::new();
    for g in groups {
        for (seq, e) in &own.logs[&g.group] {
            let (oids, effects) = ids_of(e);
            let ids = oids.into_iter().map(|x| (false, x));
            for id in ids.chain(effects.into_iter().map(|x| (true, x))) {
                let &mut (lineage, r) = first.entry(id).or_insert((g.lineage, e.revision));
                if lineage != g.lineage {
                    let msg = format!(
                        "{} {} at revision {} of home {} in lineage {}, given out in lineage \
                         {lineage} at revision {r}: none is allocated twice across recovery \
                         lineages (§1.1.1)",
                        if id.0 { "effect ID" } else { "OID" },
                        id.1,
                        e.revision,
                        e.home,
                        g.lineage
                    );
                    v.rejections
                        .push(finding(Check::Allocation, Some(*seq), msg));
                }
            }
        }
    }
}

/// No attempt is authorized after a return to service (§6.4.1 L1637: "no instruction is dispatched
/// after" a restoration, "neither an instruction that the restored lineage commits, nor one that the
/// old lineage registered and the journal still holds", until an edition defines what orders them;
/// §6.4.3: the old image can by then establish no new dispatch point). What a `late` entry holds is
/// "never dispatched" (the format). A `journal` or `recipient` event "is about an item of a group
/// whose `from` is `null`" (the format), so one about another item is [`outbox`]'s to reject, and an
/// authorization before the first return to service is the old lineage's. A call sent
/// afterwards under an attempt authorized before is noted: "Fencing is not recall."
fn nothing_dispatched_after(h: &History, steps: &Steps, own: &Own, v: &mut Verdict) {
    let Some(&(lineage, service, at)) = steps.service.first() else {
        return;
    };
    // An item of a restored group is the outbox's to judge, at any time.
    let restored = |e: &Entry| {
        let mut groups = h.header.groups.iter();
        groups.any(|g| Some(g.group) == e.group && g.from.is_some())
    };
    let of_restored: HashSet<Oid> = own
        .logs
        .values()
        .flatten()
        .filter(|(_, e)| restored(e))
        .flat_map(|(_, e)| ids_of(e).1)
        .collect();
    let late: HashSet<Oid> = own
        .logs
        .values()
        .flatten()
        .filter_map(|(_, e)| match &e.record {
            Record::LateFinding { effects, .. } => Some(effects),
            _ => None,
        })
        .flatten()
        .copied()
        .collect();
    for ev in h.events.iter().filter(|ev| ev.seq > service) {
        match &ev.body {
            Body::Journal {
                call: JournalCall::Authorize { effect_id },
                answer: JournalAnswer::Authorized(n),
                ..
            } if !of_restored.contains(effect_id) => {
                let held = if late.contains(effect_id) {
                    ", which a late finding holds and nothing dispatches"
                } else {
                    ""
                };
                let msg = format!(
                    "attempt {n} of effect ID {effect_id}{held} is authorized after the return to \
                     service of lineage {lineage} (seq {service}): \"no instruction is dispatched \
                     after\" a restoration while no identifier orders instructions across it \
                     (§6.4.1 L1637; §7.6 'the same revision twice')"
                );
                v.rejections
                    .push(finding(Check::RestoredDispatch, Some(ev.seq), msg));
            }
            Body::Recipient {
                effect_id,
                sending: Some(s),
                ..
            } if at.is_some_and(|t| s.sent > t) => {
                let msg = format!(
                    "a call of effect ID {effect_id} is sent after the return to service of lineage \
                     {lineage}: the history does not show by whose worker, and an attempt authorized \
                     before may still arrive (§6.4.3: \"Fencing is not recall\")"
                );
                v.notes
                    .push(finding(Check::RestoredDispatch, Some(ev.seq), msg));
            }
            _ => {}
        }
    }
}

/// The state with what it keeps of another home's graph as this lineage can name it: an object that
/// the other home published after the point where its own group began is none of this lineage's, and
/// its place in the log may be another object's here, so it is kept by its OID.
fn without_later_objects(
    state: &State,
    home: u64,
    cut: &impl Fn(u64) -> u64,
    names: &BTreeMap<NodeKey, Oid>,
) -> State {
    let mut state = state.clone();
    if let State::Shop2 { kept, .. } = &mut state
        && let Kept::Obj(Target::Node(n)) = kept
        && n.home != home
        && n.revision > cut(n.home)
    {
        *kept = match names.get(n) {
            Some(oid) => Kept::Obj(Target::Oid(*oid)),
            None => Kept::Unknown,
        };
    }
    state
}

impl Past {
    /// Puts into the lineage's world what a rejection naming the home, or an OID of it, is decided
    /// by: the ranges of its earlier incarnations, which stay reserved to it (§1.1.1), and the
    /// objects of its inherited graphs that results had named.
    pub(super) fn show(&self, w: &mut World, home: u64) {
        if let Some(f) = w.homes.get_mut(&home) {
            f.earlier = self.earlier.clone();
        }
        let known = w.authority.get_or_insert_default().entry(home).or_default();
        for &(lo, hi) in self.earlier.held.iter().chain(&self.earlier.unseen) {
            known.push(Reserved {
                number: 1,
                lo,
                hi,
                shown: Some(0),
                event: Some(0),
            });
        }
        for (n, oid) in &self.names {
            w.bound.insert(n.clone(), *oid);
            w.by_oid.insert(*oid, n.clone());
        }
    }

    fn own(&self) -> &Segment {
        self.segments.last().expect("a home's own segment")
    }

    /// The lineage that issued a session: "every session up to [the fence] and above the fence
    /// before was issued in lineage 1, and every one after it in a later lineage".
    fn issuer(&self, session: u64) -> u64 {
        let by = self.fences.iter().find(|f| session <= f.up_to);
        by.map_or(self.newest, |f| f.lineage)
    }

    fn ran(&self, key: &Key) -> Option<&Ran> {
        self.ran.iter().find(|r| r.key == *key)
    }

    /// The last session that the home's own fence closes; none before the second lineage.
    fn last_fenced(&self) -> Option<u64> {
        let s = self.own();
        s.later.then(|| s.fences.last().map(|f| f.up_to)).flatten()
    }
}

/// Whether a response reports what the home holds at a point of its strict history (§1.4, §2.3).
fn authoritative(r: &Response) -> bool {
    matches!(
        r,
        Response::Committed { .. }
            | Response::Rejected { .. }
            | Response::RequestIdConflict
            | Response::Unrecorded { .. }
            | Response::ClosedSession
            | Response::RetiredRequest { .. }
            | Response::SessionRetired { .. }
            | Response::Read { .. }
            | Response::QueryFailed { .. }
            | Response::MutationRequiresRequest
            | Response::Closed
    )
}

impl<'h> Oracle<'h> {
    /// The check of a status that stands nowhere: that the home cannot know it, or §1.4's order.
    pub(super) fn misplaced(st: Status) -> Check {
        if st == Status::Incomplete {
            Check::Incomplete
        } else {
            Check::StatusOrder
        }
    }

    /// Begins each segment of the home's log that starts at its entry `at`; whether one did. What
    /// the home held goes on, but for its allocation (§1.1.1: "A restart, clone, or restored image
    /// MUST NOT resume allocation from an abandoned incarnation's range"): its reservations are the
    /// header's of this lineage, and its blocks those committed from here on. The ledger's last tick
    /// was another leader's, so that the first tick credits nothing (§1.5 'What it is': "the time
    /// between a backup and its restoration is not credited"), and its checkpoints were the other
    /// group's, whose first one here is the state it began with. What the state holds as complete, by
    /// a proof or because the home began in a later lineage than the one that issued the sessions, is
    /// so again from the lineage's own fence on ([`Oracle::fenced_status`]).
    pub(super) fn cross(&mut self, p: &'h Past, at: usize) -> bool {
        let mut crossed = false;
        while let Some(s) = p.segments.get(self.segment)
            && s.at <= at
        {
            crossed = true;
            if let Some(last) = self.stands_in()
                && last.later
                && !last.known
                && self.fence.is_some()
            {
                let own = last.fences.last().map(|f| (s.began, (0, f.up_to)));
                self.complete.extend(own);
            }
            self.segment += 1;
            self.own = self.segment == p.segments.len();
            self.fence = None;
            self.service = None;
            self.last_tick = None;
            self.cuts.clear();
            self.in_a_row.clear();
            self.block_from = self.blocks.len();
            self.oid_ranges = vec![s.oids];
            self.oid_numbers = vec![1];
            self.oid_ranges_from = vec![s.began];
            self.effect_ranges = vec![s.effect_ids];
            self.effect_numbers = vec![1];
        }
        crossed
    }

    /// The cut of the checkpoint that a restored group began with: "it stands in every machine's store
    /// from the start, its cut the position's index" (the format). An inclusion that names it
    /// includes every inherited entry, and none of the group's own.
    pub(super) fn first_checkpoint(&self) -> Option<u64> {
        self.stands_in()?.from
    }

    /// The segment that the replay stands in.
    fn stands_in(&self) -> Option<&'h Segment> {
        self.past?.segments.get(self.segment.checked_sub(1)?)
    }

    /// What the earlier lineage's oracle found after an inherited entry: the home's state there, and
    /// the outcome of a key that it completed.
    pub(super) fn inherited(&mut self, p: &Past, at: usize, e: &Entry) -> Option<State> {
        let state = p.states.get(at)?;
        if let Record::MutationCompletion { key, .. } = &e.record
            && let Some(c) = self.completions.get_mut(key)
            && let Some(o) = p.outcomes.get(key)
        {
            c.outcome = o.clone();
        }
        Some(state.clone())
    }

    /// Version 13: the status of a key with no completion, retirement or compaction at the home,
    /// under a session at or below the home's fence (§1.4 'What a restored table does not
    /// determine', rule 4): closed once a `complete` covers the session or a proof names the key,
    /// and otherwise not established. A closure that the home had committed before the backup does
    /// not make the table complete; what that lineage had recorded as complete does, from this
    /// lineage's fence on, which records it again ("on that record alone", §6.4.4). A home that no
    /// earlier lineage had is complete for every such session (§6.4.3: "That home did not exist in
    /// the old lineage, so its table is complete"); one that was lost with a lineage is not.
    pub(super) fn fenced_status(&self, key: &Key, position: u64) -> Option<Status> {
        let p = self.past?;
        let own = p.own();
        if key.session > p.last_fenced()? {
            return None;
        }
        let by = |r: u64| r < position;
        let covered =
            |&(r, (lo, hi)): &(u64, (u64, u64))| by(r) && (lo..=hi).contains(&key.session);
        let proved = || {
            self.key_digest(key)
                .and_then(|d| self.proofs.get(&d).copied())
                .is_some_and(by)
        };
        let closed = self.fence.is_some_and(|(f, _)| by(f))
            && (!own.known || self.complete.iter().any(covered) || proved());
        Some(if closed {
            Status::ClosedSession
        } else {
            Status::Incomplete
        })
    }

    /// Why sessions of `runs` may not be compacted: condition 5 of §1.5 ("The request table is
    /// complete for the session"; §6.4.4: "A session whose table is incomplete MUST NOT be
    /// compacted, alone or within a retired range").
    pub(super) fn table_incomplete(&self, runs: &[(u64, u64)]) -> Option<String> {
        let s = self.stands_in().filter(|s| s.known && self.own)?;
        let last = s.fences.last()?.up_to;
        let covered: Vec<(u64, u64)> = self.complete.iter().map(|c| c.1).collect();
        let (lo, hi) = *less(&within(runs, (0, last)), &covered).first()?;
        Some(format!(
            "the sessions [{lo}, {hi}] of it are at or below the home's fence {last}, and no proof \
             made the table complete for them (§1.5, condition 5; §6.4.4: it \"pins the horizon\")"
        ))
    }

    /// Version 13, for an entry of a home of a later lineage: what comes before its `fence` and
    /// before its `inService`. "Each restored home durably installs `S_fence` in its control state
    /// before it enters step 4" (§6.4.3), and until step 6 it admits no work and serves no strict
    /// read or status (steps 4 and 6; finding 44). Ticks, checkpoints and `NoOp`s say nothing of
    /// the home and are left alone. A home that begins in the group "commits both, its `fence` with
    /// `new`, before its `homeCreate`" (the format), and its first block after the `fence`, which
    /// installs the reservations that a block is taken from.
    pub(super) fn before_service(&mut self, seq: u64, e: &Entry) {
        let Some(s) = self.stands_in().filter(|s| s.later) else {
            return;
        };
        let (home, r) = (self.h.header.home, e.revision);
        let what = record_type(&e.record);
        if s.from.is_none() {
            if matches!(e.record, Record::HomeCreate { .. }) {
                self.fence = Some((r, e.index));
                let last = s.fences.last().map(|f| (r, e.index, f.up_to));
                self.fences.extend(last);
            }
        } else if self.fence.is_none() {
            let first = matches!(
                e.record,
                Record::SessionFence { .. }
                    | Record::Tick { .. }
                    | Record::CheckpointCut
                    | Record::CheckpointInclusion { .. }
                    | Record::NoOp
            );
            if !first {
                let msg = format!(
                    "home {home} of lineage {} commits an entry of type {what} at revision {r} \
                     before its fence: a restored home installs S_fence before anything else \
                     (§6.4.3 step 3)",
                    s.lineage
                );
                self.reject(Check::Fence, Some(seq), msg);
            }
        } else if self.service.is_none()
            && matches!(
                e.record,
                Record::HomeCreate { .. }
                    | Record::MutationCompletion { .. }
                    | Record::StrictObservation(
                        Observation::Status { .. } | Observation::Read { .. }
                    )
            )
        {
            let msg = format!(
                "home {home} of lineage {} commits an entry of type {what} at revision {r} before \
                 its inService: until the return to service it admits no work and serves no strict \
                 read and no status (§6.4.3 steps 4 and 6; the format: \"the home admits work from \
                 here on\")",
                s.lineage
            );
            self.reject(Check::Service, Some(seq), msg);
        }
    }

    /// Version 13's six records of a restored home.
    pub(super) fn restoration(&mut self, seq: u64, e: &Entry) {
        let (r, home) = (e.revision, self.h.header.home);
        let mut wrong: Vec<(Check, String)> = Vec::new();
        let segment = self.stands_in().cloned();
        let Some((p, s)) = self.past.zip(segment).filter(|(_, s)| s.from.is_some()) else {
            let msg = format!(
                "home {home} at revision {r} records what a home of a restored group does, in a \
                 group that began with nothing (the format, version 13: \"in a restored group \
                 alone\")"
            );
            self.reject(Check::Fence, Some(seq), msg);
            return;
        };
        match &e.record {
            Record::SessionFence {
                lineage,
                fences,
                oids,
                effect_ids,
                new,
            } => {
                // The authority's statement names every lineage fenced so far (tm9, §4: "None is
                // left out"), and the home "installs" it with the ranges of its new allocation.
                let truth: Vec<(u64, u64)> =
                    s.fences.iter().map(|f| (f.lineage, f.session)).collect();
                if self.fence.is_some() {
                    wrong.push((
                        Check::Fence,
                        "a second fence: the fences before a lineage do not change".into(),
                    ));
                }
                if *lineage != s.lineage || *fences != truth {
                    wrong.push((
                        Check::Fence,
                        format!(
                            "a fence of lineage {lineage} with the fences {fences:?}, where the \
                             home is of lineage {} and the identity authority's fences before it \
                             are {truth:?} (§6.4.3 'The session fence')",
                            s.lineage
                        ),
                    ));
                }
                if let Some(f) = s.fences.last().filter(|f| f.seq > seq) {
                    wrong.push((
                        Check::Fence,
                        format!(
                            "a fence seen committed before the identity authority recorded it at \
                             seq {} (§6.4.3 step 2)",
                            f.seq
                        ),
                    ));
                }
                if (*oids, *effect_ids) != (s.oids, s.effect_ids) {
                    wrong.push((
                        Check::Fence,
                        format!(
                            "a fence with the ranges {oids:?} and {effect_ids:?}, where the \
                             header reserves {:?} and {:?} to the home in lineage {}",
                            s.oids, s.effect_ids, s.lineage
                        ),
                    ));
                }
                if *new == s.known {
                    wrong.push((
                        Check::Fence,
                        format!(
                            "a fence whose \"new\" is {new} at a home that {}: only one that did not \
                             exist before is complete for the sessions of earlier lineages (§6.4.3)",
                            if s.known {
                                "an earlier lineage had"
                            } else {
                                "no earlier lineage had"
                            }
                        ),
                    ));
                }
                self.fence.get_or_insert((r, e.index));

                if let Some(f) = s.fences.last() {
                    self.fences.push((r, e.index, f.up_to));
                }
            }
            Record::ReturnToService { lineage } => {
                let why = if *lineage != s.lineage {
                    Some(format!(
                        "of lineage {lineage}, not of lineage {}",
                        s.lineage
                    ))
                } else if self.service.is_some() {
                    Some("again, as another transition: it \"changes nothing\"".to_string())
                } else if !self.own {
                    None
                } else {
                    match p.service_at {
                        None => Some("which the identity authority never declared".to_string()),
                        Some(at) if at > seq => Some(format!(
                            "seen committed before the identity authority declared it at seq {at}"
                        )),
                        Some(_) => None,
                    }
                };
                if let Some(why) = why {
                    wrong.push((
                        Check::Service,
                        format!("an inService {why} (§6.4.3 step 6)"),
                    ));
                }
                self.service.get_or_insert(r);
            }
            Record::ProofOfSessions { issuer, runs } => {
                for &(lo, hi) in runs {
                    if let Some(why) = Self::issued_elsewhere(&s, *issuer, (lo, hi)) {
                        wrong.push((
                            Check::Proof,
                            format!("a proof of the sessions [{lo}, {hi}]: {why}"),
                        ));
                    }
                }
                let held = self.complete.iter().filter(|c| c.0 <= s.began);
                let held: Vec<(u64, u64)> = held.map(|c| c.1).collect();
                if self.own && !runs.is_empty() && less(runs, &held).is_empty() {
                    let msg = format!(
                        "at revision {r} a proof of the sessions {runs:?}, which the fence recorded \
                         as complete again: it changes nothing, which §6.4.4 allows (\"may be \
                         recorded as complete again\"), where the format says that it is not \
                         written a second time"
                    );
                    self.note(Check::Proof, Some(seq), msg);
                }
                self.complete.extend(runs.iter().map(|&run| (r, run)));
                // "That there was no admission in the lineage that issued the session, through the
                // serving fence that ended that lineage, beyond what the home holds."
                let lacks: Vec<String> = p
                    .ran
                    .iter()
                    .filter(|x| holds(runs, x.key.session) && !self.holds_evidence(&x.key))
                    .map(|x| format!("{} (lineage {}, revision {})", x.key, x.lineage, x.revision))
                    .collect();
                if self.own && !lacks.is_empty() {
                    wrong.push((
                        Check::Proof,
                        format!(
                            "a proof that the home holds all that was admitted under the sessions \
                             {runs:?}, where the log of the lineage that issued them completed what \
                             the home lacks: {} (§6.4.4)",
                            lacks.join(", ")
                        ),
                    ));
                }
            }
            Record::ProofOfKey {
                issuer,
                session,
                key,
            } => {
                if let Some(why) = Self::issued_elsewhere(&s, *issuer, (*session, *session)) {
                    wrong.push((Check::Proof, format!("a proof of non-admission: {why}")));
                }
                let of = |x: &&Ran| x.digest.as_ref() == Some(key);
                if let Some(x) = p.ran.iter().find(of).filter(|_| self.own) {
                    wrong.push((
                        Check::Proof,
                        format!(
                            "a proof that key {} was never admitted, which lineage {} completed at \
                             revision {} (§6.4.4: it needs \"every entry that carries the key to be \
                             shown not committed\")",
                            x.key, x.lineage, x.revision
                        ),
                    ));
                }
                let named = self.deliveries.iter().filter_map(|d| d.key());
                let mut named = named.map(|(k, _, _)| k).filter(|k| k.session != *session);
                if let Some(k) = named.find(|k| self.key_digest(k).as_ref() == Some(key)) {
                    wrong.push((
                        Check::Proof,
                        format!(
                            "a proof of non-admission under session {session} by the digest of key \
                             {k}, which is of another session"
                        ),
                    ));
                }
                if self.own && self.proofs.get(key).is_some_and(|&first| first <= s.began) {
                    let msg = format!(
                        "at revision {r} a proof of non-admission that the home's state held: it \
                         \"keeps its force without further action\" (§6.4.4), and the format says \
                         that it is not written a second time"
                    );
                    self.note(Check::Proof, Some(seq), msg);
                }
                self.proofs.entry(key.clone()).or_insert(r);
            }
            Record::LateFinding { .. } => wrong = self.late(seq, e, &s, p),
            Record::Decided { key } => {
                let late = self
                    .digests
                    .get(key)
                    .and_then(|k| self.completions.get(k))
                    .is_some_and(|c| c.late.is_some());
                if !late {
                    wrong.push((
                        Check::Proof,
                        format!(
                            "a decision about the key whose digest is {}, of which the home holds \
                             no late finding (the format: \"about such a finding\")",
                            hex(key)
                        ),
                    ));
                } else if !self.decided.insert(key.clone()) {
                    let msg = format!("a second decision about a key, at revision {r}");
                    self.note(Check::Proof, Some(seq), msg);
                }
            }
            _ => unreachable!("a record of a restored home"),
        }
        for (check, why) in wrong {
            self.reject(check, Some(seq), format!("at revision {r}: {why}"));
        }
    }

    /// Why a proof by lineage `issuer` is not about the sessions of `run`: "The authority's record of
    /// the lineage that issued each session says which proof a session needs" (§6.4.4).
    fn issued_elsewhere(s: &Segment, issuer: u64, (lo, hi): (u64, u64)) -> Option<String> {
        let mut from = 0;
        for f in &s.fences {
            if f.lineage == issuer {
                return (lo < from || hi > f.up_to).then(|| {
                    format!(
                        "lineage {issuer} issued the sessions from {from} to {}, and only the log \
                         of the lineage that issued a session shows what was admitted under it",
                        f.up_to
                    )
                });
            }
            from = f.up_to + 1;
        }
        Some(format!(
            "lineage {issuer} is none that was fenced before lineage {}",
            s.lineage
        ))
    }

    /// Whether the home holds what a key's completion left: the completion, inherited or found
    /// late, or the compaction of its session, whose table was complete.
    fn holds_evidence(&self, key: &Key) -> bool {
        self.completions.contains_key(key) || self.retired_at(key.session).is_some()
    }

    /// A `late` record: "the key completed in lineage `issuer`, with this outcome and receipt, and
    /// this home's state lacks the change. It is evidence for that key alone: no object changes, and
    /// the effects are held here and never dispatched" (finding 43). Each part is that of the
    /// completion in the issuing lineage's log; the state goes on as it was, which the results after
    /// it show; and from here on the home answers the key as completed, at the entry's revision.
    fn late(&mut self, seq: u64, e: &Entry, s: &Segment, p: &Past) -> Vec<(Check, String)> {
        let Record::LateFinding {
            issuer,
            key,
            binding,
            outcome,
            receipt,
            effects,
        } = &e.record
        else {
            unreachable!("a late record");
        };
        let mut wrong: Vec<String> = Vec::new();

        let Some(x) = p.ran.iter().find(|x| x.key == *key && x.lineage == *issuer) else {
            wrong.push(format!(
                "key {key} is found completed in lineage {issuer}, whose log holds no completion of \
                 it at this home (§6.4.4: a completion is recovered \"only from an entry shown \
                 committed\")"
            ));
            return wrong.into_iter().map(|m| (Check::Proof, m)).collect();
        };
        if self.holds_evidence(key) {
            wrong.push(format!(
                "key {key} is found late, where the home holds its completion already: the finding \
                 is of a request whose change the state lacks"
            ));
            return wrong.into_iter().map(|m| (Check::Proof, m)).collect();
        }
        let timeline = self.h.header.timeline;
        let same = match (outcome, &x.outcome) {
            (Outcome::Committed { result: a, .. }, Outcome::Committed { result: b, .. }) => a == b,
            (a, b) => a == b,
        };
        if !same {
            wrong.push(format!(
                "key {key} is found late as {}, where lineage {issuer} recorded {}",
                describe(outcome),
                describe(&x.outcome)
            ));
        }
        if *binding != sha384(&tce::encode(&tce::bind(&x.binding, timeline))) {
            wrong.push(format!(
                "key {key} is found late with a digest that is not H(TCE(BIND)) of the binding that \
                 ran (R0, R6)"
            ));
        }
        let ids: Vec<Oid> = x.effects.iter().map(|f| f.effect_id).collect();
        if *effects != ids {
            wrong.push(format!(
                "key {key} is found late with {} effect(s), not those of its completion in order, \
                 which are {}",
                effects.len(),
                ids.len()
            ));
        }
        let mut c = Completion {
            seq,
            index: e.index,
            revision: x.revision,
            binding: x.binding.clone(),
            outcome: x.outcome.clone(),
            effects: x.effects.clone(),
            late: None,
        };
        if let Err(why) = self.receipt_holds(key, &c, receipt) {
            wrong.push(format!("the receipt of key {key} found late: {why}"));
        } else if let Some((at, _)) = p.receipts.get(key).filter(|(_, b)| b != receipt) {
            wrong.push(format!(
                "the receipt of key {key} found late differs from the one that a caller got at seq \
                 {at} (§1.4 'Across restoration')"
            ));
        }
        c.revision = e.revision;
        c.late = Some(LateAt {
            completed: (*issuer, x.revision),
            receipt: receipt.clone(),
            found: (s.lineage, e.revision),
        });
        self.completions.insert(key.clone(), c);
        if let Some(d) = self.key_digest(key) {
            self.digests.insert(d, key.clone());
        }
        wrong.into_iter().map(|m| (Check::Proof, m)).collect()
    }

    /// A completion of the lineage's own, by what the others did: `Some(true)` where an earlier
    /// lineage completed the key (§0.2, §1.4: a key runs at most once, whatever lineage it is asked
    /// in), `Some(false)` where another lineage issued its session (§6.4.3, §6.4.1), and each is
    /// rejected.
    pub(super) fn of_earlier_lineages(&mut self, seq: u64, key: &Key, r: u64) -> Option<bool> {
        let p = self.past.filter(|_| self.own)?;
        if let Some(x) = p.ran(key) {
            let msg = format!(
                "key {key} runs at revision {r} of lineage {}, and ran in lineage {} at revision {}: \
                 a key runs at most once, across a restoration too (§1.4; §6.4.4)",
                p.lineage, x.lineage, x.revision
            );
            self.reject(Check::DuplicateApplication, Some(seq), msg);
            return Some(true);
        }
        let issuer = p.issuer(key.session);
        if issuer == p.lineage {
            return None;
        }
        let msg = format!(
            "key {key} is admitted at revision {r} of lineage {}, under session {}, which lineage \
             {issuer} issued: {} (§6.4.1, §6.4.3 'The session fence')",
            p.lineage,
            key.session,
            if issuer < p.lineage {
                "\"No new request key under a session at or below S_fence is ever admitted\""
            } else {
                "sessions are \"immutably associated with their issuing lineage\""
            }
        );
        self.reject(Check::FencedSession, Some(seq), msg);
        Some(false)
    }

    /// Whether an answer that a key did not run denies what an earlier lineage carried out, and
    /// which completion shows it: `under` for one about its whole session.
    fn denied(&self, key: &Key, under: bool) -> Option<String> {
        let p = self.past?;
        let x = p
            .ran
            .iter()
            .find(|x| x.key == *key || (under && x.key.session == key.session))?;
        Some(format!(
            "lineage {} completed key {} at revision {}, and \"No authoritative response in the new \
             baseline may contradict one given in the old lineage about whether the key ran\" (§1.4 \
             'Across restoration'; §6.4.4)",
            x.lineage, x.key, x.revision
        ))
    }

    /// A logged status observation of the lineage's own: of a key that the home knows nothing of
    /// there is none (§1.4: "The lookup proposes no `StrictObservation`"), and none denies what an
    /// earlier lineage carried out. Whether one of them rejects it.
    pub(super) fn observed_across_lineages(
        &mut self,
        seq: u64,
        key: &Key,
        r: u64,
        answer: u8,
    ) -> bool {
        if let Some(why) = self
            .denied(key, answer == 6)
            .filter(|_| matches!(answer, 0 | 3 | 6))
        {
            let msg =
                format!("a status observation of key {key} at revision {r} logs {answer}: {why}");
            self.reject(Check::Denial, Some(seq), msg);
            return true;
        }
        if self.status_at(key, r) != Status::Incomplete {
            return false;
        }
        let msg = format!(
            "a status observation of key {key} at revision {r} logs answer {answer}, where the home \
             knows nothing of the key: its session {} is at or below the fence, the table is not \
             complete for it, and no proof names the key. The lookup proposes no StrictObservation \
             (§1.4 'Outcome decision'; §7.6 'an old key with no evidence')",
            key.session
        );
        self.reject(Check::Incomplete, Some(seq), msg);
        true
    }

    /// A reply of a machine of one lineage among several; whether what is found ends its judgement.
    ///
    /// - A machine of a fenced lineage holds no lease once a later one is in service, so no
    ///   delivery that came afterwards is answered from a point of its history (§6.4.3: "No old read
    ///   or mutation may establish a new ordering point after the fence"); a stale read is.
    /// - Before its `fence` a home answers `OutcomeUnknown` or `Unavailable` and nothing else
    ///   (finding 49). A redirect, and the refusal of a message or a caller, are not taken for the
    ///   home's answers. A stale read at a revision before the fence read a state without it.
    /// - Before its `inService` a home answers a request under a session of its own lineage, and one
    ///   to close such a session, `Unreconciled` or `OutcomeUnknown`, every other delivery about a
    ///   key or a session `OutcomeUnknown`, a query `Unavailable`, and a stale read as ever (finding
    ///   44; the format).
    /// - `NotAdmitted` under a session at or below the fence needs a table complete for it (rule 6 of
    ///   §1.4, 'Shedding before the slot'), whatever the reason and whatever the home holds of
    ///   the key.
    pub(super) fn across_lineages(&mut self, i: usize) -> bool {
        let Some(p) = self.past else {
            return false;
        };
        let d = &self.deliveries[i];
        let Some((rseq, resp)) = d.reply.clone() else {
            return false;
        };
        let (invoke, op, beside) = (d.seq, d.op.clone(), d.beside.clone());
        let own = p.own();
        let what = format!(
            "{} from a machine of lineage {} at home {}",
            resp.name(),
            p.lineage,
            self.h.header.home
        );
        let found = |check: Check, why: String| (check, format!("{what}: {why}"));
        let recorded = own.from.is_some();
        let unfenced = (recorded && self.fence.is_none()) || p.fenced_at.is_none_or(|at| rseq < at);
        let unserved =
            (recorded && self.service.is_none()) || p.service_at.is_none_or(|at| rseq < at);
        let unreconciled =
            matches!(&resp, Response::NotAdmitted { reason } if reason == UNRECONCILED);
        let refused = matches!(
            resp,
            Response::NotAdmitted { .. } | Response::BindingNotRetained
        );
        let session = match &op {
            Op::Request { key, .. } | Op::Lookup { key, .. } => Some(key.session),
            Op::Close { session, .. } => Some(*session),
            _ => None,
        };
        let close = matches!(op, Op::Close { .. });
        let fenced = p
            .last_fenced()
            .is_some_and(|last| session.is_some_and(|s| s <= last));
        let wrong = if let Some((l, end)) = p
            .ended
            .filter(|(_, end)| authoritative(&resp) && invoke > *end)
        {
            Some(found(
                Check::Lineage,
                format!(
                    "the delivery came after the return to service of lineage {l} at seq {end}, \
                     when no machine of an earlier lineage held a lease (§6.4.3)"
                ),
            ))
        } else if own.later
            && unfenced
            && !matches!(
                resp,
                Response::OutcomeUnknown
                    | Response::Unavailable
                    | Response::Redirect
                    | Response::Malformed
                    | Response::Unauthorized
            )
        {
            Some(found(
                Check::Fence,
                "before the home's fence, a home answers OutcomeUnknown or Unavailable and nothing \
                 else, diagnostic access included (§7.6 L2688 as finding 49 decides it; §6.4.3 step \
                 3)"
                    .into(),
            ))
        } else if own.later
            && unserved
            && (authoritative(&resp)
                || (refused && !unreconciled && !fenced && session.is_some())
                || (close && ((refused && fenced) || matches!(resp, Response::Unavailable))))
        {
            Some(found(
                Check::Service,
                "before the return to service, a request under a session of the home's own lineage, \
                 or to close one, is refused Unreconciled, every other delivery about a key or a \
                 session answered OutcomeUnknown, and a query Unavailable (§6.4.3 steps 4 and 6; \
                 finding 44; the format)"
                    .into(),
            ))
        } else if unreconciled
            && (!own.later || matches!(op, Op::Lookup { .. }) || (close && fenced))
        {
            let why = if own.later {
                "a status lookup, and a close of an earlier lineage's session, are answered \
                 OutcomeUnknown until the return to service"
            } else {
                "the home's lineage was never restored, and always in service"
            };
            Some(found(Check::Service, format!("{why} (finding 44)")))
        } else if refused
            && fenced
            && !close
            && own.known
            && !self
                .complete
                .iter()
                .any(|(_, (lo, hi))| session.is_some_and(|s| (*lo..=*hi).contains(&s)))
        {
            Some(found(
                Check::Incomplete,
                "the key's session is at or below the home's fence, and the log makes the table \
                 complete for it nowhere: an attempt shed there is answered OutcomeUnknown \"whatever \
                 evidence the restored state contains for its key\" (§1.4 rule 6)"
                    .into(),
            ))
        } else {
            self.denial(&op, &resp).map(|why| found(Check::Denial, why))
        };
        if let Some((check, msg)) = wrong {
            self.reject(check, Some(rseq), msg);
            return true;
        }
        if unreconciled {
            let served = self.deliveries.iter().find(|x| {
                x.reply
                    .as_ref()
                    .is_some_and(|(at, r)| *at < invoke && authoritative(r))
            });
            if let Some(x) = served {
                let msg = format!(
                    "{what}, after the home had answered from its strict history (the delivery of \
                     seq {}), and so was in service: only a machine that does not know it says so",
                    x.seq
                );
                self.note(Check::Service, Some(rseq), msg);
            }
        }
        if self.stale_across_lineages(rseq, &op, &resp) {
            return true;
        }
        self.beside(rseq, &op, &resp, &beside);
        false
    }

    /// Whether a reply denies a completion of an earlier lineage.
    fn denial(&self, op: &Op, resp: &Response) -> Option<String> {
        let (Op::Request { key, .. } | Op::Lookup { key, .. }) = op else {
            return None;
        };
        match resp {
            Response::Unrecorded { .. } | Response::ClosedSession => self.denied(key, false),
            Response::SessionRetired {
                disposition: Some(Disposition::NoAdmissions),
            } => self.denied(key, true),
            _ => None,
        }
    }

    /// A stale read's answer names the lineage that it read, the machine's (§2.3: the reply "says
    /// which state was read"); a minimum position of another lineage is answered `NoCachedValue`;
    /// and a restored home reads no state from before its fence.
    fn stale_across_lineages(&mut self, rseq: u64, op: &Op, resp: &Response) -> bool {
        let (Some(p), Op::ReadStale { minimum, .. }) = (self.past, op) else {
            return false;
        };
        let (check, msg) = match resp {
            Response::Stale { lineage, .. } if *lineage != p.lineage => (
                Check::StaleRead,
                format!(
                    "a stale read names recovery lineage {lineage}, read at a machine of lineage {}: \
                     a reply names the lineage it read (§2.3)",
                    p.lineage
                ),
            ),
            Response::QueryFailed { .. } | Response::MutationRequiresRequest
                if minimum.is_some_and(|m| m.lineage != p.lineage) =>
            {
                (
                    Check::StaleRead,
                    format!(
                        "{} for a stale read whose minimum position is of another lineage than the \
                         machine's, {}: it is answered NoCachedValue (§2.3 'Across a restoration')",
                        resp.name(),
                        p.lineage
                    ),
                )
            }
            Response::Stale { revision, .. } if *revision < self.fence_floor() => (
                Check::Fence,
                format!(
                    "a stale read at revision {revision} of lineage {}, whose home installs its fence \
                     at revision {}: before it a home answers nothing, diagnostic access included \
                     (§7.6 L2688, finding 49)",
                    p.lineage,
                    self.fence_floor()
                ),
            ),
            _ => return false,
        };
        self.reject(check, Some(rseq), msg);
        true
    }

    /// The revision of a restored home's fence, from which on it is read; 0 at any other.
    pub(super) fn fence_floor(&self) -> u64 {
        let restored = self.past.is_some_and(|p| p.own().restored);
        self.fence.filter(|_| restored).map_or(0, |f| f.0)
    }

    /// What stands beside an answer (§2.3; finding 48; `LATE`, code 51): the lineage that completed
    /// the request with the one that serves, and `LATE` where a `late` entry names the key, "after
    /// its retirement too", byte for byte. "Every home of a group with a `from` writes
    /// both fields, one that was created there among them; a home of any other group writes neither."
    fn beside(
        &mut self,
        rseq: u64,
        op: &Op,
        resp: &Response,
        beside: &super::super::history::Beside,
    ) {
        let Some(p) = self.past else {
            return;
        };
        let own = p.own();
        let key = match (op, resp) {
            (
                Op::Request { key, .. } | Op::Lookup { key, .. },
                Response::Committed { .. }
                | Response::Rejected { .. }
                | Response::RetiredRequest { .. },
            ) => Some(key),
            (_, Response::Read { .. }) => None,
            _ => return,
        };
        let Some(lineages) = beside.lineages else {
            if own.from.is_some() {
                let msg = format!(
                    "{} from a home of a restored group names no lineages (§2.3 'Across a restoration'; finding \
                     48)",
                    resp.name()
                );
                self.reject(Check::AnswerLineages, Some(rseq), msg);
            }
            return;
        };
        if own.from.is_none() {
            let msg = format!(
                "{} from a home of a group that began with nothing names the lineages {lineages:?} \
                 (the format: it \"writes neither\")",
                resp.name()
            );
            self.reject(Check::AnswerLineages, Some(rseq), msg);
            return;
        }
        let (completed, late) = match key.map(|k| (k, self.completions.get(k))) {
            None => (None, None),
            // No completion explains the answer, which is found elsewhere.
            Some((_, None)) => return,
            Some((k, Some(c))) => {
                let lineage = match &c.late {
                    Some(l) => l.completed.0,
                    None => {
                        let of = |s: &&Segment| s.began < c.revision;
                        let s = p.segments.iter().rev().find(of);
                        s.map_or(p.lineage, |s| s.lineage)
                    }
                };
                (Some(lineage), self.late_bytes(k, c))
            }
        };
        if lineages != (completed, p.lineage) {
            let msg = format!(
                "{} names the lineages {lineages:?}, where lineage {completed:?} completed the \
                 request and lineage {} serves (finding 48)",
                resp.name(),
                p.lineage
            );
            self.reject(Check::AnswerLineages, Some(rseq), msg);
        }
        let given = beside.late.clone().flatten();
        if given != late {
            let show = |b: &Option<Vec<u8>>| b.as_ref().map_or("null".to_string(), |b| hex(b));
            let msg = format!(
                "{} carries the LATE {}, where the home's log gives {} (finding 43; LATE = [51, KEY, \
                 lineage, H(TCE(record)), [servingLineage, homeRevision]])",
                resp.name(),
                show(&given),
                show(&late)
            );
            self.reject(Check::Late, Some(rseq), msg);
        }
    }

    /// The canonical bytes of `LATE` for a key that a `late` entry names. The record beside a commit
    /// is the receipt, whose bytes are its encoding, and beside a rejection the `REJ`; the serving
    /// lineage is the one in which the finding was recorded, also where a later one answers.
    fn late_bytes(&self, key: &Key, c: &Completion) -> Option<Vec<u8>> {
        let l = c.late.as_ref()?;
        let int = |n: u64| Tce::Int(i128::from(n));
        let record = match &c.outcome {
            Outcome::Committed { .. } => l.receipt.clone(),
            Outcome::Rejected { reason, detail } => tce::encode(&Tce::Array(vec![
                Tce::Int(21),
                Tce::Int(i128::from(*reason)),
                tce::of_detail(*reason, detail),
            ])),
        };
        Some(tce::encode(&Tce::Array(vec![
            Tce::Int(51),
            tce::key(key, self.h.header.timeline, self.h.header.home)?,
            int(l.completed.0),
            Tce::Bytes(sha384(&record).to_vec()),
            Tce::Array(vec![int(l.found.0), int(l.found.1)]),
        ])))
    }

    /// A key of a fenced lineage whose every delivery that could run it came after a later one was
    /// in service: the entry was committed when no machine of the lineage held a lease (§6.4.3).
    pub(super) fn executed_in_time(&mut self, key: &Key, start: u64) {
        let Some((l, end)) = self.past.and_then(|p| p.ended).filter(|x| start > x.1) else {
            return;
        };
        let c = &self.completions[key];
        let (seq, r) = (c.seq, c.revision);
        let msg = format!(
            "key {key} ran at revision {r}, though no delivery that could run it came before the \
             return to service of lineage {l} at seq {end}, when no machine of an earlier lineage \
             held a lease (§6.4.3)"
        );
        self.reject(Check::Lineage, Some(seq), msg);
    }
}
