//! The executable model of TESSERA §7.8's staging progress (L2785–L2806) and of the deliberate
//! faults of §7.8 that concern staging (L2816 on), on `stateright` (slice tessera-staging-model;
//! TM5, the branch's decision T27), beside the 0a model `tessera_model.rs`. Written from the
//! specification alone, never from the implementation.
//!
//! # What is modelled
//!
//! One staging home A, whose leader admits the attempts of a few keys through a bounded attempt
//! queue, a number of staging places and the slot of serialized admission (§1.2 rules 1, 3 and 8;
//! §2.5's three claims), and two supplier homes B and C, each with a leader replica and, where a
//! configuration says so, a follower that lags it. An object is deeply immutable or mutable, has
//! an encoded size and references, and is of A, B or C, or of a range that the identity authority
//! has reserved to no home; it is published from the start or during the run. A binding declares
//! objects for reading or for testing (§1.2 rule 2). Staging is a set of events apart from
//! evaluation (L2785): a delivery (a caller's retry, or a second delivery while one is out); a
//! place given in the order of the queue, or the attempt shed early (rule 8); the start of
//! staging; each fetch's reply from one replica, verified at once — a closure bundle of the root
//! and its members of the same home in breadth-first order up to the byte limit, or one member to
//! a reply where the home signs each separately, a report of the root's size, or a statement that
//! nothing is published (rule 5); the staging deadline (rule 6); an observation of publication,
//! requested by A, evaluated at the object's home and answered (§2.3); a lookup at the identity
//! authority; probes, sent, answered, failed and aged past one deadline (rule 8); the evaluation
//! in the slot, after step 3's check; the entry's resolution. Around them: A's other transitions
//! (a field set, an object of A published, the free range reserved to A), a session's closure, a
//! change of A's leader, a rise of the floor, a publication at B or C, the authority's reservation
//! of the free range to B, a cache entry's eviction, a silent home's recovery, and another
//! machine's report that a home is unreachable. Callers retry until their key is decided.
//!
//! # What is checked
//!
//! In every reachable state (`stateright`'s breadth-first search), each a property of its own:
//!
//! - **(E)** no evaluation of an attempt whose declared dependencies are not all staged, as A's
//!   state at the serialization point reaches them (L2788; §1.2 rule 3, step 3);
//! - **(F)** no fetch of an object that the binding neither declares nor reaches by a declared
//!   closure (L2788; §1.2 rule 3: "staging takes what the binding declares and nothing else");
//! - **(X)** `LimitExceeded(stagedBytes)` only for a binding whose declared dependencies do not
//!   fit, and only on a report that the bound cannot hold what they cover, and at evaluation a
//!   count toward the bound that is the binding's, whatever the order of the replies and the
//!   content of the cache (L2790; §1.2 rule 6);
//! - **(R)** recorded or refused (L2800; §1.4): no reason that the binding, the home's state and
//!   facts that never change determine is ever a refusal;
//! - **(O)** every evaluated outcome is the binding's on A's state at its position, the home's own
//!   state first, and on the facts its attempt staged (§1.4; §1.2 rules 5 and 7; L2789, L2798);
//! - **(P)** a rejection `NotYetPublished` rests on a fact that is true at its stated position and
//!   no older than its attempt: nothing was published under the OID, at any home, when the
//!   delivery that began the attempt was sent, and the turn's own home holds no object under it
//!   (§1.2 rule 5; L2798, L2836);
//! - **(V)** no evaluation uses evidence under a credential that the floor refuses (L2791);
//! - **(T)** no attempt holds a place, fetching, past its staging deadline (L2794, L2795);
//! - **(L)** places are given in queue order, never more than the profile's, and an attempt that
//!   waits for a place holds nothing staged (L2792, L2796);
//! - **(S)** the slot goes to the ready attempt with the earliest position, and is never left idle
//!   while an attempt is ready (L2793);
//! - **(K)** one attempt of a key in progress at a time (L2802);
//! - **(1)** an attempt is evaluated at most once and never staged after it, and a key completes
//!   at most once (L2787, L2802; §2.5 claim 3);
//! - **(C)** step 3 refuses a key for a grown closure at most once for each object of A in its
//!   declared closure that a committed transition published (L2787; §2.5 claim 3);
//! - **(H)** an attempt is shed early exactly when rule 8's conditions hold: the leader's own
//!   probe, in its current term, failed no longer than one staging deadline ago, and the cache
//!   cannot stage what it declares there (L2795);
//! - **(W)** a fetch made after an answer that showed an OID published names the answer's
//!   revision, so no lagging replica sends the attempt back to wait (§1.2 rule 5);
//! - **(Z)** a key whose session closed first never runs (L2799);
//! - **(N)** where a configuration names a key whose suppliers all answer within the deadline, no
//!   attempt of it ends `UnstagedDependency` (L2794: "the key must commit in one attempt").
//!
//! And **progress** (§2.5 row 1, L2787, L2805), over the reachable graph that the same model
//! enumerates: for each key, in every strongly connected component of the graph restricted to the
//! states in which the key is owed a decision, some fair action enabled throughout is never taken
//! inside, so no weakly fair behaviour keeps the key owed for ever (exact under weak fairness: an
//! action enabled throughout a component and never taken inside it is so in every part of it too).
//! The same check, with "owed a place" for "owed a decision", shows that rises of the floor
//! without end among other keys keep no waiting attempt from a staging place (L2791). A key is
//! owed a decision while its
//! session is closed at A (it is then owed the status that stands), or while every dependency of
//! row 1 holds for it: each supplier home of what its binding covers answers fetches within the
//! deadline (L2806: never assumed of a home that a case makes late or silent), each home that must
//! observe a publication can make entries, and the identity authority answers where an OID lies in
//! no reserved range. A key whose binding does not fit is owed a refusal with
//! `LimitExceeded(stagedBytes)`, which decides it for row 1 while deletion is disabled.
//!
//! # Fairness and dependencies, published (§7.8, L2777–L2781, L2806)
//!
//! **Fairness.** These are weakly fair: a caller's retry of an undecided key with nothing
//! outstanding; every step of A's leader (a place given or an attempt shed, the evaluation, the
//! entry's resolution, a new leader's first entry); the reply to a fetch from each replica that can
//! answer it; the staging deadline of a pass that holds a place (the leader's timer stays within
//! its rate bound); a requested observation's evaluation at its home and its answer, where that
//! home can make entries; a lookup's answer, where the authority can be reached; a probe's answer
//! or failure and its ageing past one deadline. Not assumed, and bounded in number by each
//! configuration, so that leadership and resources are stable after the last of them (the point
//! that L2777 asks to publish): a second delivery while one is out, A's other transitions, a
//! session's closure, a change of A's leader, a rise of the floor, a publication at B or C, a
//! reservation, an eviction, a recovery, another machine's report. One case lets rises of the floor
//! recur without end, neither fair nor bounded, and asserts no decision there. A reply that a late
//! home sends races its attempt's deadline, both fair, so the model assumes no reply within the
//! deadline (L2806); a reply of a timely home comes before it, which is the dependency of row 1 and
//! is stated per home (`Speed`), never as a premise that a key is admitted (L2777). The staging
//! deadline and the retry delays are the profile's (§1.3); the model has no clock: a deadline is an
//! event that a pass cannot outlast, and a retry an event that can come at any time.
//!
//! **Dependencies, as assumptions.** The identity authority never issues an ID twice and never
//! withdraws, moves or gives out again a reservation (the free range is reserved at most once, to
//! A or to B); the directory names one group for each home; a voter's storage keeps what it
//! acknowledged (A's log is a single committed log; at a change of leader an unresolved entry is
//! either kept, as by a majority that held it, or excluded); the timer stays within its rate bound
//! (a deadline is an event, a probe ages after one deadline); every message and statement is
//! attributed to its true sender and role (machine trust, §6.5): a reply verifies under the floor
//! that holds when it arrives, a floor's rise refuses every credential that verified before it,
//! and only the identity authority answers a lookup. A replica answers from its applied state, and
//! a lagging follower's state can be behind its home's leader. The journal plays no part.
//!
//! # Not modelled
//!
//! Queries with declared dependencies and the joined query after a publication (L2803, L2804), and
//! home batches (`maxBatch > 1`; L2787's batches and §7.2 L2228), are out of this model's scope.
//! Also left out: Raft itself, readiness's inherited proposals and the gap between commit and
//! application (the 0a model has them); retirement, sessions' compaction and `SessionRetired`
//! (the 0a model's); allocation, spent OIDs and `ObjectGone`; deletion, `ProtectedInputsOnly` and
//! protections; forks, timelines, lineages and version references (rule 4 has one lineage and one
//! timeline to check); the fetch window, the evidence bound and signed statements; the bound `k`
//! of OIDs in a request for observations and the rounds of §2.3, the "within two entries" of an
//! observation and the load of L2797 (of which the model checks that no place is held past a
//! deadline for an observation (T), that a request names only attempts whose staging had begun
//! (`AnswerServesLater`), that an attempt awaits a home only once no fetch of it is outstanding,
//! and the revision that a fetch after a published answer names (W)); the session record and
//! `SessionUnverified`;
//! status lookups by callers (a delivery's group of lookups appears only for a recorded key or a
//! closed session); `OutcomeUnknown` under a session fence; lost replies. The wait for a place is
//! checked in its order (L), which rule 8's bound in staging deadlines is derived from, and not in
//! time.
//!
//! # Deliberate faults
//!
//! Each [`Fault`] is a switch; `every_staging_fault_is_found` finds a counterexample with each,
//! naming the property it breaks, and `the_progress_faults_are_found` the faults that break
//! progress alone or first (L2841–L2851, L2863–L2867, L2836, and further faults of L2877–L2918
//! that one staging home shows); `the_dependency_variants_show_what_falls` runs the variants of
//! L2777 in which a dependency's assumption fails (a reservation given out again, a timer that
//! stops) and shows the guarantee that falls with each.

use std::collections::hash_map::DefaultHasher;
use std::collections::{HashMap, HashSet, VecDeque};
use std::hash::{Hash, Hasher};

use stateright::{Checker, HasDiscoveries, Model, Property};

/// The most objects a configuration names (objects are bits of a `u8`).
const NOBJ: usize = 6;
/// The profile's fact charge (§1.2 rule 5), in the model's units of encoded size.
const FACT: u8 = 1;

const fn bit(o: u8) -> u8 {
    1 << o
}

/// A supplier home's index in the per-home arrays.
fn sup(h: Home) -> Option<usize> {
    match h {
        Home::B => Some(1),
        Home::C => Some(2),
        Home::A | Home::Nowhere => None,
    }
}

const PE: u32 = 1;
const PF: u32 = 1 << 1;
const PX: u32 = 1 << 2;
const PR: u32 = 1 << 3;
const PO: u32 = 1 << 4;
const PP: u32 = 1 << 5;
const PV: u32 = 1 << 6;
const PT: u32 = 1 << 7;
const PL: u32 = 1 << 8;
const PS: u32 = 1 << 9;
const PK: u32 = 1 << 10;
const P1: u32 = 1 << 11;
const PC: u32 = 1 << 12;
const PH: u32 = 1 << 13;
const PW: u32 = 1 << 14;
const PZ: u32 = 1 << 15;
const PN: u32 = 1 << 16;

const E_: &str = "(E) no evaluation before staging ends";
const F_: &str = "(F) no fetch of an object the binding does not declare";
const X_: &str = "(X) fit and its count are the binding's";
const R_: &str = "(R) recorded or refused, on the line of §1.4";
const O_: &str = "(O) outcomes are the binding's on the home's state";
const P_: &str = "(P) a fact that nothing is published is true and fresh";
const V_: &str = "(V) no evidence used under a credential the floor refuses";
const T_: &str = "(T) no place held fetching past the staging deadline";
const L_: &str = "(L) places in queue order, within the profile's number";
const S_: &str = "(S) the slot to the earliest ready attempt";
const K_: &str = "(K) one attempt of a key at a time";
const ONE_: &str = "(1) one evaluation for an attempt, one completion for a key";
const C_: &str = "(C) grown closures within claim 3's bound";
const H_: &str = "(H) early shedding exactly on the leader's own recent failed probe";
const W_: &str = "(W) a fetch after a published answer names its revision";
const Z_: &str = "(Z) a key whose session closed first never runs";
const N_: &str = "(N) with every reply inside the deadline, one attempt";

/// A home: the staging home A, the supplier homes B and C, or none (an OID of a range that the
/// identity authority has reserved to no home, §1.2 rule 5).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
enum Home {
    A,
    B,
    C,
    Nowhere,
}

/// How a supplier home answers fetches and probes (§2.5 row 1's dependency, stated per home).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Speed {
    /// Every reply within the staging deadline.
    Timely,
    /// Replies that may come after the deadline; probes answered at once (L2243, L2795).
    Late,
    /// Nothing answered, probes included (L2795: "a supplier that never answers").
    Silent,
}

/// Whether a supplier home makes entries: observations of publication (§2.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Entries {
    /// An observation answered within the staging deadline.
    Timely,
    /// Answered, possibly after the deadline (L2287).
    Slow,
    /// The home cannot make an entry (its row 1 is missing, §2.5).
    Never,
}

/// A declaration's kind (§1.2 rule 2).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Kind {
    Read,
    Test,
}

/// What a key's turn does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Op {
    /// Sends to every object it declares for reading, tests every object it declares for testing.
    Use,
    /// Reads the object that A's field names (§1.2 rule 7, 'Local state can still choose').
    ReadField,
    /// Stores a reference to the object, which is no dependency (§1.2 rule 2).
    Store(u8),
    /// Declares nothing and reads nothing: a ready attempt.
    Noop,
}

/// One of A's other transitions.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum BgOp {
    /// Sets the field that `Op::ReadField` reads.
    SetField(u8),
    /// Publishes an object of A (or of the free range, once A holds it).
    PublishLocal(u8),
    /// The identity authority reserves the free range to A, and A's state comes to hold it.
    RangeToA,
}

/// A deliberate fault of §7.8 (L2816 on), each a switch.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Fault {
    /// L2841: staging asserted to complete for every fitting closure whatever time its replies
    /// take: the model takes a late home for a dependency that holds (an assertion's fault).
    OwedWhenLate,
    /// L2842, L2882: staging kept past its deadline so that a fitting closure can finish (and a
    /// place kept by an attempt whose supplier never answers).
    KeepPastDeadline,
    /// L2843: `LimitExceeded(stagedBytes)` for a fitting binding whose replies were slow.
    SlowIsTooBig,
    /// L2844: fit decided by the order of the fetches: a member reached twice counts twice.
    CountTwice,
    /// L2845: a turn evaluated once its declared roots are staged, before their closures are.
    EvaluateEarly,
    /// L2845: staged again after an evaluation (the re-entry of v1.2).
    ReEnter,
    /// L2847: an object fetched because the turn reaches it (the field's), not as declared.
    FetchReached,
    /// L2848: an undeclared read answered with a refusal that is not recorded.
    RefuseUndeclared,
    /// L2849: a read declaration required for a reference that a turn only stores.
    StoreNeedsRead,
    /// L2849: a test declaration that stages the object's closure.
    TestStagesClosure,
    /// L2850: a count toward the bound that differs with the cache: a cached member counts nothing.
    CacheFree,
    /// L2851: what an attempt was answered kept for the key's next attempt.
    KeepAcrossAttempts,
    /// L2863: a staging place given out of the order of the attempt queue.
    PlaceOutOfOrder,
    /// L2864: the slot given strictly in queue order.
    SlotInQueueOrder,
    /// L2865: the slot given to a ready attempt ahead of a ready one with an earlier position.
    SlotToLater,
    /// L2866: an attempt refused, and not made to wait, when every staging place is taken.
    RefuseWhenFull,
    /// L2867: two attempts of one key staged and evaluated at once.
    NoCoalesce,
    /// L2836, L2909: an answer of publication that serves an attempt which began staging after
    /// its request was sent (an attempt answered from an observation evaluated before it was
    /// received).
    AnswerServesLater,
    /// L2877: a rejection that §1.4 requires reported as a refusal (`NotYetPublished`).
    RefuseNotPublished,
    /// L2885: a place given up at the staging deadline by an attempt whose staging completed.
    DeadlineEndsReady,
    /// L2886: early shedding with no bound on the age of its evidence.
    NoShedBound,
    /// L2887: early shedding on evidence that another machine reports.
    ShedOnOthers,
    /// L2887: early shedding on a failed probe that the leader carried from an earlier term.
    ProbesAcrossTerms,
    /// L2888: a leader that does not shed when the conditions of rule 8 hold.
    NoShed,
    /// L2893: a fetch after an answer that showed an OID published, answered by any supplier.
    RefetchAny,
    /// L2905: an attempt that holds its staging place past its deadline while it awaits
    /// publication.
    HoldWhileAwaiting,
    /// L2907: an attempt kept in progress after its session closes, while it awaits publication.
    KeepAfterClose,
    /// L2908: an attempt that keeps its queue position while it awaits publication, against a
    /// delivery that finds the queue full.
    ParkedKeepsPosition,
    /// L2911: a decision for an OID that no home holds on a cache of ranges made before the
    /// attempt began.
    RangeCacheDecides,
    /// L2912: a decision for an OID that no home holds on the lookup's answer after the turn's own
    /// home has come to hold its range.
    LookupOverOwnState,
    /// L2915: an answer kept after the floor refuses its credential.
    KeepRefusedAnswer,
    /// L2918: early shedding on a staging that ended at its deadline.
    ShedOnDeadline,
    /// §1.2 rule 5, 'Nothing else serves' (§7.2 L2253): a supplier's statement that nothing is
    /// published, from its applied state, taken as the fact.
    SupplierDecides,
    /// L2799: a request that runs though its session closed first: an attempt that holds a place
    /// kept in progress past the close, and evaluated as if the session were open.
    RunAfterClose,
    /// L2787, claim 3: step 3 that counts as grown a closure reached through an object of A that is
    /// not published, so a key is refused at the slot beyond claim 3's bound.
    GrowsUnpublished,
    /// L2794: a deadline that passes while a reply that comes within it is outstanding, so a key
    /// whose replies all come in time needs a second attempt.
    DeadlineBeforeReplies,
    // The variants in which a dependency's assumption fails (§7.8, L2777: "one variant in which
    // the assumption fails, to show which guarantee falls with it"); no fault of the home.
    /// The identity authority gives out again the range of an abandoned incarnation, which had
    /// published an object under the OID that callers saw: the decision of an OID that no home
    /// holds falls with it (L2777, §1.2 rule 5).
    ReservationGivenAgain,
    /// The leader's timer stops: no staging deadline passes, and a silent supplier's attempt
    /// keeps its place; row 1 falls for every key behind it (L2777, rule 6).
    TimerStops,
}

#[derive(Clone, Debug)]
struct Obj {
    home: Home,
    immutable: bool,
    size: u8,
    refs: Vec<u8>,
    published: bool,
    /// Its home's replies for it may come after the deadline, though the home answers probes and
    /// other fetches in time (L2243: "slow on one large closure").
    slow: bool,
}

fn obj(home: Home, size: u8, refs: &[u8]) -> Obj {
    Obj {
        home,
        immutable: true,
        size,
        refs: refs.to_vec(),
        published: true,
        slow: false,
    }
}

impl Obj {
    fn mutable(mut self) -> Obj {
        self.immutable = false;
        self
    }

    fn unpublished(mut self) -> Obj {
        self.published = false;
        self
    }

    fn slow(mut self) -> Obj {
        self.slow = true;
        self
    }
}

#[derive(Clone, Debug)]
struct KeyCfg {
    session: u8,
    op: Op,
    decls: Vec<(u8, Kind)>,
}

fn key(session: u8, op: Op, decls: &[(u8, Kind)]) -> KeyCfg {
    KeyCfg {
        session,
        op,
        decls: decls.to_vec(),
    }
}

fn read(o: u8) -> (u8, Kind) {
    (o, Kind::Read)
}

fn test(o: u8) -> (u8, Kind) {
    (o, Kind::Test)
}

#[derive(Clone, Debug)]
struct Config {
    objs: Vec<Obj>,
    keys: Vec<KeyCfg>,
    /// The profile's staging places (§1.2 rule 8).
    places: u8,
    /// The attempt queue's positions (§2.5's service envelope).
    queue: u8,
    /// The staged-byte bound (§1.2 rule 6).
    bound: u8,
    /// Per home, indexed by `Home as usize` (A's entry unused).
    speed: [Speed; 3],
    entries: [Entries; 3],
    /// Whether the identity authority answers lookups, and how soon.
    authority: Entries,
    /// Whether a home sends closure bundles (else one member to a reply, L2217).
    bundles: [bool; 3],
    /// Whether a home has a follower that answers fetches and lags its leader.
    lagging: [bool; 3],
    /// Whether the leader probes (rule 8); without probes nothing is shed early.
    probes: bool,
    cache: bool,
    evicts: bool,
    /// Objects of B or C (or of the free range, once reserved to B) published during the run.
    late_publish: u8,
    /// Whether the authority may reserve the free range to B.
    reserve_b: bool,
    bg: Vec<BgOp>,
    field: u8,
    /// Sessions that may be closed at A.
    closes: u8,
    elections: u8,
    rises: u8,
    /// Rises of the floor without end (unfair, never assumed to stop).
    rises_forever: bool,
    dups: u8,
    /// Silent homes that may recover.
    recovers: u8,
    rumors: bool,
    /// Keys that must commit in one attempt (property N).
    one_attempt: u8,
    fault: Option<Fault>,
}

impl Config {
    fn new(objs: Vec<Obj>, keys: Vec<KeyCfg>) -> Config {
        Config {
            objs,
            keys,
            places: 1,
            queue: 3,
            bound: 6,
            speed: [Speed::Timely; 3],
            entries: [Entries::Timely; 3],
            authority: Entries::Timely,
            bundles: [true; 3],
            lagging: [false; 3],
            probes: false,
            cache: false,
            evicts: false,
            late_publish: 0,
            reserve_b: false,
            bg: Vec::new(),
            field: 0,
            closes: 0,
            elections: 0,
            rises: 0,
            rises_forever: false,
            dups: 0,
            recovers: 0,
            rumors: false,
            one_attempt: 0,
            fault: None,
        }
    }
}

/// Why a turn is recorded as rejected (§1.4).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Why {
    /// Naming the home at whose position nothing was published (§1.2 rule 5).
    NotYetPublished(Home),
    CrossHome,
    Undeclared,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Out {
    Committed,
    Rejected(Why, u8),
}

/// A non-authoritative refusal of one attempt (§1.4: `NotAdmitted`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Refusal {
    Unstaged,
    StagedBytes,
    QueueFull,
    /// Only under a fault: a reason that must be recorded, refused (L2848, L2877).
    Undeclared,
    NotYetPublished,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Resp {
    Recorded,
    ClosedSession,
    Unrecorded,
    OutcomeUnknown,
    NotAdmitted(Refusal),
}

impl Resp {
    /// Whether the caller stops retrying: a recorded outcome, the status `ClosedSession`, or a
    /// refusal for size, which is final while deletion is disabled (§1.2 rule 6).
    fn decisive(self) -> bool {
        matches!(
            self,
            Resp::Recorded | Resp::ClosedSession | Resp::NotAdmitted(Refusal::StagedBytes)
        )
    }
}

/// What a pass of an attempt holds of one object.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum St {
    None,
    /// Of A: read from A's applied state, nothing staged (§1.2 rule 5).
    Local,
    /// A fetch outstanding, naming a least revision; `late` where it was made after an answer of
    /// an observation or of a lookup that arrived in this pass.
    Fetch {
        min: u8,
        late: bool,
    },
    Staged,
    /// The size and flag of an object declared for testing.
    TestFact,
    Mutable,
    /// A supplier stated that nothing is published: the attempt is to await an observation.
    Unpub,
    /// Awaiting a lookup at the identity authority.
    Lookup,
    /// Staged as a fact from an answer (not published at a revision, or in no range).
    Answered,
}

/// An answer that an attempt keeps across its passes (§1.2 rule 5). `stale` where a rise of the
/// floor has since refused the credential it verified under: kept so only under a fault. The
/// floor itself is not kept: every rise refuses all that verified before it, so whether evidence
/// verified before the last rise is all a step needs, and rises can recur without end.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Ans {
    None,
    Pub { r: u8, stale: bool },
    NotPub { r: u8, stale: bool },
    NoRange { stale: bool },
}

impl Ans {
    fn refused(self) -> bool {
        matches!(
            self,
            Ans::Pub { stale: true, .. }
                | Ans::NotPub { stale: true, .. }
                | Ans::NoRange { stale: true }
        )
    }

    fn refuse(self) -> Ans {
        match self {
            Ans::None => Ans::None,
            Ans::Pub { r, .. } => Ans::Pub { r, stale: true },
            Ans::NotPub { r, .. } => Ans::NotPub { r, stale: true },
            Ans::NoRange { .. } => Ans::NoRange { stale: true },
        }
    }

    fn fact(self) -> bool {
        matches!(self, Ans::NotPub { .. } | Ans::NoRange { .. })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Stage {
    /// Queued, waiting for a place (or back from awaiting publication).
    WaitPlace,
    /// Holding a place, staging.
    Fetching,
    /// Ready for the slot: declares nothing, or staged; holds its place if it has one.
    Ready,
    /// Awaiting publication or a lookup, holding no place, keeping its position (rule 5).
    Parked,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum GroupKind {
    /// The key's attempt in progress (§6.2).
    Attempt,
    /// The key's group of lookups: answered by an observation of the request table.
    Lookups,
}

/// A queue position: an attempt in progress with the deliveries joined to it, or a group of
/// lookups (§6.2).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct Att {
    key: u8,
    kind: GroupKind,
    members: u8,
    stage: Stage,
    holds: bool,
    st: [St; NOBJ],
    ans: [Ans; NOBJ],
    /// OIDs of the free range that a lookup of this attempt, or the cache of ranges, named of B.
    mapped: u8,
    counted: u8,
    /// The objects published anywhere when the delivery that began the attempt was sent: what
    /// its caller may have seen (real time, §0.1).
    seen: u8,
    evals: u8,
    /// A pass kept past its deadline (only under a fault).
    dl: bool,
    /// The pass obtained a report that the bound cannot hold what it covers.
    reported: bool,
}

impl Att {
    fn new(key: u8, kind: GroupKind, stage: Stage, seen: u8) -> Att {
        Att {
            key,
            kind,
            members: 1,
            stage,
            holds: false,
            st: [St::None; NOBJ],
            ans: [Ans::None; NOBJ],
            mapped: 0,
            counted: 0,
            seen,
            evals: 0,
            dl: false,
            reported: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Rec {
    NoOp,
    Completion { key: u8, out: Out },
    Status { key: u8 },
    Bg(u8),
    Close(u8),
}

/// The one unresolved state-dependent entry of A (§1.2 serialized admission).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct Pending {
    rec: Rec,
    key: Option<u8>,
    members: u8,
    /// Deliveries received after the entry's evaluation (§6.2).
    late: u8,
}

/// The leader's last probe of a home (rule 8).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
struct Probe {
    out: bool,
    /// The last probe that ended: answered (`true`) or failed.
    last: Option<bool>,
    /// It ended no longer than one staging deadline ago.
    fresh: bool,
    /// Carried from an earlier leader's term (only under a fault).
    inherited: bool,
}

/// A request for observations of publication (§2.3): the pairs (key, OID) it names, and the
/// revision at which the home evaluated it.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct Req {
    pairs: Vec<(u8, u8)>,
    at: Option<u8>,
}

/// A cached range record (§1.1.2): a home, or an earlier lookup's answer that the OID lay in no
/// range.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum RCache {
    NoRange,
    Home(Home),
}

/// A's leader's memory, lost with its leadership (§1.2 rule 8).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct Leader {
    ready: bool,
    queue: Vec<Att>,
    pending: Option<Pending>,
    probes: [Probe; 3],
    reqs: [Option<Req>; 3],
    lookup: Option<Vec<(u8, u8)>>,
    cache: u8,
    rcache: Option<RCache>,
    rumor: [bool; 3],
    /// Homes whose staging ended at a deadline (kept only under `ShedOnDeadline`).
    dl_ev: [bool; 3],
    /// Answers kept for a key's next attempt (only under `KeepAcrossAttempts`).
    kept: Vec<Option<[Ans; NOBJ]>>,
}

impl Leader {
    fn new(keys: usize, ready: bool) -> Leader {
        Leader {
            ready,
            queue: Vec::new(),
            pending: None,
            probes: [Probe::default(); 3],
            reqs: [None, None, None],
            lookup: None,
            cache: 0,
            rcache: None,
            rumor: [false; 3],
            dl_ev: [false; 3],
            kept: vec![None; keys],
        }
    }
}

/// A's applied state.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct Ast {
    field: u8,
    /// Objects of A, and of the free range once A holds it, published at A.
    published: u8,
    /// A's state holds the free range.
    range: bool,
    completed: Vec<Option<Out>>,
    closed: u8,
}

/// The supplier homes and the identity authority.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct World {
    /// Objects published at B or C.
    published: u8,
    /// The revision of its home at which each was published.
    pub_rev: [u8; NOBJ],
    /// Each home's committed revision (publications), and its follower's applied revision.
    rev: [u8; 3],
    lag: [u8; 3],
    /// The authority has reserved the free range to B.
    range_b: bool,
    speed: [Speed; 3],
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct Caller {
    out: u8,
    decided: bool,
    dups: u8,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct State {
    ast: Ast,
    world: World,
    ld: Leader,
    callers: Vec<Caller>,
    bg_done: u8,
    closes_done: u8,
    elections: u8,
    rises: u8,
    /// Grown-closure refusals of each key (claim 3).
    grown: Vec<u8>,
    /// Objects that a committed transition of A published.
    lpub: u8,
    broke: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Action {
    Retry(u8),
    Dup(u8),
    Grant,
    Evaluate,
    Commit,
    NoOp,
    Reply { key: u8, oid: u8, lagger: bool },
    Deadline(u8),
    Observe(u8),
    Answer(u8),
    Lookup,
    ProbeOk(u8),
    ProbeFail(u8),
    ProbeAge(u8),
    Bg(u8),
    Close(u8),
    Elect(bool),
    Rise,
    Publish(u8),
    ReserveB,
    Evict(u8),
    Recover(u8),
    Rumor(u8),
}

impl Action {
    /// Whether weak fairness covers the action (the published assumption above).
    fn fair(&self) -> bool {
        match self {
            Action::Retry(_)
            | Action::Grant
            | Action::Evaluate
            | Action::Commit
            | Action::NoOp
            | Action::Reply { .. }
            | Action::Deadline(_)
            | Action::Observe(_)
            | Action::Answer(_)
            | Action::Lookup
            | Action::ProbeOk(_)
            | Action::ProbeFail(_)
            | Action::ProbeAge(_) => true,
            Action::Dup(_)
            | Action::Bg(_)
            | Action::Close(_)
            | Action::Elect(_)
            | Action::Rise
            | Action::Publish(_)
            | Action::ReserveB
            | Action::Evict(_)
            | Action::Recover(_)
            | Action::Rumor(_) => false,
        }
    }
}

/// A staging step's result: `Err` where the binding's declared dependencies are established not
/// to fit (§1.2 rule 6).
type Staged = Result<(), Refusal>;

struct Staging {
    cfg: Config,
}

impl Staging {
    fn fault(&self, f: Fault) -> bool {
        self.cfg.fault == Some(f)
    }

    fn ob(&self, o: u8) -> &Obj {
        &self.cfg.objs[usize::from(o)]
    }

    fn kc(&self, key: u8) -> &KeyCfg {
        &self.cfg.keys[usize::from(key)]
    }

    fn nobj(&self) -> u8 {
        self.cfg.objs.len() as u8
    }

    // ----- the world as it stands -------------------------------------------------------------

    /// The home of an OID as A's state and the authority's records stand (§1.1.2).
    fn home(&self, s: &State, o: u8) -> Home {
        match self.ob(o).home {
            Home::Nowhere if s.ast.range => Home::A,
            Home::Nowhere if s.world.range_b => Home::B,
            h => h,
        }
    }

    /// The home that an attempt's staging takes for an OID: A's state, then what a lookup of the
    /// attempt answered, then the leader's cache of range records (§1.2 rule 5).
    fn resolve(&self, s: &State, a: &Att, o: u8) -> Home {
        match self.ob(o).home {
            Home::Nowhere => {
                if s.ast.range {
                    return Home::A;
                }
                if a.mapped & bit(o) != 0 {
                    return Home::B;
                }
                if let Some(RCache::Home(h)) = s.ld.rcache {
                    return h;
                }
                Home::Nowhere
            }
            h => h,
        }
    }

    fn published(&self, s: &State, o: u8) -> bool {
        match self.home(s, o) {
            Home::A => s.ast.published & bit(o) != 0,
            Home::Nowhere => false,
            _ => s.world.published & bit(o) != 0,
        }
    }

    /// Whether an object of B or C is published at its home's revision `rev`.
    fn published_at(&self, s: &State, o: u8, rev: u8) -> bool {
        s.world.published & bit(o) != 0 && s.world.pub_rev[usize::from(o)] <= rev
    }

    fn anywhere(&self, s: &State) -> u8 {
        s.ast.published | s.world.published
    }

    fn decl_kind(&self, key: u8, o: u8) -> Option<Kind> {
        self.kc(key).decls.iter().find(|d| d.0 == o).map(|d| d.1)
    }

    fn closed(&self, s: &State, key: u8) -> bool {
        s.ast.closed & bit(self.kc(key).session) != 0
    }

    fn recorded_or_closed(&self, s: &State, key: u8) -> bool {
        s.ast.completed[usize::from(key)].is_some() || self.closed(s, key)
    }

    /// What the binding covers as published objects stand: every object that a read declaration
    /// covers, and the objects declared for testing (§1.2 rule 2).
    fn covered(&self, s: &State, key: u8) -> (u8, u8) {
        let kc = self.kc(key);
        let mut read = 0u8;
        let mut test = 0u8;
        let mut stack: Vec<u8> = Vec::new();
        for &(o, kind) in &kc.decls {
            match kind {
                Kind::Read => stack.push(o),
                Kind::Test => test |= bit(o),
            }
        }
        while let Some(o) = stack.pop() {
            if read & bit(o) != 0 {
                continue;
            }
            read |= bit(o);
            if self.published(s, o) && self.ob(o).immutable {
                stack.extend(self.ob(o).refs.iter().copied());
            }
        }
        (read, test)
    }

    /// What the binding's declared dependencies cost (§1.2 rule 6): each member of the declared
    /// closure in another home its size plus the fact charge, an object staged as a fact alone
    /// and an object declared for testing one fact charge, objects of A nothing. With an
    /// attempt, as its pass staged each object: one staged as a fact from an answer (not
    /// published, or in no range) counts one fact charge, even where A has since come to hold the
    /// OID's range; one that the pass read from A's state counts nothing (rule 5: the home's own
    /// state first).
    fn cost(&self, s: &State, key: u8, att: Option<&Att>) -> u8 {
        let kc = self.kc(key);
        let mut seen = 0u8;
        let mut total = 0u8;
        let mut stack: Vec<u8> = kc
            .decls
            .iter()
            .filter(|d| d.1 == Kind::Read)
            .map(|d| d.0)
            .collect();
        while let Some(o) = stack.pop() {
            if seen & bit(o) != 0 {
                continue;
            }
            seen |= bit(o);
            let ob = self.ob(o);
            let oi = usize::from(o);
            let fact = att.is_some_and(|a| a.st[oi] == St::Answered && a.ans[oi].fact());
            match self.home(s, o) {
                _ if fact => total += FACT,
                Home::A => {
                    if self.published(s, o) {
                        stack.extend(ob.refs.iter().copied());
                    }
                }
                Home::Nowhere => total += FACT,
                _ => {
                    if !self.published(s, o) || !ob.immutable {
                        total += FACT;
                    } else {
                        total += ob.size + FACT;
                        stack.extend(ob.refs.iter().copied());
                    }
                }
            }
        }
        for &(o, kind) in &kc.decls {
            if kind == Kind::Test && seen & bit(o) == 0 && self.home(s, o) != Home::A {
                seen |= bit(o);
                total += FACT;
            }
        }
        total
    }

    fn fits(&self, s: &State, key: u8) -> bool {
        self.cost(s, key, None) <= self.cfg.bound
    }

    /// The objects of A (or of the free range) in a key's declared closure by the configuration's
    /// references: those whose publication at A can grow the closure (claim 3).
    fn static_local(&self, key: u8) -> u8 {
        let mut seen = 0u8;
        let mut local = 0u8;
        let mut stack: Vec<u8> = self
            .kc(key)
            .decls
            .iter()
            .filter(|d| d.1 == Kind::Read)
            .map(|d| d.0)
            .collect();
        while let Some(o) = stack.pop() {
            if seen & bit(o) != 0 {
                continue;
            }
            seen |= bit(o);
            if matches!(self.ob(o).home, Home::A | Home::Nowhere) {
                local |= bit(o);
            }
            stack.extend(self.ob(o).refs.iter().copied());
        }
        local
    }

    /// Whether the dependencies of row 1 (§2.5) hold for a key's binding as the world stands.
    fn deps_hold(&self, s: &State, key: u8) -> bool {
        let (read, test) = self.covered(s, key);
        let all = read | test;
        for o in 0..self.nobj() {
            if all & bit(o) == 0 {
                continue;
            }
            match self.home(s, o) {
                Home::A => {}
                Home::Nowhere => {
                    if self.cfg.authority == Entries::Never {
                        return false;
                    }
                }
                h => {
                    let hi = h as usize;
                    let late_ok = self.fault(Fault::OwedWhenLate);
                    let timely = match s.world.speed[hi] {
                        Speed::Timely => !self.ob(o).slow || late_ok,
                        Speed::Late => late_ok,
                        Speed::Silent => false,
                    };
                    let fetchable = self.cfg.entries[hi] != Entries::Never || self.cfg.lagging[hi];
                    let observe = !self.published(s, o) || self.cfg.lagging[hi];
                    if !timely || !fetchable || (observe && self.cfg.entries[hi] == Entries::Never)
                    {
                        return false;
                    }
                }
            }
        }
        true
    }

    /// Whether `key` has an attempt that waits for a staging place: owed a place (L2791, "rises
    /// that recur without end among other keys must not keep a waiting attempt from a staging
    /// place"; L2792).
    fn waits(&self, s: &State, key: usize) -> bool {
        s.ld.queue.iter().any(|a| {
            a.kind == GroupKind::Attempt && usize::from(a.key) == key && a.stage == Stage::WaitPlace
        })
    }

    /// Whether `key` is owed a decision in `s` (above, 'progress').
    fn owed(&self, s: &State, key: usize) -> bool {
        if s.callers[key].decided {
            return false;
        }
        self.closed(s, key as u8) || self.deps_hold(s, key as u8)
    }

    // ----- staging ----------------------------------------------------------------------------

    fn placed(&self, s: &State) -> usize {
        s.ld.queue.iter().filter(|a| a.holds).count()
    }

    fn charge(&self, s: &mut State, i: usize, c: u8) -> Staged {
        let a = &mut s.ld.queue[i];
        if a.counted + c > self.cfg.bound {
            // A verified size (of a reply, or a cached entry's verification record) or a fact
            // charge that the bound cannot hold: the report of rule 6.
            a.reported = true;
            return Err(Refusal::StagedBytes);
        }
        a.counted += c;
        Ok(())
    }

    /// The attempt comes to know of an object that its binding declares, or that a declared
    /// closure reaches: read from A's state, staged from an answer it holds or the cache, looked
    /// up, or fetched (§1.2 rules 3 and 5).
    fn know(&self, s: &mut State, i: usize, o: u8, test: bool) -> Staged {
        let oi = usize::from(o);
        let cur = s.ld.queue[i].st[oi];
        if cur != St::None {
            if cur == St::Staged && self.fault(Fault::CountTwice) {
                return self.charge(s, i, self.ob(o).size + FACT);
            }
            return Ok(());
        }
        let ans = s.ld.queue[i].ans[oi];
        let home = self.resolve(s, &s.ld.queue[i], o);
        if self.ob(o).home == Home::Nowhere && home == Home::B {
            s.ld.queue[i].mapped |= bit(o);
        }
        match home {
            Home::A => {
                s.ld.queue[i].st[oi] = St::Local;
                if !test && self.published(s, o) {
                    for r in self.ob(o).refs.clone() {
                        self.know(s, i, r, false)?;
                    }
                }
                Ok(())
            }
            Home::Nowhere => {
                if let Ans::NoRange { .. } = ans {
                    s.ld.queue[i].st[oi] = St::Answered;
                    return self.charge(s, i, FACT);
                }
                if self.fault(Fault::RangeCacheDecides) && s.ld.rcache == Some(RCache::NoRange) {
                    let a = &mut s.ld.queue[i];
                    a.ans[oi] = Ans::NoRange { stale: false };
                    a.st[oi] = St::Answered;
                    return self.charge(s, i, FACT);
                }
                s.ld.queue[i].st[oi] = St::Lookup;
                Ok(())
            }
            _ => match ans {
                Ans::NotPub { .. } => {
                    s.ld.queue[i].st[oi] = St::Answered;
                    self.charge(s, i, FACT)
                }
                Ans::Pub { r, .. } => {
                    self.send_fetch(s, i, o, r, false);
                    Ok(())
                }
                _ => {
                    if !test && self.cfg.cache && s.ld.cache & bit(o) != 0 {
                        self.stage_cached(s, i, o)
                    } else {
                        self.send_fetch(s, i, o, 0, false);
                        Ok(())
                    }
                }
            },
        }
    }

    /// A cached entry, with its verification record, staged in place of a fetch (rule 8): it
    /// counts as a fetched one does.
    fn stage_cached(&self, s: &mut State, i: usize, o: u8) -> Staged {
        let ob = self.ob(o).clone();
        let c = if self.fault(Fault::CacheFree) {
            0
        } else {
            ob.size + FACT
        };
        self.charge(s, i, c)?;
        s.ld.queue[i].st[usize::from(o)] = St::Staged;
        for r in ob.refs {
            self.know(s, i, r, false)?;
        }
        Ok(())
    }

    fn send_fetch(&self, s: &mut State, i: usize, o: u8, min: u8, late: bool) {
        let key = s.ld.queue[i].key;
        let (read, test) = self.covered(s, key);
        if (read | test) & bit(o) == 0 {
            s.broke |= PF;
        }
        if s.ld.queue[i].evals > 0 {
            s.broke |= P1;
        }
        s.ld.queue[i].st[usize::from(o)] = St::Fetch { min, late };
        let h = self.resolve(s, &s.ld.queue[i], o);
        self.maybe_probe(s, h);
    }

    /// Rule 8, 'When': a probe of a home when a staging begins to fetch from it, unless one is
    /// outstanding or was answered less than one deadline ago.
    fn maybe_probe(&self, s: &mut State, h: Home) {
        let Some(hi) = sup(h) else {
            return;
        };
        if !self.cfg.probes {
            return;
        }
        let p = &mut s.ld.probes[hi];
        if !p.out && !(p.last == Some(true) && p.fresh && !p.inherited) {
            p.out = true;
        }
    }

    /// A place given: the start of a pass (§1.2 rule 3), from the binding and the answers kept.
    fn begin(&self, s: &mut State, i: usize) -> Staged {
        {
            let a = &mut s.ld.queue[i];
            a.stage = Stage::Fetching;
            a.holds = true;
            a.st = [St::None; NOBJ];
            a.counted = 0;
            a.dl = false;
        }
        let key = s.ld.queue[i].key;
        let kc = self.kc(key).clone();
        for (o, kind) in kc.decls {
            self.know(s, i, o, kind == Kind::Test)?;
        }
        if self.fault(Fault::FetchReached) && kc.op == Op::ReadField {
            let f = s.ast.field;
            if s.ld.queue[i].st[usize::from(f)] == St::None {
                self.send_fetch(s, i, f, 0, false);
            }
        }
        Ok(())
    }

    /// A fetch's reply from one replica, verified on arrival (§1.2 rules 4 and 5).
    fn reply(&self, s: &mut State, i: usize, o: u8, lagger: bool) -> Staged {
        let oi = usize::from(o);
        let h = self.resolve(s, &s.ld.queue[i], o);
        let hi = sup(h).expect("a fetch names a supplier home");
        let applied = if lagger {
            s.world.lag[hi]
        } else {
            s.world.rev[hi]
        };
        let key = s.ld.queue[i].key;
        let test = self.decl_kind(key, o) == Some(Kind::Test);
        let ob = self.ob(o).clone();
        if !self.published_at(s, o, applied) {
            // A statement that nothing is published decides nothing: it leads the attempt to
            // await an observation of publication (rule 5).
            if let Ans::Pub { r, .. } = s.ld.queue[i].ans[oi]
                && applied < r
            {
                s.broke |= PW;
            }
            if self.fault(Fault::SupplierDecides) {
                let a = &mut s.ld.queue[i];
                a.ans[oi] = Ans::NotPub {
                    r: applied,
                    stale: false,
                };
                a.st[oi] = St::Answered;
                return self.charge(s, i, FACT);
            }
            s.ld.queue[i].st[oi] = St::Unpub;
            return Ok(());
        }
        if !ob.immutable {
            // Staging records only that it is mutable, whatever its size (rule 5).
            s.ld.queue[i].st[oi] = St::Mutable;
            return self.charge(s, i, FACT);
        }
        if test && !self.fault(Fault::TestStagesClosure) {
            // A fetch of limit zero: the size and the flag (rule 5).
            s.ld.queue[i].st[oi] = St::TestFact;
            return self.charge(s, i, FACT);
        }
        let left = self.cfg.bound - s.ld.queue[i].counted;
        if ob.size + FACT > left {
            // The root's size, reported: the declared dependencies do not fit (rule 6).
            s.ld.queue[i].reported = true;
            return Err(Refusal::StagedBytes);
        }
        // A closure bundle: the root, then its members of the same home in breadth-first order
        // until the next would pass the limit; the rest are omissions (rule 5).
        let mut q = VecDeque::from([o]);
        let mut inb = bit(o);
        while let Some(m) = q.pop_front() {
            let mi = usize::from(m);
            let mo = self.ob(m).clone();
            let left = self.cfg.bound - s.ld.queue[i].counted;
            if m != o && mo.size + FACT > left {
                if s.ld.queue[i].st[mi] == St::None {
                    self.know(s, i, m, false)?;
                }
                continue;
            }
            self.charge(s, i, mo.size + FACT)?;
            s.ld.queue[i].st[mi] = St::Staged;
            if self.cfg.cache {
                s.ld.cache |= bit(m);
            }
            for r in mo.refs {
                let ri = usize::from(r);
                let rst = s.ld.queue[i].st[ri];
                let bundled = self.cfg.bundles[hi]
                    && self.ob(r).immutable
                    && self.resolve(s, &s.ld.queue[i], r) == h
                    && self.published_at(s, r, applied)
                    && inb & bit(r) == 0
                    && s.ld.queue[i].ans[ri] == Ans::None
                    && matches!(rst, St::None | St::Fetch { .. } | St::Unpub);
                if bundled {
                    inb |= bit(r);
                    q.push_back(r);
                } else {
                    self.know(s, i, r, false)?;
                }
            }
        }
        Ok(())
    }

    /// Whether a fetch is answered within the deadline: a timely home, an object it is not slow
    /// on, and a replica that can answer it.
    fn timely_fetch(&self, s: &State, hi: usize, o: u8, min: u8) -> bool {
        s.world.speed[hi] == Speed::Timely
            && !self.ob(o).slow
            && (self.cfg.entries[hi] != Entries::Never
                || (self.cfg.lagging[hi] && s.world.lag[hi] >= min))
    }

    fn awaits_home(&self, s: &State, a: &Att, h: Home) -> bool {
        let mut unpub = false;
        for o in 0..self.nobj() {
            match a.st[usize::from(o)] {
                St::Fetch { .. } if self.resolve(s, a, o) == h => return false,
                St::Unpub if self.resolve(s, a, o) == h => unpub = true,
                _ => {}
            }
        }
        unpub
    }

    /// Whether the attempt waits on a party that answers within the deadline: the deadline then
    /// cannot pass first (the dependency of row 1, stated per home).
    fn timely_outstanding(&self, s: &State, a: &Att) -> bool {
        for o in 0..self.nobj() {
            match a.st[usize::from(o)] {
                St::Fetch { min, .. } => {
                    if let Some(hi) = sup(self.resolve(s, a, o))
                        && self.timely_fetch(s, hi, o, min)
                    {
                        return true;
                    }
                }
                St::Unpub => {
                    let h = self.resolve(s, a, o);
                    if let Some(hi) = sup(h)
                        && self.awaits_home(s, a, h)
                        && self.cfg.entries[hi] == Entries::Timely
                    {
                        return true;
                    }
                }
                St::Lookup if self.cfg.authority == Entries::Timely => return true,
                _ => {}
            }
        }
        false
    }

    fn deadline_enabled(&self, s: &State, a: &Att) -> bool {
        if a.kind != GroupKind::Attempt || !a.holds || a.dl || self.fault(Fault::TimerStops) {
            return false;
        }
        match a.stage {
            Stage::Fetching => {
                !self.timely_outstanding(s, a) || self.fault(Fault::DeadlineBeforeReplies)
            }
            Stage::Ready => self.fault(Fault::DeadlineEndsReady),
            _ => false,
        }
    }

    /// The staging deadline (rule 6): every fetch still unanswered is abandoned. An attempt with
    /// a fetch made before any answer of the pass ends as an unstaged dependency; one that awaits
    /// only observations or lookups, or fetches that an answer of the pass led to, gives up its
    /// place and what it staged, keeps its position and answers, and awaits publication (rule 5).
    /// `Some` where the attempt ends.
    fn deadline(&self, s: &mut State, i: usize) -> Option<Refusal> {
        let key = s.ld.queue[i].key;
        if self.fault(Fault::KeepPastDeadline) && self.fits(s, key) {
            s.ld.queue[i].dl = true;
            return None;
        }
        if s.ld.queue[i].stage == Stage::Ready {
            return Some(Refusal::Unstaged);
        }
        let early: Vec<u8> = (0..self.nobj())
            .filter(|&o| {
                matches!(
                    s.ld.queue[i].st[usize::from(o)],
                    St::Fetch { late: false, .. }
                )
            })
            .collect();
        if !early.is_empty() {
            if self.fault(Fault::ShedOnDeadline) {
                for o in early {
                    if let Some(hi) = sup(self.resolve(s, &s.ld.queue[i], o)) {
                        s.ld.dl_ev[hi] = true;
                    }
                }
            }
            return Some(if self.fault(Fault::SlowIsTooBig) {
                Refusal::StagedBytes
            } else {
                Refusal::Unstaged
            });
        }
        let a = &mut s.ld.queue[i];
        let awaits = a.st.iter().any(|x| matches!(x, St::Unpub | St::Lookup));
        if awaits && self.fault(Fault::HoldWhileAwaiting) {
            a.dl = true;
            return None;
        }
        a.holds = false;
        a.counted = 0;
        for x in a.st.iter_mut() {
            if !matches!(x, St::Unpub | St::Lookup) {
                *x = St::None;
            }
        }
        a.stage = if awaits {
            Stage::Parked
        } else {
            Stage::WaitPlace
        };
        None
    }

    /// After every step: passes that completed become ready, parked attempts whose answers have
    /// all come wait for a place, and a request is sent at once to each home that an attempt
    /// awaits and that has none outstanding, and a lookup likewise (§2.3; rule 5).
    fn pump(&self, s: &mut State) {
        let open = |x: &St| matches!(x, St::Fetch { .. } | St::Unpub | St::Lookup);
        let early = self.fault(Fault::EvaluateEarly);
        for a in s.ld.queue.iter_mut() {
            match a.stage {
                Stage::Fetching => {
                    let done = if early {
                        self.kc(a.key)
                            .decls
                            .iter()
                            .all(|d| !open(&a.st[usize::from(d.0)]))
                    } else {
                        !a.st.iter().any(open)
                    };
                    if done {
                        a.stage = Stage::Ready;
                        a.dl = false;
                    }
                }
                Stage::Parked if !a.st.iter().any(|x| matches!(x, St::Unpub | St::Lookup)) => {
                    a.stage = Stage::WaitPlace;
                }
                _ => {}
            }
        }
        for h in [Home::B, Home::C] {
            let hi = h as usize;
            if s.ld.reqs[hi].is_some() {
                continue;
            }
            let mut pairs = Vec::new();
            for a in &s.ld.queue {
                if a.kind != GroupKind::Attempt
                    || !matches!(a.stage, Stage::Fetching | Stage::Parked)
                    || !self.awaits_home(s, a, h)
                {
                    continue;
                }
                for o in 0..self.nobj() {
                    if a.st[usize::from(o)] == St::Unpub && self.resolve(s, a, o) == h {
                        pairs.push((a.key, o));
                    }
                }
            }
            if !pairs.is_empty() {
                s.ld.reqs[hi] = Some(Req { pairs, at: None });
            }
        }
        if s.ld.lookup.is_none() {
            let mut pairs = Vec::new();
            for a in &s.ld.queue {
                if a.kind != GroupKind::Attempt
                    || !matches!(a.stage, Stage::Fetching | Stage::Parked)
                {
                    continue;
                }
                for o in 0..self.nobj() {
                    if a.st[usize::from(o)] == St::Lookup {
                        pairs.push((a.key, o));
                    }
                }
            }
            if !pairs.is_empty() {
                s.ld.lookup = Some(pairs);
            }
        }
    }

    fn attempt_of(&self, s: &State, key: u8) -> Option<usize> {
        s.ld.queue
            .iter()
            .position(|a| a.kind == GroupKind::Attempt && a.key == key)
    }

    /// The answer of an observation of publication arrives (§2.3): it serves the attempts that its
    /// request named, every one of which began staging before it was sent (rule 5). Returns the
    /// keys whose attempts end.
    fn answer(&self, s: &mut State, h: Home) -> Vec<u8> {
        let hi = h as usize;
        let Some(req) = s.ld.reqs[hi].take() else {
            return Vec::new();
        };
        let r = req.at.unwrap_or(s.world.rev[hi]);
        let targets: Vec<(u8, u8)> = if self.fault(Fault::AnswerServesLater) {
            let mut t = Vec::new();
            for a in &s.ld.queue {
                if a.kind == GroupKind::Attempt
                    && matches!(a.stage, Stage::Fetching | Stage::Parked)
                {
                    for o in 0..self.nobj() {
                        if a.st[usize::from(o)] == St::Unpub && self.resolve(s, a, o) == h {
                            t.push((a.key, o));
                        }
                    }
                }
            }
            t
        } else {
            req.pairs
        };
        let mut ends = Vec::new();
        for (key, o) in targets {
            let oi = usize::from(o);
            let Some(i) = s.ld.queue.iter().position(|a| {
                a.kind == GroupKind::Attempt
                    && a.key == key
                    && matches!(a.stage, Stage::Fetching | Stage::Parked)
                    && a.st[oi] == St::Unpub
            }) else {
                continue;
            };
            let fetching = s.ld.queue[i].stage == Stage::Fetching;
            if self.published_at(s, o, r) {
                s.ld.queue[i].ans[oi] = Ans::Pub { r, stale: false };
                if fetching {
                    let min = if self.fault(Fault::RefetchAny) { 0 } else { r };
                    self.send_fetch(s, i, o, min, true);
                } else {
                    s.ld.queue[i].st[oi] = St::None;
                }
            } else {
                s.ld.queue[i].ans[oi] = Ans::NotPub { r, stale: false };
                if fetching {
                    s.ld.queue[i].st[oi] = St::Answered;
                    if self.charge(s, i, FACT).is_err() && !ends.contains(&key) {
                        ends.push(key);
                    }
                } else {
                    s.ld.queue[i].st[oi] = St::None;
                }
            }
        }
        ends
    }

    /// The identity authority answers a lookup from its state now, after the lookup was made
    /// (rule 5, 'An OID that no home holds'). Returns the keys whose attempts end.
    fn look(&self, s: &mut State) -> Vec<u8> {
        let pairs = s.ld.lookup.take().unwrap_or_default();
        let mut ends = Vec::new();
        for (key, o) in pairs {
            let oi = usize::from(o);
            let Some(i) = s.ld.queue.iter().position(|a| {
                a.kind == GroupKind::Attempt
                    && a.key == key
                    && matches!(a.stage, Stage::Fetching | Stage::Parked)
                    && a.st[oi] == St::Lookup
            }) else {
                continue;
            };
            let fetching = s.ld.queue[i].stage == Stage::Fetching;
            if s.ast.range {
                s.ld.queue[i].st[oi] = St::None;
                if fetching && self.know(s, i, o, false).is_err() && !ends.contains(&key) {
                    ends.push(key);
                }
            } else if s.world.range_b {
                s.ld.rcache = Some(RCache::Home(Home::B));
                s.ld.queue[i].mapped |= bit(o);
                if fetching {
                    self.send_fetch(s, i, o, 0, true);
                } else {
                    s.ld.queue[i].st[oi] = St::None;
                }
            } else {
                s.ld.rcache = Some(RCache::NoRange);
                s.ld.queue[i].ans[oi] = Ans::NoRange { stale: false };
                if fetching {
                    s.ld.queue[i].st[oi] = St::Answered;
                    if self.charge(s, i, FACT).is_err() && !ends.contains(&key) {
                        ends.push(key);
                    }
                } else {
                    s.ld.queue[i].st[oi] = St::None;
                }
            }
        }
        ends
    }

    // ----- places and shedding ----------------------------------------------------------------

    /// Rule 8's conditions for early shedding, for the attempt's declared objects of a supplier
    /// home: the last probe failed, it is fresh, and the cache cannot stage the object. `rule`
    /// asks for the specification's conditions alone; otherwise the faults' readings apply.
    fn sheds(&self, s: &State, a: &Att, rule: bool) -> bool {
        if !self.cfg.probes {
            return false;
        }
        for &(o, kind) in &self.kc(a.key).decls {
            let Some(hi) = sup(self.resolve(s, a, o)) else {
                continue;
            };
            if a.ans[usize::from(o)].fact()
                || (kind == Kind::Read && self.cfg.cache && s.ld.cache & bit(o) != 0)
            {
                continue;
            }
            let p = s.ld.probes[hi];
            let stale_ok = !rule && self.fault(Fault::NoShedBound);
            // The leader's own probe, in its current term (rule 8).
            let own = !p.inherited || !rule;
            let failed = p.last == Some(false) && (p.fresh || stale_ok) && own;
            let other = !rule
                && ((self.fault(Fault::ShedOnOthers) && s.ld.rumor[hi])
                    || (self.fault(Fault::ShedOnDeadline) && s.ld.dl_ev[hi]));
            if failed || other {
                return true;
            }
        }
        false
    }

    fn grant_enabled(&self, s: &State) -> bool {
        s.ld.ready
            && s.ld.queue.iter().any(|a| a.stage == Stage::WaitPlace)
            && (self.placed(s) < usize::from(self.cfg.places) || self.fault(Fault::RefuseWhenFull))
    }

    /// A place to the waiting attempt with the earliest position, or the attempt shed (rule 8).
    fn grant(&self, s: &mut State) {
        let waiting: Vec<usize> = (0..s.ld.queue.len())
            .filter(|&i| s.ld.queue[i].stage == Stage::WaitPlace)
            .collect();
        if self.placed(s) >= usize::from(self.cfg.places) {
            // Only under RefuseWhenFull.
            self.end(s, waiting[0], Refusal::Unstaged);
            return;
        }
        let i = if self.fault(Fault::PlaceOutOfOrder) {
            *waiting.last().expect("a waiting attempt")
        } else {
            waiting[0]
        };
        if i != waiting[0] {
            s.broke |= PL;
        }
        let rule = self.sheds(s, &s.ld.queue[i], true);
        let shed = !self.fault(Fault::NoShed) && self.sheds(s, &s.ld.queue[i], false);
        if rule != shed {
            s.broke |= PH;
        }
        if shed {
            self.end(s, i, Refusal::Unstaged);
            return;
        }
        if let Err(why) = self.begin(s, i) {
            self.end(s, i, why);
        }
    }

    // ----- the slot ---------------------------------------------------------------------------

    /// The attempt that the leader gives the slot, if the slot is free (§1.2 rule 1).
    fn pick(&self, s: &State) -> Option<usize> {
        if !s.ld.ready || s.ld.pending.is_some() {
            return None;
        }
        let q = &s.ld.queue;
        let ready = |a: &Att| a.stage == Stage::Ready;
        if self.fault(Fault::SlotInQueueOrder) {
            return q
                .iter()
                .position(|a| a.stage != Stage::Parked)
                .filter(|&i| ready(&q[i]));
        }
        if self.fault(Fault::SlotToLater) {
            return q.iter().rposition(ready);
        }
        q.iter().position(ready)
    }

    fn slot_idle(&self, s: &State) -> bool {
        s.ld.ready
            && s.ld.pending.is_none()
            && s.ld.queue.iter().any(|a| a.stage == Stage::Ready)
            && self.pick(s).is_none()
    }

    /// Step 3's check (§1.2 serialized admission; rule 3): every object the binding declares,
    /// and every member of a declared closure in another home that the closure reaches in A's
    /// state now, is staged for the attempt, as bytes or as a fact. A's state comes first.
    fn closure_staged(&self, s: &State, a: &Att) -> bool {
        let fact = |o: u8| {
            let oi = usize::from(o);
            a.st[oi] == St::Answered && a.ans[oi].fact()
        };
        let mut stack = Vec::new();
        for &(o, kind) in &self.kc(a.key).decls {
            let oi = usize::from(o);
            match self.home(s, o) {
                Home::A => {
                    if kind == Kind::Read {
                        stack.push(o);
                    }
                }
                _ if fact(o) => {}
                Home::Nowhere => return false,
                _ => match kind {
                    Kind::Test => {
                        if !matches!(a.st[oi], St::TestFact | St::Mutable | St::Staged) {
                            return false;
                        }
                    }
                    Kind::Read => stack.push(o),
                },
            }
        }
        let mut seen = 0u8;
        while let Some(o) = stack.pop() {
            if seen & bit(o) != 0 {
                continue;
            }
            seen |= bit(o);
            let oi = usize::from(o);
            let ob = self.ob(o);
            match self.home(s, o) {
                Home::A => {
                    if self.published(s, o) || self.fault(Fault::GrowsUnpublished) {
                        stack.extend(ob.refs.iter().copied());
                    }
                }
                _ if fact(o) => {}
                Home::Nowhere => return false,
                _ => {
                    if !ob.immutable {
                        if a.st[oi] != St::Mutable {
                            return false;
                        }
                    } else if a.st[oi] != St::Staged {
                        return false;
                    } else {
                        stack.extend(ob.refs.iter().copied());
                    }
                }
            }
        }
        true
    }

    /// The leader's evaluation of the turn (step 4; §1.2 rules 5 and 7).
    fn turn(&self, s: &State, a: &Att) -> Out {
        let kc = self.kc(a.key);
        match kc.op {
            Op::Noop => Out::Committed,
            Op::Store(o) => {
                if self.fault(Fault::StoreNeedsRead) {
                    Out::Rejected(Why::Undeclared, o)
                } else {
                    Out::Committed
                }
            }
            Op::ReadField => {
                let f = s.ast.field;
                if a.st[usize::from(f)] == St::Staged {
                    Out::Committed
                } else {
                    Out::Rejected(Why::Undeclared, f)
                }
            }
            Op::Use => {
                for &(o, kind) in &kc.decls {
                    let oi = usize::from(o);
                    let own = self.home(s, o) == Home::A
                        && !(self.fault(Fault::LookupOverOwnState)
                            && matches!(a.ans[oi], Ans::NoRange { .. }));
                    if own {
                        if !self.published(s, o) {
                            return Out::Rejected(Why::NotYetPublished(Home::A), o);
                        }
                        continue;
                    }
                    match (a.st[oi], a.ans[oi]) {
                        (St::Answered, Ans::NoRange { .. }) => {
                            return Out::Rejected(Why::NotYetPublished(Home::A), o);
                        }
                        (St::Answered, Ans::NotPub { .. }) => {
                            return Out::Rejected(Why::NotYetPublished(self.home(s, o)), o);
                        }
                        (St::Mutable, _) if kind == Kind::Read => {
                            return Out::Rejected(Why::CrossHome, o);
                        }
                        _ => {}
                    }
                }
                Out::Committed
            }
        }
    }

    /// What the binding gives on A's state at the serialization point and the facts the attempt
    /// staged (§1.4 'What is recorded as Rejected'; §1.2 rules 2, 5 and 7), written apart from
    /// the leader's evaluation: the home's own state first; holding or storing a reference is no
    /// dependency; a read outside the declared closure is `UndeclaredRead`.
    fn reference(&self, s: &State, a: &Att) -> Out {
        let kc = self.kc(a.key);
        match kc.op {
            Op::Noop | Op::Store(_) => Out::Committed,
            Op::ReadField => {
                let f = s.ast.field;
                if self.covered(s, a.key).0 & bit(f) != 0 {
                    Out::Committed
                } else {
                    Out::Rejected(Why::Undeclared, f)
                }
            }
            Op::Use => {
                for &(o, kind) in &kc.decls {
                    let oi = usize::from(o);
                    match self.home(s, o) {
                        Home::A => {
                            if !self.published(s, o) {
                                return Out::Rejected(Why::NotYetPublished(Home::A), o);
                            }
                        }
                        Home::Nowhere => return Out::Rejected(Why::NotYetPublished(Home::A), o),
                        h => {
                            if self.ob(o).home == Home::Nowhere
                                && matches!(a.ans[oi], Ans::NoRange { .. })
                            {
                                return Out::Rejected(Why::NotYetPublished(Home::A), o);
                            }
                            if let Ans::NotPub { .. } = a.ans[oi] {
                                return Out::Rejected(Why::NotYetPublished(h), o);
                            }
                            if kind == Kind::Read && !self.ob(o).immutable {
                                return Out::Rejected(Why::CrossHome, o);
                            }
                        }
                    }
                }
                Out::Committed
            }
        }
    }

    /// (P): a rejection `NotYetPublished` rests on a fact true at its position and no older than
    /// its attempt (§1.2 rule 5; §1.4).
    fn check_fresh(&self, s: &mut State, a: &Att, out: Out) {
        let Out::Rejected(Why::NotYetPublished(h), o) = out else {
            return;
        };
        if a.seen & bit(o) != 0 {
            s.broke |= PP;
        }
        if self.home(s, o) == Home::A && self.published(s, o) {
            s.broke |= PP;
        }
        if h != Home::A {
            match a.ans[usize::from(o)] {
                Ans::NotPub { r, .. } => {
                    if self.published_at(s, o, r) {
                        s.broke |= PP;
                    }
                }
                _ => s.broke |= PP,
            }
        }
    }

    /// The slot: step 3, then the one evaluation (§1.2 serialized admission; §2.5 claim 3).
    fn evaluate(&self, s: &mut State) {
        let Some(i) = self.pick(s) else {
            return;
        };
        if s.ld.queue[..i].iter().any(|a| a.stage == Stage::Ready) {
            s.broke |= PS;
        }
        let a = s.ld.queue[i].clone();
        let key = a.key;
        let k = usize::from(key);
        let closed = self.closed(s, key) && !self.fault(Fault::RunAfterClose);
        if a.kind == GroupKind::Lookups || s.ast.completed[k].is_some() || closed {
            s.ld.queue.remove(i);
            s.ld.pending = Some(Pending {
                rec: Rec::Status { key },
                key: Some(key),
                members: a.members,
                late: 0,
            });
            return;
        }
        if !self.fault(Fault::EvaluateEarly) && !self.closure_staged(s, &a) {
            // The declared closure has grown since the staging began (claim 3).
            s.grown[k] = s.grown[k].saturating_add(1).min(NOBJ as u8 + 1);
            let bound = (self.static_local(key) & s.lpub).count_ones() as u8;
            if s.grown[k] > bound {
                s.broke |= PC;
            }
            self.end(s, i, Refusal::Unstaged);
            return;
        }
        if !self.closure_staged(s, &a) {
            s.broke |= PE;
        }
        for o in 0..self.nobj() {
            let oi = usize::from(o);
            if a.st[oi] == St::Answered && a.ans[oi].refused() {
                s.broke |= PV;
            }
        }
        let c = self.cost(s, key, Some(&a));
        if a.counted != c || c > self.cfg.bound {
            s.broke |= PX;
        }
        s.ld.queue[i].evals += 1;
        if s.ld.queue[i].evals > 1 {
            s.broke |= P1;
        }
        let out = self.turn(s, &a);
        if out != self.reference(s, &a) {
            s.broke |= PO;
        }
        self.check_fresh(s, &a, out);
        match out {
            Out::Rejected(Why::Undeclared, f) if self.fault(Fault::ReEnter) => {
                s.ld.queue[i].stage = Stage::Fetching;
                if s.ld.queue[i].st[usize::from(f)] == St::None {
                    self.send_fetch(s, i, f, 0, false);
                }
                return;
            }
            Out::Rejected(Why::Undeclared, _) if self.fault(Fault::RefuseUndeclared) => {
                self.end(s, i, Refusal::Undeclared);
                return;
            }
            Out::Rejected(Why::NotYetPublished(_), _) if self.fault(Fault::RefuseNotPublished) => {
                self.end(s, i, Refusal::NotYetPublished);
                return;
            }
            _ => {}
        }
        // The place is given up when the evaluation ends, before the entry resolves (rule 8).
        s.ld.queue.remove(i);
        s.ld.pending = Some(Pending {
            rec: Rec::Completion { key, out },
            key: Some(key),
            members: a.members,
            late: 0,
        });
    }

    // ----- entries ----------------------------------------------------------------------------

    fn status(&self, s: &State, key: u8) -> Resp {
        if s.ast.completed[usize::from(key)].is_some() {
            Resp::Recorded
        } else if self.closed(s, key) {
            Resp::ClosedSession
        } else {
            Resp::Unrecorded
        }
    }

    /// The home's state after an entry (also an entry that a new leader inherits).
    fn apply(&self, s: &mut State, rec: &Rec) {
        match *rec {
            Rec::Completion { key, out } => {
                let k = usize::from(key);
                if s.ast.completed[k].is_some() {
                    s.broke |= P1;
                }
                if self.closed(s, key) {
                    s.broke |= PZ;
                }
                s.ast.completed[k] = Some(out);
            }
            Rec::Bg(j) => match self.cfg.bg[usize::from(j)] {
                BgOp::SetField(o) => s.ast.field = o,
                BgOp::PublishLocal(o) => {
                    s.ast.published |= bit(o);
                    s.lpub |= bit(o);
                }
                BgOp::RangeToA => s.ast.range = true,
            },
            Rec::Close(session) => {
                s.ast.closed |= bit(session);
                self.close_attempts(s, session);
            }
            Rec::NoOp | Rec::Status { .. } => {}
        }
    }

    /// §6.2 'When a session closes': every attempt in progress under the session that has not
    /// proposed an entry ends there, unevaluated; its group joins the key's lookups.
    fn close_attempts(&self, s: &mut State, session: u8) {
        let mut i = 0;
        while i < s.ld.queue.len() {
            let a = &s.ld.queue[i];
            let under = a.kind == GroupKind::Attempt && self.kc(a.key).session == session;
            let awaits = a.st.iter().any(|x| matches!(x, St::Unpub | St::Lookup));
            let kept = (self.fault(Fault::KeepAfterClose) && awaits)
                || (self.fault(Fault::RunAfterClose) && a.holds);
            if !under || kept {
                i += 1;
                continue;
            }
            let key = a.key;
            let members = a.members;
            self.forget(s, key);
            if let Some(j) =
                s.ld.queue
                    .iter()
                    .position(|g| g.kind == GroupKind::Lookups && g.key == key)
            {
                s.ld.queue[j].members += members;
                s.ld.queue.remove(i);
                continue;
            }
            let mut g = Att::new(key, GroupKind::Lookups, Stage::Ready, 0);
            g.members = members;
            s.ld.queue[i] = g;
            i += 1;
        }
    }

    fn commit(&self, s: &mut State) {
        let p = s.ld.pending.take().expect("an unresolved entry");
        self.apply(s, &p.rec);
        match p.rec {
            Rec::NoOp => s.ld.ready = true,
            Rec::Completion { key, .. } | Rec::Status { key } => {
                let resp = self.status(s, key);
                self.respond(s, key, p.members, resp);
                // Members received after the evaluation: answered by a further observation
                // (§6.2).
                if p.late > 0 {
                    self.join_lookups(s, key, p.late);
                }
            }
            Rec::Bg(_) | Rec::Close(_) => {}
        }
    }

    /// A change of A's leader: what is staged is lost, an unresolved entry is kept by the next
    /// leader or excluded, every attempt learns `OutcomeUnknown`, and the new leader is ready once
    /// an entry of its own commits (§2.5 claim 3; rule 8: "a leader change may lose everything
    /// staged").
    fn elect(&self, s: &mut State, keep: bool) {
        s.elections -= 1;
        if let Some(p) = s.ld.pending.take() {
            if keep {
                self.apply(s, &p.rec);
            }
            if let Some(key) = p.key {
                self.respond(s, key, p.members + p.late, Resp::OutcomeUnknown);
            }
        }
        let queue = std::mem::take(&mut s.ld.queue);
        for a in queue {
            self.respond(s, a.key, a.members, Resp::OutcomeUnknown);
        }
        let probes = s.ld.probes;
        s.ld = Leader::new(self.cfg.keys.len(), false);
        if self.fault(Fault::ProbesAcrossTerms) {
            s.ld.probes = probes.map(|p| Probe {
                out: false,
                inherited: p.last.is_some(),
                ..p
            });
        }
    }

    /// A rise of the floor (§6.5.3; rule 5): what was staged under a credential it refuses is
    /// dropped, and an attempt that staged it and is not evaluated ends as rule 3 states; an
    /// answer it refuses is dropped and asked for again, the attempt keeping its position.
    /// Returns the attempts that end.
    fn rise(&self, s: &mut State) -> Vec<usize> {
        if !self.cfg.rises_forever {
            s.rises -= 1;
        }
        s.ld.cache = 0;
        s.ld.rcache = None;
        let keep = self.fault(Fault::KeepRefusedAnswer);
        let mut ends = Vec::new();
        for (i, a) in s.ld.queue.iter_mut().enumerate() {
            if a.kind != GroupKind::Attempt {
                continue;
            }
            let placed = matches!(a.stage, Stage::Fetching | Stage::Ready);
            if placed
                && a.st
                    .iter()
                    .any(|x| matches!(x, St::Staged | St::TestFact | St::Mutable))
            {
                ends.push(i);
                continue;
            }
            for o in 0..NOBJ {
                let was = a.ans[o];
                if was == Ans::None || was.refused() {
                    continue;
                }
                if keep {
                    a.ans[o] = was.refuse();
                    continue;
                }
                a.ans[o] = Ans::None;
                match a.stage {
                    Stage::Fetching | Stage::Ready => {
                        if a.st[o] == St::Answered {
                            a.st[o] = if matches!(was, Ans::NoRange { .. }) {
                                St::Lookup
                            } else {
                                St::Unpub
                            };
                            a.counted -= FACT;
                            a.stage = Stage::Fetching;
                        }
                    }
                    Stage::Parked => {
                        if a.st[o] == St::None {
                            a.st[o] = if matches!(was, Ans::NoRange { .. }) {
                                St::Lookup
                            } else {
                                St::Unpub
                            };
                        }
                    }
                    Stage::WaitPlace => {}
                }
            }
        }
        ends
    }

    // ----- deliveries and answers -------------------------------------------------------------

    fn respond(&self, s: &mut State, key: u8, n: u8, resp: Resp) {
        let c = &mut s.callers[usize::from(key)];
        c.out = c.out.saturating_sub(n);
        if resp.decisive() {
            c.decided = true;
        }
    }

    /// Removes a key's pairs from the requests and the lookup outstanding: an ended attempt is
    /// served by no answer (rule 5).
    fn forget(&self, s: &mut State, key: u8) {
        for r in s.ld.reqs.iter_mut().flatten() {
            r.pairs.retain(|p| p.0 != key);
        }
        if let Some(l) = s.ld.lookup.as_mut() {
            l.retain(|p| p.0 != key);
        }
    }

    /// An attempt ends unevaluated, refused (§1.4 rule 6), recording nothing.
    fn end(&self, s: &mut State, i: usize, why: Refusal) {
        let a = s.ld.queue.remove(i);
        match why {
            Refusal::Undeclared | Refusal::NotYetPublished => s.broke |= PR,
            Refusal::StagedBytes => {
                // Only for a binding that does not fit, and on the report alone (L2790).
                if self.fits(s, a.key) || !a.reported {
                    s.broke |= PX;
                }
            }
            Refusal::Unstaged => {
                if self.cfg.one_attempt & bit(a.key) != 0 {
                    s.broke |= PN;
                }
            }
            Refusal::QueueFull => {}
        }
        self.forget(s, a.key);
        if self.fault(Fault::KeepAcrossAttempts) {
            s.ld.kept[usize::from(a.key)] = Some(a.ans);
        }
        self.respond(s, a.key, a.members, Resp::NotAdmitted(why));
    }

    fn end_key(&self, s: &mut State, key: u8, why: Refusal) {
        if let Some(i) = self.attempt_of(s, key) {
            self.end(s, i, why);
        }
    }

    fn join_lookups(&self, s: &mut State, key: u8, n: u8) {
        if let Some(g) =
            s.ld.queue
                .iter_mut()
                .find(|g| g.kind == GroupKind::Lookups && g.key == key)
        {
            g.members += n;
            return;
        }
        if s.ld.queue.len() >= usize::from(self.cfg.queue) {
            self.respond(s, key, n, Resp::NotAdmitted(Refusal::QueueFull));
            return;
        }
        let mut g = Att::new(key, GroupKind::Lookups, Stage::Ready, 0);
        g.members = n;
        s.ld.queue.push(g);
    }

    /// A delivery reaches A's leader (§6.2): it joins the entry that answers its key, or the
    /// key's attempt in progress, or the key's lookups where the key is recorded or its session
    /// closed, or it becomes the attempt in progress at a position of its own.
    fn admit(&self, s: &mut State, key: u8) {
        let k = usize::from(key);
        s.callers[k].out += 1;
        if let Some(p) = s.ld.pending.as_mut()
            && p.key == Some(key)
        {
            p.late += 1;
            return;
        }
        if !self.fault(Fault::NoCoalesce)
            && let Some(a) =
                s.ld.queue
                    .iter_mut()
                    .find(|a| a.kind == GroupKind::Attempt && a.key == key)
        {
            a.members += 1;
            return;
        }
        if self.recorded_or_closed(s, key) {
            self.join_lookups(s, key, 1);
            return;
        }
        if s.ld.queue.len() >= usize::from(self.cfg.queue) {
            // §6.2 'A full queue': the attempt that awaits publication with the latest position
            // gives way.
            let parked = if self.fault(Fault::ParkedKeepsPosition) {
                None
            } else {
                s.ld.queue.iter().rposition(|a| a.stage == Stage::Parked)
            };
            match parked {
                Some(j) => self.end(s, j, Refusal::QueueFull),
                None => {
                    self.respond(s, key, 1, Resp::NotAdmitted(Refusal::QueueFull));
                    return;
                }
            }
        }
        let stage = if self.kc(key).decls.is_empty() {
            Stage::Ready
        } else {
            Stage::WaitPlace
        };
        let mut a = Att::new(key, GroupKind::Attempt, stage, self.anywhere(s));
        if self.fault(Fault::KeepAcrossAttempts)
            && let Some(ans) = s.ld.kept[k].take()
        {
            a.ans = ans;
        }
        s.ld.queue.push(a);
    }

    // ----- state predicates -------------------------------------------------------------------

    fn places_ok(&self, s: &State) -> bool {
        self.placed(s) <= usize::from(self.cfg.places)
            && s.ld
                .queue
                .iter()
                .filter(|a| a.stage == Stage::WaitPlace)
                .all(|a| !a.holds && a.st.iter().all(|x| *x == St::None))
    }

    fn one_attempt_each(&self, s: &State) -> bool {
        let mut seen = 0u8;
        for a in &s.ld.queue {
            if a.kind == GroupKind::Attempt {
                if seen & bit(a.key) != 0 {
                    return false;
                }
                seen |= bit(a.key);
            }
        }
        true
    }

    fn deadline_kept(&self, s: &State) -> bool {
        s.ld.queue
            .iter()
            .any(|a| a.stage == Stage::Fetching && a.dl)
    }
}

impl Model for Staging {
    type State = State;
    type Action = Action;

    fn init_states(&self) -> Vec<State> {
        let c = &self.cfg;
        let mut ast_pub = 0u8;
        let mut world_pub = 0u8;
        for (o, ob) in c.objs.iter().enumerate() {
            if !ob.published {
                continue;
            }
            match ob.home {
                Home::A => ast_pub |= bit(o as u8),
                Home::B | Home::C => world_pub |= bit(o as u8),
                // Published under an incarnation whose range the authority then gave out again.
                Home::Nowhere if self.fault(Fault::ReservationGivenAgain) => {
                    world_pub |= bit(o as u8);
                }
                Home::Nowhere => {}
            }
        }
        vec![State {
            ast: Ast {
                field: c.field,
                published: ast_pub,
                range: false,
                completed: vec![None; c.keys.len()],
                closed: 0,
            },
            world: World {
                published: world_pub,
                pub_rev: [0; NOBJ],
                rev: [0; 3],
                lag: [0; 3],
                range_b: false,
                speed: c.speed,
            },
            ld: Leader::new(c.keys.len(), true),
            callers: vec![
                Caller {
                    out: 0,
                    decided: false,
                    dups: c.dups,
                };
                c.keys.len()
            ],
            bg_done: 0,
            closes_done: 0,
            elections: c.elections,
            rises: c.rises,
            grown: vec![0; c.keys.len()],
            lpub: 0,
            broke: 0,
        }]
    }

    fn actions(&self, s: &State, out: &mut Vec<Action>) {
        let c = &self.cfg;
        for (k, caller) in s.callers.iter().enumerate() {
            if caller.decided {
                continue;
            }
            if caller.out == 0 {
                out.push(Action::Retry(k as u8));
            } else if caller.out == 1 && caller.dups > 0 {
                out.push(Action::Dup(k as u8));
            }
        }
        if self.grant_enabled(s) {
            out.push(Action::Grant);
        }
        if self.pick(s).is_some() {
            out.push(Action::Evaluate);
        }
        if s.ld.pending.is_some() {
            out.push(Action::Commit);
        } else if !s.ld.ready {
            out.push(Action::NoOp);
        }
        for a in &s.ld.queue {
            if a.kind != GroupKind::Attempt {
                continue;
            }
            for o in 0..self.nobj() {
                let St::Fetch { min, .. } = a.st[usize::from(o)] else {
                    continue;
                };
                let Some(hi) = sup(self.resolve(s, a, o)) else {
                    continue;
                };
                if s.world.speed[hi] == Speed::Silent {
                    continue;
                }
                if c.entries[hi] != Entries::Never {
                    out.push(Action::Reply {
                        key: a.key,
                        oid: o,
                        lagger: false,
                    });
                }
                if c.lagging[hi] && s.world.lag[hi] >= min {
                    out.push(Action::Reply {
                        key: a.key,
                        oid: o,
                        lagger: true,
                    });
                }
            }
            if self.deadline_enabled(s, a) {
                out.push(Action::Deadline(a.key));
            }
        }
        for h in [1usize, 2] {
            if let Some(req) = &s.ld.reqs[h] {
                if req.at.is_some() {
                    out.push(Action::Answer(h as u8));
                } else if c.entries[h] != Entries::Never {
                    out.push(Action::Observe(h as u8));
                }
            }
            let p = s.ld.probes[h];
            if p.out {
                if s.world.speed[h] == Speed::Silent {
                    out.push(Action::ProbeFail(h as u8));
                } else {
                    out.push(Action::ProbeOk(h as u8));
                }
            }
            if p.last.is_some() && p.fresh {
                out.push(Action::ProbeAge(h as u8));
            }
            if c.recovers & (1 << h) != 0 && s.world.speed[h] == Speed::Silent {
                out.push(Action::Recover(h as u8));
            }
            if c.rumors && !s.ld.rumor[h] {
                out.push(Action::Rumor(h as u8));
            }
        }
        if s.ld.lookup.is_some() && c.authority != Entries::Never {
            out.push(Action::Lookup);
        }
        if s.ld.ready && s.ld.pending.is_none() {
            for (j, op) in c.bg.iter().enumerate() {
                if s.bg_done & (1 << j) != 0 {
                    continue;
                }
                let ok = match *op {
                    BgOp::PublishLocal(o) => self.ob(o).home != Home::Nowhere || s.ast.range,
                    BgOp::RangeToA => !s.world.range_b,
                    BgOp::SetField(_) => true,
                };
                if ok {
                    out.push(Action::Bg(j as u8));
                }
            }
            for session in 0..8u8 {
                if c.closes & bit(session) != 0 && s.closes_done & bit(session) == 0 {
                    out.push(Action::Close(session));
                }
            }
        }
        if s.elections > 0 {
            out.push(Action::Elect(true));
            if s.ld.pending.is_some() {
                out.push(Action::Elect(false));
            }
        }
        if s.rises > 0 || c.rises_forever {
            out.push(Action::Rise);
        }
        for o in 0..self.nobj() {
            let ob = self.ob(o);
            if c.late_publish & bit(o) != 0
                && s.world.published & bit(o) == 0
                && (ob.home != Home::Nowhere || s.world.range_b)
            {
                out.push(Action::Publish(o));
            }
            if c.evicts && s.ld.cache & bit(o) != 0 {
                out.push(Action::Evict(o));
            }
        }
        if c.reserve_b && !s.world.range_b && !s.ast.range {
            out.push(Action::ReserveB);
        }
    }

    fn next_state(&self, last: &State, action: Action) -> Option<State> {
        let mut s = last.clone();
        match action {
            Action::Retry(key) => self.admit(&mut s, key),
            Action::Dup(key) => {
                s.callers[usize::from(key)].dups -= 1;
                self.admit(&mut s, key);
            }
            Action::Grant => self.grant(&mut s),
            Action::Evaluate => self.evaluate(&mut s),
            Action::Commit => self.commit(&mut s),
            Action::NoOp => {
                s.ld.pending = Some(Pending {
                    rec: Rec::NoOp,
                    key: None,
                    members: 0,
                    late: 0,
                });
            }
            Action::Reply { key, oid, lagger } => {
                let i = s.ld.queue.iter().position(|a| {
                    a.kind == GroupKind::Attempt
                        && a.key == key
                        && matches!(a.st[usize::from(oid)], St::Fetch { .. })
                })?;
                if let Err(why) = self.reply(&mut s, i, oid, lagger) {
                    self.end(&mut s, i, why);
                }
            }
            Action::Deadline(key) => {
                let i =
                    s.ld.queue
                        .iter()
                        .position(|a| a.key == key && self.deadline_enabled(last, a))?;
                if let Some(why) = self.deadline(&mut s, i) {
                    self.end(&mut s, i, why);
                }
            }
            Action::Observe(h) => {
                let rev = s.world.rev[usize::from(h)];
                if let Some(req) = s.ld.reqs[usize::from(h)].as_mut() {
                    req.at = Some(rev);
                }
            }
            Action::Answer(h) => {
                let home = if h == 1 { Home::B } else { Home::C };
                for key in self.answer(&mut s, home) {
                    self.end_key(&mut s, key, Refusal::StagedBytes);
                }
            }
            Action::Lookup => {
                for key in self.look(&mut s) {
                    self.end_key(&mut s, key, Refusal::StagedBytes);
                }
            }
            Action::ProbeOk(h) => {
                let p = &mut s.ld.probes[usize::from(h)];
                p.out = false;
                p.last = Some(true);
                p.fresh = true;
                p.inherited = false;
            }
            Action::ProbeFail(h) => {
                let home = if h == 1 { Home::B } else { Home::C };
                let queued = s.ld.queue.iter().any(|a| {
                    a.kind == GroupKind::Attempt
                        && self
                            .kc(a.key)
                            .decls
                            .iter()
                            .any(|d| self.resolve(&s, a, d.0) == home)
                });
                let p = &mut s.ld.probes[usize::from(h)];
                p.last = Some(false);
                p.fresh = true;
                p.inherited = false;
                // Another when a probe fails while an attempt that declares an object there is
                // queued (rule 8, 'When').
                p.out = queued;
            }
            Action::ProbeAge(h) => s.ld.probes[usize::from(h)].fresh = false,
            Action::Bg(j) => {
                s.bg_done |= 1 << j;
                s.ld.pending = Some(Pending {
                    rec: Rec::Bg(j),
                    key: None,
                    members: 0,
                    late: 0,
                });
            }
            Action::Close(session) => {
                s.closes_done |= bit(session);
                s.ld.pending = Some(Pending {
                    rec: Rec::Close(session),
                    key: None,
                    members: 0,
                    late: 0,
                });
            }
            Action::Elect(keep) => self.elect(&mut s, keep),
            Action::Rise => {
                let ends = self.rise(&mut s);
                for i in ends.into_iter().rev() {
                    self.end(&mut s, i, Refusal::Unstaged);
                }
            }
            Action::Publish(o) => {
                let hi = sup(self.home(&s, o)).expect("published at a supplier home");
                s.world.rev[hi] += 1;
                s.world.published |= bit(o);
                s.world.pub_rev[usize::from(o)] = s.world.rev[hi];
            }
            Action::ReserveB => s.world.range_b = true,
            Action::Evict(o) => s.ld.cache &= !bit(o),
            Action::Recover(h) => s.world.speed[usize::from(h)] = Speed::Timely,
            Action::Rumor(h) => s.ld.rumor[usize::from(h)] = true,
        }
        self.pump(&mut s);
        Some(s)
    }

    fn properties(&self) -> Vec<Property<Self>> {
        vec![
            Property::always(E_, |_, s: &State| s.broke & PE == 0),
            Property::always(F_, |_, s: &State| s.broke & PF == 0),
            Property::always(X_, |_, s: &State| s.broke & PX == 0),
            Property::always(R_, |_, s: &State| s.broke & PR == 0),
            Property::always(O_, |_, s: &State| s.broke & PO == 0),
            Property::always(P_, |_, s: &State| s.broke & PP == 0),
            Property::always(V_, |_, s: &State| s.broke & PV == 0),
            Property::always(T_, |m: &Staging, s: &State| {
                s.broke & PT == 0 && !m.deadline_kept(s)
            }),
            Property::always(L_, |m: &Staging, s: &State| {
                s.broke & PL == 0 && m.places_ok(s)
            }),
            Property::always(S_, |m: &Staging, s: &State| {
                s.broke & PS == 0 && !m.slot_idle(s)
            }),
            Property::always(K_, |m: &Staging, s: &State| {
                s.broke & PK == 0 && m.one_attempt_each(s)
            }),
            Property::always(ONE_, |_, s: &State| s.broke & P1 == 0),
            Property::always(C_, |_, s: &State| s.broke & PC == 0),
            Property::always(H_, |_, s: &State| s.broke & PH == 0),
            Property::always(W_, |_, s: &State| s.broke & PW == 0),
            Property::always(Z_, |_, s: &State| s.broke & PZ == 0),
            Property::always(N_, |_, s: &State| s.broke & PN == 0),
        ]
    }
}

// ----- the progress check over the enumerated graph ----------------------------------------------

struct Progress {
    states: usize,
    stuck: Vec<String>,
}

fn fingerprint(s: &State) -> u64 {
    let mut h = DefaultHasher::new();
    s.hash(&mut h);
    h.finish()
}

fn progress(model: &Staging) -> Progress {
    progress_of(model, Staging::owed)
}

/// The progress check for what `owed` names: no fair behaviour stays in a component in every state
/// of which a key is owed it.
fn progress_of(model: &Staging, owed: fn(&Staging, &State, usize) -> bool) -> Progress {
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
    let mut stuck = Vec::new();
    for k in 0..model.cfg.keys.len() {
        let owes: Vec<bool> = states.iter().map(|s| owed(model, s, k)).collect();
        // The graph restricted to the states in which `k` is owed: a behaviour that keeps it owed
        // for ever stays, from some point on, in one component of it. Under weak fairness the
        // check of a whole component is exact: an action enabled throughout it and never taken
        // inside it is enabled throughout every part of it too.
        let sub: Vec<Vec<(Action, u32)>> = edges
            .iter()
            .enumerate()
            .map(|(v, out)| {
                if !owes[v] {
                    return Vec::new();
                }
                out.iter()
                    .filter(|(_, t)| owes[*t as usize])
                    .cloned()
                    .collect()
            })
            .collect();
        for comp in tarjan(&sub) {
            if !owes[comp[0] as usize] {
                continue;
            }
            let members: HashSet<u32> = comp.iter().copied().collect();
            // Weakly fair behaviours can stay in the component only if every fair action enabled
            // in all of its states is taken inside it.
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
                    sub[v as usize]
                        .iter()
                        .filter(|(_, t)| members.contains(t))
                        .map(|(a, _)| a)
                })
                .collect();
            if always.iter().all(|a| inside.contains(a)) {
                stuck.push(format!(
                    "key {k} owed throughout a fair component of {} state(s), e.g. {:?}",
                    comp.len(),
                    states[comp[0] as usize]
                ));
            }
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
    paths: Vec<String>,
}

fn safety(cfg: Config) -> Found {
    let checker = Staging { cfg }.checker().spawn_bfs().join();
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

/// Safety and progress of one configuration, with no fault: nothing may break, nothing stick.
#[track_caller]
fn holds(name: &str, cfg: Config) {
    let started = std::time::Instant::now();
    let found = safety(cfg.clone());
    assert!(
        found.broken.is_empty(),
        "{name}: {} states, broken: {:?}\n{}",
        found.states,
        found.broken,
        found.paths.join("\n")
    );
    let p = progress(&Staging { cfg });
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
        "{name}: {} states, every property holds, no fair component keeps a key owed ({:.1?})",
        p.states,
        started.elapsed()
    );
}

// ----- the configurations ------------------------------------------------------------------------

const B: Home = Home::B;
const C: Home = Home::C;

/// A declared closure across two homes, staged once: a root of B, its member of B (one bundle)
/// and a member of C reached through it; and a key that declares nothing.
fn closure_across_homes() -> Config {
    let objs = vec![obj(B, 1, &[1]), obj(B, 1, &[2]), obj(C, 1, &[])];
    let keys = vec![key(0, Op::Use, &[read(0)]), key(1, Op::Noop, &[])];
    let mut cfg = Config::new(objs, keys);
    cfg.queue = 2;
    cfg
}

/// L2787, L2788, §7.2 L2181: a retried key whose declared closure fits commits, staged once and
/// evaluated once, with no fetch of anything undeclared; with a change of A's leader at any point
/// (the entry kept or excluded, what was staged lost) and a rise of the floor; and all at once
/// with a second delivery, two places, a cache with eviction and a third key that declares the
/// root's member, so that the cache and the order of replies vary what each attempt fetches.
#[test]
fn a_fitting_closure_commits_staged_once() {
    holds("closure across homes", closure_across_homes());
    let mut cfg = closure_across_homes();
    cfg.elections = 1;
    holds("closure across homes, a change of leader", cfg);
    let mut cfg = closure_across_homes();
    cfg.rises = 1;
    holds("closure across homes, a rise of the floor", cfg);
    let mut cfg = closure_across_homes();
    cfg.keys.push(key(2, Op::Use, &[read(1)]));
    cfg.queue = 3;
    cfg.places = 2;
    cfg.cache = true;
    cfg.evicts = true;
    cfg.dups = 1;
    cfg.elections = 1;
    cfg.rises = 1;
    holds("closure across homes, all at once", cfg);
}

/// A chain `R → R1 → R2` at B, one member to a reply, that fits the bound, and a key H of C.
fn chain(speed_b: Speed) -> Config {
    let objs = vec![
        obj(B, 1, &[1]),
        obj(B, 1, &[2]),
        obj(B, 1, &[]),
        obj(C, 1, &[]),
    ];
    let keys = vec![key(0, Op::Use, &[read(0)]), key(1, Op::Use, &[read(3)])];
    let mut cfg = Config::new(objs, keys);
    cfg.bundles = [false; 3];
    cfg.speed[B as usize] = speed_b;
    cfg.queue = 2;
    cfg
}

/// L2794 'Bytes and time': with B's replies late, staging may hold part of the chain at its
/// deadline; the attempt ends `UnstagedDependency`, unevaluated, and gives up its place, and the
/// model asserts nothing of the chain's key (row 1's dependency is missing) while H commits. With
/// every reply inside the deadline the chain's key commits in one attempt (N).
#[test]
fn bytes_and_time_are_two_bounds() {
    holds("a late chain", chain(Speed::Late));
    let mut cfg = chain(Speed::Timely);
    cfg.one_attempt = bit(0) | bit(1);
    holds("a timely chain, one attempt", cfg);
}

/// A root of B whose closure exceeds the bound by one object, and a key that declares its member,
/// whose closure fits; a cache that keeps verified members, evicted at any time.
fn too_big(bound: u8) -> Config {
    let objs = vec![obj(B, 2, &[1]), obj(B, 1, &[])];
    let keys = vec![key(0, Op::Use, &[read(0)]), key(1, Op::Use, &[read(1)])];
    let mut cfg = Config::new(objs, keys);
    cfg.bound = bound;
    cfg.bundles = [false; 3];
    cfg.cache = true;
    cfg.evicts = true;
    cfg.queue = 2;
    cfg
}

/// L2790 'A closure that does not fit', §7.2 L2193: the root's key is refused with
/// `LimitExceeded(stagedBytes)` on a supplier's report at every attempt and never evaluated,
/// whatever the order of replies and the cache holds; at exactly the bound it commits. A silent
/// supplier ends every attempt `UnstagedDependency`, never `LimitExceeded`. Declared for testing,
/// the same object costs one fact charge and commits, and a turn that only stores a reference to
/// it declares nothing and commits (§7.2 L2188). A mutable object of another home costs one fact
/// charge whatever its size, and a read of it is recorded `Rejected(CrossHome)` (rule 5).
#[test]
fn a_closure_that_does_not_fit() {
    holds("one object too big, a cache", too_big(4));
    holds("exactly at the bound, a cache", too_big(5));
    let mut cfg = too_big(4);
    cfg.speed[B as usize] = Speed::Silent;
    cfg.keys.truncate(1);
    holds("one object too big, a silent supplier", cfg);
    let mut cfg = too_big(4);
    cfg.keys = vec![key(0, Op::Use, &[test(0)]), key(1, Op::Store(0), &[])];
    cfg.cache = false;
    cfg.evicts = false;
    holds("tested and not read; stored and not declared", cfg);
    let mut cfg = too_big(4);
    cfg.objs = vec![obj(B, 9, &[1]).mutable(), obj(B, 1, &[])];
    cfg.keys.truncate(1);
    cfg.cache = false;
    cfg.evicts = false;
    holds("a mutable object larger than the bound", cfg);
}

/// A's field names `X` or `Y`, both of B; the key reads the field's object and declares `X`, and
/// other turns set the field in either order (L2789).
fn read_by_field() -> Config {
    let objs = vec![obj(B, 1, &[]), obj(B, 1, &[])];
    let keys = vec![key(0, Op::ReadField, &[read(0)])];
    let mut cfg = Config::new(objs, keys);
    cfg.bg = vec![BgOp::SetField(1), BgOp::SetField(0)];
    cfg
}

/// L2789 'A read chosen by local state', §7.2 L2182–L2187: the request is recorded at its one
/// evaluation as committed or `Rejected(UndeclaredRead)`, never refused, never refused without
/// end, and nothing is fetched for the undeclared object.
#[test]
fn a_read_chosen_by_local_state() {
    holds("read by field", read_by_field());
    let mut cfg = read_by_field();
    cfg.dups = 1;
    cfg.elections = 1;
    holds(
        "read by field, a second delivery and a change of leader",
        cfg,
    );
}

/// A key that reads a published object of B, and one that declares an OID of B under which
/// nothing is published, whose observations may come after the deadline; rises of the floor at
/// any point.
fn rotation() -> Config {
    let objs = vec![obj(B, 1, &[]), obj(B, 1, &[]).unpublished()];
    let keys = vec![key(0, Op::Use, &[read(0)]), key(1, Op::Use, &[read(1)])];
    let mut cfg = Config::new(objs, keys);
    cfg.entries[B as usize] = Entries::Slow;
    cfg.rises = 2;
    cfg.queue = 2;
    cfg
}

/// L2791 'Invalidated evidence', §7.2 L2263, L2293: a rise between staging and evaluation ends
/// the attempt `UnstagedDependency` unevaluated, nothing recorded, and the retry stages again and
/// commits; a rise after an observation's answer, in a place or parked, drops the answer, which is
/// asked for again, and the attempt keeps its position and does not end (V).
#[test]
fn invalidated_evidence() {
    holds("rises of the floor", rotation());
    let mut cfg = rotation();
    cfg.places = 2;
    cfg.dups = 1;
    cfg.cache = true;
    holds("rises of the floor, two places, a cache", cfg);
}

/// Three keys of two homes, one place.
fn churn() -> Config {
    let objs = vec![obj(B, 1, &[]), obj(B, 1, &[]), obj(C, 1, &[])];
    let keys = vec![
        key(0, Op::Use, &[read(0)]),
        key(1, Op::Use, &[read(1)]),
        key(2, Op::Use, &[read(2)]),
    ];
    let mut cfg = Config::new(objs, keys);
    cfg.rises_forever = true;
    cfg
}

/// L2791: "Rises that recur without end among other keys must not keep a waiting attempt from a
/// staging place." With rises that never stop, which row 1 does not assume, no key is owed a
/// decision; every waiting attempt is still given a place (a fair component in which an attempt
/// waits throughout is a counterexample), and every safety property holds.
#[test]
fn rises_without_end_keep_no_attempt_from_a_place() {
    let started = std::time::Instant::now();
    let found = safety(churn());
    assert!(
        found.broken.is_empty(),
        "broken: {:?}\n{}",
        found.broken,
        found.paths.join("\n")
    );
    let p = progress_of(&Staging { cfg: churn() }, Staging::waits);
    assert_eq!(p.states, found.states);
    assert!(
        p.stuck.is_empty(),
        "a waiting attempt is kept from a place:\n{}",
        p.stuck.join("\n")
    );
    eprintln!(
        "rises without end: {} states, every waiting attempt is given a place ({:.1?})",
        p.states,
        started.elapsed()
    );
    // L2863: with places given out of queue order, the same rises keep an attempt from a place.
    let mut cfg = churn();
    cfg.fault = Some(Fault::PlaceOutOfOrder);
    let p = progress_of(&Staging { cfg }, Staging::waits);
    assert!(
        !p.stuck.is_empty(),
        "PlaceOutOfOrder must keep a waiting attempt from a place"
    );
}

/// Two keys that stage at B and one that declares nothing, one place.
fn three_in_line() -> Config {
    let objs = vec![obj(B, 1, &[]), obj(B, 1, &[])];
    let keys = vec![
        key(0, Op::Use, &[read(0)]),
        key(1, Op::Use, &[read(1)]),
        key(2, Op::Noop, &[]),
    ];
    Config::new(objs, keys)
}

/// L2792 'Places in order', L2793 'The slot to the earliest ready', §7.2 L2229: more attempts than
/// places, each given a place in queue order and none refused for want of one; the slot to the
/// ready attempt with the earliest position, and an attempt that declares nothing never waits on a
/// staging (L, S); claim 2.
#[test]
fn places_and_the_slot_in_order() {
    holds("three in line", three_in_line());
    let mut cfg = three_in_line();
    cfg.places = 2;
    cfg.keys.push(key(3, Op::Use, &[read(0)]));
    holds("four keys, three positions, two places", cfg);
}

/// Silent keys of C ahead of a key H of B, one place; probes and early shedding.
fn silent(probes: bool) -> Config {
    let objs = vec![obj(C, 1, &[]), obj(C, 1, &[]), obj(B, 1, &[])];
    let keys = vec![
        key(0, Op::Use, &[read(0)]),
        key(1, Op::Use, &[read(1)]),
        key(2, Op::Use, &[read(2)]),
    ];
    let mut cfg = Config::new(objs, keys);
    cfg.speed[C as usize] = Speed::Silent;
    cfg.probes = probes;
    cfg
}

/// L2795 'A silent supplier', §7.2 L2232–L2242: every place taken by an attempt whose supplier
/// never answers; each holds it for no longer than the deadline (T), H is given a place in queue
/// order and commits; with probes, silent attempts are shed once the leader's own probe has
/// failed, and only then (H); another machine's report sheds nothing; a silent home that recovers
/// is probed again and its keys commit.
#[test]
fn a_silent_supplier() {
    holds("silent suppliers, no probes", silent(false));
    holds("silent suppliers, probes", silent(true));
    let mut cfg = silent(true);
    cfg.keys.remove(1);
    cfg.rumors = true;
    cfg.recovers = 1 << (C as usize);
    holds("silent supplier, a report and a recovery", cfg);
    // The load premise of claim 1 (L2805): the load takes no more positions than the queue has.
    let mut cfg = silent(true);
    cfg.places = 2;
    cfg.queue = 4;
    cfg.keys.push(key(3, Op::Use, &[read(0)]));
    holds("three silent attempts, two places, probes", cfg);
    let mut cfg = silent(true);
    cfg.speed[C as usize] = Speed::Late;
    holds("late attempts ahead, not shed", cfg);
    holds("the earliest back from awaiting", comes_back());
}

/// L2795: the attempt with the earliest position awaits publication at B, whose entries may come
/// after the deadline, and comes back while younger attempts of a late home fetch in the place:
/// it is given the next place, ahead of them (L), and commits.
fn comes_back() -> Config {
    let objs = vec![obj(B, 1, &[]).unpublished(), obj(C, 1, &[]), obj(C, 1, &[])];
    let keys = vec![
        key(0, Op::Use, &[read(0)]),
        key(1, Op::Use, &[read(1)]),
        key(2, Op::Use, &[read(2)]),
    ];
    let mut cfg = Config::new(objs, keys);
    cfg.entries[B as usize] = Entries::Slow;
    cfg.late_publish = bit(0);
    cfg.speed[C as usize] = Speed::Late;
    cfg
}

/// L2243, L2795 'Slow, not silent': B is slow on one large closure and answers probes and small
/// fetches at once; nothing is shed for B, and a key that declares a small object of B commits.
#[test]
fn slow_not_silent() {
    let objs = vec![obj(B, 2, &[]).slow(), obj(B, 1, &[])];
    let keys = vec![key(0, Op::Use, &[read(0)]), key(1, Op::Use, &[read(1)])];
    let mut cfg = Config::new(objs, keys);
    cfg.probes = true;
    cfg.queue = 2;
    holds("slow on one closure", cfg);
}

/// Attempts that complete staging at once, one place, and an entry ahead that holds the slot.
fn held_ready() -> Config {
    let objs = vec![obj(B, 1, &[]), obj(B, 1, &[])];
    let keys = vec![key(0, Op::Use, &[read(0)]), key(1, Op::Use, &[read(1)])];
    let mut cfg = Config::new(objs, keys);
    cfg.bg = vec![BgOp::SetField(0)];
    cfg.queue = 2;
    cfg
}

/// L2796 'Places held ready', §7.2 L2230: an attempt whose staging completed keeps its place while
/// it waits ready behind the entry that holds the slot, whatever time that takes, and is never
/// refused or staged again; the next is given the place when the first holder's evaluation ends,
/// before its entry resolves, and holds nothing while it waits (L).
#[test]
fn places_held_ready() {
    holds("held ready", held_ready());
    let mut cfg = held_ready();
    cfg.places = 2;
    cfg.objs.push(obj(B, 1, &[]));
    cfg.keys.push(key(2, Op::Use, &[read(2)]));
    cfg.queue = 3;
    holds("held ready, two places, three keys", cfg);
}

/// An OID that no home holds; the authority may reserve its range to A, or to B, whose home
/// publishes it there.
fn nowhere(to_a: bool) -> Config {
    let objs = vec![obj(Home::Nowhere, 1, &[]).unpublished()];
    let keys = vec![key(0, Op::Use, &[read(0)]), key(1, Op::Use, &[read(0)])];
    let mut cfg = Config::new(objs, keys);
    if to_a {
        cfg.bg = vec![BgOp::RangeToA, BgOp::PublishLocal(0)];
    } else {
        cfg.reserve_b = true;
        cfg.late_publish = bit(0);
    }
    cfg.queue = 2;
    cfg
}

/// L2798 'An OID that no home holds', §7.2 L2255–L2265: every key that declares it is decided once
/// the authority answers, none on a cache of ranges made before its attempt began, none recorded
/// `Rejected(NotYetPublished)` at a revision at which its own home holds an object under the OID,
/// and none that a caller saw published (P, O).
#[test]
fn an_oid_that_no_home_holds() {
    holds("free range, reserved to A", nowhere(true));
    holds("free range, reserved to B", nowhere(false));
    let mut cfg = nowhere(false);
    cfg.authority = Entries::Slow;
    cfg.keys.truncate(1);
    cfg.closes = 1;
    holds("free range, a slow authority and a close", cfg);
    let mut cfg = nowhere(true);
    cfg.rises = 1;
    cfg.authority = Entries::Slow;
    holds("free range to A, a rise, a slow authority", cfg);
    let mut cfg = nowhere(false);
    cfg.rises = 1;
    cfg.elections = 1;
    holds("free range to B, a rise and a change of leader", cfg);
}

/// A key that declares an OID of B under which nothing is published, while B cannot make an entry
/// and a follower answers fetches, and a close of its session.
fn closes_first() -> Config {
    let objs = vec![obj(B, 1, &[]).unpublished()];
    let keys = vec![key(0, Op::Use, &[read(0)])];
    let mut cfg = Config::new(objs, keys);
    cfg.entries[B as usize] = Entries::Never;
    cfg.lagging[B as usize] = true;
    cfg.closes = 1;
    cfg.dups = 1;
    cfg
}

/// L2799 'A session that closes first', §7.2 L2269: the request never runs (Z), and once A has
/// applied the closure the waiting attempt and every retry joined to it are answered
/// `ClosedSession` by an observation at A, though B never makes an entry; the close comes while the
/// key holds a place, while it waits for one or while it awaits publication. Again with an OID
/// that no home holds, while the authority cannot be reached.
#[test]
fn a_session_that_closes_first() {
    holds("closes first", closes_first());
    let mut cfg = closes_first();
    cfg.objs = vec![obj(Home::Nowhere, 1, &[]).unpublished()];
    cfg.authority = Entries::Never;
    holds("closes first, the authority away", cfg);
}

/// L2802 'One attempt of a key at a time': a second delivery while the first is out joins the
/// attempt in progress; one staging, one evaluation; a delivery after the evaluation is answered
/// by a further observation (K, 1).
#[test]
fn one_attempt_of_a_key_at_a_time() {
    let objs = vec![obj(B, 1, &[])];
    let keys = vec![key(0, Op::Use, &[read(0)])];
    let mut cfg = Config::new(objs, keys);
    cfg.dups = 1;
    holds("one key twice", cfg);
}

/// Two keys that declare an OID of B published during the run, behind a follower of B that lags
/// its publication.
fn awaiting(entries: Entries) -> Config {
    let objs = vec![obj(B, 1, &[]).unpublished()];
    let keys = vec![key(0, Op::Use, &[read(0)]), key(1, Op::Use, &[read(0)])];
    let mut cfg = Config::new(objs, keys);
    cfg.late_publish = bit(0);
    cfg.lagging[B as usize] = true;
    cfg.entries[B as usize] = entries;
    cfg.queue = 2;
    cfg
}

/// §1.2 rule 5, §2.3, §7.2 L2248–L2253 and L2287: a key whose declared OID is not published is
/// recorded `Rejected(NotYetPublished)` only on an observation requested after its attempt began,
/// never on a lagging supplier's statement, and is not rejected for an object that its caller saw
/// published (P); a fetch after an answer that showed the OID published names its revision (W);
/// with B's entries slower than the deadline the attempt gives up its place and awaits
/// publication at its position.
#[test]
fn awaiting_publication() {
    holds("awaiting, timely entries", awaiting(Entries::Timely));
    holds("awaiting, slow entries", awaiting(Entries::Slow));
    let mut cfg = awaiting(Entries::Slow);
    cfg.rises = 1;
    cfg.dups = 1;
    holds("awaiting, slow entries, a rise and a second delivery", cfg);
    let mut cfg = awaiting(Entries::Timely);
    cfg.elections = 1;
    cfg.closes = 1;
    cfg.keys[1].session = 1;
    holds("awaiting, a change of leader and a close", cfg);
}

/// L2787 and claim 3, §7.2 L2227: a key declares an object `L` of A, not yet published, whose
/// closure reaches `R` of B; A publishes `L` between the staging and the slot. Step 3 refuses the
/// attempt once, and the retry stages `R` and commits (C); with a change of leader at any point.
#[test]
fn a_closure_that_grows_before_the_slot() {
    let objs = vec![obj(Home::A, 1, &[1]).unpublished(), obj(B, 1, &[])];
    let keys = vec![key(0, Op::Use, &[read(0)])];
    let mut cfg = Config::new(objs, keys);
    cfg.bg = vec![BgOp::PublishLocal(0)];
    holds("grown closure", cfg.clone());
    cfg.elections = 1;
    holds("grown closure, a change of leader", cfg);
}

/// Claim 1, §6.2 'A full queue', §7.2 L2266: one queue position; a key that awaits publication
/// from a home that cannot make an entry gives its position to a key that its home can serve.
fn full_queue() -> Config {
    let objs = vec![obj(B, 1, &[]).unpublished()];
    let keys = vec![key(0, Op::Use, &[read(0)]), key(1, Op::Noop, &[])];
    let mut cfg = Config::new(objs, keys);
    cfg.entries[B as usize] = Entries::Never;
    cfg.lagging[B as usize] = true;
    cfg.queue = 1;
    cfg
}

#[test]
fn three_claims_a_full_queue() {
    holds("a full queue", full_queue());
}

// ----- the faults --------------------------------------------------------------------------------

/// Each staging fault breaks the property it should, with a replayable counterexample.
#[test]
fn every_staging_fault_is_found() {
    let silent_one = || {
        let mut c = silent(true);
        c.keys.remove(1);
        c
    };
    let cases: Vec<(Fault, Config, &str)> = vec![
        (Fault::KeepPastDeadline, chain(Speed::Late), T_),
        (Fault::SlowIsTooBig, chain(Speed::Late), X_),
        // The same refusal for a binding that does not fit is still not on a report (L2790).
        (
            Fault::SlowIsTooBig,
            {
                let mut c = too_big(4);
                c.speed[B as usize] = Speed::Late;
                c.keys.truncate(1);
                c
            },
            X_,
        ),
        (
            Fault::CountTwice,
            {
                let objs = vec![
                    obj(B, 0, &[1, 2]),
                    obj(B, 0, &[3]),
                    obj(B, 0, &[3]),
                    obj(B, 0, &[]),
                ];
                let mut c = Config::new(objs, vec![key(0, Op::Use, &[read(0)])]);
                c.bound = 4;
                c.bundles = [false; 3];
                c
            },
            X_,
        ),
        (Fault::EvaluateEarly, closure_across_homes(), E_),
        (
            Fault::ReEnter,
            {
                let mut c = read_by_field();
                c.bg.truncate(1);
                c
            },
            ONE_,
        ),
        (Fault::FetchReached, read_by_field(), F_),
        (Fault::RefuseUndeclared, read_by_field(), R_),
        (
            Fault::StoreNeedsRead,
            {
                let mut c = too_big(4);
                c.keys = vec![key(0, Op::Store(0), &[])];
                c
            },
            O_,
        ),
        (
            Fault::TestStagesClosure,
            {
                let mut c = too_big(4);
                c.keys = vec![key(0, Op::Use, &[test(0)])];
                c
            },
            X_,
        ),
        (Fault::CacheFree, too_big(4), X_),
        (
            Fault::KeepAcrossAttempts,
            {
                let objs = vec![obj(B, 1, &[]).unpublished(), obj(C, 1, &[])];
                let mut c = Config::new(objs, vec![key(0, Op::Use, &[read(0), read(1)])]);
                c.late_publish = bit(0);
                c.lagging[B as usize] = true;
                c.speed[C as usize] = Speed::Late;
                c
            },
            P_,
        ),
        (Fault::PlaceOutOfOrder, three_in_line(), L_),
        (Fault::SlotInQueueOrder, three_in_line(), S_),
        (Fault::SlotToLater, three_in_line(), S_),
        (
            Fault::NoCoalesce,
            {
                let mut c = Config::new(vec![obj(B, 1, &[])], vec![key(0, Op::Use, &[read(0)])]);
                c.dups = 1;
                c
            },
            K_,
        ),
        (Fault::AnswerServesLater, awaiting(Entries::Slow), P_),
        (Fault::RefuseNotPublished, awaiting(Entries::Timely), R_),
        (Fault::NoShedBound, silent_one(), H_),
        (
            Fault::ShedOnOthers,
            {
                let mut c = silent_one();
                c.rumors = true;
                c
            },
            H_,
        ),
        (Fault::NoShed, silent_one(), H_),
        (
            Fault::ProbesAcrossTerms,
            {
                let mut c = silent_one();
                c.elections = 1;
                c
            },
            H_,
        ),
        (Fault::RefetchAny, awaiting(Entries::Timely), W_),
        (Fault::HoldWhileAwaiting, awaiting(Entries::Slow), T_),
        (Fault::RangeCacheDecides, nowhere(false), P_),
        (Fault::LookupOverOwnState, nowhere(true), P_),
        (
            Fault::KeepRefusedAnswer,
            {
                let mut c = rotation();
                c.keys.remove(0);
                c.rises = 1;
                c
            },
            V_,
        ),
        (
            Fault::ShedOnDeadline,
            {
                let objs = vec![obj(B, 2, &[]).slow(), obj(B, 1, &[])];
                let keys = vec![key(0, Op::Use, &[read(0)]), key(1, Op::Use, &[read(1)])];
                let mut c = Config::new(objs, keys);
                c.probes = true;
                c.queue = 2;
                c
            },
            H_,
        ),
        (Fault::SupplierDecides, awaiting(Entries::Timely), P_),
        (
            Fault::RunAfterClose,
            {
                let mut c = closure_across_homes();
                c.closes = 1;
                c
            },
            Z_,
        ),
        (
            Fault::GrowsUnpublished,
            {
                let objs = vec![obj(Home::A, 1, &[1]).unpublished(), obj(B, 1, &[])];
                Config::new(objs, vec![key(0, Op::Use, &[read(0)])])
            },
            C_,
        ),
        (
            Fault::DeadlineBeforeReplies,
            {
                let mut c = chain(Speed::Timely);
                c.one_attempt = bit(0) | bit(1);
                c
            },
            N_,
        ),
    ];
    for (fault, mut cfg, property) in cases {
        cfg.fault = Some(fault);
        let started = std::time::Instant::now();
        let checker = Staging { cfg }
            .checker()
            .finish_when(HasDiscoveries::AnyOf([property].into_iter().collect()))
            .spawn_bfs()
            .join();
        let path = checker.discovery(property);
        assert!(
            path.is_some(),
            "{fault:?} must break {property}; found {:?}",
            checker.discoveries().keys()
        );
        eprintln!(
            "{fault:?}: {property} broken in {} steps ({} states, {:.1?})",
            path.expect("a counterexample").into_actions().len(),
            checker.unique_state_count(),
            started.elapsed()
        );
    }
}

/// The faults that break progress: each yields a fair component that leaves an owed key
/// undecided (L2841 also breaks no safety property: it is a fault of the assertion).
#[test]
fn the_progress_faults_are_found() {
    let cases: Vec<(Fault, Config)> = vec![
        (Fault::OwedWhenLate, chain(Speed::Late)),
        (Fault::RefuseUndeclared, read_by_field()),
        (Fault::RefuseWhenFull, silent(false)),
        (Fault::DeadlineEndsReady, held_ready()),
        (Fault::KeepAfterClose, closes_first()),
        (Fault::ParkedKeepsPosition, full_queue()),
        (Fault::KeepPastDeadline, silent(false)),
    ];
    for (fault, mut cfg) in cases {
        cfg.fault = Some(fault);
        let started = std::time::Instant::now();
        if fault == Fault::OwedWhenLate {
            let found = safety(cfg.clone());
            assert!(
                found.broken.is_empty(),
                "{fault:?}: no safety property breaks: {:?}",
                found.broken
            );
        }
        let p = progress(&Staging { cfg });
        assert!(
            !p.stuck.is_empty(),
            "{fault:?}: the progress check must find an owed key left undecided ({} states)",
            p.states
        );
        eprintln!(
            "{fault:?}: {} fair component(s) among {} states leave a key undecided ({:.1?})",
            p.stuck.len(),
            p.states,
            started.elapsed()
        );
    }
}

/// L2777: a variant for each dependency that the staging model leans on, in which its assumption
/// fails, and the guarantee that falls with it: the decision of an OID that no home holds (P) when
/// a reservation is given out again, and row 1 for the keys behind a silent supplier when the
/// timer stops.
#[test]
fn the_dependency_variants_show_what_falls() {
    let mut cfg = nowhere(false);
    cfg.objs[0].published = true;
    cfg.late_publish = 0;
    cfg.reserve_b = false;
    cfg.fault = Some(Fault::ReservationGivenAgain);
    let checker = Staging { cfg }
        .checker()
        .finish_when(HasDiscoveries::AnyOf([P_].into_iter().collect()))
        .spawn_bfs()
        .join();
    assert!(
        checker.discovery(P_).is_some(),
        "a reservation given again must break {P_}"
    );
    let mut cfg = silent(false);
    cfg.fault = Some(Fault::TimerStops);
    let p = progress(&Staging { cfg });
    assert!(
        !p.stuck.is_empty(),
        "a stopped timer must leave a key behind a silent one undecided"
    );
    eprintln!(
        "the dependency variants: {P_} falls; progress falls ({} states)",
        p.states
    );
}
