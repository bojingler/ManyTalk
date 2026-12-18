//! Low space, the almost-out-of-memory signal (ADR-032 E.11; the administrator's decision D200;
//! slice WS-LS1): two levels the heap reads at the end of every global collection, inside its
//! leader's round, from words alone — never on the allocation path.
//!
//! - **Low** (E.11.2): entered at a collection of any cause that leaves the live words L at 3/4 of
//!   the bound or more ([`LOW_ENTER`]), left at one that leaves them at 0.6 or less
//!   ([`LOW_LEAVE`]); the gap is the hysteresis, so a heap that hovers about 3/4 is one episode.
//! - **Critical** (E.11.3): while low, after [`CRITICAL_ROW`] allocation-driven collections in a
//!   row each leaving less than [`CRITICAL_FREE`] of the bound free, left at one that leaves
//!   [`CRITICAL_LEAVE`] or more. Requested collections neither count nor break the row.
//!
//! The bound is the most words the threshold may reach (E.11.1): under a ceiling the copying
//! bound or C′, under `--heap-fixed` the fixed heap less the frozen region; a heap with neither —
//! the library's default, every `cargo test` heap — has no bound and no signal. Each entry raises
//! the signal count ([`LowSpaceReading::signals`], what `RuntimeDiagnostics awaitLowSpaceAfter:`
//! compares) and every level change the change count ([`LowSpaceReading::changes`], what the
//! registered watchers and the MCP endpoint compare, E.11.10); both are one relaxed load for the
//! executor's scheduling points. The reporter's lines (E.11.4 part 1) are written by the leader
//! after the round's release, at most one a minute per level.
//!
//! The values are the record's judgements in E.2's sense: constants beside `TARGET_SHARE`, the
//! administrator's to change (E.11.8).

use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use crate::lock;

/// E.11.2: low space is entered at x = L ÷ bound of 3/4 or more, a quarter of the bound or less
/// free (numerator, denominator).
pub const LOW_ENTER: (usize, usize) = (3, 4);

/// E.11.2: low space is left at x of 0.6 or less, 40 % free (numerator, denominator).
pub const LOW_LEAVE: (usize, usize) = (3, 5);

/// E.11.3: the allocation-driven collections in a row, each under [`CRITICAL_FREE`], that make a
/// low heap critical (Java's GC overhead limit's five).
pub const CRITICAL_ROW: u32 = 5;

/// E.11.3: the free share of the bound under which a collection counts toward the row, 2 %
/// (Java's `GCHeapFreeLimit`), in hundredths.
pub const CRITICAL_FREE: usize = 2;

/// E.11.3: the free share of the bound at which a critical heap returns to low space, 5 %, in
/// hundredths.
pub const CRITICAL_LEAVE: usize = 5;

/// E.11.4 part 1: the reporter writes at most one line a minute per level.
pub const REPORT_INTERVAL: Duration = Duration::from_secs(60);

/// The heap's level (E.11.2, E.11.3): `RuntimeDiagnostics lowSpace`'s `#normal`, `#low` or
/// `#critical`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LowSpaceState {
    /// Neither level: x below 3/4, or back at 0.6 or less.
    #[default]
    Normal,
    /// Low space, "almost out of memory".
    Low,
    /// Critical: collections free almost nothing.
    Critical,
}

impl LowSpaceState {
    /// The level's name as the image and the clients read it: `normal`, `low` or `critical`.
    pub const fn name(self) -> &'static str {
        match self {
            LowSpaceState::Normal => "normal",
            LowSpaceState::Low => "low",
            LowSpaceState::Critical => "critical",
        }
    }
}

/// What a collection did to the level, for `gc-log`'s mark (`low_space=enter|leave|critical`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LowSpaceMark {
    /// It entered low space.
    Enter,
    /// It left a level: critical for low, or low space for normal.
    Leave,
    /// It made the heap critical.
    Critical,
}

impl LowSpaceMark {
    /// The mark's word in `gc-log`'s record.
    pub const fn name(self) -> &'static str {
        match self {
            LowSpaceMark::Enter => "enter",
            LowSpaceMark::Leave => "leave",
            LowSpaceMark::Critical => "critical",
        }
    }
}

/// `RuntimeDiagnostics lowSpace`'s reading (E.11.4 part 1), a copy.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LowSpaceReading {
    /// The level now.
    pub state: LowSpaceState,
    /// The signals so far: every entry into low space and into critical.
    pub signals: u64,
    /// The episodes so far: the entries into low space.
    pub episodes: u64,
    /// The entries into critical so far.
    pub criticals: u64,
    /// The last global collection's live words (0 before one with a bound).
    pub live_words: usize,
    /// The bound it read (0 for a heap without one).
    pub bound_words: usize,
    /// The bound less the live words: what the next collection can free at most.
    pub room_words: usize,
    /// The least room since the episode began (the last episode's, when normal).
    pub lowest_room_words: usize,
    /// The critical row's length: the allocation-driven collections in a row under 2 % free.
    pub in_row: u32,
    /// The episode's age in wall-clock milliseconds, 0 when normal (a diagnostic: it differs
    /// between runs of a seed, and no decision reads it).
    pub since_millis: u64,
    /// The level changes so far, entries and exits (E.11.10's count).
    pub changes: u64,
    /// The heap's collection count at the last entry into low space, 0 for none (slice WS-LS1's
    /// addition: the forcing tests' replay of E.11.6's counts reads it).
    pub entered_at: u64,
    /// The heap's collection count at the last entry into critical, 0 for none.
    pub critical_at: u64,
}

/// A line the reporter owes, formed after the round.
#[derive(Clone, Copy, Debug)]
struct Owed {
    live: usize,
    bound: usize,
    room: usize,
    /// The share of the row's time in pauses (the critical line's), in hundredths.
    share: f64,
}

/// The level's state, under the lock (the leader's step, the readers' copy).
#[derive(Debug, Default)]
struct Inner {
    reading: LowSpaceReading,
    episode_start: Option<Instant>,
    row_start: Option<Instant>,
    row_pauses: Duration,
    /// The lines owed for low (0) and critical (1), and when each was last written.
    owed: [Option<Owed>; 2],
    written: [Option<Instant>; 2],
    /// The setting the lines name (`--heap-limit 64M`), `None` for no reporter: the session sets
    /// it under `run`, `test`, `serve` and `mcp` ([`crate::SharedHeap::set_low_space_reporter`]).
    reporter: Option<String>,
}

/// The heap's low-space levels (E.11), boxed with the rule ([`crate::gc::RuleCell`]) so that
/// `SharedHeap`'s fields keep their offsets.
#[derive(Debug, Default)]
pub(crate) struct LowSpace {
    /// The bound in force (E.11.1), written where the threshold is placed
    /// (`SharedHeap::place_threshold`) for a heap under a ceiling or a fixed size, 0 for none.
    bound: AtomicUsize,
    /// [`LowSpaceReading::signals`], for a relaxed load at the executor's scheduling points.
    signals: AtomicU64,
    /// [`LowSpaceReading::changes`], likewise.
    changes: AtomicU64,
    inner: Mutex<Inner>,
}

impl LowSpace {
    /// Notes the bound in force (0 for a heap without one).
    pub(crate) fn note_bound(&self, bound: usize) {
        self.bound.store(bound, Ordering::Relaxed);
    }

    /// The bound in force, 0 for none.
    pub(crate) fn bound(&self) -> usize {
        self.bound.load(Ordering::Relaxed)
    }

    /// The signal count: entries into either level (one relaxed load).
    #[inline]
    pub(crate) fn signals(&self) -> u64 {
        self.signals.load(Ordering::Relaxed)
    }

    /// The change count: entries and exits (one relaxed load).
    #[inline]
    pub(crate) fn changes(&self) -> u64 {
        self.changes.load(Ordering::Relaxed)
    }

    /// The reading now.
    pub(crate) fn reading(&self) -> LowSpaceReading {
        let inner = lock(&self.inner);
        let mut reading = inner.reading;
        reading.since_millis = match (reading.state, inner.episode_start) {
            (LowSpaceState::Normal, _) | (_, None) => 0,
            (_, Some(start)) => u64::try_from(start.elapsed().as_millis()).unwrap_or(u64::MAX),
        };
        reading
    }

    /// Sets the reporter's setting text, `None` for no reporter.
    pub(crate) fn set_reporter(&self, setting: Option<String>) {
        lock(&self.inner).reporter = setting;
    }

    /// E.11.1 to E.11.3: one global collection's step, at its end inside the leader's round. `live`
    /// is L, `bound` the bound in force (0 for none: no step), `driven` whether the collection was
    /// allocation-driven (a full space, or the young space's needed stop, F1), `collection` the
    /// heap's collection count with it, `started` and `pause` its start and pause (the critical
    /// line's time share alone reads them). Answers the mark for `gc-log`, if the level changed.
    pub(crate) fn step(
        &self,
        live: usize,
        bound: usize,
        driven: bool,
        collection: u64,
        started: Instant,
        pause: Duration,
    ) -> Option<LowSpaceMark> {
        if bound == 0 {
            return None;
        }
        let room = bound.saturating_sub(live);
        let mut inner = lock(&self.inner);
        let inner = &mut *inner;
        let r = &mut inner.reading;
        r.live_words = live;
        r.bound_words = bound;
        r.room_words = room;
        let at_least = |(n, d): (usize, usize)| live.saturating_mul(d) >= bound.saturating_mul(n);
        let at_most = |(n, d): (usize, usize)| live.saturating_mul(d) <= bound.saturating_mul(n);
        let free_below = |share: usize| room.saturating_mul(100) < bound.saturating_mul(share);
        let mut mark = None;
        match r.state {
            LowSpaceState::Normal => {
                if at_least(LOW_ENTER) {
                    r.state = LowSpaceState::Low;
                    r.episodes += 1;
                    r.signals += 1;
                    r.changes += 1;
                    r.lowest_room_words = room;
                    r.in_row = 0;
                    r.entered_at = collection;
                    inner.episode_start = Some(started);
                    inner.owed[0] = Some(Owed {
                        live,
                        bound,
                        room,
                        share: 0.0,
                    });
                    mark = Some(LowSpaceMark::Enter);
                }
            }
            LowSpaceState::Low | LowSpaceState::Critical => {
                r.lowest_room_words = r.lowest_room_words.min(room);
                if at_most(LOW_LEAVE) {
                    r.state = LowSpaceState::Normal;
                    r.changes += 1;
                    r.in_row = 0;
                    inner.episode_start = None;
                    mark = Some(LowSpaceMark::Leave);
                } else if r.state == LowSpaceState::Critical && !free_below(CRITICAL_LEAVE) {
                    r.state = LowSpaceState::Low;
                    r.changes += 1;
                    r.in_row = 0;
                    mark = Some(LowSpaceMark::Leave);
                }
            }
        }
        // E.11.3: the row, while in low space; requested collections neither count nor break it.
        if r.state != LowSpaceState::Normal && driven {
            if free_below(CRITICAL_FREE) {
                if r.in_row == 0 {
                    inner.row_start = Some(started);
                    inner.row_pauses = Duration::ZERO;
                }
                r.in_row += 1;
                inner.row_pauses += pause;
                if r.state == LowSpaceState::Low && r.in_row >= CRITICAL_ROW {
                    r.state = LowSpaceState::Critical;
                    r.criticals += 1;
                    r.signals += 1;
                    r.changes += 1;
                    r.critical_at = collection;
                    let span = inner
                        .row_start
                        .map_or(pause, |s| (started + pause).saturating_duration_since(s));
                    let share = if span.is_zero() {
                        100.0
                    } else {
                        100.0 * inner.row_pauses.as_secs_f64() / span.as_secs_f64()
                    };
                    inner.owed[1] = Some(Owed {
                        live,
                        bound,
                        room,
                        share: share.min(100.0),
                    });
                    mark = Some(LowSpaceMark::Critical);
                }
            } else {
                r.in_row = 0;
            }
        }
        self.signals.store(r.signals, Ordering::Relaxed);
        self.changes.store(r.changes, Ordering::Relaxed);
        mark
    }

    /// The reporter's lines owed, after the round's release (E.11.4 part 1): at most one a minute
    /// per level, none without a reporter. The caller writes them on standard error.
    pub(crate) fn take_lines(&self) -> Vec<String> {
        let mut inner = lock(&self.inner);
        if inner.owed.iter().all(Option::is_none) {
            return Vec::new();
        }
        let owed = std::mem::take(&mut inner.owed);
        let Some(setting) = inner.reporter.clone() else {
            return Vec::new();
        };
        let now = Instant::now();
        let mut lines = Vec::new();
        for (level, owed) in owed.into_iter().enumerate() {
            let Some(o) = owed else { continue };
            if inner.written[level].is_some_and(|w| now.duration_since(w) < REPORT_INTERVAL) {
                continue;
            }
            inner.written[level] = Some(now);
            lines.push(if level == 0 {
                low_line(o.live, o.bound, &setting)
            } else {
                critical_line(o.room, o.bound, o.share)
            });
        }
        lines
    }
}

/// MiB of `words` words, to a tenth.
fn mib(words: usize) -> f64 {
    words as f64 * 8.0 / f64::from(1 << 20)
}

/// The low level's line (E.11.4 part 1): a fact, no advice.
pub(crate) fn low_line(live: usize, bound: usize, setting: &str) -> String {
    let percent = live.saturating_mul(100) / bound.max(1);
    format!(
        "manytalk: low space: {percent} % of the heap's bound live after a collection ({:.1} of \
         {:.1} MiB, {setting}; ADR-032 E.11)",
        mib(live),
        mib(bound)
    )
}

/// The critical line (E.11.4 part 1): the row, the time share it read, and the advice.
pub(crate) fn critical_line(room: usize, bound: usize, share: f64) -> String {
    let free = 100.0 * room as f64 / bound.max(1) as f64;
    format!(
        "manytalk: critical: {CRITICAL_ROW} collections in a row left under {CRITICAL_FREE} % of \
         the heap's bound free ({free:.1} %; {share:.0} % of the time since in collections); give \
         the program more memory or let it free some"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const BOUND: usize = 10_000;

    /// One step at x = `permille` ÷ 1000.
    fn step(low: &LowSpace, permille: usize, driven: bool) -> Option<LowSpaceMark> {
        low.step(
            BOUND * permille / 1000,
            BOUND,
            driven,
            0,
            Instant::now(),
            Duration::from_micros(10),
        )
    }

    /// E.11.2's hysteresis (the forcing test of E.11.8): a heap held between 0.7 and 0.8 is one
    /// episode; dropped below 0.6 and raised again, two.
    #[test]
    fn a_hovering_heap_is_one_episode_and_a_drop_below_the_exit_ends_it() {
        let low = LowSpace::default();
        assert_eq!(step(&low, 700, true), None, "below 3/4");
        assert_eq!(step(&low, 760, true), Some(LowSpaceMark::Enter));
        for permille in [700, 790, 650, 800, 710, 780] {
            assert_eq!(step(&low, permille, true), None, "{permille}");
        }
        let r = low.reading();
        assert_eq!(
            (r.state, r.episodes, r.signals, r.changes),
            (LowSpaceState::Low, 1, 1, 1)
        );
        assert_eq!(r.lowest_room_words, BOUND / 5, "the least room, at x = 0.8");
        assert_eq!(step(&low, 590, false), Some(LowSpaceMark::Leave));
        assert_eq!(step(&low, 790, false), Some(LowSpaceMark::Enter));
        let r = low.reading();
        assert_eq!(
            (r.state, r.episodes, r.signals, r.changes),
            (LowSpaceState::Low, 2, 2, 3)
        );
    }

    /// E.11.3: five allocation-driven collections in a row under 2 % make a low heap critical;
    /// requested collections neither count nor break the row; 5 % free returns it to low.
    #[test]
    fn five_driven_collections_under_two_percent_make_it_critical() {
        let low = LowSpace::default();
        assert_eq!(step(&low, 990, true), Some(LowSpaceMark::Enter));
        assert_eq!(low.reading().in_row, 1, "the entry counts");
        for _ in 0..200 {
            assert_eq!(step(&low, 995, false), None, "requested: never critical");
        }
        assert_eq!(low.reading().in_row, 1, "nor broken");
        assert_eq!(step(&low, 990, true), None);
        assert_eq!(step(&low, 970, true), None, "3 % free breaks the row");
        assert_eq!(low.reading().in_row, 0);
        for _ in 0..4 {
            assert_eq!(step(&low, 985, true), None);
        }
        assert_eq!(step(&low, 985, true), Some(LowSpaceMark::Critical));
        let r = low.reading();
        assert_eq!(
            (r.state, r.signals, r.criticals, r.changes),
            (LowSpaceState::Critical, 2, 1, 2)
        );
        assert_eq!(step(&low, 960, true), None, "4 % free stays critical");
        assert_eq!(
            step(&low, 950, false),
            Some(LowSpaceMark::Leave),
            "5 % free"
        );
        assert_eq!(low.reading().state, LowSpaceState::Low);
        assert_eq!(step(&low, 500, false), Some(LowSpaceMark::Leave));
        assert_eq!(low.reading().state, LowSpaceState::Normal);
    }

    /// A heap without a bound has no signal (E.11.1).
    #[test]
    fn no_bound_no_signal() {
        let low = LowSpace::default();
        let now = Instant::now();
        assert_eq!(low.step(100, 0, true, 1, now, Duration::ZERO), None);
        assert_eq!(low.reading(), LowSpaceReading::default());
    }

    /// The reporter: a line per level at most once a minute, none without a setting.
    #[test]
    fn the_reporter_writes_each_level_once_a_minute() {
        let low = LowSpace::default();
        step(&low, 800, true);
        assert!(low.take_lines().is_empty(), "no reporter, no line");
        low.set_reporter(Some("--heap-fixed 24M".into()));
        step(&low, 500, true);
        step(&low, 820, true);
        let lines = low.take_lines();
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert!(lines[0].starts_with("manytalk: low space: 82 % of the heap's bound live"));
        assert!(
            lines[0].ends_with("--heap-fixed 24M; ADR-032 E.11)"),
            "{}",
            lines[0]
        );
        step(&low, 500, true);
        step(&low, 820, true);
        for _ in 0..5 {
            step(&low, 995, true);
        }
        let lines = low.take_lines();
        assert_eq!(lines.len(), 1, "the low line once a minute: {lines:?}");
        assert!(
            lines[0].starts_with(
                "manytalk: critical: 5 collections in a row left under 2 % of the heap's bound \
                 free (0.5 %;"
            ),
            "{}",
            lines[0]
        );
        assert!(lines[0].ends_with("give the program more memory or let it free some"));
    }

    /// The heap's step (E.11.8's forcing test): a fixed heap held at x of 0.99 by a kept live set
    /// enters low space at its first collection; 200 requested collections there never make it
    /// critical; allocation-driven ones (a full space) do after five. A heap without a bound — the
    /// library's default — has no reading.
    #[test]
    fn a_heap_held_near_its_bound_is_low_and_requests_never_make_it_critical() {
        use crate::{AllocRequest, Heap, HeapConfig, RootSet};
        use mt_core::{ClassIndex, WorkerId};
        let fixed = 1 << 16;
        let mut heap = Heap::new(HeapConfig::fixed(fixed));
        let class = ClassIndex::new(2).unwrap();
        let mut keep = RootSet::new();
        heap.collect(&mut [&mut keep]);
        assert_eq!(heap.low_space().state, LowSpaceState::Normal);
        while heap.low_space().live_words * 100 < heap.low_space().bound_words * 99 {
            let o = heap
                .alloc(WorkerId(0), &mut keep, AllocRequest::pointers(class, 100))
                .unwrap();
            keep.push(o);
            heap.collect(&mut [&mut keep]);
        }
        let r = heap.low_space();
        assert_eq!((r.state, r.episodes, r.signals), (LowSpaceState::Low, 1, 1));
        assert_eq!(r.bound_words, fixed);
        for _ in 0..200 {
            heap.collect(&mut [&mut keep]);
        }
        let r = heap.low_space();
        assert_eq!((r.state, r.criticals, r.in_row), (LowSpaceState::Low, 0, 0));
        // Garbage: every collection now falls at a full space, under 2 % free.
        let before = heap.collections();
        while heap.low_space().state != LowSpaceState::Critical {
            heap.alloc(WorkerId(0), &mut keep, AllocRequest::pointers(class, 10))
                .unwrap();
            assert!(heap.collections() - before <= 5, "critical at the fifth");
        }
        let r = heap.low_space();
        assert_eq!((r.criticals, r.signals, r.changes), (1, 2, 2));
        assert_eq!(r.critical_at, heap.collections());
        let mut plain = Heap::new(HeapConfig::default());
        plain.collect(&mut [&mut RootSet::new()]);
        assert_eq!(plain.low_space(), LowSpaceReading::default());
    }
}
