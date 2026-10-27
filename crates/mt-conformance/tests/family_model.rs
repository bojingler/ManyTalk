//! The model check of ADR-020's family protocol (C.8; D35, question 4: `stateright`, on
//! ADR-007's list of dev-dependencies): closed child transactions — the members of one
//! transaction-compatible operation, their parent and the owner's acceptor — over abstract shared
//! locations, beside an ordinary writer and another transaction. Slice WS-T4.0: checked against
//! the record, not against the code; `tx_families.rs` holds the real TM to the model (R.4,
//! WS-T4.1). An exit test of milestone M6 that is not a row (R.4, R.6 step 5).
//!
//! # The model
//!
//! A [`Scenario`] fixes the programs: the parent's before its operation (its reads are R_P, its
//! writes P) and after the fold; one callback per member — two or three members, over two or
//! three locations — of reads, writes, a failure signalled on what it read (F.1) and an await
//! (J.3's `[ flag ] whileFalse: [ … ]`); the plan's exclusive transaction-local grants, one
//! footprint per position at most (H.2); the window (J.2: 1 is M6a's serial readiness, more
//! lets members run ahead as candidates, M6b); and the environment: an ordinary writer with a
//! budget of writes, each to any location (ADR-019 D.2: no tick, released at `max(GVC, v) + 1`),
//! and another transaction that commits once (ADR-019 D.3–D.5). A model checks many scenarios at
//! once, one initial state each.
//!
//! The [`State`]: the locations' committed values and orec versions and `GVC`; the outer attempt
//! — its `rv`, read set and redo, P frozen at admission (C.1); the family (C.2) — the frontier,
//! its `rv`, D, R_est, the grants returned (I.6), the turn flags (J.3), the doom flag (E.3), a
//! family extension's sample in progress; each member's record (B.3) — head or candidate, its
//! `rv`, read set and redo, its witness datums and verdict entries (D.3), a base read past its
//! `rv` in progress, its hand-in's pending step and its part in the acceptor's role; who holds
//! that role and whether the owner is awake or parked in its join (slice WS-A11.2); the other
//! transaction; and, as ghost state for the properties, the
//! committed history S_0, S_1, … (§16.7.2), each `rv`'s sample point in it, and the values every
//! execution observed.
//!
//! The [`Action`]s, named in ADR-020's terms in every trace:
//!
//! - the parent's reads and writes, and the admission (H.2: P and R_P frozen into the family,
//!   the family's `rv` the parent's, the plan's grants installed);
//! - a member's start (H.3) as the head when every predecessor is established, otherwise as a
//!   candidate (C.3); its reads in C.3's order — its own redo, D for the head only, P, the base at
//!   its `rv`, recorded; a candidate's P and base reads also as witness datums — and the
//!   extension of a base read past its `rv` in ADR-019 D.3's three steps: the load; the sample
//!   first, `s := max(GVC.fetch_max(v), v)`; the revalidation of its own reads, R_P and, for the
//!   head, R_est, the recheck of the location, `rv := s`, the head raising the family's `rv`
//!   (C.4) — its own reads or the recheck failing, the member re-executes itself (E.1–E.2), R_P
//!   or R_est failing, it dooms the transaction (E.3); its writes into its redo;
//! - its access to a footprint another position's grant excludes (I.1): a verdict entry naming
//!   its decider (D.3) and `OwnershipError`, which the callback handles (I.2's `#denied`), or,
//!   for a candidate meeting a preceding position's grant, a park until its turn (J.3);
//! - its completion: a success or a signalled failure handed in as a candidate outcome (D.1,
//!   F.1);
//! - the owner's acceptor (D.1): the family extension when a contribution's `rv` exceeds the
//!   family's — a sample, then the revalidation of R_P ∪ R_est and the raise (step 1) —; D.2's
//!   validation — base reads current, the witness by datum against D, no verdict entry decided by
//!   a preceding position's grant —; the establishment (D.4: a success's redo into D, every
//!   outcome's reads into R_est, its grant returned, I.6) or the invalidation (E.1: discarded,
//!   its grant kept, re-executed as the head); the turn flag of the frontier's running candidate,
//!   and that candidate's promotion at its next step (J.3: its own family extension first, then
//!   its witness and base reads; it continues as the head or re-executes as the head);
//! - **the head's own establishment** (Q.2's first lever, slice WS-A11.2; D.1 as amended): a
//!   member that hands its outcome in either wakes the owner, as D.1 had it, or tries the
//!   acceptor's role, which one process holds at a time — the owner for its join step, or a
//!   member for its hand-in — and, holding it, establishes the frontier's complete successes
//!   in logical order with the owner's validation (the family extension first when a
//!   contribution's `rv` exceeds the family's, then D.2), gives the frontier's running
//!   candidate its turn, and leaves the role, waking the owner when the frontier's contribution
//!   is one for the owner — a failure, an invalid contribution, any it may not establish —, when
//!   the transaction is doomed or when every position is established; leaving it because the
//!   frontier's member has not completed, it looks once more, so that a hand-in that found the
//!   role taken meanwhile is not left waiting. The owner sleeps in its join between its steps,
//!   parked once nothing is left for it, and is woken by a hand-in for it, by a member leaving
//!   the role for it, by a doom, and when the last member settles;
//! - the fold (C.6: D over P into the parent's redo, R_P ∪ R_est into its read set, its `rv` the
//!   family's) and the outer commit (ADR-019 D.5: a writing commit validates every read and
//!   publishes; a read-only one commits at its `rv`);
//! - the ordinary write, and the other transaction's reads, writes and commit.
//!
//! **Abstractions.** A commit — the outer one and the other transaction's — and an ordinary
//! write are one atomic event at their linearization point; ADR-019 D.2–D.6 argue the locked
//! window between (a reader waits on a held orec, and a revalidation after a sample fails on
//! one), and `tx_stress` tests it. The parent's and the other transaction's own reads extend in
//! one step (ADR-019's attempts, already checked); a member's extension and the family extension
//! take separate steps, so external commits fall between their sample and their revalidation. A
//! commit's age order (B.9) has nothing to order between atomic commits. Values are small (0–3),
//! an ordinary write always changes its location's value (a write of the same value only adds
//! conservative invalidations: base reads validate by version), and a footprint is one location.
//! An external access to a location a family's grant covers waits for its return (I.4); the
//! other transaction waits in place, where the record has it retry and wait.
//!
//! **A run of establishments** (slice WS-A11.4; ADR-020 D.4 as amended) is a sequence of this
//! model's `MemberEstablish` steps, not a step of its own. The runtime's holder takes, validates
//! and merges into D and R_est the frontier's complete successes one after another — each against
//! D as its predecessors' merges left it, as here — and only then records them in the scope
//! record, the chunk table and the driver table, moving the frontier one position at a time and
//! setting the next running candidate's turn flag once at the end. Between a position's merge and
//! its frontier move nobody but the holder reads D, R_est or the family's `rv`: no member runs as
//! the head while the frontier's member has handed in, a candidate is promoted only at the
//! frontier, and the owner reads them only holding the role; and the turn flags the
//! establishments one by one would have set inside a run are none, since every position inside
//! it has handed in. So every behaviour of a run is one of the model's sequences of
//! `MemberEstablish` steps, whose merges no other step observes before their frontier moves; the
//! frontier never moves by more than one position, and the owner's wakes are the model's
//! `ReleaseWaking` after the run's last establishment.
//!
//! # The properties
//!
//! In every reachable state, by stateright's breadth-first search:
//!
//! - **(I)**: every retained read — R_P and R_est — holds its recorded version at the sample
//!   point of the family's `rv` (C.5); before the admission and after the fold, the parent's read
//!   set at its own `rv`'s (ADR-019 D.3, which the fold continues, C.6).
//! - **(O)**: every member's observations so far are explained by one committed state — a head's
//!   by S_t ⊕ P ⊕ D_f for its frontier f, with the observations of the established members D_f
//!   derives from and the parent's own explained by the same S_t (C.5's opacity in a family:
//!   "D's entries derive from reads that hold there too, and P from the parent's"); a candidate's
//!   by S_t ⊕ P, its frontier none (C.3); the parent's after the fold, its members' included
//!   (§16.3, §16.7.2–16.7.4).
//! - **(E)**: no outcome is established unless every earlier position is (§16.7.8, condition 1),
//!   every value its execution observed through its view equals the one its actual entry state
//!   E_i = S ⊕ P ⊕ A_0 ⊕ … ⊕ A_{i-1} holds (§16.7.3, §16.7.6–16.7.7; D.2, D.3), and its base reads
//!   are current (D.2, item 1).
//! - **(S)**: every successful publication — the outer commit's, and the other transaction's —
//!   is the serial execution at its linearization point (the current state for a writing commit,
//!   the `rv`'s sample point for a read-only one): the parent, every member in logical order on its
//!   entry state with its entry state's authority, the parent again — observations, outcomes,
//!   verdicts and writes alike (§16.3, §16.7.13, §20.2; ADR-019 D.5; C.6).
//! - **(V)**: every established member's verdict entries are those E_i gives at their evaluation
//!   points — every predecessor's grant returned, every later position's active (D.3; D35,
//!   question 10; §20.13.1). There are no external grants (below), so no external verdict, which
//!   would hold as recorded (D.3, the owner's clarification of question 10).
//!
//! Under weak fairness, by a search for fair cycles in the same model's state graph:
//!
//! - **(L)**: with finitely many external writes, every operation establishes every position or
//!   dooms its transaction (C.8) — checked as the parent leaving the operation's join, through
//!   the fold or through the retry of its doomed attempt;
//! - **(T)**, beyond C.8: the outer transaction commits.
//!
//! The owner — the parent's process — and each member are scheduled weakly fairly; the ordinary
//! writer and the other transaction may stop at any time, which is how a behaviour has finitely
//! many external writes. A parked owner takes no step until it is woken (slice WS-A11.2), so a
//! wake the protocol fails to give leaves a state in which neither the owner nor a member can
//! move — a counterexample to (L). stateright 0.31 judges its `eventually` properties at terminal states
//! only and says so ("only work correctly on acyclic paths"), so (L) and (T) are checked over
//! the graph enumerated through the same `Model`: in Tarjan's strongly connected components of
//! the states a premise holds in, a component is a counterexample when every fair class is
//! disabled somewhere in it or takes a step inside it — a weakly fair behaviour can then stay in
//! it for ever —, and so is one state where neither the owner nor a member can move. Every run
//! asserts that this enumeration finds the states stateright checked.
//!
//! # Seeded defects
//!
//! Each [`Defect`] is a switch in the model, and `every_seeded_defect_is_found` finds a
//! counterexample with each switched on, naming the property it breaks; every other test runs
//! with all of them off:
//!
//! | Defect | The departure | Breaks |
//! |---|---|---|
//! | `EntryStateComparison` | §16.7.6's "must not incorrectly compare every read directly with the entry state": every read, its own redo's included, compared with E_i | (L): §16.7.9's `scratch` is never established |
//! | `OutOfOrder` | establishment out of logical order (§20.2, D.1) | (E) |
//! | `EarlyFold` | a fold before the last establishment (C.6) | (S) |
//! | `NoFamilyExtension` | a contribution whose `rv` exceeds the family's established without the family extension (D.1 step 1) | (I) |
//! | `DoomStopsShort` | a doom that does not reach the outer attempt: the operation admitted again in the same attempt (E.3) | (L) |
//! | `ZombieRead` | a candidate's extension that skips the sample-first recheck (C.4, ADR-019 D.3) | (O) |
//! | `ByVersion` | the acceptor validating a candidate by version where D.3 requires datum identity (D.2 item 2) | (E) |
//! | `CandidateReadsDelta` | a candidate reading D (C.3) | (O) |
//! | `NoBaseReadValidation` | an establishment without base-read validation (D.2 item 1) | (E) |
//! | `CandidateRaisesFamilyRv` | a family `rv` raised by a candidate's extension, which does not revalidate R_est (C.4) | (I) |
//! | `FamilyExtensionSkipsRetained` | a family `rv` raised by a family extension that does not revalidate R_est (C.5, D.1 step 1) | (I) |
//! | `NoParking` with `NoVerdictCheck` | a candidate run on past a preceding position's grant, D.2's item 3 skipped (S's T4.0 row) | (V) |
//! | `NoPromotion` | the frontier's candidate never gets its turn (J.3) | (L): parked for ever, or spinning on a flag only D shows |
//! | `GrantReturnedAtCompletion` | a grant returned at its holder's completion (I.6) | (V) |
//! | `FoldDropsRetained` | a fold that leaves R_est out of the parent's read set (C.6, §16.7.13) | (S) |
//! | `SampleAfterRevalidation` | a member's extension that revalidates before it samples (ADR-019 D.3, review finding 1) | (I) |
//! | `NoRecheck` | a member leaving the acceptor's role does not look again at the frontier (slice WS-A11.2) | (L): a hand-in that found the role taken waits for ever, the owner asleep |
//! | `NoOwnerWake` | a member leaving the role at a contribution for the owner does not wake it (slice WS-A11.2) | (L) |
//! | `MemberValidatesAsHead` | a member holding the role validates the contributions it establishes as a head's, base reads only (slice WS-A11.2) | (E) |
//!
//! `NoParking` alone is R.4's harness variant and must hold: D.2's item 3 invalidates the
//! candidate at its establishment, which re-executes with the access permitted
//! (`a_candidate_running_on_past_a_preceding_grant_is_invalidated_by_the_verdict_check`).
//! `EntryStateComparison` compares every execution's reads, a head's included: for a candidate
//! alone the comparison is a conservative invalidation (§16.7.1) that its re-execution as the head
//! recovers, and switched on that way no property breaks, even at the full bound. The four
//! defects from `GrantReturnedAtCompletion` to `SampleAfterRevalidation` are the model's own
//! additions, and the last three slice WS-A11.2's, for the head's own establishment.
//!
//! # The datum validation as built
//!
//! `the_built_datum_validation_agrees_with_the_models_on_its_states` (slice WS-T4.2) holds
//! `mt_authority::tm::witness_holds`, D.2's item 2 as built, to this model's `witness_holds`: on
//! every pair of a member's witness and the family's D in the bounded configuration's reachable
//! states, and on every pair over two locations, the two answer alike. `tx_families.rs` holds the
//! rest of the built candidate — its view, its promotion, D.2's item 3 with the parking rule off —
//! to the model's (E) and (V) at every establishment.
//!
//! # Bounds
//!
//! - **Bounded** (`cargo test`, so `scripts/check.sh`): [`BOUNDED`], nine scenarios of two
//!   members over two locations, with two ordinary writes and the other transaction — 604 820
//!   states since the head's own establishment (77 478 before slice WS-A11.2); the file's tests
//!   take 17 s in the debug build of `scripts/check.sh` (1.0 s before) — and every seeded defect
//!   searched in it. The run also asserts that it reaches each step of [`REQUIRED_KINDS`], so that
//!   no property holds vacuously.
//! - **Full** (`the_recorded_protocol_holds_at_the_full_bound`, ignored; the stage-6 gate's exit
//!   tests run it, R.6 step 5: `cargo test --release -p mt-conformance --test family_model --
//!   --include-ignored`): the bounded configuration; ten scenarios of three members over three
//!   locations; the sweep of every pair of eight small callbacks under every plan, window and
//!   parent program (1 536 scenarios, with two ordinary writes and the other transaction); and the
//!   sweep of every triple of five (3 000 scenarios) — 179 193 347 states and 639 079 803
//!   transitions, 359 s and a 17 GB peak in a release build (2026-10-27, slice WS-A11.2: the
//!   hand-in's two ways, the acceptor's role in a member and the owner's sleep multiplied the
//!   states by eleven; 16 354 478 states, 17.8 s and 2.6 GB before). The liveness search's
//!   enumeration, one thread, takes most of the time.
//!
//! A trace prints the scenario and, step by step, the action and what it did, in ADR-020's
//! terms; `-- --nocapture` prints every seeded defect's.
//!
//! # What the model leaves out
//!
//! C.8's blind spots, which targeted tests hold instead (R.4): layers (B.2's two ownership
//! predicates, the shadowing redo, the quota marks — `NestedTransactionTest`); owner-only storage
//! and the in-place path, J.7's and the fold's application of D (C.6 —
//! `TransactionalCollectionTest`); heap labels (attachment, the hand-in's detach, relabelling and
//! its stamp, A.5, B.4 — executor tests); grants beyond the family's own exclusions — external
//! grants, pending counts and age order (I.4–I.5), and with them sequential regrants (H.5) —
//! (`tx_grants.rs`); and nested families (H.6). Further, beside C.8's list: read-only grants (a
//! grant here excludes reads and writes alike); the code epoch (D.2 item 4), which dooms as a
//! stale R_P does; derived cancellation and cancellation requests (E.4–E.5), failure export and
//! report labels (F.2, F.5–F.6), whose effect on the views is a member's outcome and its reads;
//! and a member's deferred return (H.7), which completes at its establishment as every grant
//! here does.

use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::fmt;
use std::hash::{BuildHasherDefault, DefaultHasher, Hash, Hasher};
use std::time::{Duration, Instant};

use stateright::{Checker, HasDiscoveries, Model, Path, Property};

// ───────────────────────────────── the vocabulary ─────────────────────────────────

/// The most members a scenario has (C.8: two or three).
const MEMBERS: usize = 3;
/// The most shared locations a scenario has (C.8: two or three).
const LOCS: usize = 3;
/// The most committed states one behaviour reaches: S_0 and one per ordinary write and commit
/// (§16.7.2's history H).
const HIST: usize = 8;
/// A shared location holds one of `0..VALUES`.
const VALUES: u8 = 4;
/// A callback's accumulator holds one of `0..ACC`.
const ACC: u8 = 8;
/// What a handled `OwnershipError` adds to the accumulator (I.2's `#denied`).
const DENIED: u8 = 4;
/// No entry in a redo buffer.
const NONE: u8 = u8::MAX;
/// A verdict entry's bit for an admitted access (D.3); bit `1 + j` is a denial decided by the
/// grant of position `j` (`Decider::Position`).
const ADMITTED: u8 = 1;

const X: u8 = 0;
const Y: u8 = 1;
const Z: u8 = 2;
const LOCATION: [&str; LOCS] = ["x", "y", "z"];

/// One step of a program: a callback's, the parent's before and after its operation, or the other
/// transaction's.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Op {
    /// Read the location and add its value to the accumulator.
    Read(u8),
    /// Write a value to the location.
    Write(u8, Val),
    /// Signal a failure, which crosses the member's boundary, when the accumulator equals the
    /// constant (F.1: the member hands in a candidate failure).
    FailIf(u8),
    /// Read the location until it holds the constant (J.3's `[ flag ] whileFalse: [ … ]`).
    Await(u8, u8),
}

impl Op {
    fn location(self) -> u8 {
        match self {
            Op::Read(l) | Op::Write(l, _) | Op::Await(l, _) => l,
            Op::FailIf(_) => unreachable!("a check touches no location"),
        }
    }
}

impl fmt::Debug for Op {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Op::Read(l) => write!(f, "read {}", LOCATION[*l as usize]),
            Op::Write(l, Val::Const(c)) => write!(f, "{} := {c}", LOCATION[*l as usize]),
            Op::Write(l, Val::Plus(c)) => write!(f, "{} := acc + {c}", LOCATION[*l as usize]),
            Op::FailIf(k) => write!(f, "fail if acc = {k}"),
            Op::Await(l, k) => write!(f, "await {} = {k}", LOCATION[*l as usize]),
        }
    }
}

/// A written value: a constant, or the accumulator plus a constant.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Val {
    Const(u8),
    Plus(u8),
}

impl Val {
    fn eval(self, acc: u8) -> u8 {
        match self {
            Val::Const(c) => c % VALUES,
            Val::Plus(c) => (acc + c) % VALUES,
        }
    }
}

fn mix(acc: u8, value: u8) -> u8 {
    (acc + value) % ACC
}

/// One configuration of the family: its programs, its plan's grants, its window and its
/// environment. A model checks several at once, one initial state each.
#[derive(Clone, Copy)]
struct Scenario {
    name: &'static str,
    /// The rows and sections the scenario exercises.
    exercises: &'static str,
    members: usize,
    locations: usize,
    /// J.2's window: position `i` is ready while `i < frontier + window`; 1 is M6a's serial
    /// readiness, a wider window lets members run ahead as candidates (M6b).
    window: usize,
    /// The plan's exclusive transaction-local grants, one footprint per position at most (H.2).
    plan: [Option<u8>; MEMBERS],
    /// The parent's program before its operation (its reads are R_P, its writes P).
    pre: &'static [Op],
    callbacks: [&'static [Op]; MEMBERS],
    /// The parent's program after the fold (C.6).
    post: &'static [Op],
    /// The ordinary writer's budget: each write increments any one location (ADR-019 D.2).
    writes: u8,
    /// The other transaction's program; it commits once (ADR-019 D.3–D.5). Empty: none.
    other: &'static [Op],
}

// ───────────────────────────────── seeded defects ─────────────────────────────────

/// A deliberate departure from the record, switched on in the model to show that the checker
/// finds it (ADR-020 S, the T4.0 row: "a seeded defect … is found").
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
enum Defect {
    /// §16.7.6: "validation must not incorrectly compare every read directly with the entry
    /// state". Every execution's witness records every read, those its own preceding writes
    /// answer included, and the acceptor compares each with E_i, not D: §16.7.9's `scratch` can
    /// never be established. (A candidate's alone would be a conservative invalidation that its
    /// re-execution as the head recovers.)
    EntryStateComparison,
    /// §20.2, D.1: the acceptor establishes any completed position, not only the frontier's.
    OutOfOrder,
    /// C.6, D.1: the fold runs before the last position is established.
    EarlyFold,
    /// D.1 step 1: a contribution whose `rv` exceeds the family's is established without the
    /// family extension.
    NoFamilyExtension,
    /// E.3: a doom stops the operation but does not reach the outer attempt, which admits the
    /// operation again instead of retrying.
    DoomStopsShort,
    /// C.4, ADR-019 D.3: a candidate's extension skips its recheck — a zombie read.
    ZombieRead,
    /// D.2 item 2, D.3: the acceptor validates a candidate's reads by version only, where D.3
    /// requires datum identity against D.
    ByVersion,
    /// C.3: a candidate consults D, which only the head may.
    CandidateReadsDelta,
    /// D.2 item 1: the acceptor does not check that a contribution's base reads are current.
    NoBaseReadValidation,
    /// C.4–C.5: a candidate's extension, which revalidates its own view only, raises the family's
    /// `rv`.
    CandidateRaisesFamilyRv,
    /// C.5, D.1 step 1, J.3: the family extension revalidates R_P but not R_est.
    FamilyExtensionSkipsRetained,
    /// J.3: a candidate runs on past a preceding position's grant instead of parking for its
    /// turn (R.4's harness variant: with D.2 item 3 it must hold).
    NoParking,
    /// D.2 item 3: the acceptor does not check the verdict entries.
    NoVerdictCheck,
    /// J.3: the owner never gives the frontier's candidate its turn.
    NoPromotion,
    /// I.6: a member's grant returns when it completes, not at its establishment.
    GrantReturnedAtCompletion,
    /// C.6: the fold leaves R_est out of the parent's read set.
    FoldDropsRetained,
    /// ADR-019 D.3 (review finding 1): a member's extension revalidates before it samples.
    SampleAfterRevalidation,
    /// D.1 as amended (slice WS-A11.2): a member that leaves the acceptor's role because the
    /// frontier's member has not completed does not look at the frontier again, so a hand-in that
    /// found the role taken meanwhile is left waiting.
    NoRecheck,
    /// D.1 as amended (slice WS-A11.2): a member that leaves the role at a contribution for the
    /// owner — a failure, an invalid one, one it may not establish — does not wake the owner.
    NoOwnerWake,
    /// D.2 (slice WS-A11.2): a member holding the role validates a contribution as a head's, by
    /// its base reads alone, where a candidate's needs its datums and verdicts checked too.
    MemberValidatesAsHead,
}

/// A set of defects.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, Hash)]
struct Defects(u32);

impl Defects {
    const NONE: Defects = Defects(0);

    fn with(self, defect: Defect) -> Defects {
        Defects(self.0 | 1 << defect as u32)
    }

    fn has(self, defect: Defect) -> bool {
        self.0 & 1 << defect as u32 != 0
    }
}

// ───────────────────────────────── the state ─────────────────────────────────

/// A shared location's committed value and its orec's version (ADR-019 D.1: `Unlocked(ver)`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
struct Cell {
    val: u8,
    ver: u8,
}

type Mem = [Cell; LOCS];
type Values = [u8; LOCS];

fn values(mem: &Mem) -> Values {
    [mem[0].val, mem[1].val, mem[2].val]
}

/// A read set: per location, the versions read (ADR-019 D.3's `(location, version)` entries).
#[derive(Clone, Copy, Default, PartialEq, Eq, Hash)]
struct Reads([u16; LOCS]);

impl Reads {
    fn add(&mut self, l: u8, ver: u8) {
        assert!(ver < 16, "a version stays below 16 within the bounds");
        self.0[l as usize] |= 1 << ver;
    }

    fn union(&mut self, other: Reads) {
        for l in 0..LOCS {
            self.0[l] |= other.0[l];
        }
    }

    /// Whether every entry holds in `mem`: its location still at the recorded version.
    fn hold(&self, mem: &Mem) -> bool {
        (0..LOCS).all(|l| self.0[l] & !(1u16 << mem[l].ver) == 0)
    }

    fn entries(&self) -> Vec<(u8, u8)> {
        let mut out = Vec::new();
        for l in 0..LOCS {
            for v in 0..16 {
                if self.0[l] & 1 << v != 0 {
                    out.push((l as u8, v));
                }
            }
        }
        out
    }
}

impl fmt::Debug for Reads {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let entries: Vec<String> = self
            .entries()
            .into_iter()
            .map(|(l, v)| format!("{}@{v}", LOCATION[l as usize]))
            .collect();
        write!(f, "{{{}}}", entries.join(" "))
    }
}

/// A redo buffer, P or D: per location, the tentative value or none.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Redo([u8; LOCS]);

impl Default for Redo {
    fn default() -> Redo {
        Redo([NONE; LOCS])
    }
}

impl Redo {
    fn get(&self, l: u8) -> Option<u8> {
        let v = self.0[l as usize];
        (v != NONE).then_some(v)
    }

    fn set(&mut self, l: u8, v: u8) {
        self.0[l as usize] = v;
    }

    /// Lays `newer` over this buffer: newest wins (D.4's merge, C.6's fold).
    fn over(&mut self, newer: &Redo) {
        for l in 0..LOCS {
            if newer.0[l] != NONE {
                self.0[l] = newer.0[l];
            }
        }
    }

    fn is_empty(&self) -> bool {
        self.0.iter().all(|&v| v == NONE)
    }

    /// `base ⊕ self` (§16.7.3's ⊕).
    fn apply(&self, base: Values) -> Values {
        let mut out = base;
        for (slot, &v) in out.iter_mut().zip(&self.0) {
            if v != NONE {
                *slot = v;
            }
        }
        out
    }
}

impl fmt::Debug for Redo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let entries: Vec<String> = (0..LOCS as u8)
            .filter_map(|l| self.get(l).map(|v| format!("{}={v}", LOCATION[l as usize])))
            .collect();
        write!(f, "{{{}}}", entries.join(" "))
    }
}

/// Per location, the values observed: a member's observations (ghost) or its witness datums
/// (D.3: `(location, datum)`).
#[derive(Clone, Copy, Default, PartialEq, Eq, Hash)]
struct Seen([u8; LOCS]);

impl Seen {
    fn add(&mut self, l: u8, v: u8) {
        self.0[l as usize] |= 1 << v;
    }

    /// Whether every observation equals the location's value in `state`.
    fn within(&self, state: &Values) -> bool {
        (0..LOCS).all(|l| self.0[l] & !(1u8 << state[l]) == 0)
    }
}

impl fmt::Debug for Seen {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut entries = Vec::new();
        for (name, &mask) in LOCATION.iter().zip(&self.0) {
            for v in 0..VALUES {
                if mask & 1 << v != 0 {
                    entries.push(format!("({name}, {v})"));
                }
            }
        }
        write!(f, "{{{}}}", entries.join(" "))
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
enum Status {
    #[default]
    Unstarted,
    Running,
    /// Waiting for its turn at an access a preceding position's grant decides (J.3).
    Parked,
    /// Its candidate outcome handed in, waiting for its establishment (D.1, `WaitReason::Turn`).
    Complete,
    Established,
    Abandoned,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
enum Mode {
    #[default]
    Head,
    Candidate,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
enum Outcome {
    #[default]
    Pending,
    Success(u8),
    Failure(u8),
}

/// A member's base read past its `rv`, in progress (ADR-019 D.3 step 4; C.4).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
enum Ext {
    #[default]
    Idle,
    /// Loaded `(val, ver)` with `ver > rv`.
    Loaded { loc: u8, val: u8, ver: u8 },
    /// Sampled the clock, `s` at history point `at`, not yet revalidated.
    Sampled {
        loc: u8,
        val: u8,
        ver: u8,
        s: u8,
        at: u8,
    },
    /// Revalidated before sampling (`Defect::SampleAfterRevalidation` only).
    Checked { loc: u8, val: u8, ver: u8 },
}

/// A member's attempt record (B.3) and, as ghost state, its observations.
#[derive(Clone, Copy, Default, PartialEq, Eq, Hash)]
struct Member {
    status: Status,
    mode: Mode,
    pc: u8,
    acc: u8,
    rv: u8,
    /// The history point of `rv`'s sample (ghost).
    at: u8,
    reads: Reads,
    redo: Redo,
    /// A candidate's witness datums (D.3).
    witness: Seen,
    /// Verdict entries (D.3) per location: `ADMITTED` and `2 << j` for a denial by position j.
    verdicts: [u8; LOCS],
    /// Every value it observed through its view — D, P or the base (ghost: (O), (E), (S)).
    seen: Seen,
    ext: Ext,
    outcome: Outcome,
    /// Its outcome is in its slot and its hand-in's next step pending (D.1 as amended, slice
    /// WS-A11.2): waking the owner, or trying the acceptor's role.
    handing_in: bool,
    /// Its part in the acceptor's role: [`ROLE_NONE`], [`ROLE_HOLDING`], [`ROLE_STOPPING`] (it
    /// holds the role still, about to leave it because the frontier's member has not completed),
    /// [`ROLE_RECHECKING`] (it left it, and looks at the frontier once more).
    role: u8,
}

/// A member's part in the acceptor's role (slice WS-A11.2): none.
const ROLE_NONE: u8 = 0;
/// It holds the role and establishes the frontier's complete successes.
const ROLE_HOLDING: u8 = 1;
/// It holds the role, about to leave it: the frontier's member has not completed.
const ROLE_STOPPING: u8 = 2;
/// It left the role and looks at the frontier once more.
const ROLE_RECHECKING: u8 = 3;

/// Who holds the acceptor's role (`Family::acceptor`): nobody, the owner, or `HOLDER + i` for
/// member `i`.
const NOBODY: u8 = 0;
const OWNER: u8 = 1;
const HOLDER: u8 = 2;

impl Member {
    fn fresh(mode: Mode, rv: u8, at: u8) -> Member {
        Member {
            status: Status::Running,
            mode,
            rv,
            at,
            ..Member::default()
        }
    }

    fn abandoned() -> Member {
        Member {
            status: Status::Abandoned,
            ..Member::default()
        }
    }

    fn running(&self) -> bool {
        matches!(self.status, Status::Running | Status::Parked)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Phase {
    /// Its program before the operation, at this step.
    Pre(u8),
    /// Parked in the operation's join, running the acceptor (D.1).
    Family,
    /// Its program after the fold, at this step.
    Post(u8),
    /// Committed.
    Done,
}

/// The outer attempt (ADR-019 B.3), the family's parent and owner.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Parent {
    phase: Phase,
    acc: u8,
    rv: u8,
    at: u8,
    /// R_P while the family lives (the frozen read set, C.1); afterwards R_P ∪ R_est ∪ its own.
    reads: Reads,
    redo: Redo,
    /// P, the parent's redo frozen at admission (C.1), kept as ghost after the fold.
    frozen: Redo,
    /// Its base observations, before and after the operation (ghost).
    seen: Seen,
}

impl Default for Parent {
    fn default() -> Parent {
        Parent {
            phase: Phase::Pre(0),
            acc: 0,
            rv: 0,
            at: 0,
            reads: Reads::default(),
            redo: Redo::default(),
            frozen: Redo::default(),
            seen: Seen::default(),
        }
    }
}

/// The family (C.2) while the parent is parked in the operation's join.
#[derive(Clone, Copy, Default, PartialEq, Eq, Hash)]
struct Family {
    frontier: u8,
    rv: u8,
    /// The history point of `rv`'s sample (ghost: (I)).
    at: u8,
    /// D: the established successes' redo, newest wins in logical order.
    delta: Redo,
    /// R_est: the established members' reads, failures' included.
    retained: Reads,
    /// The positions whose grant has returned (I.6).
    returned: u8,
    /// Turn flags (J.3).
    turn: u8,
    /// `TxRoot.doomed` (E.3).
    doomed: bool,
    /// D.1 step 1 in progress: the family extension's sample and its history point.
    sample: Option<(u8, u8)>,
    /// Who holds the acceptor's role (slice WS-A11.2): [`NOBODY`], [`OWNER`], or [`HOLDER`] + i.
    acceptor: u8,
    /// Whether the owner runs its join step, or is parked in it until a wake.
    owner_awake: bool,
}

/// The other transaction (ADR-019's TL2 attempt); it commits once.
#[derive(Clone, Copy, Default, PartialEq, Eq, Hash)]
struct Other {
    done: bool,
    pc: u8,
    acc: u8,
    rv: u8,
    reads: Reads,
    redo: Redo,
    seen: Seen,
}

const BROKE_E: u8 = 1;
const BROKE_S: u8 = 2;
const BROKE_V: u8 = 4;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct State {
    scenario: u16,
    mem: Mem,
    gvc: u8,
    /// The committed history S_0 … (ghost: (I), (O), the read-only commit's point).
    hist: [Mem; HIST],
    hist_len: u8,
    writes_left: u8,
    other: Other,
    parent: Parent,
    family: Family,
    members: [Member; MEMBERS],
    /// The properties a transition broke: (E) and (V) at an establishment, (S) at a commit.
    broken: u8,
}

impl State {
    fn now(&self) -> u8 {
        self.hist_len - 1
    }

    fn record(&mut self) {
        let n = self.hist_len as usize;
        assert!(n < HIST, "the history stays within {HIST} states");
        self.hist[n] = self.mem;
        self.hist_len += 1;
    }
}

impl fmt::Debug for State {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mem: Vec<String> = (0..LOCS)
            .map(|l| format!("{}={}@{}", LOCATION[l], self.mem[l].val, self.mem[l].ver))
            .collect();
        write!(
            f,
            "[{}] gvc={} parent={:?} rv={} R={:?} redo={:?}",
            mem.join(" "),
            self.gvc,
            self.parent.phase,
            self.parent.rv,
            self.parent.reads,
            self.parent.redo
        )?;
        if self.parent.phase == Phase::Family {
            let fam = &self.family;
            write!(
                f,
                " family(frontier={} rv={} D={:?} R_est={:?} returned={:b} turn={:b} role={} owner {}{})",
                fam.frontier,
                fam.rv,
                fam.delta,
                fam.retained,
                fam.returned,
                fam.turn,
                holder_text(fam.acceptor),
                if fam.owner_awake { "awake" } else { "parked" },
                if fam.doomed { " doomed" } else { "" }
            )?;
        }
        for (i, m) in self.members.iter().enumerate() {
            if m.status != Status::Unstarted {
                write!(
                    f,
                    " C{i}({:?} {:?} pc={} acc={} rv={} R={:?} redo={:?} W={:?} seen={:?} {:?})",
                    m.status,
                    m.mode,
                    m.pc,
                    m.acc,
                    m.rv,
                    m.reads,
                    m.redo,
                    m.witness,
                    m.seen,
                    m.outcome
                )?;
            }
        }
        Ok(())
    }
}

/// Who holds the acceptor's role, in words.
fn holder_text(acceptor: u8) -> String {
    match acceptor {
        NOBODY => "free".into(),
        OWNER => "the owner's".into(),
        i => format!("C{}'s", i - HOLDER),
    }
}

// ───────────────────────────────── the actions ─────────────────────────────────

/// One step of the protocol, named in ADR-020's terms (C.8's actions).
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Action {
    // The parent's own execution (ADR-019 B, D) and the owner's acceptor (D.1).
    ParentRead(u8),
    ParentWrite(u8),
    Admit,
    SetTurn(u8),
    FamilySample(u8),
    Establish(u8),
    Fold,
    Retry,
    Commit,
    /// The owner parks in its join, leaving the acceptor's role (slice WS-A11.2).
    OwnerParks,
    // A member's hand-in and the acceptor's role in a member (D.1 as amended, slice WS-A11.2):
    // the member, then the position it acts on.
    HandToOwner(u8),
    TryAccept(u8),
    MemberSample(u8, u8),
    MemberEstablish(u8, u8),
    MemberSetTurn(u8, u8),
    StopAccepting(u8),
    Release(u8),
    ReleaseWaking(u8),
    Recheck(u8),
    // Members (B.3, C.3, C.4, D.1, E.1–E.3, J.3).
    Start(u8),
    Read(u8, u8),
    Sample(u8),
    Revalidate(u8),
    Write(u8, u8),
    Denied(u8, u8),
    Park(u8, u8),
    Pass(u8),
    Signal(u8),
    Complete(u8),
    Promote(u8),
    Abandon(u8),
    // The environment: the ordinary writer and the other transaction.
    OrdinaryWrite(u8),
    OtherRead(u8),
    OtherWrite(u8),
    OtherCommit,
}

impl fmt::Debug for Action {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let loc = |l: &u8| LOCATION[*l as usize];
        match self {
            Action::ParentRead(l) => write!(f, "parent reads {}", loc(l)),
            Action::ParentWrite(l) => write!(f, "parent writes {}", loc(l)),
            Action::Admit => write!(f, "parent admits the operation (H.2)"),
            Action::SetTurn(i) => write!(f, "owner sets C{i}'s turn flag (D.1, J.3)"),
            Action::FamilySample(i) => {
                write!(
                    f,
                    "owner samples for the family extension before C{i} (D.1 step 1)"
                )
            }
            Action::Establish(i) => write!(f, "owner validates C{i} (D.1, D.2)"),
            Action::Fold => write!(f, "owner folds the family (C.6)"),
            Action::Retry => write!(f, "the doomed outer attempt retries (E.3)"),
            Action::Commit => write!(f, "outer commit (ADR-019 D.5)"),
            Action::OwnerParks => write!(f, "owner parks in its join (D.1)"),
            Action::HandToOwner(i) => write!(f, "C{i}'s hand-in wakes the owner (D.1)"),
            Action::TryAccept(i) => {
                write!(f, "C{i}'s hand-in tries the acceptor's role (D.1, lever 1)")
            }
            Action::MemberSample(by, i) => write!(
                f,
                "C{by} samples for the family extension before C{i} (D.1 step 1, lever 1)"
            ),
            Action::MemberEstablish(by, i) => {
                write!(f, "C{by} validates C{i} (D.1, D.2, lever 1)")
            }
            Action::MemberSetTurn(by, i) => {
                write!(f, "C{by} sets C{i}'s turn flag (J.3, lever 1)")
            }
            Action::StopAccepting(i) => write!(
                f,
                "C{i} stops: the frontier's member has not completed (lever 1)"
            ),
            Action::Release(i) => write!(f, "C{i} leaves the acceptor's role (lever 1)"),
            Action::ReleaseWaking(i) => write!(
                f,
                "C{i} leaves the acceptor's role to the owner and wakes it (lever 1)"
            ),
            Action::Recheck(i) => write!(f, "C{i} looks at the frontier once more (lever 1)"),
            Action::Start(i) => write!(f, "C{i} starts (H.3)"),
            Action::Read(i, l) => write!(f, "C{i} reads {}", loc(l)),
            Action::Sample(i) => write!(f, "C{i} samples the clock (ADR-019 D.3)"),
            Action::Revalidate(i) => write!(f, "C{i} revalidates its view (C.4)"),
            Action::Write(i, l) => write!(f, "C{i} writes {}", loc(l)),
            Action::Denied(i, l) => write!(f, "C{i}'s access to {} is denied (I.1)", loc(l)),
            Action::Park(i, l) => write!(f, "C{i} parks at {} for its turn (J.3)", loc(l)),
            Action::Pass(i) => write!(f, "C{i} checks its condition"),
            Action::Signal(i) => write!(f, "C{i} signals; hands in a candidate failure (F.1)"),
            Action::Complete(i) => write!(f, "C{i} completes; hands in its outcome (D.1)"),
            Action::Promote(i) => write!(f, "C{i} validates at its turn (J.3)"),
            Action::Abandon(i) => write!(f, "C{i} finds the transaction doomed (E.3)"),
            Action::OrdinaryWrite(l) => write!(f, "ordinary write of {}", loc(l)),
            Action::OtherRead(l) => write!(f, "other transaction reads {}", loc(l)),
            Action::OtherWrite(l) => write!(f, "other transaction writes {}", loc(l)),
            Action::OtherCommit => write!(f, "other transaction commits"),
        }
    }
}

/// The weak-fairness class of an action (L): the owner (the parent's process) and each member
/// are scheduled fairly; the ordinary writer and the other transaction may stop at any time,
/// which is how the model has "finitely many external writes".
fn fairness_class(action: Action) -> Option<u8> {
    match action {
        Action::ParentRead(_)
        | Action::ParentWrite(_)
        | Action::Admit
        | Action::SetTurn(_)
        | Action::FamilySample(_)
        | Action::Establish(_)
        | Action::Fold
        | Action::Retry
        | Action::Commit
        | Action::OwnerParks => Some(0),
        Action::Start(i)
        | Action::Read(i, _)
        | Action::Sample(i)
        | Action::Revalidate(i)
        | Action::Write(i, _)
        | Action::Denied(i, _)
        | Action::Park(i, _)
        | Action::Pass(i)
        | Action::Signal(i)
        | Action::Complete(i)
        | Action::Promote(i)
        | Action::Abandon(i)
        | Action::HandToOwner(i)
        | Action::TryAccept(i)
        | Action::MemberSample(i, _)
        | Action::MemberEstablish(i, _)
        | Action::MemberSetTurn(i, _)
        | Action::StopAccepting(i)
        | Action::Release(i)
        | Action::ReleaseWaking(i)
        | Action::Recheck(i) => Some(1 + i),
        Action::OrdinaryWrite(_)
        | Action::OtherRead(_)
        | Action::OtherWrite(_)
        | Action::OtherCommit => None,
    }
}

// ───────────────────────────────── the model ─────────────────────────────────

/// What an extension's revalidation found (C.4).
enum Check {
    Holds,
    /// The member's own reads or the recheck failed: it re-executes (E.1).
    Reexecute,
    /// R_P or R_est failed: the transaction is doomed (E.3).
    Doom,
}

struct FamilyModel {
    scenarios: Vec<Scenario>,
    defects: Defects,
}

impl FamilyModel {
    fn new(scenarios: &[Scenario], defects: Defects) -> FamilyModel {
        for sc in scenarios {
            assert!(sc.members <= MEMBERS && sc.locations <= LOCS, "{}", sc.name);
        }
        FamilyModel {
            scenarios: scenarios.to_vec(),
            defects,
        }
    }

    fn scenario(&self, s: &State) -> &Scenario {
        &self.scenarios[s.scenario as usize]
    }

    fn has(&self, defect: Defect) -> bool {
        self.defects.has(defect)
    }

    /// The position whose active grant covers `l`, other than `except` (I.1, I.6): grants are
    /// installed at admission and return at their holder's establishment or the operation's
    /// end.
    fn grant_on(&self, s: &State, l: u8, except: Option<u8>) -> Option<u8> {
        if s.parent.phase != Phase::Family {
            return None;
        }
        let sc = self.scenario(s);
        (0..sc.members as u8).find(|&j| {
            Some(j) != except && sc.plan[j as usize] == Some(l) && s.family.returned & (1 << j) == 0
        })
    }

    fn ready(&self, s: &State, sc: &Scenario, i: u8) -> bool {
        (i as usize) < s.family.frontier as usize + sc.window.max(1)
    }

    /// The mode a member (re)starts in: the head when every predecessor is established (C.3).
    fn mode_at_start(&self, s: &State, i: u8) -> Mode {
        if s.family.frontier == i {
            Mode::Head
        } else {
            Mode::Candidate
        }
    }

    fn established(&self, s: &State, sc: &Scenario) -> usize {
        s.members[..sc.members]
            .iter()
            .filter(|m| m.status == Status::Established)
            .count()
    }

    // ─── the environment ───

    fn environment_actions(&self, s: &State, sc: &Scenario, out: &mut Vec<Action>) {
        if s.writes_left > 0 {
            for l in 0..sc.locations as u8 {
                // I.4: an external access that only a family's grant refuses waits for its return.
                if self.grant_on(s, l, None).is_none() {
                    out.push(Action::OrdinaryWrite(l));
                }
            }
        }
        if !s.other.done {
            match sc.other.get(s.other.pc as usize) {
                None => out.push(Action::OtherCommit),
                Some(&op) => {
                    let l = op.location();
                    if self.grant_on(s, l, None).is_none() {
                        out.push(match op {
                            Op::Read(_) => Action::OtherRead(l),
                            Op::Write(..) => Action::OtherWrite(l),
                            _ => unreachable!("the other transaction only reads and writes"),
                        });
                    }
                }
            }
        }
    }

    fn ordinary_write(&self, s: &mut State, l: u8) {
        // ADR-019 D.2: one linearizable event, released at `max(GVC, v) + 1` without a tick.
        let c = s.mem[l as usize];
        s.mem[l as usize] = Cell {
            val: (c.val + 1) % VALUES,
            ver: s.gvc.max(c.ver) + 1,
        };
        s.writes_left -= 1;
        s.record();
    }

    fn other_restart(s: &mut State) {
        s.other = Other {
            rv: s.gvc,
            ..Other::default()
        };
    }

    fn other_read(&self, s: &mut State, l: u8) {
        let mut o = s.other;
        if let Some(v) = o.redo.get(l) {
            o.acc = mix(o.acc, v);
        } else {
            let c = s.mem[l as usize];
            if c.ver > o.rv {
                // ADR-019 D.3's extension, in one step for this ADR-019 attempt.
                let sample = s.gvc.max(c.ver);
                s.gvc = sample;
                if !o.reads.hold(&s.mem) {
                    Self::other_restart(s);
                    return;
                }
                o.rv = sample;
            }
            o.reads.add(l, c.ver);
            o.seen.add(l, c.val);
            o.acc = mix(o.acc, c.val);
        }
        o.pc += 1;
        s.other = o;
    }

    fn other_write(&self, s: &mut State, sc: &Scenario, l: u8) {
        let Op::Write(_, value) = sc.other[s.other.pc as usize] else {
            unreachable!()
        };
        s.other.redo.set(l, value.eval(s.other.acc));
        s.other.pc += 1;
    }

    fn other_commit(&self, s: &mut State, sc: &Scenario) {
        let o = s.other;
        if !o.redo.is_empty() {
            if !o.reads.hold(&s.mem) {
                Self::other_restart(s);
                return;
            }
            // (S) for the other transaction: serial at its linearization point.
            let (seen, writes) = serial_program(sc.other, values(&s.mem));
            if seen != o.seen || writes != o.redo {
                s.broken |= BROKE_S;
            }
            commit_writes(s, &o.redo);
        }
        s.other.done = true;
    }

    // ─── the parent ───

    fn parent_ops(&self, sc: &Scenario, s: &State) -> (&'static [Op], u8) {
        match s.parent.phase {
            Phase::Pre(pc) => (sc.pre, pc),
            Phase::Post(pc) => (sc.post, pc),
            _ => unreachable!("the parent runs its own program before and after its operation"),
        }
    }

    fn parent_advance(s: &mut State) {
        s.parent.phase = match s.parent.phase {
            Phase::Pre(pc) => Phase::Pre(pc + 1),
            Phase::Post(pc) => Phase::Post(pc + 1),
            other => other,
        };
    }

    /// ADR-019 B.6: the outer attempt rolls back and begins again, its family and members with
    /// it (E.3).
    fn restart_parent(&self, s: &mut State) {
        s.parent = Parent {
            rv: s.gvc,
            at: s.now(),
            ..Parent::default()
        };
        s.family = Family::default();
        s.members = [Member::default(); MEMBERS];
    }

    fn parent_read(&self, s: &mut State, l: u8) {
        let mut p = s.parent;
        if let Some(v) = p.redo.get(l) {
            p.acc = mix(p.acc, v);
        } else {
            let c = s.mem[l as usize];
            if c.ver > p.rv {
                // ADR-019 D.3's extension, in one step for the parent's own reads.
                let sample = s.gvc.max(c.ver);
                s.gvc = sample;
                if !p.reads.hold(&s.mem) {
                    self.restart_parent(s);
                    return;
                }
                p.rv = sample;
                p.at = s.now();
            }
            p.reads.add(l, c.ver);
            p.seen.add(l, c.val);
            p.acc = mix(p.acc, c.val);
        }
        s.parent = p;
        Self::parent_advance(s);
    }

    fn parent_write(&self, s: &mut State, sc: &Scenario, l: u8) {
        let (ops, pc) = self.parent_ops(sc, s);
        let Op::Write(_, value) = ops[pc as usize] else {
            unreachable!()
        };
        s.parent.redo.set(l, value.eval(s.parent.acc));
        Self::parent_advance(s);
    }

    /// H.2: the family is created with the parent's redo and read set frozen into it (P, R_P)
    /// and the family's `rv` the parent's; the plan's grants are installed.
    fn admit(&self, s: &mut State) {
        s.parent.phase = Phase::Family;
        s.parent.frozen = s.parent.redo;
        s.family = Family {
            rv: s.parent.rv,
            at: s.parent.at,
            owner_awake: true,
            ..Family::default()
        };
        s.members = [Member::default(); MEMBERS];
    }

    fn commit(&self, s: &mut State, sc: &Scenario) {
        let p = s.parent;
        if p.redo.is_empty() {
            // ADR-019 D.5: a read-only commit at its last `rv` sample, no validation; C.6: sound
            // after a fold because of (I). Its linearization point is the sample's.
            let point = values(&s.hist[p.at as usize]);
            if !self.publication_serializable(s, sc, point) {
                s.broken |= BROKE_S;
            }
        } else {
            // ADR-019 D.5: lock, tick, validate every read — R_P, R_est and its own (C.6's joint
            // validation, §16.7.13) —, write back, release. One step in the model.
            if !p.reads.hold(&s.mem) {
                self.restart_parent(s);
                return;
            }
            if !self.publication_serializable(s, sc, values(&s.mem)) {
                s.broken |= BROKE_S;
            }
            commit_writes(s, &p.redo);
        }
        s.parent.phase = Phase::Done;
    }

    // ─── the owner's acceptor (D.1) ───

    /// Whether any member is still in its hand-in or in the acceptor's role (slice WS-A11.2):
    /// its process has not settled, so the operation has not either.
    fn members_busy(s: &State, n: usize) -> bool {
        s.members[..n]
            .iter()
            .any(|m| m.handing_in || m.role != ROLE_NONE)
    }

    /// The owner's steps while it is awake (D.1): the establishments, the fold and the retry, each
    /// with the acceptor's role free or its own (slice WS-A11.2); parking once nothing is left.
    fn owner_actions(&self, s: &State, sc: &Scenario, out: &mut Vec<Action>) {
        let n = sc.members;
        let fam = &s.family;
        if !fam.owner_awake {
            return;
        }
        let before = out.len();
        let may_accept = fam.acceptor == NOBODY || fam.acceptor == OWNER;
        let busy = Self::members_busy(s, n);
        if fam.doomed {
            // E.3: once every member has stopped, the owner retries its attempt; a contribution
            // still in its slot is discarded there.
            if !s.members[..n].iter().any(Member::running) && !busy && may_accept {
                out.push(Action::Retry);
            }
        } else if self.established(s, sc) == n {
            if !busy && may_accept {
                out.push(Action::Fold);
            }
        } else {
            let established = self.established(s, sc);
            if self.has(Defect::EarlyFold)
                && established == n - 1
                && s.members[n - 1].status != Status::Established
            {
                out.push(Action::Fold);
            }
            let front = fam.frontier as usize;
            let positions: Vec<usize> = if self.has(Defect::OutOfOrder) {
                (0..n).collect()
            } else {
                vec![front]
            };
            for i in positions {
                let m = &s.members[i];
                if m.status != Status::Complete || !may_accept {
                    continue;
                }
                if m.rv > fam.rv && fam.sample.is_none() && !self.has(Defect::NoFamilyExtension) {
                    out.push(Action::FamilySample(i as u8));
                } else {
                    out.push(Action::Establish(i as u8));
                }
            }
            if front < n && !self.has(Defect::NoPromotion) {
                let m = &s.members[front];
                if m.mode == Mode::Candidate && m.running() && fam.turn & (1 << front) == 0 {
                    out.push(Action::SetTurn(front as u8));
                }
            }
        }
        if out.len() == before {
            // Nothing for it now: it parks, leaving the role; a hand-in for it, a member leaving
            // the role for it, a doom or the last settlement wakes it (slice WS-A11.2).
            out.push(Action::OwnerParks);
        }
    }

    /// The family extension's revalidation (C.5, D.1 step 1): R_P and R_est hold.
    fn family_revalidation_holds(&self, s: &State) -> bool {
        s.parent.reads.hold(&s.mem)
            && (self.has(Defect::FamilyExtensionSkipsRetained) || s.family.retained.hold(&s.mem))
    }

    /// D.2 item 1: the contribution's base reads are current.
    fn base_reads_hold(&self, s: &State, i: usize) -> bool {
        self.has(Defect::NoBaseReadValidation) || s.members[i].reads.hold(&s.mem)
    }

    /// D.2 item 2: for every witness entry `(L, datum)`, D holds no value for L or exactly the
    /// datum.
    fn witness_holds(&self, s: &State, i: usize) -> bool {
        let m = &s.members[i];
        if self.has(Defect::ByVersion) {
            return true;
        }
        if self.has(Defect::EntryStateComparison) {
            let entry = s.family.delta.apply(s.parent.frozen.apply(values(&s.mem)));
            return m.witness.within(&entry);
        }
        (0..LOCS as u8).all(|l| match s.family.delta.get(l) {
            None => true,
            Some(d) => m.witness.0[l as usize] & !(1u8 << d) == 0,
        })
    }

    /// D.2 item 3: no verdict entry is decided by the grant of a preceding position.
    fn verdicts_hold(&self, s: &State, i: usize) -> bool {
        let preceding = ((1u8 << i) - 1) << 1;
        self.has(Defect::NoVerdictCheck)
            || s.members[i].verdicts.iter().all(|&v| v & preceding == 0)
    }

    fn doom_by_owner(s: &mut State) {
        s.family.doomed = true;
        s.family.sample = None;
    }

    fn family_sample(&self, s: &mut State, i: u8) {
        // D.1 step 1, C.5: sample first (`fetch_max`, ADR-019 D.3), revalidate in the next step.
        if s.family.acceptor == NOBODY {
            s.family.acceptor = OWNER;
        }
        let sample = s.gvc.max(s.members[i as usize].rv);
        s.gvc = sample;
        s.family.sample = Some((sample, s.now()));
    }

    /// D.1 step 1, completed by whoever holds the acceptor's role: R_P ∪ R_est revalidated, then
    /// the family's `rv` raised to the sample. `false` when the revalidation failed: the
    /// transaction is to be doomed.
    fn finish_family_extension(&self, s: &mut State) -> bool {
        if let Some((sample, at)) = s.family.sample.take() {
            if !self.family_revalidation_holds(s) {
                return false;
            }
            if sample > s.family.rv {
                s.family.rv = sample;
                s.family.at = at;
            }
        }
        true
    }

    /// The owner's establishment step (D.1), the acceptor's role taken.
    fn establish(&self, s: &mut State, sc: &Scenario, i: u8) {
        let i = i as usize;
        s.family.acceptor = OWNER;
        if !self.finish_family_extension(s) {
            Self::doom_by_owner(s);
            return;
        }
        // D.2's validation.
        let valid =
            self.base_reads_hold(s, i) && self.witness_holds(s, i) && self.verdicts_hold(s, i);
        if !valid {
            // E.1: the contribution discarded, its grant kept, the member re-executed.
            let mode = self.mode_at_start(s, i as u8);
            s.members[i] = Member::fresh(mode, s.family.rv, s.family.at);
            s.family.turn &= !(1 << i);
            return;
        }
        self.establish_valid(s, sc, i);
    }

    /// A member's establishment step holding the acceptor's role (D.1 as amended, slice
    /// WS-A11.2): the family extension completed and D.2's validation as the owner's; a valid
    /// contribution established, an invalid one left to the owner — the member leaves the role
    /// and wakes it, and the owner re-executes it (E.1) —, a failed revalidation dooming the
    /// transaction, whose doom reaches the owner.
    fn member_establish(&self, s: &mut State, sc: &Scenario, by: u8, i: u8) {
        let i = i as usize;
        if !self.finish_family_extension(s) {
            Self::doom_by_owner(s);
            s.family.owner_awake = true;
            return;
        }
        let valid = if self.has(Defect::MemberValidatesAsHead) {
            self.base_reads_hold(s, i)
        } else {
            self.base_reads_hold(s, i) && self.witness_holds(s, i) && self.verdicts_hold(s, i)
        };
        if !valid {
            self.release_waking(s, by);
            return;
        }
        self.establish_valid(s, sc, i);
    }

    /// A member leaves the acceptor's role to the owner and wakes it (slice WS-A11.2).
    fn release_waking(&self, s: &mut State, by: u8) {
        s.family.acceptor = NOBODY;
        s.members[by as usize].role = ROLE_NONE;
        if !self.has(Defect::NoOwnerWake) {
            s.family.owner_awake = true;
        }
    }

    /// The establishment of the valid contribution of member `i` (D.4), by the owner or by a
    /// member holding the acceptor's role.
    fn establish_valid(&self, s: &mut State, sc: &Scenario, i: usize) {
        // The ghost checks of (E) and (V) against the actual entry state E_i.
        if !self.entry_state_explains(s, sc, i) {
            s.broken |= BROKE_E;
        }
        if !verdicts_match_entry_state(sc, &s.members[i], i) {
            s.broken |= BROKE_V;
        }
        // D.4: a success merges its redo into D; every outcome's reads join R_est; I.6: its grant
        // returns.
        let m = s.members[i];
        if let Outcome::Success(_) = m.outcome {
            s.family.delta.over(&m.redo);
        }
        s.family.retained.union(m.reads);
        s.family.returned |= 1 << i;
        s.family.turn &= !(1 << i);
        s.members[i].status = Status::Established;
        s.family.frontier = if self.has(Defect::OutOfOrder) {
            self.established(s, sc) as u8
        } else {
            i as u8 + 1
        };
    }

    /// C.6: D applied over P into the parent's redo, R_P ∪ R_est into its read set, its `rv` the
    /// family's.
    fn fold(&self, s: &mut State, sc: &Scenario) {
        let mut p = s.parent;
        p.redo.over(&s.family.delta);
        if !self.has(Defect::FoldDropsRetained) {
            p.reads.union(s.family.retained);
        }
        p.rv = s.family.rv;
        p.at = s.family.at;
        p.phase = Phase::Post(0);
        s.parent = p;
        for m in &mut s.members[..sc.members] {
            if m.status != Status::Established {
                *m = Member::abandoned();
            }
        }
        s.family = Family::default();
    }

    fn retry(&self, s: &mut State) {
        if self.has(Defect::DoomStopsShort) {
            // The operation admitted again inside the same attempt, P and R_P kept.
            s.family = Family {
                rv: s.parent.rv,
                at: s.parent.at,
                owner_awake: true,
                ..Family::default()
            };
            s.members = [Member::default(); MEMBERS];
            return;
        }
        self.restart_parent(s);
    }

    // ─── members ───

    fn member_actions(&self, s: &State, sc: &Scenario, i: u8, out: &mut Vec<Action>) {
        let m = &s.members[i as usize];
        let fam = &s.family;
        // D.1 as amended (slice WS-A11.2): the hand-in's step, and the acceptor's role, come
        // before anything else of the member's.
        if m.handing_in {
            out.push(Action::HandToOwner(i));
            out.push(Action::TryAccept(i));
            return;
        }
        match m.role {
            ROLE_HOLDING => return self.holder_actions(s, sc, i, out),
            ROLE_STOPPING => return out.push(Action::Release(i)),
            ROLE_RECHECKING => return out.push(Action::Recheck(i)),
            _ => {}
        }
        if fam.doomed {
            // E.3: every member polls the flag at its safepoints and abandons.
            if m.running() {
                out.push(Action::Abandon(i));
            }
            return;
        }
        let turn = fam.turn & (1 << i) != 0;
        match m.status {
            Status::Unstarted => {
                if self.ready(s, sc, i) {
                    out.push(Action::Start(i));
                }
            }
            Status::Parked => {
                if turn {
                    out.push(Action::Promote(i));
                }
            }
            Status::Running => match m.ext {
                Ext::Loaded { .. } => out.push(if self.has(Defect::SampleAfterRevalidation) {
                    Action::Revalidate(i)
                } else {
                    Action::Sample(i)
                }),
                Ext::Sampled { .. } => out.push(Action::Revalidate(i)),
                Ext::Checked { .. } => out.push(Action::Sample(i)),
                Ext::Idle => {
                    // J.3: at its next safepoint the candidate whose turn has come validates.
                    if m.mode == Mode::Candidate && turn {
                        out.push(Action::Promote(i));
                        return;
                    }
                    match sc.callbacks[i as usize].get(m.pc as usize) {
                        None => out.push(Action::Complete(i)),
                        Some(Op::FailIf(k)) => out.push(if m.acc == *k {
                            Action::Signal(i)
                        } else {
                            Action::Pass(i)
                        }),
                        Some(&op) => {
                            let l = op.location();
                            out.push(match self.grant_on(s, l, Some(i)) {
                                // J.3: a candidate parks for its turn at a preceding position's
                                // grant before the verdict reaches its evaluation.
                                Some(j)
                                    if m.mode == Mode::Candidate
                                        && j < i
                                        && !self.has(Defect::NoParking) =>
                                {
                                    Action::Park(i, l)
                                }
                                Some(_) => Action::Denied(i, l),
                                None => match op {
                                    Op::Write(..) => Action::Write(i, l),
                                    _ => Action::Read(i, l),
                                },
                            });
                        }
                    }
                }
            },
            Status::Complete | Status::Established | Status::Abandoned => {}
        }
    }

    /// The steps of member `by` holding the acceptor's role (D.1 as amended, slice WS-A11.2): the
    /// frontier's running candidate given its turn (J.3); the frontier's complete success
    /// established — the family extension's sample first when its `rv` exceeds the family's —, or
    /// any complete contribution left to the owner, whom it wakes (a failure; an invalid one, found
    /// at the validation; one it may not establish: a success with grants or with entries for the
    /// parent's record, which the runtime leaves to the owner); the role left, the owner woken, when
    /// the transaction is doomed or every position is established; and, when the frontier's member
    /// has not completed, a stop.
    fn holder_actions(&self, s: &State, sc: &Scenario, by: u8, out: &mut Vec<Action>) {
        let fam = &s.family;
        let n = sc.members;
        let f = fam.frontier as usize;
        if fam.sample.is_some() {
            // D.1 step 1 under way: its revalidation, in the validation step.
            return out.push(Action::MemberEstablish(by, f as u8));
        }
        if fam.doomed || f >= n {
            return out.push(Action::ReleaseWaking(by));
        }
        let front = &s.members[f];
        if front.mode == Mode::Candidate
            && front.running()
            && fam.turn & (1 << f) == 0
            && !self.has(Defect::NoPromotion)
        {
            return out.push(Action::MemberSetTurn(by, f as u8));
        }
        if front.status == Status::Complete {
            if let Outcome::Success(_) = front.outcome {
                if front.rv > fam.rv && !self.has(Defect::NoFamilyExtension) {
                    out.push(Action::MemberSample(by, f as u8));
                } else {
                    out.push(Action::MemberEstablish(by, f as u8));
                }
            }
            return out.push(Action::ReleaseWaking(by));
        }
        out.push(Action::StopAccepting(by));
    }

    /// A hand-in's try of the acceptor's role (slice WS-A11.2): taken when free; otherwise its
    /// holder will see the contribution — the owner in its loop, a member at its next step or its
    /// last look.
    fn try_accept(s: &mut State, i: u8) {
        s.members[i as usize].handing_in = false;
        if s.family.acceptor == NOBODY {
            s.family.acceptor = HOLDER + i;
            s.members[i as usize].role = ROLE_HOLDING;
        }
    }

    /// A member that left the role because the frontier's member had not completed looks at the
    /// frontier once more (slice WS-A11.2): it takes the role again when it is free and the
    /// frontier's contribution has come in meanwhile, and is done otherwise.
    fn recheck(s: &mut State, sc: &Scenario, i: u8) {
        let f = s.family.frontier as usize;
        let again = !s.family.doomed
            && s.family.acceptor == NOBODY
            && f < sc.members
            && s.members[f].status == Status::Complete;
        if again {
            s.family.acceptor = HOLDER + i;
            s.members[i as usize].role = ROLE_HOLDING;
        } else {
            s.members[i as usize].role = ROLE_NONE;
        }
    }

    /// The last member to settle wakes the owner (ADR-018 D.3; `Ledger::settle_established`): no
    /// member runs, hands in or holds the role any more, and the family is doomed or every position
    /// established.
    fn settlement_wake(s: &mut State, sc: &Scenario) {
        let n = sc.members;
        if s.parent.phase != Phase::Family {
            return;
        }
        let settled = !s.members[..n].iter().any(Member::running) && !Self::members_busy(s, n);
        let done = s.family.doomed
            || s.members[..n]
                .iter()
                .all(|m| m.status == Status::Established);
        if settled && done {
            s.family.owner_awake = true;
        }
    }

    fn start(&self, s: &mut State, i: u8) {
        let mode = self.mode_at_start(s, i);
        s.members[i as usize] = Member::fresh(mode, s.family.rv, s.family.at);
    }

    /// The step after a read answered `v`: a read accumulates it, an await accumulates it and
    /// moves on only when it holds the awaited value.
    fn consume(m: &mut Member, op: Op, v: u8) {
        match op {
            Op::Read(_) => {
                m.acc = mix(m.acc, v);
                m.pc += 1;
            }
            Op::Await(_, k) => {
                if v == k {
                    m.acc = mix(m.acc, v);
                    m.pc += 1;
                }
            }
            _ => unreachable!("only reads answer a value"),
        }
    }

    fn planned(sc: &Scenario, l: u8) -> bool {
        sc.plan[..sc.members].contains(&Some(l))
    }

    /// C.3's read order: own redo, D (the head only), P, the base at `rv` — recorded, a
    /// candidate's P and base reads also as witness datums.
    fn member_read(&self, s: &mut State, sc: &Scenario, i: u8, l: u8) {
        let every_read = self.has(Defect::EntryStateComparison);
        let mut m = s.members[i as usize];
        let op = sc.callbacks[i as usize][m.pc as usize];
        if Self::planned(sc, l) {
            m.verdicts[l as usize] |= ADMITTED;
        }
        let candidate = m.mode == Mode::Candidate;
        let reads_delta = !candidate || self.has(Defect::CandidateReadsDelta);
        let value = if let Some(v) = m.redo.get(l) {
            if every_read {
                m.witness.add(l, v);
            }
            Some(v)
        } else if let Some(v) = s.family.delta.get(l).filter(|_| reads_delta) {
            m.seen.add(l, v);
            if every_read {
                m.witness.add(l, v);
            }
            Some(v)
        } else if let Some(v) = s.parent.frozen.get(l) {
            m.seen.add(l, v);
            if candidate || every_read {
                m.witness.add(l, v);
            }
            Some(v)
        } else {
            let c = s.mem[l as usize];
            if c.ver <= m.rv {
                m.reads.add(l, c.ver);
                m.seen.add(l, c.val);
                if candidate || every_read {
                    m.witness.add(l, c.val);
                }
                Some(c.val)
            } else {
                m.ext = Ext::Loaded {
                    loc: l,
                    val: c.val,
                    ver: c.ver,
                };
                None
            }
        };
        if let Some(v) = value {
            Self::consume(&mut m, op, v);
        }
        s.members[i as usize] = m;
    }

    /// C.4: a member's extension revalidates every part of its view — its own read set and R_P
    /// always, R_est as the head — and rechecks the location.
    fn extension_checks(&self, s: &State, i: usize, loc: u8, ver: u8) -> Check {
        let m = &s.members[i];
        let candidate = m.mode == Mode::Candidate;
        if !s.parent.reads.hold(&s.mem) || (!candidate && !s.family.retained.hold(&s.mem)) {
            return Check::Doom;
        }
        if !m.reads.hold(&s.mem) {
            return Check::Reexecute;
        }
        let skip_recheck = candidate && self.has(Defect::ZombieRead);
        if !skip_recheck && s.mem[loc as usize].ver != ver {
            return Check::Reexecute;
        }
        Check::Holds
    }

    fn member_doom(s: &mut State, i: usize) {
        s.family.doomed = true;
        s.members[i] = Member::abandoned();
    }

    fn member_reexecute(&self, s: &mut State, i: usize) {
        let mode = self.mode_at_start(s, i as u8);
        s.members[i] = Member::fresh(mode, s.family.rv, s.family.at);
        s.family.turn &= !(1 << i);
    }

    fn member_sample(&self, s: &mut State, sc: &Scenario, i: u8) {
        let i = i as usize;
        match s.members[i].ext {
            Ext::Loaded { loc, val, ver } => {
                // ADR-019 D.3: sample first, `s := max(GVC.fetch_max(v), v)`.
                let sample = s.gvc.max(ver);
                s.gvc = sample;
                s.members[i].ext = Ext::Sampled {
                    loc,
                    val,
                    ver,
                    s: sample,
                    at: s.now(),
                };
            }
            Ext::Checked { loc, val, ver } => {
                let sample = s.gvc.max(ver);
                s.gvc = sample;
                let at = s.now();
                self.finish_extension(s, sc, i, loc, val, ver, sample, at);
            }
            _ => unreachable!("a sample follows a load"),
        }
    }

    fn member_revalidate(&self, s: &mut State, sc: &Scenario, i: u8) {
        let i = i as usize;
        let (loc, val, ver, sampled) = match s.members[i].ext {
            Ext::Sampled {
                loc,
                val,
                ver,
                s,
                at,
            } => (loc, val, ver, Some((s, at))),
            Ext::Loaded { loc, val, ver } => (loc, val, ver, None),
            _ => unreachable!("a revalidation follows a sample (or a load, revalidating first)"),
        };
        match self.extension_checks(s, i, loc, ver) {
            Check::Doom => return Self::member_doom(s, i),
            Check::Reexecute => return self.member_reexecute(s, i),
            Check::Holds => {}
        }
        match sampled {
            Some((sample, at)) => self.finish_extension(s, sc, i, loc, val, ver, sample, at),
            None => s.members[i].ext = Ext::Checked { loc, val, ver },
        }
    }

    /// The extension's last step: `rv := s`, recorded; the head raises the family's `rv`
    /// (`fetch_max`, C.4), a candidate keeps its own private.
    #[allow(clippy::too_many_arguments)]
    fn finish_extension(
        &self,
        s: &mut State,
        sc: &Scenario,
        i: usize,
        loc: u8,
        val: u8,
        ver: u8,
        sample: u8,
        at: u8,
    ) {
        let mut m = s.members[i];
        m.rv = sample;
        m.at = at;
        let raises = m.mode == Mode::Head || self.has(Defect::CandidateRaisesFamilyRv);
        if raises && sample > s.family.rv {
            s.family.rv = sample;
            s.family.at = at;
        }
        m.reads.add(loc, ver);
        m.seen.add(loc, val);
        if m.mode == Mode::Candidate || self.has(Defect::EntryStateComparison) {
            m.witness.add(loc, val);
        }
        m.ext = Ext::Idle;
        let op = sc.callbacks[i][m.pc as usize];
        Self::consume(&mut m, op, val);
        s.members[i] = m;
    }

    fn member_write(&self, s: &mut State, sc: &Scenario, i: u8, l: u8) {
        let mut m = s.members[i as usize];
        let Op::Write(_, value) = sc.callbacks[i as usize][m.pc as usize] else {
            unreachable!()
        };
        if Self::planned(sc, l) {
            m.verdicts[l as usize] |= ADMITTED;
        }
        m.redo.set(l, value.eval(m.acc));
        m.pc += 1;
        s.members[i as usize] = m;
    }

    /// I.1: another execution of the same transaction meets the grant: `OwnershipError`, which
    /// the callback handles (I.2's `#denied`); the verdict entry names its decider (D.3).
    fn member_denied(&self, s: &mut State, i: u8, l: u8) {
        let j = self
            .grant_on(s, l, Some(i))
            .expect("a denial has a decider");
        let m = &mut s.members[i as usize];
        m.verdicts[l as usize] |= 2 << j;
        m.acc = mix(m.acc, DENIED);
        m.pc += 1;
    }

    fn member_complete(&self, s: &mut State, i: u8, outcome: Outcome) {
        let m = &mut s.members[i as usize];
        m.outcome = outcome;
        m.status = Status::Complete;
        m.handing_in = true;
        if self.has(Defect::GrantReturnedAtCompletion) {
            s.family.returned |= 1 << i;
        }
    }

    /// J.3: at its turn the candidate raises the family's `rv` first when its own exceeds it,
    /// validates its witness against D and its base reads, and continues as the head or
    /// re-executes as the head.
    fn promote(&self, s: &mut State, i: u8) {
        let i = i as usize;
        let m = s.members[i];
        if m.rv > s.family.rv && !self.has(Defect::NoFamilyExtension) {
            let sample = s.gvc.max(m.rv);
            s.gvc = sample;
            if !self.family_revalidation_holds(s) {
                return Self::member_doom(s, i);
            }
            s.family.rv = sample;
            s.family.at = s.now();
        }
        if self.witness_holds(s, i) && self.base_reads_hold(s, i) {
            let m = &mut s.members[i];
            m.mode = Mode::Head;
            m.status = Status::Running;
        } else {
            s.members[i] = Member::fresh(Mode::Head, s.family.rv, s.family.at);
        }
        s.family.turn &= !(1 << i);
    }

    // ─── the ghost checks ───

    /// (E): §16.7.8's first condition, and the contribution's observations against its actual
    /// entry state E_i = S ⊕ P ⊕ A_0 ⊕ … ⊕ A_{i-1}, its base reads current.
    fn entry_state_explains(&self, s: &State, sc: &Scenario, i: usize) -> bool {
        let _ = sc;
        if (0..i).any(|j| s.members[j].status != Status::Established) {
            return false;
        }
        let mut delta = Redo::default();
        for m in &s.members[..i] {
            if let Outcome::Success(_) = m.outcome {
                delta.over(&m.redo);
            }
        }
        let entry = delta.apply(s.parent.frozen.apply(values(&s.mem)));
        let m = &s.members[i];
        m.seen.within(&entry) && m.reads.hold(&s.mem)
    }

    /// (S): the outer transaction's publication is its serial execution at the linearization
    /// point — the parent, every member in logical order on its entry state and with its entry
    /// state's authority, the parent again.
    fn publication_serializable(&self, s: &State, sc: &Scenario, point: Values) -> bool {
        let n = sc.members;
        if s.members[..n]
            .iter()
            .any(|m| m.status != Status::Established)
        {
            return false;
        }
        let serial = serial_execution(sc, point);
        serial.parent_seen == s.parent.seen
            && serial.writes == s.parent.redo
            && (0..n).all(|j| {
                let m = &s.members[j];
                serial.members[j] == (m.seen, m.verdicts, m.outcome)
            })
    }

    /// (O) for member `i` (or the parent after the fold, `i == n`): explained by S_t ⊕ P ⊕ D_f,
    /// D_f derived from the established members' observations, which S_t ⊕ P ⊕ D_j explains as
    /// well, and the parent's base reads by S_t.
    fn explains(&self, s: &State, n: usize, t: usize, i: usize, head: bool) -> bool {
        let base = values(&s.hist[t]);
        if !s.parent.seen.within(&base) {
            return false;
        }
        let entry = s.parent.frozen.apply(base);
        let mut delta = Redo::default();
        if head {
            for m in &s.members[..i.min(n)] {
                if m.status != Status::Established {
                    continue;
                }
                if !m.seen.within(&delta.apply(entry)) {
                    return false;
                }
                if let Outcome::Success(_) = m.outcome {
                    delta.over(&m.redo);
                }
            }
        }
        i >= n || s.members[i].seen.within(&delta.apply(entry))
    }

    fn views_explained(&self, s: &State) -> bool {
        let sc = self.scenario(s);
        let n = sc.members;
        let points = s.hist_len as usize;
        for i in 0..n {
            let m = &s.members[i];
            if !matches!(
                m.status,
                Status::Running | Status::Parked | Status::Complete
            ) {
                continue;
            }
            let head = m.mode == Mode::Head;
            if !(0..points).any(|t| self.explains(s, n, t, i, head)) {
                return false;
            }
        }
        // The parent after the fold: its own observations, before and after the operation, and
        // every established member's (C.6).
        !matches!(s.parent.phase, Phase::Post(_))
            || (0..points).any(|t| self.explains(s, n, t, n, true))
    }

    /// (I): every retained read — R_P and R_est — holds its recorded version at the sample point
    /// of the family's `rv`; without a family, the parent's read set at its own (ADR-019 D.3).
    fn retained_reads_hold(&self, s: &State) -> bool {
        match s.parent.phase {
            Phase::Family => {
                let at = &s.hist[s.family.at as usize];
                s.parent.reads.hold(at) && s.family.retained.hold(at)
            }
            Phase::Pre(_) | Phase::Post(_) => s.parent.reads.hold(&s.hist[s.parent.at as usize]),
            Phase::Done => true,
        }
    }
}

fn commit_writes(s: &mut State, redo: &Redo) {
    // ADR-019 D.5 under the default clock: `wv := GVC + 1`, released at `max(wv, v + 1)`.
    let wv = s.gvc + 1;
    s.gvc = wv;
    for l in 0..LOCS as u8 {
        if let Some(v) = redo.get(l) {
            let old = s.mem[l as usize];
            s.mem[l as usize] = Cell {
                val: v,
                ver: wv.max(old.ver + 1),
            };
        }
    }
    s.record();
}

/// The verdict member `i`'s access to `l` gets in its actual entry state E_i: every
/// predecessor's grant has returned (I.6), every later position's is still active (§20.13.1).
fn entry_verdict(sc: &Scenario, i: usize, l: u8) -> u8 {
    for k in i + 1..sc.members {
        if sc.plan[k] == Some(l) {
            return 2 << k;
        }
    }
    ADMITTED
}

/// (V): every verdict entry is the one E_i gives at its evaluation point (D.3).
fn verdicts_match_entry_state(sc: &Scenario, m: &Member, i: usize) -> bool {
    (0..sc.locations as u8).all(|l| m.verdicts[l as usize] & !entry_verdict(sc, i, l) == 0)
}

/// A program of reads and writes run alone on `base`: what it observed and what it wrote.
fn serial_program(ops: &[Op], base: Values) -> (Seen, Redo) {
    let mut seen = Seen::default();
    let mut redo = Redo::default();
    let mut acc = 0;
    for &op in ops {
        serial_parent_step(op, &base, &mut redo, &mut acc, &mut seen);
    }
    (seen, redo)
}

fn serial_parent_step(op: Op, base: &Values, redo: &mut Redo, acc: &mut u8, seen: &mut Seen) {
    match op {
        Op::Read(l) => {
            let v = redo.get(l).unwrap_or_else(|| {
                seen.add(l, base[l as usize]);
                base[l as usize]
            });
            *acc = mix(*acc, v);
        }
        Op::Write(l, value) => redo.set(l, value.eval(*acc)),
        _ => unreachable!("a parent reads and writes"),
    }
}

/// The outer transaction run serially on `base`: (S)'s reference.
struct Serial {
    parent_seen: Seen,
    writes: Redo,
    members: [(Seen, [u8; LOCS], Outcome); MEMBERS],
}

fn serial_execution(sc: &Scenario, base: Values) -> Serial {
    let mut parent_seen = Seen::default();
    let mut redo = Redo::default();
    let mut acc = 0;
    for &op in sc.pre {
        serial_parent_step(op, &base, &mut redo, &mut acc, &mut parent_seen);
    }
    let frozen = redo;
    let mut delta = Redo::default();
    let mut members = [(Seen::default(), [0u8; LOCS], Outcome::Pending); MEMBERS];
    for (j, slot) in members.iter_mut().enumerate().take(sc.members) {
        let mut own = Redo::default();
        let mut acc = 0;
        let mut seen = Seen::default();
        let mut verdicts = [0u8; LOCS];
        let mut outcome = None;
        for &op in sc.callbacks[j] {
            if let Op::FailIf(k) = op {
                if acc == k {
                    outcome = Some(Outcome::Failure(acc));
                    break;
                }
                continue;
            }
            let l = op.location();
            if FamilyModel::planned(sc, l) {
                let verdict = entry_verdict(sc, j, l);
                verdicts[l as usize] |= verdict;
                if verdict != ADMITTED {
                    acc = mix(acc, DENIED);
                    continue;
                }
            }
            match op {
                Op::Write(_, value) => own.set(l, value.eval(acc)),
                Op::Read(_) | Op::Await(..) => {
                    let v = own.get(l).unwrap_or_else(|| {
                        let v = delta.apply(frozen.apply(base))[l as usize];
                        seen.add(l, v);
                        v
                    });
                    if let Op::Await(_, k) = op {
                        assert_eq!(
                            v, k,
                            "scenario {}: C{j} would wait for ever in the serial execution",
                            sc.name
                        );
                    }
                    acc = mix(acc, v);
                }
                Op::FailIf(_) => unreachable!(),
            }
        }
        let outcome = outcome.unwrap_or(Outcome::Success(acc));
        if let Outcome::Success(_) = outcome {
            delta.over(&own);
        }
        *slot = (seen, verdicts, outcome);
    }
    let mut writes = frozen;
    writes.over(&delta);
    for &op in sc.post {
        serial_parent_step(op, &base, &mut writes, &mut acc, &mut parent_seen);
    }
    Serial {
        parent_seen,
        writes,
        members,
    }
}

impl Model for FamilyModel {
    type State = State;
    type Action = Action;

    fn init_states(&self) -> Vec<State> {
        self.scenarios
            .iter()
            .enumerate()
            .map(|(k, sc)| {
                let mem = [Cell::default(); LOCS];
                State {
                    scenario: u16::try_from(k).expect("at most 65 535 scenarios"),
                    mem,
                    gvc: 0,
                    hist: [mem; HIST],
                    hist_len: 1,
                    writes_left: sc.writes,
                    other: Other {
                        done: sc.other.is_empty(),
                        ..Other::default()
                    },
                    parent: Parent::default(),
                    family: Family::default(),
                    members: [Member::default(); MEMBERS],
                    broken: 0,
                }
            })
            .collect()
    }

    fn actions(&self, s: &State, out: &mut Vec<Action>) {
        // A broken property ends the behaviour, and so does the outer commit.
        if s.broken != 0 || s.parent.phase == Phase::Done {
            return;
        }
        let sc = self.scenario(s);
        self.environment_actions(s, sc, out);
        match s.parent.phase {
            Phase::Pre(pc) => out.push(match sc.pre.get(pc as usize) {
                None => Action::Admit,
                Some(Op::Read(l)) => Action::ParentRead(*l),
                Some(Op::Write(l, _)) => Action::ParentWrite(*l),
                Some(op) => unreachable!("the parent's program reads and writes: {op:?}"),
            }),
            Phase::Post(pc) => out.push(match sc.post.get(pc as usize) {
                None => Action::Commit,
                Some(Op::Read(l)) => Action::ParentRead(*l),
                Some(Op::Write(l, _)) => Action::ParentWrite(*l),
                Some(op) => unreachable!("the parent's program reads and writes: {op:?}"),
            }),
            Phase::Family => {
                self.owner_actions(s, sc, out);
                for i in 0..sc.members as u8 {
                    self.member_actions(s, sc, i, out);
                }
            }
            Phase::Done => {}
        }
    }

    fn next_state(&self, last: &State, action: Action) -> Option<State> {
        let mut s = *last;
        let sc = *self.scenario(&s);
        match action {
            Action::ParentRead(l) => self.parent_read(&mut s, l),
            Action::ParentWrite(l) => self.parent_write(&mut s, &sc, l),
            Action::Admit => self.admit(&mut s),
            Action::SetTurn(i) => s.family.turn |= 1 << i,
            Action::FamilySample(i) => self.family_sample(&mut s, i),
            Action::Establish(i) => self.establish(&mut s, &sc, i),
            Action::Fold => self.fold(&mut s, &sc),
            Action::Retry => self.retry(&mut s),
            Action::Commit => self.commit(&mut s, &sc),
            Action::Start(i) => self.start(&mut s, i),
            Action::Read(i, l) => self.member_read(&mut s, &sc, i, l),
            Action::Sample(i) => self.member_sample(&mut s, &sc, i),
            Action::Revalidate(i) => self.member_revalidate(&mut s, &sc, i),
            Action::Write(i, l) => self.member_write(&mut s, &sc, i, l),
            Action::Denied(i, l) => self.member_denied(&mut s, i, l),
            Action::Park(i, _) => s.members[i as usize].status = Status::Parked,
            Action::Pass(i) => s.members[i as usize].pc += 1,
            Action::Signal(i) => {
                let acc = s.members[i as usize].acc;
                self.member_complete(&mut s, i, Outcome::Failure(acc));
            }
            Action::Complete(i) => {
                let acc = s.members[i as usize].acc;
                self.member_complete(&mut s, i, Outcome::Success(acc));
            }
            Action::Promote(i) => self.promote(&mut s, i),
            Action::Abandon(i) => s.members[i as usize] = Member::abandoned(),
            Action::OrdinaryWrite(l) => self.ordinary_write(&mut s, l),
            Action::OtherRead(l) => self.other_read(&mut s, l),
            Action::OtherWrite(l) => self.other_write(&mut s, &sc, l),
            Action::OtherCommit => self.other_commit(&mut s, &sc),
            Action::OwnerParks => {
                s.family.owner_awake = false;
                if s.family.acceptor == OWNER {
                    s.family.acceptor = NOBODY;
                }
            }
            Action::HandToOwner(i) => {
                s.members[i as usize].handing_in = false;
                s.family.owner_awake = true;
            }
            Action::TryAccept(i) => Self::try_accept(&mut s, i),
            Action::MemberSample(_, i) => self.family_sample(&mut s, i),
            Action::MemberEstablish(by, i) => self.member_establish(&mut s, &sc, by, i),
            Action::MemberSetTurn(_, i) => s.family.turn |= 1 << i,
            Action::StopAccepting(i) => s.members[i as usize].role = ROLE_STOPPING,
            Action::Release(i) => {
                s.family.acceptor = NOBODY;
                s.members[i as usize].role = if self.has(Defect::NoRecheck) {
                    ROLE_NONE
                } else {
                    ROLE_RECHECKING
                };
            }
            Action::ReleaseWaking(by) => self.release_waking(&mut s, by),
            Action::Recheck(i) => Self::recheck(&mut s, &sc, i),
        }
        if fairness_class(action).is_some_and(|class| class > 0) {
            Self::settlement_wake(&mut s, &sc);
        }
        Some(s)
    }

    fn properties(&self) -> Vec<Property<Self>> {
        vec![
            Property::always(PROPERTY_I, |model, s| model.retained_reads_hold(s)),
            Property::always(PROPERTY_O, |model, s| model.views_explained(s)),
            Property::always(PROPERTY_E, |_, s: &State| s.broken & BROKE_E == 0),
            Property::always(PROPERTY_S, |_, s: &State| s.broken & BROKE_S == 0),
            Property::always(PROPERTY_V, |_, s: &State| s.broken & BROKE_V == 0),
        ]
    }
}

const PROPERTY_I: &str = "(I) every retained read holds at the sample point of the family's rv";
const PROPERTY_O: &str = "(O) every member's observations are explained by one S_t ⊕ P ⊕ D_f";
const PROPERTY_E: &str = "(E) an outcome is established only if its witness holds against E_i";
const PROPERTY_S: &str = "(S) every outer publication is serializable at its linearization point";
const PROPERTY_V: &str = "(V) every established verdict is the one E_i gives";
const PROPERTY_L: &str = "(L) every operation establishes every position or dooms its transaction";
const PROPERTY_T: &str = "(T) the outer transaction commits";

// ───────────────────────────────── narration ─────────────────────────────────

fn loc(l: u8) -> &'static str {
    LOCATION[l as usize]
}

fn outcome_text(o: Outcome) -> String {
    match o {
        Outcome::Pending => "pending".into(),
        Outcome::Success(a) => format!("success {a}"),
        Outcome::Failure(a) => format!("failure {a}"),
    }
}

impl FamilyModel {
    /// Why D.2 finds member `i` invalid in `s`, or `None`; at a promotion (J.3) only items 1
    /// and 2 are checked.
    fn invalidity(&self, s: &State, i: usize, promotion: bool) -> Option<String> {
        let m = &s.members[i];
        if !self.base_reads_hold(s, i) {
            let stale: Vec<String> = m
                .reads
                .entries()
                .into_iter()
                .filter(|&(l, v)| s.mem[l as usize].ver != v)
                .map(|(l, v)| format!("{}@{v} now @{}", loc(l), s.mem[l as usize].ver))
                .collect();
            return Some(format!("base read {} stale (D.2 item 1)", stale.join(", ")));
        }
        if !self.witness_holds(s, i) {
            return Some(format!(
                "witness {:?} against D {:?} (D.2 item 2)",
                m.witness, s.family.delta
            ));
        }
        if !promotion && !self.verdicts_hold(s, i) {
            return Some(
                "a verdict entry decided by a preceding position's grant (D.2 item 3)".into(),
            );
        }
        None
    }

    /// The step's kind, for the coverage count and the traces.
    fn kind(&self, b: &State, a: Action, t: &State) -> &'static str {
        let member = |i: u8| (&b.members[i as usize], &t.members[i as usize]);
        match a {
            Action::ParentRead(_) => {
                if t.parent.phase == Phase::Pre(0) {
                    "parent's read set stale at its extension: the attempt retries (ADR-019 B.6)"
                } else if t.parent.rv != b.parent.rv {
                    "parent extends its rv (ADR-019 D.3)"
                } else {
                    "parent reads"
                }
            }
            Action::ParentWrite(_) => "parent writes",
            Action::Admit => "admission (H.2)",
            Action::SetTurn(_) => "turn flag set (J.3)",
            Action::FamilySample(_) => "family extension samples (D.1 step 1)",
            Action::Establish(i) => {
                let (before, after) = member(i);
                if t.family.doomed {
                    "family extension finds R_P or R_est stale: doom (D.1 step 1, E.3)"
                } else if after.status != Status::Established {
                    "contribution invalid: re-executed (D.2, E.1)"
                } else if let Outcome::Failure(_) = after.outcome {
                    "failure established (F.1, D.4)"
                } else if before.mode == Mode::Candidate {
                    "candidate's success established against its witness (D.2 item 2)"
                } else {
                    "head's success established (D.4)"
                }
            }
            Action::Fold => "fold (C.6)",
            Action::Retry => {
                if t.parent.phase == Phase::Family {
                    "operation admitted again in the same attempt"
                } else {
                    "outer attempt retried (E.3)"
                }
            }
            Action::Commit => {
                if t.parent.phase != Phase::Done {
                    "outer commit's validation fails: retry (ADR-019 D.5)"
                } else if b.parent.redo.is_empty() {
                    "read-only outer commit at its rv (C.6)"
                } else {
                    "writing outer commit (ADR-019 D.5)"
                }
            }
            Action::Start(i) => match member(i).1.mode {
                Mode::Head => "member starts as the head",
                Mode::Candidate => "member starts as a candidate (J.2)",
            },
            Action::Read(i, l) => {
                let (before, after) = member(i);
                if after.ext != Ext::Idle {
                    "base read past the member's rv: extension begins (C.4)"
                } else if after.pc == before.pc {
                    "await spins (J.3)"
                } else if before.redo.get(l).is_some() {
                    "own redo answers (C.3 step 1)"
                } else if before.mode == Mode::Head && b.family.delta.get(l).is_some() {
                    "D answers the head (C.3 step 2)"
                } else if b.family.delta.get(l).is_some() && after.witness == before.witness {
                    "D answers a candidate"
                } else if b.parent.frozen.get(l).is_some() {
                    "P answers (C.3 step 3)"
                } else {
                    "base answers within rv (C.3 step 5)"
                }
            }
            Action::Sample(i) => match member(i).1.ext {
                Ext::Sampled { .. } => "member samples first (ADR-019 D.3)",
                _ => "member samples after revalidating",
            },
            Action::Revalidate(i) => {
                let after = member(i).1;
                if t.family.doomed && !b.family.doomed {
                    "member's extension finds R_P or R_est stale: doom (C.4, E.3)"
                } else if let Ext::Checked { .. } = after.ext {
                    "member revalidates before sampling"
                } else if after.reads == Reads::default() {
                    "member's extension fails on its own reads: re-execution (E.1)"
                } else {
                    "member's extension holds (C.4)"
                }
            }
            Action::Write(..) => "member writes into its redo",
            Action::Denied(..) => "access denied by another position's grant (I.1)",
            Action::Park(..) => "candidate parks at a preceding position's grant (J.3)",
            Action::Pass(_) => "condition passes",
            Action::Signal(_) => "candidate failure handed in (F.1)",
            Action::Complete(_) => "outcome handed in (D.1)",
            Action::Promote(i) => {
                if t.family.doomed && !b.family.doomed {
                    "promotion's family extension dooms (J.3, E.3)"
                } else if self.invalidity(b, i as usize, true).is_some() {
                    "promotion finds the candidate invalid: re-executed as the head (E.2)"
                } else {
                    "candidate promoted to head (J.3)"
                }
            }
            Action::Abandon(_) => "member abandons (E.3)",
            Action::OwnerParks => "owner parks in its join (D.1)",
            Action::HandToOwner(_) => "hand-in wakes the owner (D.1)",
            Action::TryAccept(i) => {
                if t.family.acceptor == HOLDER + i {
                    "hand-in takes the acceptor's role (lever 1)"
                } else {
                    "hand-in finds the role taken: its holder will see it (lever 1)"
                }
            }
            Action::MemberSample(..) => "member samples for the family extension (lever 1)",
            Action::MemberEstablish(by, i) => {
                let after = member(i).1;
                if t.family.doomed && !b.family.doomed {
                    "member's family extension finds R_P or R_est stale: doom (lever 1, E.3)"
                } else if after.status != Status::Established {
                    "member finds the contribution invalid: left to the owner (lever 1, E.1)"
                } else if by == i {
                    "a member establishes itself (lever 1, D.4)"
                } else {
                    "member establishes a later success (lever 1, D.4)"
                }
            }
            Action::MemberSetTurn(..) => "member sets the frontier's turn flag (lever 1, J.3)",
            Action::StopAccepting(_) => "member stops: the frontier's member runs (lever 1)",
            Action::Release(_) => "member leaves the role (lever 1)",
            Action::ReleaseWaking(_) => {
                if b.family.doomed || b.family.frontier as usize >= self.scenario(b).members {
                    "member leaves the role and wakes the owner: done or doomed (lever 1)"
                } else {
                    "member leaves a contribution to the owner and wakes it (lever 1)"
                }
            }
            Action::Recheck(i) => {
                if t.family.acceptor == HOLDER + i {
                    "member's last look takes the role again (lever 1)"
                } else {
                    "member's last look finds nothing (lever 1)"
                }
            }
            Action::OrdinaryWrite(_) => "ordinary write",
            Action::OtherRead(_) => {
                if t.other.pc == 0 {
                    "other transaction retries (read)"
                } else {
                    "other transaction reads"
                }
            }
            Action::OtherWrite(_) => "other transaction writes",
            Action::OtherCommit => {
                if t.other.done {
                    "other transaction commits"
                } else {
                    "other transaction retries (commit)"
                }
            }
        }
    }

    /// One step of a trace, in ADR-020's terms.
    fn describe(&self, b: &State, a: Action, t: &State) -> String {
        let kind = self.kind(b, a, t);
        let detail = match a {
            Action::ParentRead(l) => {
                let c = b.mem[l as usize];
                if t.parent.phase == Phase::Pre(0) {
                    format!(
                        "parent reads {}@{} above its rv {}",
                        loc(l),
                        c.ver,
                        b.parent.rv
                    )
                } else if let Some(v) = b.parent.redo.get(l) {
                    format!("parent reads {} = {v} from its own redo", loc(l))
                } else {
                    format!(
                        "parent reads {}@{} = {} (rv {})",
                        loc(l),
                        c.ver,
                        c.val,
                        t.parent.rv
                    )
                }
            }
            Action::ParentWrite(l) => {
                format!(
                    "parent writes {} := {}",
                    loc(l),
                    t.parent.redo.0[l as usize]
                )
            }
            Action::Admit => format!(
                "P = {:?} and R_P = {:?} frozen into the family, family rv {}, the plan's grants installed",
                t.parent.frozen, t.parent.reads, t.family.rv
            ),
            Action::SetTurn(i) => {
                format!("the frontier reached C{i}, a running candidate")
            }
            Action::FamilySample(i) => format!(
                "s = {}: C{i}'s rv {} exceeds the family's {}",
                t.gvc, b.members[i as usize].rv, b.family.rv
            ),
            Action::Establish(i) => {
                let m = &t.members[i as usize];
                if t.family.doomed {
                    format!(
                        "R_P {:?} or R_est {:?} no longer holds",
                        b.parent.reads, b.family.retained
                    )
                } else if m.status == Status::Established {
                    format!(
                        "C{i}'s {} established: D = {:?}, R_est = {:?}, its grant returned, frontier {}",
                        outcome_text(m.outcome),
                        t.family.delta,
                        t.family.retained,
                        t.family.frontier
                    )
                } else {
                    format!(
                        "C{i} invalid — {} — discarded, its grant kept, re-executed as the {:?}",
                        self.invalidity(b, i as usize, false)
                            .unwrap_or_else(|| "?".into()),
                        m.mode
                    )
                }
            }
            Action::Fold => format!(
                "parent redo {:?}, read set {:?}, rv {}",
                t.parent.redo, t.parent.reads, t.parent.rv
            ),
            Action::Retry => format!(
                "every member stopped, every grant returned; rv {}",
                t.parent.rv
            ),
            Action::Commit => {
                if t.parent.phase != Phase::Done {
                    format!("read set {:?} no longer holds", b.parent.reads)
                } else if b.parent.redo.is_empty() {
                    format!("read-only at rv {}", b.parent.rv)
                } else {
                    format!("publishes {:?} at wv {}", b.parent.redo, t.gvc)
                }
            }
            Action::Start(i) => {
                let m = &t.members[i as usize];
                format!("C{i} starts as the {:?}, rv {}", m.mode, m.rv)
            }
            Action::Read(i, l) => {
                let (before, after) = (&b.members[i as usize], &t.members[i as usize]);
                let c = b.mem[l as usize];
                let reads_delta =
                    before.mode == Mode::Head || self.has(Defect::CandidateReadsDelta);
                let source = if after.ext != Ext::Idle {
                    format!(
                        "base {}@{} above its rv {}: loaded",
                        loc(l),
                        c.ver,
                        before.rv
                    )
                } else if let Some(v) = before.redo.get(l) {
                    format!("own redo answers {v}")
                } else if let Some(v) = b.family.delta.get(l).filter(|_| reads_delta) {
                    format!("D answers {v}")
                } else if let Some(v) = b.parent.frozen.get(l) {
                    format!("P answers {v}")
                } else {
                    format!(
                        "base {}@{} = {} within its rv {}",
                        loc(l),
                        c.ver,
                        c.val,
                        before.rv
                    )
                };
                let witness = if after.witness != before.witness {
                    format!(", witness {:?}", after.witness)
                } else {
                    String::new()
                };
                format!("C{i} ({:?}): {source}{witness}", before.mode)
            }
            Action::Sample(i) => format!("C{i} samples GVC: s = {}", t.gvc),
            Action::Revalidate(i) => {
                let before = &b.members[i as usize];
                format!(
                    "R_P {:?}{}, its reads {:?}: rv {}, family rv {}",
                    b.parent.reads,
                    if before.mode == Mode::Head {
                        format!(", R_est {:?}", b.family.retained)
                    } else {
                        String::new()
                    },
                    before.reads,
                    t.members[i as usize].rv,
                    t.family.rv
                )
            }
            Action::Write(i, l) => format!(
                "C{i} writes {} := {} into its redo",
                loc(l),
                t.members[i as usize].redo.0[l as usize]
            ),
            Action::Denied(i, l) => {
                let j = self.grant_on(b, l, Some(i)).unwrap_or(NONE);
                format!(
                    "C{i}'s access to {} meets C{j}'s grant: OwnershipError, handled; its verdict entry's decider is position {j}",
                    loc(l)
                )
            }
            Action::Park(i, l) => {
                let j = self.grant_on(b, l, Some(i)).unwrap_or(NONE);
                format!(
                    "C{i}'s access to {} meets C{j}'s grant, a preceding position's: parks on WaitReason::Turn",
                    loc(l)
                )
            }
            Action::Pass(i) => format!("acc {}", b.members[i as usize].acc),
            Action::Signal(i) | Action::Complete(i) => {
                let m = &t.members[i as usize];
                format!(
                    "C{i}'s {}: reads {:?}, witness {:?}, redo {:?}",
                    outcome_text(m.outcome),
                    m.reads,
                    m.witness,
                    m.redo
                )
            }
            Action::Promote(i) => {
                let before = &b.members[i as usize];
                match self.invalidity(b, i as usize, true) {
                    Some(why) if !t.family.doomed => format!("C{i}: {why}"),
                    _ => format!(
                        "C{i}: witness {:?}, base reads {:?}",
                        before.witness, before.reads
                    ),
                }
            }
            Action::Abandon(i) => format!("C{i} discards its contribution and settles"),
            Action::OwnerParks => format!(
                "nothing for the owner: role {} afterwards, frontier {}",
                holder_text(t.family.acceptor),
                b.family.frontier
            ),
            Action::HandToOwner(i) => format!("C{i}'s contribution waits in its slot"),
            Action::TryAccept(i) => format!(
                "C{i}'s contribution in its slot; the role {} before",
                holder_text(b.family.acceptor)
            ),
            Action::MemberSample(by, i) => format!(
                "C{by}: s = {}: C{i}'s rv {} exceeds the family's {}",
                t.gvc, b.members[i as usize].rv, b.family.rv
            ),
            Action::MemberEstablish(by, i) => {
                let m = &t.members[i as usize];
                if t.family.doomed {
                    format!(
                        "C{by}: R_P {:?} or R_est {:?} no longer holds",
                        b.parent.reads, b.family.retained
                    )
                } else if m.status == Status::Established {
                    format!(
                        "C{by} establishes C{i}'s {}: D = {:?}, R_est = {:?}, its grant returned, frontier {}",
                        outcome_text(m.outcome),
                        t.family.delta,
                        t.family.retained,
                        t.family.frontier
                    )
                } else {
                    format!(
                        "C{i} invalid — {} — left to the owner, which is woken",
                        self.invalidity(b, i as usize, false)
                            .unwrap_or_else(|| "?".into())
                    )
                }
            }
            Action::MemberSetTurn(by, i) => {
                format!("C{by}: the frontier reached C{i}, a running candidate")
            }
            Action::StopAccepting(i) => format!(
                "C{i}: the frontier's C{} has not completed",
                b.family.frontier
            ),
            Action::Release(i) => format!("C{i}: the role free"),
            Action::ReleaseWaking(i) => format!(
                "C{i}: the role free, frontier {}, the owner {}",
                b.family.frontier,
                if t.family.owner_awake {
                    "awake"
                } else {
                    "still parked"
                }
            ),
            Action::Recheck(i) => format!(
                "C{i}: the frontier's C{} {}",
                b.family.frontier,
                if t.family.acceptor == HOLDER + i {
                    "has completed: the role taken again"
                } else {
                    "has not completed, or the role is taken"
                }
            ),
            Action::OrdinaryWrite(l) => format!(
                "{} := {} at version {} (no tick)",
                loc(l),
                t.mem[l as usize].val,
                t.mem[l as usize].ver
            ),
            Action::OtherRead(l) => format!(
                "{}@{} = {}",
                loc(l),
                b.mem[l as usize].ver,
                b.mem[l as usize].val
            ),
            Action::OtherWrite(l) => format!("{} := {}", loc(l), t.other.redo.0[l as usize]),
            Action::OtherCommit => {
                if t.other.done {
                    format!("publishes {:?} at wv {}", b.other.redo, t.gvc)
                } else {
                    "its validation fails".into()
                }
            }
        };
        format!("{detail}   [{kind}]")
    }

    /// Why the path ending in `step` breaks `property`.
    fn violation(&self, step: &(State, Action, State), property: &str) -> String {
        let (b, a, s) = (&step.0, step.1, &step.2);
        let sc = self.scenario(s);
        if property == PROPERTY_E || property == PROPERTY_V {
            let (Action::Establish(i) | Action::MemberEstablish(_, i)) = a else {
                return format!("{a:?} broke it");
            };
            let i = i as usize;
            let m = &b.members[i];
            if let Some(j) = (0..i).find(|&j| b.members[j].status != Status::Established) {
                return format!(
                    "C{i} is established while C{j}, which precedes it, is not (§16.7.8 condition 1)"
                );
            }
            if property == PROPERTY_V {
                let wrong: Vec<String> = (0..sc.locations as u8)
                    .filter(|&l| m.verdicts[l as usize] & !entry_verdict(sc, i, l) != 0)
                    .map(|l| {
                        format!(
                            "C{i} recorded {} for {}, E_{i} gives {}",
                            verdict_text(m.verdicts[l as usize]),
                            loc(l),
                            verdict_text(entry_verdict(sc, i, l))
                        )
                    })
                    .collect();
                return wrong.join("; ");
            }
            let mut delta = Redo::default();
            for p in &b.members[..i] {
                if let Outcome::Success(_) = p.outcome {
                    delta.over(&p.redo);
                }
            }
            let entry = delta.apply(b.parent.frozen.apply(values(&b.mem)));
            let mut wrong = Vec::new();
            for l in 0..LOCS as u8 {
                for v in 0..VALUES {
                    if m.seen.0[l as usize] & 1 << v != 0 && entry[l as usize] != v {
                        wrong.push(format!(
                            "C{i} observed {} = {v}, E_{i} holds {}",
                            loc(l),
                            entry[l as usize]
                        ));
                    }
                }
            }
            for (l, v) in m.reads.entries() {
                if b.mem[l as usize].ver != v {
                    wrong.push(format!(
                        "its base read {}@{v} is not current (@{})",
                        loc(l),
                        b.mem[l as usize].ver
                    ));
                }
            }
            return wrong.join("; ");
        }
        if property == PROPERTY_S {
            if a == Action::OtherCommit {
                let (seen, writes) = serial_program(sc.other, values(&b.mem));
                return format!(
                    "the other transaction observed {:?} and wrote {:?}; run alone at its commit it observes {seen:?} and writes {writes:?}",
                    b.other.seen, b.other.redo
                );
            }
            if let Some(j) = (0..sc.members).find(|&j| b.members[j].status != Status::Established) {
                return format!("the outer transaction publishes without C{j}'s outcome");
            }
            let point = if b.parent.redo.is_empty() {
                values(&b.hist[b.parent.at as usize])
            } else {
                values(&b.mem)
            };
            let serial = serial_execution(sc, point);
            let mut wrong = Vec::new();
            if serial.writes != b.parent.redo {
                wrong.push(format!(
                    "it publishes {:?}, the serial execution {:?}",
                    b.parent.redo, serial.writes
                ));
            }
            if serial.parent_seen != b.parent.seen {
                wrong.push(format!(
                    "the parent observed {:?}, serially {:?}",
                    b.parent.seen, serial.parent_seen
                ));
            }
            for j in 0..sc.members {
                let m = &b.members[j];
                let (seen, verdicts, outcome) = serial.members[j];
                if (seen, verdicts, outcome) != (m.seen, m.verdicts, m.outcome) {
                    wrong.push(format!(
                        "C{j} observed {:?} with {}, serially {seen:?} with {}",
                        m.seen,
                        outcome_text(m.outcome),
                        outcome_text(outcome)
                    ));
                }
            }
            return format!(
                "serial execution at the linearization point {point:?}: {}",
                wrong.join("; ")
            );
        }
        if property == PROPERTY_I {
            let (reads, at) = match s.parent.phase {
                Phase::Family => {
                    let mut r = s.parent.reads;
                    r.union(s.family.retained);
                    (r, s.family.at)
                }
                _ => (s.parent.reads, s.parent.at),
            };
            let point = &s.hist[at as usize];
            let failing: Vec<String> = reads
                .entries()
                .into_iter()
                .filter(|&(l, v)| point[l as usize].ver != v)
                .map(|(l, v)| {
                    format!(
                        "{}@{v} (there {}@{})",
                        loc(l),
                        loc(l),
                        point[l as usize].ver
                    )
                })
                .collect();
            return format!(
                "retained reads that do not hold at the rv's sample point S_{at}: {}",
                failing.join(", ")
            );
        }
        if property == PROPERTY_O {
            for i in 0..sc.members {
                let m = &s.members[i];
                let live = matches!(
                    m.status,
                    Status::Running | Status::Parked | Status::Complete
                );
                let head = m.mode == Mode::Head;
                if live
                    && !(0..s.hist_len as usize).any(|t| self.explains(s, sc.members, t, i, head))
                {
                    return format!(
                        "C{i} ({:?}) observed {:?} and the parent {:?}: no committed state S_0..S_{} explains them",
                        m.mode,
                        m.seen,
                        s.parent.seen,
                        s.hist_len - 1
                    );
                }
            }
            return format!(
                "the parent's view {:?} after the fold is not explained",
                s.parent.seen
            );
        }
        format!("{a:?} broke it")
    }

    /// Why the path `steps` ends in a state that breaks `property`.
    fn why(&self, steps: &[(State, Action, State)], property: &str) -> String {
        steps.last().map_or_else(
            || "the initial state breaks it".into(),
            |step| self.violation(step, property),
        )
    }
}

fn verdict_text(bits: u8) -> String {
    let mut parts = Vec::new();
    if bits & ADMITTED != 0 {
        parts.push("admitted".to_string());
    }
    for j in 0..MEMBERS {
        if bits & 2 << j != 0 {
            parts.push(format!("OwnershipError decided by C{j}'s grant"));
        }
    }
    parts.join(" and ")
}

/// A trace: the scenario, then each step.
fn narrate(model: &FamilyModel, steps: &[(State, Action, State)]) -> String {
    let mut out = String::new();
    if let Some((first, _, _)) = steps.first() {
        out.push_str(&scenario_text(model.scenario(first)));
    }
    for (k, (b, a, t)) in steps.iter().enumerate() {
        out.push_str(&format!(
            "  {:>2}. {:?} — {}\n",
            k + 1,
            a,
            model.describe(b, *a, t)
        ));
    }
    out
}

fn scenario_text(sc: &Scenario) -> String {
    let mut out = format!("  scenario {:?} ({})\n", sc.name, sc.exercises);
    out.push_str(&format!(
        "    window {}; parent {:?} … {:?}; ordinary writes {}; other transaction {:?}\n",
        if sc.window > 1 {
            format!("{} (M6b)", sc.window)
        } else {
            "1, serial (M6a)".to_string()
        },
        sc.pre,
        sc.post,
        sc.writes,
        sc.other
    ));
    for i in 0..sc.members {
        out.push_str(&format!(
            "    C{i}: {:?}{}\n",
            sc.callbacks[i],
            sc.plan[i].map_or(String::new(), |l| format!(
                ", its plan's exclusive grant over {}",
                loc(l)
            ))
        ));
    }
    out
}

fn path_steps(path: Path<State, Action>) -> Vec<(State, Action, State)> {
    let pairs = path.into_vec();
    pairs
        .windows(2)
        .map(|w| (w[0].0, w[0].1.expect("a step has an action"), w[1].0))
        .collect()
}

/// A liveness counterexample: the path to it, then the cycle a fair behaviour repeats for ever.
fn narrate_lasso(model: &FamilyModel, lasso: &Lasso) -> String {
    let mut out = narrate(model, &lasso.stem);
    if lasso.cycle.is_empty() {
        out.push_str(&format!("  and then nothing: {}\n", lasso.note));
    } else {
        if lasso.stem.is_empty() {
            out.push_str(&scenario_text(model.scenario(&lasso.cycle[0].0)));
        }
        out.push_str(&format!("  then, for ever — {}:\n", lasso.note));
        for (k, (b, a, t)) in lasso.cycle.iter().enumerate() {
            out.push_str(&format!(
                "   ↺{:>2}. {:?} — {}\n",
                k + 1,
                a,
                model.describe(b, *a, t)
            ));
        }
    }
    out
}

// ───────────────────── (L): the liveness check under weak fairness ─────────────────────

/// The fairness classes of a scenario: the owner (bit 0) and each member (bit 1 + i).
fn fair_classes(sc: &Scenario) -> u8 {
    1 | (((1u16 << sc.members) - 1) << 1) as u8
}

/// (L)'s premise: the parent is parked in its operation's join, the operation unresolved — it
/// leaves the join through the fold, every position established, or through the retry of its
/// doomed attempt.
const OPERATION_UNRESOLVED: u8 = 1;
/// (T)'s premise: the outer transaction has not committed.
const UNCOMMITTED: u8 = 2;

/// The liveness premises a state satisfies. A state that broke a safety property ends its
/// behaviour there and is no liveness counterexample.
fn premises(s: &State) -> u8 {
    if s.broken != 0 {
        return 0;
    }
    let mut p = 0;
    if s.parent.phase == Phase::Family {
        p |= OPERATION_UNRESOLVED;
    }
    if s.parent.phase != Phase::Done {
        p |= UNCOMMITTED;
    }
    p
}

const NO_CLASS: u8 = u8::MAX;

/// Passes a fingerprint through as its own hash.
#[derive(Default)]
struct IdHasher(u64);

impl Hasher for IdHasher {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.0 = self.0.rotate_left(8) ^ u64::from(b);
        }
    }

    fn write_u64(&mut self, n: u64) {
        self.0 = n;
    }
}

fn fingerprint(s: &State) -> u64 {
    let mut h = DefaultHasher::new();
    s.hash(&mut h);
    h.finish()
}

/// The reachable state graph, enumerated through the same `Model` that stateright checks: (L)
/// needs the graph's cycles, which stateright 0.31 does not expose — its `eventually`
/// properties are judged at terminal states only ("only work correctly on acyclic paths").
#[derive(Default)]
struct Graph {
    /// The state each state was first reached from (`u32::MAX` for an initial state), and the
    /// index of that action (of the initial state).
    parent: Vec<u32>,
    via: Vec<u16>,
    /// The edges of state `v` are `start[v]..start[v + 1]`.
    start: Vec<u32>,
    to: Vec<u32>,
    class: Vec<u8>,
    action: Vec<u8>,
    premises: Vec<u8>,
    enabled: Vec<u8>,
    fair: Vec<u8>,
    kinds: BTreeMap<&'static str, usize>,
}

impl Graph {
    fn states(&self) -> usize {
        self.premises.len()
    }
}

fn enumerate(model: &FamilyModel) -> Graph {
    let mut ids: HashMap<u64, u32, BuildHasherDefault<IdHasher>> = HashMap::default();
    let mut queue = VecDeque::new();
    let mut g = Graph::default();
    for (k, s) in model.init_states().into_iter().enumerate() {
        if ids.insert(fingerprint(&s), g.parent.len() as u32).is_none() {
            g.parent.push(u32::MAX);
            g.via
                .push(u16::try_from(k).expect("at most 65 535 scenarios"));
            queue.push_back(s);
        }
    }
    let mut actions = Vec::new();
    let mut id = 0u32;
    while let Some(s) = queue.pop_front() {
        g.start.push(g.to.len() as u32);
        g.premises.push(premises(&s));
        g.fair.push(fair_classes(model.scenario(&s)));
        actions.clear();
        model.actions(&s, &mut actions);
        let mut enabled = 0u8;
        for (k, &a) in actions.iter().enumerate() {
            let class = fairness_class(a);
            if let Some(c) = class {
                enabled |= 1 << c;
            }
            let t = model
                .next_state(&s, a)
                .expect("every action has a successor");
            *g.kinds.entry(model.kind(&s, a, &t)).or_default() += 1;
            let next = g.parent.len() as u32;
            let target = *ids.entry(fingerprint(&t)).or_insert_with(|| {
                g.parent.push(id);
                g.via.push(k as u16);
                queue.push_back(t);
                next
            });
            g.to.push(target);
            g.class.push(class.unwrap_or(NO_CLASS));
            g.action.push(k as u8);
        }
        g.enabled.push(enabled);
        id += 1;
    }
    g.start.push(g.to.len() as u32);
    g
}

/// A liveness counterexample: a path to states that satisfy the premise and that a weakly fair
/// behaviour can stay in for ever, and a cycle through them (none when it is stuck in one).
struct Lasso {
    stem: Vec<(State, Action, State)>,
    cycle: Vec<(State, Action, State)>,
    note: String,
}

/// Tarjan's strongly connected components of the states that satisfy `premise`. A component is
/// a counterexample when every fairness class is disabled somewhere in it or takes a step
/// inside it — a weakly fair behaviour can then visit all of it for ever —, and so is a single
/// such state in which neither the owner nor any member can take a step.
fn fair_pending_cycle(model: &FamilyModel, g: &Graph, premise: u8) -> Option<Lasso> {
    const UNSEEN: u32 = u32::MAX;
    let n = g.states();
    let held = |v: usize| g.premises[v] & premise != 0;
    let mut index = vec![UNSEEN; n];
    let mut low = vec![0u32; n];
    let mut comp = vec![UNSEEN; n];
    let mut on_stack = vec![false; n];
    let mut stack: Vec<u32> = Vec::new();
    let mut calls: Vec<(u32, u32)> = Vec::new();
    let mut counter = 0u32;
    let mut comps = 0u32;
    for root in 0..n as u32 {
        if !held(root as usize) || index[root as usize] != UNSEEN {
            continue;
        }
        index[root as usize] = counter;
        low[root as usize] = counter;
        counter += 1;
        stack.push(root);
        on_stack[root as usize] = true;
        calls.push((root, g.start[root as usize]));
        while let Some(&(v, e)) = calls.last() {
            let vu = v as usize;
            if e < g.start[vu + 1] {
                calls.last_mut().expect("a frame").1 = e + 1;
                let w = g.to[e as usize];
                let wu = w as usize;
                if !held(wu) {
                    continue;
                }
                if index[wu] == UNSEEN {
                    index[wu] = counter;
                    low[wu] = counter;
                    counter += 1;
                    stack.push(w);
                    on_stack[wu] = true;
                    calls.push((w, g.start[wu]));
                } else if on_stack[wu] {
                    low[vu] = low[vu].min(index[wu]);
                }
            } else {
                calls.pop();
                if let Some(&(u, _)) = calls.last() {
                    low[u as usize] = low[u as usize].min(low[vu]);
                }
                if low[vu] == index[vu] {
                    let mut members = Vec::new();
                    loop {
                        let w = stack.pop().expect("the component's states");
                        on_stack[w as usize] = false;
                        comp[w as usize] = comps;
                        members.push(w);
                        if w == v {
                            break;
                        }
                    }
                    if let Some(lasso) = judge(model, g, &members, comps, &comp) {
                        return Some(lasso);
                    }
                    comps += 1;
                }
            }
        }
    }
    None
}

fn class_names(mask: u8) -> String {
    let names: Vec<String> = (0..8)
        .filter(|b| mask & 1 << b != 0)
        .map(|b| {
            if b == 0 {
                "the owner".to_string()
            } else {
                format!("C{}", b - 1)
            }
        })
        .collect();
    if names.is_empty() {
        "none".into()
    } else {
        names.join(", ")
    }
}

fn judge(model: &FamilyModel, g: &Graph, members: &[u32], c: u32, comp: &[u32]) -> Option<Lasso> {
    let fair = g.fair[members[0] as usize];
    let mut disabled = 0u8;
    let mut taken = 0u8;
    let mut internal = false;
    for &u in members {
        let uu = u as usize;
        disabled |= fair & !g.enabled[uu];
        for e in g.start[uu]..g.start[uu + 1] {
            if comp[g.to[e as usize] as usize] == c {
                internal = true;
                if g.class[e as usize] != NO_CLASS {
                    taken |= 1 << g.class[e as usize];
                }
            }
        }
    }
    let entry = members[0];
    if !internal {
        if g.enabled[entry as usize] & fair != 0 {
            return None;
        }
        return Some(Lasso {
            stem: replay_to(model, g, entry),
            cycle: Vec::new(),
            note: "neither the owner nor a member can take a step".into(),
        });
    }
    if (disabled | taken) & fair != fair {
        return None;
    }
    Some(Lasso {
        stem: replay_to(model, g, entry),
        cycle: cycle_through(model, g, entry, c, comp),
        note: format!(
            "a weakly fair behaviour can stay in these {} state(s) for ever — steps by {}; disabled in one of them: {}",
            members.len(),
            class_names(taken & fair),
            class_names(disabled & !taken & fair)
        ),
    })
}

fn replay(model: &FamilyModel, mut s: State, indices: &[u8]) -> Vec<(State, Action, State)> {
    let mut steps = Vec::new();
    let mut actions = Vec::new();
    for &k in indices {
        actions.clear();
        model.actions(&s, &mut actions);
        let a = actions[k as usize];
        let t = model.next_state(&s, a).expect("a successor");
        steps.push((s, a, t));
        s = t;
    }
    steps
}

fn root_state(model: &FamilyModel, g: &Graph, mut v: u32) -> (State, Vec<u8>) {
    let mut indices = Vec::new();
    while g.parent[v as usize] != u32::MAX {
        indices.push(g.via[v as usize] as u8);
        v = g.parent[v as usize];
    }
    indices.reverse();
    (model.init_states()[g.via[v as usize] as usize], indices)
}

fn replay_to(model: &FamilyModel, g: &Graph, target: u32) -> Vec<(State, Action, State)> {
    let (init, indices) = root_state(model, g, target);
    replay(model, init, &indices)
}

/// A shortest cycle from `entry` back to it inside component `c`.
fn cycle_through(
    model: &FamilyModel,
    g: &Graph,
    entry: u32,
    c: u32,
    comp: &[u32],
) -> Vec<(State, Action, State)> {
    let mut back: HashMap<u32, (u32, u8)> = HashMap::new();
    let mut queue = VecDeque::from([entry]);
    let mut closing = None;
    'search: while let Some(v) = queue.pop_front() {
        for e in g.start[v as usize]..g.start[v as usize + 1] {
            let w = g.to[e as usize];
            if comp[w as usize] != c {
                continue;
            }
            if w == entry {
                closing = Some((v, g.action[e as usize]));
                break 'search;
            }
            if let std::collections::hash_map::Entry::Vacant(slot) = back.entry(w) {
                slot.insert((v, g.action[e as usize]));
                queue.push_back(w);
            }
        }
    }
    let (mut v, last) = closing.expect("a component with an internal edge has a cycle");
    let mut indices = vec![last];
    while v != entry {
        let (u, k) = back[&v];
        indices.push(k);
        v = u;
    }
    indices.reverse();
    let (init, path) = root_state(model, g, entry);
    let start = replay(model, init, &path)
        .last()
        .map_or(init, |step| step.2);
    replay(model, start, &indices)
}

// ───────────────────────────────── the scenarios ─────────────────────────────────

const NO_PLAN: [Option<u8>; MEMBERS] = [None; MEMBERS];

/// The bounded configuration (`cargo test`, so `scripts/check.sh`): two members, two shared
/// locations, one ordinary write, and the other transaction where a scenario needs a commit of
/// two locations.
const BOUNDED: &[Scenario] = &[
    Scenario {
        name: "stale-failure",
        exercises: "§20.11's example, R-20.11-01, F-34.3-003; C.3, D.2 item 2, E.1, F.4",
        members: 2,
        locations: 2,
        window: 2,
        plan: NO_PLAN,
        pre: &[Op::Read(Y)],
        callbacks: [
            &[Op::Write(X, Val::Const(1))],
            &[Op::Read(X), Op::FailIf(0)],
            &[],
        ],
        post: &[],
        writes: 2,
        other: OTHER2,
    },
    Scenario {
        name: "mixed-versions",
        exercises: "F-34.3-059, 066: a commit publishes x and y between members' reads; C.4, C.5, E.3; the read-only commit after a fold (C.6)",
        members: 2,
        locations: 2,
        window: 2,
        plan: NO_PLAN,
        pre: &[],
        callbacks: [&[Op::Read(X)], &[Op::Read(X), Op::Read(Y)], &[]],
        post: &[],
        writes: 2,
        other: OTHER2,
    },
    Scenario {
        name: "later-outcome",
        exercises: "F-34.3-063, 061: C1's failure or write derived from C0's delta, C0's base read made stale; M6a's heads, the fold and the parent's later read (C.6)",
        members: 2,
        locations: 2,
        window: 1,
        plan: NO_PLAN,
        pre: &[],
        callbacks: [
            &[Op::Read(Y), Op::Write(X, Val::Plus(1))],
            &[Op::Read(X), Op::FailIf(2), Op::Write(Y, Val::Plus(1))],
            &[],
        ],
        post: &[Op::Read(Y)],
        writes: 2,
        other: OTHER2,
    },
    Scenario {
        name: "authority-counterexample",
        exercises: "§20.13.2, R-20.13.2-01, E-33.6-26: C1's grant denies C0, whatever the physical order; I.1, I.2, D.3",
        members: 2,
        locations: 2,
        window: 2,
        plan: [None, Some(X), None],
        pre: &[],
        callbacks: [&[Op::Read(X)], &[Op::Write(X, Val::Const(3))], &[]],
        post: &[],
        writes: 2,
        other: OTHER2,
    },
    Scenario {
        name: "preceding-grant",
        exercises: "D35 question 10: C1 run ahead meets C0's grant, parks for its turn and performs the access then; J.3, D.2 item 3, D.3",
        members: 2,
        locations: 2,
        window: 2,
        plan: [Some(X), None, None],
        pre: &[],
        callbacks: [&[Op::Write(X, Val::Const(2))], &[Op::Read(X)], &[]],
        post: &[],
        writes: 2,
        other: OTHER2,
    },
    Scenario {
        name: "spin",
        exercises: "J.3: a candidate spinning on a flag its predecessor sets is promoted or restarted at its turn",
        members: 2,
        locations: 2,
        window: 2,
        plan: NO_PLAN,
        pre: &[],
        callbacks: [&[Op::Write(X, Val::Const(1))], &[Op::Await(X, 1)], &[]],
        post: &[],
        writes: 2,
        other: OTHER2,
    },
    Scenario {
        name: "scratch",
        exercises: "§16.7.9's example, F-34.3-060: a failure payload derived from a read the member's own write explains",
        members: 2,
        locations: 2,
        window: 2,
        plan: NO_PLAN,
        pre: &[],
        callbacks: [
            &[Op::Write(X, Val::Const(2)), Op::Read(X), Op::FailIf(2)],
            &[Op::Read(Y)],
            &[],
        ],
        post: &[],
        writes: 2,
        other: OTHER2,
    },
    Scenario {
        name: "trigger",
        exercises: "R.5's trigger: a member's extension finds the parent's retained read stale and dooms the transaction; E.3",
        members: 2,
        locations: 2,
        window: 2,
        plan: NO_PLAN,
        pre: &[Op::Read(Y), Op::Write(X, Val::Plus(1))],
        callbacks: [&[Op::Read(X)], &[Op::Read(Y)], &[]],
        post: &[],
        writes: 2,
        other: OTHER2,
    },
    Scenario {
        name: "stale-success",
        exercises: "the head's own establishment (Q.2's first lever, slice WS-A11.2): C1 runs ahead and succeeds on x before C0 writes it; whoever establishes C1 — the owner, C0 after itself, C1 itself — checks its datum against D (D.2 item 2), and an invalid one is the owner's",
        members: 2,
        locations: 2,
        window: 2,
        plan: NO_PLAN,
        pre: &[],
        callbacks: [&[Op::Write(X, Val::Const(1))], &[Op::Read(X)], &[]],
        post: &[],
        writes: 2,
        other: OTHER2,
    },
];

/// The other transaction of the full bound over two locations: a commit of x and y together.
const OTHER2: &[Op] = &[Op::Write(X, Val::Const(2)), Op::Write(Y, Val::Const(3))];
/// … and over three: it reads z, whose writers then conflict with it, and writes x and y.
const OTHER3: &[Op] = &[
    Op::Read(Z),
    Op::Write(X, Val::Plus(2)),
    Op::Write(Y, Val::Plus(3)),
];

/// The full bound's scenarios of three members and three locations.
const THREE: &[Scenario] = &[
    Scenario {
        name: "stale-failure-3",
        exercises: "§20.11 with C2's other work, R-20.11-01, F-34.3-064: the discarded candidate failure cancels nothing",
        members: 3,
        locations: 3,
        window: 3,
        plan: NO_PLAN,
        pre: &[Op::Read(Y)],
        callbacks: [
            &[Op::Write(X, Val::Const(1))],
            &[Op::Read(X), Op::FailIf(0)],
            &[Op::Read(Z), Op::Write(Y, Val::Plus(1))],
        ],
        post: &[Op::Read(Y)],
        writes: 2,
        other: OTHER3,
    },
    Scenario {
        name: "mixed-versions-3",
        exercises: "F-34.3-059, 066: heads and candidates across a commit of x and y; every family extension revalidates R_est",
        members: 3,
        locations: 3,
        window: 3,
        plan: NO_PLAN,
        pre: &[],
        callbacks: [
            &[Op::Read(X)],
            &[Op::Read(X), Op::Read(Y)],
            &[Op::Read(Y), Op::Read(Z)],
        ],
        post: &[],
        writes: 2,
        other: OTHER3,
    },
    Scenario {
        name: "later-outcome-3",
        exercises: "F-34.3-063 as written: C0 reads y and writes x, C1 reads x and writes z, C2 depends on z; M6a's heads",
        members: 3,
        locations: 3,
        window: 1,
        plan: NO_PLAN,
        pre: &[],
        callbacks: [
            &[Op::Read(Y), Op::Write(X, Val::Plus(1))],
            &[Op::Read(X), Op::Write(Z, Val::Plus(1))],
            &[Op::Read(Z), Op::FailIf(3)],
        ],
        post: &[Op::Read(Y)],
        writes: 2,
        other: OTHER3,
    },
    Scenario {
        name: "later-outcome-3-ahead",
        exercises: "F-34.3-063 with the window of two: candidates validated by datum against a delta that grows",
        members: 3,
        locations: 3,
        window: 2,
        plan: NO_PLAN,
        pre: &[],
        callbacks: [
            &[Op::Read(Y), Op::Write(X, Val::Plus(1))],
            &[Op::Read(X), Op::Write(Z, Val::Plus(1))],
            &[Op::Read(Z), Op::FailIf(3)],
        ],
        post: &[Op::Read(Y)],
        writes: 2,
        other: OTHER3,
    },
    Scenario {
        name: "authority-3",
        exercises: "§20.13: C0 denied by C1's grant, C1 by C2's; C2 parks at C1's and reads C1's write after its turn; D.3, J.3",
        members: 3,
        locations: 3,
        window: 3,
        plan: [None, Some(X), Some(Z)],
        pre: &[],
        callbacks: [
            &[Op::Read(X)],
            &[Op::Write(X, Val::Const(3)), Op::Read(Z)],
            &[Op::Write(Z, Val::Const(2)), Op::Read(X)],
        ],
        post: &[Op::Read(X)],
        writes: 2,
        other: OTHER3,
    },
    Scenario {
        name: "preceding-grant-3",
        exercises: "D35 question 10: C1 meets a preceding and a later grant, C2 a preceding one; J.3, D.2 item 3",
        members: 3,
        locations: 3,
        window: 3,
        plan: [Some(X), None, Some(Y)],
        pre: &[],
        callbacks: [
            &[Op::Write(X, Val::Const(2))],
            &[Op::Read(X), Op::Read(Y)],
            &[Op::Write(Y, Val::Const(1)), Op::Read(X)],
        ],
        post: &[],
        writes: 2,
        other: OTHER3,
    },
    Scenario {
        name: "spin-3",
        exercises: "J.3 along a chain: C1 awaits C0's flag, C2 awaits C1's",
        members: 3,
        locations: 3,
        window: 3,
        plan: NO_PLAN,
        pre: &[],
        callbacks: [
            &[Op::Write(X, Val::Const(1))],
            &[Op::Await(X, 1), Op::Write(Y, Val::Const(1))],
            &[Op::Await(Y, 1)],
        ],
        post: &[],
        writes: 2,
        other: OTHER3,
    },
    Scenario {
        name: "shadowing-3",
        exercises: "C.3's read order: P shadowed by C1's write in D, a candidate's datum from P against it",
        members: 3,
        locations: 3,
        window: 3,
        plan: NO_PLAN,
        pre: &[Op::Write(X, Val::Const(1))],
        callbacks: [
            &[Op::Read(X), Op::Write(Y, Val::Plus(0))],
            &[Op::Write(X, Val::Const(2))],
            &[Op::Read(X), Op::Read(Y)],
        ],
        post: &[Op::Read(X)],
        writes: 2,
        other: OTHER3,
    },
    Scenario {
        name: "trigger-3",
        exercises: "R.5's trigger with three members, P in their view; E.3",
        members: 3,
        locations: 3,
        window: 3,
        plan: NO_PLAN,
        pre: &[Op::Read(Y), Op::Write(X, Val::Plus(1))],
        callbacks: [
            &[Op::Read(X)],
            &[Op::Read(Y)],
            &[Op::Read(Z), Op::Write(X, Val::Plus(2))],
        ],
        post: &[],
        writes: 2,
        other: OTHER3,
    },
    Scenario {
        name: "failure-witness-3",
        exercises: "F-34.3-061, 066: a failed member's reads retained in R_est, validated by family extensions and the outer commit",
        members: 3,
        locations: 3,
        window: 2,
        plan: NO_PLAN,
        pre: &[],
        callbacks: [
            &[Op::Read(X), Op::FailIf(0)],
            &[Op::Read(Y)],
            &[Op::Read(Z), Op::Write(Y, Val::Plus(1))],
        ],
        post: &[Op::Read(X)],
        writes: 2,
        other: OTHER3,
    },
];

/// The two-member sweep's callbacks: every pair of them runs as C0 and C1 under every plan,
/// window and parent program below, so that interactions no named scenario anticipates are
/// explored too.
const SWEEP_CALLBACKS: &[&[Op]] = &[
    &[Op::Read(X)],
    &[Op::Read(Y)],
    &[Op::Write(X, Val::Const(1))],
    &[Op::Read(X), Op::Write(Y, Val::Plus(1))],
    &[Op::Read(Y), Op::Write(X, Val::Plus(1))],
    &[Op::Read(X), Op::FailIf(0)],
    &[Op::Write(X, Val::Const(2)), Op::Read(X), Op::FailIf(2)],
    &[Op::Read(X), Op::Read(Y)],
];
const SWEEP_PLANS: &[[Option<u8>; MEMBERS]] =
    &[NO_PLAN, [Some(X), None, None], [None, Some(X), None]];
const SWEEP_PRE: &[&[Op]] = &[&[], &[Op::Read(Y), Op::Write(X, Val::Plus(1))]];
const SWEEP_POST: &[&[Op]] = &[&[], &[Op::Read(X)]];

/// Two members over x and y: every pair of [`SWEEP_CALLBACKS`] × plan × window × parent program
/// (1 536 scenarios), with two ordinary writes and the other transaction.
fn sweep() -> Vec<Scenario> {
    let mut all = Vec::new();
    for &c0 in SWEEP_CALLBACKS {
        for &c1 in SWEEP_CALLBACKS {
            for &plan in SWEEP_PLANS {
                for window in [1, 2] {
                    for &pre in SWEEP_PRE {
                        for &post in SWEEP_POST {
                            all.push(Scenario {
                                name: "sweep",
                                exercises: "the systematic sweep of two-member programs",
                                members: 2,
                                locations: 2,
                                window,
                                plan,
                                pre,
                                callbacks: [c0, c1, &[]],
                                post,
                                writes: 2,
                                other: OTHER2,
                            });
                        }
                    }
                }
            }
        }
    }
    all
}

/// The three-member sweep's callbacks, plans and windows over x and y.
const SWEEP3_CALLBACKS: &[&[Op]] = &[
    &[Op::Read(X)],
    &[Op::Write(X, Val::Const(1))],
    &[Op::Read(X), Op::Write(Y, Val::Plus(1))],
    &[Op::Read(Y), Op::FailIf(0)],
    &[Op::Read(Y), Op::Read(X)],
];
const SWEEP3_PLANS: &[[Option<u8>; MEMBERS]] = &[
    NO_PLAN,
    [Some(X), None, None],
    [None, Some(X), None],
    [None, None, Some(Y)],
];

/// Three members over x and y: every triple of [`SWEEP3_CALLBACKS`] × plan × window × parent
/// program (3 000 scenarios), with one ordinary write.
fn sweep3() -> Vec<Scenario> {
    let mut all = Vec::new();
    for &c0 in SWEEP3_CALLBACKS {
        for &c1 in SWEEP3_CALLBACKS {
            for &c2 in SWEEP3_CALLBACKS {
                for &plan in SWEEP3_PLANS {
                    for window in [1, 2, 3] {
                        for &pre in SWEEP_PRE {
                            all.push(Scenario {
                                name: "sweep3",
                                exercises: "the systematic sweep of three-member programs",
                                members: 3,
                                locations: 2,
                                window,
                                plan,
                                pre,
                                callbacks: [c0, c1, c2],
                                post: &[],
                                writes: 1,
                                other: &[],
                            });
                        }
                    }
                }
            }
        }
    }
    all
}

/// The full bound (the stage-6 gate's exit tests, R.6 step 5), in four parts checked one after
/// another: the bounded configuration, the three-member scenarios, and the two sweeps.
fn full_bound() -> Vec<(&'static str, Vec<Scenario>)> {
    vec![
        ("the bounded configuration", BOUNDED.to_vec()),
        ("three members over three locations", THREE.to_vec()),
        ("the two-member sweep", sweep()),
        ("the three-member sweep", sweep3()),
    ]
}

// ───────────────────────────────── running the checks ─────────────────────────────────

fn threads() -> usize {
    std::thread::available_parallelism().map_or(4, |n| n.get())
}

/// What one check of a configuration found.
struct Report {
    unique: usize,
    generated: usize,
    depth: usize,
    graph_states: usize,
    graph_edges: usize,
    safety: Duration,
    liveness: Duration,
    failures: Vec<String>,
    kinds: BTreeMap<&'static str, usize>,
}

/// Every property over every reachable state: the safety properties by stateright's breadth-
/// first search, (L) and (T) by the fair-cycle search over the same model's graph — the two
/// searches side by side.
fn check(scenarios: &[Scenario], defects: Defects, threads: usize) -> Report {
    let (safety, liveness) = std::thread::scope(|scope| {
        let liveness = scope.spawn(|| {
            let started = Instant::now();
            let model = FamilyModel::new(scenarios, defects);
            let graph = enumerate(&model);
            let mut failures = Vec::new();
            for (premise, property) in [
                (OPERATION_UNRESOLVED, PROPERTY_L),
                (UNCOMMITTED, PROPERTY_T),
            ] {
                if let Some(lasso) = fair_pending_cycle(&model, &graph, premise) {
                    failures.push(format!("{property}\n{}", narrate_lasso(&model, &lasso)));
                }
            }
            (graph, failures, started.elapsed())
        });
        let started = Instant::now();
        let checker = FamilyModel::new(scenarios, defects)
            .checker()
            .threads(threads)
            .spawn_bfs()
            .join();
        let elapsed = started.elapsed();
        (
            (checker, elapsed),
            liveness.join().expect("the liveness search ends"),
        )
    });
    let (checker, safety) = safety;
    let (graph, liveness_failures, liveness) = liveness;
    assert!(checker.is_done(), "the search ran to its end");
    let mut failures = Vec::new();
    for (property, path) in checker.discoveries() {
        let steps = path_steps(path);
        failures.push(format!(
            "{property} — {}\n{}",
            checker.model().why(&steps, property),
            narrate(checker.model(), &steps)
        ));
    }
    failures.extend(liveness_failures);
    Report {
        unique: checker.unique_state_count(),
        generated: checker.state_count(),
        depth: checker.max_depth(),
        graph_states: graph.states(),
        graph_edges: graph.to.len(),
        safety,
        liveness,
        failures,
        kinds: graph.kinds,
    }
}

impl fmt::Display for Report {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} states ({} generated, depth {}), {} transitions; safety {:.2} s, liveness {:.2} s",
            self.unique,
            self.generated,
            self.depth,
            self.graph_edges,
            self.safety.as_secs_f64(),
            self.liveness.as_secs_f64()
        )
    }
}

/// The steps the bounded configuration must reach, so that no property holds vacuously.
const REQUIRED_KINDS: &[&str] = &[
    "head's success established (D.4)",
    "candidate's success established against its witness (D.2 item 2)",
    "failure established (F.1, D.4)",
    "contribution invalid: re-executed (D.2, E.1)",
    "candidate promoted to head (J.3)",
    "promotion finds the candidate invalid: re-executed as the head (E.2)",
    "candidate parks at a preceding position's grant (J.3)",
    "access denied by another position's grant (I.1)",
    "await spins (J.3)",
    "D answers the head (C.3 step 2)",
    "P answers (C.3 step 3)",
    "own redo answers (C.3 step 1)",
    "member's extension holds (C.4)",
    "member's extension fails on its own reads: re-execution (E.1)",
    "member's extension finds R_P or R_est stale: doom (C.4, E.3)",
    "family extension samples (D.1 step 1)",
    "family extension finds R_P or R_est stale: doom (D.1 step 1, E.3)",
    "outer attempt retried (E.3)",
    "writing outer commit (ADR-019 D.5)",
    "read-only outer commit at its rv (C.6)",
    "outer commit's validation fails: retry (ADR-019 D.5)",
    "other transaction commits",
    // The head's own establishment (Q.2's first lever, slice WS-A11.2).
    "owner parks in its join (D.1)",
    "hand-in wakes the owner (D.1)",
    "hand-in takes the acceptor's role (lever 1)",
    "hand-in finds the role taken: its holder will see it (lever 1)",
    "a member establishes itself (lever 1, D.4)",
    "member establishes a later success (lever 1, D.4)",
    "member finds the contribution invalid: left to the owner (lever 1, E.1)",
    "member sets the frontier's turn flag (lever 1, J.3)",
    "member leaves a contribution to the owner and wakes it (lever 1)",
    "member leaves the role and wakes the owner: done or doomed (lever 1)",
    "member's last look takes the role again (lever 1)",
];

#[test]
fn the_recorded_protocol_holds_in_the_bounded_configuration() {
    let report = check(BOUNDED, Defects::NONE, threads());
    eprintln!("family_model, bounded configuration: {report}");
    assert!(
        report.failures.is_empty(),
        "ADR-020's protocol as recorded breaks a property — a design finding:\n{}",
        report.failures.join("\n")
    );
    assert_eq!(
        report.graph_states, report.unique,
        "the liveness search enumerates the states the safety search checked"
    );
    let missing: Vec<&&str> = REQUIRED_KINDS
        .iter()
        .filter(|k| !report.kinds.contains_key(**k))
        .collect();
    assert!(
        missing.is_empty(),
        "the bounded configuration never reaches {missing:?}; it reaches {:#?}",
        report.kinds
    );
}

/// A seeded defect: the switches, the property its counterexample must break, and the scenario
/// searched (all of the bounded configuration's when none is named).
struct Seeded {
    defects: &'static [Defect],
    breaks: &'static str,
    scenario: Option<&'static str>,
}

const SEEDED: &[Seeded] = &[
    Seeded {
        defects: &[Defect::EntryStateComparison],
        breaks: PROPERTY_L,
        scenario: None,
    },
    Seeded {
        defects: &[Defect::OutOfOrder],
        breaks: PROPERTY_E,
        scenario: None,
    },
    Seeded {
        defects: &[Defect::EarlyFold],
        breaks: PROPERTY_S,
        scenario: None,
    },
    Seeded {
        defects: &[Defect::NoFamilyExtension],
        breaks: PROPERTY_I,
        scenario: None,
    },
    Seeded {
        defects: &[Defect::DoomStopsShort],
        breaks: PROPERTY_L,
        scenario: None,
    },
    Seeded {
        defects: &[Defect::ZombieRead],
        breaks: PROPERTY_O,
        scenario: None,
    },
    Seeded {
        defects: &[Defect::ByVersion],
        breaks: PROPERTY_E,
        scenario: None,
    },
    Seeded {
        defects: &[Defect::CandidateReadsDelta],
        breaks: PROPERTY_O,
        scenario: None,
    },
    Seeded {
        defects: &[Defect::NoBaseReadValidation],
        breaks: PROPERTY_E,
        scenario: None,
    },
    Seeded {
        defects: &[Defect::CandidateRaisesFamilyRv],
        breaks: PROPERTY_I,
        scenario: None,
    },
    Seeded {
        defects: &[Defect::FamilyExtensionSkipsRetained],
        breaks: PROPERTY_I,
        scenario: None,
    },
    Seeded {
        defects: &[Defect::NoParking, Defect::NoVerdictCheck],
        breaks: PROPERTY_V,
        scenario: None,
    },
    Seeded {
        defects: &[Defect::NoPromotion],
        breaks: PROPERTY_L,
        scenario: None,
    },
    // The same defect where only weak fairness tells the cycle from progress: C1 spins on a flag
    // only D shows, and nothing gives it its turn.
    Seeded {
        defects: &[Defect::NoPromotion],
        breaks: PROPERTY_L,
        scenario: Some("spin"),
    },
    Seeded {
        defects: &[Defect::GrantReturnedAtCompletion],
        breaks: PROPERTY_V,
        scenario: None,
    },
    Seeded {
        defects: &[Defect::FoldDropsRetained],
        breaks: PROPERTY_S,
        scenario: None,
    },
    Seeded {
        defects: &[Defect::SampleAfterRevalidation],
        breaks: PROPERTY_I,
        scenario: None,
    },
    // The head's own establishment (slice WS-A11.2).
    Seeded {
        defects: &[Defect::NoRecheck],
        breaks: PROPERTY_L,
        scenario: None,
    },
    Seeded {
        defects: &[Defect::NoOwnerWake],
        breaks: PROPERTY_L,
        scenario: None,
    },
    Seeded {
        defects: &[Defect::MemberValidatesAsHead],
        breaks: PROPERTY_E,
        scenario: None,
    },
];

/// Searches the bounded configuration with the seeded defect switched on for a counterexample
/// to its property, and narrates it.
fn find(seeded: &Seeded) -> Result<String, String> {
    let set = seeded.defects.iter().fold(Defects::NONE, |d, &x| d.with(x));
    let scenarios: Vec<Scenario> = BOUNDED
        .iter()
        .filter(|sc| seeded.scenario.is_none_or(|name| sc.name == name))
        .copied()
        .collect();
    let property = seeded.breaks;
    if property == PROPERTY_L {
        let model = FamilyModel::new(&scenarios, set);
        let graph = enumerate(&model);
        return fair_pending_cycle(&model, &graph, OPERATION_UNRESOLVED)
            .map(|lasso| narrate_lasso(&model, &lasso))
            .ok_or_else(|| "no fair cycle of pending states".into());
    }
    let checker = FamilyModel::new(&scenarios, set)
        .checker()
        .finish_when(HasDiscoveries::AnyOf(BTreeSet::from([property])))
        .spawn_bfs()
        .join();
    match checker.discovery(property) {
        Some(path) => {
            let steps = path_steps(path);
            Ok(format!(
                "  {}\n{}",
                checker.model().why(&steps, property),
                narrate(checker.model(), &steps)
            ))
        }
        None => Err(format!(
            "not found; found instead {:?}",
            checker.discoveries().keys().collect::<Vec<_>>()
        )),
    }
}

#[test]
fn every_seeded_defect_is_found() {
    let results: Vec<Result<String, String>> = std::thread::scope(|scope| {
        let searches: Vec<_> = SEEDED
            .iter()
            .map(|seeded| scope.spawn(move || find(seeded)))
            .collect();
        searches
            .into_iter()
            .map(|search| search.join().expect("a search ends"))
            .collect()
    });
    let mut missed = Vec::new();
    for (seeded, result) in SEEDED.iter().zip(results) {
        match result {
            Ok(trace) => eprintln!(
                "seeded {:?} breaks {}:\n{trace}",
                seeded.defects, seeded.breaks
            ),
            Err(why) => missed.push(format!("{:?} ({}): {why}", seeded.defects, seeded.breaks)),
        }
    }
    assert!(
        missed.is_empty(),
        "seeded defects not found:\n{}",
        missed.join("\n")
    );
}

#[test]
fn a_candidate_running_on_past_a_preceding_grant_is_invalidated_by_the_verdict_check() {
    // R.4's harness variant: the parking rule off, D.2's item 3 on — the candidate's denial by a
    // preceding position's grant is found at its establishment and it re-executes.
    let report = check(BOUNDED, Defects::NONE.with(Defect::NoParking), threads());
    eprintln!("family_model, bounded configuration without parking: {report}");
    assert!(
        report.failures.is_empty(),
        "with D.2's item 3 the protocol must hold without the parking rule:\n{}",
        report.failures.join("\n")
    );
    assert!(
        report
            .kinds
            .contains_key("contribution invalid: re-executed (D.2, E.1)")
    );
}

/// The datum validation as built (`mt_authority::tm::witness_holds`, D.2 item 2; slice WS-T4.2)
/// over the model's abstract witnesses and deltas: location `l` is slot `l` of one heap object,
/// a value `v` the SmallInteger `v`, each datum of a [`Seen`] a `WitnessEntry` with its word, each
/// value of a [`Redo`] an entry of D.
struct BuiltDatums {
    heap: mt_heap::Heap,
    object: mt_core::Oop,
}

impl BuiltDatums {
    fn new() -> BuiltDatums {
        let mut heap = mt_heap::Heap::new(mt_heap::HeapConfig {
            initial_words: 1 << 12,
            max_words: 1 << 14,
            workers: 1,
            ..mt_heap::HeapConfig::default()
        });
        let mut roots = mt_heap::RootSet::new();
        let request = mt_heap::AllocRequest::new(
            mt_core::ClassIndex::new(1).expect("a class index"),
            mt_core::Format::Pointers,
            LOCS,
        )
        .with_tag(mt_core::Tag::RUNTIME);
        let object = heap
            .alloc(mt_core::WorkerId(0), &mut roots, request)
            .expect("an object");
        BuiltDatums { heap, object }
    }

    /// `tm::witness_holds` for a member whose witness datums are `witness`, against `delta`.
    fn holds(&self, witness: Seen, delta: Redo) -> bool {
        use mt_authority::tm::{self, Delta, Location, WitnessEntry, WitnessLog};
        let location = |l: u8| Location::Slot {
            object: self.object,
            slot: l as usize,
        };
        let word = |v: u8| mt_core::Oop::small_integer(i64::from(v)).expect("a SmallInteger");
        let mut log = WitnessLog::new();
        for l in 0..LOCS as u8 {
            for v in 0..VALUES {
                if witness.0[l as usize] & 1 << v != 0 {
                    log.record_datum(WitnessEntry {
                        location: location(l),
                        datum: word(v).raw(),
                        reference: true,
                    });
                }
            }
        }
        let mut built = Delta::new();
        for l in 0..LOCS as u8 {
            if let Some(v) = delta.get(l) {
                built
                    .redo
                    .put_layered(&self.heap, location(l), word(v), None, 0);
            }
        }
        tm::witness_holds(&self.heap, &log, &built)
    }
}

#[test]
fn the_built_datum_validation_agrees_with_the_models_on_its_states() {
    // ADR-020 D.2 item 2, C.8 (slice WS-T4.2: "a test that checks your `witness_holds` against
    // the model's on the same states"): every pair of a member's witness and the family's D in
    // the bounded configuration's reachable states, and every pair over two locations besides,
    // gets the same answer from `mt_authority::tm::witness_holds` as from the model's
    // `witness_holds` — which the properties (E) and (O) were checked with.
    let model = FamilyModel::new(BOUNDED, Defects::NONE);
    let built = BuiltDatums::new();
    let mut seen = std::collections::HashSet::new();
    let mut queue: VecDeque<State> = model.init_states().into();
    queue.iter().for_each(|s| {
        seen.insert(*s);
    });
    let mut pairs = BTreeMap::new();
    let mut actions = Vec::new();
    while let Some(s) = queue.pop_front() {
        if s.parent.phase == Phase::Family {
            for i in 0..model.scenario(&s).members {
                pairs
                    .entry((s.members[i].witness.0, s.family.delta.0))
                    .or_insert_with(|| model.witness_holds(&s, i));
            }
        }
        actions.clear();
        model.actions(&s, &mut actions);
        for &a in &actions {
            let t = model.next_state(&s, a).expect("a successor");
            if seen.insert(t) {
                queue.push_back(t);
            }
        }
    }
    let reachable = pairs.len();
    assert!(
        pairs.values().any(|&h| h) && pairs.values().any(|&h| !h),
        "the reachable states hold witnesses D agrees with and witnesses it contradicts"
    );
    // Every pair over the first two locations, the third untouched.
    let mut probe = model.init_states()[0];
    let none = Redo::default().0[0];
    for masks in 0..(1u32 << (2 * VALUES)) {
        for values in 0..(VALUES as u32 + 1).pow(2) {
            let witness = [(masks & 0xF) as u8, (masks >> VALUES) as u8, 0];
            let value = |k: u32| match k {
                k if k == VALUES as u32 => none,
                k => k as u8,
            };
            let delta = [
                value(values % (VALUES as u32 + 1)),
                value(values / (VALUES as u32 + 1)),
                none,
            ];
            probe.members[0].witness = Seen(witness);
            probe.family.delta = Redo(delta);
            pairs
                .entry((witness, delta))
                .or_insert_with(|| model.witness_holds(&probe, 0));
        }
    }
    for (&(witness, delta), &expected) in &pairs {
        assert_eq!(
            built.holds(Seen(witness), Redo(delta)),
            expected,
            "witness {:?} against D {:?}",
            Seen(witness),
            Redo(delta)
        );
    }
    eprintln!(
        "the built datum validation agrees with the model's on {reachable} reachable pairs and {} \
         in all",
        pairs.len()
    );
}

#[test]
#[ignore = "the full bound, an exit test of the stage-6 gate (ADR-020 R.6 step 5): cargo test --release -p mt-conformance --test family_model -- --include-ignored"]
fn the_recorded_protocol_holds_at_the_full_bound() {
    let started = Instant::now();
    let mut states = 0;
    let mut transitions = 0;
    let mut failures = Vec::new();
    for (part, scenarios) in full_bound() {
        let report = check(&scenarios, Defects::NONE, threads());
        eprintln!(
            "family_model, full bound, {part} ({} scenarios): {report}",
            scenarios.len()
        );
        assert_eq!(
            report.graph_states, report.unique,
            "the liveness search enumerates the states the safety search checked"
        );
        states += report.unique;
        transitions += report.graph_edges;
        failures.extend(report.failures);
    }
    eprintln!(
        "family_model, full bound: {states} states, {transitions} transitions, {:.1} s",
        started.elapsed().as_secs_f64()
    );
    assert!(
        failures.is_empty(),
        "ADR-020's protocol as recorded breaks a property at the full bound — a design finding:\n{}",
        failures.join("\n")
    );
}
