//! **The count-up prelude** (ADR-032 D.4, D.5, D.6; the owner's decisions D94 to D97; slice
//! WS-R1P.4): at every start of a session, in its start-up path, the copy threads' count is
//! counted up on a scratch heap of the session's own, within its budget, and nothing of it is kept
//! between starts.
//!
//! The owner, 2026-11-11 23:47: "Tune-in should be a simple count-up of cores, eventually pinned
//! to chiplets. This should not take more than some ms and prelude is not critical." And 23:51:
//! "Tune-up should also determine the minimum memory size needed to improve with parallel copy
//! (overhead break-even). This should avoid the cache problem." And 2026-11-12 06:00 (D95): "I did
//! not really fix a floor of 15 threads. What I said was that determining the minimum size for
//! applying any paralellism needs to be determined first and the spin-up has to happen with that
//! size. If this is really 64 KiB on the Mac than we may need to refine: a value beyond the cache
//! size." And 06:03: "We can raise the budet for the tune-in to 10ms. No problem." And 2026-11-13
//! (D96): "We should keep the tune-in in the start-up path." And (D97): "A tune-in of 100 ms would
//! still be acceptable (anyway program intialization may still take much longer on the
//! application side)."
//!
//! - **The scratch heap**: two semispaces apart from the program's, at a base of their own,
//!   holding a synthetic graph built here — trees of about 80 small pointer objects of 2 to 8
//!   slots, each with [`PAGES_PER_TREE`] pages of 1 000 slots among its leaves, a page referring
//!   to the trees before it every [`PAGE_REF_STRIDE`]th slot (the mix a judgement, D.4; most of
//!   the words in pages, which build fast), the trees' roots the heap's roots —, grown as the
//!   steps need. **Its salt** (the owner's decision D105, 2026-11-14; slice WS-R1P.7): a share
//!   of its words, [`SALT_PERMILLE`] per mille, in very small pointer objects of 0 to
//!   [`SALT_MAX_SLOTS`] slots, allocated between the trees' pages and leaves and hung in the
//!   pages' free slots, so that the graph holds many small objects scattered in address order as
//!   a real heap does (D105: "My suggestion is to scatter in a significant number of very small
//!   objects as "salt" and have a look if that works for Linux and Windows as well."); a
//!   measuring build sets the share at run time (the feature `count-up-knobs`, named
//!   `count-up-salt` until slice WS-R1P.8; `MANYTALK_COUNT_UP_SALT`; never shipped). Its copies
//!   are the shipped copy's, the job of `gc_par`, at the thread count asked; their time is the
//!   collection's pause as `GcStats` reads it, their words the words copied. Before a sweep size's first timed copy, and before the knee's first step, the idle
//!   semispace's pages are touched (the heap's own `Space::touch`, within the budget), so that no
//!   timed copy pays first touch (the review's n4, 2026-11-13). On Linux
//!   both semispaces are advised for huge pages when the scratch heap is made, before anything
//!   touches them (`Space::advise_huge_pages`; D97), so that the graph and the copies beyond the
//!   cache take a fault a 2 MiB page rather than a 4 KiB one, and its release is cheaper too.
//! - **Its memory is bounded** (the integrator's ruling of 2026-11-13 on the review's M1): the
//!   scratch's touched footprint over both semispaces ([`footprint_bytes`]) stays under the
//!   session's own heap ceiling ([`CountUpPlan::ceiling_bytes`]), and the knee's copy is at most
//!   [`MAX_KNEE_COPY_BYTES`] (256 MiB). A copy beyond the cache that does not fit under either
//!   bound is not made: the sweep runs alone if its own scratch fits, and the knee is D.6's count
//!   ([`Ended::Memory`]); a sweep that does not fit runs nothing.
//! - **First the break-even V₀** (D95: "determined first"): sizes from [`SWEEP_FIRST_WORDS`]
//!   (64 KiB) doubling to [`SWEEP_LAST_WORDS`] (4 MiB), each copied [`V0_RUNS`] times at one and at
//!   two threads, interleaved, the median of each kept; the first size where two beat one by more
//!   than [`BREAK_EVEN_GAIN`] (10 %) is V₀. A sweep that reaches 4 MiB without a winner sets V₀ to
//!   4 MiB and the knee to 1.
//! - **Then the knee, on a copy beyond the cache** (D95: "the spin-up has to happen with that
//!   size ... a value beyond the cache size"): the count-up's scratch is max(V₀, the largest cache
//!   the machine reports and a quarter more: [`beyond_cache_words`]), so that the copy's two
//!   semispaces cannot stay in the caches and the knee reflects memory, not cache (a measuring
//!   build sets a whole multiple of that copy at run time, `MANYTALK_COUNT_UP_KNEE_TIMES`, cut at
//!   [`MAX_KNEE_COPY_BYTES`] and the ceiling: [`CountUpPlan::knee_words`]; slice WS-R1P.8's
//!   reading of whether the copy is too short for 15 threads; never shipped; and a measuring
//!   build sets the pages' reference stride, `MANYTALK_COUNT_UP_REF_STRIDE`, the integrator's
//!   second hypothesis of 2026-11-14, that the copy's references per word decide; and a
//!   measuring build gives the scratch heap a `nil` of its own, `MANYTALK_COUNT_UP_NIL`, so that
//!   its empty slots refer to it as a real heap's do, the third; on the release machine none of
//!   the three made the step of 15 faster than eight's, nor did the marginal rate between two
//!   lengths: `benches/RESULTS.md`, slice WS-R1P.8's section). Its steps
//!   double from two threads ([`CountUpPlan::for_machine`]: 2, 4, 8, … and the cap), two being the
//!   baseline since V₀ found two beating one on a smaller copy; a step gains when its rate (words
//!   copied per ms) passes the best so far by at least [`KNEE_GAIN`] (5 %), and the count-up stops
//!   at the first step that does not, at the cap, or at the budget. A step creates its copy
//!   threads when the count-up reaches it (placed as the pool says, D.3); those of the count
//!   chosen stay as the session's copy threads (B.4), the others end.
//! - **The budget** ([`BUDGET`], 100 ms of wall time from the heap's creation, threads included;
//!   D97): looked at before each sweep size and each step and while the graph grows; the count-up
//!   takes the last step that gained, and D.6's count when the budget ran out before the knee's
//!   first step (the integrator's ruling of 2026-11-13). One run a step past the sweep, no
//!   repetition (D.4).
//! - **The floor and cap** (D.6): the knee is held between them, the floor 1 and the cap the cores
//!   available less one, until the grids of WS-P9.1 and WS-P9.2 read otherwise (no fixed floor:
//!   D95 withdrew D94 question 5's 15).
//! - **D.6's count** ([`CountUpPlan::fallback`], the processors less one within 1 and 16, placed
//!   `spread` by the session) is the knee where the count-up cannot count
//!   ([`CountUp::falls_back`]): one core ([`Ended::OneCore`]), its scratch heap refused
//!   ([`Ended::Refused`]), the copy beyond the cache over the bounds ([`Ended::Memory`]), or the
//!   budget spent before the knee's first step ([`Ended::Budget`] without a step).
//!
//! **Each collection's count** then follows the volume it expects to copy, the previous copy's
//! live words L: one thread below V₀, min(knee, ⌊L ÷ V₀⌋) above it (`HeapConfig::copy_threads` the
//! knee, `HeapConfig::copy_break_even_words` V₀; `SharedHeap::collection_threads`).
//!
//! **Online, observation only** (D.5): every full collection over [`OBSERVED_LIVE_WORDS`] (64 MiB)
//! live is compared with the count-up's rate at the threads that copied it, its slowdown —
//! observed nanoseconds per live word over the count-up's — recorded in `GcStats` and reported by
//! `RuntimeDiagnostics copyThreads` and `gc-log`. Nothing changes during the run and nothing
//! persists. The mismatch flag is at least 4 of the last 8 observed collections past
//! [`OBSERVER_FACTOR`], 2.5 times, the release machine's reading (WS-P9.1); a count chosen too
//! low reads as on time, which only the grids of WS-P9.1 and WS-P9.2 see.
//!
//! **The probe, measuring build only** (the owner's decision D108; slice WS-R1P.9; `GcProbe`):
//! in the measuring build `count-up-knobs` under `MANYTALK_GC_PROBE=1` the observed collections
//! try the count-up's next step and keep it where it copies at least [`KNEE_GAIN`] faster per
//! live word — D.5's observation-only rule set aside for that check alone; the shipped build
//! compiles none of it.

use std::sync::Arc;
use std::time::{Duration, Instant};

use mt_core::{Branch, ClassIndex, Format, Oop, WorkerId};

use crate::gc::Cause;
use crate::gc_par::CopyPool;
use crate::{AllocRequest, ClassRecord, GcStats, Heap, HeapConfig, RootSet, SPACE_STRIDE};

/// The count-up's budget of wall time: 100 ms (the owner's decision D97, 2026-11-13: "A tune-in of
/// 100 ms would still be acceptable (anyway program intialization may still take much longer on
/// the application side)."), so that the count-up ends by its knee on the Threadripper machines
/// too. ADR-032 D.4's "some ms" was 5 ms, then 10 ms by the owner's word of 2026-11-12 06:03 (D95).
pub const BUDGET: Duration = Duration::from_millis(100);

/// **The salt's share of the scratch graph's words, in per mille** (the owner's decision D105,
/// 2026-11-14; ADR-032 D.4's amendment of slice WS-R1P.7): the words of the very small pointer
/// objects ([`SALT_MAX_SLOTS`]) scattered among the graph's trees and pages, over the graph's
/// words, the salt's included. **0, the graph as built by slice WS-R1P.4**, until the readings
/// decide (D105: "and have a look if that works for Linux and Windows as well"; D102's principle:
/// no share fixed a priori): the release machine's readings of slice WS-R1P.7 and the Linux and
/// Windows machines' of slice WS-P9.2 read the salted shares beside it with the measuring knob
/// (the feature `count-up-knobs`, `count-up-salt` until slice WS-R1P.8; `benches/RESULTS.md`,
/// "The count-up's salt on the release machine"). At most [`MAX_SALT_PERMILLE`].
///
/// **The release machine's readings** (slice WS-R1P.7, 2026-11-14): at 100, 250 and 500 per mille
/// the session's count-up chose a knee of 15 in 1, 6 and 32 of 100 starts, against 11 at 0; no
/// share brought the choice within 10 % of the grid's best on rung 10 (question 5), the 1 GiB churn
/// failed D92's 50 ms at every share, rung 11 read as at 0, and the count-up took 13.4, 15.5 and
/// 18.6 ms against 11.5 (the graph's building 3.0, 4.3 and 6.1 ms against 2.2). The step of 15 was
/// no faster than the step of eight at any share on the knee's copy of about a millisecond, where
/// rung 10's heaps copy 1.24 to 1.46 times faster at 15: an observation, not a root cause.
pub const SALT_PERMILLE: u32 = 0;

/// The most slots a salt object has: 0 to 3, uniformly, so two to five words with the header
/// (slice WS-R1P.7, a judgement after the brief's "say 0 to 3 slots"): the sizes of a real heap's
/// smallest pointer objects — an empty collection's, an `Association`'s or a `Point`'s two, a
/// `Fraction`'s or an `Interval`'s three —, each the copy's whole per-object work (its header
/// read, its words carved and copied, its forwarding installed, its slots scanned) for a few
/// words. Its slots are `nil`, as rung 10's retained Arrays' are and as a `Point`'s
/// SmallIntegers are to the copy: read and not followed.
pub const SALT_MAX_SLOTS: usize = 3;

/// The largest salt share a plan may ask, 700 per mille: the free slots of a tree's pages, 984 a
/// page, hold the salt of its words with a fifth to spare at that share (about 3 050 objects of
/// 3 936 slots; slice WS-R1P.7).
pub const MAX_SALT_PERMILLE: u32 = 700;

/// The measuring knob's variable (ADR-032 D.4's amendment of slice WS-R1P.7; the measuring
/// feature `count-up-knobs`, `count-up-salt` until slice WS-R1P.8, never shipped): `MANYTALK_COUNT_UP_SALT=<per mille>`, 0 to
/// [`MAX_SALT_PERMILLE`], sets [`CountUpPlan::salt_permille`] for every plan
/// [`CountUpPlan::for_machine`] makes — the session's and the bench's own count-up —, so that the
/// salted shares are read on a machine without rebuilding. A malformed value stops the start.
#[cfg(any(test, feature = "count-up-knobs"))]
pub const SALT_KNOB: &str = "MANYTALK_COUNT_UP_SALT";

/// The knob's value read: a per mille from 0 to [`MAX_SALT_PERMILLE`].
#[cfg(any(test, feature = "count-up-knobs"))]
fn parse_salt(text: &str) -> Result<u32, String> {
    match text.trim().parse::<u32>() {
        Ok(permille) if permille <= MAX_SALT_PERMILLE => Ok(permille),
        _ => Err(format!(
            "{SALT_KNOB} is a per mille of the scratch graph's words from 0 to \
             {MAX_SALT_PERMILLE}, not {text:?}"
        )),
    }
}

/// The salt's share a plan starts with: [`SALT_PERMILLE`]; in the measuring build
/// `count-up-knobs` the knob's (`MANYTALK_COUNT_UP_SALT`) where it is set.
fn salt_permille() -> u32 {
    #[cfg(feature = "count-up-knobs")]
    if let Some(text) = std::env::var_os(SALT_KNOB) {
        return parse_salt(&text.to_string_lossy()).unwrap_or_else(|error| panic!("{error}"));
    }
    SALT_PERMILLE
}

/// The largest whole multiple of the knee copy's size as built that a plan may ask (slice
/// WS-R1P.8; [`CountUpPlan::knee_times`]): 16, past the [`MAX_KNEE_COPY_BYTES`] cut on every
/// machine whose copy as built is 16 MiB or more (the release machine's 20 MiB, the Threadripper
/// machines' 40 MiB). A measuring bound, no shipped size: a shipped plan's multiple is 1.
pub const MAX_KNEE_TIMES: u32 = 16;

/// **The measuring knob of the knee copy's length** (slice WS-R1P.8, after the owner's decision
/// D105; ADR-032 D.4 and its note of 2026-11-14; the measuring feature `count-up-knobs`, never
/// shipped): `MANYTALK_COUNT_UP_KNEE_TIMES=<n>`, a whole multiple from 1 to [`MAX_KNEE_TIMES`],
/// sets [`CountUpPlan::knee_times`] for every plan [`CountUpPlan::for_machine`] makes — the
/// session's and the bench's own count-up —, so that the knee is counted on `n` times the copy as
/// built ([`beyond_cache_words`], unchanged) on a machine without rebuilding: the reading of
/// whether a fixed cost per copy hides 15 threads' gain on the copy as built. The copy asked is
/// cut at [`MAX_KNEE_COPY_BYTES`] and at the session's ceiling, never lifted past either
/// ([`CountUpPlan::knee_words`]); the budget ([`BUDGET`]) and the knee's rule ([`KNEE_GAIN`]) are
/// unchanged. A malformed value stops the start.
#[cfg(any(test, feature = "count-up-knobs"))]
pub const KNEE_TIMES_KNOB: &str = "MANYTALK_COUNT_UP_KNEE_TIMES";

/// The knee knob's value read: a whole multiple from 1 to [`MAX_KNEE_TIMES`].
#[cfg(any(test, feature = "count-up-knobs"))]
fn parse_knee_times(text: &str) -> Result<u32, String> {
    match text.trim().parse::<u32>() {
        Ok(times) if (1..=MAX_KNEE_TIMES).contains(&times) => Ok(times),
        _ => Err(format!(
            "{KNEE_TIMES_KNOB} is a whole multiple of the count-up's knee copy from 1 to \
             {MAX_KNEE_TIMES}, not {text:?}"
        )),
    }
}

/// The knee copy's multiple a plan starts with: 1, the copy as built; in the measuring build
/// `count-up-knobs` the knob's (`MANYTALK_COUNT_UP_KNEE_TIMES`) where it is set.
fn knee_times() -> u32 {
    #[cfg(feature = "count-up-knobs")]
    if let Some(text) = std::env::var_os(KNEE_TIMES_KNOB) {
        return parse_knee_times(&text.to_string_lossy()).unwrap_or_else(|error| panic!("{error}"));
    }
    1
}

/// **The measuring knob of the pages' reference stride** (slice WS-R1P.8, the integrator's second
/// hypothesis of 2026-11-14: rung 10's copy scales to 15 threads because of the references it
/// traces and forwards, which the scratch's pages hold one slot in [`PAGE_REF_STRIDE`]; the
/// measuring feature `count-up-knobs`, never shipped): `MANYTALK_COUNT_UP_REF_STRIDE=<k>`, a
/// divisor of [`PAGE_REF_STRIDE`] (1, 2, 4, 8, 16, 32 or 64), sets [`CountUpPlan::ref_stride`]
/// for every plan [`CountUpPlan::for_machine`] makes: a page refers to an earlier tree every
/// `k`th slot. The slots of the stride as built keep their references, drawn as built, and the
/// others are drawn from a generator of their own, so that every stride builds the same objects
/// as the graph as built and only adds references to them. Not combined with a salt share above
/// 0, whose objects hang in the slots the stride leaves free: such a start stops, as a malformed
/// value does.
#[cfg(any(test, feature = "count-up-knobs"))]
pub const REF_STRIDE_KNOB: &str = "MANYTALK_COUNT_UP_REF_STRIDE";

/// The stride knob's value read: a divisor of [`PAGE_REF_STRIDE`].
#[cfg(any(test, feature = "count-up-knobs"))]
fn parse_ref_stride(text: &str) -> Result<usize, String> {
    match text.trim().parse::<usize>() {
        Ok(k) if k >= 1 && PAGE_REF_STRIDE.is_multiple_of(k) => Ok(k),
        _ => Err(format!(
            "{REF_STRIDE_KNOB} is a divisor of {PAGE_REF_STRIDE}, the pages' reference stride \
             as built, not {text:?}"
        )),
    }
}

/// The pages' reference stride a plan starts with: [`PAGE_REF_STRIDE`]; in the measuring build
/// `count-up-knobs` the knob's (`MANYTALK_COUNT_UP_REF_STRIDE`) where it is set, refused beside a
/// salt share above 0.
fn ref_stride(salt_permille: u32) -> usize {
    #[cfg(feature = "count-up-knobs")]
    if let Some(text) = std::env::var_os(REF_STRIDE_KNOB) {
        let k = parse_ref_stride(&text.to_string_lossy()).unwrap_or_else(|error| panic!("{error}"));
        assert!(
            k == PAGE_REF_STRIDE || salt_permille == 0,
            "{REF_STRIDE_KNOB} {k} is not combined with a salt share above 0 ({salt_permille})"
        );
        return k;
    }
    let _ = salt_permille;
    PAGE_REF_STRIDE
}

/// **The measuring knob of the scratch's `nil`** (slice WS-R1P.8, the integrator's third
/// hypothesis of 2026-11-14: a real heap's empty slots refer to `nil`, each forwarded by the copy
/// one slot at a time, where the scratch's are null words that `fwd` passes without a load; the
/// measuring feature `count-up-knobs`, never shipped): `MANYTALK_COUNT_UP_NIL=1` sets
/// [`CountUpPlan::nil_stand_in`] for every plan [`CountUpPlan::for_machine`] makes: before its
/// graph the scratch heap allocates one empty pointer object and installs it as its own `nil`
/// (`SharedHeap::set_nil`), so that the allocator fills every pointer slot with it as it fills a
/// real heap's, and the collection forwards it first as a root and each slot holding it through
/// `fwd` as a real heap's `nil`; the graph's objects, draws and links are those as built. `0` or
/// unset: none, the slots null as built.
#[cfg(any(test, feature = "count-up-knobs"))]
pub const NIL_KNOB: &str = "MANYTALK_COUNT_UP_NIL";

/// **The test knob that fixes V₀** (slice WS-K88; read by every build, by `manytalk`'s session
/// alone): `MANYTALK_COUNT_UP_BREAK_EVEN=<words>`, from [`SWEEP_FIRST_WORDS`] to
/// [`SWEEP_LAST_WORDS`], sets [`CountUpPlan::break_even_words`]: the sweep is not run and the knee
/// is counted beyond the cache as after a sweep that found that V₀. For the tests of the knee's part
/// (`crates/manytalk/tests/run.rs`: a ceiling too small for the knee's copy ends the count-up at
/// [`Ended::Memory`]), which a sweep left to the machine reached only where two threads beat one by
/// 10 % that day — on the administrator's Windows machine at `opt-level` 1 beside the binary's
/// other tests, no size did (WS-AVW, 1 run in 3), and [`Ended::NoBreakEven`] came first. Not a
/// tuning: `--gc-threads` is the override for a start (D107).
pub const BREAK_EVEN_KNOB: &str = "MANYTALK_COUNT_UP_BREAK_EVEN";

/// The `nil` knob's value read: `0` or `1`.
#[cfg(any(test, feature = "count-up-knobs"))]
fn parse_nil(text: &str) -> Result<bool, String> {
    match text.trim() {
        "0" => Ok(false),
        "1" => Ok(true),
        _ => Err(format!("{NIL_KNOB} is 0 or 1, not {text:?}")),
    }
}

/// Whether a plan's scratch heap starts with a `nil` of its own: no, as built; in the measuring
/// build `count-up-knobs` the knob's (`MANYTALK_COUNT_UP_NIL`) where it is set.
fn nil_stand_in() -> bool {
    #[cfg(feature = "count-up-knobs")]
    if let Some(text) = std::env::var_os(NIL_KNOB) {
        return parse_nil(&text.to_string_lossy()).unwrap_or_else(|error| panic!("{error}"));
    }
    false
}

/// The sweep's first size: 64 KiB (D.4).
pub const SWEEP_FIRST_WORDS: usize = (64 << 10) / 8;

/// The sweep's last size: 4 MiB (D.4: "a sweep that reaches 4 MiB without a winner sets V₀ to
/// 4 MiB and k to 1").
pub const SWEEP_LAST_WORDS: usize = (4 << 20) / 8;

/// The runs of each sweep size and thread count, interleaved, the median kept (slice WS-R1P.4,
/// D95's re-examination: one run a size let a slow first copy decide).
pub const V0_RUNS: usize = 3;

/// The cache size assumed where the machine reports none: 32 MiB, an L3 slice of the
/// Threadripper machines and twice the release machine's performance cluster's L2 (a judgement).
pub const UNKNOWN_CACHE_BYTES: u64 = 32 << 20;

/// The count-up's copy size beyond a cache of `cache_bytes` (D95): the cache and a quarter more,
/// in words, so that the copy's two semispaces — two and a half times the cache — cannot stay in
/// it (a judgement); [`UNKNOWN_CACHE_BYTES`] where none is reported.
pub fn beyond_cache_words(cache_bytes: Option<u64>) -> usize {
    let cache = cache_bytes
        .filter(|&b| b > 0)
        .unwrap_or(UNKNOWN_CACHE_BYTES);
    // Saturating: a malformed report stays a number, which the plan's bounds then refuse.
    usize::try_from(cache.saturating_add(cache / 4) / 8).unwrap_or(usize::MAX)
}

/// How much faster two threads must copy a size than one for it to be the break-even: more than
/// 10 % (D.4, a judgement).
pub const BREAK_EVEN_GAIN: f64 = 0.10;

/// How much a step's rate must pass the knee's so far for the step to gain: 5 % (D.4, a
/// judgement).
pub const KNEE_GAIN: f64 = 0.05;

/// The live words above which a full collection is observed (D.5: below 64 MiB the serial steps
/// dominate, A.5).
pub const OBSERVED_LIVE_WORDS: usize = (64 << 20) / 8;

/// The slowdown, in per mille of the count-up's time per live word, past which an observed
/// collection counts against the count-up (D.5): at least 4 of the last 8 observed collections
/// past it is the mismatch `RuntimeDiagnostics copyThreads` and `gc-log` report; nothing changes
/// during a run either way.
///
/// **2 500 per mille (2.5 times), the release machine's reading** (slice WS-P9.1, 2026-11-13;
/// ADR-032 G.1, D.5's amendment; `benches/RESULTS.md`, "The collector's build on the release
/// machine"): on the counted samples at the count-up's choice — rung 10's churn over 128 MiB,
/// 512 MiB and 1 GiB under the build's default, at 15 workers and held — 167 observed
/// collections of the first reading read 549 to 1 854 per mille (p95 1 113; the highest the
/// 128 MiB churn under the reference executor with a knee of 4), and its repeat, kept by the
/// round's rule, with the held heaps 165 collections of 549 to 1 813 (p95 1 163); rung 11's heaps
/// stay below 64 MiB and are not observed. The factor is the highest reading with about a third
/// more, rounded, so that the flag stays silent on every counted sample there. WS-P9.2 checks it
/// on the x86-64 machines and may change it.
///
/// **What it cannot see**: it compares a collection with the count-up's own prediction at the
/// threads that copied it, so a count chosen too low reads as on time. The 1 GiB churn copied by
/// a knee of 8 reads about 1.0 times its prediction and still pauses past D92's 50 ms, where 15
/// threads pass: question 5's grid, not the observer, finds that case.
pub const OBSERVER_FACTOR: Option<u32> = Some(2_500);

/// Each collection's copying threads (ADR-032 D.4): with no break-even volume (`break_even` 0:
/// `--gc-threads`, the library's default) the knee `k`; else one thread while the last copy's live
/// words `live` — without the symbol table's array, which no thread copies
/// (`SharedHeap::note_live`) — lie below V₀, and min(k, ⌊L ÷ V₀⌋) above it, so that every thread
/// has at least a break-even's worth of copying (the rule a judgement).
pub fn per_collection_threads(k: usize, break_even: usize, live: usize) -> usize {
    match break_even {
        0 => k.max(1),
        v0 => (live / v0).clamp(1, k.max(1)),
    }
}

/// One copy of the scratch heap: the threads asked and those that copied, the words copied and the
/// pause.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reading {
    /// The threads the copy was offered, the leader included.
    pub threads: usize,
    /// The threads that copied an object (a seat taken late copies nothing).
    pub joined: usize,
    /// The words copied.
    pub words: u64,
    /// The copy's pause in nanoseconds.
    pub nanos: u64,
}

impl Reading {
    /// Nanoseconds per word copied.
    pub fn ns_per_word(&self) -> f64 {
        self.nanos.max(1) as f64 / self.words.max(1) as f64
    }

    /// Words copied per millisecond.
    pub fn words_per_ms(&self) -> f64 {
        1e6 / self.ns_per_word()
    }
}

/// Why the count-up ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ended {
    /// A step gained less than [`KNEE_GAIN`] over the best before it.
    Knee,
    /// It reached the cap, the cores available less one.
    Cores,
    /// It reached its budget; the last step that gained is the knee, D.6's count when no step was
    /// read.
    Budget,
    /// The sweep found no size up to 4 MiB where two threads beat one: the knee 1, V₀ 4 MiB.
    NoBreakEven,
    /// Nothing to count: one core (the cap below 2); D.6's count.
    OneCore,
    /// The scratch heap refused an allocation; D.6's count.
    Refused,
    /// The copy beyond the cache does not fit under the session's ceiling or
    /// [`MAX_KNEE_COPY_BYTES`] (or the sweep's own scratch does not fit): no knee counted, D.6's
    /// count (the integrator's ruling of 2026-11-13).
    Memory,
}

impl Ended {
    /// The reason's name, for the diagnostics.
    pub fn name(self) -> &'static str {
        match self {
            Ended::Knee => "knee",
            Ended::Cores => "cores",
            Ended::Budget => "budget",
            Ended::NoBreakEven => "noBreakEven",
            Ended::OneCore => "oneCore",
            Ended::Refused => "refused",
            Ended::Memory => "memory",
        }
    }
}

/// What the count-up is to try on this machine (D.4, D.6; D95).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CountUpPlan {
    /// The thread counts of the count-up, ascending from two, the last the cap.
    pub steps: Vec<usize>,
    /// The count-up's copy size in words as built, beyond the machine's caches (D95); the knee's
    /// copy is the larger of [`knee_words`](Self::knee_words) — this size in a shipped plan — and
    /// V₀.
    pub scratch_words: usize,
    /// The wall time it may take.
    pub budget: Duration,
    /// The fewest threads its knee may say (D.6).
    pub floor: usize,
    /// The most threads it counts to (D.6: the cores available less one).
    pub cap: usize,
    /// D.6's count where the count-up cannot count ([`CountUp::falls_back`]): the processors the
    /// process may use less one, within 1 and 16, as `manytalk`'s `default_gc_threads` says.
    pub fallback: usize,
    /// The session's own heap ceiling in bytes, over both semispaces (`--heap-limit`, twice
    /// `--heap-fixed`, else a quarter of the memory or a cgroup's or Job Object's limit), which the
    /// scratch's footprint may not exceed (the integrator's ruling of 2026-11-13).
    pub ceiling_bytes: u64,
    /// The salt's share of the scratch graph's words, per mille (D105; slice WS-R1P.7):
    /// [`SALT_PERMILLE`], or the measuring knob's (`MANYTALK_COUNT_UP_SALT`); held at
    /// [`MAX_SALT_PERMILLE`].
    pub salt_permille: u32,
    /// The knee copy's whole multiple of [`scratch_words`](Self::scratch_words) (slice WS-R1P.8):
    /// **1, the copy as built**, in every shipped build; the measuring knob's
    /// (`MANYTALK_COUNT_UP_KNEE_TIMES`) in the measuring build `count-up-knobs`. Held between 1
    /// and [`MAX_KNEE_TIMES`]; [`knee_words`](Self::knee_words) applies it.
    pub knee_times: u32,
    /// The scratch's pages refer to an earlier tree every this many slots (slice WS-R1P.8):
    /// **[`PAGE_REF_STRIDE`], 64, as built**, in every shipped build; the measuring knob's
    /// (`MANYTALK_COUNT_UP_REF_STRIDE`, a divisor of 64) in the measuring build `count-up-knobs`.
    /// A value that does not divide 64 is taken as 64.
    pub ref_stride: usize,
    /// Whether the scratch heap has a `nil` of its own that its empty slots refer to (slice
    /// WS-R1P.8): **no, as built**, in every shipped build, the empty slots null words; the
    /// measuring knob's (`MANYTALK_COUNT_UP_NIL`) in the measuring build `count-up-knobs`.
    pub nil_stand_in: bool,
    /// **V₀ fixed, the sweep not run** (slice WS-K88): `None` in every plan
    /// [`for_machine`](Self::for_machine) makes; the test knob's words
    /// ([`BREAK_EVEN_KNOB`], read by `manytalk`'s session), within the sweep's sizes, so that a
    /// test reaches the knee's part of the count-up whatever two threads did against one on the
    /// machine that day. The knee is then counted as after a sweep that found V₀ (D.4's order).
    pub break_even_words: Option<usize>,
}

impl CountUpPlan {
    /// The count-up for a machine whose count is capped at `cap` and whose largest cache holds
    /// `cache_bytes` (D.4, D95): steps doubling from two — 2, 4, 8, … — and the cap last, a copy
    /// beyond the cache ([`beyond_cache_words`]), the full budget, the floor 1, D.6's count from
    /// `available_parallelism`, no ceiling (the session sets its own) and the salt's share
    /// ([`SALT_PERMILLE`]; in the measuring build `count-up-knobs` the knob's,
    /// `MANYTALK_COUNT_UP_SALT`), the knee copy's multiple, 1 (in that build the knob's,
    /// `MANYTALK_COUNT_UP_KNEE_TIMES`), and the pages' reference stride, [`PAGE_REF_STRIDE`] (in
    /// that build the knob's, `MANYTALK_COUNT_UP_REF_STRIDE`), and no `nil` of the scratch's own
    /// (in that build the knob's, `MANYTALK_COUNT_UP_NIL`).
    pub fn for_machine(cap: usize, cache_bytes: Option<u64>) -> CountUpPlan {
        let mut steps = Vec::new();
        let mut k = 2;
        while k < cap {
            steps.push(k);
            k *= 2;
        }
        if cap >= 2 {
            steps.push(cap);
        }
        CountUpPlan {
            steps,
            scratch_words: beyond_cache_words(cache_bytes),
            budget: BUDGET,
            floor: 1,
            cap: cap.max(1),
            fallback: std::thread::available_parallelism()
                .map_or(1, |n| n.get())
                .saturating_sub(1)
                .clamp(1, 16),
            ceiling_bytes: u64::MAX,
            salt_permille: salt_permille(),
            knee_times: knee_times(),
            ref_stride: ref_stride(salt_permille()),
            nil_stand_in: nil_stand_in(),
            break_even_words: None,
        }
    }

    /// **The knee's copy in words** (D95; slice WS-R1P.8): [`scratch_words`](Self::scratch_words),
    /// the copy as built, at [`knee_times`](Self::knee_times) 1 — every shipped plan's —;
    /// at a larger multiple, `scratch_words × knee_times` cut to the largest copy of at most
    /// [`MAX_KNEE_COPY_BYTES`] whose footprint fits the ceiling, and never below the copy as built.
    /// So the measuring knob lifts neither bound: a multiple past one is cut to it and the
    /// count-up counts on the cut copy, whose words its steps record; a copy as built that does
    /// not fit stays as built and unfit ([`Ended::Memory`]), at any multiple.
    pub fn knee_words(&self) -> usize {
        let times = self.knee_times.clamp(1, MAX_KNEE_TIMES) as usize;
        if times == 1 {
            return self.scratch_words;
        }
        let cap = usize::try_from(MAX_KNEE_COPY_BYTES / 8).unwrap_or(usize::MAX);
        // The largest copy whose footprint, `footprint_bytes`, fits the ceiling.
        let ceiling = usize::try_from(self.ceiling_bytes / 16)
            .unwrap_or(usize::MAX)
            .saturating_sub(2 * crate::space::CHUNK_WORDS);
        self.scratch_words
            .saturating_mul(times)
            .min(cap)
            .min(ceiling)
            .max(self.scratch_words)
    }

    /// Whether the knee's copy beyond the cache fits (the integrator's ruling of 2026-11-13): at
    /// most [`MAX_KNEE_COPY_BYTES`], its scratch's footprint at most the ceiling. The copy is
    /// [`knee_words`](Self::knee_words), the copy as built in a shipped plan.
    pub fn knee_fits(&self) -> bool {
        let knee = self.knee_words();
        (knee as u64).saturating_mul(8) <= MAX_KNEE_COPY_BYTES
            && footprint_bytes(knee.max(SWEEP_LAST_WORDS)) <= self.ceiling_bytes
    }

    /// Whether the sweep's own scratch, up to [`SWEEP_LAST_WORDS`], fits under the ceiling.
    pub fn sweep_fits(&self) -> bool {
        footprint_bytes(SWEEP_LAST_WORDS) <= self.ceiling_bytes
    }

    /// The copy the scratch heap is made for: the knee's where it fits, else the sweep's last.
    fn copy_words(&self) -> usize {
        if self.knee_fits() {
            self.knee_words().max(SWEEP_LAST_WORDS)
        } else {
            SWEEP_LAST_WORDS
        }
    }
}

/// The most the knee's copy beyond the cache may copy: 256 MiB (the integrator's ruling of
/// 2026-11-13, a judgement), which also keeps a malformed cache report from a semispace past
/// `SPACE_STRIDE`.
pub const MAX_KNEE_COPY_BYTES: u64 = 256 << 20;

/// The scratch heap's touched footprint for a copy of `copy_words`, in bytes: both semispaces,
/// each the copy and its tails (two serial copy chunks), as the session's ceiling counts a heap's
/// memory.
pub fn footprint_bytes(copy_words: usize) -> u64 {
    let tails = 2 * crate::space::CHUNK_WORDS as u64;
    (copy_words as u64)
        .saturating_add(tails)
        .saturating_mul(2 * 8)
}

/// The count-up's result (D.4): the knee and V₀ it chose, every reading, why it ended, its time
/// and the copy threads it kept.
#[derive(Clone, Debug, PartialEq)]
pub struct CountUp {
    /// The threads each collection copies with at most, the leader included: the last step that
    /// gained, held between the floor and the cap; D.6's count where
    /// [`falls_back`](Self::falls_back).
    pub knee: usize,
    /// V₀ in words: the smallest copy two threads did faster than one; the sweep's last size when
    /// none did ([`Ended::NoBreakEven`]); 0 where the sweep found none before it ended otherwise.
    pub break_even_words: usize,
    /// The sweep: each size's median copy at one thread and at two.
    pub sweep: Vec<(Reading, Reading)>,
    /// The count-up's copies beyond the cache, two threads first.
    pub steps: Vec<Reading>,
    /// Why it ended.
    pub ended: Ended,
    /// Its wall time, the scratch heap's creation and the threads' included.
    pub elapsed: Duration,
    /// The copy threads it kept (`knee − 1`).
    pub threads: usize,
    /// The floor and cap it counted within (D.6).
    pub floor: usize,
    /// The cap.
    pub cap: usize,
    /// The scratch graph as it was built (D105; slice WS-R1P.7): its words and objects, the
    /// salt's apart, and its building time; all zero where no graph was built.
    pub graph: Graph,
}

/// The scratch graph as the count-up built it (D.4, D105; slice WS-R1P.7), for the bench's own
/// count-up and the tests: what the salt's share came to and what building it cost.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Graph {
    /// Its live words, headers and the salt's included.
    pub words: usize,
    /// The salt's live words.
    pub salt_words: usize,
    /// Its objects, the salt's included.
    pub objects: u64,
    /// The salt's objects.
    pub salt_objects: u64,
    /// Its slots that hold a reference (slice WS-R1P.8): every slot the building linked — a
    /// page's references to earlier trees, a parent's to its children, a page's to its salt —,
    /// the scratch's other slots being null words, which the copy reads and passes over (a real
    /// heap's empty slots refer to `nil`).
    pub refs: u64,
    /// Its pointer slots, linked or empty (slice WS-R1P.8): with a `nil` of the scratch's own
    /// ([`CountUpPlan::nil_stand_in`]) every one of them holds a reference, `refs` to the graph
    /// and the rest to that `nil`; without one the rest are null words.
    pub slots: u64,
    /// Whether the scratch heap had a `nil` of its own (its object counted in `words` and
    /// `objects`).
    pub nil: bool,
    /// The wall time spent allocating and linking it (its trees, pages and salt), within the
    /// count-up's; its touches and copies apart.
    pub built: Duration,
}

impl CountUp {
    /// Whether the knee is D.6's count rather than counted (the integrator's ruling of 2026-11-13;
    /// D.6): one core, a refused scratch heap, a copy beyond the cache over the bounds, or the
    /// budget spent before the knee's first step. The count-up then keeps no copy thread, and the
    /// session places D.6's count `spread` on a pool of its own.
    pub fn falls_back(&self) -> bool {
        match self.ended {
            Ended::OneCore | Ended::Refused | Ended::Memory => true,
            Ended::Budget => self.steps.is_empty(),
            Ended::Knee | Ended::Cores | Ended::NoBreakEven => false,
        }
    }

    /// The count-up's time per word at `threads`: the reading of the most threads not above it,
    /// the first step (two threads) for fewer; `None` without a step.
    pub fn ns_per_word(&self, threads: usize) -> Option<f64> {
        self.steps
            .iter()
            .filter(|r| r.threads <= threads.max(1))
            .max_by_key(|r| r.threads)
            .or_else(|| self.steps.first())
            .map(Reading::ns_per_word)
    }
}

/// What the decision reads (a scratch heap, or the tests' synthetic timings).
pub(crate) trait Probe {
    /// Grows the scratch graph to at least `words` live words and touches the idle semispace's
    /// pages for its copy; [`Ended::Refused`] when the scratch heap refuses an allocation,
    /// [`Ended::Budget`] when the budget runs out while the graph grows.
    fn prepare(&mut self, words: usize) -> Result<(), Ended>;
    /// Copies the scratch graph, grown to at least `words` live words, at `threads`.
    fn copy(&mut self, words: usize, threads: usize) -> Result<Reading, Ended>;
    /// The wall time since the count-up began.
    fn elapsed(&self) -> Duration;
    /// The graph as built so far (none for the tests' synthetic timings).
    fn graph(&self) -> Graph {
        Graph::default()
    }
}

/// The count-up's decision over `probe` (D.4, D95): V₀ first, then the knee beyond the cache,
/// within the budget, the knee held between the floor and the cap.
pub(crate) fn decide(plan: &CountUpPlan, probe: &mut impl Probe) -> CountUp {
    let mut result = CountUp::nothing(plan);
    let ended = if plan.cap < 2 {
        Ended::OneCore
    } else if !plan.sweep_fits() {
        Ended::Memory
    } else {
        match count(plan, probe, &mut result) {
            Ok(ended) | Err(ended) => ended,
        }
    };
    result.graph = probe.graph();
    result.finished(ended, probe.elapsed(), plan.fallback)
}

/// The median run of `runs` (at least one), by its time.
fn median(runs: &mut [Reading]) -> Reading {
    runs.sort_by_key(|r| r.nanos);
    runs[runs.len() / 2]
}

/// The sweep and the count-up into `result`; why they ended — an error before the count-up's
/// first step, whose knee is D.6's count but for [`Ended::NoBreakEven`]'s 1.
fn count(plan: &CountUpPlan, probe: &mut impl Probe, result: &mut CountUp) -> Result<Ended, Ended> {
    // First V₀: the doubling sweep, each size's median of `V0_RUNS` runs at one and two
    // threads, interleaved — or the test knob's V₀, the sweep not run (slice WS-K88).
    let mut words = SWEEP_FIRST_WORDS;
    let break_even = if let Some(fixed) = plan.break_even_words {
        fixed.clamp(SWEEP_FIRST_WORDS, SWEEP_LAST_WORDS)
    } else {
        loop {
            if probe.elapsed() >= plan.budget {
                return Err(Ended::Budget);
            }
            probe.prepare(words)?;
            let (mut ones, mut twos) = (Vec::new(), Vec::new());
            for _ in 0..V0_RUNS {
                ones.push(probe.copy(words, 1)?);
                twos.push(probe.copy(words, 2)?);
            }
            let (one, two) = (median(&mut ones), median(&mut twos));
            result.sweep.push((one, two));
            if two.ns_per_word() < one.ns_per_word() * (1.0 - BREAK_EVEN_GAIN) {
                // V₀ as copied: the graph grows by whole trees, a little past the size asked.
                break usize::try_from(one.words).unwrap_or(words).max(words);
            }
            if words >= SWEEP_LAST_WORDS {
                result.break_even_words = SWEEP_LAST_WORDS;
                return Err(Ended::NoBreakEven);
            }
            words = (words * 2).min(SWEEP_LAST_WORDS);
        }
    };
    result.break_even_words = break_even;
    // Two threads beat one from V₀ on: the knee is at least two from here.
    result.knee = 2;
    // Then the knee on a copy beyond the cache, at least V₀, from two threads up — where it fits
    // (the integrator's ruling of 2026-11-13).
    if !plan.knee_fits() {
        return Err(Ended::Memory);
    }
    let size = plan.knee_words().max(break_even);
    if probe.elapsed() >= plan.budget {
        return Err(Ended::Budget);
    }
    probe.prepare(size)?;
    let mut best = 0.0;
    for &k in &plan.steps {
        if probe.elapsed() >= plan.budget {
            return Ok(Ended::Budget);
        }
        let reading = match probe.copy(size, k) {
            Ok(reading) => reading,
            Err(ended) => return Ok(ended),
        };
        result.steps.push(reading);
        if reading.words_per_ms() >= best * (1.0 + KNEE_GAIN) {
            result.knee = k;
            best = reading.words_per_ms();
        } else {
            return Ok(Ended::Knee);
        }
    }
    Ok(Ended::Cores)
}

impl CountUp {
    /// No count yet: the knee 1, no V₀, the plan's floor and cap.
    fn nothing(plan: &CountUpPlan) -> CountUp {
        CountUp {
            knee: 1,
            break_even_words: 0,
            sweep: Vec::new(),
            steps: Vec::new(),
            ended: Ended::NoBreakEven,
            elapsed: Duration::ZERO,
            threads: 0,
            floor: plan.floor.max(1),
            cap: plan.cap.max(1),
            graph: Graph::default(),
        }
    }

    /// Ended so after `elapsed`: the knee held between the floor and the cap (D.6), the knee's
    /// copy threads kept; where it [`falls_back`](Self::falls_back), the knee D.6's count
    /// `fallback` and no copy thread kept (the session places that count `spread`).
    fn finished(mut self, ended: Ended, elapsed: Duration, fallback: usize) -> CountUp {
        self.ended = ended;
        if self.falls_back() {
            self.knee = fallback.max(1);
            self.threads = 0;
        } else {
            self.knee = self.knee.clamp(self.floor, self.cap.max(self.floor));
            self.threads = self.knee - 1;
        }
        self.elapsed = elapsed;
        self
    }
}

/// The records of the scratch heap's class table: its one pointer class and room to spare (the
/// default table's million records are a 40 MiB block, which the session's heap reused and
/// cleared in full on macOS once the scratch heap had freed it).
const SCRATCH_CLASSES: usize = 8;

/// A pointer class of the scratch heap's own.
fn scratch_class(heap: &Heap) -> Option<ClassIndex> {
    heap.classes_mut()
        .define(ClassRecord {
            name_symbol: Oop::NULL,
            class_object: Oop::NULL,
            format: Format::Pointers,
            branch: Branch::Identity,
            instance_size: 0,
            superclass: None,
            descriptor: None,
        })
        .ok()
}

/// The scratch heap and its graph (D.4; its salt D105).
struct Scratch {
    heap: Heap,
    roots: RootSet,
    class: ClassIndex,
    /// The live words allocated so far, the salt's included.
    live: usize,
    /// The objects allocated so far, the salt's included.
    objects: u64,
    /// The trees allocated so far.
    trees: u64,
    rng: u64,
    began: Instant,
    /// The count-up's budget, looked at while the graph grows.
    budget: Duration,
    /// The salt's share of the graph's words, per mille (D105), at most [`MAX_SALT_PERMILLE`].
    salt_permille: u32,
    /// The salt's live words so far.
    salt_words: usize,
    /// The salt's objects so far.
    salt_objects: u64,
    /// The salt's own generator, apart from the trees', so that every share builds the same
    /// trees and pages.
    salt_rng: u64,
    /// The free slots each page of the tree being built has given to the salt.
    hung: [usize; PAGES_PER_TREE],
    /// The last tree's own words, the salt's apart: what the next tree is expected to hold.
    tree_words: usize,
    /// The time spent building the graph.
    built: Duration,
    /// The pages' reference stride (slice WS-R1P.8): [`PAGE_REF_STRIDE`] as built.
    ref_stride: usize,
    /// A page's slots free for the salt at that stride.
    free_slots: usize,
    /// The generator of the references a stride below [`PAGE_REF_STRIDE`] adds, apart from the
    /// trees', so that every stride builds the same objects.
    ref_rng: u64,
    /// The slots linked so far ([`Graph::refs`]).
    refs: u64,
    /// The pointer slots allocated so far ([`Graph::slots`]).
    slots: u64,
    /// Whether the scratch heap is to have a `nil` of its own ([`CountUpPlan::nil_stand_in`]).
    nil_stand_in: bool,
    /// The tests' record of every allocation in order: its address and whether it is salt.
    #[cfg(test)]
    log: Vec<(u64, bool)>,
}

impl Scratch {
    /// A scratch graph on `heap`, of the pointer class `class`, for `plan`, the count-up begun at
    /// `began`.
    fn new(heap: Heap, class: ClassIndex, plan: &CountUpPlan, began: Instant) -> Scratch {
        let ref_stride = if plan.ref_stride >= 1 && PAGE_REF_STRIDE.is_multiple_of(plan.ref_stride)
        {
            plan.ref_stride
        } else {
            PAGE_REF_STRIDE
        };
        Scratch {
            heap,
            roots: RootSet::new(),
            class,
            live: 0,
            objects: 0,
            trees: 0,
            rng: 0x9E37_79B9_7F4A_7C15,
            began,
            budget: plan.budget,
            salt_permille: plan.salt_permille.min(MAX_SALT_PERMILLE),
            salt_words: 0,
            salt_objects: 0,
            salt_rng: 0xD1B5_4A32_D192_ED03,
            hung: [0; PAGES_PER_TREE],
            tree_words: TREE_WORDS,
            built: Duration::ZERO,
            ref_stride,
            free_slots: page_free_slots(ref_stride),
            ref_rng: 0x2545_F491_4F6C_DD1D,
            refs: 0,
            slots: 0,
            nil_stand_in: plan.nil_stand_in,
            #[cfg(test)]
            log: Vec::new(),
        }
    }

    fn next(&mut self, n: u64) -> u64 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 7;
        self.rng ^= self.rng << 17;
        self.rng % n
    }

    /// The added references' generator, as [`next`](Self::next) (slice WS-R1P.8).
    fn next_ref(&mut self, n: u64) -> u64 {
        self.ref_rng ^= self.ref_rng << 13;
        self.ref_rng ^= self.ref_rng >> 7;
        self.ref_rng ^= self.ref_rng << 17;
        self.ref_rng % n
    }

    /// The salt's generator, as [`next`](Self::next).
    fn next_salt(&mut self, n: u64) -> u64 {
        self.salt_rng ^= self.salt_rng << 13;
        self.salt_rng ^= self.salt_rng >> 7;
        self.salt_rng ^= self.salt_rng << 17;
        self.salt_rng % n
    }

    /// Allocates one object of `slots` slots, its first slots the `children`; the object is
    /// pushed onto the roots.
    fn object(&mut self, slots: usize) -> Result<Oop, Ended> {
        let worker = self.heap.worker();
        let object = self
            .heap
            .alloc(
                worker,
                &mut self.roots,
                AllocRequest::pointers(self.class, slots),
            )
            .map_err(|_| Ended::Refused)?;
        self.live += crate::space::HEADER_WORDS + slots;
        self.objects += 1;
        self.slots += slots as u64;
        self.roots.push(object);
        #[cfg(test)]
        self.log.push((object.raw(), false));
        Ok(object)
    }

    /// The salt's words for a graph whose own words, the salt's apart, are `own`: its share of
    /// the whole, `own × s ÷ (1000 − s)` for `s` per mille.
    fn salt_for(&self, own: usize) -> usize {
        let s = self.salt_permille as usize;
        own.saturating_mul(s) / (1000 - s)
    }

    /// Salt objects of 0 to [`SALT_MAX_SLOTS`] slots allocated until the salt holds `until`
    /// words (D105), each hung in the next free slot of the least filled of the tree's first
    /// `pages` pages, `roots[base..base + pages]` (a slot not a multiple of [`PAGE_REF_STRIDE`],
    /// whose slots refer to the earlier trees). Its pages full, the tree takes no more salt and
    /// the next tree's share makes up for it. A salt object is linked at once, the page read
    /// back from the roots after the allocation, as the trees' nodes are.
    fn salt(&mut self, base: usize, pages: usize, until: usize) -> Result<(), Ended> {
        while self.salt_words < until {
            let Some(page) = (0..pages).min_by_key(|&p| self.hung[p]) else {
                return Ok(());
            };
            let free = self.hung[page];
            if free >= self.free_slots {
                return Ok(());
            }
            // The free slots skip every `ref_stride`th, whose references are the trees' (a free
            // slot exists only at a stride of two or more).
            let slot = free + free / (self.ref_stride - 1) + 1;
            let slots = self.next_salt(SALT_MAX_SLOTS as u64 + 1) as usize;
            let salt = self.object(slots)?;
            self.roots.pop();
            self.heap.set_slot(self.roots[base + page], slot, salt);
            self.refs += 1;
            self.hung[page] += 1;
            self.salt_words += crate::space::HEADER_WORDS + slots;
            self.salt_objects += 1;
            #[cfg(test)]
            if let Some(last) = self.log.last_mut() {
                last.1 = true;
            }
        }
        Ok(())
    }

    /// Allocates trees until the graph holds `words` live words (D.4's mix, a judgement): each
    /// tree [`TREE_LEAVES`] leaves of 2 to 8 slots and, among them, [`PAGES_PER_TREE`] pages of
    /// 1 000 slots referring to the trees made before every [`PAGE_REF_STRIDE`]th slot (`nil`
    /// between), then level by level parents of 2 to 8 slots over them, up to one root. The
    /// trees' roots are the scratch heap's roots, so nothing allocated is garbage and the roots
    /// stay few and small; a node is linked only once allocated, its children read back from the
    /// roots, so a collection meanwhile would move nothing out from under it. The budget is
    /// looked at once a tree.
    ///
    /// **The salt** (D105; slice WS-R1P.7): a tree's share of salt — the words that bring the
    /// graph's salt to its share once the tree's own words, expected as the last tree's, are
    /// added — is allocated in equal parts after each of its pages and leaves ([`Scratch::salt`]),
    /// so that in address order every page and leaf is followed by a few salt objects, never one
    /// block. At share 0 nothing of it runs and the graph is WS-R1P.4's, object for object.
    fn grow(&mut self, words: usize) -> Result<(), Ended> {
        let started = Instant::now();
        let grown = self.grow_trees(words);
        self.built += started.elapsed();
        grown
    }

    /// [`grow`](Self::grow) without its clock.
    fn grow_trees(&mut self, words: usize) -> Result<(), Ended> {
        // Slice WS-R1P.8: the scratch's own `nil` first, before any slot is filled — a root of
        // the heap as a real heap's `nil` is, not of the graph's roots.
        if self.nil_stand_in && self.heap.shared().nil() == Oop::NULL {
            let nil = self.object(0)?;
            self.roots.pop();
            self.heap.shared().set_nil(nil);
        }
        while self.live < words {
            if self.began.elapsed() >= self.budget {
                return Err(Ended::Budget);
            }
            let base = self.roots.len();
            self.trees += 1;
            let own_before = self.live - self.salt_words;
            let salt_from = self.salt_words;
            let due = self
                .salt_for(own_before + self.tree_words)
                .saturating_sub(salt_from);
            let share = |place: usize| salt_from + due * place / SALT_PLACES;
            self.hung = [0; PAGES_PER_TREE];
            for p in 0..PAGES_PER_TREE {
                let page = self.object(PAGE_SLOTS)?;
                for i in (0..PAGE_SLOTS).step_by(self.ref_stride) {
                    if base == 0 {
                        break;
                    }
                    // The stride as built draws from the trees' generator; the slots a smaller
                    // stride adds from their own (slice WS-R1P.8).
                    let at = if i.is_multiple_of(PAGE_REF_STRIDE) {
                        self.next(base as u64)
                    } else {
                        self.next_ref(base as u64)
                    } as usize;
                    self.heap.set_slot(page, i, self.roots[at]);
                    self.refs += 1;
                }
                if due > 0 {
                    self.salt(base, p + 1, share(p + 1))?;
                }
            }
            for leaf in 0..TREE_LEAVES {
                let slots = 2 + self.next(7) as usize;
                self.object(slots)?;
                if due > 0 {
                    self.salt(base, PAGES_PER_TREE, share(PAGES_PER_TREE + leaf + 1))?;
                }
            }
            // Parents over the level `roots[base..]`, until one node is left.
            while self.roots.len() - base > 1 {
                let level = self.roots.len() - base;
                let mut at = 0;
                while at < level {
                    let slots = 2 + self.next(7) as usize;
                    let take = slots.min(level - at);
                    let parent = self.object(slots)?;
                    for i in 0..take {
                        self.heap.set_slot(parent, i, self.roots[base + at + i]);
                    }
                    self.refs += take as u64;
                    at += take;
                }
                self.roots.drain(base..base + level);
            }
            self.tree_words = self.live - self.salt_words - own_before;
        }
        Ok(())
    }
}

/// The leaves of one tree of the scratch graph (D.4's mix, a judgement): with 2 to 8 slots a node,
/// a tree of about 80 objects and 4.6 KiB, and its pages 31 KiB more, so that the sweep's 64 KiB
/// are two trees and 20 MiB about 570, roots enough for every thread to find work (with salt
/// fewer: about 285 at half the words).
const TREE_LEAVES: usize = 64;

/// The slots of a page of the scratch graph (D.4: "a few pages of 1 000 slots").
const PAGE_SLOTS: usize = 1000;

/// The pages among a tree's leaves (a judgement, slice WS-R1P.4): most of the scratch's words
/// (about 87 % without salt), so that a graph beyond the cache builds within the budget — 20 MiB
/// in about 2.2 ms on the release machine against 6 ms with a page every fourth tree — while its
/// copy reads alike (both scaling to 15 threads: 6.3 against 8.3 ms at one thread, 0.9 against
/// 1.1 at fifteen).
pub const PAGES_PER_TREE: usize = 4;

/// A page's slots refer to an earlier tree every this many slots, `nil` between (a judgement).
pub const PAGE_REF_STRIDE: usize = 64;

/// A page's slots free for the salt at the reference stride `stride`: those not a multiple of it,
/// 984 at [`PAGE_REF_STRIDE`], none at one.
const fn page_free_slots(stride: usize) -> usize {
    PAGE_SLOTS - PAGE_SLOTS.div_ceil(stride)
}

/// The places of a tree where its salt is allocated: after each page and each leaf.
const SALT_PLACES: usize = PAGES_PER_TREE + TREE_LEAVES;

/// A tree's own words as the first tree's salt expects them: its pages, its leaves and about a
/// quarter as many parents, of five slots on average (the later trees expect the last tree's).
const TREE_WORDS: usize = PAGES_PER_TREE * (crate::space::HEADER_WORDS + PAGE_SLOTS)
    + (TREE_LEAVES + TREE_LEAVES / 4) * (crate::space::HEADER_WORDS + 5);

impl Probe for Scratch {
    fn prepare(&mut self, words: usize) -> Result<(), Ended> {
        self.grow(words)?;
        // The idle semispace's pages up to the copy's words and its tails (two serial copy chunks:
        // a thread's chunk is the serial one over the threads), touched without changing a value,
        // so that no timed copy pays first touch: each sweep size's and, since the review's n4
        // (2026-11-13), the knee's copy beyond the cache too, whose step of two paid its first
        // touch before (about 12 % of it on the release machine, which favoured the step of four
        // as much). The touch counts in the budget.
        if self.began.elapsed() >= self.budget {
            return Err(Ended::Budget);
        }
        let shared = self.heap.shared();
        let idle = &shared.spaces[1 - shared.active.load(std::sync::atomic::Ordering::Acquire)];
        let tails = 2 * crate::space::copy_chunk_words_for(idle.max_words());
        if idle.touch(0, self.live.saturating_add(tails)) {
            Ok(())
        } else {
            Err(Ended::Refused)
        }
    }

    fn copy(&mut self, words: usize, threads: usize) -> Result<Reading, Ended> {
        self.grow(words)?;
        // ADR-032 B.4, D.4: a step's threads are created when the count-up reaches it, placed as
        // the pool says, after a round and never inside one.
        self.heap.shared().copiers.ensure(threads.saturating_sub(1));
        let mut roots = std::mem::take(&mut self.roots);
        self.heap.collect_at(&mut roots, threads);
        self.roots = roots;
        let stats: GcStats = self.heap.stats();
        Ok(Reading {
            threads,
            joined: stats.last_copy_threads as usize,
            words: stats.last_live_words,
            nanos: u64::try_from(stats.last_pause.as_nanos()).unwrap_or(u64::MAX),
        })
    }

    fn elapsed(&self) -> Duration {
        self.began.elapsed()
    }

    fn graph(&self) -> Graph {
        Graph {
            words: self.live,
            salt_words: self.salt_words,
            objects: self.objects,
            salt_objects: self.salt_objects,
            refs: self.refs,
            slots: self.slots,
            nil: self.heap.shared().nil() != Oop::NULL,
            built: self.built,
        }
    }
}

/// The scratch heap's configuration: two semispaces of twice the count-up's copy size (the knee's
/// where it fits, else the sweep's last), the threshold at the reservation (its graph collects
/// only when the count-up asks), a base of its own past the default heap's two semispaces, and no
/// copy thread but those the count-up creates.
/// The strides above the default base where the scratch heap lies: past the default heap's two
/// semispaces, its frozen region and its fourth space (ADR-033 stage C, G.2; A.2's move, as
/// WS-Z3a's; ADR-032 D.4 as amended by slice WS-FC1), whether the session forms the region or not
/// — on Windows too since slice WS-FC2, two strides before it.
const SCRATCH_STRIDES: u64 = 4;

fn scratch_config(plan: &CountUpPlan) -> HeapConfig {
    let words = 2 * plan.copy_words() + (1 << 16);
    let default = HeapConfig::default();
    HeapConfig {
        base: default.base + SCRATCH_STRIDES * SPACE_STRIDE,
        initial_words: words,
        max_words: words,
        copy_threads: plan.cap.max(1) as u32,
        copy_threads_at_live_words: usize::MAX,
        copy_break_even_words: 0,
        ..default
    }
}

/// The scratch heap's two semispace blocks after the count-up (the integrator's ruling of
/// 2026-11-13 on the release machine's footprint): their pages given back to the system
/// (`Space::give_back`, `mt_platform::give_back`), the blocks themselves still allocated, so
/// that the allocator cannot hand them to the session's semispaces or the image loader's
/// from-space, whose zeroed allocation would then clear them in full (macOS's `calloc` clears a
/// freed block it reuses; a fresh one is zero without a touch). Freed when dropped: the session
/// holds them until its heap has its semispaces and the image is loaded. Since the administrator's
/// decision D130 (slice WS-K30) the blocks are fresh mappings on macOS and Linux, unmapped when
/// freed, which no later allocation can reuse, so the hold guards nothing there any more; it is
/// kept, the order of the start unchanged, for the allocator's blocks elsewhere.
pub struct HeldScratch {
    spaces: Vec<crate::space::Space>,
}

impl std::fmt::Debug for HeldScratch {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HeldScratch")
            .field("spaces", &self.spaces.len())
            .finish()
    }
}

impl HeldScratch {
    /// The words the held blocks reserve (their pages given back).
    pub fn reserved_words(&self) -> usize {
        self.spaces.iter().map(crate::space::Space::max_words).sum()
    }
}

/// [`count_up_held`], the scratch heap's blocks freed before this returns (the tests' and the
/// library's use; the session holds them).
pub fn count_up(pool: &CopyPool, plan: &CountUpPlan) -> CountUp {
    count_up_held(pool, plan).0
}

/// Runs the count-up on a scratch heap whose copy threads are `pool`'s (ADR-032 D.4): creates
/// them step by step, placed as the pool says, keeps those of the knee and ends the others, and
/// records the result in the pool, where the session's heap reads it (D.5). The scratch heap — the
/// heap object, its handle and its tables — is dropped before this returns, so the session's heap
/// can take the pool over ([`CopyPool::lend`]); its two semispace blocks are answered apart, their
/// pages given back, for the caller to free once its own heap and image are in place
/// ([`HeldScratch`]; `None` where no scratch heap was made or another handle kept it).
///
/// **The order where the count-up and the session meet** (`manytalk`'s `RuntimeOptions::copy_setting`
/// and `Session::open_with`): the topology read and the pool placed; this count-up, which ends
/// with the scratch heap dropped, its blocks' pages given back and the copy threads past the knee
/// retired; the session's heap made by the image's load under [`CopyPool::lend`], its semispaces
/// and the loader's from-space fresh allocations; only then the held blocks freed.
pub fn count_up_held(pool: &CopyPool, plan: &CountUpPlan) -> (CountUp, Option<HeldScratch>) {
    let began = Instant::now();
    // Nothing to count, or no scratch that fits: no scratch heap is made (D.6; the integrator's
    // ruling of 2026-11-13).
    let early = if plan.cap < 2 {
        Some(Ended::OneCore)
    } else if !plan.sweep_fits() {
        Some(Ended::Memory)
    } else {
        None
    };
    if let Some(ended) = early {
        let result = CountUp::nothing(plan).finished(ended, began.elapsed(), plan.fallback);
        pool.shared().retire_from(0);
        pool.shared().set_count_up(result.clone());
        return (result, None);
    }
    let (result, held) = match crate::SharedHeap::try_with_copiers(
        scratch_config(plan),
        pool.shared().clone(),
        // One class is defined; a table of the default's capacity would be a 40 MiB block.
        crate::ClassTable::with_capacity(SCRATCH_CLASSES),
    ) {
        Ok(mut shared) => {
            // D97: huge pages over the scratch heap's two semispaces before anything
            // touches them (Linux alone; a refusal leaves them small). Never the session's
            // heap.
            for space in &shared.spaces {
                space.advise_huge_pages();
            }
            let heap = shared.attach(WorkerId(0));
            let result = match scratch_class(&heap) {
                Some(class) => decide(plan, &mut Scratch::new(heap, class, plan, began)),
                None => {
                    drop(heap);
                    CountUp::nothing(plan).finished(Ended::Refused, began.elapsed(), plan.fallback)
                }
            };
            // The handle is gone with the scratch; the blocks leave the heap object, which
            // drops here, its pages given back.
            let held = Arc::get_mut(&mut shared).map(|heap| {
                let spaces = heap.take_spaces();
                for space in &spaces {
                    // SAFETY: the scratch heap is gone — its handle dropped, its object
                    // holding no space any more — and its copy threads are parked with no
                    // job published, so no view of these words is used, no thread stores
                    // into them, carves or commits them, and they stay allocated during the
                    // call (`Space::give_back`'s contract).
                    unsafe { space.give_back(0, space.max_words()) };
                }
                HeldScratch {
                    spaces: spaces.into(),
                }
            });
            drop(shared);
            (result, held)
        }
        Err(_) => (
            CountUp::nothing(plan).finished(Ended::Refused, began.elapsed(), plan.fallback),
            None,
        ),
    };
    pool.shared().retire_from(result.threads);
    let result = CountUp {
        elapsed: began.elapsed(),
        ..result
    };
    pool.shared().set_count_up(result.clone());
    (result, held)
}

/// What the observer found about one collection (D.5).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Observation {
    /// Observed nanoseconds per live word over the count-up's at the threads that copied, per
    /// mille.
    pub(crate) slowdown_permille: u32,
    /// Whether at least 4 of the last 8 observed collections passed [`OBSERVER_FACTOR`] (never
    /// while it is `None`).
    pub(crate) mismatch: bool,
}

/// Observes one collection (D.5): a full collection over [`OBSERVED_LIVE_WORDS`] live, with a
/// count-up to compare with, is recorded in `stats` — its slowdown, the window of the last eight
/// — and answered; any other is not. Observation only: nothing it finds changes a setting.
pub(crate) fn observe(
    stats: &mut GcStats,
    count_up: Option<&CountUp>,
    cause: Cause,
    live_words: usize,
    pause: Duration,
    threads: usize,
) -> Option<Observation> {
    if cause != Cause::Full || live_words < OBSERVED_LIVE_WORDS {
        return None;
    }
    let predicted = count_up?.ns_per_word(threads)?;
    let observed = pause.as_nanos() as f64 / live_words as f64;
    let slowdown_permille = (observed / predicted * 1000.0).round().min(u32::MAX as f64) as u32;
    let over = OBSERVER_FACTOR.is_some_and(|factor| slowdown_permille > factor);
    stats.observed += 1;
    stats.last_slowdown_permille = slowdown_permille;
    stats.observed_window = stats.observed_window << 1 | u8::from(over);
    let mismatch = OBSERVER_FACTOR.is_some() && stats.observed_window.count_ones() >= 4;
    stats.copy_mismatch = mismatch;
    Some(Observation {
        slowdown_permille,
        mismatch,
    })
}

/// **The probe's switch** (the owner's decision D108, 2026-11-14; slice WS-R1P.9; ADR-032 D.5's
/// paragraph "measuring build only, D108"; the measuring feature `count-up-knobs`, never
/// shipped): `MANYTALK_GC_PROBE=1` has a session's heap try more copy threads than the
/// count-up's knee on the collections the observer compares ([`GcProbe`]); `0` or unset, none:
/// the heap copies as the shipped build does. Read once per heap, when it is made; a malformed
/// value stops the start, as the count-up's knobs' do.
#[cfg(any(test, feature = "count-up-knobs"))]
pub const PROBE_KNOB: &str = "MANYTALK_GC_PROBE";

/// The probe knob's value read: `0` or `1`.
#[cfg(any(test, feature = "count-up-knobs"))]
fn parse_probe(text: &str) -> Result<bool, String> {
    match text.trim() {
        "0" => Ok(false),
        "1" => Ok(true),
        _ => Err(format!("{PROBE_KNOB} is 0 or 1, not {text:?}")),
    }
}

/// Whether a heap made now probes ([`PROBE_KNOB`], D108): the measuring build alone reads it.
#[cfg(feature = "count-up-knobs")]
pub(crate) fn probe_on() -> bool {
    std::env::var_os(PROBE_KNOB).is_some_and(|text| {
        parse_probe(&text.to_string_lossy()).unwrap_or_else(|error| panic!("{error}"))
    })
}

/// The count-up's next step above `k` under the cap `cap` (D.4's steps as
/// [`CountUpPlan::for_machine`] makes them: doubling from two, the cap last — 2, 4, 8, 15 on the
/// release machine): `None` at the cap or past it. The probe's next count (D108).
#[cfg(any(test, feature = "count-up-knobs"))]
pub fn next_step(k: usize, cap: usize) -> Option<usize> {
    if k >= cap {
        return None;
    }
    let mut step = 2;
    while step <= k && step < cap {
        step *= 2;
    }
    Some(step.min(cap))
}

/// How a probe ended (D108): [`GcProbe`]'s rule.
#[cfg(any(test, feature = "count-up-knobs"))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProbeOutcome {
    /// It copied at least [`KNEE_GAIN`] faster per live word than the comparison: its count is
    /// the count in use from then on, and the next step is tried in the same way.
    Kept,
    /// It did not: the count in use stays, and the probe stops for the session.
    Back,
    /// It could not be compared — its copy fell below [`OBSERVED_LIVE_WORDS`] live, or fewer
    /// threads than its count took their seats (a copy thread the system refused) —: read as
    /// [`Back`](Self::Back), so that a probe never takes more than its one collection.
    Void,
}

#[cfg(any(test, feature = "count-up-knobs"))]
impl ProbeOutcome {
    /// The outcome's name, for the diagnostics and `gc-log`.
    pub fn name(self) -> &'static str {
        match self {
            ProbeOutcome::Kept => "kept",
            ProbeOutcome::Back => "back",
            ProbeOutcome::Void => "void",
        }
    }
}

/// One probe (D108): the collection that copied at the next step and the comparison it was read
/// against, the last observed collection at the count in use.
#[cfg(any(test, feature = "count-up-knobs"))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProbeReading {
    /// The probe's place among the heap's collections, 0 the first (`gc-log`'s `n=` in a session
    /// whose one heap collects).
    pub collection: u64,
    /// The threads it was offered, the leader included: the step.
    pub threads: u32,
    /// The threads that copied an object.
    pub joined: u32,
    /// Its live words, exactly (C.3).
    pub live_words: u64,
    /// Its pause in nanoseconds, as `GcStats::last_pause` reads it.
    pub nanos: u64,
    /// The comparison's place among the heap's collections.
    pub base_collection: u64,
    /// The threads the comparison was offered: the count in use.
    pub base_threads: u32,
    /// The comparison's live words.
    pub base_live_words: u64,
    /// The comparison's pause in nanoseconds.
    pub base_nanos: u64,
    /// The probe's rate — live words copied per nanosecond of pause — over the comparison's, per
    /// mille: at least 1 050 is a gain of [`KNEE_GAIN`]; 0 for a [`ProbeOutcome::Void`].
    pub gain_permille: u32,
    /// What became of it.
    pub outcome: ProbeOutcome,
}

/// One observed collection as the probe keeps it for a comparison.
#[cfg(any(test, feature = "count-up-knobs"))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Seen {
    collection: u64,
    threads: u32,
    live_words: u64,
    nanos: u64,
}

#[cfg(any(test, feature = "count-up-knobs"))]
impl Seen {
    /// Live words copied per nanosecond of pause.
    fn rate(&self) -> f64 {
        self.live_words as f64 / self.nanos.max(1) as f64
    }
}

/// What one collection tells the probe ([`GcProbe::after`]).
#[cfg(any(test, feature = "count-up-knobs"))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ProbeInput {
    /// Why it ran.
    pub(crate) cause: Cause,
    /// The live words of the collection before it, L, from which its count was chosen (D.4).
    pub(crate) prev_live: usize,
    /// The threads it was offered, the leader included.
    pub(crate) offered: usize,
    /// The threads that copied an object.
    pub(crate) joined: usize,
    /// Its live words.
    pub(crate) live: usize,
    /// Its pause.
    pub(crate) pause: Duration,
    /// Whether the observer compared it (D.5, [`observe`]): full, [`OBSERVED_LIVE_WORDS`] live
    /// or more, a count-up with a step to compare with.
    pub(crate) observed: bool,
    /// The count-up's cap (D.6: the cores available less one).
    pub(crate) cap: usize,
    /// Its place among the heap's collections, 0 the first.
    pub(crate) collection: u64,
    /// Whether its from-space held an open attempt's chunk not discarded (ADR-020 A.5; the
    /// integrator's addition of 2026-11-14): the chunks whose objects the copy places through
    /// their label's shared chunk word (ADR-032 A.4), its contention apart from the machine's
    /// scaling.
    pub(crate) labelled: bool,
}

/// **More threads tried on real collections, as a last check** (the owner's decision D108,
/// 2026-11-14: "Please try more threads on real collections as you suggest as a last check. Then
/// we leave it as it is and refer to  --gc-threads."; slice WS-R1P.9; ADR-032 D.5's paragraph
/// "measuring build only, D108", which sets D.5's observation-only rule aside for this check
/// alone). In the measuring build `count-up-knobs` under [`PROBE_KNOB`]; the shipped build
/// compiles none of it.
///
/// - **What it considers**: the collections the observer compares (`observe`, D.5): full
///   collections whose copy is [`OBSERVED_LIVE_WORDS`] (64 MiB) live or more, under a count-up
///   that read a step. So never a requested collection, an image's save or the count-up's own
///   copies; never under `--gc-threads` or `MANYTALK_GC_THREADS` (no count-up runs), under the
///   reference executor with a Level 0 form (one thread, no count-up) or where the count-up fell
///   back to D.6's count (no step read).
/// - **Upward only** (the owner: "try more threads"): the first observed collection at the count
///   in use — the knee `k` — is the **comparison**, and arms the probe at the count-up's next
///   step ([`next_step`]: 8 → 15 on the release machine), capped at the count-up's cap. The next
///   full collection whose L — the last copy's live words, from which every collection's count
///   is chosen (D.4) — is 64 MiB or more copies at that step: the **probe**. It is kept when its
///   rate, live words copied per nanosecond of pause, passes the comparison's by at least
///   [`KNEE_GAIN`] (5 %, the count-up's own rule): its count is then the count in use and its
///   reading the next comparison, and the step after it is tried in the same way, until the
///   cap. Otherwise the count stays `k` and the probe stops for the session
///   ([`ProbeOutcome::Back`]; a probe that cannot be compared is [`ProbeOutcome::Void`], read
///   the same way). An observed collection at the count in use between the two (none on rung 10)
///   becomes the comparison in its place: the comparison is always the last observed collection
///   at the count in use.
/// - **V₀'s rule stays** (D.4): a collection's count is min(the count, ⌊L ÷ V₀⌋), the probe's
///   too; a collection where that rule leaves the step no more threads than the count in use is
///   no probe (the probe waits for a larger L).
/// - **No probe in an open attempt's collection** (the integrator's addition of 2026-11-14): a
///   full collection whose from-space holds an open attempt's chunk not discarded — the chunk
///   table's label index not empty when the world stopped, the chunks the copy places through
///   their label's shared chunk word (ADR-032 A.4), whose contention made G.2's single-attempt
///   graph slower at 15 threads than at eight (153 against 381 ms) — is neither a probe nor a
///   comparison: it copies at the count in use, nothing is kept or lost, and an armed probe
///   waits for the next observed collection ([`passed`](Self::passed) counts them). Exact for
///   what the copy can meet: whether such a chunk's objects survive is known only after the
///   copy, and its count is chosen before, so a collection whose labelled objects all died is
///   passed over too.
/// - **The cost of a losing probe**: one collection, once a session, copied at the step's count
///   instead of `k`; its threads beyond the count in use are made after the comparison's round,
///   never inside a pause, and stay parked. A probe kept on a collection it flattered (a
///   comparison of another size, D.5's confound) keeps its count for every collection after it:
///   that is the reading's question, not a cost the rule bounds.
/// - **Reported**: [`GcStats`]' `probes`, `probes_kept`, `probe_in_use`, `last_probe` and
///   `probes_passed`, `gc-log`'s probe fields and `RuntimeDiagnostics copyThreads`' thirteenth
///   field since slice WS-LS2 (whose twelve-field pin in `InspectorPrimitivesTest` then fails, the
///   one known failure of the suite under the variable); nothing persists past the session.
///
/// **The release machine's readings** (slice WS-R1P.9, 2026-11-14; `benches/RESULTS.md`, "More
/// threads tried on real collections on the release machine"): rung 10's 1 GiB churn passes D92's
/// 50 ms with the probe on, 42.61 ms under the reference executor (six of eight starts copying its
/// counted collection at 15) and 37.34 ms at 15 workers, against 64.05 and 57.14 ms without. The
/// one-collection comparison is confounded both ways there: at 1 GiB under the reference executor
/// the probe is the growth's largest copy, on which 15 threads gain nothing while its size alone
/// gains 7.1 % a word, so its keep is flattered, a coin toss whose winning side is right (the
/// collections after it are 1.53 times faster at 15); at 128 MiB the probe is the loop's second
/// collection, 1.54 times slower than its first at equal threads, so it goes back where 15 threads
/// gain 35 %. At 15 workers every keep is real. Rung 11 makes no probe (no observed collection).
#[cfg(any(test, feature = "count-up-knobs"))]
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GcProbe {
    /// Whether the heap probes at all ([`PROBE_KNOB`]).
    on: bool,
    /// The count in use once a probe was kept; `None`: the knee.
    in_use: Option<usize>,
    /// The step the next eligible full collection probes.
    armed: Option<usize>,
    /// The comparison: the last observed collection at the count in use.
    base: Option<Seen>,
    /// Whether the probe has ended for the session: a probe not kept, or the cap reached.
    ended: bool,
    /// Every probe, in order.
    readings: Vec<ProbeReading>,
    /// The observed collections passed over for an open attempt's chunks.
    passed: u64,
}

#[cfg(any(test, feature = "count-up-knobs"))]
impl GcProbe {
    /// A heap's probe, switched on or off.
    pub fn new(on: bool) -> GcProbe {
        GcProbe {
            on,
            ..GcProbe::default()
        }
    }

    /// Whether it is switched on.
    pub fn is_on(&self) -> bool {
        self.on
    }

    /// The count in use for a heap whose knee is `knee`: the knee until a probe is kept.
    pub fn in_use(&self, knee: usize) -> usize {
        self.in_use.unwrap_or(knee)
    }

    /// The step the next eligible full collection probes, if one is armed.
    pub fn armed(&self) -> Option<usize> {
        self.armed
    }

    /// Whether the probe has ended for the session.
    pub fn ended(&self) -> bool {
        self.ended
    }

    /// Every probe so far, in order.
    pub fn readings(&self) -> &[ProbeReading] {
        &self.readings
    }

    /// The observed collections it passed over, neither probe nor comparison, because their
    /// from-space held an open attempt's chunk.
    pub fn passed(&self) -> u64 {
        self.passed
    }

    /// The step a collection for `cause`, the last copy's live words `live`, probes — `None`
    /// for every other collection: a full one, L at least [`OBSERVED_LIVE_WORDS`], no open
    /// attempt's chunk in its from-space (`labelled`), a step armed, and V₀'s rule leaving the
    /// step more threads than the count in use.
    pub(crate) fn probing(
        &self,
        cause: Cause,
        knee: usize,
        break_even: usize,
        live: usize,
        labelled: bool,
    ) -> Option<usize> {
        let step = self.armed?;
        (self.on && cause == Cause::Full && live >= OBSERVED_LIVE_WORDS && !labelled)
            .then_some(step)
            .filter(|&step| {
                per_collection_threads(step, break_even, live)
                    > per_collection_threads(self.in_use(knee), break_even, live)
            })
    }

    /// The count a collection for `cause` is chosen from, before V₀'s rule (D.4): the probe's step
    /// where it probes, the count in use otherwise.
    pub(crate) fn count_for(
        &self,
        cause: Cause,
        knee: usize,
        break_even: usize,
        live: usize,
        labelled: bool,
    ) -> usize {
        self.probing(cause, knee, break_even, live, labelled)
            .unwrap_or_else(|| self.in_use(knee))
    }

    /// The threads the next full collection probes with, V₀'s rule applied, when it will probe
    /// (the last copy's live words `live`, no open attempt's chunk then): the threads the heap
    /// makes ahead, after the round.
    pub(crate) fn wanted(&self, knee: usize, break_even: usize, live: usize) -> Option<usize> {
        self.probing(Cause::Full, knee, break_even, live, false)
            .map(|step| per_collection_threads(step, break_even, live))
    }

    /// After a collection (D108's rule, the type's documentation): the probe's reading when the
    /// collection was one, `None` otherwise.
    pub(crate) fn after(
        &mut self,
        knee: usize,
        break_even: usize,
        seen: ProbeInput,
    ) -> Option<ProbeReading> {
        if !self.on || self.ended {
            return None;
        }
        if seen.labelled {
            // An open attempt's collection: neither probe nor comparison; an armed probe waits.
            self.passed += u64::from(seen.observed);
            return None;
        }
        let this = Seen {
            collection: seen.collection,
            threads: u32::try_from(seen.offered).unwrap_or(u32::MAX),
            live_words: seen.live as u64,
            nanos: u64::try_from(seen.pause.as_nanos()).unwrap_or(u64::MAX),
        };
        if let Some(step) = self.probing(seen.cause, knee, break_even, seen.prev_live, false) {
            let base = self.base.expect("a probe is armed by its comparison");
            let intended = per_collection_threads(step, break_even, seen.prev_live);
            let comparable = seen.observed && seen.offered >= intended;
            let outcome = if !comparable {
                ProbeOutcome::Void
            } else if this.rate() >= base.rate() * (1.0 + KNEE_GAIN) {
                ProbeOutcome::Kept
            } else {
                ProbeOutcome::Back
            };
            let gain_permille = if comparable {
                (this.rate() / base.rate() * 1000.0)
                    .round()
                    .min(u32::MAX as f64) as u32
            } else {
                0
            };
            let reading = ProbeReading {
                collection: this.collection,
                threads: this.threads,
                joined: u32::try_from(seen.joined).unwrap_or(u32::MAX),
                live_words: this.live_words,
                nanos: this.nanos,
                base_collection: base.collection,
                base_threads: base.threads,
                base_live_words: base.live_words,
                base_nanos: base.nanos,
                gain_permille,
                outcome,
            };
            self.readings.push(reading);
            self.armed = None;
            if outcome == ProbeOutcome::Kept {
                self.in_use = Some(step);
                self.base = Some(this);
                self.armed = next_step(step, seen.cap);
                self.ended = self.armed.is_none();
            } else {
                self.ended = true;
            }
            return Some(reading);
        }
        if seen.observed {
            // The last observed collection at the count in use is the comparison; the first one
            // arms the next step (none at the cap: nothing to try).
            self.base = Some(this);
            if self.armed.is_none() {
                self.armed = next_step(self.in_use(knee), seen.cap);
                self.ended = self.armed.is_none();
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Synthetic timings: a fixed cost per copy and thread, a cost per word shared by the threads
    /// up to a knee of `knee` threads, and a clock that advances by each copy's time and
    /// `overhead_ns`.
    struct Synthetic {
        fixed_ns: f64,
        ns_per_word: f64,
        knee: usize,
        overhead_ns: u64,
        clock_ns: u64,
        copies: Vec<(usize, usize)>,
        refuse_after: Option<usize>,
    }

    impl Synthetic {
        fn new(fixed_ns: f64, ns_per_word: f64, knee: usize) -> Synthetic {
            Synthetic {
                fixed_ns,
                ns_per_word,
                knee,
                overhead_ns: 0,
                clock_ns: 0,
                copies: Vec::new(),
                refuse_after: None,
            }
        }
    }

    impl Probe for Synthetic {
        fn prepare(&mut self, _: usize) -> Result<(), Ended> {
            Ok(())
        }

        fn copy(&mut self, words: usize, threads: usize) -> Result<Reading, Ended> {
            if self.refuse_after.is_some_and(|n| self.copies.len() >= n) {
                return Err(Ended::Refused);
            }
            self.copies.push((words, threads));
            let parallel = threads.min(self.knee) as f64;
            // Past the knee more threads cost a little.
            let past = threads.saturating_sub(self.knee) as f64 * 0.01;
            let nanos = (self.fixed_ns * threads as f64
                + words as f64 * self.ns_per_word / parallel * (1.0 + past))
                as u64;
            self.clock_ns += nanos + self.overhead_ns;
            Ok(Reading {
                threads,
                joined: threads,
                words: words as u64,
                nanos,
            })
        }

        fn elapsed(&self) -> Duration {
            Duration::from_nanos(self.clock_ns)
        }
    }

    /// The release machine's plan: 15 at most, a 16 MiB cache (its performance cluster's L2);
    /// the knee copy and the stride as built whatever a measuring build's knobs say (slice
    /// WS-R1P.8).
    fn plan(cap: usize) -> CountUpPlan {
        CountUpPlan {
            knee_times: 1,
            ref_stride: PAGE_REF_STRIDE,
            nil_stand_in: false,
            ..CountUpPlan::for_machine(cap, Some(16 << 20))
        }
    }

    #[test]
    fn each_collection_counts_from_the_live_words() {
        let v0 = SWEEP_FIRST_WORDS * 4;
        assert_eq!(
            per_collection_threads(15, 0, 1),
            15,
            "no break-even: the knee"
        );
        assert_eq!(
            per_collection_threads(15, v0, v0 - 1),
            1,
            "below V0: one thread"
        );
        assert_eq!(per_collection_threads(15, v0, v0), 1);
        assert_eq!(per_collection_threads(15, v0, 2 * v0 + 1), 2);
        assert_eq!(per_collection_threads(15, v0, 7 * v0), 7);
        assert_eq!(
            per_collection_threads(15, v0, 1000 * v0),
            15,
            "the knee at most"
        );
        assert_eq!(per_collection_threads(0, v0, 1000 * v0), 1);
        // The kernel image's copied words, about 115 500 beside the symbol table's array (slice
        // WS-S3c), at the two V0 its sweep finds most: the knee, or six threads.
        for (knee, v0, threads) in [
            (15, 9198, 12),
            (8, 9198, 8),
            (15, 18_367, 6),
            (8, 18_367, 6),
        ] {
            assert_eq!(per_collection_threads(knee, v0, 115_500), threads);
        }
    }

    #[test]
    fn the_steps_double_and_the_copy_lies_beyond_the_cache() {
        let release = plan(15);
        assert_eq!(release.steps, vec![2, 4, 8, 15]);
        assert_eq!(
            release.scratch_words,
            (20 << 20) / 8,
            "16 MiB and a quarter"
        );
        assert_eq!(release.budget, Duration::from_millis(100));
        // A Threadripper: 64 cores, L3 slices of 32 MiB.
        let threadripper = CountUpPlan::for_machine(63, Some(32 << 20));
        assert_eq!(threadripper.steps, vec![2, 4, 8, 16, 32, 63]);
        assert_eq!(threadripper.scratch_words, (40 << 20) / 8);
        assert_eq!(CountUpPlan::for_machine(3, None).steps, vec![2, 3]);
        assert_eq!(CountUpPlan::for_machine(2, None).steps, vec![2]);
        assert_eq!(CountUpPlan::for_machine(1, None).steps, Vec::<usize>::new());
        assert_eq!(beyond_cache_words(None), (40 << 20) / 8, "32 MiB assumed");
    }

    #[test]
    fn v0_first_then_the_knee_beyond_the_cache() {
        // 2 µs a thread of fixed cost, 2.5 ns a word, linear to 8 threads.
        let mut probe = Synthetic::new(2_000.0, 2.5, 8);
        let result = decide(&plan(15), &mut probe);
        // 64 KiB: 8 192 words, one thread 22.5 µs, two 14.2 µs: two win by more than 10 %.
        assert_eq!(result.break_even_words, SWEEP_FIRST_WORDS);
        assert_eq!(result.sweep.len(), 1);
        assert_eq!(
            probe.copies[..6].iter().filter(|c| c.1 == 1).count(),
            3,
            "three runs"
        );
        // Then the copy beyond the cache: 2, 4 and 8 gain, 15 does not, and the count-up stops.
        assert!(probe.copies[6..].iter().all(|c| c.0 == (20 << 20) / 8));
        assert_eq!(result.knee, 8);
        assert_eq!(result.ended, Ended::Knee);
        assert_eq!(result.threads, 7);
        let counted: Vec<usize> = result.steps.iter().map(|r| r.threads).collect();
        assert_eq!(counted, vec![2, 4, 8, 15]);
        assert!(result.elapsed < BUDGET, "{:?}", result.elapsed);
        assert!(result.ns_per_word(10).unwrap() < result.ns_per_word(2).unwrap() / 3.5);
        assert_eq!(
            result.ns_per_word(1),
            result.ns_per_word(2),
            "below two, the first step"
        );
    }

    #[test]
    fn a_larger_fixed_cost_moves_the_break_even_up() {
        // 60 µs a thread: two threads win only once a copy is long enough (past 66 000 words).
        let mut probe = Synthetic::new(60_000.0, 2.5, 16);
        let result = decide(&plan(15), &mut probe);
        let sizes: Vec<u64> = result.sweep.iter().map(|(one, _)| one.words).collect();
        assert_eq!(sizes, vec![8_192, 16_384, 32_768, 65_536, 131_072]);
        assert_eq!(result.break_even_words, 131_072);
    }

    #[test]
    fn no_break_even_counts_one_thread() {
        // A fixed cost so large that two threads never win up to 4 MiB.
        let mut probe = Synthetic::new(10_000_000.0, 2.5, 16);
        let result = decide(
            &CountUpPlan {
                budget: Duration::from_secs(3600),
                ..plan(15)
            },
            &mut probe,
        );
        assert_eq!(result.ended, Ended::NoBreakEven);
        assert_eq!((result.knee, result.threads), (1, 0));
        assert_eq!(result.break_even_words, SWEEP_LAST_WORDS);
        assert_eq!(result.sweep.len(), 7, "64 KiB to 4 MiB");
        assert!(result.steps.is_empty());
    }

    #[test]
    fn the_budget_takes_the_last_step_reached() {
        // Every copy costs 14 % of the budget more on the clock: six sweep copies (84 %), then
        // the step of two threads, and the budget ends the count-up before the step of four.
        let budget = u64::try_from(BUDGET.as_nanos()).unwrap();
        let mut probe = Synthetic::new(2_000.0, 2.5, 16);
        probe.overhead_ns = budget * 14 / 100;
        let result = decide(&plan(15), &mut probe);
        assert_eq!(result.ended, Ended::Budget);
        assert_eq!(result.knee, 2);
        assert_eq!(result.steps.len(), 1);
        assert!(!result.falls_back());
        assert!(result.elapsed >= BUDGET);
        // Spent before the knee's first step, V₀ found: D.6's count, V₀ kept, no copy thread
        // (the integrator's ruling of 2026-11-13; it was two threads).
        let mut slow = Synthetic::new(2_000.0, 2.5, 16);
        slow.overhead_ns = budget / 5;
        let early = decide(
            &CountUpPlan {
                fallback: 5,
                ..plan(15)
            },
            &mut slow,
        );
        assert_eq!(
            (early.ended, early.knee, early.threads),
            (Ended::Budget, 5, 0)
        );
        assert!(early.steps.is_empty() && early.falls_back());
        assert_eq!(early.break_even_words, SWEEP_FIRST_WORDS);
        // Spent inside the sweep, before V₀ (60 µs a thread: two lose at 64 KiB): D.6's count and
        // no break-even.
        let mut slower = Synthetic::new(60_000.0, 2.5, 16);
        slower.overhead_ns = budget / 5;
        let sweep = decide(
            &CountUpPlan {
                fallback: 5,
                ..plan(15)
            },
            &mut slower,
        );
        assert_eq!(
            (sweep.ended, sweep.knee, sweep.break_even_words),
            (Ended::Budget, 5, 0)
        );
    }

    /// Slice WS-K88: the test knob's V₀ (`CountUpPlan::break_even_words`) runs no sweep — even
    /// where two threads never beat one, which would end the sweep at [`Ended::NoBreakEven`] —, so
    /// that a ceiling too small for the knee's copy ends the count-up at [`Ended::Memory`] with
    /// D.6's count whatever the machine's copies did, and an unbounded one counts the knee from two
    /// threads on that V₀'s copy; a V₀ outside the sweep's sizes is held within them.
    #[test]
    fn a_fixed_break_even_runs_no_sweep_and_reaches_the_knees_part() {
        let fixed = 4 * SWEEP_FIRST_WORDS;
        let bounded = CountUpPlan {
            fallback: 5,
            ceiling_bytes: footprint_bytes(SWEEP_LAST_WORDS),
            break_even_words: Some(fixed),
            ..plan(15)
        };
        // The fixed cost that ends a sweep at `NoBreakEven` (`no_break_even_counts_one_thread`).
        let mut probe = Synthetic::new(10_000_000.0, 2.5, 16);
        let result = decide(&bounded, &mut probe);
        assert_eq!(
            (result.ended, result.knee, result.threads),
            (Ended::Memory, 5, 0)
        );
        assert_eq!(result.break_even_words, fixed);
        assert!(result.sweep.is_empty() && result.steps.is_empty() && result.falls_back());
        assert!(
            probe.copies.is_empty(),
            "nothing copied: {:?}",
            probe.copies
        );
        let mut probe = Synthetic::new(2_000.0, 2.5, 8);
        let result = decide(
            &CountUpPlan {
                budget: Duration::from_secs(3600),
                break_even_words: Some(fixed),
                ..plan(15)
            },
            &mut probe,
        );
        assert_eq!((result.ended, result.knee), (Ended::Knee, 8));
        assert!(result.sweep.is_empty());
        assert_eq!(result.break_even_words, fixed);
        assert_eq!(
            probe.copies.first().map(|c| c.1),
            Some(2),
            "{:?}",
            probe.copies
        );
        for (asked, held) in [(1, SWEEP_FIRST_WORDS), (usize::MAX, SWEEP_LAST_WORDS)] {
            let result = decide(
                &CountUpPlan {
                    break_even_words: Some(asked),
                    ..bounded.clone()
                },
                &mut Synthetic::new(2_000.0, 2.5, 8),
            );
            assert_eq!(result.break_even_words, held);
        }
    }

    #[test]
    fn a_copy_beyond_the_cache_over_the_ceiling_counts_no_knee() {
        // The session's ceiling holds the sweep's scratch but not the knee's 20 MiB copy: the
        // sweep runs and finds V₀, no step is read, the knee is D.6's count.
        let bounded = CountUpPlan {
            fallback: 5,
            ceiling_bytes: footprint_bytes(SWEEP_LAST_WORDS),
            ..plan(15)
        };
        assert!(bounded.sweep_fits() && !bounded.knee_fits());
        let mut probe = Synthetic::new(2_000.0, 2.5, 8);
        let result = decide(&bounded, &mut probe);
        assert_eq!(
            (result.ended, result.knee, result.threads),
            (Ended::Memory, 5, 0)
        );
        assert_eq!(result.break_even_words, SWEEP_FIRST_WORDS);
        assert!(result.steps.is_empty() && result.falls_back());
        assert!(probe.copies.iter().all(|c| c.0 <= SWEEP_LAST_WORDS));
        // A ceiling of the knee's footprint holds it.
        let held = CountUpPlan {
            ceiling_bytes: footprint_bytes((20 << 20) / 8),
            ..bounded
        };
        assert!(held.knee_fits());
    }

    #[test]
    fn a_copy_past_256_mib_counts_no_knee() {
        // An L3 of 512 MiB (a copy of 640 MiB), or a malformed report: past MAX_KNEE_COPY_BYTES.
        for cache in [512 << 20, u64::MAX] {
            let large = CountUpPlan {
                fallback: 7,
                ..CountUpPlan::for_machine(63, Some(cache))
            };
            assert!(large.sweep_fits() && !large.knee_fits(), "{cache}");
            assert_eq!(
                large.copy_words(),
                SWEEP_LAST_WORDS,
                "the scratch sized for the sweep"
            );
            let mut probe = Synthetic::new(2_000.0, 2.5, 8);
            let result = decide(&large, &mut probe);
            assert_eq!((result.ended, result.knee), (Ended::Memory, 7));
        }
        // 204 MiB of cache, a copy of 255 MiB: inside the cap.
        assert!(CountUpPlan::for_machine(63, Some(204 << 20)).knee_fits());
    }

    #[test]
    fn a_sweep_over_the_ceiling_runs_nothing() {
        let tight = CountUpPlan {
            fallback: 3,
            ceiling_bytes: footprint_bytes(SWEEP_LAST_WORDS) - 1,
            ..plan(15)
        };
        assert!(!tight.sweep_fits());
        let mut probe = Synthetic::new(2_000.0, 2.5, 8);
        let result = decide(&tight, &mut probe);
        assert_eq!(
            (result.ended, result.knee, result.break_even_words),
            (Ended::Memory, 3, 0)
        );
        assert!(probe.copies.is_empty() && result.sweep.is_empty());
    }

    #[test]
    fn the_floor_and_the_cap_hold_the_knee() {
        let mut probe = Synthetic::new(2_000.0, 2.5, 4);
        let held = decide(
            &CountUpPlan {
                floor: 15,
                ..plan(15)
            },
            &mut probe,
        );
        assert_eq!(held.knee, 15, "a floor, should a grid set one (D.6)");
        let mut probe = Synthetic::new(2_000.0, 2.5, 64);
        let capped = decide(&CountUpPlan::for_machine(6, Some(16 << 20)), &mut probe);
        assert_eq!((capped.knee, capped.ended), (6, Ended::Cores));
    }

    #[test]
    fn one_core_and_a_refused_heap_count_nothing() {
        // D.6's count for both (the review's m1): two cores with SMT have a cap of one and
        // three processors to spare.
        let mut probe = Synthetic::new(2_000.0, 2.5, 4);
        let one = decide(
            &CountUpPlan {
                fallback: 3,
                ..CountUpPlan::for_machine(1, None)
            },
            &mut probe,
        );
        assert_eq!((one.knee, one.ended, one.threads), (3, Ended::OneCore, 0));
        assert!(probe.copies.is_empty() && one.falls_back());
        let mut probe = Synthetic::new(2_000.0, 2.5, 4);
        probe.refuse_after = Some(3);
        let refused = decide(
            &CountUpPlan {
                fallback: 3,
                ..plan(15)
            },
            &mut probe,
        );
        assert_eq!((refused.knee, refused.ended), (3, Ended::Refused));
        assert!(refused.falls_back());
    }

    #[test]
    fn the_observer_compares_and_changes_nothing() {
        let mut probe = Synthetic::new(2_000.0, 2.5, 8);
        let result = decide(&plan(15), &mut probe);
        let mut stats = GcStats::default();
        let live = OBSERVED_LIVE_WORDS;
        let at8 = result.ns_per_word(8).unwrap();
        let pause = Duration::from_nanos((at8 * 3.0 * live as f64) as u64);
        let seen = observe(&mut stats, Some(&result), Cause::Full, live, pause, 8).unwrap();
        assert!((2990..=3010).contains(&seen.slowdown_permille), "{seen:?}");
        assert!(
            !seen.mismatch,
            "one collection past the factor is no mismatch"
        );
        assert_eq!((stats.observed, stats.copy_mismatch), (1, false));
        // Not observed: requested, below 64 MiB, or without a count-up.
        assert_eq!(
            observe(&mut stats, Some(&result), Cause::Requested, live, pause, 8),
            None
        );
        assert_eq!(
            observe(&mut stats, Some(&result), Cause::Full, live - 1, pause, 8),
            None
        );
        assert_eq!(observe(&mut stats, None, Cause::Full, live, pause, 8), None);
        assert_eq!(stats.observed, 1);
    }

    /// The observer's factor (D.5; slice WS-P9.1): 2.5 times the count-up's time per live word,
    /// the release machine's reading; a mismatch is at least 4 of the last 8 observed collections
    /// past it, never fewer, never collections below it, and a later run of collections below it
    /// clears it. Nothing else of the stats changes.
    #[test]
    fn the_observer_flags_four_of_eight_past_its_factor() {
        assert_eq!(OBSERVER_FACTOR, Some(2_500));
        let mut probe = Synthetic::new(2_000.0, 2.5, 8);
        let result = decide(&plan(15), &mut probe);
        let live = OBSERVED_LIVE_WORDS;
        let at8 = result.ns_per_word(8).unwrap();
        let pause = |times: f64| Duration::from_nanos((at8 * times * live as f64) as u64);
        let observe_at = |stats: &mut GcStats, times: f64| {
            observe(stats, Some(&result), Cause::Full, live, pause(times), 8).unwrap()
        };
        // Below the factor, however many: the release machine's highest counted reading, 1.854.
        let mut stats = GcStats::default();
        for _ in 0..8 {
            assert!(!observe_at(&mut stats, 1.9).mismatch);
        }
        assert_eq!((stats.observed, stats.observed_window), (8, 0));
        // Three of eight past it: no mismatch; the fourth: a mismatch.
        for _ in 0..3 {
            assert!(!observe_at(&mut stats, 2.6).mismatch);
        }
        assert!(observe_at(&mut stats, 2.6).mismatch);
        assert!(stats.copy_mismatch);
        assert_eq!(stats.observed_window.count_ones(), 4);
        // Five collections below it push four of the eight past ones out of the window.
        for _ in 0..4 {
            observe_at(&mut stats, 1.0);
        }
        assert!(
            stats.copy_mismatch,
            "the window still holds four past the factor"
        );
        assert!(!observe_at(&mut stats, 1.0).mismatch);
        assert!(!stats.copy_mismatch);
    }

    /// The real count-up on this machine (untimed: its bounds only): the knee within the floor
    /// and the cap, V₀ within the sweep's sizes, the steps on a copy beyond the cache, the copy
    /// threads kept those of the knee and placed as the pool says, the result in the pool. Under
    /// load the budget may end before the knee's first step (`scripts/check.sh` met it once,
    /// slice WS-R1P.6, 2026-11-13): then D.6's fallback is asserted instead — the plan's
    /// fallback count, no step and no copy thread kept —, as the count-up's run test of
    /// `manytalk` accepts it (the integrator's ruling of 2026-11-13, ADR-032's notes of
    /// WS-R1P.2); the decision's logic stays covered on synthetic timings above.
    #[test]
    fn the_count_up_runs_on_a_scratch_heap() {
        let topology = mt_platform::topology();
        let cap = topology.cores().saturating_sub(1).max(1);
        let plan = CountUpPlan::for_machine(cap, topology.cache_bytes);
        let pool = CopyPool::new(Some(mt_platform::ThreadPlacement::new(
            &topology,
            mt_platform::Placement::Compact,
        )));
        let result = count_up(&pool, &plan);
        // The sweep's sizes as copied (slice WS-K21): V₀ is the copy two threads beat one on, and
        // the graph grows by whole trees, a little past the size asked (`count`), so a V₀ found at
        // the sweep's last size lies past `SWEEP_LAST_WORDS` (527 208 words under `--release`
        // beside the other tests, where two threads won only there).
        let largest = result
            .sweep
            .iter()
            .map(|(one, _)| usize::try_from(one.words).unwrap_or(usize::MAX))
            .fold(SWEEP_LAST_WORDS, usize::max);
        let in_the_sweep = |words: usize| (SWEEP_FIRST_WORDS..=largest).contains(&words);
        // Two cores with SMT, a small rented machine's, have a cap of one: nothing is counted.
        if cap < 2 {
            assert_eq!(result.ended, Ended::OneCore, "{result:?}");
            assert!(result.falls_back(), "{result:?}");
            assert!(result.sweep.is_empty(), "{result:?}");
            assert_eq!(result.break_even_words, 0, "{result:?}");
        }
        let kept = if result.falls_back() {
            if cap >= 2 {
                assert_eq!(result.ended, Ended::Budget, "{result:?}");
            }
            assert!(result.steps.is_empty(), "{result:?}");
            assert_eq!(result.knee, plan.fallback.max(1), "{result:?}");
            assert!(
                result.break_even_words == 0 || in_the_sweep(result.break_even_words),
                "{result:?}"
            );
            0
        } else {
            assert!((1..=cap).contains(&result.knee), "{result:?}");
            assert!(in_the_sweep(result.break_even_words), "{result:?}");
            result.knee - 1
        };
        assert_eq!(pool.threads(), kept, "{result:?}");
        assert_eq!(pool.count_up(), Some(&result));
        // The graph as built (slice WS-R1P.7): the salt at the plan's share.
        let graph = result.graph;
        if graph.words > 0 {
            let share = graph.salt_words as f64 * 1000.0 / graph.words as f64;
            assert!(
                (share - f64::from(plan.salt_permille)).abs() <= 10.0,
                "{result:?}"
            );
        }
        if let Some(first) = result.steps.first() {
            assert_eq!(first.threads, 2);
            assert!(first.words >= plan.knee_words() as u64, "{first:?}");
        }
        // The session's heap takes the pool's threads over.
        let heap = pool.lend(|| Heap::new(HeapConfig::default()));
        assert_eq!(heap.copy_threads_created(), kept);
        drop(heap);
    }

    /// A scratch graph on a real scratch heap made as the count-up makes it, for `plan`, with a
    /// budget long enough for a debug build.
    fn salted_scratch(plan: &CountUpPlan) -> (CopyPool, Scratch) {
        let pool = CopyPool::new(None);
        let plan = CountUpPlan {
            budget: Duration::from_secs(600),
            ..plan.clone()
        };
        let shared = crate::SharedHeap::try_with_copiers(
            scratch_config(&plan),
            pool.shared().clone(),
            crate::ClassTable::with_capacity(SCRATCH_CLASSES),
        )
        .expect("the scratch heap");
        let heap = shared.attach(WorkerId(0));
        let class = scratch_class(&heap).expect("the scratch class");
        let scratch = Scratch::new(heap, class, &plan, Instant::now());
        (pool, scratch)
    }

    /// The knob's values (ADR-032 D.4's amendment of slice WS-R1P.7): a per mille from 0 to
    /// `MAX_SALT_PERMILLE`, anything else refused.
    #[test]
    fn the_knob_reads_a_per_mille() {
        assert_eq!(parse_salt("0"), Ok(0));
        assert_eq!(parse_salt(" 250\n"), Ok(250));
        assert_eq!(parse_salt("700"), Ok(MAX_SALT_PERMILLE));
        for bad in ["701", "-1", "0.25", "", "half"] {
            let error = parse_salt(bad).unwrap_err();
            assert!(error.contains(SALT_KNOB), "{error}");
        }
        // Without the measuring feature's variable, a plan takes the built share.
        if std::env::var_os(SALT_KNOB).is_none() {
            assert_eq!(
                CountUpPlan::for_machine(15, None).salt_permille,
                SALT_PERMILLE
            );
        }
    }

    /// The knee knob's values (slice WS-R1P.8): a whole multiple from 1 to `MAX_KNEE_TIMES`,
    /// anything else refused; without the measuring feature's variable a plan's multiple is 1.
    #[test]
    fn the_knee_knob_reads_a_whole_multiple() {
        assert_eq!(parse_knee_times("1"), Ok(1));
        assert_eq!(parse_knee_times(" 4\n"), Ok(4));
        assert_eq!(parse_knee_times("16"), Ok(MAX_KNEE_TIMES));
        for bad in ["0", "17", "-1", "2.5", "", "twice"] {
            let error = parse_knee_times(bad).unwrap_err();
            assert!(error.contains(KNEE_TIMES_KNOB), "{error}");
        }
        if std::env::var_os(KNEE_TIMES_KNOB).is_none() {
            let as_built = CountUpPlan::for_machine(15, Some(16 << 20));
            assert_eq!(as_built.knee_times, 1);
            assert_eq!(as_built.knee_words(), as_built.scratch_words);
        }
    }

    /// The knee's copy at a multiple (slice WS-R1P.8): `scratch_words` times it, cut at
    /// `MAX_KNEE_COPY_BYTES` and at the ceiling, never below the copy as built; at 1 the copy as
    /// built whatever the bounds, so a shipped plan is unchanged; a copy as built over the bounds
    /// stays over them at any multiple. The count-up's steps copy the cut size, and the rule, the
    /// steps and the budget are the plan's as built.
    #[test]
    fn the_knee_copy_is_its_multiple_cut_at_the_cap_and_the_ceiling() {
        let built = (20 << 20) / 8;
        let at = |times: u32| CountUpPlan {
            knee_times: times,
            ..plan(15)
        };
        assert_eq!(at(1).knee_words(), built);
        assert_eq!(at(2).knee_words(), 2 * built);
        assert_eq!(at(8).knee_words(), 8 * built, "160 MiB: under the cap");
        let cap = (MAX_KNEE_COPY_BYTES / 8) as usize;
        assert_eq!(at(16).knee_words(), cap, "320 MiB asked: cut at 256 MiB");
        assert!(at(16).knee_fits());
        assert_eq!(at(99).knee_words(), cap, "held at MAX_KNEE_TIMES");
        // The ceiling cuts too: one holding a copy of 60 MiB cuts 4 times (80 MiB) to it.
        let ceiling = |times: u32, bytes: u64| CountUpPlan {
            ceiling_bytes: bytes,
            ..at(times)
        };
        let sixty = (60 << 20) / 8;
        assert_eq!(ceiling(4, footprint_bytes(sixty)).knee_words(), sixty);
        assert!(ceiling(4, footprint_bytes(sixty)).knee_fits());
        assert_eq!(ceiling(2, footprint_bytes(sixty)).knee_words(), 2 * built);
        // A ceiling below the copy as built: the copy as built at any multiple, unfit (#memory).
        let tight = footprint_bytes(SWEEP_LAST_WORDS);
        for times in [1, 2, 8] {
            assert_eq!(ceiling(times, tight).knee_words(), built, "{times}");
            assert!(!ceiling(times, tight).knee_fits(), "{times}");
        }
        // A copy as built past the cap (an L3 of 512 MiB) stays past it at any multiple.
        let large = CountUpPlan {
            knee_times: 4,
            ..CountUpPlan::for_machine(63, Some(512 << 20))
        };
        assert_eq!(large.knee_words(), large.scratch_words);
        assert!(!large.knee_fits());
        // The count-up copies the cut size at the plan's steps; the budget is the plan's.
        for times in [1u32, 2, 4, 8] {
            let mut probe = Synthetic::new(2_000.0, 2.5, 8);
            let result = decide(&at(times), &mut probe);
            assert_eq!(result.ended, Ended::Knee, "{times}");
            let counted: Vec<usize> = result.steps.iter().map(|r| r.threads).collect();
            assert_eq!(counted, vec![2, 4, 8, 15], "{times}");
            assert!(
                result
                    .steps
                    .iter()
                    .all(|r| r.words == (times as usize * built) as u64),
                "{times}: {result:?}"
            );
            assert_eq!(at(times).budget, BUDGET);
            assert_eq!(
                at(times).scratch_words,
                built,
                "beyond_cache_words unchanged"
            );
        }
    }

    /// A fixed cost per copy and thread hides a step's gain on a short copy and shows it on a
    /// longer one (slice WS-R1P.8's hypothesis, on synthetic timings alone): with 60 µs a thread
    /// on top of a copy shared by up to 16 threads, the copy as built stops at eight and a copy of
    /// eight times its size reaches the cap. The release machine's reading is in
    /// `benches/RESULTS.md`.
    #[test]
    fn a_longer_knee_copy_outgrows_a_fixed_cost_per_thread() {
        let knee_at = |times: u32| {
            let mut probe = Synthetic::new(60_000.0, 2.5, 16);
            decide(
                &CountUpPlan {
                    knee_times: times,
                    ..plan(15)
                },
                &mut probe,
            )
        };
        assert_eq!((knee_at(1).knee, knee_at(1).ended), (8, Ended::Knee));
        assert_eq!((knee_at(8).knee, knee_at(8).ended), (15, Ended::Cores));
    }

    /// The stride knob's values (slice WS-R1P.8): a divisor of `PAGE_REF_STRIDE`, anything else
    /// refused; without the measuring feature's variable a plan's stride is the one as built.
    #[test]
    fn the_stride_knob_reads_a_divisor_of_64() {
        for k in [1, 2, 4, 8, 16, 32, 64] {
            assert_eq!(parse_ref_stride(&format!(" {k}\n")), Ok(k));
        }
        for bad in ["0", "3", "48", "128", "-1", "", "dense"] {
            let error = parse_ref_stride(bad).unwrap_err();
            assert!(error.contains(REF_STRIDE_KNOB), "{error}");
        }
        if std::env::var_os(REF_STRIDE_KNOB).is_none() {
            assert_eq!(
                CountUpPlan::for_machine(15, None).ref_stride,
                PAGE_REF_STRIDE
            );
        }
    }

    /// The pages' reference stride (slice WS-R1P.8) on a real scratch heap: every stride builds
    /// the objects of the stride as built, in the same order and of the same sizes, and only adds
    /// references; the references counted ([`Graph::refs`]) are the graph's slots that are not
    /// null, every one of them reached by a collection of the roots; a page after the first tree
    /// holds one every `k`th slot; a stride that does not divide 64 builds the graph as built.
    #[test]
    fn a_smaller_stride_adds_references_to_the_same_objects() {
        let words = SWEEP_LAST_WORDS;
        let build = |stride: usize| {
            let (pool, mut scratch) = salted_scratch(&CountUpPlan {
                salt_permille: 0,
                ref_stride: stride,
                nil_stand_in: false,
                ..CountUpPlan::for_machine(4, None)
            });
            scratch.grow(words).expect("the graph grows");
            (pool, scratch)
        };
        let shape = |scratch: &Scratch| -> Vec<usize> {
            scratch
                .log
                .iter()
                .map(|&(raw, _)| scratch.heap.len(Oop::from_raw(raw)))
                .collect()
        };
        let linked = |scratch: &Scratch| -> u64 {
            let mut n = 0u64;
            for &(raw, _) in &scratch.log {
                let oop = Oop::from_raw(raw);
                for i in 0..scratch.heap.len(oop) {
                    n += u64::from(scratch.heap.slot(oop, i) != Oop::NULL);
                }
            }
            n
        };
        let (_p, as_built) = build(PAGE_REF_STRIDE);
        let built_shape = shape(&as_built);
        let mut last = linked(&as_built);
        assert_eq!(as_built.graph().refs, last);
        for stride in [8, 1] {
            let (_p, mut scratch) = build(stride);
            assert_eq!(shape(&scratch), built_shape, "{stride}: the same objects");
            let refs = scratch.graph().refs;
            assert_eq!(refs, linked(&scratch), "{stride}");
            assert!(refs > last, "{stride}: {refs} against {last}");
            last = refs;
            // A page of the last tree: one reference every `stride`th slot, null between.
            let page = scratch
                .log
                .iter()
                .rev()
                .map(|&(raw, _)| Oop::from_raw(raw))
                .find(|&o| scratch.heap.len(o) == PAGE_SLOTS)
                .expect("a page");
            for i in 0..PAGE_SLOTS {
                assert_eq!(
                    scratch.heap.slot(page, i) != Oop::NULL,
                    i.is_multiple_of(stride),
                    "{stride}: slot {i}"
                );
            }
            // Live: a collection of the roots copies every word allocated.
            let graph = scratch.graph();
            let reading = scratch.copy(words, 1).expect("the copy");
            assert!(
                reading.words >= graph.words as u64 && reading.words - (graph.words as u64) < 64,
                "{stride}: copied {} of {} words",
                reading.words,
                graph.words
            );
        }
        let (_p, odd) = build(48);
        assert_eq!(odd.ref_stride, PAGE_REF_STRIDE);
        assert_eq!(odd.graph().refs, as_built.graph().refs);
    }

    /// The `nil` knob's values (slice WS-R1P.8): `0` or `1`, anything else refused; without the
    /// measuring feature's variable a plan's scratch has no `nil` of its own.
    #[test]
    fn the_nil_knob_reads_zero_or_one() {
        assert_eq!(parse_nil("0"), Ok(false));
        assert_eq!(parse_nil(" 1\n"), Ok(true));
        for bad in ["2", "yes", "", "-1"] {
            let error = parse_nil(bad).unwrap_err();
            assert!(error.contains(NIL_KNOB), "{error}");
        }
        if std::env::var_os(NIL_KNOB).is_none() {
            assert!(!CountUpPlan::for_machine(15, None).nil_stand_in);
        }
    }

    /// The scratch's own `nil` (slice WS-R1P.8) on a real scratch heap, at the stride as built and
    /// at eight: the heap's `nil` is one empty object made before the graph; every slot that is a
    /// null word without it refers to it, every linked slot is the same, the objects after it
    /// those as built in order and size, so that `Graph::slots` slots all hold references; a
    /// collection of the roots copies every word and forwards the `nil` as the heap's root, every
    /// empty slot then referring to its copy.
    #[test]
    fn the_nil_stand_in_fills_every_empty_slot() {
        let words = SWEEP_LAST_WORDS;
        for stride in [PAGE_REF_STRIDE, 8] {
            let build = |nil: bool| {
                let (pool, mut scratch) = salted_scratch(&CountUpPlan {
                    salt_permille: 0,
                    ref_stride: stride,
                    nil_stand_in: nil,
                    ..CountUpPlan::for_machine(4, None)
                });
                scratch.grow(words).expect("the graph grows");
                (pool, scratch)
            };
            let (_p0, plain) = build(false);
            let (_p1, mut with) = build(true);
            let nil = with.heap.nil();
            assert_ne!(nil, Oop::NULL, "{stride}");
            assert_eq!(plain.heap.nil(), Oop::NULL, "{stride}");
            assert_eq!(Oop::from_raw(with.log[0].0), nil, "{stride}: made first");
            assert_eq!(with.heap.len(nil), 0);
            assert_eq!(with.log.len(), plain.log.len() + 1, "{stride}");
            for (&(a, _), &(b, _)) in plain.log.iter().zip(&with.log[1..]) {
                let (a, b) = (Oop::from_raw(a), Oop::from_raw(b));
                assert_eq!(plain.heap.len(a), with.heap.len(b), "{stride}");
                for i in 0..plain.heap.len(a) {
                    let (x, y) = (plain.heap.slot(a, i), with.heap.slot(b, i));
                    if x == Oop::NULL {
                        assert_eq!(y, nil, "{stride}: an empty slot refers to the nil");
                    } else {
                        assert_ne!(y, nil, "{stride}: a linked slot stays linked");
                    }
                }
            }
            let (g0, g1) = (plain.graph(), with.graph());
            assert_eq!((g1.refs, g1.slots), (g0.refs, g0.slots), "{stride}");
            assert!(g1.nil && !g0.nil);
            assert_eq!(g1.words, g0.words + crate::space::HEADER_WORDS);
            let reading = with.copy(words, 2).expect("the copy");
            assert!(
                reading.words >= g1.words as u64 && reading.words - (g1.words as u64) < 64,
                "{stride}: copied {} of {} words",
                reading.words,
                g1.words
            );
            let moved = with.heap.nil();
            assert_ne!(moved, nil, "{stride}: the nil forwarded");
            let slots: Vec<Oop> = with
                .roots
                .iter()
                .flat_map(|&r| (0..with.heap.len(r)).map(move |i| (r, i)))
                .map(|(r, i)| with.heap.slot(r, i))
                .collect();
            assert!(
                slots.contains(&moved) && !slots.contains(&nil),
                "{stride}: the roots' empty slots refer to the nil's copy"
            );
        }
    }

    /// The salt (D105; slice WS-R1P.7) at shares up to `MAX_SALT_PERMILLE`, on a real scratch
    /// heap: **at its share** of the graph's words (within one percentage point); **live**, every
    /// word allocated copied by a collection of the roots alone, so every salt object is reached
    /// from its tree's pages; **small**, 0 to `SALT_MAX_SLOTS` slots; **scattered**, in address
    /// order after nearly every page and leaf, its longest run a few times a place's share, never
    /// a block; and **beside the same trees**, the trees and pages of every share those of share 0,
    /// object for object, at share 0 no salt at all.
    #[test]
    fn the_salt_is_live_scattered_and_at_its_share() {
        let words = SWEEP_LAST_WORDS;
        let own_sizes = |scratch: &Scratch| -> Vec<usize> {
            scratch
                .log
                .iter()
                .filter(|(_, salt)| !salt)
                .map(|&(raw, _)| scratch.heap.len(Oop::from_raw(raw)))
                .collect()
        };
        let plain = {
            let (_pool, mut scratch) = salted_scratch(&CountUpPlan {
                salt_permille: 0,
                ref_stride: PAGE_REF_STRIDE,
                nil_stand_in: false,
                ..CountUpPlan::for_machine(4, None)
            });
            scratch.grow(words).expect("the graph grows");
            assert_eq!((scratch.salt_words, scratch.salt_objects), (0, 0));
            assert!(scratch.log.iter().all(|(_, salt)| !salt));
            own_sizes(&scratch)
        };
        for permille in [100u32, 250, 500, MAX_SALT_PERMILLE] {
            let (_pool, mut scratch) = salted_scratch(&CountUpPlan {
                salt_permille: permille,
                ref_stride: PAGE_REF_STRIDE,
                nil_stand_in: false,
                ..CountUpPlan::for_machine(4, None)
            });
            scratch.grow(words).expect("the graph grows");
            let graph = scratch.graph();
            assert!(graph.words >= words, "{permille}: {graph:?}");
            let share = graph.salt_words as f64 * 1000.0 / graph.words as f64;
            assert!(
                (share - f64::from(permille)).abs() <= 10.0,
                "{permille}: the salt came to {share:.1} per mille ({graph:?})"
            );
            // Small: 0 to 3 slots each.
            for &(raw, salt) in &scratch.log {
                if salt {
                    assert!(scratch.heap.len(Oop::from_raw(raw)) <= SALT_MAX_SLOTS);
                }
            }
            // The same trees and pages as share 0's, in the same order.
            let own = own_sizes(&scratch);
            assert!(own.len() < plain.len() + 200, "{permille}");
            let common = own.len().min(plain.len());
            assert_eq!(own[..common], plain[..common], "{permille}");
            // Scattered: in address order, the places followed by salt and the longest run.
            let mut by_address = scratch.log.clone();
            by_address.sort_unstable();
            let followed = by_address.windows(2).filter(|w| !w[0].1 && w[1].1).count() as u64;
            let places = scratch.trees * SALT_PLACES as u64;
            assert!(
                followed * 100 >= places * 95,
                "{permille}: {followed} of {places} places followed by salt"
            );
            let (mut run, mut longest) = (0usize, 0usize);
            for &(raw, salt) in &by_address {
                if salt {
                    run += scratch.heap.object_words(Oop::from_raw(raw));
                    longest = longest.max(run);
                } else {
                    run = 0;
                }
            }
            let per_place = graph.salt_words / places as usize;
            assert!(
                longest <= 3 * per_place + 2 * (crate::space::HEADER_WORDS + SALT_MAX_SLOTS),
                "{permille}: a run of {longest} salt words, {per_place} a place"
            );
            // Live: a collection of the roots alone copies every word allocated.
            let reading = scratch.copy(words, 1).expect("the copy");
            assert!(
                reading.words >= graph.words as u64 && reading.words - (graph.words as u64) < 64,
                "{permille}: copied {} of {} words",
                reading.words,
                graph.words
            );
            assert!(graph.built > Duration::ZERO);
        }
    }

    /// The probe's synthetic collections (D108; slice WS-R1P.9): the release machine's rung 10
    /// as a heap whose copy takes `ns_per_word` at the knee's eight threads and `faster` times
    /// less at the next step, V₀ 143 KiB, the count-up's cap 15.
    mod probe {
        use super::*;

        const V0: usize = (143 << 10) / 8;
        const KNEE: usize = 8;
        const CAP: usize = 15;
        /// 160 MiB live, past the observer's 64 MiB.
        const LIVE: usize = 20 << 20;

        /// A collection of `live` words after one of `prev_live`, offered `offered` threads, at
        /// `ns_per_word`, the `n`th of the heap.
        fn seen(
            cause: Cause,
            prev_live: usize,
            live: usize,
            offered: usize,
            ns_per_word: f64,
            n: u64,
        ) -> ProbeInput {
            ProbeInput {
                cause,
                prev_live,
                offered,
                joined: offered,
                live,
                pause: Duration::from_nanos((live as f64 * ns_per_word) as u64),
                observed: cause == Cause::Full && live >= OBSERVED_LIVE_WORDS,
                cap: CAP,
                collection: n,
                labelled: false,
            }
        }

        /// Runs `n` collections of a heap that stays at `live` words through `probe`, each copy at
        /// the threads the probe chooses taking 0.5 ns a word at eight and `at15` at fifteen
        /// threads; answers the threads each was offered.
        fn run(probe: &mut GcProbe, causes: &[Cause], live: usize, at15: f64) -> Vec<usize> {
            let mut prev = 3 << 20;
            let mut offered = Vec::new();
            for (n, &cause) in causes.iter().enumerate() {
                let k =
                    per_collection_threads(probe.count_for(cause, KNEE, V0, prev, false), V0, prev);
                let ns = if k >= CAP { at15 } else { 0.5 };
                probe.after(KNEE, V0, seen(cause, prev, live, k, ns, n as u64));
                offered.push(k);
                prev = live;
            }
            offered
        }

        #[test]
        fn the_knob_reads_zero_or_one() {
            assert_eq!(parse_probe("0"), Ok(false));
            assert_eq!(parse_probe(" 1\n"), Ok(true));
            for bad in ["2", "yes", "", "-1"] {
                let error = parse_probe(bad).unwrap_err();
                assert!(error.contains(PROBE_KNOB), "{error}");
            }
        }

        /// The probe's next count is the count-up's next step, as `for_machine` makes the steps.
        #[test]
        fn the_next_count_is_the_count_ups_next_step() {
            assert_eq!(next_step(8, 15), Some(15));
            assert_eq!(next_step(4, 15), Some(8));
            assert_eq!(next_step(15, 15), None);
            assert_eq!(next_step(1, 15), Some(2));
            assert_eq!(next_step(16, 63), Some(32));
            assert_eq!(next_step(32, 63), Some(63));
            for cap in 1..=70 {
                let steps = CountUpPlan::for_machine(cap, None).steps;
                for k in 1..=cap + 1 {
                    assert_eq!(
                        next_step(k, cap),
                        steps.iter().copied().find(|&s| s > k),
                        "{k} under {cap}"
                    );
                }
            }
        }

        /// A probe that wins is kept: the first observed collection at the knee is the comparison
        /// and arms the step of 15; the next full collection copies at 15, 25 % faster a word, and
        /// 15 is the count in use for every collection after it, requested ones too; the cap ends
        /// the probe.
        #[test]
        fn a_probe_that_wins_is_kept() {
            let mut probe = GcProbe::new(true);
            use Cause::{Full, Requested};
            let offered = run(&mut probe, &[Full, Full, Requested, Full], LIVE, 0.4);
            assert_eq!(offered, vec![8, 15, 15, 15]);
            assert_eq!(probe.in_use(KNEE), 15);
            assert!(probe.ended() && probe.armed().is_none());
            let r = probe.readings();
            assert_eq!(r.len(), 1, "{r:?}");
            assert_eq!(r[0].outcome, ProbeOutcome::Kept);
            assert_eq!((r[0].collection, r[0].base_collection), (1, 0));
            assert_eq!((r[0].threads, r[0].base_threads), (15, 8));
            assert_eq!(r[0].gain_permille, 1250);
            assert_eq!(r[0].live_words, LIVE as u64);
        }

        /// A probe that loses goes back: 15 threads only 3 % faster than eight (less than the
        /// count-up's 5 %), the count goes back to eight and the probe stops for the session —
        /// later collections at eight, however they would read.
        #[test]
        fn a_probe_that_loses_goes_back() {
            let mut probe = GcProbe::new(true);
            let offered = run(&mut probe, &[Cause::Full; 6], LIVE, 0.5 / 1.03);
            assert_eq!(offered, vec![8, 15, 8, 8, 8, 8]);
            assert_eq!(probe.in_use(KNEE), 8);
            assert!(probe.ended());
            let r = probe.readings();
            assert_eq!(r.len(), 1);
            assert_eq!(
                (r[0].outcome, r[0].gain_permille),
                (ProbeOutcome::Back, 1030)
            );
            // A gain of exactly 5 % is kept, the count-up's rule (`>=`).
            let mut edge = GcProbe::new(true);
            run(&mut edge, &[Cause::Full; 2], LIVE, 0.5 / 1.05);
            assert_eq!(edge.readings()[0].outcome, ProbeOutcome::Kept);
            // Slower at 15 than at eight: back too.
            let mut slower = GcProbe::new(true);
            run(&mut slower, &[Cause::Full; 3], LIVE, 0.6);
            assert_eq!(slower.readings()[0].outcome, ProbeOutcome::Back);
            assert_eq!(slower.in_use(KNEE), 8);
        }

        /// The cap: from a knee of four the probe tries 8 and then 15 and stops there; from a knee
        /// at the cap it tries nothing; a Threadripper's 16 tries 32 and then 63.
        #[test]
        fn the_probe_climbs_to_the_cap_and_stops() {
            let mut probe = GcProbe::new(true);
            let mut prev = LIVE;
            let mut ns = 1.0;
            for n in 0..5 {
                let k = per_collection_threads(
                    probe.count_for(Cause::Full, 4, V0, prev, false),
                    V0,
                    prev,
                );
                probe.after(4, V0, seen(Cause::Full, prev, LIVE, k, ns, n));
                ns *= 0.8;
                prev = LIVE;
            }
            let steps: Vec<(u32, u32, ProbeOutcome)> = probe
                .readings()
                .iter()
                .map(|r| (r.base_threads, r.threads, r.outcome))
                .collect();
            assert_eq!(
                steps,
                vec![(4, 8, ProbeOutcome::Kept), (8, 15, ProbeOutcome::Kept)]
            );
            assert_eq!(probe.in_use(4), CAP);
            assert!(probe.ended());
            // The knee at the cap: nothing to try.
            let mut capped = GcProbe::new(true);
            capped.after(CAP, V0, seen(Cause::Full, LIVE, LIVE, CAP, 0.5, 0));
            assert!(capped.ended() && capped.readings().is_empty());
            assert_eq!(capped.armed(), None);
            assert_eq!(capped.count_for(Cause::Full, CAP, V0, LIVE, false), CAP);
            // A Threadripper's cap of 63, its knee 16: 32, then 63.
            let mut wide = GcProbe::new(true);
            let tr = |n, offered, ns| ProbeInput {
                cap: 63,
                ..seen(Cause::Full, LIVE, LIVE, offered, ns, n)
            };
            wide.after(16, V0, tr(0, 16, 1.0));
            assert_eq!(wide.count_for(Cause::Full, 16, V0, LIVE, false), 32);
            wide.after(16, V0, tr(1, 32, 0.8));
            assert_eq!(wide.count_for(Cause::Full, 16, V0, LIVE, false), 63);
            wide.after(16, V0, tr(2, 63, 0.79));
            assert_eq!(wide.in_use(16), 32, "63 gained 1.3 %: back to 32");
            assert!(wide.ended());
        }

        /// No probe where the rules exclude one: switched off; requested collections, neither
        /// compared nor probed; collections under 64 MiB live; no count-up to observe with
        /// (`--gc-threads`, a Level 0 form under the reference executor, D.6's fallback: the
        /// observer compares nothing); V₀'s rule leaving the step no more threads.
        #[test]
        fn no_probe_where_the_rules_exclude_one() {
            // Off: the count in use is the knee, always.
            let mut off = GcProbe::new(false);
            assert_eq!(run(&mut off, &[Cause::Full; 4], LIVE, 0.1), vec![8; 4]);
            assert!(off.readings().is_empty() && off.armed().is_none());
            // Requested collections only: nothing compared, nothing armed.
            let mut requested = GcProbe::new(true);
            assert_eq!(
                run(&mut requested, &[Cause::Requested; 4], LIVE, 0.1),
                vec![8; 4]
            );
            assert!(requested.armed().is_none() && requested.readings().is_empty());
            // Under 64 MiB live: never observed, never armed.
            let mut small = GcProbe::new(true);
            let below = OBSERVED_LIVE_WORDS - 1;
            assert_eq!(run(&mut small, &[Cause::Full; 4], below, 0.1), vec![8; 4]);
            assert!(small.armed().is_none() && small.readings().is_empty());
            // No count-up: the observer compares nothing, so nothing is armed.
            let mut unobserved = GcProbe::new(true);
            for n in 0..4 {
                let input = ProbeInput {
                    observed: false,
                    ..seen(Cause::Full, LIVE, LIVE, KNEE, 0.5, n)
                };
                assert_eq!(unobserved.after(KNEE, V0, input), None);
            }
            assert!(unobserved.armed().is_none());
            // An armed probe waits while L is under 64 MiB, and for a full collection.
            let mut waits = GcProbe::new(true);
            waits.after(KNEE, V0, seen(Cause::Full, 3 << 20, LIVE, KNEE, 0.5, 0));
            assert_eq!(waits.armed(), Some(15));
            assert_eq!(waits.count_for(Cause::Full, KNEE, V0, below, false), KNEE);
            assert_eq!(
                waits.count_for(Cause::Requested, KNEE, V0, LIVE, false),
                KNEE
            );
            assert_eq!(waits.wanted(KNEE, V0, below), None);
            assert_eq!(waits.wanted(KNEE, V0, LIVE), Some(15));
            assert_eq!(waits.count_for(Cause::Full, KNEE, V0, LIVE, false), 15);
            // An image's save and the count-up's own copies are never probed.
            assert_eq!(waits.probing(Cause::Save, KNEE, V0, LIVE, false), None);
            assert_eq!(
                waits.probing(Cause::CountUp(8), KNEE, V0, LIVE, false),
                None
            );
            // V₀'s rule: with V₀ a tenth of L the step's count comes to ten threads, more than
            // eight, a probe; with V₀ an eighth of L both come to eight, so nothing is probed.
            assert_eq!(per_collection_threads(15, LIVE / 10, LIVE), 10);
            assert_eq!(
                waits.probing(Cause::Full, KNEE, LIVE / 10, LIVE, false),
                Some(15)
            );
            assert_eq!(waits.wanted(KNEE, LIVE / 10, LIVE), Some(10));
            assert_eq!(
                waits.probing(Cause::Full, KNEE, LIVE / 8, LIVE, false),
                None
            );
            assert_eq!(waits.wanted(KNEE, LIVE / 8, LIVE), None);
            assert_eq!(
                waits.count_for(Cause::Full, KNEE, LIVE / 8, LIVE, false),
                KNEE
            );
        }

        /// A probe that cannot be compared is read as one not kept: its copy fell under 64 MiB
        /// live, or fewer threads than its step were offered (a copy thread refused).
        #[test]
        fn a_probe_that_cannot_be_compared_goes_back() {
            for (live, offered) in [(OBSERVED_LIVE_WORDS - 1, 15), (LIVE, 12)] {
                let mut probe = GcProbe::new(true);
                probe.after(KNEE, V0, seen(Cause::Full, 3 << 20, LIVE, KNEE, 0.5, 0));
                let reading = probe
                    .after(KNEE, V0, seen(Cause::Full, LIVE, live, offered, 0.1, 1))
                    .expect("the probe's reading");
                assert_eq!(
                    (reading.outcome, reading.gain_permille),
                    (ProbeOutcome::Void, 0)
                );
                assert_eq!(probe.in_use(KNEE), KNEE);
                assert!(probe.ended());
                assert_eq!(probe.count_for(Cause::Full, KNEE, V0, LIVE, false), KNEE);
            }
        }

        /// No probe in an open attempt's collection (the integrator's addition of 2026-11-14): a
        /// full collection whose from-space holds an open attempt's chunk is neither the
        /// comparison nor the probe — it copies at the count in use, a slow contended copy (G.2's
        /// single-attempt graph) neither arms, compares, keeps nor ends anything —, and the armed
        /// probe waits for the next observed collection outside an attempt, against the same
        /// comparison.
        #[test]
        fn an_open_attempts_collection_is_neither_probe_nor_comparison() {
            let inside = |input: ProbeInput| ProbeInput {
                labelled: true,
                ..input
            };
            let mut probe = GcProbe::new(true);
            // The first observed collection inside an attempt: no comparison, nothing armed.
            assert_eq!(
                probe.after(
                    KNEE,
                    V0,
                    inside(seen(Cause::Full, 3 << 20, LIVE, KNEE, 0.5, 0))
                ),
                None
            );
            assert_eq!((probe.armed(), probe.passed()), (None, 1));
            // The next, outside one: the comparison, which arms 15.
            probe.after(KNEE, V0, seen(Cause::Full, LIVE, LIVE, KNEE, 0.5, 1));
            assert_eq!(probe.armed(), Some(15));
            // Inside an attempt with L past 64 MiB: the count in use, no reading, still armed.
            assert_eq!(probe.count_for(Cause::Full, KNEE, V0, LIVE, true), KNEE);
            assert_eq!(
                probe.after(
                    KNEE,
                    V0,
                    inside(seen(Cause::Full, LIVE, LIVE, KNEE, 1.3, 2))
                ),
                None
            );
            assert_eq!((probe.armed(), probe.passed()), (Some(15), 2));
            assert!(probe.readings().is_empty() && !probe.ended());
            assert_eq!(probe.in_use(KNEE), KNEE);
            // Collections under 64 MiB inside an attempt are not counted as passed.
            probe.after(
                KNEE,
                V0,
                inside(seen(Cause::Full, LIVE, LIVE / 4, KNEE, 1.3, 3)),
            );
            assert_eq!(probe.passed(), 2);
            // Outside again: the probe, read against collection 1, not the contended one.
            assert_eq!(probe.count_for(Cause::Full, KNEE, V0, LIVE, false), 15);
            let r = probe
                .after(KNEE, V0, seen(Cause::Full, LIVE, LIVE, 15, 0.4, 4))
                .expect("the probe");
            assert_eq!(
                (r.collection, r.base_collection, r.outcome, r.gain_permille),
                (4, 1, ProbeOutcome::Kept, 1250)
            );
            // Once kept, an attempt's collection copies at the count in use, 15.
            assert_eq!(probe.count_for(Cause::Full, KNEE, V0, LIVE, true), 15);
        }

        /// Rung 10's 1 GiB churn under the reference executor as WS-R1P.8's `gc-log` read it, a
        /// knee of 8: collection 1 (20 MiB words live, 9.87 ms) is the comparison, collection 2
        /// (123 Mi words, the growth's last) the probe at 15 — 54.50 ms, `ref-15`'s reading —,
        /// 11 % faster a word: kept, and the requested collections after it copy at 15.
        #[test]
        fn rung_10s_1_gib_churn_as_read() {
            let mut probe = GcProbe::new(true);
            let input = |cause, prev: usize, live: usize, offered, ms: f64, n| ProbeInput {
                pause: Duration::from_secs_f64(ms / 1e3),
                ..seen(cause, prev, live, offered, 0.0, n)
            };
            let k0 = probe.count_for(Cause::Full, KNEE, V0, 3_268_643, false);
            probe.after(
                KNEE,
                V0,
                input(Cause::Full, 3_268_643, 3_258_435, k0, 1.91, 0),
            );
            let k1 = probe.count_for(Cause::Full, KNEE, V0, 3_258_435, false);
            probe.after(
                KNEE,
                V0,
                input(Cause::Full, 3_258_435, 20_046_975, k1, 9.87, 1),
            );
            let k2 = probe.count_for(Cause::Full, KNEE, V0, 20_046_975, false);
            let r = probe
                .after(
                    KNEE,
                    V0,
                    input(Cause::Full, 20_046_975, 123_024_699, k2, 54.50, 2),
                )
                .expect("the probe");
            assert_eq!((k0, k1, k2), (8, 8, 15));
            assert_eq!(r.outcome, ProbeOutcome::Kept);
            assert!((1100..1130).contains(&r.gain_permille), "{r:?}");
            assert_eq!(
                probe.count_for(Cause::Requested, KNEE, V0, 123_024_699, false),
                15
            );
        }
    }

    /// A malformed cache report on a real scratch heap: the scratch is made for the sweep alone,
    /// no semispace nears `SPACE_STRIDE`, no step is read and no copy thread is kept. How the
    /// sweep ends is the machine's timing (slice WS-K21; ADR-032 D.4, D.6): it finds V₀ and stops
    /// at the copy that does not fit (`Memory`), or its budget ends first (`Budget`, a debug
    /// build's), both D.6's count; or two threads never beat one by `BREAK_EVEN_GAIN` up to 4 MiB
    /// (`NoBreakEven`, the knee 1), as under `--release` beside the other tests, where a second
    /// thread joins late. The decision itself is covered on synthetic timings above
    /// (`a_copy_past_256_mib_counts_no_knee`).
    #[test]
    fn a_malformed_cache_runs_the_sweep_alone() {
        let plan = CountUpPlan {
            fallback: 4,
            ..CountUpPlan::for_machine(15, Some(u64::MAX))
        };
        let pool = CopyPool::new(None);
        let result = count_up(&pool, &plan);
        let knee = match result.ended {
            Ended::Memory | Ended::Budget => 4,
            Ended::NoBreakEven => {
                assert_eq!(result.break_even_words, SWEEP_LAST_WORDS, "{result:?}");
                1
            }
            _ => panic!("the sweep alone ends so: {result:?}"),
        };
        assert_eq!(
            (result.knee, result.threads, pool.threads()),
            (knee, 0, 0),
            "{result:?}"
        );
        assert!(result.steps.is_empty(), "{result:?}");
        assert_eq!(pool.count_up(), Some(&result));
        // One core: nothing runs, no scratch heap made.
        let pool = CopyPool::new(None);
        let one = count_up(
            &pool,
            &CountUpPlan {
                fallback: 2,
                ..CountUpPlan::for_machine(1, None)
            },
        );
        assert_eq!(
            (one.ended, one.knee, one.sweep.len()),
            (Ended::OneCore, 2, 0)
        );
    }
}
