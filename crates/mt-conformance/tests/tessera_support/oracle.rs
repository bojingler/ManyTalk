//! The oracle of TESSERA §7.2 (L2129–L2150) for one home, the operation specification `stock-1`
//! of `tessera/docs/history-format.md`, and the durable-status order of §1.4.
//!
//! **What it takes as given.** The operation specification, the invocations with their keys,
//! bindings and arguments, and the committed log as the evidence that §7.2 lets it use: the order
//! of the home's transitions (each entry advances the home revision by one), what was published
//! and allocated, and so what is spent at a revision (§1.1.1, L2149). It never takes a logged
//! answer as an expected result (L2131): every outcome, read, status and receipt is computed again
//! from `stock-1` over the log's order and compared with what the log records and with what each
//! caller received.
//!
//! **What it finds.** One serial history explaining every authoritative response (§0.1): the log's
//! order, in which each authoritative response is given a position — a completion answers the
//! deliveries of its key, a logged status observation answers a lookup or a retry, a read
//! observation a strict read, a `NoOp` a query's failure (§2.3, §6.2) — where the status it
//! reports stands, in real time: a response received before an invocation began is placed before
//! it (§0.1). Positions are chosen greedily in order of invocation, the earliest that real time
//! allows, which finds a placement whenever one exists, the constraints being of the form "after".
//! `NotAdmitted` and `OutcomeUnknown` stand outside the order and are checked against rules 5 and
//! 6 of §1.4 (L2133): a refused delivery never runs, and a refusal never carries a reason that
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
//! every allocation block.

use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};
use std::fmt;

use super::history::{
    Binding, Body, Disposition, EffectRecord, Entry, History, Key, Observation, Oid, Op, Outcome,
    Query, QueryRef, RangeKind, Record, Response, Retired, RetiredKey, Value, hex,
};
use super::sha384::sha384;
use super::tce::{self, Tce};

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
    /// A recorded outcome that `stock-1` does not give at its position.
    Outcome,
    /// The outbox: each committed sale exactly one instruction, in order, none for a rejection.
    Outbox,
    /// A receipt that differs from the key's other receipts, or from what it must hold (R7).
    Receipt,
    /// A response whose content `stock-1` does not give, or of a kind its op cannot have.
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
    /// A refusal with a reason that §1.4 requires recorded.
    NotAdmitted,
    /// `NotYetPublished` or `ObjectGone` that the committed prefix contradicts (§1.1.1, L2149).
    Spent,
    /// A logged observation whose answer is not the one at its position.
    Observation,
    /// A strict read whose result is not the query's at its revision.
    Read,
    /// A disposition that does not match the completion or the session's admissions.
    Disposition,
    /// A retirement that §1.5's four conditions do not allow, or a retired key that runs again.
    Retirement,
    /// A compaction that conditions 1, 2 and 4 of §1.5 do not allow.
    Compaction,
    /// A tick that the ledger of elapsed time does not allow (§1.5 'Ticks').
    Ledger,
    /// A checkpoint's inclusion that names no cut entry, or a set of voters that does not qualify
    /// (§1.5 'Inclusion lag', Appendix A).
    Checkpoint,
    /// A reservation out of order, given out again or overlapping another, or a block outside
    /// every reservation of the home (§1.1.1).
    Reservation,
    /// Outside what the oracle can decide (an operation `stock-1` does not define).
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
/// legal and worth saying, such as a sender that reused an attempt ID (L2148).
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

/// Checks a history.
pub fn check(h: &History) -> Verdict {
    let mut o = Oracle::new(h);
    if o.header() {
        o.deliveries();
        o.replay();
        o.observations();
        o.responses();
    }
    o.v
}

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
}

impl Delivery {
    fn key(&self) -> Option<(&Key, &Binding, bool)> {
        match &self.op {
            Op::Request { key, binding } => Some((key, binding, false)),
            Op::Lookup { key, binding } => Some((key, binding, true)),
            Op::Query(_) => None,
        }
    }

    /// Answered with a refusal that says this delivery proposed nothing and will not run (§1.4,
    /// rule 6; §6.2): it is not the delivery that ran its key.
    fn refused(&self) -> bool {
        matches!(
            self.reply,
            Some((
                _,
                Response::NotAdmitted { .. }
                    | Response::Redirect
                    | Response::BindingNotRetained
                    | Response::Malformed
                    | Response::Unauthorized
            ))
        )
    }
}

#[derive(Clone, Copy)]
struct Block {
    revision: u64,
    term: u64,
    serials: Option<(u64, u64)>,
    effects: Option<(u64, u64)>,
}

struct Completion {
    seq: u64,
    index: u64,
    revision: u64,
    binding: Binding,
    /// The outcome `stock-1` gives (where the oracle could compute one), else the recorded one.
    outcome: Outcome,
    effects: Vec<EffectRecord>,
}

/// A key's durable status at a position (§1.4), as the log's prefix before it establishes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Status {
    Unrecorded,
    Completed { committed: bool },
    ClosedSession,
    RetiredRequest(Retired),
    SessionRetired(Disposition),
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
        }
    }

    /// R8's `OBS` answers this status may be logged as: a compaction's record may since have
    /// been dropped, so `SessionRetired` may also be logged with no disposition; `RetiredRequest`
    /// as edition 16's 4, which carries no disposition, or as the port's edition MT-1's 8 or 9,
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
        }
    }
}

/// What `stock-1` gives a strict query at a position.
#[derive(Clone, Debug, PartialEq, Eq)]
enum QueryOutcome {
    Read(Value),
    Fails {
        reason: u32,
        detail: Value,
    },
    /// The receiver is not published: `NotYetPublished` or `ObjectGone`, by the position named.
    Unpublished,
    MutationRequiresRequest,
    Unsupported(String),
}

/// What `stock-1` gives a keyed request at a position.
enum RequestOutcome {
    Outcome(Outcome, i128),
    Unpublished,
    Unsupported(String),
}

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
    count_before: Vec<i128>,
    root: Option<Oid>,
    published: HashMap<Oid, u64>,
    blocks: Vec<Block>,
    effect_ids: HashMap<Oid, u64>,
    completions: HashMap<Key, Completion>,
    /// `H(TCE(KEY))` of every key completed so far, for the retirements that name a digest alone.
    digests: HashMap<Vec<u8>, Key>,
    retired: HashMap<Key, u64>,
    /// The revision and the index of the `SessionClose` that first closed each session.
    closed: HashMap<u64, (u64, u64)>,
    compacted: HashMap<u64, (u64, Disposition)>,
    /// The ledger of elapsed time (§1.5): the last tick, and the timer's span credited so far,
    /// before division by the rate bound.
    last_tick: Option<TickAt>,
    credited: u128,
    /// The indices of the checkpoint cut entries so far.
    cuts: HashSet<u64>,
    /// The verified inclusions in qualifying manifests so far, in log order.
    inclusions: Vec<Inclusion>,
    /// The home's reservations so far, by kind, in order of number from 1 (version 2).
    oid_ranges: Vec<(u64, u64)>,
    effect_ranges: Vec<(u64, u64)>,
    status_obs: HashMap<Key, Vec<u64>>,
    read_obs: HashMap<u64, (QueryRef, Value)>,
    noops: Vec<u64>,
    outbox: Vec<(u64, Value)>,
}

impl<'h> Oracle<'h> {
    fn new(h: &'h History) -> Self {
        Oracle {
            h,
            v: Verdict::default(),
            deliveries: Vec::new(),
            log: Vec::new(),
            base: 0,
            count_before: Vec::new(),
            root: None,
            published: HashMap::new(),
            blocks: Vec::new(),
            effect_ids: HashMap::new(),
            completions: HashMap::new(),
            digests: HashMap::new(),
            retired: HashMap::new(),
            closed: HashMap::new(),
            compacted: HashMap::new(),
            last_tick: None,
            credited: 0,
            cuts: HashSet::new(),
            inclusions: Vec::new(),
            oid_ranges: h.header.profile.oids.into_iter().collect(),
            effect_ranges: h.header.profile.effect_ids.into_iter().collect(),
            status_obs: HashMap::new(),
            read_obs: HashMap::new(),
            noops: Vec::new(),
            outbox: Vec::new(),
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

    fn header(&mut self) -> bool {
        let hd = &self.h.header;
        if hd.operations != "stock-1" {
            let msg = format!(
                "the operation specification {:?} is not stock-1",
                hd.operations
            );
            self.reject(Check::Unsupported, None, msg);
            return false;
        }
        if hd.voters == 0 || hd.max_batch == 0 {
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
                    });
                }
                Body::Reply {
                    connection,
                    attempt,
                    response,
                } => match open.get_mut(&(*connection, attempt.clone())).and_then(VecDeque::pop_front) {
                    Some(i) => self.deliveries[i].reply = Some((ev.seq, response.clone())),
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
                Body::Dropped { .. } | Body::Fault => {}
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
        // A sender that reused an attempt ID for two deliveries of one key (L2148, L2194): the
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

    fn count_at(&self, revision: u64) -> Option<i128> {
        let i = revision.checked_sub(self.base)?;
        self.count_before.get(usize::try_from(i).ok()?).copied()
    }

    fn published_at(&self, oid: &Oid, position: u64) -> bool {
        self.published.get(oid).is_some_and(|r| *r <= position)
    }

    /// Spent at a position (§1.1.1), from the committed prefix through it alone: published at or
    /// below it, or in an allocation block committed at or below it in a term earlier than the
    /// term of the entry at the position. Abandoned incarnations do not appear in the format;
    /// nothing of a leader's allocation is used (L2078, L2149). `None` where the position is
    /// outside the log.
    fn spent_at(&self, oid: &Oid, position: u64) -> Option<bool> {
        let term = self.entry_at(position)?.term;
        let serial = oid.serial();
        Some(
            self.published_at(oid, position)
                || self.blocks.iter().any(|b| {
                    b.revision <= position
                        && b.term < term
                        && b.serials
                            .is_some_and(|(lo, hi)| (lo..=hi).contains(&serial))
                }),
        )
    }

    fn status_at(&self, key: &Key, position: u64) -> Status {
        if let Some((r, d)) = self.compacted.get(&key.session)
            && *r < position
        {
            return Status::SessionRetired(*d);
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
        if self
            .closed
            .get(&key.session)
            .is_some_and(|(r, _)| *r < position)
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
        let mut count = hd.initial_count;
        let mut prev: Option<&Entry> = None;
        let mut batch_requests = 0u64;
        let log = self.log.clone();
        for (raw, e) in log {
            let seq = Some(raw);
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
            self.count_before.push(count);
            let r = e.revision;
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
                    for b in self.blocks.clone() {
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
                Record::Installation { root, published } => {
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
                } => {
                    count = self.completion(
                        raw, e, key, binding, outcome, published, changed, effects, count,
                    );
                }
                Record::StrictObservation(Observation::Status { key, .. }) => {
                    self.status_obs.entry(key.clone()).or_default().push(r);
                }
                Record::StrictObservation(Observation::Read { query, result }) => {
                    self.read_obs.insert(r, (query.clone(), result.clone()));
                }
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
                } => self.reservation(raw, *kind, *number, *range),
            }
            prev = Some(e);
        }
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
    /// one the home's admissions give. Condition 3 concerns merges (disabled, Appendix A) and
    /// condition 5 a restored home, which the format does not have.
    fn compaction(&mut self, seq: u64, e: &Entry, session: u64, disposition: Disposition) {
        let s = Some(seq);
        let r = e.revision;
        match self.closed.get(&session).copied() {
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
    /// and it carries a tick, which is the anchor of the delays that run from the inclusion.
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
        if cut >= e.index {
            let msg = format!(
                "an inclusion at index {} of a checkpoint cut at {cut}, not below it",
                e.index
            );
            self.reject(Check::Checkpoint, s, msg);
            ok = false;
        } else if !self.cuts.contains(&(cut + 1)) {
            let msg = format!(
                "an inclusion of a checkpoint cut at {cut}, with no checkpoint cut entry at index {} before it",
                cut + 1
            );
            self.reject(Check::Checkpoint, s, msg);
            ok = false;
        }
        let distinct: BTreeSet<u64> = holders.iter().copied().collect();
        let voters = self.h.header.voters;
        if distinct.len() != holders.len()
            || (distinct.len() as u64) < voters.min(2)
            || distinct.len() as u64 > voters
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
    /// same range.
    fn reservation(&mut self, seq: u64, kind: RangeKind, number: u64, range: (u64, u64)) {
        let s = Some(seq);
        let held = match kind {
            RangeKind::Oids => &self.oid_ranges,
            RangeKind::EffectIds => &self.effect_ranges,
        };
        let n = held.len() as u64;
        let name = kind_name(kind);
        let finding = if (1..=n).contains(&number) {
            let existing = held[(number - 1) as usize];
            (existing != range).then(|| {
                format!(
                    "reservation {number} of {name} as {range:?}, held as {existing:?}: a reservation is never withdrawn, \
                     shrunk, moved or given out again (§1.1.1)"
                )
            })
        } else if number == n + 1 {
            let overlapping = held
                .iter()
                .position(|&(lo, hi)| range.0 <= hi && lo <= range.1);
            match overlapping {
                Some(m) => Some(format!(
                    "reservation {number} of {name}, {range:?}, overlaps reservation {}, {:?}: the identity authority \
                     reserves disjoint ranges (§1.1.1)",
                    m + 1,
                    held[m]
                )),
                None => {
                    match kind {
                        RangeKind::Oids => self.oid_ranges.push(range),
                        RangeKind::EffectIds => self.effect_ranges.push(range),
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
        self.blocks.iter().any(|b| {
            b.term == term
                && b.revision < revision
                && (if effects { b.effects } else { b.serials })
                    .is_some_and(|(lo, hi)| (lo..=hi).contains(&serial))
        })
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
        count: i128,
    ) -> i128 {
        let r = e.revision;
        let s = Some(seq);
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
            return count;
        }
        if let Some((rc, _)) = self.closed.get(&key.session) {
            let msg = format!(
                "key {key} admitted at revision {r} under session {}, closed at revision {rc} (§1.5)",
                key.session
            );
            self.reject(Check::Admission, s, msg);
        }
        if binding
            .receiver_timeline
            .is_some_and(|t| t != self.h.header.timeline)
        {
            let msg = "a binding whose live reference carries another timeline than its key's is malformed (§1.1.1)";
            self.reject(Check::Admission, s, msg.into());
        }
        let (outcome, after) = match self.evaluate_request(binding, count, r - 1) {
            RequestOutcome::Outcome(expected, after) => {
                if let Outcome::Rejected {
                    reason: reason @ (10 | 11),
                    ..
                } = recorded
                {
                    let name = if *reason == 10 {
                        "NotYetPublished"
                    } else {
                        "ObjectGone"
                    };
                    let msg = format!(
                        "{name} for the receiver {}, which the prefix shows published at revision {} (§1.1.1, L2149)",
                        binding.receiver,
                        self.published
                            .get(&binding.receiver)
                            .copied()
                            .unwrap_or_default()
                    );
                    self.reject(Check::Spent, s, msg);
                } else if expected != *recorded {
                    let msg = format!(
                        "the log records {} for key {key} at revision {r}; stock-1 gives {} with count {count}",
                        describe(recorded),
                        describe(&expected)
                    );
                    self.reject(Check::Outcome, s, msg);
                }
                (expected, after)
            }
            RequestOutcome::Unpublished => {
                let expected = match recorded {
                    Outcome::Rejected { reason, detail } if matches!(reason, 10 | 11) => {
                        if self.unpublished_rejection(
                            s,
                            binding.receiver,
                            r,
                            *reason,
                            detail,
                            "the completion",
                        ) {
                            recorded.clone()
                        } else {
                            self.expected_unpublished(binding.receiver, r)
                        }
                    }
                    _ => {
                        let msg = format!(
                            "nothing is published under the receiver {} at revision {}: the send is recorded as \
                             NotYetPublished or ObjectGone (§1.2, rule 5; §1.4), not as {}",
                            binding.receiver,
                            r - 1,
                            describe(recorded)
                        );
                        self.reject(Check::Outcome, s, msg);
                        self.expected_unpublished(binding.receiver, r)
                    }
                };
                (expected, count)
            }
            RequestOutcome::Unsupported(why) => {
                self.reject(Check::Unsupported, s, why);
                (recorded.clone(), count)
            }
        };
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
                "{} instructions recorded where stock-1 gives {} (each committed sale exactly one)",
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
            },
        );
        after
    }

    /// `stock-1` for a keyed request, against the state after revision `prior`.
    fn evaluate_request(&self, b: &Binding, count: i128, prior: u64) -> RequestOutcome {
        if !self.published_at(&b.receiver, prior) {
            return RequestOutcome::Unpublished;
        }
        if Some(b.receiver) != self.root {
            return RequestOutcome::Unsupported(format!(
                "stock-1 defines no object {} beside its stock",
                b.receiver
            ));
        }
        let sale = |order: &Value| {
            if count < 1 {
                RequestOutcome::Outcome(
                    Outcome::Rejected {
                        reason: 1,
                        detail: sold_out(),
                    },
                    count,
                )
            } else {
                RequestOutcome::Outcome(
                    Outcome::Committed {
                        result: Value::Int(count - 1),
                        effects: vec![ship(order)],
                    },
                    count - 1,
                )
            }
        };
        match (b.selector.as_str(), b.args.as_slice()) {
            ("replenish:", [Value::Int(n)]) if *n >= 0 => RequestOutcome::Outcome(
                Outcome::Committed {
                    result: Value::Int(count + n),
                    effects: Vec::new(),
                },
                count + n,
            ),
            ("sellOneFor:", [order]) => sale(order),
            ("<block>", [.., order]) => sale(order),
            ("sellOneThenChangeMindFor:", [_]) => RequestOutcome::Outcome(
                Outcome::Rejected {
                    reason: 1,
                    detail: changed_mind(),
                },
                count,
            ),
            (sel, args) => RequestOutcome::Unsupported(format!(
                "stock-1 defines no request {sel} with {} argument(s) {:?}",
                args.len(),
                args.iter().map(ToString::to_string).collect::<Vec<_>>()
            )),
        }
    }

    /// `stock-1` for a strict query at the position `p` of its observation or `NoOp`.
    fn evaluate_query(&self, q: &Query, p: u64) -> QueryOutcome {
        let Some(count) = self.count_at(p) else {
            return QueryOutcome::Unsupported(format!("revision {p} is outside the committed log"));
        };
        if !self.published_at(&q.receiver, p - 1) {
            return QueryOutcome::Unpublished;
        }
        if Some(q.receiver) != self.root {
            return QueryOutcome::Unsupported(format!(
                "stock-1 defines no object {} beside its stock",
                q.receiver
            ));
        }
        match (q.selector.as_str(), q.args.as_slice()) {
            ("count", []) => QueryOutcome::Read(Value::Int(count)),
            ("replenish:", [_]) => QueryOutcome::MutationRequiresRequest,
            ("sellOneFor:", [_]) if count < 1 => QueryOutcome::Fails {
                reason: 1,
                detail: sold_out(),
            },
            ("sellOneFor:", [_]) => QueryOutcome::MutationRequiresRequest,
            ("sellOneThenChangeMindFor:", [_]) => QueryOutcome::Fails {
                reason: 1,
                detail: changed_mind(),
            },
            (sel, _) => QueryOutcome::Unsupported(format!("stock-1 defines no query {sel}")),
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

    /// Why `NotYetPublished` or `ObjectGone` at an entry of revision `r` is wrong, if it is: its
    /// detail names the OID qualified by the timeline, the home, and the position of the fact,
    /// which for the home's own OID is its state at the serialization point (§1.2, rule 5), the
    /// revision before the entry or the entry's own; the prefix through that position decides
    /// spent (§1.1.1, L2149).
    fn unpublished_error(
        &self,
        oid: Oid,
        r: u64,
        reason: u32,
        detail: &Value,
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

    fn unpublished_rejection(
        &mut self,
        seq: Option<u64>,
        oid: Oid,
        r: u64,
        reason: u32,
        detail: &Value,
        what: &str,
    ) -> bool {
        match self.unpublished_error(oid, r, reason, detail) {
            None => true,
            Some((check, msg)) => {
                self.reject(check, seq, format!("{what}: {msg}"));
                false
            }
        }
    }

    // ----- logged observations ----------------------------------------------------------------

    fn observations(&mut self) {
        let log = self.log.clone();
        for (seq, e) in log {
            let r = e.revision;
            match &e.record {
                Record::StrictObservation(Observation::Status { key, answer }) => {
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
                    match self.evaluate_query(&query, r) {
                        QueryOutcome::Read(v) if v == *result => {}
                        QueryOutcome::Unsupported(why) => {
                            self.reject(Check::Unsupported, Some(seq), why)
                        }
                        other => {
                            let msg = format!(
                                "a read observation at revision {r} logs {result}; stock-1 gives {other:?}"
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
        for i in 0..self.deliveries.len() {
            let d = &self.deliveries[i];
            let Some((rseq, resp)) = d.reply.clone() else {
                continue;
            };
            let s = Some(rseq);
            let invoke = d.seq;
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
                                    self.reject(Check::StatusOrder, s, msg);
                                    None
                                }
                            }
                        }
                        Response::ClosedSession => {
                            let p = self.positions(&key, false, |st| st == Status::ClosedSession);
                            if p.is_empty() {
                                let why = if let Some(c) = self.completions.get(&key) {
                                    format!("key {key} has a completion at revision {}", c.revision)
                                } else if !self.closed.contains_key(&key.session) {
                                    format!("session {} is not closed", key.session)
                                } else {
                                    "no status observation of the key stands there".into()
                                };
                                let msg =
                                    format!("ClosedSession for key {key}: {why} (§1.4's order)");
                                self.reject(Check::StatusOrder, s, msg);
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
                            let truth = self.compacted.get(&key.session).map(|(_, d)| *d);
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
                            if name == "AllocationExhausted"
                                && matches!(
                                    binding.selector.as_str(),
                                    "replenish:" | "sellOneThenChangeMindFor:"
                                )
                            {
                                let msg = format!(
                                    "NotAdmitted(AllocationExhausted) for {}, which allocates nothing in stock-1 (§2.5: work \
                                     that allocates nothing is never refused with it)",
                                    binding.selector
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
                            None
                        }
                        Response::OutcomeUnknown
                        | Response::BindingNotRetained
                        | Response::Malformed
                        | Response::Unauthorized
                        | Response::Redirect => None,
                        other => {
                            let msg =
                                format!("the query response {} to a keyed delivery", other.name());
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
                            .filter(|p| self.query_fails_so(&q, *p, &resp))
                            .collect();
                        if p.is_empty() {
                            let msg = format!(
                                "{} for the query {}, which fails so at no NoOp of the log (§2.3)",
                                resp.name(),
                                q.selector
                            );
                            self.reject(Check::Unexplained, s, msg);
                            None
                        } else {
                            Some((p, format!("{} for query {}", resp.name(), q.selector)))
                        }
                    }
                    Response::Unavailable | Response::Redirect => None,
                    other => {
                        let msg = format!("the keyed response {} to a query", other.name());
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
                    });
                }
            }
        }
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
                "{} for key {key}, where stock-1 gives {} at revision {crev}",
                resp.name(),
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
        match self.evaluate_query(q, r) {
            QueryOutcome::Read(v) if v == *result => {
                Some((vec![r], format!("read({r}) of {}", q.selector)))
            }
            QueryOutcome::Unsupported(why) => {
                self.reject(Check::Unsupported, s, why);
                None
            }
            other => {
                let msg = format!(
                    "a read at revision {r} answered {result}; stock-1 gives {other:?} there"
                );
                self.reject(Check::Read, s, msg);
                None
            }
        }
    }

    fn query_fails_so(&self, q: &Query, p: u64, resp: &Response) -> bool {
        match (self.evaluate_query(q, p), resp) {
            (QueryOutcome::MutationRequiresRequest, Response::MutationRequiresRequest) => true,
            (
                QueryOutcome::Fails { reason, detail },
                Response::QueryFailed {
                    reason: r2,
                    detail: d2,
                },
            ) => reason == *r2 && detail == *d2,
            (QueryOutcome::Unpublished, Response::QueryFailed { reason, detail }) => {
                matches!(reason, 10 | 11)
                    && self
                        .unpublished_error(q.receiver, p, *reason, detail)
                        .is_none()
            }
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
    /// revision, the outcome `stock-1` gives, and the completion's effect IDs in order. The
    /// manifest identity is checked for its length only.
    fn receipt_holds(&self, key: &Key, c: &Completion, bytes: &[u8]) -> Result<(), String> {
        let t = tce::decode(bytes).map_err(|e| format!("not canonical TCE-1 ({e})"))?;
        let Tce::Array(parts) = t else {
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
        if *revision != Tce::Int(i128::from(c.revision)) {
            return Err(format!(
                "it names revision {revision:?}; the completion is at revision {}",
                c.revision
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
            if let Some(start) = self.execution_start(&key) {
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
        let mut requests_with_binding = 0;
        let mut lookups = 0;
        let mut start: Option<u64> = None;
        for d in &self.deliveries {
            match &d.op {
                Op::Request { key: k, binding } if k == key && *binding == cbinding => {
                    requests_with_binding += 1;
                    if !d.refused() {
                        start = Some(start.map_or(d.seq, |s| s.min(d.seq)));
                    }
                }
                Op::Lookup { key: k, binding } if k == key && *binding == cbinding => lookups += 1,
                _ => {}
            }
        }
        if start.is_none() {
            let msg = if requests_with_binding > 0 {
                format!(
                    "every delivery of key {key} presenting its binding was refused, and the key is recorded at revision \
                     {crev} (§1.4, rule 6; §7.2, L2148)"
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
