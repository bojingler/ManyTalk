//! The executable model of TESSERA §7.8 for Phase 0a on `stateright` (slice tessera-checker; the
//! branch's decision T27): one home in one group of three voters (or one), the operation
//! specification `stock-1` of `tessera/docs/history-format.md`, `maxBatch` a parameter. Written
//! from the specification alone, never from the implementation.
//!
//! # What is modelled
//!
//! Invocation, refusal, proposal, commit, application, reply and retry are separate events
//! (§7.8, L2771; §0.2). The group runs an abstract Raft: one log, each voter holding a prefix of
//! it, an entry committed by its leader once a majority holds it and an entry of the leader's term
//! stands at or after it (§2.1); an election of a voter whose prefix is at least as long as a
//! majority's keeps that prefix — the proposals a majority held are inherited and the others
//! excluded (§2.5, claim 3). A new leader is ready once an entry of its own term is committed and
//! applied (§2.1), and admits nothing before. Admission is serialized: one unresolved
//! state-dependent entry at a time, evaluated against the fully applied prefix (§1.2); a batch
//! carries up to `maxBatch` members, each its own revision (§1.2, home batches). Deliveries of a
//! key are coalesced (§6.2): one attempt in progress per key with later deliveries joined to it,
//! a group of status lookups, a delivery received after an entry's evaluation answered by the
//! next observation, and a mutating delivery of a recorded key joined to the lookups. Effect IDs
//! come from allocation blocks of the leader's own term (§1.1.1): a new leader commits a block
//! before it allocates; a deposed leader still alive keeps allocating from its block and can
//! commit nothing; a spent reservation refuses work that allocates with `AllocationExhausted`
//! until the identity authority extends it. Callers retry; replies can be lost; a leader can be
//! replaced at any point; retirement, session closure and compaction run as optional control
//! entries, so that every durable status of §1.4 appears with non-authoritative answers between.
//!
//! # What is checked
//!
//! In every reachable state (`stateright`'s breadth-first search):
//!
//! - **(A) authority**: no committed entry is ever lost (one leader per term, log matching);
//! - **(D) no duplicate application**: a key has at most one completion in the committed log;
//! - **(O) exact outcomes**: every committed completion is `stock-1`'s outcome at its position,
//!   and the outbox holds exactly one instruction per committed sale, none for a rejection;
//! - **(E) exact responses**: every `Committed` or `Rejected` a caller receives is its key's
//!   completion in the committed log, revision and result;
//! - **(S) status order**: every authoritative status a caller receives is the key's durable
//!   status at the position that answered it (§1.4), which makes the order of §1.4 hold;
//! - **(R) real time**: every authoritative response is answered at a position after every
//!   response received, and every entry committed, before its delivery was sent (§0.1);
//! - **(Q) reads**: a strict read returns the stock at its position;
//! - **(L) allocation**: no effect ID is handed out twice, by any leader, deposed or not, and every
//!   committed one comes from a block of its entry's term committed before it (§1.1.1).
//!
//! And **progress** (§2.5, row 1; §7.8's three claims), over the reachable graph that the same
//! model enumerates: in every strongly connected component in which some key stays undecided
//! though its dependencies hold, some action enabled throughout is never taken inside — so no
//! weakly fair behaviour stays there. The fairness assumption, published as §7.8 asks: after the
//! last fault, every enabled step of the leader (admission, evaluation, refusal, proposal,
//! replication, commit, application, a deposed leader's stepping down), the delivery of every
//! message and every reply, a caller's retry of an undecided key, and the identity authority's
//! extension of a spent reservation, while it is available, are weakly fair. Faults — elections,
//! lost replies, retries sent while a delivery is outstanding, lookups in place of retries, a
//! deposed leader's allocations, and the control entries — are bounded and never assumed. No
//! premise says that a key is eventually admitted (L2784): a key is owed a decision only while its
//! dependencies hold (§2.5), and the model asserts the decision.
//!
//! # Assumptions, named (§7.8, L2786–L2788)
//!
//! The identity authority never issues an ID twice and never withdraws, moves or gives out again a
//! reservation; the directory names one group for the home and routes a caller's delivery to the
//! leader of the latest term (a redirect is instantaneous); a voter's storage keeps what it
//! acknowledged; every message is attributed to its true sender (machine trust, §6.5); the timer
//! and the journal play no part in 0a's model. Raft is abstract as above: a deposed leader's
//! entries that no other voter holds are dropped at its deposition rather than kept to be
//! overwritten later.
//!
//! # Seeded defects
//!
//! Each [`Defect`] is a switch; `every_seeded_defect_is_found` finds a counterexample with each,
//! naming the property it breaks, and `the_seeded_progress_defect_is_found` one that breaks no
//! safety property and only progress (the broken variants of L2450–L2477 and L2823–L2958 that one home
//! in 0a can show).

use std::collections::hash_map::DefaultHasher;
use std::collections::{HashMap, HashSet, VecDeque};
use std::hash::{Hash, Hasher};

use stateright::{Checker, HasDiscoveries, Model, Property};

const MAX_VOTERS: usize = 3;

const A: u16 = 1;
const D: u16 = 2;
const O: u16 = 4;
const E: u16 = 8;
const S: u16 = 16;
const R: u16 = 32;
const Q: u16 = 64;
const L: u16 = 128;

const PROPERTIES: [(u16, &str); 8] = [
    (A, "(A) no committed entry is lost"),
    (D, "(D) no key applied twice"),
    (O, "(O) committed outcomes and outbox are stock-1's"),
    (E, "(E) responses are the committed completions"),
    (S, "(S) statuses are the durable status at their position"),
    (R, "(R) responses respect real time"),
    (Q, "(Q) reads return the stock at their position"),
    (L, "(L) effect IDs unique, from a block of their term"),
];

/// What a key's request does in `stock-1`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Op {
    Sell,
    Replenish(i8),
    ChangeMind,
}

/// A seeded defect.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Defect {
    /// Admission before readiness: a new leader evaluates against a prefix without its inherited
    /// proposals (L2451, L2160).
    NoReadiness,
    /// Evaluation while the preceding entry is unresolved (§1.2's serialized admission).
    NoSerialization,
    /// A new leader allocates above the highest committed ID, inside an earlier block (L2473).
    HighWaterMark,
    /// A new leader allocates from its predecessor's block, with no block of its own (L2865).
    NoOwnBlock,
    /// A voter elected without the election restriction: a log shorter than every other voter's
    /// wins (§2.1; authority uniqueness, L2784).
    NoElectionRestriction,
    /// A deposed leader answers its proposal's members as committed before anything commits.
    AnswerBeforeCommit,
    /// A status lookup of an unrecorded key executes its request (L2466, L2840).
    LookupExecutes,
    /// A mutating delivery of a recorded key made an attempt in progress and evaluated again
    /// (L2884; a retry reserves twice).
    NoRequestTableCheck,
    /// Members received after an entry's evaluation left to wait for a further delivery (L2886):
    /// a progress defect, found by the progress check and by no safety property.
    LateMembersWait,
}

#[derive(Clone, Debug)]
struct Config {
    voters: u8,
    initial: i8,
    /// Each key's operation and session.
    keys: Vec<(Op, u8)>,
    /// A strict read of the stock, by one reader.
    read: bool,
    max_batch: u8,
    /// Positions of the attempt queue (§2.5's service envelope).
    queue: u8,
    elections: u8,
    drops: u8,
    timeouts: u8,
    lookups: u8,
    block: u8,
    reserved: u8,
    authority: bool,
    max_reserved: u8,
    controls: bool,
    deposed_allocates: u8,
    defect: Option<Defect>,
}

impl Config {
    fn base(voters: u8, keys: Vec<(Op, u8)>) -> Config {
        Config {
            voters,
            initial: 1,
            keys,
            read: false,
            max_batch: 1,
            queue: 8,
            elections: 0,
            drops: 0,
            timeouts: 0,
            lookups: 0,
            block: 2,
            reserved: 4,
            authority: true,
            max_reserved: 6,
            controls: false,
            deposed_allocates: 0,
            defect: None,
        }
    }

    fn sessions(&self) -> usize {
        self.keys
            .iter()
            .map(|k| usize::from(k.1) + 1)
            .max()
            .unwrap_or(0)
    }

    /// The callers: one per key, then the reader.
    fn callers(&self) -> usize {
        self.keys.len() + usize::from(self.read)
    }

    fn reader(&self) -> u8 {
        self.keys.len() as u8
    }

    fn majority(&self) -> usize {
        usize::from(self.voters) / 2 + 1
    }
}

/// A completion's outcome as the leader evaluated it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Out {
    Committed { result: i8, effect: Option<u8> },
    Rejected,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Member {
    Completion { key: u8, out: Out },
    Status { key: u8 },
    Read,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Rec {
    Block(u8),
    NoOp,
    Members(Vec<Member>),
    Retire(u8),
    Close(u8),
    Compact(u8),
}

impl Rec {
    fn size(&self) -> u8 {
        match self {
            Rec::Members(m) => m.len() as u8,
            _ => 1,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct Entry {
    term: u8,
    rec: Rec,
}

/// What a delivery asks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
enum Ask {
    Request,
    Lookup,
    Read,
}

/// One delivery: its caller (key), the caller's slot, what it asks, and the real-time bound when
/// it was sent — the highest position of a response received or an entry committed by then.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
struct Delivery {
    key: u8,
    slot: u8,
    ask: Ask,
    bound: u8,
}

/// A group of deliveries of one key (§6.2): an attempt in progress, the lookups, or a read.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct Group {
    key: u8,
    kind: Ask,
    members: Vec<Delivery>,
    /// Received after the evaluation of the entry that answers the group.
    late: Vec<Delivery>,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct Inflight {
    index: u8,
    groups: Vec<Group>,
}

/// A leader's memory, lost with its leadership.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
struct Mem {
    queue: Vec<Group>,
    inflight: Option<Inflight>,
    /// The next effect ID of its own block, and the block's last.
    cursor: Option<(u8, u8)>,
}

/// A deposed leader still alive: it evaluates and allocates and can commit nothing.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct Deposed {
    cursor: Option<(u8, u8)>,
    groups: Vec<Group>,
    allocations: u8,
    /// Its unresolved proposal: the groups, the members and the first revision.
    proposal: Option<(Vec<Group>, Vec<Member>, u8)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
enum Resp {
    Committed { rev: u8, result: i8 },
    Rejected { rev: u8 },
    Unrecorded,
    ClosedSession,
    RetiredRequest,
    SessionRetired,
    Read { count: i8 },
    OutcomeUnknown,
    QueueFull,
    AllocationExhausted,
}

impl Resp {
    fn authoritative(self) -> bool {
        !matches!(
            self,
            Resp::OutcomeUnknown | Resp::QueueFull | Resp::AllocationExhausted
        )
    }
}

/// A reply in flight: to whom, what, and the position of the entry that answered.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
struct Reply {
    to: Delivery,
    resp: Resp,
    at: u8,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct Caller {
    slots: [bool; 2],
    decided: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct State {
    term: u8,
    leader: u8,
    log: Vec<Entry>,
    held: [u8; MAX_VOTERS],
    commit: u8,
    applied: u8,
    mem: Mem,
    deposed: Option<Deposed>,
    reserved: u8,
    callers: Vec<Caller>,
    net: Vec<Delivery>,
    replies: Vec<Reply>,
    elections: u8,
    drops: u8,
    timeouts: u8,
    lookups: u8,
    controls: u8,
    handed_out: Vec<u8>,
    rt: u8,
    broke: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Ctl {
    Retire(u8),
    Close(u8),
    Compact(u8),
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Action {
    Retry { key: u8, lookup: bool },
    Timeout { key: u8, slot: u8 },
    Arrive(Delivery),
    Evaluate,
    Refuse,
    ProposeBlock,
    ProposeNoOp,
    Control(Ctl),
    Replicate(u8),
    Commit,
    Apply,
    Elect(u8),
    DeposedAllocate,
    StepDown,
    Receive(Reply),
    Drop(Reply),
    Extend,
}

impl Action {
    /// Whether weak fairness covers the action (the published assumption above).
    fn fair(&self) -> bool {
        match self {
            Action::Retry { lookup, .. } => !lookup,
            Action::Arrive(_)
            | Action::Evaluate
            | Action::Refuse
            | Action::ProposeBlock
            | Action::ProposeNoOp
            | Action::Replicate(_)
            | Action::Commit
            | Action::Apply
            | Action::StepDown
            | Action::Receive(_)
            | Action::Extend => true,
            Action::Timeout { .. }
            | Action::Control(_)
            | Action::Elect(_)
            | Action::DeposedAllocate
            | Action::Drop(_) => false,
        }
    }
}

/// The home's state as a prefix of the log establishes it (the reference model).
#[derive(Clone, Debug, Default)]
struct Home {
    count: i8,
    completed: Vec<Option<(u8, Out)>>,
    retired: Vec<bool>,
    closed: Vec<bool>,
    compacted: Vec<bool>,
    /// Blocks: (term, block number, entry index).
    blocks: Vec<(u8, u8, usize)>,
    rev: u8,
    outbox: u8,
    sales: u8,
    broke: u16,
}

/// A key's durable status (§1.4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Status {
    Unrecorded,
    Completed(u8, Out),
    ClosedSession,
    RetiredRequest,
    SessionRetired,
}

struct Tessera {
    cfg: Config,
}

impl Tessera {
    fn effect_range(&self, k: u8) -> (u8, u8) {
        let b = self.cfg.block;
        (k * b + 1, (k + 1) * b)
    }

    /// `stock-1` on a home state: the outcome, and the count after. `id` supplies an effect ID
    /// for a sale that commits.
    fn evaluate(&self, op: Op, count: i8, id: Option<u8>) -> (Out, i8) {
        match op {
            Op::Sell if count >= 1 => (
                Out::Committed {
                    result: count - 1,
                    effect: id,
                },
                count - 1,
            ),
            Op::Sell | Op::ChangeMind => (Out::Rejected, count),
            Op::Replenish(n) => (
                Out::Committed {
                    result: count + n,
                    effect: None,
                },
                count + n,
            ),
        }
    }

    /// Replays `log`, through the member of revision `upto - 1` (all with `upto` 255), checking
    /// as it goes that each completion is `stock-1`'s (O), applied once (D), and allocated from a
    /// block of its term committed before it (L).
    fn fold(&self, log: &[Entry], upto: u8) -> Home {
        let c = &self.cfg;
        let mut h = Home {
            count: c.initial,
            completed: vec![None; c.keys.len()],
            retired: vec![false; c.keys.len()],
            closed: vec![false; c.sessions()],
            compacted: vec![false; c.sessions()],
            ..Home::default()
        };
        for (i, e) in log.iter().enumerate() {
            match &e.rec {
                Rec::Members(members) => {
                    for m in members {
                        if h.rev + 1 >= upto {
                            return h;
                        }
                        h.rev += 1;
                        if let Member::Completion { key, out } = m {
                            let k = usize::from(*key);
                            if h.completed[k].is_some() {
                                h.broke |= D;
                                continue;
                            }
                            let op = c.keys[k].0;
                            let effect = match out {
                                Out::Committed { effect, .. } => *effect,
                                Out::Rejected => None,
                            };
                            let (expected, after) = self.evaluate(op, h.count, effect);
                            if expected != *out
                                || (op == Op::Sell && after < h.count && effect.is_none())
                            {
                                h.broke |= O;
                            }
                            if let Some(id) = effect {
                                let own = h.blocks.iter().any(|&(t, b, j)| {
                                    let (lo, hi) = self.effect_range(b);
                                    t == e.term && j < i && (lo..=hi).contains(&id)
                                });
                                if !own {
                                    h.broke |= L;
                                }
                                h.outbox += 1;
                            }
                            if op == Op::Sell && matches!(out, Out::Committed { .. }) {
                                h.sales += 1;
                            }
                            h.count = after;
                            h.completed[k] = Some((h.rev, *out));
                        }
                    }
                }
                rec => {
                    if h.rev + 1 >= upto {
                        return h;
                    }
                    h.rev += 1;
                    match rec {
                        Rec::Block(b) => h.blocks.push((e.term, *b, i)),
                        Rec::Retire(k) => h.retired[usize::from(*k)] = true,
                        Rec::Close(s) => h.closed[usize::from(*s)] = true,
                        Rec::Compact(s) => h.compacted[usize::from(*s)] = true,
                        Rec::NoOp | Rec::Members(_) => {}
                    }
                }
            }
        }
        if h.outbox != h.sales {
            h.broke |= O;
        }
        h
    }

    fn status(&self, h: &Home, key: u8) -> Status {
        let k = usize::from(key);
        let session = usize::from(self.cfg.keys[k].1);
        if h.compacted[session] {
            Status::SessionRetired
        } else if h.retired[k] {
            Status::RetiredRequest
        } else if let Some((rev, out)) = h.completed[k] {
            Status::Completed(rev, out)
        } else if h.closed[session] {
            Status::ClosedSession
        } else {
            Status::Unrecorded
        }
    }

    fn revision_of(&self, log: &[Entry], n: usize) -> u8 {
        log[..n].iter().map(|e| e.rec.size()).sum()
    }

    fn ready(&self, s: &State) -> bool {
        s.log[..usize::from(s.applied)]
            .iter()
            .any(|e| e.term == s.term)
    }

    fn applied_home(&self, s: &State) -> Home {
        self.fold(&s.log[..usize::from(s.applied)], u8::MAX)
    }

    fn blocks_in_log(&self, s: &State) -> u8 {
        s.log
            .iter()
            .filter(|e| matches!(e.rec, Rec::Block(_)))
            .count() as u8
    }

    fn room(cursor: Option<(u8, u8)>) -> bool {
        cursor.is_some_and(|(next, last)| next <= last)
    }

    fn positions(&self, s: &State) -> usize {
        s.mem.queue.len() + s.mem.inflight.as_ref().map_or(0, |i| i.groups.len())
    }

    /// Whether the first group of the queue needs an effect ID now (a sale of an item in stock).
    fn needs_effect(&self, s: &State, h: &Home) -> bool {
        s.mem.queue.first().is_some_and(|g| {
            g.kind == Ask::Request
                && self.cfg.keys[usize::from(g.key)].0 == Op::Sell
                && h.count >= 1
        })
    }

    fn may_evaluate(&self, s: &State) -> bool {
        let defect = self.cfg.defect;
        let serialized = s.mem.inflight.is_none() || defect == Some(Defect::NoSerialization);
        let applied =
            usize::from(s.applied) == s.log.len() || defect == Some(Defect::NoSerialization);
        let ready = (self.ready(s) && applied) || defect == Some(Defect::NoReadiness);
        serialized && ready
    }

    fn can_evaluate(&self, s: &State) -> bool {
        if s.mem.queue.is_empty() || !self.may_evaluate(s) {
            return false;
        }
        let h = self.applied_home(s);
        !self.needs_effect(s, &h) || Self::room(s.mem.cursor)
    }

    fn can_refuse(&self, s: &State) -> bool {
        if s.mem.queue.is_empty() || !self.may_evaluate(s) {
            return false;
        }
        let h = self.applied_home(s);
        self.needs_effect(s, &h) && !Self::room(s.mem.cursor) && self.blocks_in_log(s) >= s.reserved
    }

    /// A block is proposed by a leader with none of its own term, or whose next turn needs an ID
    /// its block cannot supply (§1.1.1).
    fn can_block(&self, s: &State) -> bool {
        if s.mem.inflight.is_some()
            || Self::room(s.mem.cursor)
            || self.blocks_in_log(s) >= s.reserved
        {
            return false;
        }
        let own = s
            .log
            .iter()
            .any(|e| e.term == s.term && matches!(e.rec, Rec::Block(_)));
        !own || self.needs_effect(s, &self.applied_home(s))
    }

    fn commit_target(&self, s: &State) -> u8 {
        let c = &self.cfg;
        let len = s.log.len();
        let mut target = s.commit;
        for n in (usize::from(s.commit) + 1)..=len {
            let holders = (0..usize::from(c.voters))
                .filter(|&v| v == usize::from(s.leader) || usize::from(s.held[v]) >= n)
                .count();
            let own_term = s.log[n - 1].term == s.term;
            if holders >= c.majority() && own_term {
                target = n as u8;
            }
        }
        target
    }

    fn electable(&self, s: &State, v: u8) -> bool {
        if v == s.leader || self.cfg.defect == Some(Defect::NoElectionRestriction) {
            return true;
        }
        let len = |u: u8| {
            if u == s.leader {
                s.log.len() as u8
            } else {
                s.held[usize::from(u)]
            }
        };
        // A vote from another voter whose log is no longer than v's (§2.1's election restriction).
        (0..self.cfg.voters).any(|u| u != v && len(u) <= s.held[usize::from(v)])
    }

    fn committed_revision(&self, s: &State) -> u8 {
        self.revision_of(&s.log, usize::from(s.commit))
    }

    fn reply_all(replies: &mut Vec<Reply>, g: &Group, resp: Resp, at: u8) {
        for d in g.members.iter().chain(&g.late) {
            replies.push(Reply { to: *d, resp, at });
        }
    }

    /// What a status observation at revision `at` answers `key`.
    fn status_reply(&self, log: &[Entry], key: u8, at: u8) -> Resp {
        let h = self.fold(log, at);
        match self.status(&h, key) {
            Status::Unrecorded => Resp::Unrecorded,
            Status::Completed(rev, Out::Committed { result, .. }) => {
                Resp::Committed { rev, result }
            }
            Status::Completed(rev, Out::Rejected) => Resp::Rejected { rev },
            Status::ClosedSession => Resp::ClosedSession,
            Status::RetiredRequest => Resp::RetiredRequest,
            Status::SessionRetired => Resp::SessionRetired,
        }
    }

    /// Makes `d` a member of its key's group, or forms one at a free position (§6.2).
    fn admit(&self, s: &mut State, d: Delivery) {
        let h = self.applied_home(s);
        let kind = match d.ask {
            Ask::Request => {
                let recorded = d.key < self.cfg.reader()
                    && self.status(&h, d.key) != Status::Unrecorded
                    && self.cfg.defect != Some(Defect::NoRequestTableCheck);
                if recorded { Ask::Lookup } else { Ask::Request }
            }
            other => other,
        };
        if let Some(g) = s
            .mem
            .queue
            .iter_mut()
            .find(|g| g.key == d.key && g.kind == kind)
        {
            g.members.push(d);
            return;
        }
        if let Some(g) = s.mem.inflight.as_mut().and_then(|i| {
            i.groups
                .iter_mut()
                .find(|g| g.key == d.key && g.kind == kind)
        }) {
            g.late.push(d);
            return;
        }
        if self.positions(s) >= usize::from(self.cfg.queue) {
            s.replies.push(Reply {
                to: d,
                resp: Resp::QueueFull,
                at: 0,
            });
            return;
        }
        s.mem.queue.push(Group {
            key: d.key,
            kind,
            members: vec![d],
            late: Vec::new(),
        });
    }

    fn take_effect(s: &mut State, cursor: &mut Option<(u8, u8)>) -> Option<u8> {
        let (next, last) = (*cursor)?;
        if next > last {
            return None;
        }
        *cursor = Some((next + 1, last));
        if s.handed_out.contains(&next) {
            s.broke |= L;
        } else {
            s.handed_out.push(next);
            s.handed_out.sort_unstable();
        }
        Some(next)
    }

    fn evaluate_batch(&self, s: &mut State) {
        let c = &self.cfg;
        let mut h = self.applied_home(s);
        let mut members = Vec::new();
        let mut groups = Vec::new();
        let mut cursor = s.mem.cursor;
        while groups.len() < usize::from(c.max_batch) && !s.mem.queue.is_empty() {
            let g = s.mem.queue[0].clone();
            // Step 3 of serialized admission (§1.2) checks request and session identity against
            // the fully applied state: an attempt whose key is recorded there by now (an inherited
            // proposal applied after it arrived, or its session closed) is answered by an
            // observation of the request table and never runs.
            let recorded = g.kind == Ask::Request
                && self.status(&h, g.key) != Status::Unrecorded
                && c.defect != Some(Defect::NoRequestTableCheck);
            let member = match g.kind {
                Ask::Read => Member::Read,
                Ask::Request if recorded => Member::Status { key: g.key },
                Ask::Lookup
                    if !(c.defect == Some(Defect::LookupExecutes)
                        && self.status(&h, g.key) == Status::Unrecorded) =>
                {
                    Member::Status { key: g.key }
                }
                Ask::Request | Ask::Lookup => {
                    let op = c.keys[usize::from(g.key)].0;
                    let id = if op == Op::Sell && h.count >= 1 {
                        match Self::take_effect(s, &mut cursor) {
                            Some(id) => Some(id),
                            None => break,
                        }
                    } else {
                        None
                    };
                    if g.kind == Ask::Lookup {
                        // §1.4: a status lookup is never executed.
                        s.broke |= S;
                    }
                    let (out, after) = self.evaluate(op, h.count, id);
                    h.count = after;
                    h.completed[usize::from(g.key)] = Some((0, out));
                    Member::Completion { key: g.key, out }
                }
            };
            members.push(member);
            groups.push(s.mem.queue.remove(0));
        }
        if members.is_empty() {
            return;
        }
        s.mem.cursor = cursor;
        s.log.push(Entry {
            term: s.term,
            rec: Rec::Members(members),
        });
        s.mem.inflight = Some(Inflight {
            index: (s.log.len() - 1) as u8,
            groups,
        });
    }

    fn apply(&self, s: &mut State) {
        let i = usize::from(s.applied);
        s.applied += 1;
        let entry = s.log[i].clone();
        if let Rec::Block(b) = entry.rec
            && entry.term == s.term
        {
            let (lo, hi) = self.effect_range(b);
            s.mem.cursor = Some((lo, hi));
        }
        if let Rec::Close(session) = entry.rec {
            // §6.2: an attempt in progress that has proposed nothing ends unevaluated, its group
            // joining the key's lookups.
            let mut queue = std::mem::take(&mut s.mem.queue);
            for g in queue.iter_mut() {
                if g.kind == Ask::Request && self.cfg.keys[usize::from(g.key)].1 == session {
                    g.kind = Ask::Lookup;
                }
            }
            let mut merged: Vec<Group> = Vec::new();
            for g in queue {
                if let Some(m) = merged
                    .iter_mut()
                    .find(|m| m.key == g.key && m.kind == g.kind)
                {
                    m.members.extend(g.members);
                } else {
                    merged.push(g);
                }
            }
            s.mem.queue = merged;
        }
        let answering = s
            .mem
            .inflight
            .as_ref()
            .is_some_and(|f| usize::from(f.index) == i);
        if !answering {
            return;
        }
        let inflight = s.mem.inflight.take().expect("answering");
        let start = self.revision_of(&s.log, i) + 1;
        if let Rec::Members(members) = &entry.rec {
            for (n, (g, m)) in inflight.groups.iter().zip(members).enumerate() {
                let at = start + n as u8;
                let resp = match m {
                    Member::Completion {
                        out: Out::Committed { result, .. },
                        ..
                    } => Resp::Committed {
                        rev: at,
                        result: *result,
                    },
                    Member::Completion {
                        out: Out::Rejected, ..
                    } => Resp::Rejected { rev: at },
                    Member::Status { key } => self.status_reply(&s.log, *key, at),
                    Member::Read => Resp::Read {
                        count: self.fold(&s.log, at).count,
                    },
                };
                let on_time = Group {
                    late: Vec::new(),
                    ..g.clone()
                };
                Self::reply_all(&mut s.replies, &on_time, resp, at);
            }
        }
        // Members received after the evaluation are answered by a further observation (§6.2).
        if self.cfg.defect == Some(Defect::LateMembersWait) {
            return;
        }
        for g in inflight.groups {
            for d in g.late {
                let d = Delivery {
                    ask: if d.ask == Ask::Read {
                        Ask::Read
                    } else {
                        Ask::Lookup
                    },
                    ..d
                };
                self.admit(s, d);
            }
        }
    }

    fn depose(&self, s: &mut State) {
        let mem = std::mem::take(&mut s.mem);
        let mut groups = mem.queue;
        let mut proposal = None;
        if let Some(f) = mem.inflight {
            if let Some(Entry {
                rec: Rec::Members(m),
                ..
            }) = s.log.get(usize::from(f.index))
            {
                proposal = Some((
                    f.groups.clone(),
                    m.clone(),
                    self.revision_of(&s.log, usize::from(f.index)) + 1,
                ));
            }
            groups.extend(f.groups);
        }
        if let Some(old) = s.deposed.take() {
            for g in old.groups {
                Self::reply_all(&mut s.replies, &g, Resp::OutcomeUnknown, 0);
            }
        }
        s.deposed = Some(Deposed {
            cursor: mem.cursor,
            groups,
            allocations: self.cfg.deposed_allocates,
            proposal,
        });
    }

    fn elect(&self, s: &mut State, v: u8) {
        let c = &self.cfg;
        s.elections -= 1;
        let old_cursor = s.mem.cursor;
        let kept = if v == s.leader {
            s.log.len() as u8
        } else {
            s.held[usize::from(v)]
        };
        if kept < s.commit {
            s.broke |= A;
            s.commit = kept;
        }
        if v == s.leader {
            // A restart that keeps its durable state: a new term; its memory is lost, and every
            // caller waiting on it learns nothing (OutcomeUnknown, for the caller's retry).
            let mem = std::mem::take(&mut s.mem);
            for g in mem
                .queue
                .iter()
                .chain(mem.inflight.iter().flat_map(|f| f.groups.iter()))
            {
                Self::reply_all(&mut s.replies, g, Resp::OutcomeUnknown, 0);
            }
        } else {
            self.depose(s);
        }
        s.log.truncate(usize::from(kept));
        for h in s.held.iter_mut() {
            *h = (*h).min(kept);
        }
        s.held[usize::from(s.leader)] = kept;
        s.held[usize::from(v)] = kept;
        s.leader = v;
        s.term += 1;
        s.applied = s.commit;
        s.mem = Mem::default();
        match c.defect {
            Some(Defect::NoOwnBlock) => s.mem.cursor = old_cursor,
            Some(Defect::HighWaterMark) => {
                let h = self.fold(&s.log[..usize::from(s.commit)], u8::MAX);
                let highest = h
                    .completed
                    .iter()
                    .filter_map(|c| match c {
                        Some((
                            _,
                            Out::Committed {
                                effect: Some(id), ..
                            },
                        )) => Some(*id),
                        _ => None,
                    })
                    .max();
                if let Some(id) = highest {
                    let b = (id - 1) / c.block;
                    s.mem.cursor = Some((id + 1, self.effect_range(b).1));
                }
            }
            _ => {}
        }
    }

    fn step_down(&self, s: &mut State) {
        let d = s.deposed.take().expect("a deposed leader");
        let mut answered: HashSet<u8> = HashSet::new();
        if self.cfg.defect == Some(Defect::AnswerBeforeCommit)
            && let Some((groups, members, start)) = &d.proposal
        {
            for (n, (g, m)) in groups.iter().zip(members).enumerate() {
                let at = start + n as u8;
                if let Member::Completion {
                    out: Out::Committed { result, .. },
                    ..
                } = m
                {
                    Self::reply_all(
                        &mut s.replies,
                        g,
                        Resp::Committed {
                            rev: at,
                            result: *result,
                        },
                        at,
                    );
                    answered.insert(g.key);
                }
            }
        }
        for g in d.groups {
            if !answered.contains(&g.key) {
                Self::reply_all(&mut s.replies, &g, Resp::OutcomeUnknown, 0);
            }
        }
    }

    /// The checks of a reply that its caller receives: (E), (S), (R), (Q).
    fn receive(&self, s: &mut State, r: Reply) {
        let caller = &mut s.callers[usize::from(r.to.key)];
        caller.slots[usize::from(r.to.slot)] = false;
        if !r.resp.authoritative() {
            return;
        }
        if r.at <= r.to.bound {
            s.broke |= R;
        }
        let committed = &s.log[..usize::from(s.commit)];
        let committed_rev = self.revision_of(&s.log, usize::from(s.commit));
        if r.at > committed_rev {
            s.broke |= S;
        }
        let decided = match r.resp {
            Resp::Read { count } => {
                if self.fold(committed, r.at + 1).count != count {
                    s.broke |= Q;
                }
                true
            }
            Resp::Committed { rev, result } => {
                let h = self.fold(committed, u8::MAX);
                if !matches!(h.completed[usize::from(r.to.key)], Some((r2, Out::Committed { result: x, .. })) if r2 == rev && x == result)
                {
                    s.broke |= E;
                }
                if !matches!(
                    self.status_reply(committed, r.to.key, r.at + 1),
                    Resp::Committed { .. }
                ) {
                    s.broke |= S;
                }
                true
            }
            Resp::Rejected { rev } => {
                let h = self.fold(committed, u8::MAX);
                if h.completed[usize::from(r.to.key)] != Some((rev, Out::Rejected)) {
                    s.broke |= E;
                }
                if !matches!(
                    self.status_reply(committed, r.to.key, r.at + 1),
                    Resp::Rejected { .. }
                ) {
                    s.broke |= S;
                }
                true
            }
            status => {
                if self.status_reply(committed, r.to.key, r.at + 1) != status {
                    s.broke |= S;
                }
                status != Resp::Unrecorded
            }
        };
        s.rt = s.rt.max(r.at);
        if decided {
            s.callers[usize::from(r.to.key)].decided = true;
        }
    }

    /// Whether `key` is owed a decision in `s` (§2.5, row 1): undecided, and its dependencies
    /// hold — work that allocates needs a block of the leader's term with room, the unused
    /// reservation, or the identity authority (§1.1.1).
    fn owed(&self, s: &State, key: usize) -> bool {
        if s.callers[key].decided {
            return false;
        }
        if key < self.cfg.keys.len() && self.cfg.keys[key].0 == Op::Sell {
            let h = self.applied_home(s);
            let supply = Self::room(s.mem.cursor)
                || self.blocks_in_log(s) < s.reserved
                || (self.cfg.authority && s.reserved < self.cfg.max_reserved);
            if h.count >= 1 && h.completed[key].is_none() && !supply {
                return false;
            }
        }
        true
    }
}

impl Model for Tessera {
    type State = State;
    type Action = Action;

    fn init_states(&self) -> Vec<State> {
        let c = &self.cfg;
        vec![State {
            term: 1,
            leader: 0,
            log: Vec::new(),
            held: [0; MAX_VOTERS],
            commit: 0,
            applied: 0,
            mem: Mem::default(),
            deposed: None,
            reserved: c.reserved,
            callers: vec![
                Caller {
                    slots: [false; 2],
                    decided: false
                };
                c.callers()
            ],
            net: Vec::new(),
            replies: Vec::new(),
            elections: c.elections,
            drops: c.drops,
            timeouts: c.timeouts,
            lookups: c.lookups,
            controls: 0,
            handed_out: Vec::new(),
            rt: 0,
            broke: 0,
        }]
    }

    fn actions(&self, s: &State, out: &mut Vec<Action>) {
        let c = &self.cfg;
        for (k, caller) in s.callers.iter().enumerate() {
            let key = k as u8;
            if caller.decided {
                continue;
            }
            let busy = caller.slots.iter().any(|b| *b);
            if !busy {
                out.push(Action::Retry { key, lookup: false });
                if s.lookups > 0 && key < c.reader() {
                    out.push(Action::Retry { key, lookup: true });
                }
            } else if s.timeouts > 0
                && let Some(slot) = (0..2).find(|&sl| !caller.slots[sl])
            {
                out.push(Action::Timeout {
                    key,
                    slot: slot as u8,
                });
            }
        }
        let mut seen = HashSet::new();
        for d in &s.net {
            if seen.insert(*d) {
                out.push(Action::Arrive(*d));
            }
        }
        if self.can_evaluate(s) {
            out.push(Action::Evaluate);
        }
        if self.can_refuse(s) {
            out.push(Action::Refuse);
        }
        if self.can_block(s) {
            out.push(Action::ProposeBlock);
        } else if s.mem.inflight.is_none() && !s.log.iter().any(|e| e.term == s.term) {
            out.push(Action::ProposeNoOp);
        }
        if c.controls
            && s.mem.inflight.is_none()
            && self.ready(s)
            && usize::from(s.applied) == s.log.len()
        {
            let h = self.applied_home(s);
            for k in 0..c.keys.len() {
                if h.completed[k].is_some() && !h.retired[k] && s.controls & (1 << k) == 0 {
                    out.push(Action::Control(Ctl::Retire(k as u8)));
                }
            }
            for session in 0..c.sessions() {
                let bit = 1 << (4 + session);
                if !h.closed[session] && s.controls & bit == 0 {
                    out.push(Action::Control(Ctl::Close(session as u8)));
                }
                let all_retired = (0..c.keys.len()).all(|k| {
                    usize::from(c.keys[k].1) != session || h.completed[k].is_none() || h.retired[k]
                });
                if h.closed[session] && !h.compacted[session] && all_retired {
                    out.push(Action::Control(Ctl::Compact(session as u8)));
                }
            }
        }
        for v in 0..c.voters {
            if v != s.leader && usize::from(s.held[usize::from(v)]) < s.log.len() {
                out.push(Action::Replicate(v));
            }
        }
        if self.commit_target(s) > s.commit {
            out.push(Action::Commit);
        }
        if s.applied < s.commit {
            out.push(Action::Apply);
        }
        if s.elections > 0 {
            for v in 0..c.voters {
                if self.electable(s, v) {
                    out.push(Action::Elect(v));
                }
            }
        }
        if let Some(d) = &s.deposed {
            if d.allocations > 0 && Self::room(d.cursor) {
                out.push(Action::DeposedAllocate);
            }
            out.push(Action::StepDown);
        }
        let mut seen = HashSet::new();
        for r in &s.replies {
            if seen.insert(*r) {
                out.push(Action::Receive(*r));
                if s.drops > 0 {
                    out.push(Action::Drop(*r));
                }
            }
        }
        if c.authority && s.reserved < c.max_reserved && self.blocks_in_log(s) >= s.reserved {
            out.push(Action::Extend);
        }
    }

    fn next_state(&self, last: &State, action: Action) -> Option<State> {
        let c = &self.cfg;
        let mut s = last.clone();
        match action {
            Action::Retry { key, lookup } => {
                if lookup {
                    s.lookups -= 1;
                }
                s.callers[usize::from(key)].slots[0] = true;
                let ask = if key == c.reader() && c.read {
                    Ask::Read
                } else if lookup {
                    Ask::Lookup
                } else {
                    Ask::Request
                };
                let bound = s.rt.max(self.committed_revision(&s));
                s.net.push(Delivery {
                    key,
                    slot: 0,
                    ask,
                    bound,
                });
            }
            Action::Timeout { key, slot } => {
                s.timeouts -= 1;
                s.callers[usize::from(key)].slots[usize::from(slot)] = true;
                let ask = if key == c.reader() && c.read {
                    Ask::Read
                } else {
                    Ask::Request
                };
                let bound = s.rt.max(self.committed_revision(&s));
                s.net.push(Delivery {
                    key,
                    slot,
                    ask,
                    bound,
                });
            }
            Action::Arrive(d) => {
                let i = s.net.iter().position(|x| *x == d)?;
                s.net.remove(i);
                self.admit(&mut s, d);
            }
            Action::Evaluate => self.evaluate_batch(&mut s),
            Action::Refuse => {
                let g = s.mem.queue.remove(0);
                Self::reply_all(&mut s.replies, &g, Resp::AllocationExhausted, 0);
            }
            Action::ProposeBlock => {
                let k = self.blocks_in_log(&s);
                s.log.push(Entry {
                    term: s.term,
                    rec: Rec::Block(k),
                });
                s.mem.inflight = Some(Inflight {
                    index: (s.log.len() - 1) as u8,
                    groups: Vec::new(),
                });
            }
            Action::ProposeNoOp => {
                s.log.push(Entry {
                    term: s.term,
                    rec: Rec::NoOp,
                });
                s.mem.inflight = Some(Inflight {
                    index: (s.log.len() - 1) as u8,
                    groups: Vec::new(),
                });
            }
            Action::Control(ctl) => {
                let rec = match ctl {
                    Ctl::Retire(k) => {
                        s.controls |= 1 << k;
                        Rec::Retire(k)
                    }
                    Ctl::Close(session) => {
                        s.controls |= 1 << (4 + session);
                        Rec::Close(session)
                    }
                    Ctl::Compact(session) => Rec::Compact(session),
                };
                s.log.push(Entry { term: s.term, rec });
                s.mem.inflight = Some(Inflight {
                    index: (s.log.len() - 1) as u8,
                    groups: Vec::new(),
                });
            }
            Action::Replicate(v) => s.held[usize::from(v)] = s.log.len() as u8,
            Action::Commit => {
                s.commit = self.commit_target(&s);
                s.broke |= self.fold(&s.log[..usize::from(s.commit)], u8::MAX).broke;
            }
            Action::Apply => self.apply(&mut s),
            Action::Elect(v) => self.elect(&mut s, v),
            Action::DeposedAllocate => {
                let mut d = s.deposed.take().expect("a deposed leader");
                d.allocations -= 1;
                let mut cursor = d.cursor;
                let _ = Self::take_effect(&mut s, &mut cursor);
                d.cursor = cursor;
                s.deposed = Some(d);
            }
            Action::StepDown => self.step_down(&mut s),
            Action::Receive(r) => {
                let i = s.replies.iter().position(|x| *x == r)?;
                s.replies.remove(i);
                self.receive(&mut s, r);
            }
            Action::Drop(r) => {
                let i = s.replies.iter().position(|x| *x == r)?;
                s.replies.remove(i);
                s.drops -= 1;
                s.callers[usize::from(r.to.key)].slots[usize::from(r.to.slot)] = false;
            }
            Action::Extend => s.reserved += 1,
        }
        s.net.sort_unstable();
        s.replies.sort_unstable();
        Some(s)
    }

    fn properties(&self) -> Vec<Property<Self>> {
        PROPERTIES
            .iter()
            .map(|&(bit, name)| match bit {
                A => Property::always(name, |_, s: &State| s.broke & A == 0),
                D => Property::always(name, |_, s: &State| s.broke & D == 0),
                O => Property::always(name, |_, s: &State| s.broke & O == 0),
                E => Property::always(name, |_, s: &State| s.broke & E == 0),
                S => Property::always(name, |_, s: &State| s.broke & S == 0),
                R => Property::always(name, |_, s: &State| s.broke & R == 0),
                Q => Property::always(name, |_, s: &State| s.broke & Q == 0),
                _ => Property::always(name, |_, s: &State| s.broke & L == 0),
            })
            .collect()
    }
}

// ----- the progress check over the enumerated graph ----------------------------------------------

/// What the enumeration found: the states, and the progress counterexamples.
struct Progress {
    states: usize,
    stuck: Vec<String>,
}

fn fingerprint(s: &State) -> u64 {
    let mut h = DefaultHasher::new();
    s.hash(&mut h);
    h.finish()
}

fn progress(model: &Tessera) -> Progress {
    // States by their 64-bit fingerprints, as stateright keeps them.
    let mut ids: HashMap<u64, u32> = HashMap::new();
    let mut states: Vec<State> = Vec::new();
    let mut edges: Vec<Vec<(Action, u32)>> = Vec::new();
    let mut queue = VecDeque::new();
    for s in model.init_states() {
        ids.insert(fingerprint(&s), 0);
        states.push(s);
        queue.push_back(0u32);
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
            let next = match ids.get(&fingerprint(&t)) {
                Some(&n) => n,
                None => {
                    let n = states.len() as u32;
                    ids.insert(fingerprint(&t), n);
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
    let sccs = tarjan(&edges);
    let mut stuck = Vec::new();
    let keys = model.cfg.callers();
    for comp in sccs {
        let members: HashSet<u32> = comp.iter().copied().collect();
        let owed: Vec<usize> = (0..keys)
            .filter(|&k| comp.iter().all(|&v| model.owed(&states[v as usize], k)))
            .collect();
        if owed.is_empty() {
            continue;
        }
        // Weakly fair behaviours can stay in the component only if every fair action enabled in
        // all of its states is taken inside it.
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
                "keys {owed:?} undecided in a fair component of {} state(s), e.g. {:?}",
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

// ----- the runs ------------------------------------------------------------------------------------

struct Found {
    states: usize,
    broken: Vec<&'static str>,
    /// The shortest counterexample of each broken property, as its actions.
    paths: Vec<String>,
}

fn safety(cfg: Config) -> Found {
    let checker = Tessera { cfg }.checker().spawn_bfs().join();
    let discoveries = checker.discoveries();
    let mut broken: Vec<&'static str> = discoveries.keys().copied().collect();
    broken.sort_unstable();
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
        paths,
    }
}

/// Safety and progress of one configuration, with no defect: nothing may break, nothing stick.
#[track_caller]
fn holds(name: &str, cfg: Config) {
    let found = safety(cfg.clone());
    assert!(
        found.broken.is_empty(),
        "{name}: {} states, broken: {:?}\n{}",
        found.states,
        found.broken,
        found.paths.join("\n")
    );
    let p = progress(&Tessera { cfg });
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
        "{name}: {} states, every property holds, no fair component leaves a key undecided",
        p.states
    );
}

fn sale_race() -> Vec<(Op, u8)> {
    vec![(Op::Sell, 0), (Op::Sell, 1)]
}

/// One voter, two buyers racing for the last item, a restart, a lost reply, a retry sent while a
/// delivery is outstanding (§7.2's core case on one replica).
#[test]
fn one_voter_race_with_restart_and_retries() {
    let mut cfg = Config::base(1, sale_race());
    cfg.elections = 1;
    cfg.drops = 1;
    cfg.timeouts = 1;
    holds("one voter", cfg);
}

/// Three voters, the race, and a change of leader at any point: inherited and excluded
/// proposals, readiness, a deposed leader that still allocates (§2.5, claim 3; §1.1.1).
#[test]
fn three_voters_inherited_and_excluded_proposals() {
    let mut cfg = Config::base(3, sale_race());
    cfg.elections = 1;
    cfg.deposed_allocates = 1;
    holds("three voters", cfg);
}

/// Three voters, a replenishment beside the race, and a lost reply.
#[test]
fn three_voters_replenish_and_a_lost_reply() {
    let mut cfg = Config::base(3, vec![(Op::Sell, 0), (Op::Replenish(1), 1)]);
    cfg.initial = 0;
    cfg.drops = 1;
    cfg.elections = 1;
    holds("replenish", cfg);
}

/// Home batches at `maxBatch = 2` (§1.2; §7.1: the model carries `maxBatch` from its first
/// version), with a change of leader.
#[test]
fn batches_of_two() {
    let mut cfg = Config::base(3, sale_race());
    cfg.max_batch = 2;
    cfg.elections = 1;
    holds("batches", cfg);
    let mut cfg = Config::base(1, vec![(Op::Sell, 0), (Op::Sell, 1), (Op::ChangeMind, 2)]);
    cfg.max_batch = 2;
    holds("batches of three keys", cfg);
}

/// Every durable status with non-authoritative answers between: lookups of keys that have not
/// run, retirement, session closure and compaction, and lost replies (§1.4, §1.5).
#[test]
fn every_status_with_lookups_retirement_and_sessions() {
    let mut cfg = Config::base(1, vec![(Op::Sell, 0), (Op::Replenish(1), 1)]);
    cfg.controls = true;
    cfg.lookups = 1;
    holds("statuses", cfg);
}

/// A strict read beside the race, with a change of leader (§2.3; L2161: a committed but unapplied
/// sale is not missed by a new leader's read).
#[test]
fn a_strict_read_across_a_change_of_leader() {
    let mut cfg = Config::base(1, sale_race());
    cfg.read = true;
    cfg.elections = 1;
    holds("read", cfg);
}

/// Allocation: blocks of one ID, a reservation of two blocks, two changes of leader (restarts of
/// the one voter, each a new term that needs a block) — exhaustion refuses work that allocates
/// with `AllocationExhausted`, work that allocates nothing goes on, and the identity authority's
/// extension lets the sale commit (§1.1.1, §2.5).
#[test]
fn allocation_exhaustion_and_extension() {
    let mut cfg = Config::base(1, vec![(Op::Sell, 0), (Op::Replenish(1), 1)]);
    cfg.block = 1;
    cfg.reserved = 2;
    cfg.max_reserved = 4;
    cfg.elections = 2;
    holds("allocation", cfg);
}

/// With the identity authority away and the reservation spent, work that allocates is suspended
/// and nothing else (§2.5): the replenishment and the sold-out sale are still decided.
#[test]
fn allocation_suspended_without_the_authority() {
    let mut cfg = Config::base(1, vec![(Op::Sell, 0), (Op::Replenish(1), 1)]);
    cfg.block = 1;
    cfg.reserved = 1;
    cfg.authority = false;
    cfg.elections = 1;
    holds("no authority", cfg);
}

/// The progress defect: a retry received after its key's entry was evaluated, its first reply
/// lost, is never answered — a fair component (a terminal state) leaves the key undecided, while
/// every safety property holds.
#[test]
fn the_seeded_progress_defect_is_found() {
    let mut cfg = Config::base(1, vec![(Op::Sell, 0)]);
    cfg.drops = 1;
    cfg.timeouts = 1;
    cfg.defect = Some(Defect::LateMembersWait);
    let found = safety(cfg.clone());
    assert!(
        found.broken.is_empty(),
        "no safety property breaks: {:?}",
        found.broken
    );
    let p = progress(&Tessera { cfg });
    assert!(
        !p.stuck.is_empty(),
        "the progress check must find the key left undecided ({} states)",
        p.states
    );
    eprintln!(
        "LateMembersWait: {} fair component(s) among {} states leave a key undecided",
        p.stuck.len(),
        p.states
    );
}

/// Each seeded defect breaks the property it should.
#[test]
fn every_seeded_defect_is_found() {
    let race3 = |elections: u8| {
        let mut cfg = Config::base(3, sale_race());
        cfg.elections = elections;
        cfg
    };
    let cases: Vec<(Defect, Config, &str)> = vec![
        (
            Defect::NoReadiness,
            {
                let mut c = Config::base(3, vec![(Op::Sell, 0), (Op::Replenish(1), 1)]);
                c.elections = 1;
                c
            },
            "(O) committed outcomes and outbox are stock-1's",
        ),
        (
            Defect::NoSerialization,
            Config::base(1, sale_race()),
            "(O) committed outcomes and outbox are stock-1's",
        ),
        (
            Defect::HighWaterMark,
            {
                let mut c = race3(1);
                c.initial = 2;
                c.deposed_allocates = 1;
                c
            },
            "(L) effect IDs unique, from a block of their term",
        ),
        (
            Defect::NoOwnBlock,
            {
                let mut c = race3(1);
                c.initial = 2;
                c.deposed_allocates = 1;
                c
            },
            "(L) effect IDs unique, from a block of their term",
        ),
        (
            Defect::NoElectionRestriction,
            race3(1),
            "(A) no committed entry is lost",
        ),
        (
            Defect::AnswerBeforeCommit,
            race3(1),
            "(E) responses are the committed completions",
        ),
        (
            Defect::LookupExecutes,
            {
                let mut c = Config::base(1, sale_race());
                c.lookups = 1;
                c
            },
            "(S) statuses are the durable status at their position",
        ),
        (
            Defect::NoRequestTableCheck,
            {
                let mut c = Config::base(1, vec![(Op::Sell, 0)]);
                c.initial = 2;
                c.drops = 1;
                c
            },
            "(D) no key applied twice",
        ),
    ];
    for (defect, mut cfg, property) in cases {
        cfg.defect = Some(defect);
        let checker = Tessera { cfg }
            .checker()
            .finish_when(HasDiscoveries::AnyOf([property].into_iter().collect()))
            .spawn_bfs()
            .join();
        let path = checker.discovery(property);
        assert!(
            path.is_some(),
            "{defect:?} must break {property}; found {:?}",
            checker.discoveries().keys()
        );
        eprintln!(
            "{defect:?}: {property} broken in {} steps",
            path.expect("a counterexample").into_actions().len()
        );
    }
}
