//! The measuring feature `gc-log` (ADR-031 I.1, J.1; slice WS-P8.0; never shipped): one record per
//! collection, nothing per allocation, written as the command returns under `MANYTALK_GC_LOG`.
//! `gc_costs --only ladder` (`crates/mt-conformance/benches/gc_costs.rs`) reads it to get what
//! `RuntimeDiagnostics collections` cannot say (ADR-031 I.1): that protocol's `lastLiveWords` was
//! the to-space's carved top, a whole number of copy chunks, until slice WS-R1P.1 made it the
//! copied words (ADR-032 C.3), and it has neither the threshold nor the words allocated.
//!
//! Timing is never read from this build: elapsed times and the totals of a run come from the
//! shipped binary, this one's runs being separate (ADR-031 J.1). A collection's pause in a record
//! is the same `Instant` span that [`crate::GcStats::last_pause`] reports, and the record is
//! written after it is taken.
//!
//! The default build compiles none of this: the collector's call sites and the parallel copy's
//! clock are `#[cfg(feature = "gc-log")]`, and the machine code of a build without it is byte for
//! byte the same (`__TEXT,__text`, ADR-029 H.3's check); since slice WS-R1P.1 the copied words are
//! counted in every build, the threshold reading them (ADR-032 C.3).

use std::cell::Cell;
use std::io::Write;
use std::sync::Mutex;
use std::time::Duration;

/// One collection, as ADR-031 I.1 lists its fields.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GcRecord {
    /// `full`: an allocation found the active space above the threshold; `requested`:
    /// `RuntimeDiagnostics collectGarbage`, the stress mode, an image save, a full actor table;
    /// since slice WS-P8.0d `runner`: a requested collection the test runner leads between two
    /// tests (`Session::collect`, under a [`Label`]); since slice WS-RC2 `compacting`:
    /// `RuntimeDiagnostics collectGarbageCompacting` (ADR-034 B.4), whatever the label.
    pub cause: &'static str,
    /// The collection's pause, as `GcStats::last_pause`.
    pub pause: Duration,
    /// The words carved in from-space when it started: the live data plus the garbage plus every
    /// chunk tail. Less the last record's [`to_top_words`](Self::to_top_words), what the mutators
    /// carved since the last collection.
    pub used_words_before: usize,
    /// The words of the objects it copied, exactly (chunk tails excluded): the survivors, what
    /// `RuntimeDiagnostics collections` reports as `lastLiveWords` since slice WS-R1P.1.
    pub copied_words: u64,
    /// The to-space's carved top after it (`Space::top`): the survivors and the copy chunks'
    /// tails (`lastLiveWords` before slice WS-R1P.1).
    pub to_top_words: usize,
    /// The threshold after it, in words: since slice WS-R1P.1 the logical threshold, the live
    /// words and the budget above them (ADR-032 C.3), the index the next collection is triggered
    /// at lying the copy's chunk tails above it.
    pub threshold_after_words: usize,
    /// The worker slots attached when it ran.
    pub workers: u32,
    /// The weak slots it cleared (ADR-023 B.2; slice WS-R1P.1: C.3's determinism test compares
    /// them collection by collection).
    pub weak_cleared: u64,
    /// The ephemerons it cleared (ADR-023 D.1; slice WS-R1P.1).
    pub ephemerons_cleared: u64,
    /// The Symbols it dropped from the symbol table (ADR-023 D.3; slice WS-R1P.1).
    pub symbols_dropped: u64,
    /// The parallel copy's threads and steps (ADR-032 A.5, D.5; slice WS-R1P.1, the prototype of
    /// slice WS-P8.5 before it): `None` for the serial copy.
    pub par: Option<ParLog>,
    /// The threads the collection was offered, the leader included (ADR-032 D.4; slice
    /// WS-R1P.4): the rule's count per collection, at most the threads available in the round.
    pub planned_threads: u32,
    /// The nursery knob's budget after it, B_Y = max(N_Y, U) in words, when the knob is set
    /// (`MANYTALK_GC_NURSERY`; ADR-033 D.2, A.8; slice WS-Z1; `crate::nursery`).
    pub nursery_words: Option<usize>,
    /// U: the words of objects an open attempt labels that it copied (ADR-033 A.8; slice WS-Z1).
    pub labelled_words: u64,
    /// The observer's slowdown for this collection, per mille of the count-up's time per live word
    /// (ADR-032 D.5): `None` for a collection it does not observe (not full, under 64 MiB live,
    /// or no count-up ran).
    pub slowdown_permille: Option<u32>,
    /// Whether the observer reports a mismatch after it: at least 4 of the last 8 observed
    /// collections past `count_up::OBSERVER_FACTOR`.
    pub mismatch: bool,
    /// The idle trigger's collection (ADR-032 E.10; slice WS-K92): its predicted pause in
    /// nanoseconds and whether a process waited for it (became runnable, or its sleep's deadline
    /// passed, during the stop); `None` for every other collection.
    pub idle: Option<(u64, bool)>,
    /// The low-space level this collection entered or left (ADR-032 E.11.4 part 1; slice
    /// WS-LS1): `enter`, `leave` or `critical`; `None` for a collection that changed none.
    pub low_space: Option<&'static str>,
    /// The probe's reading when this collection was one (the owner's decision D108; slice
    /// WS-R1P.9; with the measuring build `count-up-knobs` and `MANYTALK_GC_PROBE=1`,
    /// `count_up::GcProbe`).
    #[cfg(feature = "count-up-knobs")]
    pub probe: Option<crate::count_up::ProbeReading>,
    /// Whether the probe passed over this observed collection, neither probe nor comparison,
    /// because its from-space held an open attempt's chunk (D108; the integrator's addition).
    #[cfg(feature = "count-up-knobs")]
    pub probe_passed: bool,
    /// How it ran (ADR-034 B.4; slice WS-RC2): `copy` or `compact`.
    pub method: &'static str,
    /// A compaction's threads, words moved, dense prefix, longest chain of waits, rescans and
    /// phases (ADR-034 B.4, E.2's `compact` and `shapes` rows): `None` for a copy.
    pub compact: Option<CompactLog>,
    /// `auto` switched in its pause (ADR-034 B.2): the threshold's bound rose to C′.
    pub switched: bool,
    /// `auto` returned to the copying bound in its pause (B.2).
    pub returned: bool,
    /// The words given back inside its pause — the switch's idle semispace, a requested
    /// compaction's, a shrink's while the heap compacts (C.5), and since slice WS-RC2c the side
    /// tables' pages where the pause gives them back (the return, a requested compaction, a
    /// collection that leaves the heap copying; on macOS and Linux, and since slice WS-RC3 on
    /// Windows' reservation arm, where a round whose commit of them was refused gives them back
    /// too) — and the nanoseconds it took (E.2's `switch` row).
    pub given_back_words: u64,
    /// The nanoseconds those give-backs took.
    pub give_back_ns: u64,
    /// The heap's commit charge in words at the pause's peak and after its rule step, on
    /// Windows' reservation arm under a ceiling (ADR-034 C.6; the administrator's decision D124,
    /// slice WS-RC4): `None` elsewhere.
    pub charge_words: Option<(u64, u64)>,
    /// A re-form of the frozen code region in the copy's stop (ADR-033 G.7, H.9; slice WS-FC3):
    /// its phases and words; `None` for every other collection.
    pub reform: Option<ReformLog>,
    /// The collection's whole stop in nanoseconds (slice WS-PF7): from its round's open to the end
    /// of its close — the time to the safepoints, the pause, the release and the wakes of the
    /// stopped workers that slept, until none is parked —, which [`pause`](Self::pause) leaves
    /// out; 0 when no round's close amended it.
    pub stop_ns: u64,
    /// The stopped workers' sleeps the backstop's timeout ended after a release had passed them
    /// over, the heap's total at this collection's close (slice WS-PF7; `StopSleeps`): 0 in a
    /// healthy run.
    pub timeout_wakes: u64,
}

/// What a re-form of the frozen code region did (ADR-033 H.9's phases; slice WS-FC3), for its
/// collection's record: the nanoseconds of the mark, the selection, the slide and the fold, and of
/// the copy after them with the region's bookkeeping (the record's pause holds them all), the
/// region's words reclaimed and folded, and its words after it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ReformLog {
    /// The full mark's nanoseconds, the region traced (G.7).
    pub mark_ns: u64,
    /// The fold-in's selection's nanoseconds (H.9).
    pub select_ns: u64,
    /// The region's summary and slide's nanoseconds.
    pub slide_ns: u64,
    /// The fold's nanoseconds.
    pub fold_ns: u64,
    /// The copy's nanoseconds and the region's bookkeeping after it.
    pub copy_ns: u64,
    /// The region's words reclaimed.
    pub reclaimed_words: u64,
    /// The words folded into the region.
    pub folded_words: u64,
    /// The region's words after the re-form.
    pub region_words: u64,
    /// The threads that scanned an object in its mark.
    pub mark_threads: u64,
}

/// What a compaction (`crate::compact`; ADR-034) did, for its record (B.4): the threads that did
/// any of its work, the leader included, the words it moved, its dense prefix, the longest chain
/// of waits among its slides in regions, its marking's rescans, and the nanoseconds of its phases
/// (A.1): `mark` from the collection's start (the discarded chunks forwarded, the roots' first
/// visit, the marking phases and their rescans, the ephemeron roots, the weak policy, the
/// fixpoint, the symbol table and the weak pass), `summary` (the counts, the prefix sums, the
/// dense prefix, the plan of the waits), `slide` (the roots' second visit, the `IdTable` rekeyed,
/// the chunk table rebuilt, the slides), `clear` (the bitmap and the first objects cleared) and
/// `install` (the top, the tables, the ephemeron roots, the census, the rule and the statistics,
/// and the pages given back in the pause, which `give_back_ns` reads apart); they sum to the
/// record's pause.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CompactLog {
    /// The threads that did any of its work, the leader included.
    pub threads: u32,
    /// The words it moved: the live words above the dense prefix that lay above their
    /// destination (A.4).
    pub moved_words: u64,
    /// Its dense prefix in words (A.4, question 5).
    pub dense_prefix_words: u64,
    /// The longest chain of waits among its slides, in regions (A.4), the shadows' cut included
    /// (D132; slice WS-RC6): the plan's, a shadow's copy back among them.
    pub chain: u64,
    /// The longest chain the plan would have without shadows (A.4 before D132): read under
    /// `MANYTALK_GC_WHATIF=1` alone, so that the measured pause carries no measuring work of it.
    pub chain_uncut: Option<u64>,
    /// The longest chain of waits the run met (the independent review's M1): each slide one more
    /// than the latest of what it waited for, a shadow's slide into its buffer one more than the
    /// copy back that last returned that buffer — so that it reads the pool's buffers, which the
    /// plan's chain does not.
    pub chain_run: u64,
    /// The regions the plan made shadows (D132).
    pub shadows: u64,
    /// Their write ranges' words.
    pub shadow_words: u64,
    /// The shadows slid into a buffer and copied back (D132).
    pub shadows_buffered: u64,
    /// The shadows slid in place, their waits done before a thread took them with a buffer.
    pub shadows_in_place: u64,
    /// The buffers of the compaction's shadow pool (D132).
    pub shadow_buffers: u64,
    /// Its marking's rescans after a stack overflowed (A.2).
    pub rescans: u64,
    /// Nanoseconds of the mark (see the type's documentation).
    pub mark_ns: u64,
    /// The summary.
    pub summary_ns: u64,
    /// The roots' second visit, the tables rebuilt and the slides.
    pub slide_ns: u64,
    /// The side tables' clear.
    pub clear_ns: u64,
    /// The installation.
    pub install_ns: u64,
    /// The symbol table's pass, part of [`mark_ns`](Self::mark_ns) (ADR-038 H (d); slice WS-S3).
    pub symbols_ns: u64,
    /// The slots it read, 2^k of them.
    pub symbol_slots: u64,
    /// Slice WS-RC5's what-ifs of a dense prefix that leaves dead words in place (ADR-034 B.6,
    /// still its choice by readings after D132): the plan's chain under that choice, computed from
    /// this compaction's plan alone (`compact::what_if`; nothing slides differently), under
    /// `MANYTALK_GC_WHATIF=1` alone. Printed as [`WHAT_IF_NAMES`].
    pub what_if: Option<[u64; WHAT_IF_FIELDS]>,
}

/// How many what-ifs a compaction's record carries (slice WS-RC5's, kept by slice WS-RC6).
pub const WHAT_IF_FIELDS: usize = 12;

/// The what-ifs' names in the record line (slice WS-RC5's): `dw4r_*`, `dw01_*`, `dw1_*` a dense
/// prefix that leaves dead words in place up to 4 regions' words, 0.1 % and 1 % of the live words
/// (its words, the dead words it leaves, about the words that would move, the chain without
/// shadows). WS-RC5's shadow what-ifs (`sh64_*`, `sh256_*`, `dw01sh64_*`) are gone since slice
/// WS-RC6: the shadows built report their own chain and counts.
pub const WHAT_IF_NAMES: [&str; WHAT_IF_FIELDS] = [
    "dw4r_prefix",
    "dw4r_dead",
    "dw4r_moved",
    "dw4r_chain",
    "dw01_prefix",
    "dw01_dead",
    "dw01_moved",
    "dw01_chain",
    "dw1_prefix",
    "dw1_dead",
    "dw1_moved",
    "dw1_chain",
];

/// What a parallel copy (`crate::gc_par`; ADR-032) did: its copying threads, the time of each of
/// its steps, the serial ones apart from the parallel scans, and the words its busiest and idlest
/// thread copied. The steps cover the pause: from the collection's start, `prep` (the chunk table
/// and the `IdTable` taken, the census opened, the to-space reset, a discarded chunk's objects
/// marked, the symbol table found, the job set up), `roots` (the symbol array, `nil`, the image
/// root, the class table, the leader's and the lent roots, traced by the leader), `scan` (every
/// parallel scan phase), `weak` (the weak policy's decisions), `eph` (the ephemeron roots taken and
/// the fixpoint's end), `symbols` (the symbol table's settlement, on the leader or in a phase of
/// the threads'), `weakpass` (the weak pass), `join` (the helpers' end and the chunks merged; until
/// slice WS-S3 the helpers' end was counted in `symbols`; since slice WS-S3c it begins with a pass on
/// the leader, and `join` holds what is left of it after the pass), `ids` (the `IdTable` rebuilt),
/// `census`
/// (the tags noted), `install` (the chunk table, the `IdTable` and the space installed, the
/// ephemeron roots settled, the census's hooks, the threshold and the statistics).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ParLog {
    /// The copying threads that took part, the leader included.
    pub threads: u32,
    /// Nanoseconds of each step (see the type's documentation).
    pub prep_ns: u64,
    /// The roots' tracing.
    pub roots_ns: u64,
    /// The parallel scans.
    pub scan_ns: u64,
    /// The weak policy's decisions.
    pub weak_ns: u64,
    /// The ephemerons' fixpoint outside the scans.
    pub eph_ns: u64,
    /// The symbol table's settlement.
    pub symbols_ns: u64,
    /// The slots it read, 2^k of them (ADR-038 H (d); slice WS-S1).
    pub symbol_slots: u64,
    /// The array of the symbol table given its place, the copy's first object: a part of
    /// [`roots_ns`](Self::roots_ns) (ADR-038 H (d); slice WS-S3b).
    pub symbol_array_ns: u64,
    /// The weak pass.
    pub weakpass_ns: u64,
    /// The helpers' end and the chunks' merge.
    pub join_ns: u64,
    /// The `IdTable`'s rebuild.
    pub ids_ns: u64,
    /// The tag census.
    pub census_ns: u64,
    /// The installation, after the copy.
    pub install_ns: u64,
    /// The fewest words a copying thread copied (0 when one copied nothing).
    pub lane_words_min: u64,
    /// The most words a copying thread copied.
    pub lane_words_max: u64,
    /// The clock's last reading, for the installation's step.
    pub last: Option<std::time::Instant>,
}

/// The records of this process, in order.
static RECORDS: Mutex<Vec<GcRecord>> = Mutex::new(Vec::new());

/// Slice WS-FC5's probe (ADR-033 H.3, H.5's first effect; the administrator's decision D136,
/// question 3): the heap rule's inputs and choice at one collection (ADR-032 E.2), as
/// `Rule::after_in` read them — the clock, the cause, L, the interval that closed (A, M and the
/// pauses, a full collection's), r̂ (the mean of the last three rates), ĉ (the median the rule
/// takes), B* (r̂ × ĉL × 39, also for a requested collection, which does not use it), the floor
/// (with the region's words, G.2), the budget before and after and the threshold's bound. Written
/// after the records as `gc-rule: k=<k> …` lines; no rule decision reads it.
///
/// **Which collections have one** (slice WS-K41; Batch H's review, n3): every recorded collection
/// of a heap the rule places, in the records' order. The count-up's copies of its scratch heap are
/// left out (`Rule::after_in`'s `logged`), as the records leave them out (ADR-032 D.4), so that in
/// a heap the rule places the k-th line is the k-th record's collection (the test builds' layout
/// oracle aside, `crate::slide_oracle`, whose compactions take a rule step and leave no record);
/// before the slice their lines were among the others, with `clock=off`. A fixed heap
/// (`--heap-fixed`, `HeapConfig::fixed_words`) takes no rule step, so it has records and no line.
/// Under the nursery knob
/// (`MANYTALK_GC_NURSERY`, `crate::nursery`) a copy's `budget` is the rule's, the one its state
/// keeps, not the knob's B_Y that replaced it, which the record's `nursery_words` and
/// `threshold_after_words` give.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct RuleTrace {
    pub(crate) clock: &'static str,
    pub(crate) kind: &'static str,
    pub(crate) method: &'static str,
    pub(crate) live: usize,
    pub(crate) carved: f64,
    pub(crate) mutator: f64,
    pub(crate) pauses: f64,
    pub(crate) pause: f64,
    pub(crate) rate: f64,
    pub(crate) cost: f64,
    pub(crate) wanted: usize,
    pub(crate) floor: usize,
    pub(crate) before: usize,
    pub(crate) budget: usize,
    pub(crate) bound: usize,
}

/// The rule's traces of this process, in order (slice WS-FC5's probe).
static RULES: Mutex<Vec<RuleTrace>> = Mutex::new(Vec::new());

/// Appends one rule trace (slice WS-FC5's probe).
pub(crate) fn rule(trace: RuleTrace) {
    RULES.lock().unwrap_or_else(|e| e.into_inner()).push(trace);
}

thread_local! {
    /// The cause a requested collection this thread leads is recorded under, while a [`Label`]
    /// lives (slice WS-P8.0d).
    static LABEL: Cell<Option<&'static str>> = const { Cell::new(None) };
    /// The place of the record this thread appended last (slice WS-K92): the idle trigger's
    /// amendment finds its own collection's record, whatever another heap of the process records.
    static LAST: Cell<Option<usize>> = const { Cell::new(None) };
}

/// While it lives, every requested collection its thread leads is recorded under its cause in
/// place of `requested` (slice WS-P8.0d; ADR-031 I.1, the collections by cause): the test runner's
/// collection between two tests, `runner`, apart from a program's own `RuntimeDiagnostics
/// collectGarbage`. A collection the space's threshold forced keeps `full`.
#[must_use]
pub struct Label(Option<&'static str>);

impl Label {
    /// Labels this thread's requested collections `cause` until the answer is dropped.
    pub fn set(cause: &'static str) -> Label {
        Label(LABEL.with(|l| l.replace(Some(cause))))
    }
}

impl Drop for Label {
    fn drop(&mut self) {
        LABEL.with(|l| l.set(self.0));
    }
}

/// The cause a collection is recorded under: a requested one's label on this thread, if any.
pub(crate) fn cause(cause: &'static str) -> &'static str {
    if cause == "requested" {
        LABEL.with(Cell::get).unwrap_or(cause)
    } else {
        cause
    }
}

/// Appends one collection's record; the world is still stopped, but the pause was already read.
pub(crate) fn record(record: GcRecord) {
    let mut records = RECORDS.lock().unwrap_or_else(|e| e.into_inner());
    records.push(record);
    LAST.with(|last| last.set(Some(records.len() - 1)));
}

/// Amends the record this thread appended last — inside the idle trigger's round, its
/// collection's — with its prediction and whether a process waited for it (ADR-032 E.10; slice
/// WS-K92).
pub(crate) fn amend_idle(predicted_ns: u64, waited: bool) {
    let Some(at) = LAST.with(Cell::take) else {
        return;
    };
    if let Some(record) = RECORDS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get_mut(at)
    {
        record.idle = Some((predicted_ns, waited));
    }
}

/// Amends the record this thread appended last — inside the collection's round — with the
/// low-space level it entered or left (ADR-032 E.11.4 part 1; slice WS-LS1).
pub(crate) fn amend_low_space(mark: &'static str) {
    let Some(at) = LAST.with(Cell::get) else {
        return;
    };
    if let Some(record) = RECORDS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get_mut(at)
    {
        record.low_space = Some(mark);
    }
}

/// The place of the record this thread appended last (slice WS-PF7): a round's leader reads it
/// before its open, so that [`amend_stop`] amends only a record its round appended.
pub(crate) fn last() -> Option<usize> {
    LAST.with(Cell::get)
}

/// Amends the record this thread appended last, when its round appended it (`before` is
/// [`last`] at the round's open), with the round's whole stop and the timeout wakes so far (slice
/// WS-PF7); the idle trigger's amendment, after it, still finds it.
pub(crate) fn amend_stop(before: Option<usize>, stop: Duration, timeout_wakes: u64) {
    let Some(at) = LAST.with(Cell::get).filter(|&at| Some(at) != before) else {
        return;
    };
    if let Some(record) = RECORDS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get_mut(at)
    {
        record.stop_ns = u64::try_from(stop.as_nanos()).unwrap_or(u64::MAX);
        record.timeout_wakes = timeout_wakes;
    }
}

/// The records so far, a copy (for tests).
pub fn records() -> Vec<GcRecord> {
    RECORDS.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// One record as one line: `gc-log: n=<k> cause=<c> pause_ns=<p> used_words=<u> copied_words=<w>
/// to_top_words=<t> threshold_after_words=<a> workers=<n> weak_cleared=<x> ephemerons_cleared=<y>
/// symbols_dropped=<z> planned=<k> method=<copy|compact> stop_ns=<s> timeout_wakes=<w>` (`method`
/// since slice WS-RC2, `stop_ns` and `timeout_wakes` since slice WS-PF7), for a
/// collection whose pause switched or returned `switched=1` or `returned=1` and with pages given
/// back in it `given_back_words=<w> give_back_ns=<n>` (ADR-034 B.2, C.5), with the nursery knob
/// set (slice WS-Z1; ADR-033 D.2) `nursery_words=<b> labelled_words=<u>`, for a collection the
/// count-up's observer compared `slowdown_permille=<s> mismatch=<0|1>` (ADR-032 D.5; slice
/// WS-R1P.4), for one that entered or left a low-space level `low_space=<enter|leave|critical>`
/// (ADR-032 E.11.4 part 1; slice WS-LS1), for a probe of the
/// measuring build `count-up-knobs` `probe=<threads> probe_joined=<j> base_n=<n>
/// base_threads=<k> base_live_words=<w> base_pause_ns=<p> gain_permille=<g>
/// outcome=<kept|back|void>` and for an observed collection it passed over for an open attempt's
/// chunk `probe_passed=1` (D108; slice WS-R1P.9), and after them, for a compaction, its threads
/// and the rest of [`CompactLog`] (`threads=`, then each field as `<name>=`; slice WS-RC2), for
/// the parallel copy its threads and steps (`threads=`, then each [`ParLog`] field as `<name>=`),
/// the fields' order fixed so that a reader splits on spaces.
pub fn line(n: usize, r: &GcRecord) -> String {
    let mut line = format!(
        "gc-log: n={n} cause={} pause_ns={} used_words={} copied_words={} to_top_words={} \
         threshold_after_words={} workers={} weak_cleared={} ephemerons_cleared={} \
         symbols_dropped={}",
        r.cause,
        r.pause.as_nanos(),
        r.used_words_before,
        r.copied_words,
        r.to_top_words,
        r.threshold_after_words,
        r.workers,
        r.weak_cleared,
        r.ephemerons_cleared,
        r.symbols_dropped
    );
    line.push_str(&format!(
        " planned={} method={}",
        r.planned_threads, r.method
    ));
    // Slice WS-PF7: the whole stop, the stopped workers' wakes included, and the lost wakes.
    line.push_str(&format!(
        " stop_ns={} timeout_wakes={}",
        r.stop_ns, r.timeout_wakes
    ));
    // Slice WS-RC2 (ADR-034 B.2, C.5): the switch, the return and the pages given back.
    if r.switched {
        line.push_str(" switched=1");
    }
    if r.returned {
        line.push_str(" returned=1");
    }
    if r.given_back_words > 0 {
        line.push_str(&format!(
            " given_back_words={} give_back_ns={}",
            r.given_back_words, r.give_back_ns
        ));
    }
    // Slice WS-FC3 (ADR-033 H.9): a re-form's phases and words.
    if let Some(f) = &r.reform {
        line.push_str(&format!(
            " reform=1 reform_mark_ns={} reform_select_ns={} reform_slide_ns={} reform_fold_ns={} \
             reform_copy_ns={} reclaimed_words={} folded_words={} region_words={} \
             reform_mark_threads={}",
            f.mark_ns,
            f.select_ns,
            f.slide_ns,
            f.fold_ns,
            f.copy_ns,
            f.reclaimed_words,
            f.folded_words,
            f.region_words,
            f.mark_threads
        ));
    }
    // Slice WS-RC4 (ADR-034 C.6): the commit charge on Windows' reservation arm.
    if let Some((peak, after)) = r.charge_words {
        line.push_str(&format!(" charge_peak_words={peak} charge_words={after}"));
    }
    // Slice WS-Z1 (ADR-033 D.2): the nursery knob's budget and U, when the knob is set.
    if let Some(budget) = r.nursery_words {
        line.push_str(&format!(
            " nursery_words={budget} labelled_words={}",
            r.labelled_words
        ));
    }
    if let Some(slowdown) = r.slowdown_permille {
        line.push_str(&format!(
            " slowdown_permille={slowdown} mismatch={}",
            u8::from(r.mismatch)
        ));
    }
    // ADR-032 E.10 (slice WS-K92): the idle trigger's prediction and whether a process waited.
    if let Some((predicted, waited)) = r.idle {
        line.push_str(&format!(
            " idle_predicted_ns={predicted} idle_waited={}",
            u8::from(waited)
        ));
    }
    // ADR-032 E.11.4 part 1 (slice WS-LS1): the low-space level entered or left.
    if let Some(mark) = r.low_space {
        line.push_str(&format!(" low_space={mark}"));
    }
    #[cfg(feature = "count-up-knobs")]
    if let Some(p) = &r.probe {
        line.push_str(&format!(
            " probe={} probe_joined={} base_n={} base_threads={} base_live_words={} \
             base_pause_ns={} gain_permille={} outcome={}",
            p.threads,
            p.joined,
            p.base_collection,
            p.base_threads,
            p.base_live_words,
            p.base_nanos,
            p.gain_permille,
            p.outcome.name()
        ));
    }
    #[cfg(feature = "count-up-knobs")]
    if r.probe_passed {
        line.push_str(" probe_passed=1");
    }
    if let Some(c) = &r.compact {
        line.push_str(&format!(
            " threads={} moved_words={} dense_prefix_words={} chain={} chain_run={} shadows={} \
             shadow_words={} shadows_buffered={} shadows_in_place={} shadow_buffers={} \
             rescans={} mark_ns={} summary_ns={} slide_ns={} clear_ns={} install_ns={} \
             symbols_ns={} symbol_slots={}",
            c.threads,
            c.moved_words,
            c.dense_prefix_words,
            c.chain,
            c.chain_run,
            c.shadows,
            c.shadow_words,
            c.shadows_buffered,
            c.shadows_in_place,
            c.shadow_buffers,
            c.rescans,
            c.mark_ns,
            c.summary_ns,
            c.slide_ns,
            c.clear_ns,
            c.install_ns,
            c.symbols_ns,
            c.symbol_slots
        ));
        if let Some(uncut) = c.chain_uncut {
            line.push_str(&format!(" chain_uncut={uncut}"));
        }
        for (name, value) in WHAT_IF_NAMES.iter().zip(c.what_if.into_iter().flatten()) {
            line.push_str(&format!(" {name}={value}"));
        }
    }
    if let Some(p) = &r.par {
        line.push_str(&format!(
            " threads={} prep_ns={} roots_ns={} scan_ns={} weak_ns={} eph_ns={} symbols_ns={} \
             weakpass_ns={} join_ns={} ids_ns={} census_ns={} install_ns={} lane_words_min={} \
             lane_words_max={} symbol_slots={} symbol_array_ns={}",
            p.threads,
            p.prep_ns,
            p.roots_ns,
            p.scan_ns,
            p.weak_ns,
            p.eph_ns,
            p.symbols_ns,
            p.weakpass_ns,
            p.join_ns,
            p.ids_ns,
            p.census_ns,
            p.install_ns,
            p.lane_words_min,
            p.lane_words_max,
            p.symbol_slots,
            p.symbol_array_ns
        ));
    }
    line
}

/// Writes the records as the command returns, as `barrier-stats` and `level0-stats` report:
/// `MANYTALK_GC_LOG=1` (or `stderr`) to standard error, any other value names a file the lines are
/// appended to, nothing when unset. `label` is the command line, after a first line
/// `gc-log: command <label>`.
pub fn report_from_env(label: &str) {
    let Some(target) = std::env::var_os("MANYTALK_GC_LOG") else {
        return;
    };
    let records = RECORDS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .split_off(0);
    let mut text = format!("gc-log: command {label}\n");
    for (n, r) in records.iter().enumerate() {
        text.push_str(&line(n, r));
        text.push('\n');
    }
    // Slice WS-FC5's probe: the rule's traces after the records.
    let rules = RULES.lock().unwrap_or_else(|e| e.into_inner()).split_off(0);
    for (k, t) in rules.iter().enumerate() {
        text.push_str(&format!(
            "gc-rule: k={k} clock={} kind={} method={} live={} carved={:.0} mutator={:e} \
             pauses={:e} pause={:e} rate={:e} cost={:e} wanted={} floor={} before={} budget={} \
             bound={}\n",
            t.clock,
            t.kind,
            t.method,
            t.live,
            t.carved,
            t.mutator,
            t.pauses,
            t.pause,
            t.rate,
            t.cost,
            t.wanted,
            t.floor,
            t.before,
            t.budget,
            t.bound
        ));
    }
    let target = target.to_string_lossy();
    if target == "1" || target == "stderr" {
        eprint!("{text}");
    } else if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(target.as_ref())
    {
        let _ = file.write_all(text.as_bytes());
    } else {
        eprintln!("gc-log: cannot append to {target}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{AllocRequest, ClassRecord, Heap, HeapConfig, RootSet};
    use mt_core::{Branch, Format, Oop};

    /// A collection of a small heap, with garbage and one survivor, is recorded with the words that
    /// survive it and the threshold (ADR-031 I.1).
    #[test]
    fn one_record_per_collection_with_copied_and_threshold() {
        let before = records().len();
        let mut heap = Heap::new(HeapConfig {
            initial_words: 64 * 1024,
            max_words: 1024 * 1024,
            ..HeapConfig::default()
        });
        let class = heap
            .classes_mut()
            .define(ClassRecord {
                name_symbol: Oop::NULL,
                class_object: Oop::NULL,
                format: Format::Bytes,
                branch: Branch::Identity,
                instance_size: 0,
                superclass: None,
                descriptor: None,
            })
            .unwrap();
        let mut roots = RootSet::new();
        let worker = heap.worker();
        for _ in 0..4 {
            heap.alloc(worker, &mut roots, AllocRequest::bytes(class, 1024))
                .unwrap();
        }
        let live = heap
            .alloc(worker, &mut roots, AllocRequest::bytes(class, 8))
            .unwrap();
        roots.push(live);
        heap.collect(&mut [&mut roots]);
        // The log is global to the process; other tests may be collecting beside this one. Since
        // slice WS-R1P.3 the threshold after it is the live words and the budget above them, the
        // initial 64 Ki words a requested collection keeps (ADR-032 E.4).
        let new: Vec<GcRecord> = records()
            .split_off(before)
            .into_iter()
            .filter(|r| {
                r.cause == "requested"
                    && r.threshold_after_words as u64 == 64 * 1024 + r.copied_words
            })
            .collect();
        assert!(
            !new.is_empty(),
            "the requested collection's record: {new:?}"
        );
        // The copied words fit the words carved before it; the to-space's top may exceed both by a
        // copy chunk's tail.
        assert!(new[0].copied_words > 0);
        assert!(new[0].copied_words <= new[0].used_words_before as u64);
        assert!(new[0].copied_words <= new[0].to_top_words as u64);
        assert!(line(0, &new[0]).starts_with("gc-log: n=0 cause=requested pause_ns="));
        // Slice WS-P8.0d: under a label the same requested collection is the runner's, and the
        // label ends with its guard.
        let before = records().len();
        {
            let _label = Label::set("runner");
            assert_eq!((cause("requested"), cause("full")), ("runner", "full"));
            heap.collect(&mut [&mut roots]);
        }
        assert_eq!(cause("requested"), "requested");
        assert!(
            records()
                .split_off(before)
                .iter()
                .any(|r| r.cause == "runner"),
            "the runner's record"
        );
        // Slice WS-FC5's probe: the rule's trace of a requested collection of a heap without a
        // clock — the initial 64 Ki words kept above the floor, no rate, no cost, no B*.
        let traces = RULES.lock().unwrap_or_else(|e| e.into_inner()).clone();
        assert!(
            traces.iter().any(|t| t.clock == "off"
                && t.kind == "requested"
                && t.budget == 64 * 1024
                && t.floor <= t.budget
                && t.rate < 0.0
                && t.cost < 0.0
                && t.wanted == 0),
            "the rule's trace: {traces:?}"
        );
    }

    /// Slice WS-K41 (Batch H's review, n3; ADR-032 D.4): the count-up's copies of its scratch
    /// heap take a rule step and leave neither a record nor a rule trace, so that a heap the rule
    /// places has as many `gc-rule:` lines as `gc-log:` records — before the slice each of its
    /// copies left a `clock=off` trace.
    #[test]
    fn the_count_ups_copies_leave_no_rule_trace() {
        let mut heap = Heap::new(HeapConfig {
            initial_words: 64 * 1024,
            max_words: 1024 * 1024,
            ..HeapConfig::default()
        });
        let class = heap
            .classes_mut()
            .define(ClassRecord {
                name_symbol: Oop::NULL,
                class_object: Oop::NULL,
                format: Format::Bytes,
                branch: Branch::Identity,
                instance_size: 0,
                superclass: None,
                descriptor: None,
            })
            .unwrap();
        let mut roots = RootSet::new();
        let worker = heap.worker();
        // One survivor of a size no other test keeps alone: the lists are the process's, other
        // tests collecting beside this one, and its live words name this heap's collections.
        let survivor = heap
            .alloc(worker, &mut roots, AllocRequest::bytes(class, 8 * 4_793))
            .unwrap();
        roots.push(survivor);
        // Two of the count-up's copies (`Cause::CountUp`), then a program's requested collection.
        heap.collect_at(&mut roots, 1);
        heap.collect_at(&mut roots, 1);
        heap.collect(&mut [&mut roots]);
        let live = heap.stats().last_live_words;
        assert!(live > 4_793, "the survivor's words: {live}");
        let traces = RULES
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
            .filter(|t| t.live as u64 == live && t.clock == "off")
            .count();
        let logged = records().iter().filter(|r| r.copied_words == live).count();
        assert_eq!(
            (traces, logged),
            (1, 1),
            "the requested collection's trace and record alone"
        );
    }

    /// ADR-034 B.4 (slice WS-RC2): a copy's record says `method=copy`; a compaction's says
    /// `method=compact` with its threads, the words moved, the dense prefix, the longest chain of
    /// waits, the rescans and its phases' times, which sum to no more than its pause; a requested
    /// compaction's names the pages it gave back.
    #[test]
    fn a_compaction_is_recorded_with_its_method_moves_chain_and_phases() {
        let mut heap = Heap::new(HeapConfig {
            initial_words: 64 * 1024,
            max_words: 1024 * 1024,
            compaction: crate::Compaction::Always,
            ..HeapConfig::default()
        });
        let class = heap
            .classes_mut()
            .define(ClassRecord {
                name_symbol: Oop::NULL,
                class_object: Oop::NULL,
                format: Format::Pointers,
                branch: Branch::Identity,
                instance_size: 0,
                superclass: None,
                descriptor: None,
            })
            .unwrap();
        let mut roots = RootSet::new();
        let worker = heap.worker();
        for i in 0..4000 {
            let o = heap
                .alloc(worker, &mut roots, AllocRequest::pointers(class, 20))
                .unwrap();
            if i % 3 == 0 {
                roots.push(o);
            }
        }
        let before = records().len();
        heap.collect(&mut [&mut roots]);
        heap.collect_compacting(&mut [&mut roots]);
        // The log is global to the process: this heap's compactions are those whose live words
        // are this heap's.
        let live = (4000usize.div_ceil(3) * 22) as u64;
        let mine: Vec<GcRecord> = records()
            .split_off(before)
            .into_iter()
            .filter(|r| r.method == "compact" && r.copied_words == live)
            .collect();
        assert!(mine.len() >= 2, "{mine:?}");
        for r in &mine {
            let c = r.compact.expect("a compaction's fields");
            assert!(c.threads >= 1);
            assert!(c.moved_words <= r.copied_words);
            assert!(c.dense_prefix_words <= r.copied_words);
            assert!(c.chain >= 1);
            // D132 (slice WS-RC6): the shadows' cut never lengthens the chain, and a compaction of
            // at most the cap's regions (this heap's) needs no buffer: its chains cannot pass it.
            assert!(
                c.chain <= c.chain_uncut.expect("the test builds read it"),
                "{c:?}"
            );
            assert!(c.what_if.is_some(), "{c:?}");
            assert_eq!(c.shadow_buffers, 0, "{c:?}");
            assert_eq!(
                c.shadows + c.shadows_buffered + c.shadows_in_place,
                0,
                "{c:?}"
            );
            let phases = c.mark_ns + c.summary_ns + c.slide_ns + c.clear_ns + c.install_ns;
            assert!(
                phases <= r.pause.as_nanos() as u64 + 1,
                "{c:?} against {:?}",
                r.pause
            );
            let text = line(0, r);
            for field in [
                " method=compact",
                " moved_words=",
                " dense_prefix_words=",
                " chain=",
                " chain_uncut=",
                " chain_run=",
                " shadows=",
                " shadow_words=",
                " shadows_buffered=",
                " shadows_in_place=",
                " shadow_buffers=",
                " rescans=",
                " mark_ns=",
                " summary_ns=",
                " slide_ns=",
                " clear_ns=",
                " install_ns=",
                " symbols_ns=",
                " symbol_slots=0",
            ] {
                assert!(text.contains(field), "{field}: {text}");
            }
            assert!(c.symbols_ns <= c.mark_ns, "a part of the mark: {c:?}");
        }
        assert!(
            mine[0].compact.is_some_and(|c| c.moved_words > 0),
            "the first compaction moved words"
        );
        for r in &mine {
            assert_eq!(
                line(0, r).contains(" given_back_words="),
                r.given_back_words > 0
            );
        }
        let mut copy = Heap::new(HeapConfig::default());
        let mut empty = RootSet::new();
        let before = records().len();
        copy.collect(&mut [&mut empty]);
        let copies = records().split_off(before);
        assert!(
            copies
                .iter()
                .any(|r| r.method == "copy" && r.compact.is_none())
        );
        assert!(line(0, &copies[0]).contains(" method="));
    }
}
