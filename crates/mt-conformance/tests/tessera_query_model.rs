//! The executable model of TESSERA §7.8's queries with declared dependencies (L2810) and of the
//! joined query after a publication (L2811), with the deliberate faults of §7.8 that concern them,
//! on `stateright` (slice tessera-query-model; TM5, the branch's decision T27), beside the staging
//! model `tessera_staging_model.rs`, whose header leaves these cases to this one. Written from the
//! specification alone, never from the implementation.
//!
//! # What is modelled
//!
//! One staging home A, whose leader serves one query key (§2.3 'Coalesced lookups': the timeline,
//! the home, the caller and the digest of the query), and two or three deliveries of that query
//! from one caller, each arriving at any point; a retry is a new invocation (§2.3). The query
//! declares an object X and a second dependency Y at a supplier C that answers when it is
//! released, at any point (§7.2 L2331: "a second dependency at a supplier held back"). It either
//! tests X's flag (§7.2 L2331: "asks whether X ... is deeply immutable") or returns a local
//! constant and never consults X (§7.2 L2337). X is declared for reading in some configurations
//! and for testing alone in others (§1.2 rule 2). X is of another home B, or of A itself (§7.2
//! L2318).
//!
//! The events, each of its own: a delivery's arrival, which joins the query key's attempt in
//! progress or becomes it (§6.2, 'One attempt of a key in staging and admission'); the start of an
//! attempt's staging; the reply to the fetch of X, from B's leader or from a follower that lags
//! B's publication — X's closure, or its size and flag where it is declared for testing; X's size
//! where its closure does not fit the staged-byte bound, which ends the attempt with
//! `LimitExceeded(stagedBytes)`; or a statement that nothing is published under X, which sends the
//! attempt to await an observation of publication (§1.2 rules 5 and 6); C's reply; A's request for
//! an observation of publication sent to B, B's observation (an entry of B), and its answer at A
//! (§2.3, 'Observations of publication'); after an answer that shows X published, a fetch that
//! names the answer's revision; the staging deadline, where C may be silent; the evaluation in the
//! slot, whose result is X's flag or the constant, or the failure `NotYetPublished` where it tests
//! X on the fact that nothing was published; the entry it proposes — the `StrictObservation` of a
//! result, or the `NoOp` in its place for a failure (§2.3, 'A failure is ordered as a result is') —
//! and its commit, after which the leader answers the members that the evaluation may serve and
//! makes the earliest of the rest the next attempt of the query key, staged afresh (§6.2, 'What an
//! evaluation of a query serves', 'What remains of a group'); B's publication of X, a small deeply
//! immutable object or, in some configurations, a small root that references a closure larger than
//! the staged-byte bound (§7.2 L2337); the caller's learning that the publication committed; and,
//! for X of A, the replacement of A's leader cut off from its voters, the publication of X by the
//! new leader, and the deposed leader's stepping down (§7.2 L2318). A's log is a single committed
//! log of the query's entries.
//!
//! # What is checked
//!
//! In every reachable state (`stateright`'s breadth-first search), each a property of its own:
//!
//! - **(Q)** every answer of a delivery is the query's result at a point inside its invocation
//!   (L2810; §2.3): `true` only of X published and fitting, the constant only while the binding
//!   fits at some point of the invocation, `NotYetPublished` only of X not published when the
//!   delivery was invoked, naming an observation of B made after it was invoked, and
//!   `Unavailable(LimitExceeded(stagedBytes))` only of X published with a closure too large;
//! - **(S)** a caller that saw X's publication commit is never told that X is not yet published
//!   (L2874's and §7.2 L2322's counterexamples);
//! - **(T)** with healthy suppliers, every delivery invoked after the publication completed is
//!   answered as a fresh attempt would answer it: `true`, the constant, or, where X's closure no
//!   longer fits, `Unavailable(LimitExceeded(stagedBytes))` (L2811, its second and fifth clauses);
//! - **(F)** no delivery is answered, with a result or a failure, from an attempt that relied on a
//!   fact that nothing was published whose request was sent before the delivery arrived — its
//!   evaluation used the fact (the flag test), or its admission rested on it (X declared for
//!   reading) (L2811, its fourth clause; §6.2; §1.2 rule 5, 'Nothing else serves');
//! - **(E)** no delivery is answered by an evaluation made before it arrived (§2.3, §6.2; L2843);
//! - **(G)** an evaluation answers every member that it may serve: one received before it, on
//!   whose arrival no fact that the attempt relied on was requested — so a fact about X declared
//!   for testing alone, which counts one fact charge either way, keeps no delivery from it (§6.2,
//!   'How a joined attempt is answered'; §7.2 L2342: "one evaluation must answer both");
//! - **(N)** a failure logs no observation, and is answered only once the `NoOp` proposed in its
//!   observation's place has committed; a result only once its observation has (L2811, its third
//!   clause; §1.1.4; §2.3);
//! - **(L)** every delivery is answered by the first attempt of its query key whose staging began
//!   after it arrived, at the latest (L2811, its last clause; §6.2, 'What remains of a group');
//! - **(R)** every attempt is staged afresh: what it holds was fetched by it, or answered on a
//!   request sent after its staging began (L2810; §1.2 rule 3: "nothing is carried from one
//!   attempt of a key to the next"; rule 5);
//! - **(K)** one attempt of the query key in progress at a time (§6.2; L2809);
//! - **(1)** an attempt is evaluated at most once, and a delivery answered once (L2809).
//!
//! The clauses of L2811 that a failure "serves a joined delivery only on the rule that a result
//! does" are (F), (E) and (G), which read a failure's `NoOp` as they read a result's observation.
//! And **progress**, over the reachable graph that the same model enumerates: in every strongly
//! connected component of the graph restricted to the states in which a delivery is unanswered,
//! some fair action enabled throughout is never taken inside, so no weakly fair behaviour leaves a
//! delivery unanswered for ever (exact under weak fairness). Witnesses (`stateright`'s `sometimes`)
//! show that each configuration reaches the cases of §7.2 that it is for: Q2 joined to Q1, Q1
//! failing `NotYetPublished` and Q2 answered `true` by the next attempt (L2331); Q2 joined to Q1,
//! Q1 answered the constant and Q2 `LimitExceeded(stagedBytes)` (L2337); Q2 joined after the
//! request and the publication and answered the constant by Q1's evaluation (L2342's repeat); one
//! evaluation answering every delivery with `true` and one observation, or with the failure and
//! one `NoOp` (L2331's repeats, L2330); a caller that saw X committed, failed by a deposed leader
//! and told `Unavailable` (L2318); `Unavailable(UnstagedDependency)` answering a group alike
//! (L2330); a next attempt staged afresh. `every_configuration_holds` checks every combination of
//! the model's switches.
//!
//! # Fairness and dependencies, published (§7.8, L2784–L2788, L2813)
//!
//! **Fairness.** These are weakly fair: every step of A's leader (the start of staging, the
//! request for an observation, the evaluation, the commit of its entry, a deposed leader's
//! stepping down); the reply of B's leader to a fetch of X; C's reply, except where a
//! configuration makes C silent, where the staging deadline is fair in its place; B's observation
//! and its answer (B can make entries: its row 1 of §2.5 holds). Not assumed, and bounded in
//! number by each configuration, so that leadership and resources are stable after the last of
//! them (the point that L2784 asks to publish): a delivery's arrival, a lagging follower's reply,
//! a silent C's reply, B's publication, the caller's learning of it, and the replacement of A's
//! leader. No premise says that a delivery is answered or a key admitted (L2784): the model
//! asserts it. The staging deadline and the retry delays are the profile's (§1.3); the model has
//! no clock. A deadline is an event that comes, where C may be silent, while C's reply is
//! outstanding; elsewhere every reply comes inside it ("with healthy suppliers", L2811), which is
//! the dependency of row 1, stated per configuration and never assumed where a case makes a
//! supplier silent (L2813). A retry is a further delivery, which can come at any time.
//!
//! **Dependencies, as assumptions** (L2786, by name). The identity authority plays no part: X's
//! home is known, and no ID is allocated. The directory names one group for each home, and a
//! caller's delivery reaches A's leader, or, after it has been cut off, the deposed leader to which
//! its channel is still open (§7.2 L2318). A voter's storage keeps what it acknowledged: A's log is
//! a single committed log, and an entry of a deposed leader never commits. The old lineage is
//! fenced: there is one lineage and one timeline, so rule 4 has nothing to refuse. The timer's
//! rate bound plays no part (a deadline is an event), nor does the journal. Every message and
//! statement is attributed to its true sender and role (machine trust, §6.5; L2788): the answer of
//! an observation comes from B's leader on a secure channel, and a supplier's statement that
//! nothing is published decides nothing. A replica answers from its applied state, and a lagging
//! follower's state can be behind B's leader. `the_dependency_variant_shows_what_falls` runs the
//! variant in which machine trust fails (an answer taken for B's leader's that a lagging follower
//! gave) and shows (S) falling with it.
//!
//! # Not modelled
//!
//! Staging places, the attempt queue and its bound (a shed query, a full queue), and other keys
//! at A (the staging model's); Raft, readiness and sessions (the 0a model's); several OIDs of one
//! home in a request, the bound `k` and the rounds of §2.3; the closure of X member by member, its
//! bundles and omissions (X's closure is fetched or reported in one reply); the staging deadline
//! where C answers (B's replies and observations come inside it), and so an attempt that awaits
//! publication past its deadline and is staged again with its answers (§1.2 rule 5: one pass to
//! an attempt here); a rise of the floor and the cache; deletion, so a published object stays
//! published and the refusal for size is final; lookups at the identity authority (an OID of no
//! home); home batches (`maxBatch > 1`), under which a batch's entry confirms a failing query in
//! place of its `NoOp`; a query that stops with `MutationRequiresRequest`, `UndeclaredRead` or
//! `CrossHomeQuery`, and the other two queries of §7.2 L2320 (their failures are ordered by the
//! same `NoOp` as `NotYetPublished`); `ObjectGone` and spent OIDs; the log-free path of §2.1.
//! For X of A the query is the flag test with nothing of X's closure in other homes, and a
//! delivery after the deposed leader steps down is answered as a follower answers it.
//!
//! # Deliberate faults
//!
//! Each [`Fault`] is a switch; `every_query_fault_is_found` finds a counterexample with each,
//! naming the properties it breaks: L2874, L2875 (with §7.2 L2342's leader), L2873's query half,
//! §7.2 L2322's leader that answers a failure without a `NoOp`, L2857, L2843 and L2858 as they
//! concern a query key, and two seeded defects of the clauses of L2811 (a failure logged as an
//! observation; a fact about an object declared for testing alone counted for admission);
//! `the_progress_fault_is_found` finds L2886's, as it concerns a query key, by the progress check
//! alone. `the_noop_orders_what_a_home_reads_of_itself` shows that the leader of §7.2 L2322 breaks
//! only (N) where X is of another home: the failure rests on B's observation, made after the
//! delivery arrived, and the `NoOp` orders what the evaluation read of A itself.

use std::collections::hash_map::DefaultHasher;
use std::collections::{HashMap, HashSet, VecDeque};
use std::hash::{Hash, Hasher};

use stateright::{Checker, HasDiscoveries, Model, Property};

const fn bit(n: u8) -> u16 {
    1 << n
}

const PQ: u32 = 1;
const PS: u32 = 1 << 1;
const PT: u32 = 1 << 2;
const PF: u32 = 1 << 3;
const PE: u32 = 1 << 4;
const PG: u32 = 1 << 5;
const PN: u32 = 1 << 6;
const PL: u32 = 1 << 7;
const PR: u32 = 1 << 8;
const P1: u32 = 1 << 9;

const Q_: &str = "(Q) an answer is ordered inside its invocation";
const S_: &str = "(S) a caller that saw X published is not told it is not yet published";
const T_: &str = "(T) with healthy suppliers, a delivery after the publication is answered fresh";
const F_: &str = "(F) no member served on a fact that nothing is published, requested before it";
const E_: &str = "(E) no delivery answered by an evaluation made before it arrived";
const G_: &str = "(G) an evaluation answers every member that it may serve";
const N_: &str = "(N) a failure logs no observation and is answered after its NoOp commits";
const L_: &str = "(L) answered by the first attempt staged after it arrived, at the latest";
const R_: &str = "(R) every attempt staged afresh";
const K_: &str = "(K) one attempt of a query key at a time";
const ONE_: &str = "(1) one evaluation for an attempt, one answer for a delivery";

const W_L2331: &str = "witness: Q2 joins Q1, Q1 fails NotYetPublished, the next attempt true";
const W_L2337: &str = "witness: Q2 joins Q1, Q1 returns the constant, the next LimitExceeded";
const W_L2342: &str =
    "witness: Q2 joins after the request and the publication, served the constant";
const W_BOTH_TRUE: &str = "witness: one evaluation answers every delivery true, one observation";
const W_BOTH_FAIL: &str = "witness: one evaluation fails every delivery, one NoOp";
const W_ONE_EVAL: &str = "witness: one evaluation answers every delivery";
const W_AFRESH: &str = "witness: a next attempt of the query key, staged afresh";
const W_UNSTAGED: &str = "witness: a delivery answered Unavailable(UnstagedDependency)";
const W_L2318: &str =
    "witness: a caller that saw X committed, failed by a deposed leader, told Unavailable";

/// Where X lies (§1.1.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum XHome {
    /// Another home, B, whose leader observes X's publication (§7.2 L2331).
    B,
    /// The query's own home, A: read from A's applied state at the serialization point, nothing
    /// staged (§1.2 rule 5, 'An object of the turn's own home'; §7.2 L2318).
    A,
}

/// A declaration's kind (§1.2 rule 2).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Kind {
    Read,
    Test,
}

/// What the query does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Query {
    /// Asks whether X is deeply immutable: tests X's flag, and so uses X's fact (§7.2 L2331;
    /// §1.2 rule 5, 'Staged facts').
    TestsX,
    /// Returns a local constant and never consults X (§7.2 L2337).
    Constant,
}

/// A deliberate fault of §7.8 (L2823 on) or of a clause of L2811, each a switch.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Fault {
    /// L2874: a joined delivery answered from an evaluation that used a fact that nothing was yet
    /// published, requested before the delivery arrived — the leader ignores the facts that the
    /// evaluation used, and keeps only the rule for admission.
    ServeOnUsedFact,
    /// L2875, and §7.2 L2342's "leader that counts only the facts that the evaluator consulted":
    /// a joined delivery answered from an attempt whose binding fit only because such a fact gave
    /// X's declared closure no members. One leader shows both: the leader ignores admission.
    OnlyConsultedFacts,
    /// L2873, its query half: two attempts of one query key staged and evaluated at once (a
    /// delivery while an attempt is in progress becomes an attempt of its own).
    TwoAttempts,
    /// §7.2 L2322: a leader that answers a failure without a `NoOp` (at its evaluation).
    FailWithoutNoOp,
    /// L2857, as it concerns a query key: the next attempt keeps what the attempt before it
    /// staged, and the leader takes it for its own.
    KeepAcrossAttempts,
    /// L2843, as it concerns a query key: a member received after the evaluation answered by its
    /// entry.
    AnswerLateMember,
    /// L2858: a query's retry ordered at an earlier attempt's position: a delivery that arrives
    /// with no attempt in progress answered from the query key's last evaluation.
    RetryAtEarlierPosition,
    /// L2811, its third clause (§1.1.4, §2.3): a failure logged as a `StrictObservation`.
    LogFailure,
    /// L2811 and §7.2 L2342, conversely: a fact about X declared for testing alone counted as one
    /// that admission rests on, so that one evaluation no longer answers both deliveries.
    TestFactRelied,
    /// L2886, as it concerns a query key: the members that an evaluation could not serve left to
    /// wait for a further delivery (a retry that is never answered unless its caller sends
    /// another).
    NoNextAttempt,
    // The variant in which a dependency's assumption fails (§7.8, L2786: "one variant in which the
    // assumption fails, to show which guarantee falls with it"); no fault of the home.
    /// Machine trust fails (L2788, §6.5): the answer of an observation that A takes for B's
    /// leader's comes from a follower whose applied state lags X's publication. (S) falls with it.
    AnswerFromFollower,
}

#[derive(Clone, Debug)]
struct Config {
    x_home: XHome,
    kind: Kind,
    query: Query,
    /// Once published, X roots a closure larger than the staged-byte bound (§7.2 L2337: "a small
    /// deeply immutable root that references an existing deeply immutable closure larger than the
    /// staged-byte bound").
    big: bool,
    /// X is published at its home from the start.
    published: bool,
    /// X may be published during the run.
    publishes: bool,
    /// The deliveries of the query (a retry is a further delivery, §2.3).
    deliveries: u8,
    /// B has a follower that answers fetches and can lag B's publication (§7.2 L2302).
    lagging: bool,
    /// C may never answer, and the staging deadline may pass while its reply is outstanding.
    silent_c: bool,
    /// A's leader may be cut off from its voters and replaced (§7.2 L2318).
    depose: bool,
    fault: Option<Fault>,
}

impl Config {
    /// §7.2 L2331's case, and its relatives: X of B, small, published during the run, two
    /// deliveries, healthy suppliers.
    fn new(query: Query, kind: Kind) -> Config {
        Config {
            x_home: XHome::B,
            kind,
            query,
            big: false,
            published: false,
            publishes: true,
            deliveries: 2,
            lagging: false,
            silent_c: false,
            depose: false,
            fault: None,
        }
    }
}

/// What a delivery is answered (§2.3, §1.1.4).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Response {
    /// The flag test's result: X is deeply immutable.
    True,
    /// The query's local constant.
    Constant,
    /// The failure `NotYetPublished`, naming X, its home, and the revision of the fact: B's
    /// observation of publication numbered `obs` (from 1), or, for X of A (`obs` 0), A's state at
    /// the serialization point.
    NotYetPublished { obs: u8 },
    /// `Unavailable(LimitExceeded(stagedBytes))` (§2.3; §1.2 rule 6).
    TooBig,
    /// `Unavailable(UnstagedDependency)` (§2.3; §1.2 rule 3).
    Unstaged,
    /// `Unavailable`: the entry did not commit under the leader that evaluated it (§2.3), or the
    /// answer of a leader that has stepped down.
    Unavailable,
}

impl Response {
    fn failure(self) -> bool {
        matches!(self, Response::NotYetPublished { .. })
    }

    /// A result or a failure: what an evaluation answers.
    fn evaluated(self) -> bool {
        matches!(
            self,
            Response::True | Response::Constant | Response::NotYetPublished { .. }
        )
    }
}

/// The checker's record of a delivery, kept apart from the leader's: the world at its invocation,
/// and its answer. Invocation and arrival at A are one event (a delay between them would only
/// widen the window in which an answer may be ordered).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
struct Delivery {
    sent: bool,
    /// X's publication had committed at its home when the delivery was invoked.
    pub_before: bool,
    /// Its caller had learned that the publication committed.
    learned: bool,
    /// Requests for observations that A had sent, observations that B had made, and evaluations
    /// that A had made, before it arrived.
    reqs_before: u8,
    obs_before: u8,
    evals_before: u8,
    /// It joined an attempt in progress on arrival.
    joined: bool,
    /// The evaluation of the attempt that answered it (its number, 0 for none), and what that
    /// evaluation found, whatever the delivery was answered.
    by: u8,
    eval_out: Option<Response>,
    answer: Option<Response>,
}

/// What an attempt holds of X.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum XSt {
    /// Nothing: its staging has not begun, or X is of A (nothing of it is staged, §1.2 rule 5).
    None,
    /// A fetch of X outstanding; `named` where it names the revision of an answer that showed X
    /// published, so that only a supplier at or above it answers (§1.2 rule 5, 'After an answer
    /// shows an OID published').
    Fetch { named: bool },
    /// A supplier stated that nothing is published under X: the attempt awaits an observation of
    /// publication at B (§1.2 rule 5, 'When an attempt comes to wait'); the statement decides
    /// nothing ('Nothing else serves').
    Await,
    /// Staged as a fact, at one fact charge (rule 6): nothing published under X at B's
    /// observation `obs`, which answered A's request `req` (rule 5, 'By an observation of
    /// publication at its home').
    NotPub { req: u8, obs: u8 },
    /// Staged by the attempt `by`: X's closure (declared for reading) or its size and flag
    /// (declared for testing, a fetch of limit zero).
    Staged { by: u8 },
}

/// What an attempt holds of Y, at the held-back supplier C.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum YSt {
    None,
    Fetch,
    Staged { by: u8 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Phase {
    /// Accepted, its staging not yet begun.
    Queued,
    /// Staging, or staged and ready for the slot.
    Staging,
    /// Evaluated: its entry proposed and unresolved (or, under `FailWithoutNoOp`, answered).
    Proposed,
    /// Its members wait for a further delivery (only under `NoNextAttempt`).
    Idle,
}

/// A member of the group of the query key's attempt in progress, as the leader keeps it (§6.2,
/// 'What a member keeps'; 'The leader knows when each member arrived and when each request was
/// sent').
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct Member {
    d: u8,
    /// The requests for observations that the leader had sent when it arrived.
    reqs_before: u8,
    /// It arrived after the attempt's evaluation.
    late: bool,
}

/// An attempt of the query key, with the deliveries joined to it (§6.2).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct Att {
    id: u8,
    members: Vec<Member>,
    phase: Phase,
    x: XSt,
    y: YSt,
    /// The requests sent before its staging began.
    reqs_at_begin: u8,
    /// The checker's: the deliveries sent when its staging began (L2811, its last clause).
    began_after: u16,
    /// The number of its evaluation among A's, from 1; 0 before it is evaluated.
    eval_seq: u8,
    /// What its evaluation found, held until its entry has committed.
    out: Option<Response>,
    /// Begun with what the attempt before it staged (only under `KeepAcrossAttempts`).
    carried: bool,
}

/// A record of A's log for the query: the `StrictObservation` of a result, or the `NoOp` in its
/// place (§2.1, §2.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Rec {
    Obs(Response),
    NoOp,
}

/// A's request for observations of publication outstanding at B (§2.3: one at a time from a
/// staging home): its number, the attempts it names, and B's observation once made.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct Req {
    n: u8,
    names: u16,
    /// The observation's number, and whether it found X published.
    obs: Option<(u8, bool)>,
}

/// A's leader's memory, lost when it steps down (§1.2 rule 8).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct Leader {
    atts: Vec<Att>,
    /// The one unresolved state-dependent entry of A (§1.2, serialized admission): its attempt
    /// and its record.
    pending: Option<(u8, Rec)>,
    req: Option<Req>,
    /// Requests sent, and attempts made, so far.
    reqs: u8,
    ids: u8,
    /// For X of A: X is published in this leader's applied state.
    x_applied: bool,
    /// Cut off from its voters and replaced; its entries no longer commit.
    deposed: bool,
    /// It has learned so, and answers as a follower.
    stepped: bool,
    /// The query key's last evaluated attempt (kept only under `RetryAtEarlierPosition`).
    last: Option<Box<Att>>,
}

/// The other homes, the caller, and A's evaluations: the world against which answers are judged.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct World {
    /// X's publication has committed at its home.
    x_pub: bool,
    /// The caller has learned that it committed.
    learned: bool,
    /// B's observations of publication made so far, and those that found X published (by bit).
    obs: u8,
    obs_pub: u16,
    /// A's evaluations made so far, by any leader.
    evals: u8,
    /// Next attempts made of the members that an evaluation could not serve.
    afresh: u8,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct State {
    ld: Leader,
    world: World,
    ds: Vec<Delivery>,
    /// A's committed log of the query's entries: the attempt and its record.
    log: Vec<(u8, Rec)>,
    broke: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Action {
    /// A delivery of the query arrives at A.
    Deliver(u8),
    /// The attempt's staging begins: its fetches are sent.
    Begin(u8),
    /// A reply to the attempt's fetch of X; `lagger` where a follower that lags B answers.
    ReplyX { att: u8, lagger: bool },
    /// C's reply to the fetch of Y (the supplier released).
    ReplyY(u8),
    /// A sends B a request for an observation of publication.
    Request,
    /// B's leader makes the observation, an entry of B.
    Observe,
    /// The answer comes, as B's leader's, from a follower that lags (only under
    /// `AnswerFromFollower`).
    ObserveStale,
    /// The observation's answer arrives at A.
    Answer,
    /// The attempt's staging deadline passes with C's reply outstanding.
    Deadline(u8),
    /// The attempt is evaluated in the slot.
    Evaluate(u8),
    /// The entry commits and is applied; the members it serves are answered.
    Commit,
    /// X is published at its home.
    Publish,
    /// The caller learns that the publication committed.
    Learn,
    /// A's leader is cut off from its voters, and a new leader takes over (§7.2 L2318).
    Depose,
    /// The deposed leader learns so: what it holds is answered `Unavailable`.
    StepDown,
}

struct Queries {
    cfg: Config,
}

impl Queries {
    fn fault(&self, f: Fault) -> bool {
        self.cfg.fault == Some(f)
    }

    /// X's closure, once published, does not fit the staged-byte bound (§1.2 rule 6). Declared
    /// for testing alone, X counts one fact charge whatever it reaches.
    fn too_big(&self) -> bool {
        self.cfg.kind == Kind::Read && self.cfg.big
    }

    /// Every supplier answers and the leader stays (L2811: "with healthy suppliers").
    fn healthy(&self) -> bool {
        !self.cfg.silent_c && !self.cfg.depose
    }

    /// What a fresh attempt answers once X is published (L2811).
    fn fresh(&self) -> Response {
        if self.too_big() {
            Response::TooBig
        } else {
            match self.cfg.query {
                Query::TestsX => Response::True,
                Query::Constant => Response::Constant,
            }
        }
    }

    fn at(s: &State, id: u8) -> usize {
        s.ld.atts
            .iter()
            .position(|a| a.id == id)
            .expect("an attempt in progress")
    }

    /// Ready for the slot: everything declared is staged or answered for (§1.2 rules 1 and 3).
    fn ready(&self, a: &Att) -> bool {
        let x = match self.cfg.x_home {
            XHome::B => matches!(a.x, XSt::Staged { .. } | XSt::NotPub { .. }),
            XHome::A => true,
        };
        a.phase == Phase::Staging && x && matches!(a.y, YSt::Staged { .. })
    }

    /// The rule of §6.2 'What an evaluation of a query serves', read on the checker's history:
    /// every fact that nothing is published on which the attempt relied — its evaluation used it
    /// (the flag test), or its admission rested on it (X declared for reading: the fact gave X's
    /// closure no members) — was requested after the delivery arrived. A fact about X declared
    /// for testing alone and never tested counts one fact charge either way, and is not relied on.
    fn fresh_for(&self, a: &Att, rec: &Delivery) -> bool {
        match a.x {
            XSt::NotPub { req, .. }
                if self.cfg.query == Query::TestsX || self.cfg.kind == Kind::Read =>
            {
                req > rec.reqs_before
            }
            _ => true,
        }
    }

    /// The checker's: the evaluation of `a` may serve the delivery `d` (G).
    fn may_serve(&self, s: &State, a: &Att, d: u8) -> bool {
        let rec = &s.ds[usize::from(d)];
        rec.evals_before < a.eval_seq && self.fresh_for(a, rec)
    }

    /// The leader's: whether the evaluation of `a` serves the member `m` (§6.2), on its own
    /// records of when each member arrived and when each request was sent.
    fn serves(&self, a: &Att, m: &Member) -> bool {
        if m.late && !self.fault(Fault::AnswerLateMember) {
            return false;
        }
        if a.carried {
            return true;
        }
        let XSt::NotPub { req, .. } = a.x else {
            return true;
        };
        let used = self.cfg.query == Query::TestsX && !self.fault(Fault::ServeOnUsedFact);
        let rests = match self.cfg.kind {
            Kind::Read => !self.fault(Fault::OnlyConsultedFacts),
            Kind::Test => self.fault(Fault::TestFactRelied),
        };
        !(used || rests) || req > m.reqs_before
    }

    /// The checker's (Q): the answer is the query's result at some point between the delivery's
    /// invocation and now. X's publication happens once and is never undone (no deletion), so the
    /// window holds X unpublished if it was unpublished at the invocation, and X published if it
    /// is published now.
    fn ordered(&self, s: &State, rec: &Delivery, r: Response) -> bool {
        match r {
            Response::True => s.world.x_pub && !self.too_big(),
            Response::Constant => !self.too_big() || !rec.pub_before,
            Response::NotYetPublished { obs } => {
                !rec.pub_before
                    && match self.cfg.x_home {
                        XHome::B => obs > rec.obs_before && s.world.obs_pub & bit(obs) == 0,
                        XHome::A => obs == 0,
                    }
            }
            Response::TooBig => self.too_big() && s.world.x_pub,
            Response::Unstaged | Response::Unavailable => true,
        }
    }

    /// Answers the delivery `d`, from the evaluation of `from` where it is the evaluation's
    /// answer, and checks the answer.
    fn respond(&self, s: &mut State, d: u8, r: Response, from: Option<&Att>) {
        let rec = s.ds[usize::from(d)].clone();
        if rec.answer.is_some() {
            s.broke |= P1;
        }
        if !self.ordered(s, &rec, r) {
            s.broke |= PQ;
        }
        if rec.learned && r.failure() {
            s.broke |= PS;
        }
        if self.healthy() && rec.pub_before && r != self.fresh() {
            s.broke |= PT;
        }
        if let Some(a) = from {
            s.ds[usize::from(d)].by = a.eval_seq;
            s.ds[usize::from(d)].eval_out = a.out;
            if !self.fresh_for(a, &rec) {
                s.broke |= PF;
            }
            if a.eval_seq <= rec.evals_before {
                s.broke |= PE;
            }
            let logged = s.log.iter().any(|&(id, entry)| {
                id == a.id
                    && match entry {
                        Rec::NoOp => r.failure(),
                        Rec::Obs(o) => o == r && !r.failure(),
                    }
            });
            if !logged {
                s.broke |= PN;
            }
        }
        s.ds[usize::from(d)].answer = Some(r);
    }

    /// The checker's (L), as the attempt `a` ends: every delivery that arrived before its staging
    /// began has been answered.
    fn ended(&self, s: &mut State, a: &Att) {
        for d in 0..s.ds.len() as u8 {
            if a.began_after & bit(d) != 0 && s.ds[usize::from(d)].answer.is_none() {
                s.broke |= PL;
            }
        }
    }

    /// A new attempt in progress of the query key, its staging not begun.
    fn attempt(&self, s: &mut State, members: Vec<Member>) -> Att {
        s.ld.ids += 1;
        Att {
            id: s.ld.ids,
            members,
            phase: Phase::Queued,
            x: XSt::None,
            y: YSt::None,
            reqs_at_begin: 0,
            began_after: 0,
            eval_seq: 0,
            out: None,
            carried: false,
        }
    }

    /// The attempt ends unevaluated, or refused: each member is answered as it is (§6.2, 'How a
    /// joined attempt is answered': "the same `Unavailable` for a query").
    fn refuse(&self, s: &mut State, id: u8, r: Response) {
        let a = s.ld.atts.remove(Self::at(s, id));
        for m in &a.members {
            self.respond(s, m.d, r, None);
        }
        self.ended(s, &a);
    }

    /// The attempt's evaluation answers the members that it serves; the earliest of the others
    /// becomes the next attempt in progress, staged afresh (§6.2, 'What remains of a group').
    fn serve(&self, s: &mut State, id: u8) {
        let a = s.ld.atts.remove(Self::at(s, id));
        let out = a.out.expect("an evaluated attempt");
        let (served, rest): (Vec<Member>, Vec<Member>) =
            a.members.iter().cloned().partition(|m| self.serves(&a, m));
        for m in &served {
            self.respond(s, m.d, out, Some(&a));
        }
        for m in &rest {
            if self.may_serve(s, &a, m.d) {
                s.broke |= PG;
            }
        }
        if !rest.is_empty() {
            let members = rest
                .into_iter()
                .map(|m| Member { late: false, ..m })
                .collect();
            let mut next = self.attempt(s, members);
            if self.fault(Fault::KeepAcrossAttempts) {
                next.x = a.x;
                next.y = a.y;
                next.carried = true;
            }
            if self.fault(Fault::NoNextAttempt) {
                next.phase = Phase::Idle;
            }
            s.world.afresh += 1;
            s.ld.atts.push(next);
        }
        self.ended(s, &a);
        if self.fault(Fault::RetryAtEarlierPosition) {
            s.ld.last = Some(Box::new(a));
        }
    }
}

impl Model for Queries {
    type State = State;
    type Action = Action;

    fn init_states(&self) -> Vec<State> {
        let c = &self.cfg;
        vec![State {
            ld: Leader {
                atts: Vec::new(),
                pending: None,
                req: None,
                reqs: 0,
                ids: 0,
                x_applied: c.published && c.x_home == XHome::A,
                deposed: false,
                stepped: false,
                last: None,
            },
            world: World {
                x_pub: c.published,
                learned: c.published,
                obs: 0,
                obs_pub: 0,
                evals: 0,
                afresh: 0,
            },
            ds: vec![Delivery::default(); usize::from(c.deliveries)],
            log: Vec::new(),
            broke: 0,
        }]
    }

    fn actions(&self, s: &State, out: &mut Vec<Action>) {
        let c = &self.cfg;
        // Deliveries of one caller's query are alike: they are sent in their order.
        if let Some(d) = s.ds.iter().position(|d| !d.sent) {
            out.push(Action::Deliver(d as u8));
        }
        if !s.ld.stepped {
            for a in &s.ld.atts {
                match a.phase {
                    Phase::Queued => out.push(Action::Begin(a.id)),
                    Phase::Staging => {
                        if let XSt::Fetch { named } = a.x {
                            out.push(Action::ReplyX {
                                att: a.id,
                                lagger: false,
                            });
                            if c.lagging && !named && s.world.x_pub {
                                out.push(Action::ReplyX {
                                    att: a.id,
                                    lagger: true,
                                });
                            }
                        }
                        if a.y == YSt::Fetch {
                            out.push(Action::ReplyY(a.id));
                            if c.silent_c {
                                out.push(Action::Deadline(a.id));
                            }
                        }
                        if self.ready(a) && s.ld.pending.is_none() {
                            out.push(Action::Evaluate(a.id));
                        }
                    }
                    Phase::Proposed | Phase::Idle => {}
                }
            }
            if s.ld.req.is_none() && s.ld.atts.iter().any(|a| a.x == XSt::Await) {
                out.push(Action::Request);
            }
            if s.ld.pending.is_some() && !s.ld.deposed {
                out.push(Action::Commit);
            }
        }
        match &s.ld.req {
            Some(Req { obs: None, .. }) => {
                out.push(Action::Observe);
                if self.fault(Fault::AnswerFromFollower) && s.world.x_pub {
                    out.push(Action::ObserveStale);
                }
            }
            Some(Req { obs: Some(_), .. }) => out.push(Action::Answer),
            None => {}
        }
        if c.publishes
            && !s.world.x_pub
            && (c.x_home == XHome::B || s.ld.deposed || s.ld.pending.is_none())
        {
            out.push(Action::Publish);
        }
        if s.world.x_pub && !s.world.learned {
            out.push(Action::Learn);
        }
        if c.depose && !s.ld.deposed {
            out.push(Action::Depose);
        }
        if s.ld.deposed && !s.ld.stepped {
            out.push(Action::StepDown);
        }
    }

    fn next_state(&self, last: &State, action: Action) -> Option<State> {
        let mut s = last.clone();
        match action {
            Action::Deliver(d) => {
                let rec = &mut s.ds[usize::from(d)];
                rec.sent = true;
                rec.pub_before = s.world.x_pub;
                rec.learned = s.world.learned;
                rec.reqs_before = s.ld.reqs;
                rec.obs_before = s.world.obs;
                rec.evals_before = s.world.evals;
                let m = Member {
                    d,
                    reqs_before: s.ld.reqs,
                    late: false,
                };
                if s.ld.stepped {
                    self.respond(&mut s, d, Response::Unavailable, None);
                } else if s.ld.atts.is_empty()
                    && let Some(last) = s.ld.last.clone()
                {
                    // Only under `RetryAtEarlierPosition`.
                    let out = last.out.expect("an evaluated attempt");
                    self.respond(&mut s, d, out, Some(&last));
                } else if !s.ld.atts.is_empty() && !self.fault(Fault::TwoAttempts) {
                    // A further delivery of the query key joins the group of its attempt in
                    // progress: no staging, no evaluation, no position (§6.2).
                    s.ds[usize::from(d)].joined = true;
                    let a = &mut s.ld.atts[0];
                    a.members.push(Member {
                        late: a.phase == Phase::Proposed,
                        ..m
                    });
                    if a.phase == Phase::Idle {
                        a.phase = Phase::Queued;
                    }
                } else {
                    let a = self.attempt(&mut s, vec![m]);
                    s.ld.atts.push(a);
                }
            }
            Action::Begin(id) => {
                let sent =
                    s.ds.iter()
                        .enumerate()
                        .filter(|(_, d)| d.sent)
                        .fold(0u16, |acc, (d, _)| acc | bit(d as u8));
                let i = Self::at(&s, id);
                let reqs = s.ld.reqs;
                let a = &mut s.ld.atts[i];
                a.phase = Phase::Staging;
                a.reqs_at_begin = reqs;
                a.began_after = sent;
                if self.cfg.x_home == XHome::B && a.x == XSt::None {
                    a.x = XSt::Fetch { named: false };
                }
                if a.y == YSt::None {
                    a.y = YSt::Fetch;
                }
            }
            Action::ReplyX { att, lagger } => {
                let i = Self::at(&s, att);
                let XSt::Fetch { named } = s.ld.atts[i].x else {
                    unreachable!("a fetch of X outstanding");
                };
                // A fetch that names an answer's revision is answered only from a state at or
                // above it, which holds X (rule 5); otherwise the replica's applied state decides.
                if named || (s.world.x_pub && !lagger) {
                    if self.too_big() {
                        // A verified report of X's size that the bound cannot hold: staging
                        // stops, and the attempt ends (rule 6).
                        self.refuse(&mut s, att, Response::TooBig);
                    } else {
                        s.ld.atts[i].x = XSt::Staged { by: att };
                    }
                } else {
                    s.ld.atts[i].x = XSt::Await;
                }
            }
            Action::ReplyY(id) => {
                let i = Self::at(&s, id);
                s.ld.atts[i].y = YSt::Staged { by: id };
            }
            Action::Request => {
                s.ld.reqs += 1;
                let names =
                    s.ld.atts
                        .iter()
                        .filter(|a| a.x == XSt::Await)
                        .fold(0u16, |acc, a| acc | bit(a.id));
                s.ld.req = Some(Req {
                    n: s.ld.reqs,
                    names,
                    obs: None,
                });
            }
            Action::Observe => {
                s.world.obs += 1;
                let n = s.world.obs;
                if s.world.x_pub {
                    s.world.obs_pub |= bit(n);
                }
                if let Some(req) = s.ld.req.as_mut() {
                    req.obs = Some((n, s.world.x_pub));
                }
            }
            Action::ObserveStale => {
                s.world.obs += 1;
                let n = s.world.obs;
                if let Some(req) = s.ld.req.as_mut() {
                    req.obs = Some((n, false));
                }
            }
            Action::Answer => {
                let req = s.ld.req.take().expect("a request outstanding");
                let (obs, published) = req.obs.expect("an observation made");
                // The answer serves the attempts that the request named, and no attempt whose
                // staging began after it was sent (rule 5).
                for a in s.ld.atts.iter_mut() {
                    if req.names & bit(a.id) != 0 && a.x == XSt::Await {
                        a.x = if published {
                            XSt::Fetch { named: true }
                        } else {
                            XSt::NotPub { req: req.n, obs }
                        };
                    }
                }
            }
            Action::Deadline(id) => self.refuse(&mut s, id, Response::Unstaged),
            Action::Evaluate(id) => {
                s.world.evals += 1;
                let seq = s.world.evals;
                let i = Self::at(&s, id);
                let a = &s.ld.atts[i];
                let afresh = match a.x {
                    XSt::Staged { by } => by == id,
                    XSt::NotPub { req, .. } => req > a.reqs_at_begin,
                    _ => true,
                } && a.y == YSt::Staged { by: id };
                if !afresh {
                    s.broke |= PR;
                }
                let out = match self.cfg.query {
                    Query::Constant => Response::Constant,
                    Query::TestsX => match (self.cfg.x_home, a.x) {
                        (XHome::B, XSt::Staged { .. }) => Response::True,
                        (XHome::B, XSt::NotPub { obs, .. }) => Response::NotYetPublished { obs },
                        (XHome::B, _) => unreachable!("X staged or answered for"),
                        (XHome::A, _) if s.ld.x_applied => Response::True,
                        (XHome::A, _) => Response::NotYetPublished { obs: 0 },
                    },
                };
                let a = &mut s.ld.atts[i];
                a.phase = Phase::Proposed;
                a.eval_seq = seq;
                a.out = Some(out);
                if out.failure() && self.fault(Fault::FailWithoutNoOp) {
                    self.serve(&mut s, id);
                } else {
                    let rec = if out.failure() && !self.fault(Fault::LogFailure) {
                        Rec::NoOp
                    } else {
                        Rec::Obs(out)
                    };
                    s.ld.pending = Some((id, rec));
                }
            }
            Action::Commit => {
                let (id, rec) = s.ld.pending.take().expect("an entry proposed");
                if let Rec::Obs(r) = rec
                    && r.failure()
                {
                    s.broke |= PN;
                }
                s.log.push((id, rec));
                self.serve(&mut s, id);
            }
            Action::Publish => {
                s.world.x_pub = true;
                if self.cfg.x_home == XHome::A && !s.ld.deposed {
                    s.ld.x_applied = true;
                }
            }
            Action::Learn => s.world.learned = true,
            Action::Depose => s.ld.deposed = true,
            Action::StepDown => {
                // Where the entry does not commit under that leader, the query is answered
                // `Unavailable`, never with the failure (§2.3).
                let atts = std::mem::take(&mut s.ld.atts);
                for a in &atts {
                    for m in &a.members {
                        self.respond(&mut s, m.d, Response::Unavailable, None);
                        let rec = &mut s.ds[usize::from(m.d)];
                        rec.by = a.eval_seq;
                        rec.eval_out = a.out;
                    }
                    self.ended(&mut s, a);
                }
                s.ld.pending = None;
                s.ld.req = None;
                s.ld.stepped = true;
            }
        }
        Some(s)
    }

    fn properties(&self) -> Vec<Property<Self>> {
        vec![
            Property::always(Q_, |_, s: &State| s.broke & PQ == 0),
            Property::always(S_, |_, s: &State| s.broke & PS == 0),
            Property::always(T_, |_, s: &State| s.broke & PT == 0),
            Property::always(F_, |_, s: &State| s.broke & PF == 0),
            Property::always(E_, |_, s: &State| s.broke & PE == 0),
            Property::always(G_, |_, s: &State| s.broke & PG == 0),
            Property::always(N_, |_, s: &State| s.broke & PN == 0),
            Property::always(L_, |_, s: &State| s.broke & PL == 0),
            Property::always(R_, |_, s: &State| s.broke & PR == 0),
            Property::always(K_, |_, s: &State| s.ld.atts.len() <= 1),
            Property::always(ONE_, |_, s: &State| s.broke & P1 == 0),
            Property::sometimes(W_L2331, |_, s: &State| {
                joined_case(s, |r| r.failure(), Response::True)
            }),
            Property::sometimes(W_L2337, |_, s: &State| {
                joined_case(s, |r| r == Response::Constant, Response::TooBig)
            }),
            Property::sometimes(W_L2342, |_, s: &State| {
                s.ds.iter().any(|q2| {
                    q2.joined
                        && q2.pub_before
                        && q2.reqs_before > 0
                        && q2.by == 1
                        && q2.answer == Some(Response::Constant)
                })
            }),
            Property::sometimes(W_BOTH_TRUE, |_, s: &State| {
                s.world.evals == 1
                    && s.ds.iter().all(|d| d.answer == Some(Response::True))
                    && s.log.len() == 1
            }),
            Property::sometimes(W_BOTH_FAIL, |_, s: &State| {
                s.world.evals == 1
                    && s.ds.iter().all(|d| d.answer.is_some_and(Response::failure))
                    && s.log.iter().map(|&(_, r)| r).eq([Rec::NoOp])
            }),
            Property::sometimes(W_ONE_EVAL, |_, s: &State| {
                s.world.evals == 1
                    && s.ds
                        .iter()
                        .all(|d| d.answer.is_some_and(Response::evaluated))
            }),
            Property::sometimes(W_AFRESH, |_, s: &State| {
                s.world.afresh > 0 && s.ds.iter().all(|d| d.answer.is_some())
            }),
            Property::sometimes(W_UNSTAGED, |_, s: &State| {
                s.ds.iter().any(|d| d.answer == Some(Response::Unstaged))
            }),
            Property::sometimes(W_L2318, |_, s: &State| {
                s.ds.iter().any(|d| {
                    d.learned
                        && d.answer == Some(Response::Unavailable)
                        && d.eval_out.is_some_and(Response::failure)
                })
            }),
        ]
    }
}

/// The joined case of §7.2 (L2331, L2337): a delivery Q2 joined Q1's attempt before its
/// evaluation, that evaluation answered Q1 with what `first` accepts, and Q2 was answered `then`
/// by a later attempt.
fn joined_case(s: &State, first: impl Fn(Response) -> bool, then: Response) -> bool {
    s.ds.iter().any(|q1| {
        q1.answer.is_some_and(&first)
            && s.ds.iter().any(|q2| {
                q2.joined
                    && q2.answer == Some(then)
                    && q2.evals_before < q1.by
                    && (q2.by == 0 || q2.by > q1.by)
            })
    })
}

impl Queries {
    /// Weakly fair (the published assumption above).
    fn fair(&self, a: &Action) -> bool {
        match a {
            Action::Begin(_)
            | Action::ReplyX { lagger: false, .. }
            | Action::Request
            | Action::Observe
            | Action::Answer
            | Action::Deadline(_)
            | Action::Evaluate(_)
            | Action::Commit
            | Action::StepDown => true,
            Action::ReplyY(_) => !self.cfg.silent_c,
            Action::Deliver(_)
            | Action::ReplyX { lagger: true, .. }
            | Action::Publish
            | Action::Learn
            | Action::Depose
            | Action::ObserveStale => false,
        }
    }

    /// A delivery is owed an answer from its arrival.
    fn owed(&self, s: &State, d: usize) -> bool {
        s.ds[d].sent && s.ds[d].answer.is_none()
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

/// No fair behaviour stays in a component in every state of which a delivery is unanswered.
fn progress(model: &Queries) -> Progress {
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
    for d in 0..usize::from(model.cfg.deliveries) {
        let owes: Vec<bool> = states.iter().map(|s| model.owed(s, d)).collect();
        // The graph restricted to the states in which `d` is owed: a behaviour that leaves it
        // unanswered for ever stays, from some point on, in one component of it. Under weak
        // fairness the check of a whole component is exact: an action enabled throughout it and
        // never taken inside it is enabled throughout every part of it too.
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
            let mut always: Option<HashSet<Action>> = None;
            for &v in &comp {
                let here: HashSet<Action> = edges[v as usize]
                    .iter()
                    .filter(|(a, _)| model.fair(a))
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
                    "delivery {d} unanswered in a fair component of {} state(s), e.g. {:?}",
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
    witnessed: Vec<&'static str>,
    paths: Vec<String>,
}

fn safety(cfg: Config) -> Found {
    let checker = Queries { cfg }.checker().spawn_bfs().join();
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

/// Safety and progress of one configuration, with no fault: nothing may break, nothing stick, and
/// each witness named must be reached.
#[track_caller]
fn holds(name: &str, cfg: Config, witnesses: &[&str]) {
    let started = std::time::Instant::now();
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
    let p = progress(&Queries { cfg });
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
        "{name}: {} states, every property holds, every delivery answered ({:.1?})",
        p.states,
        started.elapsed()
    );
}

// ----- the configurations ------------------------------------------------------------------------

/// §7.2 L2331: a strict query that asks whether X at B is deeply immutable, X declared for
/// testing (or for reading), a second dependency held back, X published during the run.
fn joined_after_publication(kind: Kind) -> Config {
    Config::new(Query::TestsX, kind)
}

/// §7.2 L2337: a strict query that declares X for reading, returns a local constant, and a second
/// dependency held back; X published as a small root of a closure larger than the bound.
fn no_longer_fits() -> Config {
    let mut c = Config::new(Query::Constant, Kind::Read);
    c.big = true;
    c
}

/// §7.2 L2342's repeat: the same with X declared for testing alone and never tested.
fn testing_alone() -> Config {
    let mut c = Config::new(Query::Constant, Kind::Test);
    c.big = true;
    c
}

/// §7.2 L2318: X of A; A's leader cut off and replaced, the new leader publishing X; the caller's
/// channel to the deposed leader still open.
fn deposed() -> Config {
    let mut c = Config::new(Query::TestsX, Kind::Test);
    c.x_home = XHome::A;
    c.depose = true;
    c
}

/// L2810: a strict query with declared dependencies returns its result, ordered inside its
/// invocation, with X published from the start or never; and §7.2 L2330: where the attempt ends
/// with `Unavailable`, every delivery joined to it is answered alike.
#[test]
fn a_declared_query_returns_its_result() {
    let mut cfg = joined_after_publication(Kind::Read);
    cfg.published = true;
    cfg.publishes = false;
    holds("X published from the start", cfg, &[W_BOTH_TRUE]);
    let mut cfg = joined_after_publication(Kind::Test);
    cfg.publishes = false;
    holds("X never published", cfg, &[W_BOTH_FAIL, W_AFRESH]);
    let mut cfg = joined_after_publication(Kind::Read);
    cfg.published = true;
    cfg.publishes = false;
    cfg.silent_c = true;
    cfg.deliveries = 3;
    holds(
        "X published, C silent, three deliveries",
        cfg,
        &[W_BOTH_TRUE, W_UNSTAGED],
    );
}

/// L2811 and §7.2 L2331: the three events of the case — B's observation finds X unpublished, B
/// publishes X and the caller learns it, the identical query joins the first — in every order
/// with the request, its answer, the publication, the learning, the second delivery and the first
/// evaluation, and the case's two repeats (one evaluation answers both with `true`, or both with
/// the failure); with X declared for testing and for reading, a follower of B that lags the
/// publication, three deliveries, and a silent C.
#[test]
fn a_joined_query_after_a_publication() {
    let all = [W_L2331, W_BOTH_TRUE, W_BOTH_FAIL, W_AFRESH];
    holds(
        "joined after a publication, X declared for testing",
        joined_after_publication(Kind::Test),
        &all,
    );
    holds(
        "joined after a publication, X declared for reading",
        joined_after_publication(Kind::Read),
        &all,
    );
    let mut cfg = joined_after_publication(Kind::Test);
    cfg.lagging = true;
    holds("joined after a publication, a lagging follower", cfg, &all);
    let mut cfg = joined_after_publication(Kind::Test);
    cfg.deliveries = 3;
    cfg.lagging = true;
    holds("joined after a publication, three deliveries", cfg, &all);
    let mut cfg = joined_after_publication(Kind::Read);
    cfg.silent_c = true;
    holds(
        "joined after a publication, C silent",
        cfg,
        &[W_L2331, W_UNSTAGED],
    );
}

/// L2811 and §7.2 L2337: a joined query that no longer fits, the second delivery answered
/// `Unavailable(LimitExceeded(stagedBytes))`; and the flag test of an X declared for reading
/// whose closure no longer fits.
#[test]
fn a_joined_query_that_no_longer_fits() {
    holds(
        "no longer fits",
        no_longer_fits(),
        &[W_L2337, W_ONE_EVAL, W_AFRESH],
    );
    let mut cfg = no_longer_fits();
    cfg.deliveries = 3;
    cfg.lagging = true;
    holds("no longer fits, three deliveries", cfg, &[W_L2337]);
    let mut cfg = joined_after_publication(Kind::Read);
    cfg.big = true;
    holds("a flag test that no longer fits", cfg, &[W_AFRESH]);
}

/// §7.2 L2342's repeat and §6.2: a fact about X declared for testing alone counts one fact charge
/// whether or not X is published, so admission does not rest on it, and one evaluation answers
/// every delivery received before it (G), the one that joined after the request and the
/// publication among them.
#[test]
fn a_fact_declared_for_testing_alone_does_not_count_for_admission() {
    holds(
        "declared for testing alone",
        testing_alone(),
        &[W_L2342, W_ONE_EVAL],
    );
    let mut cfg = testing_alone();
    cfg.deliveries = 3;
    cfg.lagging = true;
    holds(
        "declared for testing alone, three deliveries",
        cfg,
        &[W_L2342, W_ONE_EVAL],
    );
}

/// §7.2 L2318–L2322: a failure from a deposed leader. X of A, published by the new leader, and a
/// caller that saw it commit and then sends the deposed leader the query: no failure is answered
/// without its `NoOp`, which cannot commit, so the deposed leader answers `Unavailable`. And the
/// same home with its leader in place.
#[test]
fn a_failure_from_a_deposed_leader() {
    let mut cfg = deposed();
    cfg.depose = false;
    holds(
        "X of A, its leader in place",
        cfg,
        &[W_BOTH_TRUE, W_BOTH_FAIL, W_AFRESH],
    );
    holds("X of A, a deposed leader", deposed(), &[W_L2318]);
    let mut cfg = deposed();
    cfg.deliveries = 3;
    cfg.kind = Kind::Read;
    holds(
        "X of A declared for reading, a deposed leader, three deliveries",
        cfg,
        &[W_L2318],
    );
}

/// Every combination of the model's switches, each checked whole: X of B tested or returning the
/// constant, declared for reading or for testing, small or larger than the bound, published from
/// the start, during the run or never, with or without a lagging follower and a silent C, two or
/// three deliveries; and X of A, with or without a deposed leader.
#[test]
fn every_configuration_holds() {
    let started = std::time::Instant::now();
    let mut configs = Vec::new();
    for query in [Query::TestsX, Query::Constant] {
        for kind in [Kind::Read, Kind::Test] {
            for big in [false, true] {
                for (published, publishes) in [(false, true), (true, false), (false, false)] {
                    for lagging in [false, true] {
                        for silent_c in [false, true] {
                            for deliveries in [2, 3] {
                                let mut c = Config::new(query, kind);
                                c.big = big;
                                c.published = published;
                                c.publishes = publishes;
                                c.lagging = lagging;
                                c.silent_c = silent_c;
                                c.deliveries = deliveries;
                                configs.push(c);
                            }
                        }
                    }
                }
            }
        }
    }
    for kind in [Kind::Read, Kind::Test] {
        for depose in [false, true] {
            for silent_c in [false, true] {
                for deliveries in [2, 3] {
                    let mut c = deposed();
                    c.kind = kind;
                    c.depose = depose;
                    c.silent_c = silent_c;
                    c.deliveries = deliveries;
                    configs.push(c);
                }
            }
        }
    }
    let mut states = 0;
    let n = configs.len();
    for cfg in configs {
        let name = format!("{cfg:?}");
        let found = safety(cfg.clone());
        assert!(
            found.broken.is_empty(),
            "{name}: broken: {:?}\n{}",
            found.broken,
            found.paths.join("\n")
        );
        let p = progress(&Queries { cfg });
        assert!(
            p.stuck.is_empty(),
            "{name}: progress fails:\n{}",
            p.stuck.join("\n")
        );
        states += p.states;
    }
    eprintln!(
        "{n} configurations, {states} states in all, every property holds, every delivery \
         answered ({:.1?})",
        started.elapsed()
    );
}

// ----- the faults --------------------------------------------------------------------------------

/// Each query fault breaks the properties it should, with a replayable counterexample.
#[test]
fn every_query_fault_is_found() {
    let cases: Vec<(Fault, Config, &[&'static str])> = vec![
        (
            Fault::ServeOnUsedFact,
            joined_after_publication(Kind::Test),
            &[S_, Q_, F_, T_],
        ),
        (Fault::OnlyConsultedFacts, no_longer_fits(), &[T_, Q_, F_]),
        (
            Fault::TwoAttempts,
            joined_after_publication(Kind::Test),
            &[K_],
        ),
        (Fault::FailWithoutNoOp, deposed(), &[S_, Q_, N_]),
        (
            Fault::KeepAcrossAttempts,
            joined_after_publication(Kind::Test),
            &[R_, F_, S_],
        ),
        (
            Fault::AnswerLateMember,
            joined_after_publication(Kind::Test),
            &[E_],
        ),
        (
            Fault::RetryAtEarlierPosition,
            joined_after_publication(Kind::Test),
            &[E_, S_, Q_, F_],
        ),
        (
            Fault::LogFailure,
            joined_after_publication(Kind::Test),
            &[N_],
        ),
        (Fault::TestFactRelied, testing_alone(), &[G_]),
    ];
    for (fault, mut cfg, properties) in cases {
        cfg.fault = Some(fault);
        let started = std::time::Instant::now();
        let checker = Queries { cfg }
            .checker()
            .finish_when(HasDiscoveries::AllOf(properties.iter().copied().collect()))
            .spawn_bfs()
            .join();
        for &property in properties {
            let path = checker.discovery(property);
            assert!(
                path.is_some(),
                "{fault:?} must break {property}; found {:?}",
                checker.discoveries().keys()
            );
            eprintln!(
                "{fault:?}: {property} broken in {} steps",
                path.expect("a counterexample").into_actions().len(),
            );
        }
        eprintln!(
            "{fault:?}: {} states ({:.1?})",
            checker.unique_state_count(),
            started.elapsed()
        );
    }
}

/// §2.3 'A failure is ordered as a result is', for X of another home: the failure rests on B's
/// observation, made after the delivery arrived, so a leader that answers it without the `NoOp`
/// breaks (N) and no answer's order; the `NoOp` is what orders what A's evaluation read of A
/// itself, which the deposed leader shows (above).
#[test]
fn the_noop_orders_what_a_home_reads_of_itself() {
    let mut cfg = joined_after_publication(Kind::Test);
    cfg.lagging = true;
    cfg.fault = Some(Fault::FailWithoutNoOp);
    let found = safety(cfg);
    assert_eq!(found.broken, vec![N_], "{}", found.paths.join("\n"));
    eprintln!(
        "FailWithoutNoOp, X of B: only {N_} breaks ({} states)",
        found.states
    );
}

/// L2886, as it concerns a query key: a leader that leaves the members an evaluation could not
/// serve to wait for a further delivery breaks no safety property, and the progress check finds
/// the delivery that no attempt answers.
#[test]
fn the_progress_fault_is_found() {
    let mut cfg = joined_after_publication(Kind::Test);
    cfg.fault = Some(Fault::NoNextAttempt);
    let started = std::time::Instant::now();
    let found = safety(cfg.clone());
    assert!(
        found.broken.is_empty(),
        "NoNextAttempt breaks no safety property: {:?}",
        found.broken
    );
    let p = progress(&Queries { cfg });
    assert!(
        !p.stuck.is_empty(),
        "NoNextAttempt: the progress check must find a delivery left unanswered ({} states)",
        p.states
    );
    eprintln!(
        "NoNextAttempt: {} fair component(s) among {} states leave a delivery unanswered ({:.1?})",
        p.stuck.len(),
        p.states,
        started.elapsed()
    );
}

/// L2786–L2788: the variant in which a dependency's assumption fails, and the guarantee that falls
/// with it. Where an answer that A takes for B's leader's comes from a follower that lags X's
/// publication (machine trust, §6.5), a caller that saw X published is told that it is not (S).
/// The model's other dependencies (the identity authority, the journal, the fenced lineage) carry
/// nothing of its properties, and a voter's storage is the 0a model's.
#[test]
fn the_dependency_variant_shows_what_falls() {
    let mut cfg = joined_after_publication(Kind::Test);
    cfg.lagging = true;
    cfg.fault = Some(Fault::AnswerFromFollower);
    let checker = Queries { cfg }
        .checker()
        .finish_when(HasDiscoveries::AnyOf([S_].into_iter().collect()))
        .spawn_bfs()
        .join();
    assert!(
        checker.discovery(S_).is_some(),
        "an answer from a lagging follower must break {S_}"
    );
    eprintln!(
        "AnswerFromFollower: {S_} falls ({} states)",
        checker.unique_state_count()
    );
}
