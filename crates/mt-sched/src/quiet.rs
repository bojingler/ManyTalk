//! The idle trigger's quiet (ADR-032 E.10; slice WS-K92, round GC0's M1): when an image has been
//! quiet for a while, one collection of the global heap, so that the next request does not meet a
//! stop the words left before it would force.
//!
//! **Quiet** is no worker stepping a process, no runnable process, no request in progress, for T:
//!
//! - *A worker is busy* from a scheduling decision that found a process to the next that found
//!   none ([`Scheduler::note_pick`]): the executor reports every decision, and only a change of
//!   the worker's state touches anything shared, so a worker running process after process, or one
//!   that looks for work again and again without finding any, costs one relaxed load a decision. An idle worker's wake is no work: the image stays quiet.
//! - *A request in progress* is the host's word ([`Scheduler::set_requests_in_progress`]): `manytalk
//!   mcp`'s supervising process knows its client's requests the image owes an answer, and its
//!   child hands the count on between two slices. A request waiting for nothing the scheduler
//!   sees — an approval in the client's dialog, the browser page's answer — keeps the image busy.
//! - *No runnable process*, read when the quiet is due (a wake queued and not yet picked).
//! - *No pending actor turn* is the executor's look at the ledger once a gap is due (an actor with
//!   queued messages or senders waiting for room behind a turn that waits): a scan, made once a
//!   gap, never on a scheduling decision.
//!
//! **A gap** begins when the image turns quiet — the last busy worker found nothing, or the
//! requests in progress fell to none — and ends when it turns busy again, which raises the gap's
//! serial. The trigger decides each gap once ([`Scheduler::idle_due`],
//! [`Scheduler::claim_idle`]): a collection, or none because it is not worthwhile, does not fit,
//! or an actor's turn is pending; no further idle collection until the image has been busy (and,
//! since the collection left none allocated, allocated) again. A decision put off — a timer due
//! within the predicted pause — gives the gap back ([`Scheduler::release_idle`]). The memory
//! backstop is decided once a gap too, after its own, longer quiet.
//!
//! **Worthwhile, fits, the backstop** are [`IdleSetting`]'s verdicts over the heap's reading
//! (`mt_heap::IdleReading`): the words allocated since the last collection reach a share of the
//! rule's budget, or of the live words where the predicted pause is long enough (`grown10@10`, the
//! administrator's ruling); the predicted pause — the live words times the pause per word of the
//! last three idle collections ([`Scheduler::note_idle_pause`]) or of the fastest recent
//! collection, whichever is less ([`Scheduler::idle_ps_per_word`]), the idle-copy default per
//! copy thread ([`IDLE_COPY_PS_AT_ONE_THREAD`]) standing for the idle collections' before the
//! first — is within the bound; the backstop wants the
//! idle semispace's pages, [`BACKSTOP_WORDS`] or more, and a collector that gives them back.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::time::Duration;

use mt_core::WorkerId;
use mt_heap::IdleReading;

use crate::Scheduler;

/// The idle trigger's setting, `--gc-idle` (`MANYTALK_GC_IDLE` in its absence; ADR-032 E.10):
/// `<T ms>:<worthwhile>:<fits ms>[:once][:<backstop s>]`, the form of WS-GC1's prototype knob.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IdleSetting {
    /// T: how long the image is quiet before the trigger decides.
    pub quiet: Duration,
    /// Worthwhile when the words allocated since the last collection reach this share of the rule's
    /// budget, in per mille (`quarter` 250, `half` 500); `None`: no such test.
    pub budget_permille: Option<u32>,
    /// Or when they reach this share of the live words, in per mille (`grown10` 100); `None`: no
    /// such test.
    pub grown_permille: Option<u32>,
    /// The growth test counts only when the predicted pause is at least this (`grown10@10`: 10 ms;
    /// the administrator's ruling of 2026-12-15, so that the large heaps take the eager trigger and
    /// the small ones do not pay for it); zero, always.
    pub grown_from: Duration,
    /// Fits when the predicted pause is at most this.
    pub fits: Duration,
    /// The memory backstop: after this long quiet, one compacting collection that gives the idle
    /// semispace back; `None`: none.
    pub backstop: Option<Duration>,
}

/// The words of the idle semispace's pages from which the backstop gives them back: 64 MiB, E.3's
/// give-back's least amount, so that a small heap's semispace (the default heap's peaks at about
/// 21 MiB, WS-GC1) is never compacted for nothing.
pub const BACKSTOP_WORDS: usize = (64 << 20) / 8;

/// The idle copy's pause per copied word at one thread, in picoseconds, the prediction's default
/// before the first idle collection measures it (the review's S3), divided by the threads the
/// collection would copy with: 2.64 ns, ADR-032 E.6's one-thread copy (2.4 to 2.8 ns per live
/// word), which at eight threads gives the 0.33 ns round GC0 measured for idle copies at 1 GiB
/// (0.31 to 0.35 ns, four workers with the JIT on, eight copy threads planned).
pub const IDLE_COPY_PS_AT_ONE_THREAD: u64 = 2_640;

impl IdleSetting {
    /// The default, the one every `on` means, `500:half+grown10@10:100:180`: T 0.5 s, worthwhile
    /// at half the budget, or at a tenth of the live words grown where the predicted pause is 10 ms
    /// or more, fits within 100 ms, the backstop after 180 s (ADR-032 E.10: WS-GC1's M1A with the
    /// growth test for the large heaps, the administrator's ruling of 2026-12-15).
    pub const DEFAULT: IdleSetting = IdleSetting {
        quiet: Duration::from_millis(500),
        budget_permille: Some(500),
        grown_permille: Some(100),
        grown_from: Duration::from_millis(10),
        fits: Duration::from_millis(100),
        backstop: Some(Duration::from_secs(180)),
    };

    /// Reads a setting: `off` (`None`), `on` ([`IdleSetting::DEFAULT`]), or
    /// `<T ms>:<worthwhile>:<fits ms>[:once][:<backstop s>]` — the worthwhile tests `quarter`,
    /// `half` and `grown10` joined by `+` (any passes), `grown10@N` the growth test where the
    /// predicted pause is N ms or more, `once` accepted as WS-GC1's prototype
    /// spelt it (every idle collection is once a gap), the backstop in seconds, `0` for none,
    /// [`IdleSetting::DEFAULT`]'s when left out. T and the fits bound from 1 ms to an hour.
    pub fn parse(text: &str) -> Result<Option<IdleSetting>, String> {
        let text = text.trim();
        match text {
            "off" => return Ok(None),
            "on" => return Ok(Some(IdleSetting::DEFAULT)),
            _ => {}
        }
        let bad = |why: &str| {
            format!(
                "`{text}` is not an idle trigger's setting ({why}): `off`, `on` or \
                 <T ms>:<quarter|half|grown10[@ms][+…]>:<fits ms>[:once][:<backstop s>], as \
                 500:half+grown10@10:100"
            )
        };
        let parts: Vec<&str> = text.split(':').collect();
        let (quiet, worthwhile, fits, rest) = match parts.as_slice() {
            [quiet, worthwhile, fits, rest @ ..] if rest.len() <= 2 => {
                (*quiet, *worthwhile, *fits, rest)
            }
            _ => return Err(bad("three to five parts")),
        };
        let millis = |part: &str, what: &str| {
            part.parse::<u64>()
                .ok()
                .filter(|m| (1..=3_600_000).contains(m))
                .map(Duration::from_millis)
                .ok_or_else(|| bad(what))
        };
        let quiet = millis(quiet, "T in milliseconds, 1 to 3600000")?;
        let fits = millis(fits, "the fits bound in milliseconds, 1 to 3600000")?;
        let mut budget_permille = None;
        let mut grown_permille = None;
        let mut grown_from = Duration::ZERO;
        for test in worthwhile.split('+') {
            let test = match test.split_once('@') {
                Some(("grown10", from)) => {
                    grown_from = from
                        .parse::<u64>()
                        .ok()
                        .filter(|m| *m <= 3_600_000)
                        .map(Duration::from_millis)
                        .ok_or_else(|| bad("grown10@N, N milliseconds"))?;
                    "grown10"
                }
                _ => test,
            };
            let (slot, permille) = match test {
                "quarter" => (&mut budget_permille, 250),
                "half" => (&mut budget_permille, 500),
                "grown10" => (&mut grown_permille, 100),
                _ => return Err(bad("the worthwhile tests are quarter, half and grown10")),
            };
            if slot.replace(permille).is_some() {
                return Err(bad("each kind of worthwhile test once"));
            }
        }
        let mut backstop = IdleSetting::DEFAULT.backstop;
        let mut once_seen = false;
        for (i, part) in rest.iter().enumerate() {
            if *part == "once" && i == 0 {
                once_seen = true;
                continue;
            }
            if i == 1 && !once_seen {
                return Err(bad("the backstop comes last"));
            }
            let seconds = part
                .parse::<u64>()
                .ok()
                .filter(|s| *s <= 86_400)
                .ok_or_else(|| bad("the backstop in seconds, 0 to 86400"))?;
            backstop = (seconds > 0).then(|| Duration::from_secs(seconds));
        }
        Ok(Some(IdleSetting {
            quiet,
            budget_permille,
            grown_permille,
            grown_from,
            fits,
            backstop,
        }))
    }

    /// Whether a collection now is worthwhile over `reading` with `predicted` its pause: the
    /// words allocated since the last collection (exactly, not the chunks carved: a TLAB carved for
    /// one small allocation is no growth) reach the budget's share, or the live words' share where
    /// the predicted pause reaches the growth test's least.
    pub fn worthwhile(&self, reading: &IdleReading, predicted: Duration) -> bool {
        let allocated = reading.allocated_words as u128;
        allocated > 0
            && (self
                .budget_permille
                .is_some_and(|p| allocated * 1000 >= u128::from(p) * reading.budget_words as u128)
                || (predicted >= self.grown_from
                    && self.grown_permille.is_some_and(|p| {
                        allocated * 1000 >= u128::from(p) * reading.live_words as u128
                    })))
    }

    /// The pause predicted for a collection now: the live words times `ps_per_word`.
    pub fn predicted(reading: &IdleReading, ps_per_word: u64) -> Duration {
        let ns = reading.live_words as u128 * u128::from(ps_per_word) / 1000;
        Duration::from_nanos(u64::try_from(ns).unwrap_or(u64::MAX))
    }

    /// Whether the backstop's compaction is wanted over `reading`: the collector gives the idle
    /// semispace back (`--gc-compact` not `never`), and it holds at least [`BACKSTOP_WORDS`].
    pub fn backstop_wanted(reading: &IdleReading) -> bool {
        reading.compacts && reading.idle_touched_words >= BACKSTOP_WORDS
    }
}

/// Which decision of a gap is due ([`Scheduler::idle_due`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IdleKind {
    /// The ordinary trigger, after T.
    Collect,
    /// The memory backstop, after its own quiet.
    Backstop,
}

/// A due decision: its kind, its gap and the decided mark it replaces.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IdleDue {
    /// The decision.
    pub kind: IdleKind,
    /// The gap's serial.
    pub gap: u64,
    /// How long the image has been quiet (for the backstop, by its own clock).
    pub quiet_for: Duration,
    /// What the claim stores: the gap for the ordinary decision, the backstop's clock for the
    /// backstop.
    mark: u64,
    /// The mark before (the claim's compare-and-swap).
    previous: u64,
}

/// Why a gap had no idle collection, or what one met ([`Scheduler::note_idle`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IdleOutcome {
    /// Collected; `waited` when a process became runnable or a timer passed during the stop.
    Collected {
        /// The predicted pause.
        predicted: Duration,
        /// The pause the collection took.
        actual: Duration,
        /// Whether a process waited for it.
        waited: bool,
    },
    /// The backstop's compaction ran; `waited` as above.
    Backstopped {
        /// The pause the compaction took.
        actual: Duration,
        /// Whether a process waited for it.
        waited: bool,
    },
    /// Not worthwhile: too few words allocated since the last collection.
    Unworthy,
    /// The predicted pause passes the fits bound.
    Unfit,
    /// An actor's turn is pending.
    PendingTurn,
    /// The backstop is not wanted (too few pages, or a collector that does not give them back).
    NoBackstop,
    /// Put off: a timer is due within the predicted pause (the gap given back).
    Deferred,
}

/// What the idle trigger did so far ([`Scheduler::idle_report`]), counts and the last idle
/// collection's prediction and pause.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct IdleReport {
    /// Idle collections.
    pub collections: u64,
    /// Of them, those a process waited for: it became runnable, or its timer passed, during the
    /// stop.
    pub waits: u64,
    /// The backstop's compactions.
    pub backstops: u64,
    /// Of them, those a process waited for.
    pub backstop_waits: u64,
    /// Gaps with no collection: not worthwhile.
    pub unworthy: u64,
    /// Gaps with no collection: the predicted pause passed the bound.
    pub unfit: u64,
    /// Gaps with no collection: an actor's turn was pending.
    pub pending_turns: u64,
    /// Decisions put off for a timer due within the predicted pause.
    pub deferred: u64,
    /// The last idle collection's predicted pause.
    pub last_predicted: Duration,
    /// The last idle collection's pause.
    pub last_actual: Duration,
    /// The longest idle collection's predicted pause.
    pub longest_predicted: Duration,
    /// The longest idle collection's pause.
    pub longest_actual: Duration,
}

/// The scheduler's quiet (the module documentation): the workers' busy flags and count, the host's
/// requests in progress, when the image last turned quiet, the gap's serial and the gaps decided,
/// the last idle pauses per word and the counts. Present only with a setting: a scheduler without
/// one keeps nothing and its executors report nothing.
#[derive(Debug)]
pub(crate) struct Quiet {
    setting: IdleSetting,
    busy: Box<[AtomicBool]>,
    busy_count: AtomicUsize,
    requests: AtomicUsize,
    /// When the image last turned quiet, in nanoseconds after the scheduler's origin: the last
    /// busy worker's end, or the end of the last request in progress.
    since: AtomicU64,
    /// The gap's serial, raised whenever the image turns busy.
    gap: AtomicU64,
    /// The gap the ordinary trigger decided last.
    decided: AtomicU64,
    /// The backstop's clock (the review's S1): the start of the last gap that followed work that
    /// allocated words or a request in progress, in nanoseconds after the scheduler's origin. A
    /// wake that allocates nothing — a periodic timer's, an endpoint's backstop wake — ends a gap
    /// and leaves this, so the backstop's quiet runs across such gaps.
    backstop_from: AtomicU64,
    /// The backstop's clock the backstop decided last.
    backstopped: AtomicU64,
    /// Whether a request was in progress since the last decision (the backstop's clock).
    request_seen: AtomicBool,
    /// The collections and the words allocated since the last collection at the last decision:
    /// a change is work that allocated (the backstop's clock).
    activity: Mutex<(u64, usize)>,
    /// The pause per copied word of the last three idle collections, in picoseconds, oldest
    /// overwritten first, with how many there are.
    rates: Mutex<([u64; 3], usize, usize)>,
    /// The pause per copied word of the last three collections of any cause the trigger saw at
    /// its decisions (the last before each), in picoseconds, with the collections counted when the
    /// last was taken: the fastest stands nearest to an idle copy.
    seen: Mutex<(u64, [u64; 3], usize, usize)>,
    report: Mutex<IdleReport>,
}

impl Quiet {
    pub(crate) fn new(setting: IdleSetting, workers: usize) -> Quiet {
        Quiet {
            setting,
            busy: (0..workers.max(1))
                .map(|_| AtomicBool::new(false))
                .collect(),
            busy_count: AtomicUsize::new(0),
            requests: AtomicUsize::new(0),
            since: AtomicU64::new(0),
            gap: AtomicU64::new(1),
            decided: AtomicU64::new(0),
            backstop_from: AtomicU64::new(0),
            backstopped: AtomicU64::new(u64::MAX),
            request_seen: AtomicBool::new(false),
            activity: Mutex::new((0, 0)),
            rates: Mutex::new(([0; 3], 0, 0)),
            seen: Mutex::new((0, [0; 3], 0, 0)),
            report: Mutex::new(IdleReport::default()),
        }
    }
}

fn nanos(d: Duration) -> u64 {
    u64::try_from(d.as_nanos()).unwrap_or(u64::MAX)
}

impl Scheduler {
    /// The same scheduler with the idle trigger's `setting` (ADR-032 E.10; `--gc-idle`), `None`
    /// for none: its quiet is kept from now on, over every worker thread
    /// ([`with_secondary_pool`](Self::with_secondary_pool) later counts its workers in).
    pub fn with_idle(mut self, setting: Option<IdleSetting>) -> Scheduler {
        let workers = self.worker_threads() as usize;
        self.quiet = setting.map(|setting| Box::new(Quiet::new(setting, workers)));
        self
    }

    /// The idle trigger's setting, `None` when it is off.
    pub fn idle_setting(&self) -> Option<IdleSetting> {
        self.quiet.as_ref().map(|q| q.setting)
    }

    fn quiet_now(&self) -> u64 {
        nanos(self.origin.elapsed())
    }

    /// A scheduling decision of `worker`'s executor: `found`, it took a process (or a driver's or
    /// helper's entry); else it found none and waits. Only a change of the worker's state writes:
    /// its first decision with work raises the busy count — the image's first raises the gap —,
    /// its first without lowers it and, the last, marks when the image turned quiet. Nothing
    /// without the trigger, and nothing for a worker outside the scheduler's range (a test's
    /// executor over a heap of its own).
    #[inline]
    pub fn note_pick(&self, worker: WorkerId, found: bool) {
        let Some(quiet) = self.quiet.as_deref() else {
            return;
        };
        let Some(flag) = quiet.busy.get(worker.0 as usize) else {
            return;
        };
        if flag.load(Ordering::Relaxed) == found {
            return;
        }
        self.quiet_change(quiet, flag, found);
    }

    #[cold]
    fn quiet_change(&self, quiet: &Quiet, flag: &AtomicBool, found: bool) {
        if flag.swap(found, Ordering::AcqRel) == found {
            return;
        }
        if found {
            if quiet.busy_count.fetch_add(1, Ordering::AcqRel) == 0 {
                quiet.gap.fetch_add(1, Ordering::AcqRel);
            }
        } else {
            quiet.since.store(self.quiet_now(), Ordering::Release);
            quiet.busy_count.fetch_sub(1, Ordering::AcqRel);
        }
    }

    /// The host's requests in progress (`manytalk mcp`: the client's requests its supervisor says
    /// the image owes an answer): from none to some the image turns busy, a new gap; from some to
    /// none the quiet starts counting.
    pub fn set_requests_in_progress(&self, requests: usize) {
        let Some(quiet) = self.quiet.as_deref() else {
            return;
        };
        let before = quiet.requests.swap(requests, Ordering::AcqRel);
        if requests > 0 {
            quiet.request_seen.store(true, Ordering::Release);
        }
        if before == 0 && requests > 0 {
            quiet.gap.fetch_add(1, Ordering::AcqRel);
        } else if before > 0 && requests == 0 {
            quiet.since.store(self.quiet_now(), Ordering::Release);
        }
    }

    /// The decision due now, if any: the image quiet — no busy worker, no request in progress, no
    /// runnable process — for T and the gap's ordinary decision not taken, or for the backstop's
    /// quiet and its decision not taken. A few loads while nothing is due; the run queues are read
    /// only once a decision is due.
    pub fn idle_due(&self) -> Option<IdleDue> {
        let quiet = self.quiet.as_deref()?;
        if quiet.busy_count.load(Ordering::Acquire) != 0
            || quiet.requests.load(Ordering::Acquire) != 0
        {
            return None;
        }
        let gap = quiet.gap.load(Ordering::Acquire);
        let since = quiet.since.load(Ordering::Acquire);
        let quiet_for = Duration::from_nanos(self.quiet_now().saturating_sub(since));
        let decided = quiet.decided.load(Ordering::Acquire);
        let due = if decided != gap {
            (quiet_for >= quiet.setting.quiet).then_some((
                IdleKind::Collect,
                quiet_for,
                gap,
                decided,
            ))
        } else {
            // The backstop's quiet runs on its own clock, from the last gap that followed work
            // that allocated or a request (the review's S1), and is decided once a clock.
            let from = quiet.backstop_from.load(Ordering::Acquire);
            let backstopped = quiet.backstopped.load(Ordering::Acquire);
            let quiet_for = Duration::from_nanos(self.quiet_now().saturating_sub(from));
            quiet
                .setting
                .backstop
                .filter(|after| backstopped != from && quiet_for >= *after)
                .map(|_| (IdleKind::Backstop, quiet_for, from, backstopped))
        };
        let (kind, quiet_for, mark, previous) = due?;
        if self.runnable_count() != 0 {
            return None;
        }
        Some(IdleDue {
            kind,
            gap,
            quiet_for,
            mark,
            previous,
        })
    }

    /// When the next decision of this gap comes due, in nanoseconds after the scheduler's origin, for
    /// the worker that sleeps until then: T after the image turned quiet, the backstop after its own
    /// quiet, `None` while the image is busy or both are decided. A decision that is due already may
    /// have been put off, so the answer is at least two milliseconds away.
    pub(crate) fn idle_decision_at(&self) -> Option<u64> {
        const LEAST: Duration = Duration::from_millis(2);
        let quiet = self.quiet.as_deref()?;
        if quiet.busy_count.load(Ordering::SeqCst) != 0
            || quiet.requests.load(Ordering::SeqCst) != 0
        {
            return None;
        }
        let at = if quiet.decided.load(Ordering::Acquire) != quiet.gap.load(Ordering::Acquire) {
            let since = quiet.since.load(Ordering::Acquire);
            since.saturating_add(nanos(quiet.setting.quiet))
        } else {
            let from = quiet.backstop_from.load(Ordering::Acquire);
            let after = quiet.setting.backstop?;
            if quiet.backstopped.load(Ordering::Acquire) == from {
                return None;
            }
            from.saturating_add(nanos(after))
        };
        Some(at.max(self.quiet_now().saturating_add(nanos(LEAST))))
    }

    /// Claims `due`'s decision for the calling worker: one worker decides a gap. `false` when
    /// another took it, or the image turned busy since (its gap passed).
    pub fn claim_idle(&self, due: IdleDue) -> bool {
        let Some(quiet) = self.quiet.as_deref() else {
            return false;
        };
        let mark = match due.kind {
            IdleKind::Collect => &quiet.decided,
            IdleKind::Backstop => &quiet.backstopped,
        };
        mark.compare_exchange(due.previous, due.mark, Ordering::AcqRel, Ordering::Acquire)
            .is_ok()
            && self.still_quiet(due.gap)
    }

    /// Whether the image is still quiet in gap `gap`: no busy worker, no request in progress, no
    /// runnable process, the gap unchanged (read again right before the collection).
    pub fn still_quiet(&self, gap: u64) -> bool {
        self.quiet.as_deref().is_some_and(|quiet| {
            quiet.busy_count.load(Ordering::Acquire) == 0
                && quiet.requests.load(Ordering::Acquire) == 0
                && quiet.gap.load(Ordering::Acquire) == gap
                && self.runnable_count() == 0
        })
    }

    /// Gives a claimed decision back (put off: a timer due within the predicted pause), so that a
    /// later look in the same gap decides again.
    pub fn release_idle(&self, due: IdleDue) {
        if let Some(quiet) = self.quiet.as_deref() {
            let mark = match due.kind {
                IdleKind::Collect => &quiet.decided,
                IdleKind::Backstop => &quiet.backstopped,
            };
            let _ =
                mark.compare_exchange(due.mark, due.previous, Ordering::AcqRel, Ordering::Acquire);
        }
    }

    /// Whether a process waits for a stop under way, an idle collection of gap `gap` (read inside
    /// its round, the world stopped): a wake or a spawn was queued meanwhile, a sleep's deadline
    /// passed, or a worker took a process after the last look and marked itself busy (the gap
    /// moved; the review's nit 3) — a process that would have run had the collection not stopped
    /// the world.
    pub fn idle_waited(&self, gap: u64) -> bool {
        self.runnable_count() != 0
            || self.until_next_timer().is_some_and(|until| until.is_zero())
            || self.quiet.as_deref().is_some_and(|quiet| {
                quiet.busy_count.load(Ordering::Acquire) != 0
                    || quiet.gap.load(Ordering::Acquire) != gap
            })
    }

    /// The backstop's clock at a decision (the review's S1): when words were allocated since the
    /// last decision — `reading`'s collections or allocated words moved — or a request was in
    /// progress, the clock restarts at this gap's start; a gap whose wake allocated nothing leaves
    /// it, so a periodic wake does not keep the backstop from coming due.
    pub fn note_activity(&self, reading: &IdleReading) {
        let Some(quiet) = self.quiet.as_deref() else {
            return;
        };
        let mut seen = lock(&quiet.activity);
        let requested = quiet.request_seen.swap(false, Ordering::AcqRel);
        let moved = *seen != (reading.collections, reading.allocated_words);
        *seen = (reading.collections, reading.allocated_words);
        if requested || moved {
            quiet
                .backstop_from
                .store(quiet.since.load(Ordering::Acquire), Ordering::Release);
        }
    }

    /// After the trigger's own collection, the reading it leaves (no words allocated since, one
    /// collection more): the trigger's work is no activity for the backstop's clock.
    pub fn note_collected(&self, collections: u64) {
        if let Some(quiet) = self.quiet.as_deref() {
            *lock(&quiet.activity) = (collections, 0);
        }
    }

    /// The pause per copied word the prediction takes, in picoseconds: the median of the last
    /// three idle collections' — before the first, the idle-copy default for the threads the
    /// collection would copy with ([`IDLE_COPY_PS_AT_ONE_THREAD`] ÷ `reading.copy_threads`; the
    /// review's S3) —, or the fastest of the last three collections of any cause the trigger saw
    /// at its decisions (`reading`'s last collection taken in when new), whichever is less. An
    /// idle copy is the fastest kind (every worker stopped helps, no request's work in the caches;
    /// WS-GC1: 0.31 to 0.35 ns a word at 1 GiB against 0.6 to 0.9 inside requests), so its rate
    /// predicts it, and the in-request copies' would keep a large heap unfit before its first idle
    /// collection; the fastest recent collection pulls down idle rates read under a load that has
    /// passed — without it a prediction past the bound would never let the idle collection that
    /// corrects it run.
    pub fn idle_ps_per_word(&self, reading: &IdleReading) -> u64 {
        let seed = IDLE_COPY_PS_AT_ONE_THREAD / (reading.copy_threads.max(1) as u64);
        let Some(quiet) = self.quiet.as_deref() else {
            return seed.max(1);
        };
        let fastest = {
            let mut seen = lock(&quiet.seen);
            let (collections, values, len, next) = &mut *seen;
            if reading.collections > *collections && reading.last_live_words > 0 {
                let ps = reading.last_pause.as_nanos() * 1000 / u128::from(reading.last_live_words);
                values[*next] = u64::try_from(ps).unwrap_or(u64::MAX).max(1);
                *next = (*next + 1) % 3;
                *len = (*len + 1).min(3);
                *collections = reading.collections;
            }
            values[..*len].iter().copied().min()
        };
        let idle = {
            let (values, len, _) = *lock(&quiet.rates);
            (len > 0).then(|| {
                let mut v = values;
                let v = &mut v[..len];
                v.sort_unstable();
                v[len / 2]
            })
        };
        let idle = idle.unwrap_or(seed).max(1);
        fastest.map_or(idle, |fastest| idle.min(fastest))
    }

    /// An idle collection's pause over `live` copied words, for the next predictions.
    pub fn note_idle_pause(&self, pause: Duration, live: u64) {
        let Some(quiet) = self.quiet.as_deref() else {
            return;
        };
        if live == 0 {
            return;
        }
        let ps = u64::try_from(pause.as_nanos() * 1000 / u128::from(live)).unwrap_or(u64::MAX);
        let mut rates = lock(&quiet.rates);
        let (values, len, next) = &mut *rates;
        values[*next] = ps.max(1);
        *next = (*next + 1) % 3;
        *len = (*len + 1).min(3);
    }

    /// Counts an outcome of the trigger.
    pub fn note_idle(&self, outcome: IdleOutcome) {
        let Some(quiet) = self.quiet.as_deref() else {
            return;
        };
        let mut report = lock(&quiet.report);
        match outcome {
            IdleOutcome::Collected {
                predicted,
                actual,
                waited,
            } => {
                report.collections += 1;
                report.waits += u64::from(waited);
                report.last_predicted = predicted;
                report.last_actual = actual;
                if actual >= report.longest_actual {
                    report.longest_predicted = predicted;
                    report.longest_actual = actual;
                }
            }
            IdleOutcome::Backstopped { waited, .. } => {
                report.backstops += 1;
                report.backstop_waits += u64::from(waited);
            }
            IdleOutcome::Unworthy => report.unworthy += 1,
            IdleOutcome::Unfit => report.unfit += 1,
            IdleOutcome::PendingTurn => report.pending_turns += 1,
            IdleOutcome::Deferred => report.deferred += 1,
            IdleOutcome::NoBackstop => {}
        }
    }

    /// What the idle trigger did so far; all zero when it is off.
    pub fn idle_report(&self) -> IdleReport {
        self.quiet
            .as_deref()
            .map_or_else(IdleReport::default, |quiet| *lock(&quiet.report))
    }
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use super::*;
    use crate::Mode;

    /// `holds` is what a look made less than `limit` after `began` finds. On a busy machine the look may
    /// have been made later, and tells nothing.
    fn before(began: Instant, limit: u64, holds: bool, what: &str) {
        assert!(
            holds || began.elapsed() >= Duration::from_millis(limit),
            "{what}"
        );
    }

    fn reading(live: usize, carved: usize, budget: usize) -> IdleReading {
        IdleReading {
            live_words: live,
            carved_words: carved,
            allocated_words: carved,
            budget_words: budget,
            idle_touched_words: 0,
            compacts: true,
            collections: 1,
            last_pause: Duration::from_micros(500),
            last_live_words: live as u64,
            copy_threads: 8,
        }
    }

    #[test]
    fn the_setting_reads_gc1s_form_and_its_own() {
        assert_eq!(IdleSetting::parse("off"), Ok(None));
        assert_eq!(IdleSetting::parse("on"), Ok(Some(IdleSetting::DEFAULT)));
        let gc1 = IdleSetting::parse("500:half:100:once").unwrap().unwrap();
        assert_eq!(gc1.quiet, Duration::from_millis(500));
        assert_eq!(gc1.budget_permille, Some(500));
        assert_eq!(gc1.grown_permille, None);
        assert_eq!(gc1.fits, Duration::from_millis(100));
        assert_eq!(gc1.backstop, IdleSetting::DEFAULT.backstop);
        assert_eq!(
            IdleSetting::parse("500:half+grown10@10:100").unwrap(),
            Some(IdleSetting::DEFAULT)
        );
        let eager = IdleSetting::parse("500:half+grown10:100").unwrap().unwrap();
        assert_eq!(eager.grown_from, Duration::ZERO);
        let own = IdleSetting::parse("250:quarter:20:once:0")
            .unwrap()
            .unwrap();
        assert_eq!(own.budget_permille, Some(250));
        assert_eq!(own.backstop, None);
        let later = IdleSetting::parse("1000:grown10:50:600").unwrap().unwrap();
        assert_eq!(later.budget_permille, None);
        assert_eq!(later.grown_permille, Some(100));
        assert_eq!(later.backstop, Some(Duration::from_secs(600)));
        for bad in [
            "",
            "500",
            "500:half",
            "x:half:100",
            "500:most:100",
            "500:half+quarter:100",
            "500:half@10:100",
            "500:grown10@x:100",
            "0:half:100",
            "500:half:0",
            "500:half:100:twice",
            "500:half:100:60:once",
            "500:half:100:once:60:7",
            "500:half:100:once:x",
        ] {
            assert!(IdleSetting::parse(bad).is_err(), "{bad:?} read");
        }
    }

    #[test]
    fn worthwhile_reads_the_budgets_share_or_the_growth() {
        let ms = Duration::from_millis;
        let half = IdleSetting::parse("500:half:100").unwrap().unwrap();
        assert!(
            !half.worthwhile(&reading(1000, 0, 4000), ms(1)),
            "nothing carved"
        );
        assert!(!half.worthwhile(&reading(1000, 1999, 4000), ms(1)));
        assert!(half.worthwhile(&reading(1000, 2000, 4000), ms(1)));
        let eager = IdleSetting::parse("500:half+grown10:100").unwrap().unwrap();
        assert!(!eager.worthwhile(&reading(100_000, 9_999, 2_400_000), ms(1)));
        assert!(
            eager.worthwhile(&reading(100_000, 10_000, 2_400_000), ms(1)),
            "a tenth grown"
        );
        assert!(
            eager.worthwhile(&reading(100_000_000, 1_200_000, 2_400_000), ms(1)),
            "half the budget"
        );
        // The default: the growth test only where the predicted pause is 10 ms or more.
        let ruled = IdleSetting::DEFAULT;
        assert!(
            !ruled.worthwhile(&reading(100_000, 10_000, 2_400_000), ms(1)),
            "a small heap's growth does not pay"
        );
        assert!(ruled.worthwhile(&reading(100_000, 10_000, 2_400_000), ms(10)));
        assert!(
            ruled.worthwhile(&reading(100_000_000, 1_200_000, 2_400_000), ms(1)),
            "half the budget whatever the pause"
        );
        let grown = IdleSetting::parse("500:grown10:100").unwrap().unwrap();
        assert!(!grown.worthwhile(&reading(100_000_000, 1_200_000, 2_400_000), ms(1)));
        assert!(grown.worthwhile(&reading(10_000_000, 1_000_000, 2_400_000), ms(1)));
    }

    #[test]
    fn the_prediction_reads_idle_rates_then_any_then_the_fallback() {
        let sched =
            Scheduler::new(Mode::Reference { seed: 1 }).with_idle(Some(IdleSetting::DEFAULT));
        // Before any collection: the idle-copy default for the threads (the review's S3).
        let mut none = reading(1_000_000, 0, 0);
        none.last_live_words = 0;
        none.collections = 0;
        assert_eq!(
            sched.idle_ps_per_word(&none),
            330,
            "2.64 ns over eight threads"
        );
        none.copy_threads = 1;
        assert_eq!(sched.idle_ps_per_word(&none), IDLE_COPY_PS_AT_ONE_THREAD);
        // A slower collection of any cause (an in-request copy, 500 ps a word): the default stands
        // until the first idle collection.
        let mut any = reading(1_000_000, 0, 0);
        assert_eq!(sched.idle_ps_per_word(&any), 330);
        assert_eq!(
            IdleSetting::predicted(&any, 330),
            Duration::from_micros(330)
        );
        // The idle collections' median of the last three replaces the default.
        sched.note_idle_pause(Duration::from_micros(450), 1_000_000);
        assert_eq!(sched.idle_ps_per_word(&any), 450);
        sched.note_idle_pause(Duration::from_micros(900), 1_000_000);
        sched.note_idle_pause(Duration::from_micros(470), 1_000_000);
        assert_eq!(
            sched.idle_ps_per_word(&any),
            470,
            "the median; the 500 seen is more"
        );
        sched.note_idle_pause(Duration::from_micros(100), 1_000_000);
        // 100, 900, 470 (the 450 overwritten): 470.
        assert_eq!(sched.idle_ps_per_word(&any), 470);
        // Idle rates read under a load that passed: the fastest collection seen pulls them down.
        for _ in 0..3 {
            sched.note_idle_pause(Duration::from_millis(9), 1_000_000);
        }
        assert_eq!(sched.idle_ps_per_word(&any), 500, "the fastest seen");
        any.collections = 2;
        any.last_pause = Duration::from_micros(200);
        assert_eq!(sched.idle_ps_per_word(&any), 200);
        // A slower one after it does not raise it: the fastest of the last three.
        any.collections = 3;
        any.last_pause = Duration::from_micros(900);
        assert_eq!(sched.idle_ps_per_word(&any), 200);
    }

    #[test]
    fn a_gap_is_due_after_t_and_decided_once() {
        let setting = IdleSetting::parse("20:half:100:0").unwrap();
        let sched = Scheduler::new(Mode::Parallel { workers: 2 }).with_idle(setting);
        let (w0, w1) = (WorkerId(0), WorkerId(1));
        sched.note_pick(w0, true);
        assert_eq!(sched.idle_due(), None, "busy");
        sched.note_pick(w1, true);
        sched.note_pick(w0, false);
        assert_eq!(sched.idle_due(), None, "one worker still busy");
        let began = Instant::now();
        sched.note_pick(w1, false);
        let early = sched.idle_due();
        before(began, 20, early.is_none(), "quiet, but not for T");
        std::thread::sleep(Duration::from_millis(25));
        let due = sched.idle_due().expect("due after T");
        assert_eq!(due.kind, IdleKind::Collect);
        assert!(due.quiet_for >= Duration::from_millis(20));
        assert!(sched.claim_idle(due));
        assert!(!sched.claim_idle(due), "one claim a gap");
        assert_eq!(sched.idle_due(), None, "decided");
        // Put off: the gap given back and due again.
        sched.release_idle(due);
        let again = sched.idle_due().expect("due again");
        assert!(sched.claim_idle(again));
        // An idle worker's wakes are no work: still decided, nothing due.
        sched.note_pick(w0, false);
        assert_eq!(sched.idle_due(), None);
        // Busy again: a new gap, due after T.
        let began = Instant::now();
        sched.note_pick(w0, true);
        sched.note_pick(w0, false);
        let early = sched.idle_due();
        before(began, 20, early.is_none(), "a new gap, but not for T");
        std::thread::sleep(Duration::from_millis(25));
        let next = sched.idle_due().expect("the next gap");
        assert!(next.gap > due.gap);
        // A worker turned busy after the look: the claim fails.
        sched.note_pick(w1, true);
        assert!(!sched.claim_idle(next));
        assert!(!sched.still_quiet(next.gap));
    }

    #[test]
    fn a_request_in_progress_keeps_the_image_busy() {
        let setting = IdleSetting::parse("20:half:100:0").unwrap();
        let sched = Scheduler::new(Mode::Reference { seed: 1 }).with_idle(setting);
        sched.note_pick(WorkerId(0), true);
        sched.note_pick(WorkerId(0), false);
        sched.set_requests_in_progress(1);
        std::thread::sleep(Duration::from_millis(25));
        assert_eq!(sched.idle_due(), None, "a request in progress");
        let ended = Instant::now();
        sched.set_requests_in_progress(0);
        let early = sched.idle_due();
        before(
            ended,
            20,
            early.is_none(),
            "the quiet counts from the request's end",
        );
        std::thread::sleep(Duration::from_millis(25));
        assert!(sched.idle_due().is_some());
    }

    #[test]
    fn the_backstop_is_due_after_its_own_quiet_once_the_gap_was_decided() {
        let sched = Scheduler::new(Mode::Reference { seed: 1 }).with_idle(Some(IdleSetting {
            quiet: Duration::from_millis(5),
            backstop: Some(Duration::from_millis(40)),
            ..IdleSetting::DEFAULT
        }));
        let began = Instant::now();
        sched.note_pick(WorkerId(0), true);
        sched.note_pick(WorkerId(0), false);
        std::thread::sleep(Duration::from_millis(10));
        let due = sched.idle_due().unwrap();
        assert_eq!(due.kind, IdleKind::Collect);
        assert!(sched.claim_idle(due));
        let early = sched.idle_due();
        before(began, 40, early.is_none(), "the backstop's quiet not yet");
        std::thread::sleep(Duration::from_millis(40));
        let backstop = sched.idle_due().unwrap();
        assert_eq!(backstop.kind, IdleKind::Backstop);
        assert_eq!(backstop.gap, due.gap);
        assert!(sched.claim_idle(backstop));
        assert_eq!(sched.idle_due(), None, "once a gap");
        let mut wanted = reading(1, 0, 0);
        assert!(!IdleSetting::backstop_wanted(&wanted));
        wanted.idle_touched_words = BACKSTOP_WORDS;
        assert!(IdleSetting::backstop_wanted(&wanted));
        wanted.compacts = false;
        assert!(
            !IdleSetting::backstop_wanted(&wanted),
            "never gives nothing back"
        );
    }

    /// A wake queued, or a sleep's deadline passed, during a stop is a process that waited for it.
    #[test]
    fn a_wake_or_a_deadline_during_the_stop_is_a_wait() {
        use mt_authority::{AuthorityContext, RegionId, SubdivisionId};
        use mt_core::{Oop, Pid, PoolId};
        use mt_process::{Process, WaitReason};
        let process = |pid: u64| {
            Box::new(Process::new(
                pid,
                Oop::NULL,
                AuthorityContext::new(pid, RegionId(1), SubdivisionId(3)),
            ))
        };
        let sched = Scheduler::new(Mode::Reference { seed: 1 })
            .with_clock(crate::Clock::Monotonic)
            .with_idle(IdleSetting::parse("1:half:100:0").unwrap());
        std::thread::sleep(Duration::from_millis(2));
        let gap = sched.idle_due().expect("quiet").gap;
        assert!(!sched.idle_waited(gap), "nothing runnable, no timer");
        let pid = Pid(sched.next_pid().unwrap());
        sched.spawn(process(pid.0), 1, PoolId::DEFAULT);
        assert!(sched.idle_waited(gap), "a process queued");
        assert_eq!(sched.pick(WorkerId(0)), Some(pid));
        let taken = sched.take(pid).unwrap();
        let parked = Instant::now();
        sched.park(pid, taken, WaitReason::Sleep(sched.deadline_in(20)));
        let waited = sched.idle_waited(gap);
        before(parked, 20, !waited, "its sleep not yet over");
        std::thread::sleep(Duration::from_millis(25));
        assert!(
            sched.idle_waited(gap),
            "its deadline passed: it waits for the stop"
        );
        // The review's nit 3: a worker that took a process after the last look is busy by the
        // stop, and its process waits for it.
        let fresh = Scheduler::new(Mode::Reference { seed: 1 })
            .with_idle(IdleSetting::parse("1:half:100:0").unwrap());
        std::thread::sleep(Duration::from_millis(2));
        let gap = fresh.idle_due().expect("quiet").gap;
        assert!(!fresh.idle_waited(gap));
        fresh.note_pick(WorkerId(0), true);
        assert!(fresh.idle_waited(gap), "a worker turned busy");
    }

    /// The review's S1: the backstop's quiet runs across the gaps of a periodic wake that
    /// allocates nothing, and restarts at every gap that followed allocation or a request.
    #[test]
    fn the_backstops_quiet_runs_across_wakes_that_allocate_nothing() {
        let setting = IdleSetting {
            quiet: Duration::from_millis(1),
            backstop: Some(Duration::from_millis(200)),
            ..IdleSetting::DEFAULT
        };
        // Gaps of about 10 ms, each decided once; the reading's words move by `allocates` a gap.
        let run = |allocates: usize, requests: bool| {
            let sched = Scheduler::new(Mode::Reference { seed: 1 }).with_idle(Some(setting));
            let started = Instant::now();
            let mut words = 1000;
            for _ in 0..60 {
                let gap = Instant::now();
                sched.note_pick(WorkerId(0), true);
                if requests {
                    sched.set_requests_in_progress(1);
                    sched.set_requests_in_progress(0);
                }
                sched.note_pick(WorkerId(0), false);
                std::thread::sleep(Duration::from_millis(10));
                words += allocates;
                let mut read = reading(100_000, words, 2_400_000);
                read.allocated_words = words;
                if let Some(due) = sched.idle_due()
                    && due.kind == IdleKind::Collect
                {
                    assert!(sched.claim_idle(due));
                    sched.note_activity(&read);
                }
                if let Some(due) = sched.idle_due()
                    && due.kind == IdleKind::Backstop
                    // On a busy machine one gap alone may last as long, whatever happens in it.
                    && (allocates == 0 && !requests || gap.elapsed() < Duration::from_millis(200))
                {
                    return Some((started.elapsed(), due.quiet_for));
                }
            }
            None
        };
        let (after, quiet) = run(0, false).expect("the backstop comes due across the wakes");
        assert!(quiet >= Duration::from_millis(200), "{quiet:?}");
        assert!(after >= Duration::from_millis(200), "{after:?}");
        assert_eq!(
            run(100, false),
            None,
            "every gap allocated: the clock restarts"
        );
        assert_eq!(
            run(0, true),
            None,
            "a request in every gap: the clock restarts"
        );
    }

    #[test]
    fn off_keeps_nothing() {
        let sched = Scheduler::new(Mode::Reference { seed: 1 });
        assert_eq!(sched.idle_setting(), None);
        sched.note_pick(WorkerId(0), true);
        sched.set_requests_in_progress(3);
        assert_eq!(sched.idle_due(), None);
        assert_eq!(sched.idle_report(), IdleReport::default());
    }

    #[test]
    fn the_report_counts_outcomes() {
        let sched =
            Scheduler::new(Mode::Reference { seed: 1 }).with_idle(Some(IdleSetting::DEFAULT));
        sched.note_idle(IdleOutcome::Collected {
            predicted: Duration::from_micros(400),
            actual: Duration::from_micros(450),
            waited: true,
        });
        sched.note_idle(IdleOutcome::Unworthy);
        sched.note_idle(IdleOutcome::Deferred);
        sched.note_idle(IdleOutcome::Backstopped {
            actual: Duration::from_millis(3),
            waited: false,
        });
        let report = sched.idle_report();
        assert_eq!(report.collections, 1);
        assert_eq!(report.waits, 1);
        assert_eq!(report.unworthy, 1);
        assert_eq!(report.deferred, 1);
        assert_eq!(report.backstops, 1);
        assert_eq!(report.last_actual, Duration::from_micros(450));
    }
}
