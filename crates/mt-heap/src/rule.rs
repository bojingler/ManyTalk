//! **The heap rule** (ADR-032 E; slice WS-R1P.3; the owner's decisions D92 and D94, question 7 to
//! 9): where the next collection falls, as a budget of words above the copy's top, read from each
//! collection's own readings and none counted on the allocation path (E.1).
//!
//! - *The inputs* (E.1): L, the live words the copy copied, exactly; A, the words carved since the
//!   last collection (the from-space's top at this one's start less the last copy's top); P, the
//!   pause; M, the mutators' time since the last collection's end; the cause, `full` or
//!   `requested`.
//! - *The rule* (E.2): from full collections the allocation rate r̂ = A ÷ M over the interval since
//!   the last full collection — a requested collection inside it does not cut it —, the mean of
//!   the last three intervals; from every collection the pause per live word ĉ = P ÷ L, the median
//!   of the last three (of the collections so far before three exist). The budget that meets the
//!   target share s* = 2.5 % of the time in pauses, B* = r̂ × ĉL × (1 − s*) ÷ s*; then
//!   B = max(B*, floor), the floor max(L, initial − L) — a threshold of at least twice the live
//!   words and at least the initial threshold —, and last B = min(B, bound − L): the ceiling's
//!   bound wins where the floor passes it.
//! - *Shrinking* (E.3): a larger budget is taken at once; a smaller one only after four full
//!   intervals in a row read below 1 % in pauses with no growth among them, and then by at most
//!   half per collection, never below the floor.
//! - *Requested collections* (E.4) are kept out of the rate: their pauses count in ĉ and in the
//!   interval's share, their intervals do not cut r̂, and they change B only through L (the floor
//!   and the bound).
//! - *ĉ per method* (ADR-034 C.2; slice WS-RC2): a copy's and a compaction's pauses are read
//!   apart, each the median of the last three collections of its method (of those so far before
//!   three exist), and the rule takes the one of the method the heap is in (`Method`: the method
//!   of the threshold's bound, the copying bound or C′); with no reading of that method yet, the
//!   other's (a choice of the slice, said in ADR-034's notes). Under counts κ is both's (A.8).
//! - *The clock* ([`RuleClock`]): the wall clock under the parallel executor (E.2); under the
//!   reference executor counts for time (E.7), M the interpreter steps the executor added at each
//!   quantum's end and P = κL, κ = [`KAPPA`] steps per copied word, so that collections fall
//!   where the program and the seed put them, at any copy-thread count; `Off`, the floor and the
//!   bound alone, for heaps no executor runs (the library's default: a `cargo test` heap's
//!   collections stay where its allocations put them).
//!
//! The numbers are the record's judgements, each the owner's to change (question 7).

/// The share of time in pauses the rule aims at (E.2): half of D92's 5 %, a margin for lag and
/// estimate.
pub const TARGET_SHARE: f64 = 0.025;

/// The share below which a full interval counts as quiet (E.3).
pub const QUIET_SHARE: f64 = 0.01;

/// The quiet full intervals in a row, with no growth among them, after which a smaller budget is
/// taken (E.3).
pub const QUIET_INTERVALS: u32 = 4;

/// κ, the reference executor's pause per copied word in interpreter steps (E.7): 0.11, a
/// constant of the build from two readings of the release machine — about 2.5 ns per word copied
/// at one thread (0.33 ms per MB) and about 23 ns a plain step (WS-P7.4's samples).
pub const KAPPA: f64 = 0.11;

/// Slice WS-FC5's probe (measuring build `gc-log`): whether `MANYTALK_FC5_BSTAR=region` asks B*'s
/// pause term to count the frozen region's words (read once for the process).
#[cfg(all(feature = "gc-log", not(windows)))]
fn fc5_bstar_region() -> bool {
    static REGION: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *REGION.get_or_init(|| std::env::var_os("MANYTALK_FC5_BSTAR").is_some_and(|v| v == "region"))
}

/// How the rule reads time (ADR-032 E.2, E.7; `HeapConfig::clock`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RuleClock {
    /// No time at all: the floor and the bound alone, and no shrinking (no share is read). The
    /// library's default: the heaps of `cargo test`, the image builder's, every heap no executor
    /// runs.
    #[default]
    Off,
    /// The wall clock (E.2): M the mutators' time between collections, P the pause. The session's
    /// under the parallel executor.
    Wall,
    /// Counts for time (E.7): M the interpreter steps the executor added at each quantum's end
    /// (`SharedHeap::add_steps`), P = κL. The session's under the reference executor, whose
    /// collection points then depend on the program and the seed alone.
    Steps,
}

/// How a collection ran, or which method the heap is in (ADR-034 B.1, C.2): its pause per live
/// word ĉ is read per method.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Method {
    /// The copy into the idle semispace (ADR-032).
    #[default]
    Copy,
    /// The sliding compaction in place (ADR-034 A).
    Compact,
}

impl Method {
    /// The method's place in the rule's tables.
    fn at(self) -> usize {
        match self {
            Method::Copy => 0,
            Method::Compact => 1,
        }
    }

    /// The method's word (`gc-log`'s `method=`).
    #[cfg(any(test, feature = "gc-log"))]
    pub(crate) fn name(self) -> &'static str {
        match self {
            Method::Copy => "copy",
            Method::Compact => "compact",
        }
    }
}

/// Why a collection ran, as the rule reads it (E.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    /// A full space: its interval reads the allocation rate.
    Full,
    /// Requested (`RuntimeDiagnostics collectGarbage`, the test runner's, the actor table's, GC
    /// stress, an image's save): kept out of the rate (E.4).
    Requested,
}

/// One collection's readings (E.1), in the clock's units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Reading {
    /// Full or requested.
    pub(crate) kind: Kind,
    /// The collection's method, whose ĉ its pause adds to (ADR-034 C.2).
    pub(crate) method: Method,
    /// L: the live words the copy copied.
    pub(crate) live: usize,
    /// A: the words carved since the last collection.
    pub(crate) carved: usize,
    /// P: the pause, in seconds under the wall clock (the rule computes κL itself under counts).
    pub(crate) pause: f64,
    /// M: the mutators' time since the last collection's end — seconds, or steps under counts.
    pub(crate) mutator: f64,
}

/// What a collection's rule decided (E.2, E.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Decision {
    /// B: the budget placed above the copy's top.
    pub(crate) budget: usize,
    /// A larger budget than the last one was taken.
    pub(crate) grew: bool,
    /// A smaller budget than the last one was taken after the quiet intervals (E.3).
    pub(crate) shrank: bool,
}

/// The last three readings of one kind, oldest first overwritten.
#[derive(Clone, Copy, Debug, Default)]
struct Last3 {
    values: [f64; 3],
    len: usize,
    next: usize,
}

impl Last3 {
    fn push(&mut self, value: f64) {
        self.values[self.next] = value;
        self.next = (self.next + 1) % 3;
        self.len = (self.len + 1).min(3);
    }

    fn mean(&self) -> Option<f64> {
        (self.len > 0).then(|| self.values[..self.len].iter().sum::<f64>() / self.len as f64)
    }

    fn median(&self) -> Option<f64> {
        let mut v = self.values;
        let v = &mut v[..self.len];
        v.sort_by(f64::total_cmp);
        match v.len() {
            0 => None,
            1 => Some(v[0]),
            2 => Some((v[0] + v[1]) / 2.0),
            _ => Some(v[1]),
        }
    }
}

/// The rule's state between collections (E.2, E.3): the last readings, the open interval since
/// the last full collection, the budget in force and the quiet intervals counted.
#[derive(Clone, Debug)]
pub(crate) struct Rule {
    clock: RuleClock,
    /// The initial threshold, the floor's second term (E.2, E.5).
    initial: usize,
    /// r̂ of the last three full intervals, words per second or per step.
    rates: Last3,
    /// ĉ of the last three collections of each method, seconds per live word (the wall clock's
    /// alone; ADR-034 C.2: a copy's at [`Method::Copy`], a compaction's at [`Method::Compact`]).
    costs: [Last3; 2],
    /// The open interval since the last full collection: words carved, mutator time, pauses.
    carved: f64,
    mutator: f64,
    pauses: f64,
    /// B in force.
    budget: usize,
    /// Full intervals in a row read below [`QUIET_SHARE`] with no growth among them.
    quiet: u32,
    /// The words the floor counts beyond the live ones (ADR-033 stage C, G.2): the frozen
    /// region's, set at the load that formed it; 0 otherwise.
    #[cfg(not(windows))]
    pub(crate) floor_extra: usize,
}

impl Rule {
    /// The rule of a heap whose threshold after its load or creation is `capacity` with `live`
    /// words live (E.5: max(initial, 2 × the image) after a load), its initial threshold
    /// `initial`.
    pub(crate) fn new(clock: RuleClock, initial: usize, capacity: usize, live: usize) -> Rule {
        Rule {
            clock,
            initial,
            rates: Last3::default(),
            costs: [Last3::default(); 2],
            carved: 0.0,
            mutator: 0.0,
            pauses: 0.0,
            budget: capacity.saturating_sub(live),
            quiet: 0,
            #[cfg(not(windows))]
            floor_extra: 0,
        }
    }

    /// The clock the rule reads.
    #[cfg(test)]
    #[allow(dead_code)]
    pub(crate) fn clock(&self) -> RuleClock {
        self.clock
    }

    /// The budget in force.
    #[cfg(test)]
    pub(crate) fn budget(&self) -> usize {
        self.budget
    }

    /// The floor for `live` words (E.2): max(L, initial − L).
    pub(crate) fn floor(&self, live: usize) -> usize {
        // ADR-033 stage C (G.2): the frozen region's words counted with the live ones, so that
        // collections fall where the base's do; none under `MANYTALK_FROZEN_FLOOR=own`.
        #[cfg(not(windows))]
        let live = live.saturating_add(self.floor_extra);
        live.max(self.initial.saturating_sub(live))
    }

    /// The pause per live word ĉ the rule reads for a heap in `method` (ADR-034 C.2): κ under
    /// counts, both methods' (A.8); under the wall clock the median of the last three readings of
    /// that method, or of the other's while it has none; none without a clock or before a reading.
    fn cost(&self, method: Method) -> Option<f64> {
        match self.clock {
            RuleClock::Off => None,
            RuleClock::Wall => self.costs[method.at()]
                .median()
                .or_else(|| self.costs[1 - method.at()].median()),
            RuleClock::Steps => Some(KAPPA),
        }
    }

    /// B* for `live` words (E.2) in a heap in `method`: r̂ × ĉL × (1 − s*) ÷ s*, 0 without a rate
    /// or a cost.
    fn wanted(&self, live: usize, method: Method) -> usize {
        // Slice WS-FC5's probe (measuring build `gc-log`; ADR-033 H.5's first effect): under
        // `MANYTALK_FC5_BSTAR=region` B*'s pause term counts the frozen region's words with the
        // live ones, as the floor does (G.2) — the option the look reads, not a decision.
        #[cfg(all(feature = "gc-log", not(windows)))]
        let live = if fc5_bstar_region() {
            live.saturating_add(self.floor_extra)
        } else {
            live
        };
        match (self.rates.mean(), self.cost(method)) {
            (Some(rate), Some(cost)) => {
                // Saturating: a float past `usize::MAX` (or NaN, never produced) converts to
                // the bound (or 0); the bound caps it below anyway.
                (rate * cost * live as f64 * (1.0 - TARGET_SHARE) / TARGET_SHARE) as usize
            }
            _ => 0,
        }
    }

    /// [`after_in`](Self::after_in) for a heap in the method its collection ran (the tests).
    #[cfg(test)]
    pub(crate) fn after(&mut self, reading: Reading, bound: usize) -> Decision {
        self.after_in(reading, bound, reading.method)
    }

    /// The budget after a collection that read `reading`, at most `bound` less the live words
    /// (E.2 to E.4; `bound` the threshold's bound: half the ceiling, E.8, or since ADR-034 B.1
    /// the copying bound or C′), for a heap in `method` (ADR-034 C.2: whose ĉ B* reads).
    pub(crate) fn after_in(&mut self, reading: Reading, bound: usize, method: Method) -> Decision {
        let live = reading.live;
        let floor = self.floor(live);
        // E.7: under counts the pause is κL, a count of steps.
        let pause = match self.clock {
            RuleClock::Steps => KAPPA * live as f64,
            RuleClock::Off | RuleClock::Wall => reading.pause,
        };
        // E.2, E.4: every collection's ĉ, a requested one's too (the wall clock's alone).
        if self.clock == RuleClock::Wall && live > 0 {
            self.costs[reading.method.at()].push(reading.pause / live as f64);
        }
        self.carved += reading.carved as f64;
        self.mutator += reading.mutator;
        self.pauses += pause;
        // Slice WS-FC5's probe (measuring build `gc-log`): the interval as it stands here.
        #[cfg(feature = "gc-log")]
        let (traced, before) = ((self.carved, self.mutator, self.pauses), self.budget);
        let (budget, grew, shrank) = match reading.kind {
            // E.4: B only through L — raised to the floor, capped by the bound below.
            Kind::Requested => (self.budget.max(floor), false, false),
            Kind::Full => {
                // E.2: the interval since the last full collection closes here.
                let (carved, mutator, pauses) = (self.carved, self.mutator, self.pauses);
                self.carved = 0.0;
                self.mutator = 0.0;
                self.pauses = 0.0;
                let quiet = if self.clock != RuleClock::Off && mutator > 0.0 {
                    self.rates.push(carved / mutator);
                    pauses / (pauses + mutator) < QUIET_SHARE
                } else {
                    false
                };
                let target = self.wanted(live, method).max(floor);
                if target >= self.budget {
                    let grew = target > self.budget;
                    // E.3: quiet intervals in a row, no growth among them.
                    self.quiet = if quiet && !grew { self.quiet + 1 } else { 0 };
                    (target, grew, false)
                } else {
                    self.quiet = if quiet { self.quiet + 1 } else { 0 };
                    if self.quiet >= QUIET_INTERVALS {
                        // At most half per collection, never below the floor (target ≥ floor).
                        let halved = self.budget / 2;
                        (target.max(halved), false, true)
                    } else {
                        (self.budget, false, false)
                    }
                }
            }
        };
        let budget = budget.min(bound.saturating_sub(live));
        self.budget = budget;
        // Slice WS-FC5's probe (ADR-033 H.5's first effect): the rule's inputs and choice, read
        // after the decision, so that the rates include a full collection's closed interval.
        #[cfg(feature = "gc-log")]
        crate::gc_log::rule(crate::gc_log::RuleTrace {
            clock: match self.clock {
                RuleClock::Off => "off",
                RuleClock::Wall => "wall",
                RuleClock::Steps => "steps",
            },
            kind: match reading.kind {
                Kind::Full => "full",
                Kind::Requested => "requested",
            },
            method: method.name(),
            live,
            carved: traced.0,
            mutator: traced.1,
            pauses: traced.2,
            pause,
            rate: self.rates.mean().unwrap_or(-1.0),
            cost: self.cost(method).unwrap_or(-1.0),
            wanted: self.wanted(live, method),
            floor,
            before,
            budget,
            bound,
        });
        Decision {
            budget,
            grew,
            shrank,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MIB: usize = (1 << 20) / 8;

    fn full(live: usize, carved: usize, pause: f64, mutator: f64) -> Reading {
        Reading {
            kind: Kind::Full,
            method: Method::Copy,
            live,
            carved,
            pause,
            mutator,
        }
    }

    fn requested(live: usize, pause: f64, mutator: f64) -> Reading {
        Reading {
            kind: Kind::Requested,
            method: Method::Copy,
            live,
            carved: 0,
            pause,
            mutator,
        }
    }

    /// E.2, E.5: after the load the budget is today's threshold less the image; a program that
    /// allocates fast against its pause grows the budget to B* at the first full collection, at
    /// once, and B* is r̂ × ĉL × 39.
    #[test]
    fn growth_is_taken_at_once_at_the_wanted_budget() {
        let initial = 1 << 20;
        let live = 2 * MIB;
        let mut rule = Rule::new(RuleClock::Wall, initial, (25 * MIB).max(2 * live), live);
        assert_eq!(rule.budget(), 25 * MIB - live);
        // 100 M words a second, 1 ms of pause for 2 MiB live: ĉ = 1e-3 / 262 144.
        let pause = 1e-3;
        let mutator = 0.2;
        let carved = 20_000_000;
        let d = rule.after(full(live, carved, pause, mutator), usize::MAX);
        let rate = carved as f64 / mutator;
        let cost = pause / live as f64;
        let wanted = (rate * cost * live as f64 * 39.0) as usize;
        assert!(d.grew && !d.shrank);
        assert!(
            d.budget.abs_diff(wanted) <= 1,
            "{} against {wanted}",
            d.budget
        );
        assert!(d.budget > rule.floor(live));
    }

    /// E.2: the floor, max(L, initial − L): a slow allocator keeps a threshold of twice its live
    /// words, and a small heap at least the initial threshold.
    #[test]
    fn the_floor_is_twice_the_live_words_and_the_initial_threshold() {
        let initial = 1 << 20;
        let mut rule = Rule::new(RuleClock::Wall, initial, initial, 0);
        // A slow program: 1 M words a second, a pause of 1 ms per 2 MiB live: B* far below L.
        let live = 40 * MIB;
        let d = rule.after(full(live, 1_000_000, 1e-3, 1.0), usize::MAX);
        assert_eq!(d.budget, live, "the floor: the live words");
        let small = 1000;
        let mut rule = Rule::new(RuleClock::Wall, initial, initial, small);
        let d = rule.after(full(small, 1_000_000, 1e-6, 1.0), usize::MAX);
        assert_eq!(
            d.budget,
            initial - small,
            "the floor: the initial threshold"
        );
        // Under no clock the floor alone.
        let mut off = Rule::new(RuleClock::Off, initial, initial, 0);
        assert_eq!(
            off.after(full(live, 1 << 30, 1.0, 1e-9), usize::MAX).budget,
            live
        );
    }

    /// E.2, E.8: the bound wins where the floor or B* passes it: B = min(B, bound − L), and at
    /// the bound nothing is left.
    #[test]
    fn the_bound_caps_the_budget() {
        let initial = 1 << 20;
        let live = 40 * MIB;
        let mut rule = Rule::new(RuleClock::Wall, initial, initial, 0);
        let bound = 60 * MIB;
        assert_eq!(
            rule.after(full(live, 1_000_000, 1e-3, 1.0), bound).budget,
            20 * MIB
        );
        assert_eq!(rule.after(full(bound, 0, 1e-3, 1.0), bound).budget, 0);
        assert_eq!(rule.after(full(bound + 1, 0, 1e-3, 1.0), bound).budget, 0);
    }

    /// E.3: a smaller budget only after four full intervals in a row read below 1 %, then by at
    /// most half per collection, never below the floor; a growth among them starts the count
    /// again, and an interval at 1 % or more too.
    #[test]
    fn shrinking_waits_for_four_quiet_intervals_and_halves_at_most() {
        let initial = 1 << 20;
        let mut rule = Rule::new(RuleClock::Wall, initial, initial, 0);
        let live = 4 * MIB;
        // A burst: 1 G words a second against a 1 ms pause — a large budget.
        let burst = rule.after(full(live, 1_000_000_000, 1e-3, 1.0), usize::MAX);
        assert!(burst.grew);
        let big = burst.budget;
        // Then quiet: 1 k words a second, 1 µs pauses over a second (0.0001 %). The mean of the
        // last three rates still holds the burst for two collections; the budget is kept.
        let quiet = |rule: &mut Rule| rule.after(full(live, 1000, 1e-6, 1.0), usize::MAX);
        let mut budgets = Vec::new();
        for _ in 0..3 {
            let d = quiet(&mut rule);
            assert!(!d.shrank && !d.grew);
            budgets.push(d.budget);
        }
        assert_eq!(budgets, [big, big, big], "kept for three quiet intervals");
        let d = quiet(&mut rule);
        assert!(d.shrank, "the fourth quiet interval shrinks");
        assert_eq!(d.budget, big / 2, "by at most half");
        let d = quiet(&mut rule);
        assert!(d.shrank);
        assert_eq!(d.budget, big / 4);
        let mut last = d.budget;
        for _ in 0..40 {
            last = quiet(&mut rule).budget;
        }
        assert_eq!(last, rule.floor(live), "never below the floor");
        // An interval at 1 % or more starts the count again.
        let mut rule = Rule::new(RuleClock::Wall, initial, initial, 0);
        let big = rule
            .after(full(live, 1_000_000_000, 1e-3, 1.0), usize::MAX)
            .budget;
        for _ in 0..3 {
            quiet(&mut rule);
        }
        // A busy interval: a pause of 20 ms in 100 ms (17 %), and a low rate.
        let d = rule.after(full(live, 1000, 0.02, 0.1), usize::MAX);
        assert!(!d.shrank && !d.grew);
        for _ in 0..3 {
            assert_eq!(
                quiet(&mut rule).budget,
                big,
                "counted again from the busy one"
            );
        }
        assert!(quiet(&mut rule).shrank);
        // Without a clock nothing shrinks.
        let mut off = Rule::new(RuleClock::Off, initial, initial, 0);
        let budget = off.after(full(live, 0, 0.0, 0.0), usize::MAX).budget;
        for _ in 0..10 {
            assert_eq!(
                off.after(full(live / 4, 0, 0.0, 0.0), usize::MAX).budget,
                budget
            );
        }
    }

    /// E.4: requested collections are kept out of the rate — `collectGarbage` in a loop cannot
    /// grow the budget — and their intervals do not cut a full one: a full collection after
    /// several requested ones reads the rate over the whole interval since the last full one.
    #[test]
    fn requested_collections_are_kept_out_of_the_rate() {
        let initial = 1 << 20;
        let live = 4 * MIB;
        let mut rule = Rule::new(RuleClock::Wall, initial, initial, 0);
        let first = rule
            .after(full(live, 1_000_000, 1e-3, 1.0), usize::MAX)
            .budget;
        for _ in 0..128 {
            // S's 128 requested collections, each after a microsecond of mutator time.
            let d = rule.after(requested(live, 1e-3, 1e-6), usize::MAX);
            assert_eq!(d.budget, first, "no growth by a requested collection");
        }
        // A requested collection changes B through L alone: the floor rises with it.
        let d = rule.after(requested(3 * first, 1e-3, 1e-6), usize::MAX);
        assert_eq!(d.budget, 3 * first);
        // The interval since the last full collection spans the requested ones: 128 µs and a
        // little of mutator time, 1 M words carved over it, plus 999 999 in the last part.
        let mut split = Rule::new(RuleClock::Wall, initial, initial, 0);
        let mut whole = Rule::new(RuleClock::Wall, initial, initial, 0);
        split.after(full(live, 1_000_000, 1e-3, 1.0), usize::MAX);
        whole.after(full(live, 1_000_000, 1e-3, 1.0), usize::MAX);
        split.after(
            Reading {
                kind: Kind::Requested,
                method: Method::Copy,
                live,
                carved: 500_000_000,
                pause: 1e-3,
                mutator: 0.5,
            },
            usize::MAX,
        );
        let a = split.after(full(live, 500_000_000, 1e-3, 0.5), usize::MAX);
        let b = whole.after(full(live, 1_000_000_000, 1e-3, 1.0), usize::MAX);
        assert_eq!(a.budget.abs_diff(b.budget) * 1000 / b.budget.max(1), 0);
        assert!(a.grew && b.grew);
    }

    /// E.5: the first full collection gives r̂ and ĉ — before three readings, the median of those
    /// so far; one slow first collection (to-space pages no copy had touched) is outvoted once two
    /// later ones exist.
    #[test]
    fn the_first_collections_read_the_median_so_far() {
        let initial = 1 << 20;
        let live = 4 * MIB;
        let mut rule = Rule::new(RuleClock::Wall, initial, initial, 0);
        // A first copy into untouched pages: 4 ms where the steady state reads 1 ms.
        let a = rule.after(full(live, 100_000_000, 4e-3, 1.0), usize::MAX);
        let b = rule.after(full(live, 100_000_000, 1e-3, 1.0), usize::MAX);
        let c = rule.after(full(live, 100_000_000, 1e-3, 1.0), usize::MAX);
        assert!(a.budget > 0 && a.grew);
        // The second reads the median of two (2.5 ms), the third that of three (1 ms); the
        // budget is kept while no quiet interval allows a smaller one.
        assert_eq!(b.budget, a.budget, "kept: the median of two still above");
        assert_eq!(c.budget, a.budget, "kept by the hysteresis");
        let mut fresh = Rule::new(RuleClock::Wall, initial, initial, 0);
        for _ in 0..3 {
            fresh.after(full(live, 100_000_000, 1e-3, 1.0), usize::MAX);
        }
        assert!(fresh.budget() < a.budget, "the steady state wants less");
        let wanted = 100_000_000.0 * 1e-3 * 39.0;
        assert!(fresh.budget().abs_diff(wanted as usize) <= 1);
    }

    /// E.7: under counts the rule reads steps and κ: the same readings give the same budget
    /// whatever the pause was, and B* = r̂ × κ × L × 39.
    #[test]
    fn counts_read_steps_and_kappa() {
        let initial = 1 << 20;
        let live = 143_335_098;
        // Rung 10: 148 words in 71 steps an iteration (2.08 words a step).
        let steps = 71.0 * 1_000_000.0;
        let carved = 148 * 1_000_000;
        let mut a = Rule::new(RuleClock::Steps, initial, initial, 0);
        let mut b = Rule::new(RuleClock::Steps, initial, initial, 0);
        let x = a.after(full(live, carved, 0.001, steps), usize::MAX);
        let y = b.after(full(live, carved, 9.0, steps), usize::MAX);
        assert_eq!(x, y, "the pause is not read under counts");
        let wanted = carved as f64 / steps * KAPPA * live as f64 * 39.0;
        assert!(x.budget.abs_diff(wanted as usize) <= 1);
        // E.6's table: about 8.9 L at the reference executor.
        let ratio = x.budget as f64 / live as f64;
        assert!((8.8..9.0).contains(&ratio), "{ratio}");
        // No steps (allocation outside the executor) reads no rate: the floor.
        let mut c = Rule::new(RuleClock::Steps, initial, initial, 0);
        assert_eq!(
            c.after(full(live, carved, 0.0, 0.0), usize::MAX).budget,
            live
        );
    }
}
