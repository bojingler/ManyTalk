//! The history reader: `tessera/docs/history-format.md`, versions 1 to 13, into Rust values.
//! Malformed input is an error naming its line, and so is what the history's version does not
//! know: an entry type, a status answer or a field of another version.
//!
//! Version 2 adds, for what TESSERA §1.5 records (retirement, session closure and compaction, the
//! ledger of elapsed time, checkpoints, further reservations): the header's first reservations
//! (`profile.oids`, `profile.effectIds`) and its scaled `retireMicros` and `inclusionLagMicros`
//! (Appendix A); the entries `retirement` (`keys`: each a `keyDigest`, the key where the log holds
//! its completion, and a `disposition`), `sessionControl` (`close`, `compact`), `tick`,
//! `checkpointControl` (`cut`, `inclusion`) and `rangeReservation`; and the status answers 8 and
//! 9, `RetiredRequest` with its disposition (the port's edition MT-1, beside edition 18's R8); and
//! the invocation `close`, a request to close a session at the home (§1.4 'A caller's close', §1.5
//! 'Closing a session'), with its reply `closed`. The responses `closedSession`, `retiredRequest`
//! and `sessionRetired` are read in both versions, as the version 1 reader read them before version
//! 2 adopted them, and so are the stale read `readStale` (§2.3) and its answers `stale` and
//! `noCachedValue`, which version 1 defined. Nothing of version 1 changes meaning in version 2.
//!
//! Version 3 (several homes in one group, TESSERA §1.1.2) gives the header's `homes`, each home's
//! ID, operation specification, starting state and first reservations, in place of the header's
//! `home`, `operations` and `initial` and the profile's `oids` and `effectIds`; an invocation's
//! `home` (whatever its op); a binding's and a query's `declared`, edition 18's declared
//! dependencies (R6, §1.2 rule 2); the entry type `placementControl` with the record
//! `homeCreate`, a home's creation (§2.1), where versions 1 and 2 write `installation`; and (TM5's
//! slice 5e1) the `strictObservation` record `{"observation": "publication"}`, an observation of
//! publication, which records its revision alone (§2.1 L921, §2.3 'Observations of publication').
//! Version 3 has no `installation`, and versions 1 and 2 have none of version 3's fields or
//! records. Every other record, response and field means in version 3 what it means in version 2.
//!
//! Version 4 (several groups, TM5's slice 5j; T50) gives the header's `groups` in place of its
//! `homes` and `voters`: each group's ID, its number of voters and its homes as version 3 gives
//! them, in the order of the groups' IDs, no group and no home twice; and every entry's `group`,
//! one of the header's, whose `index` and `term` are that group's. Versions 1 to 3 know neither.
//! Everything else is version 3's.
//!
//! Version 5 (TM5's slice 5q: the dependency set, TESSERA v1.6 §1.3 L582, §2.1 L923) writes
//! version 4's layout for every shape, one home in one group included, and has no header's
//! `home`, `homes`, `voters`, `operations` or `initial` and no `installation`; every
//! `mutationCompletion` carries `dependencies`, its dependency set, each a published object of the
//! completion's own home with the checksum `C(TCE(OBJ))` (edition 18 R0, R3) of the version its
//! evaluation read, `[]` where it read none; an observation of publication is an entry of type
//! `publicationObservation` (L918), and a `strictObservation` is a status lookup or a read; and
//! `notAdmitted` may carry `"LimitExceeded(dependencySet)"` (Appendix A L3332). Versions 1 to 4
//! know none of these. Everything else is version 4's.
//!
//! Version 6 (slice tessera-checker-gaps) adds the event `reservation`: every range numbered 2 or
//! later that the identity authority reserves to a home during the run, the header's `oids` and
//! `effectIds` staying a home's first (TESSERA v1.6 §1.1.1, §1.1.2: the range reservation record
//! resolves an OID to its home), with the home, the kind of ID (`what`, `"oids"` or
//! `"effectIds"`), the reservation's number among the home's of that kind (2 or more) and its
//! serials `[low, high]`, `low` ≤ `high`; and `shop-2`'s request `republish:`. Versions 1 to 5
//! know no `reservation`, and version 6 none numbered 1. Everything else is version 5's.
//!
//! Version 7 (TM6's slice 6c) adds the `sessionControl` record `{"control": "closeRange",
//! "range": [low, high]}`, `low` ≤ `high`: the closure of a certified range of sessions (RSC;
//! TESSERA v1.6 §1.5 'Evidence for closing a session at a home', L832, 'Monotonic IDs, retired
//! ranges, and horizons', L865 to L867), which may follow no `close` invocation (the home asks the
//! identity authority itself, L882). Versions 1 to 6 know no `closeRange`. Everything else is
//! version 6's.
//!
//! Version 8 (TM6's slice 6d) adds the `sessionControl` record `{"control": "compactRange",
//! "range": [low, high], "admitted": [s, ...]}`, `low` ≤ `high`: the compaction of a run of closed
//! sessions to a retired range (SRR; TESSERA v1.6 §1.5 'The disposition of a compacted session',
//! L857, 'Monotonic IDs, retired ranges, and horizons', L868 to L870), `admitted` naming in
//! ascending order, each once, the sessions of its run under which a key was admitted at the home.
//! Which sessions its run holds, and whether `admitted` names them rightly, is the oracle's to
//! judge. Versions 1 to 7 know no `compactRange`. Everything else is version 7's.
//!
//! Version 9 (TM6's slice 6h: the outbox lifecycle against the test journal and the test recipient
//! of NonProduction mode, TESSERA v1.6 §6.4.1, §6.4.2, §6.4.5) adds the profile's `dispatch`,
//! `"none"` or `"nonProduction"`, the latter with the `recipient`'s kind (`"idempotent"`,
//! `"nonIdempotent"` or `"seenBeforeCreate"`, the defect of §7.6 L2673); the entry type
//! `outboxControl` (OBC, §6.4.1 L1627), at least one change `{"effectId", "state", "attempt"}`,
//! the state one of the lifecycle's (L1618); the events `journal`, a call of a home's leader to
//! the test journal or the test's own reconciliation, and `recipient`, a dispatch to the test
//! recipient, each with the answer the caller got or a fault. Versions 1 to 8 know none of these.
//! It defines the refusal `"OutboxBacklogExceeded"` (§2.4 L1033), which the reader reads in every
//! version as the version 1 reader read it, a refusal's reason, and the oracle judges from version
//! 9. Whether the changes follow the lifecycle and rest on the journal's answers, and whether the
//! profile allows the events, is the oracle's to judge. Everything else is version 8's.
//!
//! Version 10 (TM6's slice 6j: §7.6's outbox cases, two effects in one request, L2674) adds
//! `stock-1`'s request `sellOneFor: a andOneFor: b`, whose completion enqueues two instructions,
//! so that one key's association holds two items. It is an operation of the specification, not
//! a field or a record, so the reader reads it in every version, as it reads any binding, and the
//! oracle refuses it before version 10 as no operation of `stock-1` (unsupported, as version 9's
//! `replenish:reorderingBelow:` before version 9). Everything else is version 9's.
//!
//! Version 11 (TM6's slice 6m: TESSERA v1.6's third draft, a journal that does not know an item,
//! §6.4.1 L1631) adds the `journal` event's op `"forget"`: the test making the journal fail its
//! assumption (§6.3), with an `effectId`, no home, and the answer `"forgotten"` or `"unknown"`
//! (an effect the journal did not know) or a fault; and `authorize`'s answer `"unknown"` (no
//! registration names the effect). Versions 1 to 10 know neither. Whether the journal's answers
//! after a `forget` are those of an effect it does not know, and whether the home's changes rest
//! on them, is the oracle's to judge. Everything else is version 10's.
//!
//! Version 12 (TM6's slice 6o) adds to the event `recipient` the `attempt` its call was sent under
//! (from 1, as the journal's `authorized` answers number them) and `sent`, the time the leader sent
//! it, on the scale of every event's `time` and no later than the event's own (§6.4.2 L1649: "A
//! worker lease expiring does not prove its earlier packet cannot arrive"). Both are always
//! present, and versions 9 to 11 know neither. The reader therefore keeps, from version 12, the
//! `time` of every event but an entry, and requires it of the `journal` and `recipient` events:
//! `sent` is compared with it. A `reconcile` that resolves an item says what it rests on,
//! `finding`, whatever its answer ([`RestsOn`]); one with `another` carries none, and versions 9 to
//! 11 do not know it. It also adds `shop-2`'s requests `countOf:`, `enqueueMany:` and `keepItems:`,
//! and `publishPriceList: c of: s` publishes `c + 1` objects: operations, which the reader reads in
//! every version and the oracle judges by the history's. Everything else is version 11's.
//!
//! Version 13 (TM9: a group restored from a backup in a new recovery lineage, TESSERA v1.6 §6.4.3,
//! §6.4.4, §2.3 'Across a restoration') lists the groups of every lineage: a group of the header
//! names its `lineage` and what it began `from`, `null` or a group of an earlier lineage and a
//! position in its log, and a home's `initial` is `null` where a restored group's home begins as
//! that group left it ([`Initial::Inherited`]). A home stands in one group of each lineage at the
//! most. An `invoke` names the `lineage` whose machine it reached, a `fault` too, a `reservation`
//! its `group`. The event `lineage` is a step that the identity authority recorded ([`Step`]), and
//! `sessionControl` has six more records: `fence`, `inService`, `complete`, `notAdmitted`, `late`
//! and `decided`. `committed`, `rejected` and `retiredRequest` may carry `lineages` and `late`,
//! both or neither, and `read` `lineages` ([`Beside`]); and `notAdmitted` may say
//! `"Unreconciled"`. Versions 1 to 12 know none of these. Which of them a home may write, and
//! whether what they say is true, is the oracle's to judge. Everything else is version 12's.
//!
//! The header's `operations` names the operation specification, `stock-1`, `shop-1` or (from
//! version 2) `shop-2`, and its `initial` the starting state, read by the specification:
//! `{"count": n}` for `stock-1`, `{"items": {label: count, ...}}` for `shop-1` and `shop-2` (whose
//! `kept` starts nil). The `initial` of a specification the reader does not know is not read; the
//! oracle refuses such a history (or such a home) as one it cannot decide.
//!
//! Where the format leaves a form open, the reader takes each that the specification allows: a
//! committed reply and a committed outcome may leave out their instructions (the entry's
//! `effects` hold them); a read observation names its query as the query or as the hex of
//! `H(TCE(QUERY))`, R8's subject, and its result as a value or as `{"kind": "committed",
//! "result": …}`. `node`, `time` (but as version 12 needs it, above) and other fields the checker
//! does not use are ignored.

use std::collections::BTreeMap;
use std::fmt;

use super::json::Json;

/// A malformed history: the line (from 1) and what is wrong with it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HistoryError {
    pub line: usize,
    pub message: String,
}

impl fmt::Display for HistoryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: {}", self.line, self.message)
    }
}

/// A 16-byte OID or effect ID.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Oid(pub [u8; 16]);

impl Oid {
    /// The serial the allocation blocks count in: the low 64 bits, big-endian. The format names
    /// no mapping from an OID to the `serials` of a block; this is the checker's reading
    /// (`tessera/docs/checker.md`, "Assumptions").
    pub fn serial(&self) -> u64 {
        u64::from_be_bytes(self.0[8..].try_into().expect("8 bytes"))
    }

    /// The ID whose 16 bytes are `n`, big-endian.
    pub fn from_serial(n: u64) -> Oid {
        let mut b = [0u8; 16];
        b[8..].copy_from_slice(&n.to_be_bytes());
        Oid(b)
    }

    pub fn hex(&self) -> String {
        hex(&self.0)
    }
}

impl fmt::Display for Oid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.hex())
    }
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// A ManyTalk value as the format writes it.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Value {
    Nil,
    True,
    False,
    Int(i128),
    /// An integer beyond 128 bits: its decimal digits, normalized (no `+`, no leading zero).
    BigInt(String),
    Str(String),
    Sym(String),
    Bytes(Vec<u8>),
    Array(Vec<Value>),
    Ref {
        oid: Oid,
        timeline: u64,
    },
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Value::Nil => f.write_str("nil"),
            Value::True => f.write_str("true"),
            Value::False => f.write_str("false"),
            Value::Int(n) => write!(f, "{n}"),
            Value::BigInt(s) => f.write_str(s),
            Value::Str(s) => write!(f, "{s:?}"),
            Value::Sym(s) => write!(f, "#{s}"),
            Value::Bytes(b) => write!(f, "#[{}]", hex(b)),
            Value::Array(items) => {
                f.write_str("{")?;
                for (i, v) in items.iter().enumerate() {
                    if i > 0 {
                        f.write_str(". ")?;
                    }
                    write!(f, "{v}")?;
                }
                f.write_str("}")
            }
            Value::Ref { oid, timeline } => write!(f, "ref({timeline}, {oid})"),
        }
    }
}

/// A request key (§1.4): the caller, the session and the token; the timeline and the home are
/// the header's.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Key {
    pub caller: String,
    pub session: u64,
    pub token: Value,
}

impl fmt::Display for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "({}, {}, {})", self.caller, self.session, self.token)
    }
}

/// A binding as the format writes it: the receiver, the selector (`<block>` for a block request,
/// which names the block's code identity) and the arguments.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Binding {
    pub receiver: Oid,
    /// The receiver's timeline where it was written as a live reference, `None` for a bare OID.
    pub receiver_timeline: Option<u64>,
    pub selector: String,
    pub args: Vec<Value>,
    pub block: Option<String>,
    /// Version 3: the declared dependencies, in the request's order (edition 18's `BIND`'s last
    /// element); `None` in versions 1 and 2, whose bindings declare nothing.
    pub declared: Option<Vec<Declared>>,
}

/// Whether a declared dependency is declared for reading or for testing alone (edition 18, R6:
/// kind 1 a read, 2 a test).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DeclaredKind {
    Read,
    Test,
}

/// One declared dependency (version 3; edition 18's `[kind, reference]`, §1.2 rule 2): the kind,
/// the OID and the timeline of its reference, and for a read of a version reference the home
/// revision it names.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Declared {
    pub kind: DeclaredKind,
    pub oid: Oid,
    pub timeline: u64,
    pub revision: Option<u64>,
}

/// A strict query (the format's `query`): receiver, selector and arguments.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Query {
    pub receiver: Oid,
    pub receiver_timeline: Option<u64>,
    pub selector: String,
    pub args: Vec<Value>,
    /// Version 3: the declared dependencies (edition 18's `QUERY`'s last element).
    pub declared: Option<Vec<Declared>>,
}

/// A position of the home a stale read names as its minimum (§2.3): a recovery lineage, a
/// timeline and a revision.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Position {
    pub lineage: u64,
    pub timeline: u64,
    pub revision: u64,
}

/// What an invocation asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Op {
    Request {
        key: Key,
        binding: Binding,
    },
    Lookup {
        key: Key,
        binding: Binding,
    },
    Query(Query),
    /// A stale read (§2.3): a query in a strict query's form, and the minimum position or none.
    ReadStale {
        query: Query,
        minimum: Option<Position>,
    },
    /// Version 2: a request to close `session` at the home (§1.4 'A caller's close', §1.5
    /// 'Closing a session'), from the invocation's `caller`; `certified` where the requester
    /// presents the identity authority's certification that the session is closed at the
    /// authority (§1.5 'Evidence for closing a session at a home').
    Close {
        session: u64,
        certified: bool,
    },
}

/// The disposition of a retired request (§1.4).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Retired {
    WasCommitted,
    WasRejected,
}

/// The disposition of a compacted session (§1.5).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Disposition {
    NoAdmissions,
    HadAdmissions,
}

/// A response the caller received.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Response {
    Committed {
        revision: u64,
        receipt: Vec<u8>,
        result: Value,
        /// The instructions, where the reply carries them (the format's later wording leaves them
        /// to the entry).
        effects: Option<Vec<Value>>,
    },
    Rejected {
        revision: u64,
        receipt: Vec<u8>,
        reason: u32,
        detail: Value,
    },
    RequestIdConflict,
    Unrecorded {
        revision: u64,
    },
    OutcomeUnknown,
    NotAdmitted {
        reason: String,
    },
    BindingNotRetained,
    Malformed,
    Unauthorized,
    Read {
        result: Value,
        revision: u64,
    },
    QueryFailed {
        reason: u32,
        detail: Value,
    },
    Unavailable,
    MutationRequiresRequest,
    /// A follower's redirect (§2.3): the delivery proposed nothing.
    Redirect,
    /// §1.4 rule 4 (read in version 1 already; adopted by version 2).
    ClosedSession,
    /// §1.4 rule 2 (read in version 1 already; adopted by version 2).
    RetiredRequest {
        disposition: Retired,
    },
    /// §1.4 rule 1 (read in version 1 already; adopted by version 2).
    SessionRetired {
        disposition: Option<Disposition>,
    },
    /// A stale read's answer (§2.3): the query's result, and the state it was read at.
    Stale {
        result: Value,
        revision: u64,
        timeline: u64,
        lineage: u64,
    },
    /// A stale read's refusal (§2.3): the replica holds no applied state at the minimum position,
    /// of its lineage or timeline, or the code the read needs.
    NoCachedValue,
    /// Version 2: the reply to a `close`: the home has committed the session's close, or had
    /// committed it before (§1.5 'Closing a session').
    Closed,
}

impl Response {
    /// The format's name of the response's kind.
    pub fn name(&self) -> &'static str {
        match self {
            Response::Committed { .. } => "committed",
            Response::Rejected { .. } => "rejected",
            Response::RequestIdConflict => "requestIdConflict",
            Response::Unrecorded { .. } => "unrecorded",
            Response::OutcomeUnknown => "outcomeUnknown",
            Response::NotAdmitted { .. } => "notAdmitted",
            Response::BindingNotRetained => "bindingNotRetained",
            Response::Malformed => "malformed",
            Response::Unauthorized => "unauthorized",
            Response::Read { .. } => "read",
            Response::QueryFailed { .. } => "queryFailed",
            Response::Unavailable => "unavailable",
            Response::Redirect => "redirect",
            Response::MutationRequiresRequest => "mutationRequiresRequest",
            Response::ClosedSession => "closedSession",
            Response::RetiredRequest { .. } => "retiredRequest",
            Response::SessionRetired { .. } => "sessionRetired",
            Response::Stale { .. } => "stale",
            Response::NoCachedValue => "noCachedValue",
            Response::Closed => "closed",
        }
    }
}

/// The outcome a completion records.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    Committed { result: Value, effects: Vec<Value> },
    Rejected { reason: u32, detail: Value },
}

/// One effect of a completion.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EffectRecord {
    pub ordinal: u64,
    pub effect_id: Oid,
    pub instruction: Value,
}

/// One member of a completion's dependency set (version 5; TESSERA v1.6 §1.3 L582, §2.1 L923): a
/// published object of the completion's own home that its evaluation read, tested or stored into,
/// and its expected version, the checksum `C(TCE(OBJ))` of the version the evaluation read
/// (edition 18 R0: `C` is the first 16 bytes of `H`; R3).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Dependency {
    pub oid: Oid,
    pub version: [u8; 16],
}

/// The durable status a logged status observation records, as R8's `OBS` answer: 0
/// `Unrecorded`, 1 `Committed`, 2 `Rejected`, 3 `ClosedSession`, 4 `RetiredRequest`, 5
/// `SessionRetired` with no disposition, 6 with `NoAdmissions`, 7 with `HadAdmissions`; and in
/// version 2 the port's edition MT-1's 8, `RetiredRequest` with `WasCommitted`, and 9, with
/// `WasRejected` (decision T40: edition 18's answer 4 carries no disposition).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StatusCode(pub u8);

/// The query a read observation names: the query itself, or `H(TCE(QUERY))` (R8).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum QueryRef {
    Query(Query),
    Digest(Vec<u8>),
}

/// What a logged strict observation observed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Observation {
    Status {
        key: Key,
        answer: StatusCode,
    },
    Read {
        query: QueryRef,
        result: Value,
    },
    /// Version 3 (TM5's slice 5e1): an observation of publication, the log record OBP (§2.3
    /// 'Observations of publication', L956-L968), which records its revision alone (§2.1 L921:
    /// "An observation of publication records its revision alone"), the entry's `revision`. Its
    /// answers travel to the homes that asked and are not in the log (§2.3 L968). Versions 3 and
    /// 4 write it as a `strictObservation`, version 5 as a `publicationObservation` (TESSERA v1.6
    /// L918: the type `PublicationObservation`).
    Publication,
}

/// One key a retirement names (version 2): the digest the retirement carries, `H(TCE(KEY))` (R0,
/// R6), the key where the history's log holds its completion, and the disposition it records.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RetiredKey {
    pub digest: Vec<u8>,
    pub key: Option<Key>,
    pub disposition: Retired,
}

/// The kind of identifier a range of the home's reservations holds (§1.1.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RangeKind {
    Oids,
    EffectIds,
}

/// Version 13: what an answer from a restored home carries beside itself (§2.3, 'Across a
/// restoration'), each `None` where the reply does not have the field.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Beside {
    /// `lineages`: the lineage that completed the request (`None` for `null`, a read's) and the
    /// one that serves.
    pub lineages: Option<(Option<u64>, u64)>,
    /// `late`: `null`, or the canonical bytes of `LATE`.
    pub late: Option<Option<Vec<u8>>>,
}

/// Version 13: a step that the identity authority recorded (the event `lineage`; §6.4.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// `fenced`: `lineage` is fenced with the session fence `session`, and `by` takes its place.
    Fenced { lineage: u64, session: u64, by: u64 },
    /// `inService`: the return to service of `lineage` (step 6).
    InService { lineage: u64 },
}

/// Version 13: what a restored group began from: the state that `group`, of an earlier lineage,
/// had once it had applied its log through `[index, term]`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Began {
    pub group: u64,
    pub index: u64,
    pub term: u64,
}

/// An entry's record, by the entry's `type`.
// A completion is the most frequent record and the largest; a history is read once into one
// vector, so boxing its fields would only add an indirection to every match on it.
#[allow(clippy::large_enum_variant)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Record {
    AllocationBlock {
        term: u64,
        serials: Option<(u64, u64)>,
        effects: Option<(u64, u64)>,
    },
    Installation {
        root: Oid,
        published: Vec<Oid>,
    },
    /// Version 3: `placementControl` `homeCreate`, a home's creation (§1.1.2 'Creating a home',
    /// §2.1): its root and the OIDs it published, the root among them.
    HomeCreate {
        root: Oid,
        published: Vec<Oid>,
    },
    MutationCompletion {
        key: Key,
        binding: Binding,
        outcome: Outcome,
        published: Vec<Oid>,
        changed: Vec<Oid>,
        effects: Vec<EffectRecord>,
        /// Version 5: the dependency set, in the order the history gives it; `None` in versions
        /// 1 to 4, which do not carry it.
        dependencies: Option<Vec<Dependency>>,
    },
    /// A logged strict observation (a status lookup or a read); in versions 3 and 4 also an
    /// observation of publication, which version 5 writes as an entry of type
    /// `publicationObservation` and reads into the same record.
    StrictObservation(Observation),
    NoOp,
    /// Version 2: a retirement (§1.5) naming one key or more.
    Retirement {
        keys: Vec<RetiredKey>,
    },
    /// Version 2: `sessionControl` `close` (§1.5 'Closing a session').
    SessionClose {
        session: u64,
    },
    /// Version 7: `sessionControl` `closeRange`, the closure of a certified range of sessions
    /// `[low, high]` (RSC; §1.5 'Evidence for closing a session at a home', L832, L865 to L867):
    /// it closes every session of the range that the home had neither closed nor compacted, and
    /// records the whole range as certified coverage.
    SessionCloseRange {
        range: (u64, u64),
    },
    /// Version 8: `sessionControl` `compactRange`, the compaction of a run of closed sessions to
    /// the retired range `[low, high]` (SRR; §1.5 L857, L868 to L870): its run is the sessions of
    /// the range that no earlier compaction retired, and `admitted` names, ascending, those of
    /// the run under which a key was admitted at the home; every other session of the run has
    /// `NoAdmissions`.
    SessionCompactRange {
        range: (u64, u64),
        admitted: Vec<u64>,
    },
    /// Version 2: `sessionControl` `compact` (§1.5 'Compacting a closed session').
    SessionCompact {
        session: u64,
        disposition: Disposition,
    },
    /// Version 2: a tick of the ledger of elapsed time (§1.5): the committed position its leader
    /// knew, then its timer's reading in microseconds.
    Tick {
        committed: u64,
        reading: u64,
    },
    /// Version 2: `checkpointControl` `cut`, a checkpoint's cut; the checkpoint holds the log
    /// through the index before this entry's.
    CheckpointCut,
    /// Version 2: `checkpointControl` `inclusion`, the verified inclusion of the checkpoint whose
    /// cut is at `cut` (the last index it holds) on the voters `holders`, carrying a tick (§1.5).
    CheckpointInclusion {
        cut: u64,
        holders: Vec<u64>,
        committed: u64,
        reading: u64,
    },
    /// Version 2: a further range of the home's reservations of one kind, numbered from 2 (the
    /// header's first range is number 1).
    RangeReservation {
        kind: RangeKind,
        number: u64,
        range: (u64, u64),
    },
    /// Version 13: `sessionControl` `fence`: every fence before the home's lineage, `[lineage,
    /// S_fence]`, installed in the home, with the first reservations of its allocation there;
    /// `new` where the home begins in this lineage (§6.4.3 'The session fence').
    SessionFence {
        lineage: u64,
        fences: Vec<(u64, u64)>,
        oids: (u64, u64),
        effect_ids: (u64, u64),
        new: bool,
    },
    /// Version 13: `sessionControl` `inService`: the home admits work from here on.
    ReturnToService {
        lineage: u64,
    },
    /// Version 13: `sessionControl` `complete`: proof that the home holds all that was admitted
    /// under the sessions of `runs`, which lineage `issuer` issued (§6.4.4).
    ProofOfSessions {
        issuer: u64,
        runs: Vec<(u64, u64)>,
    },
    /// Version 13: `sessionControl` `notAdmitted`: proof that the one key of this digest was never
    /// admitted (§6.4.4 'Proof for one key').
    ProofOfKey {
        issuer: u64,
        session: u64,
        key: Vec<u8>,
    },
    /// Version 13: `sessionControl` `late`: the key completed in lineage `issuer`, so, and the
    /// home's state lacks the change. `binding` is `H(TCE(BIND))`.
    LateFinding {
        issuer: u64,
        key: Key,
        binding: Vec<u8>,
        outcome: Outcome,
        receipt: Vec<u8>,
        effects: Vec<Oid>,
    },
    /// Version 13: `sessionControl` `decided`: a person has decided about the late finding of the
    /// key of this digest.
    Decided {
        key: Vec<u8>,
    },
    /// Version 9: `outboxControl` (OBC; §6.4.1 L1627, "Each home-side state change is an
    /// `OutboxControl` transition and may be batched"), one change or more, in order.
    OutboxControl {
        changes: Vec<OutboxChange>,
    },
}

/// Version 9: an outbox item's home-side state that an `outboxControl` change names (§6.4.1
/// L1618: Pending → Registered → Dispatching → Resolved → compacted, with UnresolvedDelivery
/// beside Dispatching). An item is pending from the completion that enqueued it until a change
/// names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ItemState {
    Registered,
    Dispatching,
    Resolved,
    UnresolvedDelivery,
    Compacted,
}

impl ItemState {
    /// The format's name of the state.
    pub fn name(&self) -> &'static str {
        match self {
            ItemState::Registered => "registered",
            ItemState::Dispatching => "dispatching",
            ItemState::Resolved => "resolved",
            ItemState::UnresolvedDelivery => "unresolvedDelivery",
            ItemState::Compacted => "compacted",
        }
    }
}

/// Version 9: one change of an `outboxControl` entry: the item, by its effect ID, the state it
/// enters, and the attempt that a `dispatching` or `unresolvedDelivery` change names (otherwise
/// the item's last).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OutboxChange {
    pub effect_id: Oid,
    pub state: ItemState,
    pub attempt: u64,
}

/// Version 9: the kind of the test recipient (the header's `profile.recipient`; §6.4.2, §7.6).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecipientKind {
    /// It offers `createIfAbsent` (§6.4.2 L1641).
    Idempotent,
    /// Each call makes an order (§6.4.2 L1649).
    NonIdempotent,
    /// The defect of §7.6 L2673: it marks an effect ID seen before it creates the order, and so
    /// "Writing 'seen' before creating the order is not equivalent" (§6.4.2 L1647).
    SeenBeforeCreate,
}

/// Version 9: where a run's outbox items go (the header's `profile.dispatch`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dispatch {
    /// No item leaves the outbox (Phase 0a; every history before version 9 is of this kind).
    None,
    /// The test journal and the test recipient of NonProduction mode (§6.4.5), of this kind.
    NonProduction(RecipientKind),
}

/// Version 9: a fault the test journal or recipient injected in place of an answer (§6.4.5:
/// "injected unavailability; lost and ambiguous replies").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    /// The call was refused and changed nothing.
    Unavailable,
    /// The call took effect, and its answer was lost.
    Lost,
    /// The call took effect, and its answer was ambiguous.
    Ambiguous,
}

/// Version 9: the outcome of an attempt that a `report` gives the journal: one of the recipient's
/// definite answers, or `unknown`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Delivered {
    Created,
    Exists,
    Rejected,
    Unknown,
}

/// Version 9: the resolution a test's `reconcile` asks for (§6.4.2 L1649: "Reconciliation may
/// authorize a safe next action"; §6.4.1 L1627: it "either resolves the item or authorizes one
/// further attempt").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Resolution {
    Resolve,
    Another,
}

/// Version 12: what a `reconcile` that resolves an item rests on, its `finding` (§6.4.2 L1651,
/// v1.6's eighth draft: "A resolution stating that no order was made needs the finding above that a
/// further attempt needs ... One that rests on an order found needs none").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RestsOn {
    /// `ordered`: an order that the recipient holds under the effect ID.
    Ordered,
    /// `notOrdered`: the resolution states that no order was made.
    NotOrdered,
}

/// Version 9: a call to the test journal (§6.4.1, §6.4.5), by its `op`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum JournalCall {
    /// The registration of a key's complete association: its effect IDs in ordinal order.
    Register {
        key: Key,
        effect_ids: Vec<Oid>,
    },
    Authorize {
        effect_id: Oid,
    },
    Report {
        effect_id: Oid,
        attempt: u64,
        outcome: Delivered,
    },
    Acknowledge {
        effect_id: Oid,
    },
    Lookup {
        effect_id: Oid,
    },
    /// The test's own reconciliation, as the operator (§6.4.5 L1796); it names no home. From
    /// version 12 one that resolves carries its finding, `None` before and with `another`.
    Reconcile {
        effect_id: Oid,
        resolution: Resolution,
        finding: Option<RestsOn>,
    },
    /// Version 11: the test making the journal fail its assumption (§6.3, §6.4.1 L1631): from
    /// then the journal no longer knows the effect, nor the registration that named it. It names
    /// no home.
    Forget {
        effect_id: Oid,
    },
}

impl JournalCall {
    /// The format's name of the call's `op`.
    pub fn name(&self) -> &'static str {
        match self {
            JournalCall::Register { .. } => "register",
            JournalCall::Authorize { .. } => "authorize",
            JournalCall::Report { .. } => "report",
            JournalCall::Acknowledge { .. } => "acknowledge",
            JournalCall::Lookup { .. } => "lookup",
            JournalCall::Reconcile { .. } => "reconcile",
            JournalCall::Forget { .. } => "forget",
        }
    }

    /// The effect ID the call names; a registration names its key's.
    pub fn effect_id(&self) -> Option<Oid> {
        match self {
            JournalCall::Register { .. } => None,
            JournalCall::Authorize { effect_id }
            | JournalCall::Report { effect_id, .. }
            | JournalCall::Acknowledge { effect_id }
            | JournalCall::Lookup { effect_id }
            | JournalCall::Reconcile { effect_id, .. }
            | JournalCall::Forget { effect_id } => Some(*effect_id),
        }
    }
}

/// Version 9: an effect's state at the journal, as a `lookup` answers it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JournalState {
    Registered,
    Dispatching,
    Retryable,
    Unresolved,
    Resolved,
    Acknowledged,
    Unknown,
}

/// Version 9: the answer the caller of the journal got, by the call's `op` (the format's
/// 'Events'), or a fault.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JournalAnswer {
    /// `register`.
    Registered,
    /// `register`: another association under a registered key, which authorizes nothing.
    Quarantined,
    /// `authorize`: the attempt it authorizes, one more than the effect's last.
    Authorized(u64),
    /// `authorize`, `acknowledge` or `reconcile`: none allowed in the effect's state.
    Refused,
    /// `report` or `reconcile`.
    Resolved,
    /// `report` (the outcome unknown, the recipient idempotent) or `reconcile` (another attempt
    /// may be authorized).
    Retryable,
    /// `report`: the outcome unknown, the recipient without idempotency.
    Unresolved,
    /// `report`: not the latest attempt.
    Stale,
    /// `acknowledge`: the compaction evidence, given for a resolved effect.
    Acknowledged,
    /// `lookup`: the effect's state and its last attempt, where the event gives it.
    State(JournalState, Option<u64>),
    /// Version 11, `forget`: the journal knew the effect, and no longer does.
    Forgotten,
    /// Version 11, `authorize`: no registration names the effect; `forget`: the journal did not
    /// know the effect.
    Unknown,
    Fault(Fault),
}

/// Version 9: the answer a dispatch to the test recipient got (§6.4.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecipientAnswer {
    Created,
    /// The same instruction under the effect ID found.
    Exists,
    /// Other instruction data under the ID.
    Rejected,
    /// The defect's recipient stopped between marking the ID seen and creating the order.
    Crashed,
    Fault(Fault),
}

/// Version 12: what a `recipient` event says of its call's sending (§6.4.2 L1649): the attempt it
/// was sent under, an `authorized` answer's that its leader held, and when, on the scale of every
/// event's `time` and no later than the event's own, which is the time it was handled.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sending {
    pub attempt: u64,
    pub sent: u64,
}

/// An entry of the committed log: in version 3 the group's log, each entry of one home; from
/// version 4 one group's log, which `group` names, its `index` and `term` that group's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub index: u64,
    pub term: u64,
    /// From version 4: the group whose log holds the entry; `None` in versions 1 to 3.
    pub group: Option<u64>,
    pub home: u64,
    pub revision: u64,
    pub record: Record,
}

/// An event's body, by its `kind`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Body {
    Invoke {
        caller: String,
        connection: u64,
        attempt: String,
        op: Op,
        /// Version 3: the home the delivery is addressed to; `None` in versions 1 and 2.
        home: Option<u64>,
        /// Version 13: the lineage whose machine the delivery reached; `None` before.
        lineage: Option<u64>,
    },
    Reply {
        connection: u64,
        attempt: String,
        response: Response,
        /// Version 13: the lineages and `LATE` beside the answer; nothing before.
        beside: Beside,
    },
    Dropped {
        connection: u64,
        attempt: String,
    },
    Fault,
    Entry(Entry),
    /// Version 6: the identity authority reserved a further range to a home (TESSERA v1.6
    /// §1.1.1): the home, the kind of ID, the reservation's number among the home's of that kind
    /// (2 or more, the header's first ranges being number 1), and its serials of the home's key,
    /// `low` ≤ `high`.
    Reservation {
        home: u64,
        kind: RangeKind,
        number: u64,
        range: (u64, u64),
        /// Version 13: the group whose home it is reserved to; `None` before.
        group: Option<u64>,
    },
    /// Version 13: a step that the identity authority recorded of the recovery lineages.
    Lineage(Step),
    /// Version 9: a call of a home's leader to the test journal, or the test's own
    /// reconciliation (no home), with the answer the caller got (§6.4.1, §6.4.5).
    Journal {
        home: Option<u64>,
        call: JournalCall,
        answer: JournalAnswer,
    },
    /// Version 9: a dispatch of a home's leader to the test recipient (§6.4.2): `createIfAbsent`
    /// (an idempotent recipient, or the defect) or `create` (one without idempotency), the effect
    /// ID, the instruction's `[homeId, revision, ordinal]` (§6.4.1 L1637), and the answer; from
    /// version 12 the call's sending, `None` in versions 9 to 11.
    Recipient {
        home: u64,
        create_if_absent: bool,
        effect_id: Oid,
        order: (u64, u64, u64),
        answer: RecipientAnswer,
        sending: Option<Sending>,
    },
}

/// An event with its `seq` and its line in the file, and from version 12 its `time`, which a
/// call's `sent` is compared with: `None` of an entry, which has none, and before version 12.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Event {
    pub seq: u64,
    pub time: Option<u64>,
    pub line: usize,
    pub body: Body,
}

/// The header's allocation values, and in version 2 the home's first reservations and the
/// intervals a gate run scaled (Appendix A), which version 1 does not give.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Profile {
    pub block_serials: u64,
    pub block_effects: u64,
    pub reserve_serials: u64,
    pub reserve_effects: u64,
    /// The first range of OIDs reserved to the home, by serial, `[low, high]`.
    pub oids: Option<(u64, u64)>,
    /// The first range of effect IDs reserved to the home, by serial, `[low, high]`.
    pub effect_ids: Option<(u64, u64)>,
    /// `T_retire` in microseconds.
    pub retire_micros: Option<u64>,
    /// The inclusion lag bound in microseconds.
    pub inclusion_lag_micros: Option<u64>,
    /// Version 9: where the run's outbox items go; `None` before version 9, whose histories are
    /// all of `Dispatch::None`'s kind.
    pub dispatch: Option<Dispatch>,
}

/// The starting state the header's `initial` gives, read by the operation specification its
/// `operations` names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Initial {
    /// `stock-1`: the stock's count.
    Count(i128),
    /// `shop-1`: each label's count, a non-negative Integer.
    Items(BTreeMap<String, i128>),
    /// Version 13, `null`: the home of a restored group as the group it began from left it.
    Inherited,
    /// A specification the reader does not know: its `initial` is not read.
    Unknown,
}

/// One home of a version 3 header's `homes`: its ID, the operation specification its root runs,
/// that specification's starting state, and its first reservations (number 1 of each kind).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HomeSpec {
    pub home: u64,
    pub operations: String,
    pub initial: Initial,
    pub oids: (u64, u64),
    pub effect_ids: (u64, u64),
}

/// One group of a version 4 header's `groups`: its ID, its number of voters, and its homes as
/// version 3's `homes` gives them; from version 13 its recovery lineage (1 before, whose histories
/// have one) and what it began from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GroupSpec {
    pub group: u64,
    pub lineage: u64,
    pub from: Option<Began>,
    pub voters: u64,
    pub homes: Vec<HomeSpec>,
}

/// The header. In versions 1 and 2 `operations`, `home`, `initial` and the profile's `oids` and
/// `effect_ids` are the one home's, and `homes` is empty. In version 3 `homes` holds every home,
/// in the order they opened, and those fields are empty (`""`, 0, `Initial::Unknown`, `None`)
/// until the oracle makes the history of one home, whose header gives them as that home's. From
/// version 4 `groups` holds every group, and `homes` is empty and `voters` 0 as well.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Header {
    /// The format's version, 1 to 13.
    pub version: u64,
    /// The operation specification: `stock-1`, `shop-1`, or a name the checker does not know.
    pub operations: String,
    pub timeline: u64,
    pub home: u64,
    pub initial: Initial,
    pub voters: u64,
    pub max_batch: u64,
    pub profile: Profile,
    /// Version 3: every home the run opened in the group, in the order they opened.
    pub homes: Vec<HomeSpec>,
    /// From version 4: every group the run opened, in the order of their IDs.
    pub groups: Vec<GroupSpec>,
}

/// A history: its header and its events in order of observation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct History {
    pub header: Header,
    pub events: Vec<Event>,
}

type R<T> = Result<T, String>;

fn field<'a>(j: &'a Json, name: &str) -> R<&'a Json> {
    j.get(name).ok_or_else(|| format!("no \"{name}\""))
}

fn uint(j: &Json, name: &str) -> R<u64> {
    match field(j, name)? {
        Json::Num(n) if *n >= 0 => Ok(*n as u64),
        Json::Obj(_) => {
            let v = value(field(j, name)?).map_err(|e| format!("\"{name}\": {e}"))?;
            match v {
                Value::Int(n) if (0..=i128::from(u64::MAX)).contains(&n) => Ok(n as u64),
                _ => Err(format!("\"{name}\" is not an unsigned integer of 64 bits")),
            }
        }
        other => Err(format!(
            "\"{name}\" is {}, not an unsigned integer",
            other.kind()
        )),
    }
}

fn string(j: &Json, name: &str) -> R<String> {
    match field(j, name)? {
        Json::Str(s) => Ok(s.clone()),
        other => Err(format!("\"{name}\" is {}, not a string", other.kind())),
    }
}

/// A string or a number, as an ID (`attempt`).
fn ident(j: &Json, name: &str) -> R<String> {
    match field(j, name)? {
        Json::Str(s) => Ok(s.clone()),
        Json::Num(n) => Ok(n.to_string()),
        other => Err(format!("\"{name}\" is {}, not an ID", other.kind())),
    }
}

fn bytes_of_hex(s: &str) -> R<Vec<u8>> {
    if !s.len().is_multiple_of(2) {
        return Err(format!("hex of odd length: {s:?}"));
    }
    (0..s.len())
        .step_by(2)
        .map(|i| {
            let pair = &s[i..i + 2];
            if pair
                .bytes()
                .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
            {
                u8::from_str_radix(pair, 16).map_err(|e| e.to_string())
            } else {
                Err(format!("not lowercase hex: {s:?}"))
            }
        })
        .collect()
}

fn oid_of_hex(s: &str) -> R<Oid> {
    let b = bytes_of_hex(s)?;
    let a: [u8; 16] = b
        .try_into()
        .map_err(|_| format!("an OID is the hex of 16 bytes: {s:?}"))?;
    Ok(Oid(a))
}

/// An OID written as its hex, or a live reference `{"ref", "timeline"}`.
fn oid_or_ref(j: &Json) -> R<(Oid, Option<u64>)> {
    match j {
        Json::Str(s) => Ok((oid_of_hex(s)?, None)),
        Json::Obj(_) if j.get("ref").is_some() => match value(j)? {
            Value::Ref { oid, timeline } => Ok((oid, Some(timeline))),
            _ => unreachable!("a ref"),
        },
        other => Err(format!("{} where an OID was expected", other.kind())),
    }
}

fn oid_field(j: &Json, name: &str) -> R<Oid> {
    match field(j, name)? {
        Json::Str(s) => oid_of_hex(s),
        other => Err(format!("\"{name}\" is {}, not an OID", other.kind())),
    }
}

/// An effect ID: the hex of 16 bytes, or a number (its serial).
fn effect_id(j: &Json) -> R<Oid> {
    match j {
        Json::Str(s) => oid_of_hex(s),
        Json::Num(n) if *n >= 0 => Ok(Oid::from_serial(*n as u64)),
        other => Err(format!("an effect ID is {}", other.kind())),
    }
}

fn oids(j: &Json, name: &str) -> R<Vec<Oid>> {
    match j.get(name) {
        None => Ok(Vec::new()),
        Some(Json::Arr(items)) => items
            .iter()
            .map(|i| match i {
                Json::Str(s) => oid_of_hex(s),
                other => Err(format!("\"{name}\" holds {}, not an OID", other.kind())),
            })
            .collect(),
        Some(other) => Err(format!("\"{name}\" is {}, not an array", other.kind())),
    }
}

fn normalize_decimal(s: &str) -> R<(bool, String)> {
    let (neg, digits) = match s.strip_prefix('-') {
        Some(d) => (true, d),
        None => (false, s),
    };
    if digits.is_empty() || !digits.bytes().all(|c| c.is_ascii_digit()) {
        return Err(format!("{{\"int\"}} holds no decimal integer: {s:?}"));
    }
    let digits = digits.trim_start_matches('0');
    let digits = if digits.is_empty() { "0" } else { digits };
    Ok((neg && digits != "0", digits.to_string()))
}

/// A ManyTalk value (the format's "Values").
pub fn value(j: &Json) -> R<Value> {
    Ok(match j {
        Json::Null => Value::Nil,
        Json::Bool(true) => Value::True,
        Json::Bool(false) => Value::False,
        Json::Num(n) => Value::Int(i128::from(*n)),
        Json::Str(s) => Value::Str(s.clone()),
        Json::Arr(items) => Value::Array(items.iter().map(value).collect::<R<_>>()?),
        Json::Obj(members) => {
            let only = |name: &str| members.len() == 1 && members[0].0 == name;
            if only("int") {
                let Json::Str(s) = &members[0].1 else {
                    return Err("{\"int\"} holds no string".into());
                };
                let (neg, digits) = normalize_decimal(s)?;
                let text = if neg { format!("-{digits}") } else { digits };
                match text.parse::<i128>() {
                    Ok(n) => Value::Int(n),
                    Err(_) => Value::BigInt(text),
                }
            } else if only("sym") {
                let Json::Str(s) = &members[0].1 else {
                    return Err("{\"sym\"} holds no string".into());
                };
                Value::Sym(s.clone())
            } else if only("hex") {
                let Json::Str(s) = &members[0].1 else {
                    return Err("{\"hex\"} holds no string".into());
                };
                Value::Bytes(bytes_of_hex(s)?)
            } else if members.len() == 2 && j.get("ref").is_some() && j.get("timeline").is_some() {
                let Some(Json::Str(s)) = j.get("ref") else {
                    return Err("{\"ref\"} holds no string".into());
                };
                Value::Ref {
                    oid: oid_of_hex(s)?,
                    timeline: uint(j, "timeline")?,
                }
            } else {
                return Err(format!(
                    "an object that is no value of the format: {:?}",
                    members.iter().map(|(k, _)| k.as_str()).collect::<Vec<_>>()
                ));
            }
        }
    })
}

fn values(j: &Json, name: &str) -> R<Vec<Value>> {
    match field(j, name)? {
        Json::Arr(items) => items.iter().map(value).collect(),
        other => Err(format!("\"{name}\" is {}, not an array", other.kind())),
    }
}

fn key(j: &Json) -> R<Key> {
    let k = field(j, "key")?;
    Ok(Key {
        caller: string(k, "caller").map_err(|e| format!("key: {e}"))?,
        session: uint(k, "session").map_err(|e| format!("key: {e}"))?,
        token: value(field(k, "token").map_err(|e| format!("key: {e}"))?)?,
    })
}

/// A binding's or a query's `declared`: required in version 3 (`[]` when it declares nothing), and
/// unknown to versions 1 and 2. Each entry is `{"mode": "read" | "test", "ref", "timeline"}`, a
/// read of a version reference with its `"revision"` (edition 18, R6: a reference of kind 7, or
/// with kind 1 one of kind 8). The order and the uniqueness R6 requires are not checked here.
fn declared(j: &Json, version: u64) -> R<Option<Vec<Declared>>> {
    match (j.get("declared"), version >= 3) {
        (None, false) => Ok(None),
        (Some(_), false) => Err(format!(
            "\"declared\", which version {version} of the format does not know"
        )),
        (None, true) => Err("no \"declared\" (version 3: always present, [] for none)".into()),
        (Some(Json::Arr(items)), true) => items
            .iter()
            .map(|d| declaration(d).map_err(|e| format!("declared: {e}")))
            .collect::<R<_>>()
            .map(Some),
        (Some(other), true) => Err(format!("\"declared\" is {}, not an array", other.kind())),
    }
}

fn declaration(d: &Json) -> R<Declared> {
    let kind = match string(d, "mode")?.as_str() {
        "read" => DeclaredKind::Read,
        "test" => DeclaredKind::Test,
        other => return Err(format!("a mode {other:?}, not \"read\" or \"test\" (R6)")),
    };
    let revision = match d.get("revision") {
        None => None,
        Some(_) if kind == DeclaredKind::Test => {
            return Err("a test declares a live reference, not a version reference (R6)".into());
        }
        Some(_) => Some(uint(d, "revision")?),
    };
    Ok(Declared {
        kind,
        oid: oid_field(d, "ref")?,
        timeline: uint(d, "timeline")?,
        revision,
    })
}

fn binding(j: &Json, version: u64) -> R<Binding> {
    let b = field(j, "binding")?;
    let (receiver, receiver_timeline) =
        oid_or_ref(field(b, "receiver")?).map_err(|e| format!("binding: receiver: {e}"))?;
    let selector = string(b, "selector").map_err(|e| format!("binding: {e}"))?;
    let block = match b.get("block") {
        None => None,
        Some(Json::Str(s)) => {
            bytes_of_hex(s).map_err(|e| format!("binding: block: {e}"))?;
            Some(s.clone())
        }
        Some(other) => return Err(format!("binding: \"block\" is {}", other.kind())),
    };
    if (selector == "<block>") != block.is_some() {
        return Err(
            "binding: a block request names \"<block>\" and its \"block\", and only it".into(),
        );
    }
    Ok(Binding {
        receiver,
        receiver_timeline,
        selector,
        args: values(b, "args").map_err(|e| format!("binding: {e}"))?,
        block,
        declared: declared(b, version).map_err(|e| format!("binding: {e}"))?,
    })
}

fn query(q: &Json, version: u64) -> R<Query> {
    let (receiver, receiver_timeline) = oid_or_ref(field(q, "receiver")?)?;
    Ok(Query {
        receiver,
        receiver_timeline,
        selector: string(q, "selector")?,
        args: values(q, "args")?,
        declared: declared(q, version)?,
    })
}

fn range(j: &Json, name: &str) -> R<Option<(u64, u64)>> {
    match field(j, name)? {
        Json::Arr(items) if items.is_empty() => Ok(None),
        Json::Arr(items) if items.len() == 2 => {
            let n = |i: usize| match value(&items[i])? {
                Value::Int(n) if (0..=i128::from(u64::MAX)).contains(&n) => Ok(n as u64),
                _ => Err(format!("\"{name}\" holds no unsigned integer")),
            };
            let (lo, hi) = (n(0)?, n(1)?);
            Ok((lo <= hi).then_some((lo, hi)))
        }
        _ => Err(format!("\"{name}\" is not [low, high]")),
    }
}

fn reason_number(j: &Json, name: &str) -> R<u32> {
    match field(j, name)? {
        Json::Num(n) if (1..=11).contains(n) => Ok(*n as u32),
        Json::Str(s) => match s.as_str() {
            "applicationFailure" | "signal" => Ok(1),
            "failedPrecondition" => Ok(2),
            "CrossHomeTransaction" | "CrossHomeQuery" => Ok(3),
            "ImmutabilityViolation" => Ok(4),
            "UnpublishedForkObject" => Ok(5),
            "UndeclaredRead" => Ok(9),
            "NotYetPublished" => Ok(10),
            "ObjectGone" => Ok(11),
            _ => Err(format!("\"{name}\" names no reason of R7: {s:?}")),
        },
        other => Err(format!(
            "\"{name}\" is {}, not one of R7's reasons 1 to 11",
            other.kind()
        )),
    }
}

/// A status observation's answer: R8's code, or a name. Version 1 knows the codes 0 to 7 of
/// edition 18; version 2 also 8 and 9, the port's edition MT-1's `RetiredRequest` with
/// `WasCommitted` and with `WasRejected`.
fn status_code(j: &Json, version: u64) -> R<StatusCode> {
    let named = |s: &str, disposition: Option<&Json>| -> R<u8> {
        Ok(match (s, disposition) {
            ("unrecorded", None) => 0,
            ("committed", None) => 1,
            ("rejected", None) => 2,
            ("closedSession", None) => 3,
            ("retiredRequest", None | Some(Json::Null)) => 4,
            ("retiredRequest", Some(Json::Str(d))) if version >= 2 && d == "wasCommitted" => 8,
            ("retiredRequest", Some(Json::Str(d))) if version >= 2 && d == "wasRejected" => 9,
            ("retiredRequest", Some(_)) if version == 1 => 4,
            ("sessionRetired", None | Some(Json::Null)) => 5,
            ("sessionRetired", Some(Json::Str(d))) if d == "noAdmissions" => 6,
            ("sessionRetired", Some(Json::Str(d))) if d == "hadAdmissions" => 7,
            _ => return Err(format!("an answer that names no durable status: {s:?}")),
        })
    };
    let highest = if version >= 2 { 9 } else { 7 };
    Ok(StatusCode(match j {
        Json::Num(n) if (0..=highest).contains(n) => *n as u8,
        Json::Num(n) => {
            return Err(format!(
                "\"answer\" {n} is no status answer of version {version} (0 to {highest})"
            ));
        }
        Json::Str(s) => named(s, None)?,
        Json::Obj(_) => named(&string(j, "kind")?, j.get("disposition"))?,
        other => return Err(format!("\"answer\" is {}", other.kind())),
    }))
}

fn disposition(j: &Json) -> R<Option<Disposition>> {
    match field(j, "disposition")? {
        Json::Null => Ok(None),
        Json::Str(s) if s == "noAdmissions" => Ok(Some(Disposition::NoAdmissions)),
        Json::Str(s) if s == "hadAdmissions" => Ok(Some(Disposition::HadAdmissions)),
        _ => Err("\"disposition\" is not \"noAdmissions\", \"hadAdmissions\" or null".into()),
    }
}

fn response(r: &Json, version: u64) -> R<Response> {
    let kind = string(r, "kind")?;
    let receipt = |r: &Json| -> R<Vec<u8>> {
        match value(field(r, "receipt")?)? {
            Value::Bytes(b) => Ok(b),
            _ => Err("\"receipt\" is not {\"hex\": ...}".into()),
        }
    };
    Ok(match kind.as_str() {
        "committed" => Response::Committed {
            revision: uint(r, "revision")?,
            receipt: receipt(r)?,
            result: value(field(r, "result")?)?,
            effects: match r.get("effects") {
                None => None,
                Some(_) => Some(values(r, "effects")?),
            },
        },
        "rejected" => Response::Rejected {
            revision: uint(r, "revision")?,
            receipt: receipt(r)?,
            reason: reason_number(r, "reason")?,
            detail: value(field(r, "detail")?)?,
        },
        "requestIdConflict" => Response::RequestIdConflict,
        "unrecorded" => Response::Unrecorded {
            revision: uint(r, "revision")?,
        },
        "outcomeUnknown" => Response::OutcomeUnknown,
        "notAdmitted" => {
            let reason = string(r, "reason")?;
            // Version 3's two refusals of §1.2 (rules 3 and 6), which earlier versions do not know.
            let staging = reason == "UnstagedDependency"
                || reason.starts_with("UnstagedDependency(")
                || reason == "LimitExceeded(stagedBytes)";
            if staging && version < 3 {
                return Err(format!(
                    "notAdmitted with {reason:?}, which version {version} of the format does not \
                     know"
                ));
            }
            // Version 13's refusal before a restored home is in service.
            if reason == UNRECONCILED && version < 13 {
                return Err(format!(
                    "notAdmitted with {reason:?}, which version {version} of the format does not \
                     know (version 13)"
                ));
            }
            // Version 5's refusal for the bound of the dependency set (Appendix A L3332).
            if reason == DEPENDENCY_SET_REFUSAL && version < 5 {
                return Err(format!(
                    "notAdmitted with {reason:?}, which version {version} of the format does not \
                     know (version 5)"
                ));
            }
            // Version 9's refusal for the outbox quota (§2.4 L1033) is read in every version, as
            // the version 1 reader read it (a fixture of version 1 holds it): the oracle judges
            // it from version 9, which defines it.
            Response::NotAdmitted { reason }
        }
        "bindingNotRetained" => Response::BindingNotRetained,
        "malformed" => Response::Malformed,
        "unauthorized" => Response::Unauthorized,
        "read" => Response::Read {
            result: value(field(r, "result")?)?,
            revision: uint(r, "revision")?,
        },
        "queryFailed" => Response::QueryFailed {
            reason: reason_number(r, "reason")?,
            detail: value(field(r, "detail")?)?,
        },
        "unavailable" => Response::Unavailable,
        "redirect" => {
            match field(r, "leader")? {
                Json::Null | Json::Num(_) => {}
                other => return Err(format!("\"leader\" is {}", other.kind())),
            }
            Response::Redirect
        }
        "mutationRequiresRequest" => Response::MutationRequiresRequest,
        "closedSession" => Response::ClosedSession,
        "retiredRequest" => Response::RetiredRequest {
            disposition: retired(r)?,
        },
        "sessionRetired" => Response::SessionRetired {
            disposition: disposition(r)?,
        },
        "stale" => Response::Stale {
            result: value(field(r, "result")?)?,
            revision: uint(r, "revision")?,
            timeline: uint(r, "timeline")?,
            lineage: uint(r, "lineage")?,
        },
        "noCachedValue" => Response::NoCachedValue,
        "closed" if version >= 2 => Response::Closed,
        "closed" => {
            return Err(format!(
                "a response \"closed\", which version {version} of the format does not know"
            ));
        }
        other => return Err(format!("a response of an unknown kind {other:?}")),
    })
}

fn outcome(j: &Json) -> R<Outcome> {
    let o = field(j, "outcome")?;
    match string(o, "kind")?.as_str() {
        "committed" => Ok(Outcome::Committed {
            result: value(field(o, "result")?)?,
            // Left out, the instructions are the record's `effects` (filled in by `record`).
            effects: match o.get("effects") {
                None => Vec::new(),
                Some(_) => values(o, "effects")?,
            },
        }),
        "rejected" => Ok(Outcome::Rejected {
            reason: reason_number(o, "reason")?,
            detail: value(field(o, "detail")?)?,
        }),
        other => Err(format!("an outcome of an unknown kind {other:?}")),
    }
}

fn retired(j: &Json) -> R<Retired> {
    match string(j, "disposition")?.as_str() {
        "wasCommitted" => Ok(Retired::WasCommitted),
        "wasRejected" => Ok(Retired::WasRejected),
        other => Err(format!("a retired disposition {other:?}")),
    }
}

fn digest(j: &Json, name: &str) -> R<Vec<u8>> {
    let d = bytes_of_hex(&string(j, name)?)?;
    if d.len() != 48 {
        return Err(format!("\"{name}\" is not the hex of 48 bytes (H, R0)"));
    }
    Ok(d)
}

fn uints(j: &Json, name: &str) -> R<Vec<u64>> {
    match field(j, name)? {
        Json::Arr(items) => items
            .iter()
            .map(|i| match i {
                Json::Num(n) if *n >= 0 => Ok(*n as u64),
                other => Err(format!(
                    "\"{name}\" holds {}, not an unsigned integer",
                    other.kind()
                )),
            })
            .collect(),
        other => Err(format!("\"{name}\" is {}, not an array", other.kind())),
    }
}

/// The entry types of version 1; version 2 knows these and [`V2_TYPES`].
const V1_TYPES: &[&str] = &[
    "allocationBlock",
    "installation",
    "mutationCompletion",
    "strictObservation",
    "noOp",
];

/// The entry types version 2 adds.
const V2_TYPES: &[&str] = &[
    "retirement",
    "sessionControl",
    "tick",
    "checkpointControl",
    "rangeReservation",
];

/// The entry type version 3 adds; it writes a home's creation, which versions 1 and 2 write as
/// `installation`, and has no `installation`.
const V3_TYPE: &str = "placementControl";

/// The entry type version 5 adds: an observation of publication (TESSERA v1.6 L918), which
/// versions 3 and 4 write as a `strictObservation`.
const V5_TYPE: &str = "publicationObservation";

/// Version 5's refusal of a delivery whose dependency set passes its bound (Appendix A L3332),
/// as the format spells it.
pub const DEPENDENCY_SET_REFUSAL: &str = "LimitExceeded(dependencySet)";

/// Version 13's refusal of a request at a restored home that is not in service yet (§6.4.3 step
/// 4), as the format spells it.
pub const UNRECONCILED: &str = "Unreconciled";

/// The entry type version 9 adds: the outbox's control transitions (OBC, §6.4.1 L1627).
const V9_TYPE: &str = "outboxControl";

/// Version 9's refusal of an effect-producing request whose items do not fit what is left of the
/// outbox quota (§2.4 L1033), as the format spells it.
pub const OUTBOX_REFUSAL: &str = "OutboxBacklogExceeded";

/// Version 9's `outboxControl` record: `{"changes": [{"effectId", "state", "attempt"}, ...]}`, at
/// least one change, the effect ID as the hex of its 16 bytes and the state one of the lifecycle's
/// (§6.4.1 L1618). Which item a change may name and in what order is the oracle's to judge.
fn outbox_changes(r: &Json) -> R<Vec<OutboxChange>> {
    let Json::Arr(items) = field(r, "changes")? else {
        return Err("\"changes\" is not an array".into());
    };
    if items.is_empty() {
        return Err("\"changes\" holds no change: an outboxControl records one or more".into());
    }
    items
        .iter()
        .enumerate()
        .map(|(n, c)| {
            let at = |e: String| format!("changes[{n}]: {e}");
            if !matches!(c, Json::Obj(_)) {
                return Err(at(format!(
                    "{}, not {{\"effectId\", \"state\", \"attempt\"}}",
                    c.kind()
                )));
            }
            let state = match string(c, "state").map_err(at)?.as_str() {
                "registered" => ItemState::Registered,
                "dispatching" => ItemState::Dispatching,
                "resolved" => ItemState::Resolved,
                "unresolvedDelivery" => ItemState::UnresolvedDelivery,
                "compacted" => ItemState::Compacted,
                other => {
                    return Err(at(format!(
                        "a state {other:?}, not one of the lifecycle's (registered, dispatching, \
                         resolved, unresolvedDelivery, compacted; §6.4.1 L1618)"
                    )));
                }
            };
            Ok(OutboxChange {
                effect_id: oid_field(c, "effectId").map_err(at)?,
                state,
                attempt: uint(c, "attempt").map_err(at)?,
            })
        })
        .collect()
}

/// A completion's `dependencies` (version 5; TESSERA v1.6 §1.3 L582, §2.1 L923): always present,
/// `[]` where the evaluation read no published object of its home; each `{"oid", "version"}`, the
/// OID as the hex of its 16 bytes and the version as the hex of `C(TCE(OBJ))`, 16 bytes (edition
/// 16 R0, R3). Versions 1 to 4 do not know it. The order and the uniqueness the format requires
/// are the oracle's checks, which name the event.
fn dependencies(r: &Json, version: u64) -> R<Option<Vec<Dependency>>> {
    let items = match (r.get("dependencies"), version >= 5) {
        (None, false) => return Ok(None),
        (Some(_), false) => {
            return Err(format!(
                "\"dependencies\", which version {version} of the format does not know \
                 (version 5)"
            ));
        }
        (None, true) => {
            return Err(
                "no \"dependencies\" (version 5: always present, [] where the \
                        evaluation read no published object of its home)"
                    .into(),
            );
        }
        (Some(Json::Arr(items)), true) => items,
        (Some(other), true) => {
            return Err(format!(
                "\"dependencies\" is {}, not an array",
                other.kind()
            ));
        }
    };
    items
        .iter()
        .enumerate()
        .map(|(n, d)| {
            let at = |e: String| format!("dependencies[{n}]: {e}");
            if !matches!(d, Json::Obj(_)) {
                return Err(at(format!("{}, not {{\"oid\", \"version\"}}", d.kind())));
            }
            let version = bytes_of_hex(&string(d, "version").map_err(at)?).map_err(at)?;
            Ok(Dependency {
                oid: oid_field(d, "oid").map_err(at)?,
                version: version.try_into().map_err(|_| {
                    at(
                        "\"version\" is not the hex of 16 bytes, C(TCE(OBJ)) (edition 18 R0, \
                        R3)"
                        .into(),
                    )
                })?,
            })
        })
        .collect::<R<_>>()
        .map(Some)
}

fn record(kind: &str, r: &Json, version: u64) -> R<Record> {
    let unknown_to_version = (V2_TYPES.contains(&kind) && version < 2)
        || (kind == V3_TYPE && version < 3)
        || (kind == V5_TYPE && version < 5)
        || (kind == V9_TYPE && version < 9);
    if unknown_to_version {
        return Err(format!(
            "an entry of type {kind:?}, which version {version} of the format does not know"
        ));
    }
    if kind == "installation" && version >= 3 {
        return Err(format!(
            "an entry of type \"installation\", which version {version} of the format writes as \
             \"placementControl\" \"homeCreate\""
        ));
    }
    if !V1_TYPES.contains(&kind)
        && !V2_TYPES.contains(&kind)
        && ![V3_TYPE, V5_TYPE, V9_TYPE].contains(&kind)
    {
        return Err(format!("an entry of an unknown type {kind:?}"));
    }
    Ok(match kind {
        "allocationBlock" => Record::AllocationBlock {
            term: uint(r, "term")?,
            serials: range(r, "serials")?,
            effects: range(r, "effects")?,
        },
        "installation" => Record::Installation {
            root: oid_field(r, "root")?,
            published: oids(r, "published")?,
        },
        "placementControl" => match string(r, "control")?.as_str() {
            "homeCreate" => Record::HomeCreate {
                root: oid_field(r, "root")?,
                published: match r.get("published") {
                    Some(_) => oids(r, "published")?,
                    None => return Err("no \"published\"".into()),
                },
            },
            other => return Err(format!("a placement control of an unknown kind {other:?}")),
        },
        "mutationCompletion" => {
            let effects: Vec<EffectRecord> = match r.get("effects") {
                None => Vec::new(),
                Some(Json::Arr(items)) => items
                    .iter()
                    .map(|e| {
                        Ok(EffectRecord {
                            ordinal: uint(e, "ordinal")?,
                            effect_id: effect_id(field(e, "effectId")?)?,
                            instruction: value(field(e, "instruction")?)?,
                        })
                    })
                    .collect::<R<_>>()?,
                Some(other) => return Err(format!("\"effects\" is {}", other.kind())),
            };
            let mut outcome = outcome(r)?;
            if let Outcome::Committed { effects: ins, .. } = &mut outcome
                && field(r, "outcome")?.get("effects").is_none()
            {
                *ins = effects.iter().map(|e| e.instruction.clone()).collect();
            }
            Record::MutationCompletion {
                key: key(r)?,
                binding: binding(r, version)?,
                outcome,
                published: oids(r, "published")?,
                changed: oids(r, "changed")?,
                effects,
                dependencies: dependencies(r, version)?,
            }
        }
        // Version 5 (TESSERA v1.6 L918): the record is versions 3's and 4's.
        "publicationObservation" => match string(r, "observation")?.as_str() {
            "publication" => Record::StrictObservation(Observation::Publication),
            other => {
                return Err(format!(
                    "an observation {other:?} typed publicationObservation, which records an \
                     observation of publication alone, {{\"observation\": \"publication\"}}"
                ));
            }
        },
        "strictObservation" => {
            Record::StrictObservation(match string(r, "observation")?.as_str() {
                "status" => Observation::Status {
                    key: key(r)?,
                    answer: status_code(field(r, "answer")?, version)?,
                },
                "read" => Observation::Read {
                    query: match field(r, "query")? {
                        Json::Str(s) => {
                            let digest = bytes_of_hex(s)?;
                            if digest.len() != 48 {
                                return Err("a query digest is the hex of 48 bytes (H, R0)".into());
                            }
                            QueryRef::Digest(digest)
                        }
                        q => QueryRef::Query(query(q, version)?),
                    },
                    result: {
                        let j = field(r, "result")?;
                        match (j.get("kind"), j.get("result")) {
                            (Some(Json::Str(k)), Some(v)) if k == "committed" => value(v)?,
                            _ => value(j)?,
                        }
                    },
                },
                // §2.3 L968: "The entry records its revision", and nothing else of it is logged.
                "publication" if (3..5).contains(&version) => Observation::Publication,
                "publication" if version >= 5 => {
                    return Err(format!(
                        "an observation of publication typed strictObservation, which version \
                         {version} of the format types publicationObservation (TESSERA v1.6 L918)"
                    ));
                }
                "publication" => {
                    return Err(format!(
                        "an observation of publication, which version {version} of the format \
                         does not know (version 3, TM5's slice 5e1)"
                    ));
                }
                other => return Err(format!("an observation of an unknown kind {other:?}")),
            })
        }
        "noOp" => Record::NoOp,
        "retirement" => Record::Retirement {
            keys: match field(r, "keys")? {
                Json::Arr(items) if !items.is_empty() => items
                    .iter()
                    .map(|k| {
                        Ok(RetiredKey {
                            digest: digest(k, "keyDigest")?,
                            key: match k.get("key") {
                                None | Some(Json::Null) => None,
                                Some(_) => Some(key(k)?),
                            },
                            disposition: retired(k)?,
                        })
                    })
                    .collect::<R<_>>()?,
                _ => return Err("\"keys\" is not an array of one key or more".into()),
            },
        },
        "sessionControl" => match string(r, "control")?.as_str() {
            "close" => Record::SessionClose {
                session: uint(r, "session")?,
            },
            "closeRange" if version >= 7 => Record::SessionCloseRange {
                range: range(r, "range")?
                    .ok_or("a closed range is a range of sessions [low, high], low <= high")?,
            },
            "closeRange" => {
                return Err(format!(
                    "a session control \"closeRange\", which version {version} of the format does \
                     not know (version 7)"
                ));
            }
            "compactRange" if version >= 8 => {
                let range = range(r, "range")?
                    .ok_or("a retired range is a range of sessions [low, high], low <= high")?;
                let admitted = uints(r, "admitted")?;
                if admitted.windows(2).any(|w| w[0] >= w[1]) {
                    return Err(format!(
                        "\"admitted\" is {admitted:?}: it names its sessions in ascending order, \
                         each once (the format, version 8)"
                    ));
                }
                Record::SessionCompactRange { range, admitted }
            }
            "compactRange" => {
                return Err(format!(
                    "a session control \"compactRange\", which version {version} of the format \
                     does not know (version 8)"
                ));
            }
            "compact" => Record::SessionCompact {
                session: uint(r, "session")?,
                disposition: disposition(r)?.ok_or(
                    "a compaction records a disposition, \"noAdmissions\" or \"hadAdmissions\"",
                )?,
            },
            kind if V13_CONTROLS.contains(&kind) && version >= 13 => restoration(kind, r)?,
            kind if V13_CONTROLS.contains(&kind) => {
                return Err(format!(
                    "a session control {kind:?}, which version {version} of the format does not \
                     know (version 13)"
                ));
            }
            other => return Err(format!("a session control of an unknown kind {other:?}")),
        },
        "tick" => Record::Tick {
            committed: uint(r, "committed")?,
            reading: uint(r, "reading")?,
        },
        "checkpointControl" => match string(r, "control")?.as_str() {
            "cut" => Record::CheckpointCut,
            "inclusion" => Record::CheckpointInclusion {
                cut: uint(r, "cut")?,
                holders: uints(r, "holders")?,
                committed: uint(r, "committed")?,
                reading: uint(r, "reading")?,
            },
            other => return Err(format!("a checkpoint control of an unknown kind {other:?}")),
        },
        "rangeReservation" => Record::RangeReservation {
            kind: match string(r, "kind")?.as_str() {
                "oids" => RangeKind::Oids,
                "effectIds" => RangeKind::EffectIds,
                other => return Err(format!("a reservation of an unknown kind {other:?}")),
            },
            number: uint(r, "number")?,
            range: range(r, "range")?.ok_or("a reservation is a range [low, high], low <= high")?,
        },
        "outboxControl" => Record::OutboxControl {
            changes: outbox_changes(r)?,
        },
        other => unreachable!("an entry type checked above: {other}"),
    })
}

/// Version 13's records of `sessionControl`.
const V13_CONTROLS: &[&str] = &[
    "fence",
    "inService",
    "complete",
    "notAdmitted",
    "late",
    "decided",
];

/// The 48 bytes of a digest (`H`, R0) written as a value, `{"hex": ...}`, as version 13's records
/// write one.
fn digest_value(j: &Json, name: &str) -> R<Vec<u8>> {
    match value(field(j, name)?)? {
        Value::Bytes(b) if b.len() == 48 => Ok(b),
        _ => Err(format!(
            "\"{name}\" is not {{\"hex\": ...}} of 48 bytes (H, R0)"
        )),
    }
}

/// An array of pairs of unsigned integers.
fn pairs(j: &Json, name: &str) -> R<Vec<(u64, u64)>> {
    let Json::Arr(items) = field(j, name)? else {
        return Err(format!("\"{name}\" is not an array"));
    };
    items
        .iter()
        .map(|i| match i {
            Json::Arr(p) => match p.as_slice() {
                [Json::Num(a), Json::Num(b)] if *a >= 0 && *b >= 0 => Ok((*a as u64, *b as u64)),
                _ => Err(format!(
                    "\"{name}\" holds what is no pair of unsigned integers"
                )),
            },
            other => Err(format!("\"{name}\" holds {}, not a pair", other.kind())),
        })
        .collect()
}

/// Version 13's `sessionControl` records of a restored home (the format's 'What version 13
/// changes from version 12').
fn restoration(control: &str, r: &Json) -> R<Record> {
    let first = |name: &str| range(r, name)?.ok_or(format!("\"{name}\" is not [low, high]"));
    Ok(match control {
        "fence" => Record::SessionFence {
            lineage: uint(r, "lineage")?,
            fences: pairs(r, "fences")?,
            oids: first("oids")?,
            effect_ids: first("effectIds")?,
            new: match field(r, "new")? {
                Json::Bool(b) => *b,
                other => return Err(format!("\"new\" is {}, not a boolean", other.kind())),
            },
        },
        "inService" => Record::ReturnToService {
            lineage: uint(r, "lineage")?,
        },
        "complete" => {
            let runs = pairs(r, "runs")?;
            if let Some((lo, hi)) = runs.iter().find(|(lo, hi)| lo > hi) {
                return Err(format!(
                    "a run [{lo}, {hi}] of sessions, not [low, high], low <= high"
                ));
            }
            Record::ProofOfSessions {
                issuer: uint(r, "issuer")?,
                runs,
            }
        }
        "notAdmitted" => Record::ProofOfKey {
            issuer: uint(r, "issuer")?,
            session: uint(r, "session")?,
            key: digest_value(r, "key")?,
        },
        "late" => Record::LateFinding {
            issuer: uint(r, "issuer")?,
            key: key(r)?,
            binding: digest_value(r, "binding")?,
            outcome: outcome(r)?,
            receipt: match value(field(r, "receipt")?)? {
                Value::Bytes(b) => b,
                _ => return Err("\"receipt\" is not {\"hex\": ...}".into()),
            },
            effects: match field(r, "effects")? {
                Json::Arr(_) => oids(r, "effects")?,
                other => return Err(format!("\"effects\" is {}, not an array", other.kind())),
            },
        },
        "decided" => Record::Decided {
            key: digest_value(r, "key")?,
        },
        other => unreachable!("a control checked by the caller: {other}"),
    })
}

/// Version 13: `lineages` and `late` of a response (the format's 'An answer from a restored home
/// names lineages'): both or neither beside `committed`, `rejected` and `retiredRequest`, and
/// `lineages` beside `read`, whose first is `null`; no other kind has them, nor any version before.
fn beside(r: &Json, version: u64) -> R<Beside> {
    let kind = string(r, "kind")?;
    let (names, late) = (r.get("lineages"), r.get("late"));
    if names.is_none() && late.is_none() {
        return Ok(Beside::default());
    }
    if version < 13 {
        return Err(format!(
            "\"lineages\" or \"late\" beside {kind:?}, which version {version} of the format does \
             not know (version 13)"
        ));
    }
    let keyed = matches!(kind.as_str(), "committed" | "rejected" | "retiredRequest");
    if !keyed && kind != "read" {
        return Err(format!(
            "\"lineages\" or \"late\" beside {kind:?}, which carries neither (the format, version \
             13)"
        ));
    }
    let lineages = match names {
        Some(Json::Arr(p)) => match p.as_slice() {
            [Json::Num(a), Json::Num(b)] if keyed && *a >= 0 && *b >= 0 => {
                (Some(*a as u64), *b as u64)
            }
            [Json::Null, Json::Num(b)] if !keyed && *b >= 0 => (None, *b as u64),
            _ => {
                return Err(format!(
                    "\"lineages\" beside {kind:?} is not [{}, serving]",
                    if keyed { "completed" } else { "null" }
                ));
            }
        },
        Some(other) => return Err(format!("\"lineages\" is {}, not a pair", other.kind())),
        None => return Err("\"late\" without \"lineages\"".into()),
    };
    let late = match late {
        Some(Json::Null) => Some(None),
        None if keyed => return Err("\"lineages\" without \"late\"".into()),
        None => None,
        Some(_) if !keyed => return Err("\"late\" beside a read is not null".into()),
        Some(l) => match value(l)? {
            Value::Bytes(b) => Some(Some(b)),
            _ => return Err("\"late\" is neither null nor {\"hex\": ...}".into()),
        },
    };
    Ok(Beside {
        lineages: Some(lineages),
        late,
    })
}

/// Version 13's event `lineage`.
fn step(j: &Json) -> R<Body> {
    let at = |e: String| format!("lineage: {e}");
    Ok(Body::Lineage(
        match string(j, "act").map_err(at)?.as_str() {
            "fenced" => Step::Fenced {
                lineage: uint(j, "lineage").map_err(at)?,
                session: uint(j, "session").map_err(at)?,
                by: uint(j, "by").map_err(at)?,
            },
            "inService" => Step::InService {
                lineage: uint(j, "lineage").map_err(at)?,
            },
            other => {
                return Err(at(format!(
                    "an act {other:?}, not \"fenced\" or \"inService\""
                )));
            }
        },
    ))
}

/// The header's `initial`, read by the operation specification: `stock-1`'s `count`, an
/// Integer; `shop-1`'s and `shop-2`'s `items`, an object from each label to its count, a
/// non-negative Integer (`shop-2`'s `kept` starts nil and is not written).
fn initial(operations: &str, initial: &Json) -> R<Initial> {
    Ok(match operations {
        "stock-1" => match value(field(initial, "count")?)? {
            Value::Int(n) => Initial::Count(n),
            _ => return Err("\"initial\": \"count\" is not an Integer".into()),
        },
        "shop-1" | "shop-2" => match field(initial, "items")? {
            Json::Obj(members) => {
                let mut items = BTreeMap::new();
                for (label, count) in members {
                    match value(count)? {
                        Value::Int(n) if n >= 0 => {
                            items.insert(label.clone(), n);
                        }
                        _ => {
                            return Err(format!(
                                "\"initial\": \"items\": the count of {label:?} is not a non-negative Integer"
                            ));
                        }
                    }
                }
                Initial::Items(items)
            }
            other => {
                return Err(format!(
                    "\"initial\": \"items\" is {}, not an object from labels to counts",
                    other.kind()
                ));
            }
        },
        _ => Initial::Unknown,
    })
}

/// A reservation `[low, high]` with `low` ≤ `high`, by serial.
fn first_range(j: &Json, name: &str) -> R<(u64, u64)> {
    range(j, name)?.ok_or(format!(
        "\"{name}\", the first reservation, is not [low, high], low <= high"
    ))
}

/// Version 3's `homes`: at least one, each with its `home`, `operations`, `initial`, `oids` and
/// `effectIds`, no home twice. In a restored group of version 13 (`restored`) an `initial` may be
/// `null`.
fn homes(j: &Json, restored: bool) -> R<Vec<HomeSpec>> {
    let Json::Arr(items) = field(j, "homes")? else {
        return Err("\"homes\" is not an array".into());
    };
    if items.is_empty() {
        return Err("\"homes\" names no home: a run opens one or more".into());
    }
    let mut out: Vec<HomeSpec> = Vec::new();
    for (n, h) in items.iter().enumerate() {
        let at = |e: String| format!("homes[{n}]: {e}");
        let home = uint(h, "home").map_err(at)?;
        if out.iter().any(|o| o.home == home) {
            return Err(at(format!("home {home} is listed twice")));
        }
        let operations = string(h, "operations").map_err(at)?;
        let begins = field(h, "initial").map_err(at)?;
        out.push(HomeSpec {
            home,
            initial: match (begins, operations.as_str()) {
                (Json::Null, "stock-1" | "shop-1" | "shop-2") if restored => Initial::Inherited,
                _ => initial(&operations, begins).map_err(at)?,
            },
            operations,
            oids: first_range(h, "oids").map_err(at)?,
            effect_ids: first_range(h, "effectIds").map_err(at)?,
        });
    }
    Ok(out)
}

/// Version 13: a group's `from`, always present: `null`, or `{"group", "position": [index, term]}`.
fn began(g: &Json) -> R<Option<Began>> {
    let f = match field(g, "from")? {
        Json::Null => return Ok(None),
        f @ Json::Obj(_) => f,
        other => return Err(format!("\"from\" is {}", other.kind())),
    };
    let (index, term) = match field(f, "position")? {
        Json::Arr(p) => match p.as_slice() {
            [Json::Num(i), Json::Num(t)] if *i >= 0 && *t >= 0 => (*i as u64, *t as u64),
            _ => return Err("from: \"position\" is not [index, term]".into()),
        },
        other => return Err(format!("from: \"position\" is {}", other.kind())),
    };
    Ok(Some(Began {
        group: uint(f, "group").map_err(|e| format!("from: {e}"))?,
        index,
        term,
    }))
}

/// The `groups` of the versions from 4 on: at least one, each with its `group`, its `voters` and
/// its `homes` as version 3 gives them, in the order of their IDs, no group twice and no home in
/// two groups (a home is served by one group, §1.1.2), from version 13 of one lineage; and from
/// version 13 each with its `lineage` and its `from`, which names a listed group of an earlier
/// lineage.
fn groups(j: &Json, version: u64) -> R<Vec<GroupSpec>> {
    let Json::Arr(items) = field(j, "groups")? else {
        return Err("\"groups\" is not an array".into());
    };
    if items.is_empty() {
        return Err("\"groups\" names no group: a run opens one or more".into());
    }
    let mut out: Vec<GroupSpec> = Vec::new();
    for (n, g) in items.iter().enumerate() {
        let at = |e: String| format!("groups[{n}]: {e}");
        let group = uint(g, "group").map_err(at)?;
        if let Some(last) = out.last()
            && last.group >= group
        {
            return Err(at(format!(
                "group {group} after group {}: the groups are listed once each, in the order of \
                 their IDs",
                last.group
            )));
        }
        let voters = uint(g, "voters").map_err(at)?;
        let (lineage, from) = if version >= 13 {
            (uint(g, "lineage").map_err(at)?, began(g).map_err(at)?)
        } else if let Some(name) = ["lineage", "from"].iter().find(|n| g.get(n).is_some()) {
            return Err(at(format!(
                "\"{name}\", which version {version} of the format does not know (version 13)"
            )));
        } else {
            (1, None)
        };
        if lineage == 0 {
            return Err(at("\"lineage\" is 0: a lineage is numbered from 1".into()));
        }
        let homes = homes(g, from.is_some()).map_err(at)?;
        for h in &homes {
            if let Some(other) = out
                .iter()
                .filter(|o| o.lineage == lineage)
                .find(|o| o.homes.iter().any(|x| x.home == h.home))
            {
                return Err(at(format!(
                    "home {} is listed in group {group} and in group {}: a home is served by one \
                     group (§1.1.2)",
                    h.home, other.group
                )));
            }
        }
        out.push(GroupSpec {
            group,
            lineage,
            from,
            voters,
            homes,
        });
    }
    for (n, g) in out.iter().enumerate() {
        if let Some(f) = g.from
            && !out
                .iter()
                .any(|o| o.group == f.group && o.lineage < g.lineage)
        {
            return Err(format!(
                "groups[{n}]: group {} of lineage {} began from group {}, which is no listed group \
                 of an earlier lineage",
                g.group, g.lineage, f.group
            ));
        }
    }
    Ok(out)
}

fn header(j: &Json) -> R<Header> {
    if string(j, "format")? != "tessera-history" {
        return Err("the header's \"format\" is not \"tessera-history\"".into());
    }
    let version = uint(j, "version")?;
    if !(1..=13).contains(&version) {
        return Err(format!(
            "the header's \"version\" is {version}, not one from 1 to 13"
        ));
    }
    let p = field(j, "profile")?;
    // Version 3 gives each home's in `homes`, and those from 4 on each group's in `groups` (from
    // version 5 whatever the run's shape, one home in one group included), and none of them has
    // these; versions 1 and 2 have no `homes`, and only those from 4 on have `groups`.
    if version >= 3 {
        let per = if version >= 4 {
            "of its \"groups\""
        } else {
            "of its \"homes\""
        };
        for name in ["home", "operations", "initial"] {
            if j.get(name).is_some() {
                return Err(format!(
                    "the header's \"{name}\", which version {version} gives for each home {per}"
                ));
            }
        }
        for name in ["oids", "effectIds"] {
            if p.get(name).is_some() {
                return Err(format!(
                    "profile: \"{name}\", which version {version} gives for each home {per}"
                ));
            }
        }
    } else if j.get("homes").is_some() {
        return Err(format!(
            "the header's \"homes\", which version {version} of the format does not know"
        ));
    }
    if version >= 4 {
        for name in ["homes", "voters"] {
            if j.get(name).is_some() {
                return Err(format!(
                    "the header's \"{name}\", which version {version} gives for each of its \
                     \"groups\""
                ));
            }
        }
    } else if j.get("groups").is_some() {
        return Err(format!(
            "the header's \"groups\", which version {version} of the format does not know"
        ));
    }
    let (operations, home, initial, homes, groups) = match version {
        4.. => {
            let groups = groups(j, version)?;
            (String::new(), 0, Initial::Unknown, Vec::new(), groups)
        }
        3 => {
            let homes = homes(j, false)?;
            (String::new(), 0, Initial::Unknown, homes, Vec::new())
        }
        _ => {
            let operations = string(j, "operations")?;
            if operations == "shop-2" && version < 2 {
                return Err(format!(
                    "the operation specification \"shop-2\", which version {version} of the \
                     format does not know (version 2 on)"
                ));
            }
            let initial = initial(&operations, field(j, "initial")?)?;
            (
                operations,
                uint(j, "home")?,
                initial,
                Vec::new(),
                Vec::new(),
            )
        }
    };
    // Version 2's fields of the profile; version 1 has none of them, and they are not read there.
    let v2 = |name: &str, read: &dyn Fn(&Json, &str) -> R<u64>| -> R<Option<u64>> {
        if version >= 2 {
            Ok(Some(read(p, name).map_err(|e| format!("profile: {e}"))?))
        } else {
            Ok(None)
        }
    };
    let first = |name: &str| -> R<Option<(u64, u64)>> {
        if version == 2 {
            Ok(Some(
                first_range(p, name).map_err(|e| format!("profile: {e}"))?,
            ))
        } else {
            Ok(None)
        }
    };
    Ok(Header {
        version,
        operations,
        timeline: uint(j, "timeline")?,
        home,
        initial,
        voters: if version >= 4 { 0 } else { uint(j, "voters")? },
        max_batch: uint(j, "maxBatch")?,
        profile: Profile {
            block_serials: uint(p, "blockSerials")?,
            block_effects: uint(p, "blockEffects")?,
            reserve_serials: uint(p, "reserveSerials")?,
            reserve_effects: uint(p, "reserveEffects")?,
            oids: first("oids")?,
            effect_ids: first("effectIds")?,
            retire_micros: v2("retireMicros", &uint)?,
            inclusion_lag_micros: v2("inclusionLagMicros", &uint)?,
            dispatch: dispatch(p, version).map_err(|e| format!("profile: {e}"))?,
        },
        homes,
        groups,
    })
}

/// Version 9's `dispatch` of the profile, always present: `"none"`, with no `recipient`, or
/// `"nonProduction"` with the `recipient`'s kind. Versions 1 to 8 know neither field.
fn dispatch(p: &Json, version: u64) -> R<Option<Dispatch>> {
    if version < 9 {
        for name in ["dispatch", "recipient"] {
            if p.get(name).is_some() {
                return Err(format!(
                    "\"{name}\", which version {version} of the format does not know (version 9)"
                ));
            }
        }
        return Ok(None);
    }
    Ok(Some(match string(p, "dispatch")?.as_str() {
        "none" => {
            if p.get("recipient").is_some() {
                return Err(
                    "a \"recipient\" where \"dispatch\" is \"none\": no item leaves the outbox"
                        .into(),
                );
            }
            Dispatch::None
        }
        "nonProduction" => Dispatch::NonProduction(match string(p, "recipient")?.as_str() {
            "idempotent" => RecipientKind::Idempotent,
            "nonIdempotent" => RecipientKind::NonIdempotent,
            "seenBeforeCreate" => RecipientKind::SeenBeforeCreate,
            other => {
                return Err(format!(
                    "\"recipient\" is {other:?}, not \"idempotent\", \"nonIdempotent\" or \
                     \"seenBeforeCreate\""
                ));
            }
        }),
        other => {
            return Err(format!(
                "\"dispatch\" is {other:?}, not \"none\" or \"nonProduction\""
            ));
        }
    }))
}

/// A fault in place of an answer, where `answer` names one (the format's 'Events': "`answer` may
/// instead be a fault").
fn fault(answer: &str) -> Option<Fault> {
    match answer {
        "unavailable" => Some(Fault::Unavailable),
        "lost" => Some(Fault::Lost),
        "ambiguous" => Some(Fault::Ambiguous),
        _ => None,
    }
}

/// Version 12: the `finding` of a `reconcile`, which one that resolves carries, whatever its
/// answer, and no other (the format's 'Events').
fn finding(j: &Json, resolution: Resolution, version: u64) -> R<Option<RestsOn>> {
    match (resolution, j.get("finding")) {
        (_, Some(_)) if version < 12 => Err(format!(
            "\"finding\", which version {version} of the format does not know (version 12)"
        )),
        (Resolution::Another, Some(_)) => {
            Err("\"finding\" of a reconcile with \"another\", which \
             carries none (the format, version 12)"
                .into())
        }
        (Resolution::Resolve, _) if version >= 12 => match string(j, "finding")?.as_str() {
            "ordered" => Ok(Some(RestsOn::Ordered)),
            "notOrdered" => Ok(Some(RestsOn::NotOrdered)),
            other => Err(format!(
                "a finding {other:?}, not \"ordered\" or \"notOrdered\""
            )),
        },
        _ => Ok(None),
    }
}

/// Version 9's event `journal` (the format's 'Events'): `op` and its fields, and the `answer`
/// the caller got, one the op may have or a fault (whose other answer fields are absent). A
/// `reconcile` is the test's own, as the operator, and names no home; every other call is a
/// home's leader's. Its `time` is for the reader. Version 11 adds the op `forget`, the test's
/// own too (no home), answered `forgotten` or `unknown`, and `authorize`'s answer `unknown`;
/// versions 9 and 10 know neither. Version 12 adds a resolving `reconcile`'s `finding`.
fn journal(j: &Json, version: u64) -> R<Body> {
    let at = |e: String| format!("journal: {e}");
    let op = string(j, "op").map_err(at)?;
    let said = string(j, "answer").map_err(at)?;
    let wrong = |op: &str| {
        at(format!(
            "an answer {said:?}, which a call {op:?} does not have (the format's 'Events')"
        ))
    };
    let effect = || oid_field(j, "effectId").map_err(at);
    let call = match op.as_str() {
        "register" => JournalCall::Register {
            key: key(j).map_err(at)?,
            effect_ids: match field(j, "effectIds").map_err(at)? {
                Json::Arr(ids) if !ids.is_empty() => ids
                    .iter()
                    .map(|i| match i {
                        Json::Str(s) => oid_of_hex(s),
                        other => Err(format!("\"effectIds\" holds {}", other.kind())),
                    })
                    .collect::<R<_>>()
                    .map_err(at)?,
                _ => {
                    return Err(at(
                        "\"effectIds\" is not an array of the key's effect IDs, one or more".into(),
                    ));
                }
            },
        },
        "authorize" => JournalCall::Authorize {
            effect_id: effect()?,
        },
        "report" => JournalCall::Report {
            effect_id: effect()?,
            attempt: uint(j, "attempt").map_err(at)?,
            outcome: match string(j, "outcome").map_err(at)?.as_str() {
                "created" => Delivered::Created,
                "exists" => Delivered::Exists,
                "rejected" => Delivered::Rejected,
                "unknown" => Delivered::Unknown,
                other => {
                    return Err(at(format!(
                        "an outcome {other:?}, not \"created\", \"exists\", \"rejected\" or \
                         \"unknown\""
                    )));
                }
            },
        },
        "acknowledge" => JournalCall::Acknowledge {
            effect_id: effect()?,
        },
        "lookup" => JournalCall::Lookup {
            effect_id: effect()?,
        },
        "reconcile" => {
            let resolution = match string(j, "resolution").map_err(at)?.as_str() {
                "resolve" => Resolution::Resolve,
                "another" => Resolution::Another,
                other => {
                    return Err(at(format!(
                        "a resolution {other:?}, not \"resolve\" or \"another\""
                    )));
                }
            };
            JournalCall::Reconcile {
                effect_id: effect()?,
                resolution,
                finding: finding(j, resolution, version).map_err(at)?,
            }
        }
        "forget" if version >= 11 => JournalCall::Forget {
            effect_id: effect()?,
        },
        "forget" => {
            return Err(at(format!(
                "a call \"forget\", which version {version} of the format does not know \
                 (version 11)"
            )));
        }
        other => return Err(at(format!("a call of an unknown op {other:?}"))),
    };
    let answer = match (fault(&said), op.as_str(), said.as_str()) {
        (Some(f), _, _) => JournalAnswer::Fault(f),
        (None, "register", "registered") => JournalAnswer::Registered,
        (None, "register", "quarantined") => JournalAnswer::Quarantined,
        (None, "authorize", "authorized") => {
            let n = uint(j, "attempt").map_err(at)?;
            if n == 0 {
                return Err(at("an attempt authorized is numbered from 1".into()));
            }
            JournalAnswer::Authorized(n)
        }
        (None, "authorize" | "acknowledge" | "reconcile", "refused") => JournalAnswer::Refused,
        // Version 11: no registration names the effect (after a `forget` of it).
        (None, "authorize", "unknown") if version >= 11 => JournalAnswer::Unknown,
        (None, "authorize", "unknown") => {
            return Err(at(format!(
                "an answer \"unknown\" to an authorize, which version {version} of the format \
                 does not know (version 11)"
            )));
        }
        (None, "forget", "forgotten") => JournalAnswer::Forgotten,
        (None, "forget", "unknown") => JournalAnswer::Unknown,
        (None, "report" | "reconcile", "resolved") => JournalAnswer::Resolved,
        (None, "report" | "reconcile", "retryable") => JournalAnswer::Retryable,
        (None, "report", "unresolved") => JournalAnswer::Unresolved,
        (None, "report", "stale") => JournalAnswer::Stale,
        (None, "acknowledge", "acknowledged") => JournalAnswer::Acknowledged,
        (None, "lookup", state) => {
            let state = match state {
                "registered" => JournalState::Registered,
                "dispatching" => JournalState::Dispatching,
                "retryable" => JournalState::Retryable,
                "unresolved" => JournalState::Unresolved,
                "resolved" => JournalState::Resolved,
                "acknowledged" => JournalState::Acknowledged,
                "unknown" => JournalState::Unknown,
                _ => return Err(wrong("lookup")),
            };
            let last = match j.get("attempt") {
                None | Some(Json::Null) => None,
                Some(_) => Some(uint(j, "attempt").map_err(at)?),
            };
            JournalAnswer::State(state, last)
        }
        (None, op, _) => return Err(wrong(op)),
    };
    let home = match call {
        JournalCall::Reconcile { .. } | JournalCall::Forget { .. } => None,
        _ => Some(uint(j, "home").map_err(at)?),
    };
    Ok(Body::Journal { home, call, answer })
}

/// Version 9's event `recipient` (the format's 'Events'): `op` `createIfAbsent` or `create`, the
/// effect ID, `order` `[homeId, revision, ordinal]` (§6.4.1 L1637) and the answer, or a fault, or
/// the defect's `crashed`. Which op and answers the profile's recipient allows is the oracle's
/// to judge. From version 12 also the call's `attempt` and `sent` ([`Sending`]), whatever the
/// answer, `sent` no later than the event's `time`; versions 9 to 11 know neither.
fn recipient(j: &Json, version: u64) -> R<Body> {
    let at = |e: String| format!("recipient: {e}");
    let sending = if version >= 12 {
        let (attempt, sent) = (
            uint(j, "attempt").map_err(at)?,
            uint(j, "sent").map_err(at)?,
        );
        let time = uint(j, "time").map_err(at)?;
        if attempt == 0 {
            return Err(at("\"attempt\" is 0: an attempt is numbered from 1".into()));
        }
        if sent > time {
            return Err(at(format!(
                "\"sent\" is {sent}, later than the event's \"time\" {time}: a call is sent \
                 before it is handled (the format, version 12)"
            )));
        }
        Some(Sending { attempt, sent })
    } else {
        for name in ["attempt", "sent"] {
            if j.get(name).is_some() {
                return Err(at(format!(
                    "\"{name}\", which version {version} of the format does not know (version 12)"
                )));
            }
        }
        None
    };
    let create_if_absent = match string(j, "op").map_err(at)?.as_str() {
        "createIfAbsent" => true,
        "create" => false,
        other => {
            return Err(at(format!(
                "an op {other:?}, not \"createIfAbsent\" or \"create\" (§6.4.2)"
            )));
        }
    };
    let order = match field(j, "order").map_err(at)? {
        Json::Arr(items) if items.len() == 3 => {
            let n = |i: usize| match &items[i] {
                Json::Num(n) if *n >= 0 => Ok(*n as u64),
                _ => Err(at("\"order\" holds no unsigned integer".into())),
            };
            (n(0)?, n(1)?, n(2)?)
        }
        _ => {
            return Err(at(
                "\"order\" is not [homeId, revision, ordinal] (§6.4.1 L1637)".into(),
            ));
        }
    };
    let said = string(j, "answer").map_err(at)?;
    let answer = match (fault(&said), said.as_str()) {
        (Some(f), _) => RecipientAnswer::Fault(f),
        (None, "created") => RecipientAnswer::Created,
        (None, "exists") => RecipientAnswer::Exists,
        (None, "rejected") => RecipientAnswer::Rejected,
        (None, "crashed") => RecipientAnswer::Crashed,
        (None, other) => {
            return Err(at(format!(
                "an answer {other:?}, not \"created\", \"exists\", \"rejected\", \"crashed\" or \
                 a fault"
            )));
        }
    };
    Ok(Body::Recipient {
        home: uint(j, "home").map_err(at)?,
        create_if_absent,
        effect_id: oid_field(j, "effectId").map_err(at)?,
        order,
        answer,
        sending,
    })
}

/// Version 6's event `reservation`: `{"home", "what": "oids" | "effectIds", "number", "range":
/// [low, high]}`, a further range the identity authority reserved to the home, its number 2 or
/// more among the home's of that kind (the first is the header's), its serials those of the
/// home's key with `low` ≤ `high` (the format's 'Events'). Its `time` is for the reader. What the
/// numbers and ranges must be of each other and of the header's first ranges, and the log's
/// `rangeReservation` entries of them, is the oracle's to check, which names the event.
/// From version 13 it names the `group` whose home it is.
fn reservation(j: &Json, version: u64) -> R<Body> {
    let at = |e: String| format!("reservation: {e}");
    let group = match (j.get("group"), version >= 13) {
        (_, true) => Some(uint(j, "group").map_err(at)?),
        (None, false) => None,
        (Some(_), false) => {
            return Err(at(format!(
                "\"group\", which version {version} of the format does not know (version 13)"
            )));
        }
    };
    let kind = match string(j, "what").map_err(at)?.as_str() {
        "oids" => RangeKind::Oids,
        "effectIds" => RangeKind::EffectIds,
        other => {
            return Err(at(format!(
                "\"what\" is {other:?}, not \"oids\" or \"effectIds\""
            )));
        }
    };
    let number = uint(j, "number").map_err(at)?;
    if number < 2 {
        return Err(at(format!(
            "\"number\" is {number}: an event reserves a further range, numbered 2 or more (the \
             first is the header's \"oids\" and \"effectIds\")"
        )));
    }
    Ok(Body::Reservation {
        home: uint(j, "home").map_err(at)?,
        kind,
        number,
        range: range(j, "range")
            .map_err(at)?
            .ok_or_else(|| at("\"range\" is not [low, high], low <= high".into()))?,
        group,
    })
}

/// Version 13: the `lineage` whose machine an `invoke` or a `fault` reached, always present; no
/// version before knows it.
fn lineage(j: &Json, what: &str, version: u64) -> R<Option<u64>> {
    match (j.get("lineage"), version >= 13) {
        (_, true) => Ok(Some(uint(j, "lineage")?)),
        (None, false) => Ok(None),
        (Some(_), false) => Err(format!(
            "{what}'s \"lineage\", which version {version} of the format does not know (version 13)"
        )),
    }
}

fn event(j: &Json, version: u64) -> R<(u64, Option<u64>, Body)> {
    let seq = uint(j, "seq")?;
    let kind = string(j, "kind")?;
    // Version 12: a call to the recipient names the time it was sent, which is compared with the
    // times of the events around it; before it, nothing uses `time`.
    let time = match kind.as_str() {
        "journal" | "recipient" if version >= 12 => Some(uint(j, "time")?),
        "entry" => None,
        _ if version >= 12 && j.get("time").is_some() => Some(uint(j, "time")?),
        _ => None,
    };
    let body = match kind.as_str() {
        "invoke" => {
            let op = match string(j, "op")?.as_str() {
                "request" => Op::Request {
                    key: key(j)?,
                    binding: binding(j, version)?,
                },
                "lookup" => Op::Lookup {
                    key: key(j)?,
                    binding: binding(j, version)?,
                },
                "query" => Op::Query(
                    query(field(j, "query")?, version).map_err(|e| format!("query: {e}"))?,
                ),
                "readStale" => Op::ReadStale {
                    query: query(field(j, "query")?, version).map_err(|e| format!("query: {e}"))?,
                    minimum: match field(j, "minimum")? {
                        Json::Null => None,
                        m @ Json::Obj(_) => Some(Position {
                            lineage: uint(m, "lineage").map_err(|e| format!("minimum: {e}"))?,
                            timeline: uint(m, "timeline").map_err(|e| format!("minimum: {e}"))?,
                            revision: uint(m, "revision").map_err(|e| format!("minimum: {e}"))?,
                        }),
                        other => {
                            return Err(format!(
                                "\"minimum\" is {}, not a position or null",
                                other.kind()
                            ));
                        }
                    },
                },
                "close" if version >= 2 => Op::Close {
                    session: uint(j, "session")?,
                    certified: match field(j, "certified")? {
                        Json::Bool(b) => *b,
                        other => {
                            return Err(format!(
                                "\"certified\" is {}, not a boolean",
                                other.kind()
                            ));
                        }
                    },
                },
                "close" => {
                    return Err(format!(
                        "an invocation of op \"close\", which version {version} of the format does not know"
                    ));
                }
                other => return Err(format!("an invocation of an unknown op {other:?}")),
            };
            // Version 3: every invocation names the home its delivery is addressed to.
            let home = match (j.get("home"), version >= 3) {
                (_, true) => Some(uint(j, "home")?),
                (None, false) => None,
                (Some(_), false) => {
                    return Err(format!(
                        "an invocation's \"home\", which version {version} of the format does not \
                         know"
                    ));
                }
            };
            Body::Invoke {
                caller: string(j, "caller")?,
                connection: uint(j, "connection")?,
                attempt: ident(j, "attempt")?,
                op,
                home,
                lineage: lineage(j, "an invocation", version)?,
            }
        }
        "reply" => Body::Reply {
            connection: uint(j, "connection")?,
            attempt: ident(j, "attempt")?,
            response: response(field(j, "response")?, version)
                .map_err(|e| format!("response: {e}"))?,
            beside: beside(field(j, "response")?, version).map_err(|e| format!("response: {e}"))?,
        },
        "dropped" => Body::Dropped {
            connection: uint(j, "connection")?,
            attempt: ident(j, "attempt")?,
        },
        "fault" => {
            // A fault of the authority or of the test's own reaches no lineage's machine: `null`.
            if version < 13 || j.get("lineage") != Some(&Json::Null) {
                lineage(j, "a fault", version)?;
            }
            Body::Fault
        }
        "lineage" if version >= 13 => step(j)?,
        "lineage" => {
            return Err(format!(
                "an event of kind \"lineage\", which version {version} of the format does not know \
                 (version 13)"
            ));
        }
        "reservation" if version >= 6 => reservation(j, version)?,
        "reservation" => {
            return Err(format!(
                "an event of kind \"reservation\", which version {version} of the format does not \
                 know (version 6)"
            ));
        }
        "journal" if version >= 9 => journal(j, version)?,
        "recipient" if version >= 9 => recipient(j, version)?,
        kind @ ("journal" | "recipient") => {
            return Err(format!(
                "an event of kind {kind:?}, which version {version} of the format does not know \
                 (version 9)"
            ));
        }
        "entry" => {
            let kind = string(j, "type")?;
            // From version 4: every entry names the group whose log holds it.
            let group = match (j.get("group"), version >= 4) {
                (_, true) => Some(uint(j, "group")?),
                (None, false) => None,
                (Some(_), false) => {
                    return Err(format!(
                        "an entry's \"group\", which version {version} of the format does not \
                         know"
                    ));
                }
            };
            Body::Entry(Entry {
                index: uint(j, "index")?,
                term: uint(j, "term")?,
                group,
                home: uint(j, "home")?,
                revision: uint(j, "revision")?,
                record: record(&kind, field(j, "record")?, version)
                    .map_err(|e| format!("{kind}: {e}"))?,
            })
        }
        other => return Err(format!("an event of an unknown kind {other:?}")),
    };
    Ok((seq, time, body))
}

impl History {
    /// Reads a history from its JSON Lines. Blank lines are skipped; any other line that is not
    /// the format's is an error naming it.
    pub fn parse(text: &str) -> Result<History, HistoryError> {
        let mut header_line = None;
        let mut events = Vec::new();
        for (i, raw) in text.lines().enumerate() {
            let line = i + 1;
            if raw.trim().is_empty() {
                continue;
            }
            let err = |message: String| HistoryError { line, message };
            let j = Json::parse(raw).map_err(|e| err(e.to_string()))?;
            if !matches!(j, Json::Obj(_)) {
                return Err(err(format!("a line holds {}, not an object", j.kind())));
            }
            match &header_line {
                None => header_line = Some(header(&j).map_err(err)?),
                Some(h) => {
                    let (seq, time, body) = event(&j, h.version).map_err(err)?;
                    let expected = events.len() as u64 + 1;
                    if seq != expected {
                        return Err(err(format!("\"seq\" is {seq}, expected {expected}")));
                    }
                    events.push(Event {
                        seq,
                        time,
                        line,
                        body,
                    });
                }
            }
        }
        Ok(History {
            header: header_line.ok_or(HistoryError {
                line: 1,
                message: "no header".into(),
            })?,
            events,
        })
    }
}
