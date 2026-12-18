//! The executable model of TESSERA §7.8's session reclamation on `stateright` (TM6's slice 6l, the
//! branch's decision T27), beside the 0a model `tessera_model.rs`, the staging model and the query
//! model: retirement, session lifetime and closure, the compaction delay, compaction to markers, to
//! retired ranges and to a horizon, checkpoints with verified inclusion as an event apart from
//! commit, and the commit of an entry as an event apart from its proposal (L2786); the cases
//! "Bounded session-retirement records" (L2827), "Retirement under churn" (L2829) and "Late
//! inclusion" (L2831); and the deliberate faults of L2835–L2975 that concern them. Written from the
//! specification (v1.6) alone, never from the implementation; line numbers are the specification's.
//!
//! # What is modelled
//!
//! **Sessions.** An abstract identity authority issues session IDs in increasing order (§1.5
//! 'Monotonic IDs'), each to a caller the model follows (X or Y) or to one it does not, keeps a
//! session open until its caller closes it there or its lifetime `T_session` ends on the
//! authority's own clock (§1.5 'Session lifetime'), and certifies only runs of IDs that it has
//! closed (L2796; Appendix A 'Identity authority'). The ID space at the home is a sequence of
//! segments in ID order: a session, or a folded stretch of IDs that a retired range holds and that
//! nothing else names (below, 'The unbounded stream'). Of a session the model keeps whether it is
//! issued, whether it is open at the authority and for how long, whether the home's table is
//! complete for it, whether the lineage that issued it admitted a key under it that the home does
//! not know of, whether the home holds its session record (§1.4 'A session at a home'), the closure
//! that first closed it at the home (L855), whether certified coverage holds it (L856), and whether
//! it is retired, under a marker of its own or in a retired range. The **pin without a time bound**
//! (L870) is a session at or below the fence of a restored home, closed at the authority long ago,
//! whose table is incomplete and is never reconciled, and under which the fenced lineage admitted a
//! key (§1.4 'What a restored table does not determine').
//!
//! **One home.** Its log is abstract Raft: one committed log; what a leader proposes is pending
//! until a `Commit` event commits all of it at once (the commit of an entry is an event apart from
//! its proposal, L2786); a change of leader keeps any prefix of the pending entries (those a
//! majority held) and excludes the rest, and what it keeps commits only with the new leader's first
//! entry, a tick (§2.1). The leader is ready once an entry of its term has committed, and only then
//! proposes the home's control entries: a completion of a caller's request (§1.4), a `SessionClose`
//! at a caller's request on the evidence of §1.5 'Evidence for closing a session at a home', the
//! closure of certified ranges with their coverage (L854–L856), the record of a verified inclusion
//! with its tick (§1.5 'Anchors'), a `Retirement` (§1.5 conditions 1–4), and a compaction to a
//! marker or to a retired range (§1.5 conditions 1–5, L857–L859) with a tick of its own, recording
//! its run, the sessions it retires, and those of the run under which a key was admitted (L846).
//! The horizon is the retired range at the lowest IDs (L860). A record of dispositions is kept for
//! the disposition period from its compaction's commit and dropped whole, the oldest first where
//! the disposition bound forces it, and not kept where it alone would pass the bound (L847–L849). A
//! caller's attempt and status lookup are answered at once from the committed request table by
//! §1.4's outcome decision (rules 1–5), and an admitted attempt at its completion's commit.
//!
//! **Time and the ledger.** Real time passes by an `Elapse` event of one unit, which is also the
//! profile's tick interval. The leader's timer is taken to run at the rate bound, and the rate
//! bound to be 1 (a timer never faster than real time), so that §1.5's division by the rate bound
//! is the identity; the variant whose timer runs faster than its bound shows what falls. The ledger
//! is §1.5's: a tick carries its reading's difference from the previous tick of its term in the
//! log, and credits it when it commits; the first tick of a term credits nothing, nothing is
//! credited between terms, and a tick that never commits credits nothing. Each delay runs from its
//! event and is measured from its anchor: `T_retire` and the session compaction delay from the
//! verified inclusion of the completion, or of the closure that first closed the session, anchored
//! at the tick of the entry that records the inclusion; the disposition period from the commit of
//! the compaction, anchored at the first tick whose committed position covers it, which the leader
//! proposes once it knows of the commit (in some cases by an event of its own, after the commit).
//! Delays and counters are relative and capped at what the checks need, so the state space is
//! finite. **Urgency** stands for the profile's bounds: time does not pass while something is due —
//! a tick (one in each unit while anything waits on elapsed time, one at the start of each term,
//! and one for each event that a delay runs from), the commit of what the leader proposed (unless a
//! case makes commits late), an inclusion (while the storage and voters that a qualifying manifest
//! needs are there; the lag bound is then met), a request for certification (at the interval, on
//! the count, and once when a new leader is ready) with the authority's answer while it can be
//! reached, an eligible retirement or compaction, the authority's closing of a session whose
//! lifetime has ended, and under churn the end of a term at its longest. The leader is eager: every
//! step it may take is due.
//!
//! **The unbounded stream** (L2827). In stream mode the authority issues sessions without end above
//! the pin, at most one in `issue_every` units and at most `max_open` open there at once; the home
//! never sees them. A session that a retired range holds, and that the model does not follow, loses
//! its identity and folds into its range's segment, and touching folded segments merge. The state
//! space is then finite although the sequence of sessions is not: a cycle of the graph issues
//! sessions without end. A home that does not reclaim grows its segments until the run's window is
//! full, and the authority then issues nothing more; a conforming home never fills it.
//!
//! # What is checked
//!
//! In every reachable state (`stateright`'s breadth-first search), each a property of its own:
//!
//! - **(T)** no completion retired and no session compacted before its delay of real time has
//!   passed from the verified inclusion of the completion, or of the closure that first closed the
//!   session, nor without that inclusion (§1.5 conditions 2–4 and condition 4 of compaction, L857,
//!   L2829, L2831);
//! - **(P)** no record of dispositions dropped before the disposition period of real time has
//!   passed from its compaction's commit, unless the disposition bound forced the drop (L847, L2829
//!   'with a delay from a commit anchored at a tick that follows the commit');
//! - **(Q)** the records of dispositions within the disposition bound, counted as §1.5 counts them
//!   (L848, L2827);
//! - **(R)** every record's run retires a session, and no two records' runs overlap (L846, L2827);
//! - **(B)** the home's session-retirement records — closures not yet compacted, markers, retired
//!   ranges with the horizon, and runs of certified coverage — within the control reserve: in the
//!   stream, L871's bound (a fixed number for the pin, for each session open at the authority, for
//!   each session closed within the last certification interval, lag and delay, and a fixed number
//!   more) (L871, L2827);
//! - **(G)** no session compacted while its table is incomplete, and no retired range holding a
//!   session open at the authority or outside certified coverage (§1.5 condition 5, L854, L864,
//!   L866);
//! - **(V)** a session closed at the home only on evidence: its own caller's request, with the
//!   evidence of its record or its statement of issuance, or the authority's certification (§1.5
//!   'Evidence for closing a session at a home', L825);
//! - **(C)** a request for certification before the interval only when more sessions than the count
//!   have been closed at the home, outside certified coverage, since the last request (L871;
//!   Appendix A 'Retired-range certification'; §7.3 L2531, L2535);
//! - **(S)** each key's authoritative statuses in the order of §1.4, and a disposition once given
//!   followed by the same one or by none (L849);
//! - **(K)** every authoritative status true of the key: `Unrecorded` and `ClosedSession` only of a
//!   key that never ran in any lineage that issued its session, `SessionRetired` with
//!   `NoAdmissions` only where no key of its session ran at the home, and with `HadAdmissions` only
//!   where one did (§1.4, L838–L842);
//! - **(D)** no key run twice, and none run after its session closed at the home or was retired: a
//!   retry under a closed, retired or compacted session is answered with its durable status and
//!   never run again (§1.4, L806, L808, L836);
//! - **(L)** under a leader that stays, with inclusion within its bound, every completion and every
//!   session that can be compacted reclaimed within the lag bound and one delay of its commit
//!   (L2831; Appendix A 'Session compaction delay'), checked where the configuration has no change
//!   of leader, no outage, no late commit and no fault.
//!
//! And **progress** (§2.5 row 5; L2800, L2827, L2829, L2831) over the reachable graph that the same
//! model enumerates, by the 0a model's search for fair components: no weakly fair behaviour leaves
//! a committed completion unretired, or an issued session other than the pin uncompacted, or in the
//! stream the session that the model follows (chosen at its issue) uncompacted. Witnesses
//! (`stateright`'s `sometimes`, over the state and over events the state keeps) show that each
//! configuration reaches what it is for. For L2827 the stream's tests also assert that a cycle of
//! the graph issues sessions, that the run's window never fills, and that the most records held do
//! not change when the window grows, while a home with markers alone holds more than that and more
//! again in a wider window.
//!
//! # Fairness and dependencies, published (§7.8, L2794–L2798)
//!
//! **Fairness.** Weakly fair: the passing of time, every step of the leader (a tick, the commit of
//! what it proposed, its learning of a commit, an inclusion, a request for certification, a
//! retirement, a compaction), a new leader's taking office, the end of a term at its longest under
//! churn, the authority's closing of a session, a caller's attempt, and the return of the storage
//! and of the authority after an outage. Not assumed, and bounded by each configuration unless a
//! case says otherwise: changes of leader (without end under churn, each term at least `L_min` and
//! at most `L_max` long, then a leaderless gap of at most `gap`), outages of the checkpoint storage
//! and of the authority, of any length, the issue of sessions, a caller's request to close a
//! session at the home, a lookup, and a voluntary drop of a record. Stable leadership and resources
//! are assumed after the last of them (the point that L2794 asks to publish), except under churn,
//! where leadership never settles and progress is asserted all the same. No premise says that a key
//! is admitted or a session retired. The profile's delays are the configuration's, in units of the
//! tick interval: `T_retire` (also the session compaction delay), the disposition period, the
//! inclusion lag bound, `T_session`, the certification interval and count, and the disposition
//! bound; the model takes none of them as an assumption about when an event happens.
//!
//! **Dependencies, as assumptions** (L2796, by name). The identity authority never issues an ID
//! twice, never forgets a session or its closure, and certifies a range only if every session in it
//! is closed there; a statement of issuance names the session's true caller; the directory names
//! one group for the home; a voter's storage keeps what it acknowledged (no committed entry is
//! lost); the timer stays within its rate bound; the journal plays no part (an outbox item never
//! blocks reclamation, §1.5, and is the outbox model's); the old lineage is fenced (what it
//! admitted under the pin is a fact that the home cannot see, and nothing of it commits at the
//! home). Machine trust is assumed (L2798): every request, statement and certification is
//! attributed to its true sender and role. Two variants show what falls with an assumption: a timer
//! that runs faster than its rate bound, (T); an authority that has forgotten a session open there
//! and certifies it closed, (G).
//!
//! # Not modelled, and why
//!
//! Of L2786's list: recovery, from a checkpoint or by restoration with reconciliation (§6.4.4; the
//! pin is never reconciled, and restoration is §7.6's gate), checkpoint replacement and the
//! dropping of a log prefix (the model keeps no prefix; a qualifying manifest is an event that the
//! storage dependency allows). Of the ledger: the doubling offsets below one tick interval, and so
//! terms shorter than the tick interval (L2829's second run: the tick interval is the model's unit
//! of time); the sampled span `(L − c) / 2` as an assertion of its own; a new leader's timer
//! started far from the last one's (readings are relative, and no reading of one leader is compared
//! with another's by construction). The budgets of §2.4 and their refusals when late inclusion
//! fills them (L2831: the model shows that nothing is retired or compacted early and that the
//! records grow while inclusion is withheld, and has no budget to fill). Serialized admission,
//! staging, the attempt queue and message delays, and the status order across overtaking replies
//! (the 0a, staging and query models'). A rejected completion (`WasRejected`) and
//! `RequestIdConflict`. The outbox (§6.4, L2854: the outbox model's). In the stream, sessions the
//! home sees (all are unseen; markers arise from compacting a covered session on its own), and the
//! compaction of a part of an eligible run (the home compacts maximal runs; a marker is a run of
//! one).
//!
//! # Deliberate faults
//!
//! Each [`Fault`] is a switch. `every_reclamation_fault_is_found` finds a replayable counterexample
//! with each, naming the property it breaks: L2839 (T); L2840 (K); L2841 (G, K); L2842 (P); L2843
//! (R, K); L2844 (Q); L2845 (P); L2846 (P); L2848 (K); L2849, by retirement that keeps no per-key
//! evidence (L806), (S, K, D); L2860, a range over the pin and a range without certification (G);
//! L2866 (R); L2879 (T); L2947 and L2956, a fenced key answered `Unrecorded` (K); L2952 (V); L2953
//! (V); L2955 (C); L2958 (C); and the two variants of the dependencies above, the first of which
//! stands for L2962 too (elapsed time taken from a clock whose rate bound does not hold).
//! `markers_only_exhaust_the_reserve` finds L2859 (B). `the_progress_faults_are_found` finds L2847
//! (a range closure that restarts the delays of sessions already closed: the range never advances)
//! and L2855 (an abandoned session that is never closed pins the horizon without bound) by the
//! progress check alone. `the_wrong_claims_fail` shows that each assertion that §7.8 forbids a
//! model to make yields a counterexample: L2875, a commit required of a key whose session closed
//! first; L2876, `ClosedSession` promised to every caller whose session closed first, whenever it
//! observes; L2877, a bound in real time for an abandoned session to stop pinning the horizon (an
//! authority that cannot be reached for a while); L2878, row 5, the bound of (L), or the record
//! bound asserted with no bound on the lag to verified inclusion (a home that cuts no checkpoint:
//! nothing is reclaimed, (L) fails, and the stream's records pass the most that a home with
//! checkpoints holds). Left out: the faults of L2835–L2975 that are not of reclamation (staging,
//! queries, observations, allocation, admission and its statements, the status order of the 0a
//! model, restoration and the fences of §6.4.3), which other models carry; L2854 (the outbox
//! model's); L2880, a manifest counted as qualifying on one voter's copy (checkpoint replacement
//! and the loss of a voter are not modelled; the qualifying manifest is the storage dependency);
//! L2954, a request admitted under another caller's recorded session (admission, not reclamation).

use std::collections::hash_map::DefaultHasher;
use std::collections::{HashMap, HashSet, VecDeque};
use std::hash::{Hash, Hasher};

use stateright::{Checker, HasDiscoveries, Model, Property};

/// No caller the model follows: an anonymous session, or the home's own timer as a requester.
const NOBODY: u8 = u8::MAX;
/// The most entries pending at once.
const MAX_PENDING: usize = 4;
/// A guard: no configuration may reach more states than this (each run stops there and fails).
const MAX_STATES: usize = 2_000_000;
/// The same guard on the states `stateright` generates, before it removes those it has seen.
const MAX_GENERATED: usize = 60_000_000;

const PT: u32 = 1;
const PP: u32 = 1 << 1;
const PR: u32 = 1 << 2;
const PG: u32 = 1 << 3;
const PV: u32 = 1 << 4;
const PC: u32 = 1 << 5;
const PS: u32 = 1 << 6;
const PK: u32 = 1 << 7;
const PD: u32 = 1 << 8;
const PX: u32 = 1 << 9;

/// Events a run has seen, kept so that witnesses can name them.
const EV_FORCED: u8 = 1;
const EV_DROP: u8 = 1 << 1;
const EV_ABSORB: u8 = 1 << 2;
const EV_EXCLUDED: u8 = 1 << 3;
const EV_INHERITED: u8 = 1 << 4;
const EV_EARLY: u8 = 1 << 5;
const EV_LATE: u8 = 1 << 6;
const EV_COVER_ONLY: u8 = 1 << 7;

const T_: &str = "(T) nothing retired or compacted before its delay of real time from inclusion";
const P_: &str = "(P) no record dropped before its period from its commit, unless the bound forces";
const Q_: &str = "(Q) the records of dispositions within the disposition bound";
const R_: &str = "(R) every record's run retires a session, and no two runs overlap";
const B_: &str = "(B) session-retirement records within the control reserve";
const G_: &str =
    "(G) nothing compacted incomplete; no range holding an open or uncertified session";
const V_: &str = "(V) a session closed at the home only on evidence";
const C_: &str = "(C) an early request for certification only on the count";
const S_: &str = "(S) a key's authoritative statuses in the order of §1.4";
const K_: &str = "(K) every authoritative status true of the key";
const D_: &str = "(D) no key run twice, none after its session closed or was retired";
const X_: &str = "claim L2876: ClosedSession to every caller whose session closed first";
const W_: &str = "claim L2877: an abandoned session retired within a bound of real time";
const L_: &str = "(L) under a leader that stays, reclaimed within the lag bound and one delay";

const W_CLOSED: &str = "witness: a key answered ClosedSession";
const W_RETIRED: &str = "witness: a key answered RetiredRequest";
const W_HAD: &str = "witness: a key answered SessionRetired with HadAdmissions";
const W_NO: &str = "witness: a key answered SessionRetired with NoAdmissions";
const W_NONE: &str = "witness: a key answered SessionRetired with no disposition";
const W_MARKER: &str = "witness: a session compacted to a marker";
const W_RANGE: &str = "witness: a session retired in a retired range";
const W_HORIZON: &str = "witness: the horizon has passed every session above it";
const W_RECORDS: &str = "witness: two records of dispositions held at once";
const W_FORCED: &str = "witness: the oldest record dropped by the disposition bound";
const W_DROP: &str = "witness: a record dropped after its period";
const W_ABSORB: &str = "witness: a marker absorbed into a retired range";
const W_EXCLUDED: &str = "witness: an entry excluded at a change of leader";
const W_INHERITED: &str = "witness: an inherited entry committed by a new leader";
const W_EARLY: &str = "witness: a request for certification on the count";
const W_LATE: &str = "witness: an inclusion later than the lag bound, the storage withheld";
const W_COVER_ONLY: &str = "witness: certified coverage recorded by a closure that closes nothing";

/// A seeded fault of the home (or, for [`Fault::FastTimer`], a dependency that fails).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Fault {
    /// L2839: session compaction before the delay (condition 4 ignored).
    SkipDelay,
    /// L2840: a disposition read from a retired range: `HadAdmissions` for every session of a range
    /// that holds one with admissions.
    RangeDisposition,
    /// L2841: a session whose table is incomplete compacted, its disposition read from that table.
    IncompleteDisposition,
    /// L2842: a record of dispositions dropped before its period while the bound is not reached.
    EarlyDrop,
    /// L2843: a compaction's run takes in sessions that an earlier compaction retired, and names
    /// only the sessions it retires itself as admitted.
    AbsorbedInRun,
    /// L2844: the disposition bound counts only the sessions with admissions that records name.
    CountOnlyAdmitted,
    /// L2845: the disposition period anchored at the tick proposed with the compaction.
    AnchorAtProposal,
    /// L2846: a new leader's first tick taken as the anchor of a compaction that it commits.
    AnchorAtFirstTick,
    /// L2847: a range closure restarts the delay of the sessions it covers that were already
    /// closed, and the home closes each certified run again at every request.
    RestartRange,
    /// L2848: `ClosedSession` returned from an incomplete request table (rule 4 without its last
    /// condition).
    ClosedIncomplete,
    /// L2947 and L2956: a key whose home's knowledge is `FencedIncomplete` answered `Unrecorded`.
    FencedUnrecorded,
    /// L2849 by L806: retirement keeps no per-key evidence (a high-water mark with gaps): a retired
    /// key reads `Unrecorded` again and runs as new.
    NoRetirementEvidence,
    /// L2855: an abandoned session that the authority never closes.
    NeverClosed,
    /// L2859: individual markers only, above a pin without a time bound.
    MarkersOnly,
    /// L2860: a retired range that contains a pinned session (incomplete).
    RangeOverPin,
    /// L2860: a retired range committed without the authority's certification, which may hold a
    /// session still open at the authority.
    RangeUncertified,
    /// L2866: a record of dispositions for a compaction that retires no session.
    RecordEmptyRun,
    /// L2879: delays measured from the commit, so a late inclusion lets them pass sooner.
    MeasureFromCommit,
    /// L2952: a session closed at the home on a caller's request alone.
    CloseOnRequest,
    /// L2953: a session that the home cannot verify closed on a timer of the home.
    HomeTimer,
    /// L2955: the early-request count stands until coverage clears it, not until the request.
    CountUntilCovered,
    /// L2958: the count stands until coverage clears it, and coverage is recorded only for a
    /// closure that closes some session, so sessions closed one by one never clear it.
    CoverageOnlyIfClosing,
    /// The dependency variant: the leader's timer runs at twice its rate bound.
    FastTimer,
    /// The dependency variant: an identity authority that has forgotten a session open there,
    /// and certifies it closed.
    AuthorityForgets,
}

/// An assertion that §7.8 says a model must not make (L2875–L2878); with it, the model must yield
/// a counterexample.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Claim {
    /// L2875: a commit required of every key, whose session may have closed first.
    CommitOwed,
    /// L2876: `ClosedSession` promised to every caller whose session closed first.
    ClosedPromised,
    /// L2877: an abandoned session retired within this many units of real time from its issue.
    WallBound(u8),
    /// L2878: row 5 asserted with no bound on the lag to verified inclusion.
    NoLagBound,
}

/// A dependency: present, absent for a bounded number of outages of any length, or never present.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Dep {
    Up,
    Outages(u8),
    Never,
}

/// A session at the start of a run, in ID order.
#[derive(Clone, Copy, Debug)]
struct SessCfg {
    owner: u8,
    issued: bool,
    open: bool,
    incomplete: bool,
    fenced: bool,
    abandoned: bool,
}

/// A session issued to `owner`, open at the authority.
fn open(owner: u8) -> SessCfg {
    SessCfg {
        owner,
        issued: true,
        open: true,
        incomplete: false,
        fenced: false,
        abandoned: false,
    }
}

/// A session its owner abandons: closed only at the end of its lifetime.
fn abandoned(owner: u8) -> SessCfg {
    SessCfg {
        abandoned: true,
        ..open(owner)
    }
}

/// An ID the authority has not yet issued, to be issued to `owner`.
fn unissued(owner: u8) -> SessCfg {
    SessCfg {
        issued: false,
        open: false,
        ..open(owner)
    }
}

/// A session issued to `owner` and already closed at the authority.
fn closed(owner: u8) -> SessCfg {
    SessCfg {
        open: false,
        ..open(owner)
    }
}

/// The pin without a time bound: a session at or below the fence of a restored home, closed at
/// the authority long ago, whose table is incomplete and is never reconciled; the fenced lineage
/// admitted a key under it (§1.5 L870, §1.4 'What a restored table does not determine').
fn pin(owner: u8) -> SessCfg {
    SessCfg {
        open: false,
        incomplete: true,
        fenced: true,
        ..open(owner)
    }
}

#[derive(Clone, Debug)]
struct Config {
    /// `T_retire`, which is also the session compaction delay, in units of credited time.
    retire: u8,
    /// The disposition period.
    period: u8,
    /// The inclusion lag bound.
    lag: u8,
    /// `T_session`.
    t_session: u8,
    /// The certification interval.
    cert: u8,
    /// The count of sessions closed at the home outside coverage that makes it ask at once.
    count: u8,
    sessions: Vec<SessCfg>,
    /// Each key's session (index); its caller is the session's owner.
    keys: Vec<u8>,
    /// Issue anonymous sessions without end above the given ones (L2827).
    stream: bool,
    /// At most this many sessions open at the authority (stream).
    max_open: u8,
    /// The stream's rate: at most one session issued in this many units.
    issue_every: u8,
    /// Keep the events that witnesses name (off where a case needs no such witness, to keep the
    /// state space small).
    events: bool,
    /// The run's window of segments (stream).
    window: usize,
    elections: u8,
    /// Leadership that changes for ever: each term at least and at most so many units.
    churn: Option<(u8, u8)>,
    /// The longest leaderless gap.
    gap: u8,
    /// Real time may pass with the leader's entries proposed and not committed.
    slow_commit: bool,
    /// The leader learns of a commit by an event of its own, after the commit.
    late_knowledge: bool,
    storage: Dep,
    authority: Dep,
    /// Records of dispositions, with the disposition bound.
    records: bool,
    disp_bound: u8,
    /// The control reserve that the session-retirement records must stay within.
    reserve: usize,
    fault: Option<Fault>,
    claim: Option<Claim>,
}

impl Config {
    fn new(sessions: Vec<SessCfg>, keys: Vec<u8>) -> Config {
        Config {
            retire: 1,
            period: 1,
            lag: 1,
            t_session: 2,
            cert: 1,
            count: 1,
            sessions,
            keys,
            stream: false,
            max_open: 1,
            issue_every: 1,
            events: true,
            window: 8,
            elections: 0,
            churn: None,
            gap: 0,
            slow_commit: false,
            late_knowledge: false,
            storage: Dep::Up,
            authority: Dep::Up,
            records: false,
            disp_bound: u8::MAX,
            reserve: usize::MAX,
            fault: None,
            claim: None,
        }
    }

    /// The bound of L871 for a stream, in records: a fixed number for each pinned session, each
    /// session open at the authority, each session closed within the last certification interval,
    /// inclusion lag and delay (at most one issued in each `issue_every` units), each range closure
    /// within the last delay, and a fixed number more.
    fn l870_bound(&self) -> usize {
        let pins = self.sessions.iter().filter(|x| x.incomplete).count();
        // A delay in real time: one unit for each unit credited under a leader that stays; under
        // churn, each term and the gap after it credit at least `L_min - 1` units (§1.5 'What a
        // change of leader costs').
        let delay = match self.churn {
            None => usize::from(self.retire),
            Some((lmin, lmax)) => {
                let term = usize::from(lmax) + usize::from(self.gap);
                (usize::from(self.retire) * term).div_ceil(usize::from(lmin) - 1)
            }
        };
        let window = usize::from(self.cert) + usize::from(self.lag) + delay + 1;
        let closed = window.div_ceil(usize::from(self.issue_every));
        3 + 2 * pins + 2 * usize::from(self.max_open) + 3 * closed
    }
}

/// How a delay stands. Inclusion delays (`T_retire`, the session compaction delay) begin
/// `Uncovered`; a record's disposition period begins at its event.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Phase {
    /// Committed, awaiting verified inclusion in a qualifying manifest.
    Uncovered,
    /// The event has happened (the verified inclusion, or the compaction's commit) and the anchor
    /// is not yet applied: `known` whether the leader knows of the event, `at` the pending entry
    /// whose tick is to be the anchor.
    Event { known: bool, at: Option<u8> },
    /// The anchor applied: `credit` counts what is credited since the baseline.
    Running,
}

/// A delay: its phase, the real time since its event (or, `Uncovered`, since the commit: the
/// lag), and the time credited since its baseline; both capped at what the checks need.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct Delay {
    phase: Phase,
    real: u8,
    credit: u8,
}

impl Delay {
    fn committed() -> Delay {
        Delay {
            phase: Phase::Uncovered,
            real: 0,
            credit: 0,
        }
    }
}

/// How a session is retired at the home.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Ret {
    No,
    Marker,
    Range,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct Sess {
    owner: u8,
    issued: bool,
    /// Open at the authority.
    open: bool,
    /// Real time open at the authority, capped at `T_session` (under the claim L2877, since issue).
    age: u8,
    incomplete: bool,
    /// The fenced lineage admitted a key under it (a fact, not the home's knowledge).
    fenced: bool,
    abandoned: bool,
    /// The home holds a session record: a key was admitted under it there.
    seen: bool,
    /// The closure that first closed it at the home.
    close: Option<u8>,
    covered: bool,
    retired: Ret,
    /// The stream's session whose compaction the progress check follows.
    watched: bool,
}

/// A segment of the ID space at the home.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Seg {
    /// A stretch of IDs that a retired range holds, and nothing else names.
    Folded,
    S(Sess),
}

/// A key at the home.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct KeySt {
    /// A live completion, and its retirement delay.
    done: Option<Delay>,
    /// Per-key retirement evidence.
    retired: bool,
    /// The key ran at the home (a fact).
    ran: bool,
    /// The last authoritative status a caller was given.
    answered: Option<St>,
}

/// A record of dispositions (L846).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct Record {
    delay: Delay,
    /// Its units of 8 bytes as §1.5 counts them.
    cost: u8,
    /// The sessions of its run (by segment index; not kept in the stream).
    run: u16,
    /// The sessions of its run under which a key was admitted.
    had: u16,
    /// Created in the commit being applied (cleared before the state is kept).
    fresh: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Disp {
    None,
    No,
    Had,
}

/// An authoritative status (§1.4).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum St {
    Unrecorded,
    Committed,
    Retired,
    Closed,
    SessRetired(Disp),
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Rec {
    Tick,
    Completion(u8),
    /// A `SessionClose` of one session at a caller's request (`by`), or on the home's timer.
    Close {
        session: u8,
        by: u8,
    },
    /// `SessionClose` of certified runs (segment indices), with their coverage.
    Certified(Vec<(u8, u8)>),
    Inclusion,
    Retire(u8),
    Compact {
        lo: u8,
        hi: u8,
        range: bool,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct Entry {
    /// A tick's credit: its reading less that of the previous tick of its term in the log.
    tick: Option<u8>,
    rec: Rec,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct State {
    leader: bool,
    ready: bool,
    /// Real time since the term (or the leaderless gap) began, under churn or while leaderless.
    age: u8,
    /// The leader's timer since its term's last tick in the log; none before its first.
    since_tick: Option<u8>,
    pending: Vec<Entry>,
    /// Pending entries of earlier terms, at the front.
    inherited: u8,
    segs: Vec<Seg>,
    /// Each closure that still first-closes a session not compacted, and its delay.
    closures: Vec<Delay>,
    keys: Vec<KeySt>,
    records: Vec<Record>,
    since_ask: u8,
    /// The leader has asked for certification in its term.
    asked: bool,
    /// The home's count of sessions closed at it outside coverage since it last asked.
    count: u8,
    /// The same count as §1.5 defines it, kept by the model.
    truth: u8,
    /// Units since the authority last issued a session, up to the stream's rate (stream).
    budget: u8,
    storage: bool,
    storage_outages: u8,
    authority: bool,
    authority_outages: u8,
    elections: u8,
    broke: u32,
    /// Events seen (`EV_*`), for the witnesses.
    ev: u8,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Action {
    Elapse,
    Tick,
    Commit,
    Learn,
    /// The leader is lost; so many pending entries are kept.
    Depose(u8),
    /// The same under churn, where leadership changes for ever: a term at its longest must end.
    Churn(u8),
    Lead,
    Include,
    Ask,
    /// The authority closes a session: its caller's request there, or the end of its lifetime.
    Expire(u8),
    /// The authority issues a session (in the stream, one the model follows or not).
    Issue(bool),
    /// A caller asks the home to close a session.
    CallerClose(u8, u8),
    TimerClose(u8),
    Attempt(u8),
    Lookup(u8),
    Retire(u8),
    Marker(u8),
    Range(u8, u8),
    Drop(u8),
    StorageDown,
    StorageUp,
    AuthorityDown,
    AuthorityUp,
}

impl Action {
    fn fair(&self) -> bool {
        !matches!(
            self,
            Action::Depose(_)
                | Action::Issue(_)
                | Action::CallerClose(..)
                | Action::TimerClose(_)
                | Action::Lookup(_)
                | Action::Drop(_)
                | Action::StorageDown
                | Action::AuthorityDown
        )
    }
}

struct Reclaim {
    cfg: Config,
}

fn order_ok(prev: St, next: St) -> bool {
    match (prev, next) {
        (St::Unrecorded, _) => true,
        (_, St::Unrecorded) => false,
        (St::Committed, St::Committed | St::Retired | St::SessRetired(_)) => true,
        (St::Retired, St::Retired | St::SessRetired(_)) => true,
        (St::Closed, St::Closed | St::SessRetired(_)) => true,
        (St::SessRetired(a), St::SessRetired(b)) => a == b || b == Disp::None,
        _ => false,
    }
}

fn add_credit(d: &mut Delay, cr: u8, cap: u8, any_phase: bool) {
    if d.phase == Phase::Running || any_phase {
        d.credit = d.credit.saturating_add(cr).min(cap);
    }
}

fn add_real(d: &mut Delay, cap: u8) {
    d.real = d.real.saturating_add(1).min(cap);
}

/// The maximal runs of segments that `ok` holds of, as (first, last) indices.
fn runs(segs: &[Seg], ok: impl Fn(usize, &Seg) -> bool) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut start = None;
    for (i, seg) in segs.iter().enumerate() {
        match (ok(i, seg), start) {
            (true, None) => start = Some(i),
            (false, Some(lo)) => {
                out.push((lo, i - 1));
                start = None;
            }
            _ => {}
        }
    }
    if let Some(lo) = start {
        out.push((lo, segs.len() - 1));
    }
    out
}

impl Reclaim {
    fn fault(&self, f: Fault) -> bool {
        self.cfg.fault == Some(f)
    }

    fn sess(s: &State, i: usize) -> Option<&Sess> {
        match &s.segs[i] {
            Seg::S(x) => Some(x),
            Seg::Folded => None,
        }
    }

    fn own_pending(s: &State) -> bool {
        s.pending.len() > usize::from(s.inherited)
    }

    fn room(s: &State) -> bool {
        s.pending.len() < MAX_PENDING || (!s.ready && !Self::own_pending(s))
    }

    fn pending_has(s: &State, f: impl Fn(&Rec) -> bool) -> bool {
        s.pending.iter().any(|e| f(&e.rec))
    }

    /// Every delay of an inclusion: the live completions' and the closures'.
    fn inclusion_delays(s: &mut State) -> impl Iterator<Item = &mut Delay> {
        s.keys
            .iter_mut()
            .filter_map(|k| k.done.as_mut())
            .chain(s.closures.iter_mut())
    }

    /// Something at the home waits on elapsed time (§1.5 'Waiting begins').
    fn waits(&self, s: &State) -> bool {
        let c = &self.cfg;
        let from_commit = self.fault(Fault::MeasureFromCommit);
        let w = |d: &Delay, len: u8| match d.phase {
            Phase::Uncovered => from_commit,
            _ => d.credit < len,
        };
        s.keys
            .iter()
            .filter_map(|k| k.done.as_ref())
            .any(|d| w(d, c.retire))
            || s.closures.iter().any(|d| w(d, c.retire))
            || s.records.iter().any(|r| w(&r.delay, c.period))
    }

    fn tick_due(&self, s: &State) -> bool {
        s.leader
            && Self::room(s)
            && ((!s.ready && !Self::own_pending(s))
                || (self.waits(s) && s.since_tick != Some(0))
                || s.records.iter().any(|r| {
                    r.delay.phase
                        == Phase::Event {
                            known: true,
                            at: None,
                        }
                }))
    }

    /// The delay has passed, as the home judges it.
    fn passed(&self, d: &Delay, len: u8, session: bool) -> bool {
        if session && self.fault(Fault::SkipDelay) {
            return true;
        }
        if self.fault(Fault::MeasureFromCommit) {
            return d.phase != Phase::Uncovered && d.credit >= len;
        }
        d.phase == Phase::Running && d.credit >= len
    }

    /// Conditions 1, 2 and 4 of compaction (and 3, which never fails here).
    fn compactable(&self, s: &State, i: usize) -> bool {
        let Some(x) = Self::sess(s, i) else {
            return false;
        };
        x.retired == Ret::No
            && x.close
                .is_some_and(|ci| self.passed(&s.closures[usize::from(ci)], self.cfg.retire, true))
            && self
                .cfg
                .keys
                .iter()
                .enumerate()
                .all(|(k, &si)| usize::from(si) != i || s.keys[k].done.is_none())
    }

    fn marker_ok(&self, s: &State, i: usize) -> bool {
        self.compactable(s, i)
            && (!Self::sess(s, i).is_some_and(|x| x.incomplete)
                || self.fault(Fault::IncompleteDisposition))
    }

    fn range_member(&self, s: &State, i: usize) -> bool {
        match &s.segs[i] {
            Seg::Folded => true,
            Seg::S(x) => {
                x.retired == Ret::Range
                    || (x.retired == Ret::Marker
                        && (x.covered || self.fault(Fault::RangeUncertified)))
                    || (self.compactable(s, i)
                        && (!x.incomplete || self.fault(Fault::RangeOverPin))
                        && (x.covered || self.fault(Fault::RangeUncertified)))
            }
        }
    }

    /// The eligible maximal runs that a retired range would change.
    fn range_runs(&self, s: &State) -> Vec<(usize, usize)> {
        runs(&s.segs, |i, _| self.range_member(s, i))
            .into_iter()
            .filter(|&(lo, hi)| {
                (lo..=hi).any(|i| {
                    Self::sess(s, i).is_some_and(|x| matches!(x.retired, Ret::No | Ret::Marker))
                })
            })
            .collect()
    }

    /// The closed runs the authority certifies, as the home would commit them.
    fn certified_runs(&self, s: &State) -> Vec<(u8, u8)> {
        let forgets = self.fault(Fault::AuthorityForgets);
        let closed = |_: usize, seg: &Seg| match seg {
            Seg::Folded => true,
            Seg::S(x) => x.issued && (!x.open || forgets),
        };
        let restart = self.fault(Fault::RestartRange);
        runs(&s.segs, closed)
            .into_iter()
            .filter(|&(lo, hi)| {
                (lo..=hi).any(|i| {
                    Self::sess(s, i).is_some_and(|x| {
                        (x.retired != Ret::Range && !x.covered) || (restart && x.retired == Ret::No)
                    })
                })
            })
            .map(|(lo, hi)| (lo as u8, hi as u8))
            .collect()
    }

    fn can_include(&self, s: &State) -> bool {
        s.storage
            && !Self::pending_has(s, |r| *r == Rec::Inclusion)
            && s.keys
                .iter()
                .filter_map(|k| k.done.as_ref())
                .chain(s.closures.iter())
                .any(|d| matches!(d.phase, Phase::Uncovered | Phase::Event { at: None, .. }))
    }

    fn can_ask(&self, s: &State) -> bool {
        !Self::pending_has(s, |r| matches!(r, Rec::Certified(_)))
            && (s.since_ask >= self.cfg.cert || !s.asked || s.count > self.cfg.count)
    }

    /// The count of sessions closed at the home outside coverage, as the faulty homes keep it.
    fn uncovered_closed(&self, s: &State) -> u8 {
        let n = s
            .segs
            .iter()
            .filter(|seg| {
                matches!(seg, Seg::S(x) if (x.close.is_some() || x.retired != Ret::No)
                    && !x.covered)
            })
            .count();
        (n as u8).min(self.cfg.count + 1)
    }

    fn count_by_coverage(&self) -> bool {
        self.fault(Fault::CountUntilCovered) || self.fault(Fault::CoverageOnlyIfClosing)
    }

    /// Some key of session `i` ran, in any lineage (a fact).
    fn session_ran(&self, s: &State, i: usize) -> bool {
        Self::sess(s, i).is_some_and(|x| x.fenced)
            || self
                .cfg
                .keys
                .iter()
                .enumerate()
                .any(|(k, &si)| usize::from(si) == i && s.keys[k].ran)
    }

    /// The disposition the home gives for session `i` (§1.4 rule 1, L846).
    fn disposition(&self, s: &State, i: usize) -> Disp {
        if self.fault(Fault::RangeDisposition)
            && let Some(x) = Self::sess(s, i)
            && x.retired == Ret::Range
        {
            let in_range =
                |_: usize, seg: &Seg| matches!(seg, Seg::S(y) if y.retired == Ret::Range);
            for (lo, hi) in runs(&s.segs, in_range) {
                if (lo..=hi).contains(&i) {
                    let had = (lo..=hi).any(|j| Self::sess(s, j).is_some_and(|y| y.seen));
                    return if had { Disp::Had } else { Disp::No };
                }
            }
        }
        match s.records.iter().rev().find(|r| r.run & (1 << i) != 0) {
            Some(r) if r.had & (1 << i) != 0 => Disp::Had,
            Some(_) => Disp::No,
            None => Disp::None,
        }
    }

    /// What the home answers of key `k` from its committed state: an authoritative status, or
    /// `None` for `OutcomeUnknown` (§1.4's outcome decision).
    fn status(&self, s: &State, k: usize) -> Option<St> {
        let i = usize::from(self.cfg.keys[k]);
        let x = Self::sess(s, i)?;
        let key = &s.keys[k];
        if x.retired != Ret::No {
            return Some(St::SessRetired(self.disposition(s, i)));
        }
        if key.retired {
            return Some(St::Retired);
        }
        if key.done.is_some() {
            return Some(St::Committed);
        }
        if Self::pending_has(s, |r| *r == Rec::Completion(k as u8)) {
            return None;
        }
        if x.close.is_some() && (!x.incomplete || self.fault(Fault::ClosedIncomplete)) {
            return Some(St::Closed);
        }
        if x.incomplete && !self.fault(Fault::FencedUnrecorded) {
            return None;
        }
        Some(St::Unrecorded)
    }

    /// A caller is given an authoritative status of key `k`: check its order and its truth.
    fn answer(&self, s: &mut State, k: usize, st: St) {
        let i = usize::from(self.cfg.keys[k]);
        let fenced = Self::sess(s, i).is_some_and(|x| x.fenced);
        let ran = s.keys[k].ran || fenced;
        let session_ran = self.session_ran(s, i);
        if let Some(prev) = s.keys[k].answered
            && !order_ok(prev, st)
        {
            s.broke |= PS;
        }
        let true_ = match st {
            St::Unrecorded | St::Closed => !ran,
            St::Committed | St::Retired => s.keys[k].ran,
            St::SessRetired(Disp::No) => !session_ran,
            St::SessRetired(Disp::Had) => session_ran,
            St::SessRetired(Disp::None) => true,
        };
        if !true_ {
            s.broke |= PK;
        }
        if self.cfg.claim == Some(Claim::ClosedPromised)
            && !ran
            && Self::sess(s, i).is_some_and(|x| x.close.is_some() || x.retired != Ret::No)
            && st != St::Closed
        {
            s.broke |= PX;
        }
        s.keys[k].answered = Some(st);
    }

    fn propose(&self, s: &mut State, rec: Rec, tick: bool) {
        let pos = s.pending.len() as u8;
        let tick = if tick {
            let credit = s.since_tick.unwrap_or(0);
            s.since_tick = Some(0);
            for r in &mut s.records {
                if r.delay.phase
                    == (Phase::Event {
                        known: true,
                        at: None,
                    })
                {
                    r.delay.phase = Phase::Event {
                        known: true,
                        at: Some(pos),
                    };
                }
            }
            Some(credit)
        } else {
            None
        };
        s.pending.push(Entry { tick, rec });
    }

    fn credit(&self, s: &mut State, cr: u8) {
        let (retire, period) = (self.cfg.retire, self.cfg.period);
        let from_commit = self.fault(Fault::MeasureFromCommit);
        for d in Self::inclusion_delays(s) {
            add_credit(d, cr, retire, from_commit);
        }
        for r in &mut s.records {
            add_credit(&mut r.delay, cr, period, false);
        }
    }

    fn apply(&self, s: &mut State, e: &Entry, pos: u8, first_own: bool) {
        let c = &self.cfg;
        if let Some(cr) = e.tick {
            self.credit(s, cr);
            for r in &mut s.records {
                let anchored = matches!(r.delay.phase, Phase::Event { at: Some(p), .. } if p == pos)
                    || (first_own
                        && r.fresh
                        && self.fault(Fault::AnchorAtFirstTick)
                        && matches!(r.delay.phase, Phase::Event { .. }));
                if anchored {
                    r.delay.phase = Phase::Running;
                    r.delay.credit = 0;
                }
            }
        }
        match &e.rec {
            Rec::Tick => {}
            Rec::Inclusion => {
                for d in Self::inclusion_delays(s) {
                    if matches!(d.phase, Phase::Event { at: Some(p), .. } if p == pos) {
                        d.phase = Phase::Running;
                    }
                }
            }
            Rec::Completion(k) => {
                let k = usize::from(*k);
                let i = usize::from(c.keys[k]);
                let closed =
                    Self::sess(s, i).is_none_or(|x| x.close.is_some() || x.retired != Ret::No);
                if s.keys[k].ran || closed {
                    s.broke |= PD;
                }
                s.keys[k].ran = true;
                s.keys[k].done = Some(Delay::committed());
                if let Seg::S(x) = &mut s.segs[i] {
                    x.seen = true;
                }
                self.answer(s, k, St::Committed);
            }
            Rec::Close { session, by } => {
                let i = usize::from(*session);
                let Seg::S(x) = s.segs[i] else {
                    return;
                };
                if *by == NOBODY || !x.issued || x.owner != *by {
                    s.broke |= PV;
                }
                if x.close.is_none() && x.retired == Ret::No {
                    let ci = s.closures.len() as u8;
                    s.closures.push(Delay::committed());
                    if let Seg::S(y) = &mut s.segs[i] {
                        y.close = Some(ci);
                    }
                    if !x.covered {
                        s.truth = (s.truth + 1).min(c.count + 1);
                        s.count = (s.count + 1).min(c.count + 1);
                    }
                }
                if self.count_by_coverage() {
                    s.count = self.uncovered_closed(s);
                }
            }
            Rec::Certified(rs) => {
                let restart = self.fault(Fault::RestartRange);
                let closes = |x: &Sess| x.retired == Ret::No && (x.close.is_none() || restart);
                let mut any = false;
                for &(lo, hi) in rs {
                    for i in usize::from(lo)..=usize::from(hi) {
                        any |= Self::sess(s, i).is_some_and(closes);
                    }
                }
                let ci = s.closures.len() as u8;
                if any {
                    s.closures.push(Delay::committed());
                }
                let cover = any || !self.fault(Fault::CoverageOnlyIfClosing);
                if cover && !any {
                    s.ev |= EV_COVER_ONLY;
                }
                for &(lo, hi) in rs {
                    for seg in &mut s.segs[usize::from(lo)..=usize::from(hi)] {
                        if let Seg::S(x) = seg {
                            if closes(x) {
                                x.close = Some(ci);
                            }
                            if cover {
                                x.covered = true;
                            }
                        }
                    }
                }
                if self.count_by_coverage() {
                    s.count = self.uncovered_closed(s);
                }
            }
            Rec::Retire(k) => {
                let k = usize::from(*k);
                if let Some(d) = s.keys[k].done
                    && (d.phase == Phase::Uncovered || d.real < c.retire)
                {
                    s.broke |= PT;
                }
                s.keys[k].done = None;
                s.keys[k].retired = !self.fault(Fault::NoRetirementEvidence);
            }
            Rec::Compact { lo, hi, range } => {
                self.compact(s, usize::from(*lo), usize::from(*hi), *range);
            }
        }
    }

    fn compact(&self, s: &mut State, lo: usize, hi: usize, range: bool) {
        let c = &self.cfg;
        let (mut run, mut had, mut absorbed, mut subruns) = (0u16, 0u16, 0u16, 0u8);
        let mut in_run = false;
        for i in lo..=hi {
            let Seg::S(x) = s.segs[i] else {
                in_run = false;
                continue;
            };
            if x.retired == Ret::No {
                match x.close {
                    Some(ci) => {
                        let d = s.closures[usize::from(ci)];
                        if d.phase == Phase::Uncovered || d.real < c.retire {
                            s.broke |= PT;
                        }
                    }
                    None => s.broke |= PG,
                }
                if x.incomplete || (range && (x.open || !x.covered)) {
                    s.broke |= PG;
                }
                if let Seg::S(y) = &mut s.segs[i] {
                    y.retired = if range { Ret::Range } else { Ret::Marker };
                    y.close = None;
                    y.watched = false;
                }
                if !c.stream {
                    run |= 1 << i;
                    if x.seen {
                        had |= 1 << i;
                    }
                }
                if !in_run {
                    subruns += 1;
                    in_run = true;
                }
            } else {
                in_run = false;
                if range && x.retired == Ret::Marker && !x.covered {
                    s.broke |= PG;
                }
                if !c.stream {
                    absorbed |= 1 << i;
                }
                if range && let Seg::S(y) = &mut s.segs[i] {
                    if y.retired == Ret::Marker {
                        s.ev |= EV_ABSORB;
                    }
                    y.retired = Ret::Range;
                }
            }
        }
        if !c.records {
            return;
        }
        if self.fault(Fault::AbsorbedInRun) {
            run |= absorbed;
        }
        let empty = subruns == 0;
        if empty && !self.fault(Fault::RecordEmptyRun) {
            return;
        }
        if empty || s.records.iter().any(|r| r.run & run != 0) {
            s.broke |= PR;
        }
        let cost = 2 * subruns + 1 + had.count_ones() as u8;
        let home = |cost: u8, had: u16| {
            if self.fault(Fault::CountOnlyAdmitted) {
                had.count_ones() as u8
            } else {
                cost
            }
        };
        let new = home(cost, had);
        if new > c.disp_bound {
            return;
        }
        while s.records.iter().map(|r| home(r.cost, r.had)).sum::<u8>() + new > c.disp_bound {
            s.records.remove(0);
            s.ev |= EV_FORCED;
        }
        let phase = if self.fault(Fault::AnchorAtProposal) {
            Phase::Running
        } else {
            Phase::Event {
                known: false,
                at: None,
            }
        };
        s.records.push(Record {
            delay: Delay {
                phase,
                real: 0,
                credit: 0,
            },
            cost,
            run,
            had,
            fresh: true,
        });
    }

    /// Closures that first-close no session left are dropped; the rest renumbered in ID order.
    fn tidy(&self, s: &mut State) {
        let mut order: Vec<u8> = Vec::new();
        for seg in &s.segs {
            if let Seg::S(x) = seg
                && let Some(ci) = x.close
                && !order.contains(&ci)
            {
                order.push(ci);
            }
        }
        s.closures = order
            .iter()
            .map(|&ci| s.closures[usize::from(ci)])
            .collect();
        for seg in &mut s.segs {
            if let Seg::S(x) = seg
                && let Some(ci) = x.close
            {
                x.close = order.iter().position(|&o| o == ci).map(|p| p as u8);
            }
        }
        for r in &mut s.records {
            r.fresh = false;
        }
        if !self.cfg.events {
            s.ev = 0;
        }
        if self.cfg.stream && s.pending.is_empty() {
            for seg in &mut s.segs {
                if let Seg::S(x) = seg
                    && x.retired == Ret::Range
                    && x.owner == NOBODY
                    && !x.watched
                {
                    *seg = Seg::Folded;
                }
            }
            s.segs
                .dedup_by(|a, b| *a == Seg::Folded && *b == Seg::Folded);
        }
    }

    /// The home's session-retirement records (L871).
    fn records_held(s: &State) -> usize {
        let markers = s
            .segs
            .iter()
            .filter(|seg| matches!(seg, Seg::S(x) if x.retired == Ret::Marker))
            .count();
        let ranges = runs(&s.segs, |_, seg| match seg {
            Seg::Folded => true,
            Seg::S(x) => x.retired == Ret::Range,
        })
        .len();
        let coverage = runs(
            &s.segs,
            |_, seg| matches!(seg, Seg::S(x) if x.covered && x.retired != Ret::Range),
        )
        .len();
        s.closures.len() + markers + ranges + coverage
    }

    /// Obligations owed in `s`, as bits: live completions, sessions to compact, and the stream's
    /// followed session (§2.5 row 5).
    fn owed(&self, s: &State) -> u64 {
        let c = &self.cfg;
        let mut o = 0u64;
        if c.claim == Some(Claim::CommitOwed) {
            for (k, key) in s.keys.iter().enumerate() {
                if !key.ran {
                    o |= 1 << k;
                }
            }
            return o;
        }
        for (k, key) in s.keys.iter().enumerate() {
            if key.done.is_some() {
                o |= 1 << k;
            }
        }
        for (i, seg) in s.segs.iter().enumerate() {
            if let Seg::S(x) = seg
                && x.retired == Ret::No
                && ((c.stream && x.watched) || (!c.stream && x.issued && !x.incomplete))
            {
                o |= 1 << (16 + i.min(40));
            }
        }
        o
    }

    /// A leader that stays, inclusion within its bound, nothing late by the case's making: the
    /// conditions under which L2831 bounds the wait (Appendix A 'Session compaction delay').
    /// Under the claim L2878 the bound is asserted whatever the storage, as that claim would.
    fn stable(&self) -> bool {
        let c = &self.cfg;
        let no_lag = c.claim == Some(Claim::NoLagBound);
        c.elections == 0
            && c.churn.is_none()
            && (c.storage == Dep::Up || no_lag)
            && c.authority == Dep::Up
            && !c.slow_commit
            && !c.late_knowledge
            && c.fault.is_none()
            && (c.claim.is_none() || no_lag)
    }

    /// Every live completion and every closed session that can be compacted is reclaimed within
    /// the lag bound and one delay of its commit: none has waited longer than the lag for its
    /// inclusion, nor longer than `T_retire` since it.
    fn timely(&self, s: &State) -> bool {
        let c = &self.cfg;
        let late = |d: &Delay| match d.phase {
            Phase::Uncovered => d.real > c.lag,
            _ => d.real > c.retire,
        };
        !s.keys.iter().filter_map(|k| k.done.as_ref()).any(late)
            && !s.segs.iter().any(|g| {
                matches!(g, Seg::S(x) if !x.incomplete && x.retired == Ret::No
                    && x.close.is_some_and(|ci| late(&s.closures[usize::from(ci)])))
            })
    }

    fn abandoned_overdue(&self, s: &State) -> bool {
        let Some(Claim::WallBound(w)) = self.cfg.claim else {
            return false;
        };
        s.segs
            .iter()
            .any(|seg| matches!(seg, Seg::S(x) if x.abandoned && x.retired == Ret::No && x.age > w))
    }
}

impl Model for Reclaim {
    type State = State;
    type Action = Action;

    fn init_states(&self) -> Vec<State> {
        let c = &self.cfg;
        let mut segs: Vec<Seg> = Vec::new();
        if c.stream {
            segs.push(Seg::Folded);
        }
        for x in &c.sessions {
            segs.push(Seg::S(Sess {
                owner: x.owner,
                issued: x.issued,
                open: x.open,
                age: 0,
                incomplete: x.incomplete,
                fenced: x.fenced,
                abandoned: x.abandoned,
                seen: false,
                close: None,
                covered: false,
                retired: Ret::No,
                watched: false,
            }));
        }
        let outages = |d: Dep| match d {
            Dep::Outages(n) => n,
            _ => 0,
        };
        vec![State {
            leader: true,
            ready: false,
            age: 0,
            since_tick: None,
            pending: Vec::new(),
            inherited: 0,
            segs,
            closures: Vec::new(),
            keys: vec![
                KeySt {
                    done: None,
                    retired: false,
                    ran: false,
                    answered: None,
                };
                c.keys.len()
            ],
            records: Vec::new(),
            since_ask: 0,
            asked: false,
            count: 0,
            truth: 0,
            budget: c.issue_every,
            storage: c.storage != Dep::Never,
            storage_outages: outages(c.storage),
            authority: c.authority != Dep::Never,
            authority_outages: outages(c.authority),
            elections: c.elections,
            broke: 0,
            ev: 0,
        }]
    }

    fn actions(&self, s: &State, out: &mut Vec<Action>) {
        let c = &self.cfg;
        let mut due = false;
        // The authority closes a session at its caller's request, or at the end of its lifetime
        // on its own clock (§1.5 'Session lifetime').
        let mut opens = 0;
        for (i, seg) in s.segs.iter().enumerate() {
            if let Seg::S(x) = seg
                && x.issued
                && x.open
            {
                opens += 1;
                if x.abandoned && self.fault(Fault::NeverClosed) {
                    continue;
                }
                if !x.abandoned || x.age >= c.t_session {
                    out.push(Action::Expire(i as u8));
                }
                if x.age >= c.t_session {
                    due = true;
                }
            }
        }
        if c.stream {
            if s.budget >= c.issue_every && opens < c.max_open && s.segs.len() < c.window {
                out.push(Action::Issue(false));
                if !s.segs.iter().any(|g| matches!(g, Seg::S(x) if x.watched)) {
                    out.push(Action::Issue(true));
                }
            }
        } else if let Some(i) = s
            .segs
            .iter()
            .position(|g| matches!(g, Seg::S(x) if !x.issued))
            && (i == 0 || matches!(s.segs[i - 1], Seg::S(x) if x.issued))
        {
            out.push(Action::Issue(false));
        }
        if s.storage && s.storage_outages > 0 {
            out.push(Action::StorageDown);
        }
        if !s.storage && c.storage != Dep::Never {
            out.push(Action::StorageUp);
        }
        if s.authority && s.authority_outages > 0 {
            out.push(Action::AuthorityDown);
        }
        if !s.authority && c.authority != Dep::Never {
            out.push(Action::AuthorityUp);
        }
        if !s.leader {
            out.push(Action::Lead);
            if s.age >= c.gap {
                due = true;
            }
            if !due {
                out.push(Action::Elapse);
            }
            return;
        }
        if self.tick_due(s) {
            out.push(Action::Tick);
            due = true;
        }
        if Self::own_pending(s) {
            out.push(Action::Commit);
            if !c.slow_commit {
                due = true;
            }
        }
        if c.late_knowledge
            && s.records
                .iter()
                .any(|r| matches!(r.delay.phase, Phase::Event { known: false, .. }))
            && s.ready
        {
            out.push(Action::Learn);
        }
        let depose = match c.churn {
            None => s.elections > 0,
            Some((lmin, lmax)) => {
                if s.age >= lmax {
                    due = true;
                }
                s.age >= lmax || (s.age >= lmin && !Self::own_pending(s))
            }
        };
        if depose {
            for keep in 0..=s.pending.len() {
                out.push(if c.churn.is_some() {
                    Action::Churn(keep as u8)
                } else {
                    Action::Depose(keep as u8)
                });
            }
        }
        if s.ready {
            if self.can_include(s) {
                out.push(Action::Include);
                due = true;
            }
            if self.can_ask(s) {
                out.push(Action::Ask);
                due = true;
            }
            let room = Self::room(s);
            let compacting = Self::pending_has(s, |r| matches!(r, Rec::Compact { .. }));
            for (k, key) in s.keys.iter().enumerate() {
                out.push(Action::Attempt(k as u8));
                out.push(Action::Lookup(k as u8));
                if room
                    && let Some(d) = key.done
                    && self.passed(&d, c.retire, false)
                    && !Self::pending_has(s, |r| *r == Rec::Retire(k as u8))
                {
                    out.push(Action::Retire(k as u8));
                    due = true;
                }
            }
            if room && !compacting {
                for i in 0..s.segs.len() {
                    if self.marker_ok(s, i) {
                        out.push(Action::Marker(i as u8));
                        due = true;
                    }
                }
                if !self.fault(Fault::MarkersOnly) {
                    for (lo, hi) in self.range_runs(s) {
                        out.push(Action::Range(lo as u8, hi as u8));
                        due = true;
                    }
                }
            }
            let callers: Vec<u8> = if self.fault(Fault::CloseOnRequest) {
                vec![0, 1]
            } else {
                let mut v: Vec<u8> = c
                    .sessions
                    .iter()
                    .map(|x| x.owner)
                    .filter(|&o| o != NOBODY)
                    .collect();
                v.sort_unstable();
                v.dedup();
                v
            };
            for (i, seg) in s.segs.iter().enumerate() {
                let Seg::S(x) = seg else { continue };
                if x.close.is_some()
                    || x.retired != Ret::No
                    || x.abandoned
                    || !room
                    || Self::pending_has(
                        s,
                        |r| matches!(r, Rec::Close { session, .. } if usize::from(*session) == i),
                    )
                {
                    continue;
                }
                for &r in &callers {
                    if self.fault(Fault::CloseOnRequest) || (x.issued && x.owner == r) {
                        out.push(Action::CallerClose(r, i as u8));
                    }
                }
                if self.fault(Fault::HomeTimer) && !x.seen && !x.covered {
                    out.push(Action::TimerClose(i as u8));
                }
            }
            for (j, r) in s.records.iter().enumerate() {
                if self.passed(&r.delay, c.period, false) || self.fault(Fault::EarlyDrop) {
                    out.push(Action::Drop(j as u8));
                }
            }
        }
        if !due {
            out.push(Action::Elapse);
        }
    }

    fn next_state(&self, last: &State, action: Action) -> Option<State> {
        let c = &self.cfg;
        let mut s = last.clone();
        match action {
            Action::Elapse => {
                if c.churn.is_some() || !s.leader {
                    s.age = (s.age + 1).min(c.churn.map_or(0, |(_, l)| l).max(c.gap).max(1));
                }
                let rate = if self.fault(Fault::FastTimer) { 2 } else { 1 };
                if let Some(t) = s.since_tick {
                    s.since_tick = Some((t + rate).min(c.retire.max(c.period).max(2)));
                }
                let wall = match c.claim {
                    Some(Claim::WallBound(w)) => Some(w + 1),
                    _ => None,
                };
                for seg in &mut s.segs {
                    if let Seg::S(x) = seg
                        && x.issued
                    {
                        if let Some(w) = wall {
                            if x.retired == Ret::No {
                                x.age = (x.age + 1).min(w.max(c.t_session));
                            }
                        } else if x.open {
                            x.age = (x.age + 1).min(c.t_session);
                        }
                    }
                }
                let (lag, retire, period) = (c.lag, c.retire, c.period);
                for d in Self::inclusion_delays(&mut s) {
                    let cap = if d.phase == Phase::Uncovered {
                        lag + 1
                    } else {
                        retire + 1
                    };
                    add_real(d, cap);
                }
                for r in &mut s.records {
                    add_real(&mut r.delay, period);
                }
                s.since_ask = (s.since_ask + 1).min(c.cert);
                s.budget = (s.budget + 1).min(c.issue_every);
            }
            Action::Tick => self.propose(&mut s, Rec::Tick, true),
            Action::Commit => {
                let entries = std::mem::take(&mut s.pending);
                let first = if s.ready {
                    usize::MAX
                } else {
                    usize::from(s.inherited)
                };
                if s.inherited > 0 {
                    s.ev |= EV_INHERITED;
                }
                for (pos, e) in entries.iter().enumerate() {
                    self.apply(&mut s, e, pos as u8, pos == first);
                }
                s.inherited = 0;
                s.ready = true;
                if !c.late_knowledge {
                    for r in &mut s.records {
                        if let Phase::Event { known: false, at } = r.delay.phase {
                            r.delay.phase = Phase::Event { known: true, at };
                        }
                    }
                }
            }
            Action::Learn => {
                for r in &mut s.records {
                    if let Phase::Event { known: false, at } = r.delay.phase {
                        r.delay.phase = Phase::Event { known: true, at };
                    }
                }
            }
            Action::Depose(keep) | Action::Churn(keep) => {
                if s.pending.len() > usize::from(keep) {
                    s.ev |= EV_EXCLUDED;
                }
                s.pending.truncate(usize::from(keep));
                s.inherited = keep;
                for d in Self::inclusion_delays(&mut s) {
                    if matches!(d.phase, Phase::Event { at: Some(p), .. } if p >= keep) {
                        d.phase = Phase::Event {
                            known: true,
                            at: None,
                        };
                    }
                }
                for r in &mut s.records {
                    if let Phase::Event { at, .. } = r.delay.phase {
                        let at = at.filter(|&p| p < keep);
                        r.delay.phase = Phase::Event { known: false, at };
                    }
                }
                s.leader = false;
                s.ready = false;
                s.age = 0;
                s.since_tick = None;
                s.asked = false;
                s.count = if self.count_by_coverage() {
                    self.uncovered_closed(&s)
                } else {
                    0
                };
                if c.churn.is_none() {
                    s.elections -= 1;
                }
            }
            Action::Lead => {
                s.leader = true;
                s.age = 0;
            }
            Action::Include => {
                let pos = s.pending.len() as u8;
                let lag = c.lag;
                let mut s_ev = 0;
                for d in Self::inclusion_delays(&mut s) {
                    match d.phase {
                        Phase::Uncovered => {
                            if d.real > lag {
                                s_ev |= EV_LATE;
                            }
                            d.phase = Phase::Event {
                                known: true,
                                at: Some(pos),
                            };
                            d.real = 0;
                        }
                        Phase::Event { at: None, .. } => {
                            d.phase = Phase::Event {
                                known: true,
                                at: Some(pos),
                            };
                        }
                        _ => {}
                    }
                }
                s.ev |= s_ev;
                self.propose(&mut s, Rec::Inclusion, true);
            }
            Action::Ask => {
                let early = s.asked && s.since_ask < c.cert;
                if early {
                    s.ev |= EV_EARLY;
                }
                if early && s.truth <= c.count {
                    s.broke |= PC;
                }
                s.since_ask = 0;
                s.asked = true;
                s.truth = 0;
                s.count = if self.count_by_coverage() {
                    self.uncovered_closed(&s)
                } else {
                    0
                };
                if s.authority {
                    let rs = self.certified_runs(&s);
                    if !rs.is_empty() {
                        self.propose(&mut s, Rec::Certified(rs), false);
                    }
                }
            }
            Action::Expire(i) => {
                if let Seg::S(x) = &mut s.segs[usize::from(i)] {
                    x.open = false;
                    if !matches!(c.claim, Some(Claim::WallBound(_))) {
                        x.age = 0;
                    }
                }
            }
            Action::Issue(watch) => {
                if c.stream {
                    s.budget = 0;
                    s.segs.push(Seg::S(Sess {
                        owner: NOBODY,
                        issued: true,
                        open: true,
                        age: 0,
                        incomplete: false,
                        fenced: false,
                        abandoned: false,
                        seen: false,
                        close: None,
                        covered: false,
                        retired: Ret::No,
                        watched: watch,
                    }));
                } else {
                    let i = s
                        .segs
                        .iter()
                        .position(|g| matches!(g, Seg::S(x) if !x.issued))?;
                    if let Seg::S(x) = &mut s.segs[i] {
                        x.issued = true;
                        x.open = true;
                    }
                }
            }
            Action::CallerClose(r, i) => {
                self.propose(&mut s, Rec::Close { session: i, by: r }, false);
            }
            Action::TimerClose(i) => {
                self.propose(
                    &mut s,
                    Rec::Close {
                        session: i,
                        by: NOBODY,
                    },
                    false,
                );
            }
            Action::Attempt(k) => {
                let k = usize::from(k);
                let i = usize::from(c.keys[k]);
                match self.status(&s, k)? {
                    St::Unrecorded => {
                        let x = Self::sess(&s, i)?;
                        let holds =
                            |&(lo, hi): &(u8, u8)| (usize::from(lo)..=usize::from(hi)).contains(&i);
                        let closing = Self::pending_has(&s, |r| match r {
                            Rec::Close { session, .. } => usize::from(*session) == i,
                            Rec::Certified(rs) => rs.iter().any(holds),
                            _ => false,
                        });
                        if !x.issued || closing || !Self::room(&s) {
                            return None;
                        }
                        self.propose(&mut s, Rec::Completion(k as u8), false);
                    }
                    st => self.answer(&mut s, k, st),
                }
            }
            Action::Lookup(k) => {
                let st = self.status(&s, usize::from(k))?;
                self.answer(&mut s, usize::from(k), st);
            }
            Action::Retire(k) => self.propose(&mut s, Rec::Retire(k), false),
            Action::Marker(i) => self.propose(
                &mut s,
                Rec::Compact {
                    lo: i,
                    hi: i,
                    range: false,
                },
                true,
            ),
            Action::Range(lo, hi) => self.propose(
                &mut s,
                Rec::Compact {
                    lo,
                    hi,
                    range: true,
                },
                true,
            ),
            Action::Drop(j) => {
                let r = s.records.remove(usize::from(j));
                s.ev |= EV_DROP;
                if r.delay.real < c.period {
                    s.broke |= PP;
                }
            }
            Action::StorageDown => {
                s.storage = false;
                s.storage_outages -= 1;
            }
            Action::StorageUp => s.storage = true,
            Action::AuthorityDown => {
                s.authority = false;
                s.authority_outages -= 1;
            }
            Action::AuthorityUp => s.authority = true,
        }
        self.tidy(&mut s);
        Some(s)
    }

    fn properties(&self) -> Vec<Property<Self>> {
        vec![
            Property::always(T_, |_, s: &State| s.broke & PT == 0),
            Property::always(P_, |_, s: &State| s.broke & PP == 0),
            Property::always(Q_, |m: &Reclaim, s: &State| {
                s.records.iter().map(|r| u32::from(r.cost)).sum::<u32>()
                    <= u32::from(m.cfg.disp_bound)
            }),
            Property::always(R_, |_, s: &State| s.broke & PR == 0),
            Property::always(B_, |m: &Reclaim, s: &State| {
                Reclaim::records_held(s) <= m.cfg.reserve
            }),
            Property::always(G_, |_, s: &State| s.broke & PG == 0),
            Property::always(V_, |_, s: &State| s.broke & PV == 0),
            Property::always(C_, |_, s: &State| s.broke & PC == 0),
            Property::always(S_, |_, s: &State| s.broke & PS == 0),
            Property::always(K_, |_, s: &State| s.broke & PK == 0),
            Property::always(D_, |_, s: &State| s.broke & PD == 0),
            Property::always(X_, |_, s: &State| s.broke & PX == 0),
            Property::always(W_, |m: &Reclaim, s: &State| !m.abandoned_overdue(s)),
            Property::always(L_, |m: &Reclaim, s: &State| !m.stable() || m.timely(s)),
            Property::sometimes(W_FORCED, |_, s: &State| s.ev & EV_FORCED != 0),
            Property::sometimes(W_DROP, |_, s: &State| s.ev & EV_DROP != 0),
            Property::sometimes(W_ABSORB, |_, s: &State| s.ev & EV_ABSORB != 0),
            Property::sometimes(W_EXCLUDED, |_, s: &State| s.ev & EV_EXCLUDED != 0),
            Property::sometimes(W_INHERITED, |_, s: &State| s.ev & EV_INHERITED != 0),
            Property::sometimes(W_EARLY, |_, s: &State| s.ev & EV_EARLY != 0),
            Property::sometimes(W_LATE, |_, s: &State| s.ev & EV_LATE != 0),
            Property::sometimes(W_COVER_ONLY, |_, s: &State| s.ev & EV_COVER_ONLY != 0),
            Property::sometimes(W_CLOSED, |_, s: &State| {
                s.keys.iter().any(|k| k.answered == Some(St::Closed))
            }),
            Property::sometimes(W_RETIRED, |_, s: &State| {
                s.keys.iter().any(|k| k.answered == Some(St::Retired))
            }),
            Property::sometimes(W_HAD, |_, s: &State| {
                s.keys
                    .iter()
                    .any(|k| k.answered == Some(St::SessRetired(Disp::Had)))
            }),
            Property::sometimes(W_NO, |_, s: &State| {
                s.keys
                    .iter()
                    .any(|k| k.answered == Some(St::SessRetired(Disp::No)))
            }),
            Property::sometimes(W_NONE, |_, s: &State| {
                s.keys
                    .iter()
                    .any(|k| k.answered == Some(St::SessRetired(Disp::None)))
            }),
            Property::sometimes(W_MARKER, |_, s: &State| {
                s.segs
                    .iter()
                    .any(|g| matches!(g, Seg::S(x) if x.retired == Ret::Marker))
            }),
            Property::sometimes(W_RANGE, |_, s: &State| {
                s.segs.iter().enumerate().any(|(i, g)| match g {
                    Seg::Folded => i > 0,
                    Seg::S(x) => x.retired == Ret::Range,
                })
            }),
            Property::sometimes(W_HORIZON, |_, s: &State| {
                !s.segs.is_empty()
                    && s.segs.iter().all(|g| match g {
                        Seg::Folded => true,
                        Seg::S(x) => x.retired == Ret::Range || !x.issued,
                    })
            }),
            Property::sometimes(W_RECORDS, |_, s: &State| s.records.len() >= 2),
        ]
    }
}

// ----- the progress check over the enumerated graph ---------------------------------------------

/// What the enumeration found: the states, the progress counterexamples, the most
/// session-retirement records any state holds, and whether a cycle issues sessions.
struct Progress {
    states: usize,
    stuck: Vec<String>,
    most_records: usize,
    most_segs: usize,
    issue_cycle: bool,
}

fn fingerprint(s: &State) -> u64 {
    let mut h = DefaultHasher::new();
    s.hash(&mut h);
    h.finish()
}

fn progress(model: &Reclaim) -> Progress {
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
        assert!(states.len() <= MAX_STATES, "more than {MAX_STATES} states");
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
    let most_records = states.iter().map(Reclaim::records_held).max().unwrap_or(0);
    let most_segs = states.iter().map(|s| s.segs.len()).max().unwrap_or(0);
    let sccs = tarjan(&edges);
    let mut stuck = Vec::new();
    let mut issue_cycle = false;
    for comp in sccs {
        let members: HashSet<u32> = comp.iter().copied().collect();
        let inside: HashSet<&Action> = comp
            .iter()
            .flat_map(|&v| {
                edges[v as usize]
                    .iter()
                    .filter(|(_, t)| members.contains(t))
                    .map(|(a, _)| a)
            })
            .collect();
        if inside.iter().any(|a| matches!(a, Action::Issue(_))) {
            issue_cycle = true;
        }
        let owed = comp
            .iter()
            .fold(u64::MAX, |acc, &v| acc & model.owed(&states[v as usize]));
        if owed == 0 {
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
        if always.iter().all(|a| inside.contains(a)) {
            stuck.push(format!(
                "obligations {owed:#x} owed in a fair component of {} state(s), e.g. {:?}",
                comp.len(),
                states[comp[0] as usize]
            ));
        }
    }
    Progress {
        states: states.len(),
        stuck,
        most_records,
        most_segs,
        issue_cycle,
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
    let checker = Reclaim { cfg }
        .checker()
        .target_state_count(MAX_GENERATED)
        .spawn_bfs()
        .join();
    assert!(
        checker.state_count() < MAX_GENERATED && checker.unique_state_count() < MAX_STATES,
        "more than {MAX_STATES} states"
    );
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

/// Safety and progress of one configuration: nothing may break, nothing stick, and each witness
/// named must be reached. Returns the enumeration.
#[track_caller]
fn holds(name: &str, cfg: Config, witnesses: &[&str]) -> Progress {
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
    let p = progress(&Reclaim { cfg });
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
        "{name}: {} states, every property holds, reclamation completes ({:.1?})",
        p.states,
        started.elapsed()
    );
    let mut witnessed = found.witnessed.clone();
    witnessed.sort_unstable();
    eprintln!("{name}: reached {witnessed:?}");
    p
}

/// A run with a fault (or a claim) must break each named property, with a replayable path.
#[track_caller]
fn fails(name: &str, cfg: Config, properties: &[&'static str]) {
    let started = std::time::Instant::now();
    let checker = Reclaim { cfg }
        .checker()
        .finish_when(HasDiscoveries::AllOf(properties.iter().copied().collect()))
        .target_state_count(MAX_GENERATED)
        .spawn_bfs()
        .join();
    for &property in properties {
        let path = checker.discovery(property);
        assert!(
            path.is_some(),
            "{name} must break {property}; found {:?}",
            checker.discoveries().keys()
        );
        eprintln!(
            "{name}: {property} broken in {} steps",
            path.expect("a counterexample").into_actions().len()
        );
    }
    eprintln!(
        "{name}: {} states ({:.1?})",
        checker.unique_state_count(),
        started.elapsed()
    );
}

/// A run must break no safety property and fail the progress check.
#[track_caller]
fn stalls(name: &str, cfg: Config) {
    let started = std::time::Instant::now();
    let found = safety(cfg.clone());
    assert!(
        found.broken.is_empty(),
        "{name} breaks no safety property: {:?}\n{}",
        found.broken,
        found.paths.join("\n")
    );
    let p = progress(&Reclaim { cfg });
    assert!(
        !p.stuck.is_empty(),
        "{name}: the progress check must find an obligation never met ({} states)",
        p.states
    );
    eprintln!(
        "{name}: {} fair component(s) among {} states leave reclamation undone ({:.1?})",
        p.stuck.len(),
        p.states,
        started.elapsed()
    );
}

// ----- the configurations ------------------------------------------------------------------------

const X: u8 = 0;
const Y: u8 = 1;

/// §7.3's retirement and session test in small (L2522–L2527): A abandoned and open; B with one
/// key; U a session the home never sees; certification, ranges, the horizon, and records.
fn items() -> Config {
    let mut c = Config::new(vec![abandoned(X), open(X), open(NOBODY)], vec![1]);
    c.records = true;
    c.disp_bound = 8;
    c
}

/// A session with one key, closed at its caller's request, retired and compacted to a marker,
/// with a change of leader at any point.
fn one_session() -> Config {
    let mut c = Config::new(vec![open(X)], vec![0]);
    c.elections = 1;
    c.records = true;
    c.disp_bound = 8;
    c
}

/// The pin without a time bound under the sessions above it, in small.
fn pinned() -> Config {
    let mut c = Config::new(vec![pin(X), open(NOBODY), open(Y)], vec![0, 2]);
    c.records = true;
    c.disp_bound = 8;
    c
}

/// L2827: one pin and an unbounded stream of sessions above it.
fn stream() -> Config {
    let mut c = Config::new(vec![pin(NOBODY)], vec![]);
    c.stream = true;
    c.t_session = 1;
    c.window = 9;
    c.reserve = c.l870_bound();
    c
}

// ----- the cases that hold -----------------------------------------------------------------------

/// L2786's items at one home: retirement on verified inclusion and `T_retire`, closure at a
/// caller's request and on certification, the compaction delay, compaction to markers and retired
/// ranges and the horizon, records of dispositions, with lookups and attempts at any point.
#[test]
fn the_reclamation_items_hold() {
    holds(
        "items",
        items(),
        &[
            W_CLOSED, W_RETIRED, W_HAD, W_NO, W_MARKER, W_RANGE, W_HORIZON, W_ABSORB,
        ],
    );
}

/// The items with the environment's faults between, on an abandoned session and one with a key:
/// a change of leader at any point, late commits, the checkpoint storage and the identity
/// authority each withheld once for a span of any length (without records of dispositions, which
/// the smaller cases carry across changes of leader and late commits).
#[test]
fn the_reclamation_items_hold_under_faults_of_the_environment() {
    let items = || Config::new(vec![abandoned(X), open(X)], vec![1]);
    let mut c = items();
    c.elections = 1;
    c.storage = Dep::Outages(1);
    holds(
        "items, a change of leader and the storage withheld",
        c,
        &[W_RETIRED, W_HORIZON, W_EXCLUDED, W_INHERITED, W_LATE],
    );
    let mut c = items();
    c.authority = Dep::Outages(1);
    c.storage = Dep::Outages(1);
    holds(
        "items, the authority and the storage withheld",
        c,
        &[W_RETIRED, W_HORIZON, W_LATE],
    );
    let mut c = items();
    c.elections = 1;
    c.slow_commit = true;
    holds(
        "items, a change of leader and late commits",
        c,
        &[W_RETIRED, W_HORIZON, W_EXCLUDED, W_INHERITED],
    );
}

/// A retry under a closed, retired or compacted session is answered with its durable status, and
/// never run again (§1.4, L806), across a change of leader that keeps or excludes what was
/// proposed.
#[test]
fn a_retry_is_answered_with_its_durable_status() {
    holds(
        "one session",
        one_session(),
        &[
            W_CLOSED,
            W_RETIRED,
            W_HAD,
            W_NO,
            W_MARKER,
            W_EXCLUDED,
            W_INHERITED,
        ],
    );
    let mut c = one_session();
    c.slow_commit = true;
    c.elections = 1;
    holds("one session, commits late", c, &[W_RETIRED, W_HAD]);
}

/// L870 and L864: a pin without a time bound is never compacted, and no retired range holds it;
/// the sessions above it are retired all the same; its key is never answered `ClosedSession`.
#[test]
fn a_pin_without_a_time_bound() {
    holds("pinned", pinned(), &[W_RANGE, W_NO]);
}

/// L2827: bounded session-retirement records with one pin and an unbounded sequence of sessions
/// above it. The records stay within L871's bound in every state of a graph in which a cycle issues
/// sessions without end; the run's window never fills, and a wider window does not change the most
/// records held; the followed session is always compacted. And the expanding run of §7.3 step 9:
/// range closures over a growing certified run at an interval shorter than the delay, the retired
/// range still advancing.
#[test]
fn bounded_records_above_a_pin() {
    let c = stream();
    let bound = c.reserve;
    let window = c.window;
    let p = holds("stream", c, &[W_RANGE, W_MARKER, W_ABSORB]);
    assert!(
        p.issue_cycle,
        "a cycle of the graph issues sessions without end"
    );
    assert!(p.most_records <= bound);
    assert!(
        p.most_segs < window,
        "the run's window never limits the stream"
    );
    eprintln!(
        "stream: at most {} session-retirement records held (L871's bound here {bound})",
        p.most_records
    );
    // The same maximum with a wider window: it does not grow with the sessions that ran.
    let mut c = stream();
    c.window = window + 2;
    let wider = progress(&Reclaim { cfg: c });
    assert!(wider.stuck.is_empty() && wider.most_records == p.most_records);
    let mut c = stream();
    c.retire = 2;
    c.window = 10;
    c.reserve = c.l870_bound();
    let window = c.window;
    let p = holds(
        "expanding run, a delay longer than the interval",
        c,
        &[W_RANGE],
    );
    assert!(p.issue_cycle);
    assert!(p.most_segs < window);
    eprintln!(
        "expanding run: at most {} session-retirement records held",
        p.most_records
    );
}

/// L2859: a home restricted to individual markers above the pin exhausts the control reserve that
/// a home with retired ranges never passes (the most records the conforming stream holds).
#[test]
fn markers_only_exhaust_the_reserve() {
    let p = progress(&Reclaim { cfg: stream() });
    assert!(p.stuck.is_empty());
    let mut c = stream();
    c.fault = Some(Fault::MarkersOnly);
    c.reserve = p.most_records;
    c.window = p.most_records + 6;
    fails("MarkersOnly", c.clone(), &[B_]);
    // The records grow with the run's window, that is with the sessions run, without bound.
    c.reserve = usize::MAX;
    let most = |window: usize| {
        let mut c = c.clone();
        c.window = window;
        progress(&Reclaim { cfg: c }).most_records
    };
    let (small, large) = (most(9), most(11));
    assert!(large > small && small > p.most_records);
    eprintln!(
        "MarkersOnly: at most {small} records in a window of 9 segments, {large} in one of 11 \
         (a home with ranges: {})",
        p.most_records
    );
}

/// L2827: records of dispositions under compactions without end within one period stay within the
/// disposition bound, the oldest dropped first, and none is dropped before its period otherwise.
#[test]
fn the_disposition_bound_in_a_stream() {
    let mut c = stream();
    c.records = true;
    c.period = 3;
    c.disp_bound = 6;
    holds("stream with records", c, &[W_RECORDS, W_FORCED, W_DROP]);
}

/// L2829: leadership that changes for ever, at intervals shorter than `T_retire`, with terms longer
/// than the tick interval and a leaderless gap: every completion retired, every closed session
/// compacted, nothing early against real time.
#[test]
fn retirement_under_churn() {
    let mut c = Config::new(vec![open(X), open(NOBODY)], vec![0]);
    c.retire = 3;
    c.churn = Some((2, 2));
    c.gap = 1;
    c.records = true;
    c.period = 2;
    c.disp_bound = 8;
    holds(
        "churn",
        c,
        &[W_RETIRED, W_RANGE, W_EXCLUDED, W_INHERITED, W_DROP],
    );
    let mut c = stream();
    c.retire = 3;
    c.churn = Some((2, 2));
    c.gap = 1;
    c.issue_every = 4;
    c.window = 9;
    c.events = false;
    c.reserve = c.l870_bound();
    let (bound, window) = (c.reserve, c.window);
    let p = holds("churn, a stream above a pin", c, &[W_RANGE]);
    assert!(p.issue_cycle && p.most_segs < window && p.most_records <= bound);
    eprintln!(
        "churn, a stream: at most {} session-retirement records held (L871's bound here {bound})",
        p.most_records
    );
}

/// L2831 and §7.3 'Checkpoints withheld': inclusion withheld for spans of any length; nothing
/// committed since the last inclusion is retired or compacted, each waits its whole delay from its
/// inclusion, and all is reclaimed once inclusion returns.
#[test]
fn late_inclusion() {
    let mut c = Config::new(vec![open(X), open(NOBODY)], vec![0]);
    c.storage = Dep::Outages(2);
    c.retire = 2;
    holds("late inclusion", c, &[W_RETIRED, W_LATE]);
}

/// L2829 and §7.3 'A delayed anchor': late commits and late knowledge of a commit, with records of
/// dispositions and a change of leader; no record dropped before its period from the commit.
#[test]
fn delayed_anchors() {
    let mut c = one_session();
    c.records = true;
    c.disp_bound = 8;
    c.slow_commit = true;
    holds("late commits", c.clone(), &[W_HAD, W_DROP, W_INHERITED]);
    c.late_knowledge = true;
    holds("late knowledge", c, &[W_HAD, W_DROP, W_INHERITED]);
}

/// §7.3 L2535 and step 10 (L2531): sessions closed at the home by their caller, open at the
/// authority or closed there too; the home asks once on the count and not again early.
#[test]
fn early_certification_on_the_count() {
    let mut c = Config::new(vec![open(X), open(X), open(X)], vec![]);
    c.cert = 3;
    holds("closed at the home, open at the authority", c, &[W_EARLY]);
    let mut c = Config::new(vec![closed(X), closed(X), open(X)], vec![]);
    c.cert = 3;
    holds(
        "closed at the home and at the authority",
        c,
        &[W_EARLY, W_COVER_ONLY],
    );
}

// ----- the faults --------------------------------------------------------------------------------

/// Each fault of the home breaks the properties it should, with a replayable counterexample.
#[test]
fn every_reclamation_fault_is_found() {
    let with = |mut c: Config, f: Fault| {
        c.fault = Some(f);
        c
    };
    let ranges = || {
        let mut c = Config::new(vec![open(X), open(Y)], vec![0, 1]);
        c.records = true;
        c.disp_bound = 8;
        c
    };
    let cert3 = |sessions: Vec<SessCfg>| {
        let mut c = Config::new(sessions, vec![]);
        c.cert = 3;
        c
    };
    let cases: Vec<(Config, &[&'static str])> = vec![
        (with(one_session(), Fault::SkipDelay), &[T_]),
        (with(ranges(), Fault::RangeDisposition), &[K_]),
        (with(pinned(), Fault::IncompleteDisposition), &[G_, K_]),
        (with(ranges(), Fault::EarlyDrop), &[P_]),
        (with(ranges(), Fault::AbsorbedInRun), &[R_, K_]),
        (
            {
                let mut c = with(stream(), Fault::CountOnlyAdmitted);
                c.records = true;
                c.period = 3;
                c.disp_bound = 6;
                c
            },
            &[Q_],
        ),
        (
            {
                let mut c = with(one_session(), Fault::AnchorAtProposal);
                c.records = true;
                c.disp_bound = 8;
                c.slow_commit = true;
                c.elections = 0;
                c
            },
            &[P_],
        ),
        (
            {
                let mut c = with(one_session(), Fault::AnchorAtFirstTick);
                c.records = true;
                c.disp_bound = 8;
                c.slow_commit = true;
                c
            },
            &[P_],
        ),
        (with(pinned(), Fault::ClosedIncomplete), &[K_]),
        (with(pinned(), Fault::FencedUnrecorded), &[K_]),
        (
            with(one_session(), Fault::NoRetirementEvidence),
            &[S_, K_, D_],
        ),
        (with(pinned(), Fault::RangeOverPin), &[G_]),
        (with(ranges(), Fault::RangeUncertified), &[G_]),
        (with(ranges(), Fault::RecordEmptyRun), &[R_]),
        (
            {
                let mut c = with(one_session(), Fault::MeasureFromCommit);
                c.storage = Dep::Outages(1);
                c.retire = 2;
                c.elections = 0;
                c
            },
            &[T_],
        ),
        (
            with(
                Config::new(vec![open(X), unissued(X), open(Y)], vec![]),
                Fault::CloseOnRequest,
            ),
            &[V_],
        ),
        (
            with(
                Config::new(vec![open(X), open(NOBODY)], vec![]),
                Fault::HomeTimer,
            ),
            &[V_],
        ),
        (
            with(cert3(vec![open(X), open(X)]), Fault::CountUntilCovered),
            &[C_],
        ),
        (
            with(
                cert3(vec![closed(X), closed(X)]),
                Fault::CoverageOnlyIfClosing,
            ),
            &[C_],
        ),
        (
            with(
                Config::new(vec![open(X), open(NOBODY)], vec![]),
                Fault::AuthorityForgets,
            ),
            &[G_],
        ),
        (
            {
                let mut c = with(one_session(), Fault::FastTimer);
                c.retire = 2;
                c.elections = 0;
                c
            },
            &[T_],
        ),
    ];
    for (cfg, properties) in cases {
        let name = format!("{:?}", cfg.fault.expect("a fault"));
        fails(&name, cfg, properties);
    }
}

/// L2847 and L2855, found by the progress check alone: a range closure that restarts the delays of
/// the sessions it covers never lets the range advance while certification recurs at an interval
/// shorter than the delay; an abandoned session never closed pins the horizon without bound.
#[test]
fn the_progress_faults_are_found() {
    let mut c = Config::new(vec![open(NOBODY), open(NOBODY)], vec![]);
    c.retire = 2;
    c.fault = Some(Fault::RestartRange);
    stalls("RestartRange", c);
    let mut c = Config::new(vec![abandoned(X), open(NOBODY)], vec![]);
    c.fault = Some(Fault::NeverClosed);
    stalls("NeverClosed", c);
}

/// L2875–L2878: the assertions §7.8 forbids each yield a counterexample.
#[test]
fn the_wrong_claims_fail() {
    let mut c = one_session();
    c.elections = 0;
    c.claim = Some(Claim::CommitOwed);
    stalls("L2875: a commit owed to every key", c);
    let mut c = one_session();
    c.elections = 0;
    c.claim = Some(Claim::ClosedPromised);
    fails("L2876: ClosedSession promised", c, &[X_]);
    let mut c = Config::new(vec![abandoned(X), open(NOBODY)], vec![]);
    c.authority = Dep::Outages(1);
    c.claim = Some(Claim::WallBound(6));
    fails("L2877: a bound in real time", c, &[W_]);
    // L2878 (and L2831: "A model that asserts row 5, or the record bound, with no bound on the
    // lag must fail. A home that never cuts a checkpoint is its counterexample."): with every
    // other dependency present and no qualifying manifest ever, nothing is reclaimed, the bound
    // of (L) fails, and the stream's records pass what a home with checkpoints ever holds.
    let mut c = Config::new(vec![open(X)], vec![0]);
    c.storage = Dep::Never;
    c.claim = Some(Claim::NoLagBound);
    let p = progress(&Reclaim { cfg: c.clone() });
    assert!(
        !p.stuck.is_empty(),
        "L2878: the progress check must find what is never reclaimed"
    );
    eprintln!(
        "L2878: {} fair component(s) among {} states leave reclamation undone",
        p.stuck.len(),
        p.states
    );
    fails(
        "L2878: reclaimed within the lag bound, no lag bound",
        c,
        &[L_],
    );
    let most = progress(&Reclaim { cfg: stream() }).most_records;
    let mut c = stream();
    c.storage = Dep::Never;
    c.claim = Some(Claim::NoLagBound);
    c.reserve = most;
    c.window = most + 6;
    fails("L2878: the record bound, no lag bound", c, &[B_]);
}
