//! A heap with a configured interpreter, scheduler and ledger: what `build` (the boot phase),
//! `run`, `test` and `serve` share. The session is a thin driver over
//! [`mt_interp::Executor`] (ADR-011 A.1): every process a command creates is admitted into the
//! scheduler with a ledger record, and the executor loop runs it — with every other live
//! process interleaved — until it settles.
//!
//! # The boot phase (ADR-009)
//!
//! The image builder cannot run Smalltalk, so the instances it binds to the packages'
//! `#globals` (`Processor`, `Smalltalk`, `Transcript`) have every instance variable `nil`
//! after lowering. `manytalk build` therefore starts the interpreter on the fresh heap and
//! sends `Smalltalk bootstrap` ([`Session::boot`]) from an `Interpreter::new_shared_process`,
//! whose allocations carry `IMAGE_SHARED_TAG` and are readable by every later process; the
//! corpus method initialises the globals and the classes and checks the image. `run` and
//! `test` initialise nothing: they warn when an image is pre-boot
//! (`image_flags::IMAGE_FLAG_BOOTED` unset).
//!
//! # Results are inspected inside their process
//!
//! Objects a process allocates belong to its region; another process has no authority to read
//! them. A result is therefore printed by re-arming the same process with
//! `Interpreter::start_send` (`printString`) and re-admitting it under its pid
//! ([`Session::send_with`]), never from a second process.
//!
//! # Reference mode (ADR-011 A.1)
//!
//! The scheduler runs in `Mode::Reference { seed }` (`--seed N`, default 1): the quantum, the
//! band, the wake order and the yield at an unscripted checkpoint are drawn from the seed, so
//! a run replays from it; `--band-weights`, `--ledger-children`, `--ledger-endpoints`,
//! `--ledger-actors`, `--ledger-leases` and `--ledger-aggregates` configure the scheduler and the
//! ledger ([`RuntimeOptions`]), `--orec-stripes` the session's striped orec table (ADR-019
//! D.1), which the session installs in the authority tables before anything runs, and
//! `--speculation-window` the closed-child families' window (ADR-020 J.2), which it hands to the
//! session's `World`, read since WS-F4.2.
//!
//! # The clock (ADR-011 notes "WS-K3")
//!
//! Each command decides the clock sleeps are measured on ([`RuntimeOptions::clock`]): `test`
//! and the boot phase of `build` keep reference mode's virtual clock — a sleep ends as soon as
//! nothing else can run and no service operation is pending, so a test's interleaving stays a
//! function of its seed —, while `run` and `serve` sleep on the monotonic clock: a user who asks
//! for 200 ms waits 200 ms, and a served image, whose listener always has an accept pending,
//! still wakes its sleepers. They still draw every decision from the seed, but when a sleep ends
//! — and so what follows it — is real time's (replay need not reproduce timing, §32). The
//! parallel executor's clock is always monotonic.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use mt_boot::{
    BootOptions, ImageView, InspectError, LiveError, LiveWarning, OpenedImage, VERSIONS_BYTES,
    check_runnable, compile_doit_into_image, doit_warnings_in_image, image_flags, plan_corpus,
};
use mt_bytecode::EffectCategory;
use mt_core::layout::{RUNTIME_LAYOUT_VERSION, special_objects};
use mt_core::{Format, Oop, Pid, WorkerId};
use mt_heap::{Heap, Roots, SharedHeap};
use mt_interp::{Interpreter, PrimitiveRegistry, Run, Step, VmError};
use mt_ledger::{Capacities, Ledger};
use mt_process::Process;
use mt_sched::{Clock, DEFAULT_QUANTUM, DEFAULT_WEIGHTS, Mode, Scheduler};
use mt_syntax::tonel::{kernel_root_package, read_project, read_runtime_layout};
use mt_values::Values;

use crate::host::{CliHost, HostSettings, NetPool, ReportSink};
use crate::paste::{Word, command_line};
use crate::services::{BigIntegerAdapter, ValuesAdapter};

/// The image `run`, `test` and `serve` use when none is given and the environment names none:
/// `build/kernel.mtimage` in the working directory, where [`ensure_image`] also builds it from
/// the corpus when no image is found anywhere (ADR-021 G.1).
pub const DEFAULT_IMAGE: &str = "build/kernel.mtimage";

/// The environment variable that names the image when `--image` is absent (ADR-021 G.1,
/// slice H1.1): consulted after `--image` and before the working directory; a value that names
/// no file is an error, never silently skipped.
pub const IMAGE_ENV: &str = "MANYTALK_IMAGE";

/// The image's name beside the executable — the release archive's layout (ADR-021 G.1): the
/// last place [`ensure_image`] looks, so `./manytalk run --eval '3 + 4'` works from the unpacked
/// archive with no `--image` and no `build/`.
pub const BUNDLED_IMAGE: &str = "kernel.mtimage";

/// The corpus the default image is built from: `corpus/` in the working directory, then next
/// to the executable (ADR-021 G.1; the archive carries `corpus/` beside `manytalk`). A project's
/// kernel is found a third way too, the cargo checkout's that built the executable
/// ([`find_corpus`]; slice WS-CC3).
pub const DEFAULT_CORPUS: &str = "corpus";

/// The directory of the running executable, canonicalised (a symlink into `PATH` resolves to
/// the directory the binary really lives in, where the archive keeps `kernel.mtimage` and
/// `corpus/`); `None` when the host cannot tell.
pub fn executable_dir() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let exe = exe.canonicalize().unwrap_or(exe);
    exe.parent().map(Path::to_path_buf)
}

/// Where the binary found the kernel's corpus ([`find_corpus`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CorpusFound {
    /// `corpus/` in the working directory.
    WorkingDirectory,
    /// `corpus/` next to the executable: the release archive's layout.
    Executable,
    /// The `corpus/` of the cargo checkout the executable was built in ([`checkout_corpus`];
    /// slice WS-CC3).
    Checkout,
}

/// The kernel's corpus of an application project the binary finds without `--kernel`, and where
/// (ADR-021 G.1's order, ADR-035 B.2): `corpus/` in the working directory, else next to the
/// executable, else — for a binary a cargo checkout built, `<checkout>/target/<profile>/manytalk`
/// — the checkout's own ([`checkout_corpus`]; slice WS-CC3), so that a checkout's binary needs no
/// `--kernel` under `--project`. [`ensure_image`] does not take the third way (the review's m1):
/// it would build `build/kernel.mtimage` into whatever directory the command runs in.
pub fn find_corpus() -> Option<(PathBuf, CorpusFound)> {
    find_corpus_from(Path::new(DEFAULT_CORPUS), executable_dir().as_deref())
}

/// [`find_corpus`] from `here`, the working directory's `corpus/`, and `exe_dir`, the
/// executable's directory: the order alone, for the tests.
pub(crate) fn find_corpus_from(
    here: &Path,
    exe_dir: Option<&Path>,
) -> Option<(PathBuf, CorpusFound)> {
    if here.is_dir() {
        return Some((here.to_path_buf(), CorpusFound::WorkingDirectory));
    }
    let dir = exe_dir?;
    let beside = dir.join(DEFAULT_CORPUS);
    if beside.is_dir() {
        return Some((beside, CorpusFound::Executable));
    }
    checkout_corpus(dir).map(|corpus| (corpus, CorpusFound::Checkout))
}

/// The corpus of the cargo checkout whose build directory is `exe_dir` (slice WS-CC3; ADR-035
/// B.2's note), or `None`: `exe_dir` is `<root>/target/<profile>/` — its parent's name is
/// `target` —, `<root>/Cargo.toml` is the workspace's (a `[workspace]` table) with
/// `<root>/crates/manytalk/Cargo.toml` beside it, and `<root>/corpus/` is a directory. Narrow on
/// purpose: no `corpus/` further up the tree, none beside another workspace's `target/`, none
/// under a `CARGO_TARGET_DIR` elsewhere or a cross build's `target/<triple>/<profile>/`. The rule
/// reads where the binary is, not where it was built from: a `CARGO_TARGET_DIR` that names another
/// ManyTalk checkout's `target/` makes its binaries take that checkout's corpus.
pub fn checkout_corpus(exe_dir: &Path) -> Option<PathBuf> {
    let target = exe_dir.parent()?;
    if target.file_name()? != "target" {
        return None;
    }
    let root = target.parent()?;
    let manifest = std::fs::read_to_string(root.join("Cargo.toml")).ok()?;
    if !manifest.lines().any(|line| line.trim() == "[workspace]")
        || !root.join("crates/manytalk/Cargo.toml").is_file()
    {
        return None;
    }
    let corpus = root.join(DEFAULT_CORPUS);
    corpus.is_dir().then_some(corpus)
}

/// Interpreter steps one run may take before it is declared an endless loop: every step the
/// running worker takes ([`Session::run_bounded`]), under `manytalk run --reference` the evaluating
/// process's own ([`Session::run_own_bounded`]; ADR-028 O.4 item 3) unless
/// `--no-step-limit` lifts it ([`Session::run_own_unbounded`]; ADR-T01 F row H12) — `run` on
/// several workers has none (D271) —, and under
/// `manytalk test` those of the test's process and of every process begun after it
/// ([`Session::run_since`]; slice WS-K77), multiplied by the image's scale (`test::Limits`).
pub const STEP_BUDGET: u64 = 200_000_000;

/// The seed of reference mode without `--seed`.
pub const DEFAULT_SEED: u64 = 1;

/// The wall-clock limit of one test in parallel mode without `--timeout` (ADR-011 A.1), multiplied
/// by the image's scale since slice WS-K77 (`test::Limits`).
pub const PARALLEL_TIMEOUT: Duration = Duration::from_secs(10);

/// The per-test budget of a soak without `--test-budget` (ADR-022 J row 8, slice WS-D8.1): a
/// test's seeds may use 20 times the per-test limit together — 200 s under the parallel
/// executor's default of 10 s — before its remaining seeds are stopped and the test fails.
pub const DEFAULT_TEST_BUDGET: u32 = 20;

/// Which executor runs the processes (ADR-011 A). Without an option `run` and `serve` take the
/// parallel executor on all cores ([`RuntimeOptions::on_all_cores`]; the administrator's decision
/// D269), every other command the reference executor ([`RuntimeOptions::default`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExecutorMode {
    /// `--reference`: one worker, every decision drawn from the seed.
    Reference,
    /// `--parallel` / `--workers N`: `workers` worker threads over the shared heap (the calling
    /// thread is worker 0).
    Parallel {
        /// Worker threads, the host included.
        workers: u32,
    },
}

/// The worker count of `--parallel`, and of `run` and `serve` without an option (D269): the cores
/// minus one, which stays with the operating system and the blocking-service pool (ADR-011
/// Evidence) — the processors `available_parallelism` answers, on Windows those of one processor
/// group (63 on the administrator's machine of two groups of 64), under [`WORKER_DEFAULT`]'s
/// option (b) every group's.
pub fn default_workers() -> u32 {
    let one = std::thread::available_parallelism().map_or(2, |n| n.get());
    let all = match WORKER_DEFAULT {
        WorkerDefault::AllGroupsSpread => mt_platform::active_processors(),
        WorkerDefault::OneGroupPacked | WorkerDefault::OneGroupSpread => one,
    };
    WORKER_DEFAULT.workers(one, all)
}

/// The default worker count and where the workers run on a machine of several processor groups
/// (Windows' above 64 processors): the options of ADR-024's section "Windows' processor groups for
/// the workers", item 5 (slice WS-N5), of which the administrator's decision D123 chose (a), with
/// Windows' own placement at every count. They differ only there; elsewhere each is the processors
/// less one, as one group.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorkerDefault {
    /// (a), the administrator's decision D123: one group's processors less one, 63 on two groups
    /// of 64, placed by Windows at every count, `--workers 65` and above included
    /// ([`mt_platform::GroupSpread::Never`]; over both groups, one to a core, in the readings of
    /// 2026-11-20, packed into one group in N2.1's of 2026-11-01: ADR-024's section, items 2, 9).
    OneGroupPacked,
    /// (b): every group's processors less one ([`mt_platform::active_processors`]), 127 there,
    /// spread over the groups once they outnumber one group's processors
    /// ([`mt_platform::GroupSpread::PastProcessors`]).
    // The options (b) and (c), not chosen (D123): built and tested, not applied (`WORKER_DEFAULT`).
    #[cfg_attr(not(test), allow(dead_code))]
    AllGroupsSpread,
    /// (c): (a)'s count, spread over the groups once the workers outnumber one group's cores
    /// ([`mt_platform::GroupSpread::PastCores`]): 63 there, 32 and 31, one to a core where the
    /// topology allows; `--workers N` past a group's cores alike.
    #[cfg_attr(not(test), allow(dead_code))]
    OneGroupSpread,
}

impl WorkerDefault {
    /// The default worker count for `one` processors in a group and `all` in every group: the
    /// processors less one, at least 1.
    pub fn workers(self, one: usize, all: usize) -> u32 {
        let processors = match self {
            WorkerDefault::OneGroupPacked | WorkerDefault::OneGroupSpread => one,
            WorkerDefault::AllGroupsSpread => all.max(one),
        };
        u32::try_from(processors.saturating_sub(1).max(1)).unwrap_or(1)
    }

    /// The rule of the workers' processor groups, at any worker count: under (a) none, Windows'
    /// own placement (D123). Read by the measuring build `worker-groups` alone, where
    /// `MANYTALK_WORKER_GROUPS` is not set; a shipped build gives no worker a group.
    #[cfg_attr(
        not(any(test, all(windows, feature = "worker-groups"))),
        allow(dead_code)
    )]
    pub fn spread(self) -> mt_platform::GroupSpread {
        match self {
            WorkerDefault::OneGroupPacked => mt_platform::GroupSpread::Never,
            WorkerDefault::AllGroupsSpread => mt_platform::GroupSpread::PastProcessors,
            WorkerDefault::OneGroupSpread => mt_platform::GroupSpread::PastCores,
        }
    }
}

/// **The administrator's decision D123** (2026-11-20) of ADR-024's section "Windows' processor
/// groups for the workers", item 5: (a) [`WorkerDefault::OneGroupPacked`], "Keep 63", and for the
/// workers past one processor group "Windows' own placement". The test
/// `the_shipped_default_never_spreads` pins it; options (b) and (c) stay in the enum, not chosen.
pub const WORKER_DEFAULT: WorkerDefault = WorkerDefault::OneGroupPacked;

/// The rule the workers' processor groups follow in the measuring build `worker-groups` (ADR-024's
/// section "Windows' processor groups for the workers", item 3; D123): the one
/// `MANYTALK_WORKER_GROUPS` names (`processors`, `cores`, `none`) where it is set, a value it does
/// not name reported on standard error and ignored; else [`WORKER_DEFAULT`]'s, none. The shipped
/// build has no such rule: it gives no worker a group.
#[cfg(all(windows, feature = "worker-groups"))]
fn worker_group_spread() -> mt_platform::GroupSpread {
    if let Ok(text) = std::env::var("MANYTALK_WORKER_GROUPS") {
        match mt_platform::GroupSpread::parse(&text) {
            Some(spread) => return spread,
            None => errln!(
                "manytalk: MANYTALK_WORKER_GROUPS ignored: `{text}` is none of processors, cores, \
                 none"
            ),
        }
    }
    WORKER_DEFAULT.spread()
}

/// The measuring build `worker-groups`' report, one line on standard error where
/// `MANYTALK_WORKER_GROUPS` is set: the rule, the workers, worker 0's group, each group's workers,
/// processors and cores, and the workers given their group and refused.
#[cfg(all(windows, feature = "worker-groups"))]
fn report_worker_groups(placement: &mt_platform::WorkerPlacement, workers: u32) {
    if std::env::var_os("MANYTALK_WORKER_GROUPS").is_none() {
        return;
    }
    let groups: Vec<String> = placement
        .groups()
        .iter()
        .zip(placement.shares())
        .map(|(g, n)| {
            format!(
                "group {} {n} of {} processors, {} cores",
                g.group, g.processors, g.cores
            )
        })
        .collect();
    let first = placement
        .first()
        .map_or_else(|| "-".to_string(), |g| g.group.to_string());
    let (given, refused) = placement.outcomes();
    errln!(
        "worker-groups: {} workers={workers} first={first} spread={} [{}] given={given} \
         refused={refused}",
        placement.spread().name(),
        placement.spreads(),
        groups.join("; ")
    );
}

/// ADR-032 D.6's count of copying threads (the owner's decision D94; slice WS-R1P.1): the
/// processors the process may use less one, at most 16 and at least 1 — 15 on the release machine.
/// Since slice WS-R1P.4 the start's count-up chooses the count; this is the count it falls back to
/// (`CountUpPlan::fallback`) and [`RuntimeOptions::gc_threads`]' last resort, without
/// `--gc-threads` and `MANYTALK_GC_THREADS`.
pub fn default_gc_threads() -> u32 {
    let processors = std::thread::available_parallelism().map_or(1, |n| n.get());
    u32::try_from(processors.saturating_sub(1).clamp(1, 16)).unwrap_or(1)
}

/// `--gc-threads N`'s and `MANYTALK_GC_THREADS`' value (ADR-032 D.4, D.6): a thread count from 1 to
/// [`mt_heap::MAX_COPY_THREADS`]; 0, the serial copy as the collector's oracle, only in a build
/// that compiles it (the measuring feature `copier-oracle`, [`mt_heap::COPIER_ORACLE`]).
pub fn parse_gc_threads(text: &str) -> Result<u32, String> {
    let least = u32::from(!mt_heap::COPIER_ORACLE);
    text.trim()
        .parse::<u32>()
        .ok()
        .filter(|n| (least..=mt_heap::MAX_COPY_THREADS).contains(n))
        .ok_or_else(|| {
            format!(
                "`{text}` is not a count of copying threads between {least} and {}",
                mt_heap::MAX_COPY_THREADS
            )
        })
}

/// The environment's override of the copying threads (ADR-032 D.4: the option first), read by the
/// session alone, never by `mt-heap` (A.6): `MANYTALK_GC_THREADS=N`. A value that is no count is
/// reported on standard error and ignored. Read once a process (since slice WS-R1P.4, whose
/// count-up and placement ask too), so the report is made once.
fn env_gc_threads() -> Option<u32> {
    static READ: std::sync::OnceLock<Option<u32>> = std::sync::OnceLock::new();
    *READ.get_or_init(|| {
        let text = std::env::var("MANYTALK_GC_THREADS").ok()?;
        match parse_gc_threads(&text) {
            Ok(n) => Some(n),
            Err(e) => {
                errln!("manytalk: MANYTALK_GC_THREADS ignored: {e}");
                None
            }
        }
    })
}

/// The count-up's V₀ fixed by the test knob (slice WS-K88; ADR-032 D.4):
/// `MANYTALK_COUNT_UP_BREAK_EVEN=<words>` ([`mt_heap::count_up::BREAK_EVEN_KNOB`]), a whole number
/// of words from the sweep's first size to its last; the sweep is then not run. Another value is
/// reported on standard error and ignored. Read once a process, so the report is made once.
fn env_count_up_break_even() -> Option<usize> {
    use mt_heap::count_up::{BREAK_EVEN_KNOB, SWEEP_FIRST_WORDS, SWEEP_LAST_WORDS};
    static READ: std::sync::OnceLock<Option<usize>> = std::sync::OnceLock::new();
    *READ.get_or_init(|| {
        let text = std::env::var(BREAK_EVEN_KNOB).ok()?;
        let words = text
            .trim()
            .parse::<usize>()
            .ok()
            .filter(|w| (SWEEP_FIRST_WORDS..=SWEEP_LAST_WORDS).contains(w));
        if words.is_none() {
            errln!(
                "manytalk: {BREAK_EVEN_KNOB} ignored: `{text}` is not a count of words from \
                 {SWEEP_FIRST_WORDS} to {SWEEP_LAST_WORDS}"
            );
        }
        words
    })
}

/// The ceiling where no function answers the machine's memory (ADR-032 E.8, D.8): 4 GiB, a quarter
/// of 16 GiB (a judgement).
pub const FALLBACK_CEILING_BYTES: u64 = 4 << 30;

/// The least default ceiling a refused reservation is halved to (ADR-032 E.9): today's 2 GiB a
/// semispace.
pub const LEAST_DEFAULT_CEILING_BYTES: u64 = 2 << 30;

/// The highest ceiling under Windows' `--zeroed-semispaces` (ADR-032 E.8, the review's N3): 2 GiB,
/// in words; a `--heap-limit` above it is refused there. Since the administrator's decision D125
/// (ADR-034 C.6; slice WS-RC4) each semispace is half the ceiling, so the switch commits the
/// ceiling at most, 2 GiB, where it committed twice 2 GiB before.
#[cfg(windows)]
pub const ZEROED_CEILING_WORDS: usize = (2 << 30) / 8;

/// The default ceiling in words (ADR-032 E.8, the owner's decision D92): a quarter of physical
/// memory — `mt_platform::physical_memory`, a cgroup's or a Job Object's limit where lower —,
/// counted over both semispaces, so that the threshold's bound is an eighth of it; a fixed 4 GiB
/// ([`FALLBACK_CEILING_BYTES`]) where nothing answers; at most what the semispaces' spacing allows
/// (`SPACE_STRIDE`, E.9).
pub fn default_ceiling_words() -> usize {
    ceiling_words_of(mt_platform::physical_memory())
}

/// [`default_ceiling_words`] for a machine of `physical` bytes (`None`: nothing answered).
pub fn ceiling_words_of(physical: Option<u64>) -> usize {
    let bytes = physical.map_or(FALLBACK_CEILING_BYTES, |bytes| bytes / 4);
    let most = mt_heap::SPACE_STRIDE / 2;
    usize::try_from(bytes.clamp(1 << 20, most) / 8).unwrap_or(usize::MAX)
}

/// `--gc-placement NAME`'s and `MANYTALK_GC_PLACEMENT`'s value (ADR-032 D.3, D.4; slice
/// WS-R1P.4): `spread`, `compact` or `none`.
pub fn parse_gc_placement(text: &str) -> Result<mt_platform::Placement, String> {
    mt_platform::Placement::parse(text).ok_or_else(|| {
        format!("`{text}` is not a placement of the copy threads: spread, compact or none")
    })
}

/// The environment's placement of the copy threads (ADR-032 D.4: the option first), read by the
/// session alone: `MANYTALK_GC_PLACEMENT=NAME`. A value that is no placement is reported on
/// standard error and ignored. Read once a process, so the report is made once.
fn env_gc_placement() -> Option<mt_platform::Placement> {
    static READ: std::sync::OnceLock<Option<mt_platform::Placement>> = std::sync::OnceLock::new();
    *READ.get_or_init(|| {
        let text = std::env::var("MANYTALK_GC_PLACEMENT").ok()?;
        match parse_gc_placement(&text) {
            Ok(placement) => Some(placement),
            Err(e) => {
                errln!("manytalk: MANYTALK_GC_PLACEMENT ignored: {e}");
                None
            }
        }
    })
}

/// Parses `--gc-local-budget SIZE` (ADR-037 A.2; D193 (1); slice WS-Y3) into words: a size with
/// K or M, a multiple of 32K (the granule a domain's chunks are carved in) from 32K to 1024M.
pub fn parse_gc_local_budget(text: &str) -> Result<usize, String> {
    let refused = || {
        format!(
            "`{text}` is not a local space's budget: a multiple of 32K from 32K to 1024M, with K \
             or M (256K, 1M, 4M)"
        )
    };
    let (digits, unit) = [("K", 1usize << 10), ("M", 1 << 20)]
        .into_iter()
        .find_map(|(suffix, unit)| Some((text.strip_suffix(suffix)?, unit)))
        .ok_or_else(refused)?;
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return Err(refused());
    }
    let bytes = digits
        .parse::<usize>()
        .ok()
        .and_then(|n| n.checked_mul(unit))
        .ok_or_else(refused)?;
    let granule = mt_heap::GRANULE_WORDS * 8;
    if bytes < granule || bytes > 1 << 30 || !bytes.is_multiple_of(granule) {
        return Err(refused());
    }
    Ok(bytes / 8)
}

/// The environment's local budget (ADR-037 A.2: the option first): `MANYTALK_GC_LOCAL_BUDGET=SIZE`.
/// A value that is no budget is reported on standard error and ignored, once a process.
fn env_gc_local_budget() -> Option<usize> {
    static READ: std::sync::OnceLock<Option<usize>> = std::sync::OnceLock::new();
    *READ.get_or_init(|| {
        let text = std::env::var("MANYTALK_GC_LOCAL_BUDGET").ok()?;
        match parse_gc_local_budget(&text) {
            Ok(words) => Some(words),
            Err(e) => {
                errln!("manytalk: MANYTALK_GC_LOCAL_BUDGET ignored: {e}");
                None
            }
        }
    })
}

/// `--gc-compact WHEN`'s and `MANYTALK_GC_COMPACT`'s value (ADR-034 B.1; slices WS-RC1,
/// WS-RC2): `never`, `auto` or `always`. The measuring word `budget` is retired (B.3, the
/// administrator's decision D116; slice WS-RC2d): `auto` took its meaning.
pub fn parse_gc_compact(text: &str) -> Result<mt_heap::Compaction, String> {
    mt_heap::Compaction::parse(text)
        .ok_or_else(|| format!("`{text}` is not when collections compact: never, auto or always"))
}

/// The environment's setting of the compaction (ADR-034 B.1: the option first), read by the session
/// alone, never by `mt-heap`: `MANYTALK_GC_COMPACT=WHEN`. A value that is no setting is reported on
/// standard error and ignored. Read once a process, so the report is made once.
fn env_gc_compact() -> Option<mt_heap::Compaction> {
    static READ: std::sync::OnceLock<Option<mt_heap::Compaction>> = std::sync::OnceLock::new();
    *READ.get_or_init(|| {
        let text = std::env::var("MANYTALK_GC_COMPACT").ok()?;
        match parse_gc_compact(&text) {
            Ok(setting) => Some(setting),
            Err(e) => {
                errln!("manytalk: MANYTALK_GC_COMPACT ignored: {e}");
                None
            }
        }
    })
}

/// `--gc-idle`'s and `MANYTALK_GC_IDLE`'s value (ADR-032 E.10; slice WS-K92): `off`, `on` or
/// `<T ms>:<quarter|half|grown10[@ms][+…]>:<fits ms>[:once][:<backstop s>]`
/// ([`mt_sched::IdleSetting::parse`]); `Ok(None)` is off.
pub fn parse_gc_idle(text: &str) -> Result<Option<mt_sched::IdleSetting>, String> {
    mt_sched::IdleSetting::parse(text).map_err(|e| e.to_string())
}

/// The environment's setting of the idle trigger (ADR-032 E.10: the option first), read by the
/// session alone: `MANYTALK_GC_IDLE=SETTING`, the form of round GC0's prototype knob. A value that
/// is no setting is reported on standard error and ignored. Read once a process.
fn env_gc_idle() -> Option<Option<mt_sched::IdleSetting>> {
    static READ: std::sync::OnceLock<Option<Option<mt_sched::IdleSetting>>> =
        std::sync::OnceLock::new();
    *READ.get_or_init(|| {
        let text = std::env::var("MANYTALK_GC_IDLE").ok()?;
        match parse_gc_idle(&text) {
            Ok(setting) => Some(setting),
            Err(e) => {
                errln!("manytalk: MANYTALK_GC_IDLE ignored: {e}");
                None
            }
        }
    })
}

/// Whether a session's load forms the frozen code region when neither `--gc-frozen-code` nor
/// `MANYTALK_GC_FROZEN_CODE` says (ADR-033 stage C, H.3, H.4; slices WS-FC1, WS-FC4): on, the
/// administrator's decision D136, `--gc-frozen-code off` the opt-out. Off from slice WS-FC1 until
/// WS-FC4's last commit, which H.4 places after WS-FC2 built Windows' arm, so that the gates
/// checked both settings first.
pub const DEFAULT_GC_FROZEN_CODE: bool = true;

/// `--gc-frozen-code on|off`'s and `MANYTALK_GC_FROZEN_CODE`'s value (ADR-033 stage C, H.3; slice
/// WS-FC1): `on` forms the frozen code region at the session's load, `off` keeps the heap's two
/// semispaces alone.
pub fn parse_gc_frozen_code(text: &str) -> Result<bool, String> {
    match text {
        "on" => Ok(true),
        "off" => Ok(false),
        _ => Err(format!(
            // ADR-033 G.1.
            "`{text}` is not whether the load freezes the image's code: on or off"
        )),
    }
}

/// The environment's setting of the frozen code region (ADR-033 stage C, H.3: the option first),
/// read by the session alone, never by `mt-heap`: `MANYTALK_GC_FROZEN_CODE=on|off`. A value that is
/// no setting is reported on standard error and ignored. Read once a process.
fn env_gc_frozen_code() -> Option<bool> {
    static READ: std::sync::OnceLock<Option<bool>> = std::sync::OnceLock::new();
    *READ.get_or_init(|| {
        let text = std::env::var("MANYTALK_GC_FROZEN_CODE").ok()?;
        match parse_gc_frozen_code(&text) {
            Ok(setting) => Some(setting),
            Err(e) => {
                errln!("manytalk: MANYTALK_GC_FROZEN_CODE ignored: {e}");
                None
            }
        }
    })
}

/// `MANYTALK_GC_STRESS`'s value (a debugging aid, docs/maintain/development.md): collect at every N-th
/// allocation of each worker, N a whole number (0 never). Since slice WS-J1c (the re-review of
/// ae6551b6) a value that is none is refused here, so that the session reports it as the other
/// settings are reported, rather than dropping it unseen.
pub fn parse_gc_stress(text: &str) -> Result<u32, String> {
    text.parse::<u32>().map_err(|_| {
        format!(
            "`{text}` is not a whole number of allocations, from 0 to {}",
            u32::MAX
        )
    })
}

/// The environment's GC stress, `MANYTALK_GC_STRESS` ([`parse_gc_stress`]); a value that is no
/// whole number is reported on standard error and ignored. Read once a process.
fn env_gc_stress() -> Option<u32> {
    static READ: std::sync::OnceLock<Option<u32>> = std::sync::OnceLock::new();
    *READ.get_or_init(|| {
        let text = std::env::var("MANYTALK_GC_STRESS").ok()?;
        match parse_gc_stress(&text) {
            Ok(every) => Some(every),
            Err(e) => {
                errln!("manytalk: MANYTALK_GC_STRESS ignored: {e}");
                None
            }
        }
    })
}

/// Whether a session of the parallel executor runs compiled code when neither `--jit` nor
/// `MANYTALK_JIT` says (ADR-036 F, D164 (2)): off from slice WS-J1a, **on** since slice WS-J5a, the
/// candidate J5's go/no-go reads, `--jit off` the opt-out. So a plain `manytalk run` or `serve` runs
/// compiled code (the administrator's decision D269). The reference executor never compiles,
/// whatever this says (B.8): a plain `test`, `mcp` or `verify --fixpoint` stays interpreted.
pub const DEFAULT_JIT: bool = true;

/// `--jit on|off`'s and `MANYTALK_JIT`'s value (ADR-036 B.1; slice WS-J1a): `on` runs the `Plain`
/// mode's bytecodes as compiled code where it can, `off` the interpreter alone.
pub fn parse_jit(text: &str) -> Result<bool, String> {
    match text {
        "on" => Ok(true),
        "off" => Ok(false),
        _ => Err(format!(
            "`{text}` is not whether the session runs compiled code: on or off"
        )),
    }
}

/// The environment's JIT setting (the option first): `MANYTALK_JIT=on|off`. A value that is no
/// setting is reported on standard error and ignored. Read once a process.
fn env_jit() -> Option<bool> {
    static READ: std::sync::OnceLock<Option<bool>> = std::sync::OnceLock::new();
    *READ.get_or_init(|| {
        let text = std::env::var("MANYTALK_JIT").ok()?;
        match parse_jit(&text) {
            Ok(setting) => Some(setting),
            Err(e) => {
                errln!("manytalk: MANYTALK_JIT ignored: {e}");
                None
            }
        }
    })
}

/// B.1's exit stress, a test setting (ADR-036 B.1; slice WS-J1a): `MANYTALK_JIT_STRESS=exit` has
/// every entry point of compiled code exit once before it runs, `run_jit` entering again at the
/// same `pc`; any other value is reported on standard error and ignored. Read once a process.
fn env_jit_stress() -> bool {
    static READ: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *READ.get_or_init(|| match std::env::var("MANYTALK_JIT_STRESS") {
        Ok(text) if text == "exit" => true,
        Ok(text) => {
            errln!("manytalk: MANYTALK_JIT_STRESS ignored: `{text}` is not a stress: exit");
            false
        }
        Err(_) => false,
    })
}

/// `MANYTALK_JIT_CODE_BUDGET`'s value (ADR-036 A.4; slice WS-J1b): the bytes of compiled code the
/// session's region takes before it is flushed whole, a positive integer with `K`, `M` or `G`
/// (powers of 1024) from 16K to 1G — a small budget is the flush's test, the suite run under it
/// flushing many times. Since slice WS-K80 a test knob: the region keeps the size it is given,
/// never growing (`--jit-code-limit` changes nothing then); unset, the region starts at
/// [`mt_interp::JIT_DEFAULT_BUDGET`] (64M) and grows.
pub fn parse_jit_code_budget(text: &str) -> Result<usize, String> {
    parse_code_size(text, mt_interp::JIT_MAX_BUDGET).map_err(|range| {
        format!(
            "`{text}` is not a code budget: a positive integer with K, M or G (64K, 64M), from \
             {range}"
        )
    })
}

/// `--jit-code-limit`'s value and `MANYTALK_JIT_CODE_LIMIT`'s (slice WS-K80, the administrator's
/// decision D185; ADR-036 A.4 as amended): the size the session's code region grows up to, a
/// positive integer with `K`, `M` or `G` (powers of 1024) from 16K to the largest the mechanics
/// take, [`mt_interp::JIT_MAX_LIMIT`] — 1024G, on Windows 4095M (the unwind table's 32-bit offsets
/// from the region's base). Below 64M the region starts at the limit and does not grow.
/// [`mt_interp::JIT_DEFAULT_LIMIT`] (1G) by default.
pub fn parse_jit_code_limit(text: &str) -> Result<usize, String> {
    parse_code_size(text, mt_interp::JIT_MAX_LIMIT).map_err(|range| {
        format!(
            "`{text}` is not a code limit: a positive integer with K, M or G (512M, 2G), from \
             {range}"
        )
    })
}

/// A size with `K`, `M` or `G` (powers of 1024) from [`mt_interp::JIT_MIN_BUDGET`] to `max`, or the
/// range it should lie in, written as the options take it.
fn parse_code_size(text: &str, max: usize) -> Result<usize, String> {
    let written = |bytes: usize| {
        if bytes.is_multiple_of(1 << 30) {
            format!("{}G", bytes >> 30)
        } else if bytes.is_multiple_of(1 << 20) {
            format!("{}M", bytes >> 20)
        } else {
            format!("{}K", bytes >> 10)
        }
    };
    let refused = || format!("{} to {}", written(mt_interp::JIT_MIN_BUDGET), written(max));
    let (digits, unit) = [("K", 1usize << 10), ("M", 1 << 20), ("G", 1 << 30)]
        .into_iter()
        .find_map(|(suffix, unit)| Some((text.strip_suffix(suffix)?, unit)))
        .ok_or_else(refused)?;
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return Err(refused());
    }
    digits
        .parse::<usize>()
        .ok()
        .and_then(|n| n.checked_mul(unit))
        .filter(|bytes| (mt_interp::JIT_MIN_BUDGET..=max).contains(bytes))
        .ok_or_else(refused)
}

/// The environment's code limit, `MANYTALK_JIT_CODE_LIMIT` ([`parse_jit_code_limit`]; the option
/// first); a value that is no limit is reported on standard error and ignored. Read once a
/// process.
fn env_jit_code_limit() -> Option<usize> {
    static READ: std::sync::OnceLock<Option<usize>> = std::sync::OnceLock::new();
    *READ.get_or_init(|| {
        let text = std::env::var("MANYTALK_JIT_CODE_LIMIT").ok()?;
        match parse_jit_code_limit(&text) {
            Ok(limit) => Some(limit),
            Err(e) => {
                errln!("manytalk: MANYTALK_JIT_CODE_LIMIT ignored: {e}");
                None
            }
        }
    })
}

/// `--method-cache-sets`' value and `MANYTALK_METHOD_CACHE_SETS`' (slice WS-M2, the
/// administrator's decision D201 (5); ADR-039 I): the sets of every worker's method cache for the
/// whole session, a power of two from [`mt_interp::METHOD_CACHE_SETS_MIN`] to
/// [`mt_interp::METHOD_CACHE_SETS_MAX`].
pub fn parse_method_cache_sets(text: &str) -> Result<usize, String> {
    crate::cli::parse_u64(text)
        .ok()
        .and_then(|sets| usize::try_from(sets).ok())
        .filter(|&sets| mt_interp::method_cache_sets_allowed(sets))
        .ok_or_else(|| {
            format!(
                "`{text}` is not a power of two between {} and {} (the method cache's sets)",
                mt_interp::METHOD_CACHE_SETS_MIN,
                mt_interp::METHOD_CACHE_SETS_MAX
            )
        })
}

/// The environment's sets, `MANYTALK_METHOD_CACHE_SETS` ([`parse_method_cache_sets`]; the option
/// first); a value out of the range is reported on standard error and ignored. Read once a
/// process.
fn env_method_cache_sets() -> Option<usize> {
    static READ: std::sync::OnceLock<Option<usize>> = std::sync::OnceLock::new();
    *READ.get_or_init(|| {
        let text = std::env::var("MANYTALK_METHOD_CACHE_SETS").ok()?;
        match parse_method_cache_sets(&text) {
            Ok(sets) => Some(sets),
            Err(e) => {
                errln!("manytalk: MANYTALK_METHOD_CACHE_SETS ignored: {e}");
                None
            }
        }
    })
}

/// The environment's code budget, `MANYTALK_JIT_CODE_BUDGET` ([`parse_jit_code_budget`]): a fixed
/// size, or `None` when unset; a value that is no budget is reported on standard error and
/// ignored. Read once a process.
fn env_jit_code_budget() -> Option<usize> {
    static READ: std::sync::OnceLock<Option<usize>> = std::sync::OnceLock::new();
    *READ.get_or_init(|| {
        let text = std::env::var("MANYTALK_JIT_CODE_BUDGET").ok()?;
        match parse_jit_code_budget(&text) {
            Ok(budget) => Some(budget),
            Err(e) => {
                errln!("manytalk: MANYTALK_JIT_CODE_BUDGET ignored: {e}");
                None
            }
        }
    })
}

/// The copy threads a session's start chose (ADR-032 B.4, D.3 to D.6; slice WS-R1P.4): the pool
/// whose threads the session's heap takes over — holding the count-up's result when one ran —,
/// its collections' thread count — the count-up's knee, `--gc-threads`' count or D.6's fallback
/// — and the break-even volume V₀ (0 without a count-up).
#[derive(Debug)]
pub struct CopySetting {
    /// The copy threads, placed, the count-up's kept.
    pub pool: mt_heap::CopyPool,
    /// `HeapConfig::copy_threads`.
    pub threads: u32,
    /// `HeapConfig::copy_break_even_words`.
    pub break_even_words: usize,
    /// The count-up's scratch blocks, their pages given back, held until the session's heap
    /// has its semispaces and the image is loaded, then freed (`count_up::HeldScratch`; the
    /// integrator's ruling of 2026-11-13: the allocator would otherwise reuse them for the
    /// session's zeroed allocations and clear them in full).
    pub scratch: Option<mt_heap::count_up::HeldScratch>,
}

/// What the runtime flags configure (`docs/maintain/development.md`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RuntimeOptions {
    /// `--reference` or `--parallel`/`--workers N`; without one of them the command's default
    /// ([`ExecutorMode`]).
    pub executor: ExecutorMode,
    /// The option that said which executor runs: the last given of `--reference`, `--parallel` and
    /// `--workers`, or else `--seed`, whose order only the reference executor repeats. `None`: the
    /// command's default (D269).
    pub executor_option: Option<&'static str>,
    /// `--seed N`: the seed of every scheduling decision.
    pub seed: u64,
    /// `--seeds A..B`: run each selected test once per seed (`manytalk test`).
    pub seeds: Option<(u64, u64)>,
    /// `--timeout SECONDS`: the wall-clock limit of one test. `None` (the reference-mode
    /// default) means no limit: a parked test is a structural deadlock and a runaway one exhausts
    /// the step budget; the parallel executor defaults to 10 s ([`PARALLEL_TIMEOUT`], ADR-011
    /// A.1–A.2).
    pub timeout: Option<Duration>,
    /// `--test-budget K` (`manytalk test`; ADR-022 J row 8, slice WS-D8.1): in a soak, the
    /// multiple of the per-test limit one test's seeds may use together before its remaining
    /// seeds are stopped and the test fails ([`RuntimeOptions::test_budget_limit`]); 0 sets no
    /// budget. [`DEFAULT_TEST_BUDGET`] by default.
    pub test_budget: u32,
    /// `--band-weights a,b,c`: weighted round-robin weights of the three bands.
    pub band_weights: [u32; 3],
    /// `--ledger-children N`, `--ledger-endpoints N`, `--ledger-actors N`, `--ledger-leases N`,
    /// `--ledger-aggregates N` (ADR-018 A.5).
    pub capacities: Capacities,
    /// The largest quantum reference mode draws.
    pub quantum: u32,
    /// `--secondary-pool N`: a secondary pool (ADR-011 H.1, §6.6) with N worker threads of its
    /// own under the parallel executor; the reference executor's one worker serves it too.
    pub secondary_pool: Option<u32>,
    /// `--orec-stripes N`: the size of the session's striped orec table (ADR-019 D.1), a power
    /// of two between 16 and 2²⁸, default 2¹⁸ (`mt_authority::StripeTable::DEFAULT_STRIPES`).
    /// Allocated when the session is wired, before anything runs: the orecs of region 0's slots,
    /// class-side `var` slots and byte and word units (WS-T2.2).
    pub orec_stripes: usize,
    /// `--speculation-window N`: how many positions past a closed-child family's frontier may
    /// run ahead inside a transaction as candidates (ADR-020 J.2), handed to the session's
    /// `World`; default `mt_interp::DEFAULT_SPECULATION_WINDOW` (16, the drivers' claim chunk;
    /// slice WS-F4.2), 0 runs every member after its predecessors (M6a's serial readiness).
    pub speculation_window: u32,
    /// `--level0` (`--level0=restricted`): the session runs restricted Level 0 (ADR-022 A.1;
    /// spec stage 7), off by default — handed to the session's `World` before anything runs
    /// (`World::set_level0_form`). `manytalk build` takes no runtime option, so the boot phase
    /// never speculates. Under it `RuntimeDiagnostics levelZeroMode` answers `#restricted` and
    /// `run_for` dispatches to the `Level0` mode, whose candidate sends run as speculative
    /// attempts on helper workers (slices M8.0, WS-L1.1). Since slice M9.0 the session's form
    /// (ADR-028 A.2): `--level0=broad` runs broader Level 0 (stage 8), `levelZeroMode` answering
    /// `#broad`, its continuation running on past stores as a chain of segments (slice WS-L2.1).
    pub level0: mt_interp::Level0Form,
    /// `--low-latency` (ADR-037 F.3; the administrator's decisions D193 (4) and D195; slice
    /// WS-Y2): the session engages the process-local young space — off by default —, handed to
    /// the image's load ([`RuntimeOptions::heap_config`], `HeapConfig::low_latency`), which every
    /// executor reads: the interpreter's on twin, the JIT's predicate, the stores' test of the
    /// switch elsewhere. Since slice WS-Y3 it reserves space 3, where the on twin's processes
    /// allocate (ADR-037 A.4, B.1), every collection copying (no compaction: `--gc-compact
    /// always` is a usage error with it). Not with either Level 0 form (a usage error).
    pub low_latency: bool,
    /// `--gc-local-budget SIZE` in words (ADR-037 A.2; the administrator's decision D193 (1);
    /// slice WS-Y3): the words a domain allocates locally between two of its local collections,
    /// `MANYTALK_GC_LOCAL_BUDGET` when it is absent, 1 MiB by default
    /// (`mt_heap::DEFAULT_BUDGET_WORDS`); read only under `--low-latency`.
    pub gc_local_budget: Option<usize>,
    /// `--zeroed-semispaces` (ADR-027 B.2, the owner's decision D62; Windows only, D69 question 3
    /// (a)): the session's heap takes both semispaces as zeroed allocations committed at once —
    /// the ceiling's commit per process, at most 2 GiB, each semispace half the ceiling since the
    /// administrator's decision D125 (ADR-034 C.6) — instead of the reservation committed as the
    /// heap fills (ADR-024 B.6; `HeapConfig::zeroed_semispaces`,
    /// [`RuntimeOptions::heap_config`]). `run`,
    /// `test`, `serve` and `verify --fixpoint` load their image so; `build` takes no runtime
    /// option, and the image `run`, `test` and `serve` build when none is found ([`ensure_image`])
    /// is built on the reservation, as `build` builds it.
    #[cfg(windows)]
    pub zeroed_semispaces: bool,
    /// `--heap-limit SIZE` in words (ADR-032 E.8, the administrator's decisions D92 and D94; `None`
    /// by default): the heap's ceiling, its memory over both semispaces — the threshold's bound C′,
    /// the ceiling less the compaction's side tables, under `--gc-compact auto` (from the start
    /// since D116) and `always`, half of it under `never` (ADR-034 B.1, B.3, C.1), the rule
    /// adapting below it —, any size the address space allows, above or below the
    /// default of a quarter of physical memory ([`default_ceiling_words`];
    /// [`RuntimeOptions::heap_config`], `HeapConfig::ceiling_words`). Until slice WS-R1P.3 it was
    /// ADR-031 J.2's hold, now [`heap_fixed_words`](Self::heap_fixed_words). `run`, `test`,
    /// `serve` and `verify --fixpoint` load their image so; `build` takes no runtime option.
    pub heap_limit_words: Option<usize>,
    /// `--heap-fixed SIZE` in words (ADR-032 E.8, ADR-031 J.2's hold; `None` by default): the rule
    /// inert, the session's heap held at SIZE, its logical threshold there from the start counted
    /// from the copy's top, and out of memory once the live words and the words carved since reach
    /// it (`HeapConfig::fixed_words`), so that its collections fall at the same words at any
    /// copy-thread count: the study's held cells and runs whose collection points must not depend
    /// on the rule. Never with `--heap-limit`.
    pub heap_fixed_words: Option<usize>,
    /// `--gc-threads N` (ADR-032 D.4, D.6; slice WS-R1P.1; `None` by default): the threads a
    /// collection copies with, the leader included — the stopped workers first, then the heap's
    /// copy threads, under either executor. Without it `MANYTALK_GC_THREADS`, then
    /// [`default_gc_threads`] ([`RuntimeOptions::gc_threads`]); `HeapConfig::copy_threads`.
    /// **Not under the reference executor with a Level 0 form**: there every copy runs at one
    /// thread whatever the count says ([`RuntimeOptions::copy_threads`]; ADR-032 question 2's
    /// scope as amended on 2026-11-12).
    pub gc_threads: Option<u32>,
    /// `--gc-placement NAME` (ADR-032 D.3, D.4; slice WS-R1P.4; `None` by default): where the copy
    /// threads go — `compact` (fill an L3 slice's cores, then the next slice's), `spread` (one
    /// core of each slice in turn) or `none`; SMT siblings last; on macOS `spread` and `compact`
    /// both set the copy threads' QoS class and `none` sets none. Without it
    /// `MANYTALK_GC_PLACEMENT`, then `compact` where the count-up runs (D.4, its order) and
    /// `spread` where it does not (D.6) ([`RuntimeOptions::gc_placement`]).
    pub gc_placement: Option<mt_platform::Placement>,
    /// `--gc-compact WHEN` (ADR-034 B.1; slices WS-RC1, WS-RC2; `None` by default): which full
    /// collections compact the heap in place instead of copying it — `auto`, those whose copy
    /// would not fit under the ceiling; `never`; or `always`, every full and requested one —;
    /// without it `MANYTALK_GC_COMPACT`, then `auto`, the default since slice WS-RC2
    /// ([`RuntimeOptions::gc_compact`]; `HeapConfig::compaction`).
    pub gc_compact: Option<mt_heap::Compaction>,
    /// `--gc-frozen-code on|off` (ADR-033 stage C, G.1, H.3; slice WS-FC1; `None` by default):
    /// whether the session's load lays the image's code — its methods and blocks, their inner
    /// objects and read-only literals, the Symbols and the completed values (G.1's rule) — out in
    /// a region of its own that no collection copies or traces, its slots that refer out of it
    /// roots of every collection (G.3). Without it `MANYTALK_GC_FROZEN_CODE`, then
    /// [`DEFAULT_GC_FROZEN_CODE`], on since slice WS-FC4 ([`RuntimeOptions::gc_frozen_code`];
    /// `HeapConfig::frozen`). On every platform since slice WS-FC2 (Windows' arm).
    pub gc_frozen_code: Option<bool>,
    /// `--jit on|off` (ADR-036 B.1, F; slice WS-J1a; `None` by default): whether the session runs
    /// the `Plain` mode's bytecodes as compiled code where it can. Without it `MANYTALK_JIT`, then
    /// [`DEFAULT_JIT`], on since slice WS-J5a ([`RuntimeOptions::jit`]). Under the parallel
    /// executor alone: `--jit on` with the reference executor is a usage error (B.8), and the
    /// environment's setting is ignored there.
    pub jit: Option<bool>,
    /// `--jit-code-limit SIZE` (slice WS-K80, D185; `None` by default): the size the session's
    /// code region grows up to. Without it `MANYTALK_JIT_CODE_LIMIT`, then
    /// [`mt_interp::JIT_DEFAULT_LIMIT`] ([`RuntimeOptions::jit_code_size`]).
    pub jit_code_limit: Option<usize>,
    /// `--method-cache-sets N` (slice WS-M2, D201 (5); ADR-039 I; `None` by default): the sets of
    /// every worker's method cache, fixed for the session. Without it
    /// `MANYTALK_METHOD_CACHE_SETS`, then a size that follows the image's methods
    /// ([`mt_interp::method_cache_sets_for`]).
    pub method_cache_sets: Option<usize>,
    /// `--gc-idle off|on|SETTING` (ADR-032 E.10; slice WS-K92, round GC0's M1; `None` when not
    /// given): the idle trigger — a collection of the global heap once the image has been quiet
    /// for T, worthwhile and fitting, once a gap, and the memory backstop —, `Some(None)` off.
    /// Without it `MANYTALK_GC_IDLE`, then the command's default
    /// ([`idle_default`](Self::idle_default); [`RuntimeOptions::gc_idle`]).
    pub gc_idle: Option<Option<mt_sched::IdleSetting>>,
    /// Whether the idle trigger is on when neither `--gc-idle` nor `MANYTALK_GC_IDLE` says — the
    /// command's rule, not a flag, as [`clock`](Self::clock) is (ADR-032 E.10): on for `manytalk
    /// serve` and `manytalk mcp`, whose images wait for requests in real time; off for `run`,
    /// `test` and `verify --fixpoint`, whose collection points stay where allocation puts them.
    pub idle_default: bool,
    /// The clock the reference executor measures sleeps on — the command's rule, not a flag
    /// (ADR-011 notes "WS-K3"): the virtual clock by default (`manytalk test`, the boot phase
    /// of `manytalk build`: a test device, deterministic), the monotonic clock for `manytalk
    /// run` and `manytalk serve`, whose user waits in real time. The parallel executor always
    /// sleeps on the monotonic clock.
    pub clock: Clock,
}

impl Default for RuntimeOptions {
    fn default() -> Self {
        RuntimeOptions {
            executor: ExecutorMode::Reference,
            executor_option: None,
            seed: DEFAULT_SEED,
            seeds: None,
            timeout: None,
            test_budget: DEFAULT_TEST_BUDGET,
            band_weights: DEFAULT_WEIGHTS,
            capacities: Capacities::default(),
            quantum: DEFAULT_QUANTUM,
            secondary_pool: None,
            orec_stripes: mt_authority::StripeTable::DEFAULT_STRIPES,
            speculation_window: mt_interp::DEFAULT_SPECULATION_WINDOW,
            level0: mt_interp::Level0Form::Off,
            low_latency: false,
            gc_local_budget: None,
            #[cfg(windows)]
            zeroed_semispaces: false,
            heap_limit_words: None,
            heap_fixed_words: None,
            gc_threads: None,
            gc_placement: None,
            gc_compact: None,
            gc_frozen_code: None,
            jit: None,
            jit_code_limit: None,
            method_cache_sets: None,
            gc_idle: None,
            idle_default: false,
            clock: Clock::Virtual,
        }
    }
}

impl RuntimeOptions {
    /// What `run` and `serve` are configured with without an option (the administrator's decision
    /// D269): the parallel executor with [`default_workers`], and compiled code with it
    /// ([`jit`](Self::jit)).
    pub fn on_all_cores() -> RuntimeOptions {
        RuntimeOptions {
            executor: ExecutorMode::Parallel {
                workers: default_workers(),
            },
            ..RuntimeOptions::default()
        }
    }

    /// The seeds a `test` run covers: `--seeds A..B`, or the single `--seed`.
    pub fn seed_range(&self) -> std::ops::RangeInclusive<u64> {
        match self.seeds {
            Some((a, b)) => a..=b,
            None => self.seed..=self.seed,
        }
    }

    /// The heap a session's image is loaded into (ADR-032 E): under its ceiling —
    /// [`heap_limit_words`](Self::heap_limit_words), by default a quarter of physical memory
    /// ([`default_ceiling_words`]) —, or held at [`heap_fixed_words`](Self::heap_fixed_words); the
    /// rule's clock counts under the reference executor (E.7) and the wall clock under the parallel
    /// one (E.2); the work between rounds on (E.3, F item 3); and on Windows its semispaces as
    /// `zeroed_semispaces` asks (ADR-027 B.2, D62), whose ceiling is at most 2 GiB (E.8, the
    /// review's N3) and whose semispaces are half of it each, without C′ (ADR-034 C.6, the
    /// administrator's decision D125), so that the commit charge, both semispaces whole from the
    /// start, stays within the ceiling.
    pub fn heap_config(&self) -> mt_heap::HeapConfig {
        self.heap_config_under(self.heap_limit_words.unwrap_or_else(default_ceiling_words))
    }

    /// [`heap_config`](Self::heap_config) under the ceiling `ceiling` (in words), unless the heap
    /// is fixed: [`Session::open_with`] halves a default ceiling the system refuses (E.9).
    fn heap_config_under(&self, ceiling: usize) -> mt_heap::HeapConfig {
        let config = match self.heap_fixed_words {
            Some(fixed) => mt_heap::HeapConfig::fixed(fixed),
            None => mt_heap::HeapConfig {
                // §28.3: a change of a class's layout may pass the default for its stop, a limit
                // that the user gave never.
                ceiling_is_default: self.heap_limit_words.is_none(),
                ..mt_heap::HeapConfig::with_ceiling(ceiling)
            },
        };
        // ADR-032 E.2, E.7: counts for time under the reference executor, so that its collection
        // points depend on the program and the seed alone; the wall clock under the parallel one.
        let config = mt_heap::HeapConfig {
            clock: if self.is_parallel() {
                mt_heap::RuleClock::Wall
            } else {
                mt_heap::RuleClock::Steps
            },
            pages: true,
            ..config
        };
        // ADR-032 B.4, D.6 (slice WS-R1P.1): the collection's copying threads; the test knob
        // `MANYTALK_GC_EAGER=1` creates the copy threads with the heap instead of after the first
        // collection past 32 MiB live, for the checks that read the copy at N threads on small
        // heaps (G.4).
        let eager = std::env::var_os("MANYTALK_GC_EAGER").is_some_and(|v| v == "1");
        let config = mt_heap::HeapConfig {
            copy_threads: self.copy_threads(),
            copy_threads_at_live_words: if eager {
                0
            } else {
                config.copy_threads_at_live_words
            },
            // ADR-034 B.1, A.8, question 7 (slice WS-RC1): when collections compact; under the
            // reference executor with a Level 0 form every copy at one thread, a compaction with
            // the collection's threads.
            compaction: self.gc_compact(),
            serial_copies: !self.is_parallel() && self.level0.is_on(),
            ..config
        };
        // ADR-033 stage C (G.1, H.3; slice WS-FC1): the session's load forms the frozen code
        // region unless `--gc-frozen-code off` (or `MANYTALK_GC_FROZEN_CODE=off`) opts out — on
        // by default since slice WS-FC4 (D136) —; on Windows too since slice WS-FC2.
        let config = mt_heap::HeapConfig {
            frozen: self.gc_frozen_code(),
            // ADR-037 F.3 (slice WS-Y2): `--low-latency`, which the heap holds for every executor;
            // since slice WS-Y4 with every compaction setting (ADR-037 H: a compaction evacuates
            // space 3 to the semispace's tail).
            low_latency: self.low_latency,
            ..config
        };
        // ADR-032 E.8 (the review's N3): the switch commits both semispaces whole when the heap is
        // made, so the ceiling stays at most 2 GiB; ADR-034 C.6 (the administrator's decision
        // D125, "Halve its semispaces"; slice WS-RC4): each semispace half the ceiling, so that
        // the commit stays within it, and the threshold's bound half the ceiling under every
        // setting, C′ capped by the reservation (`HeapConfig::compacting_bound_words`).
        #[cfg(windows)]
        let config = if self.zeroed_semispaces && config.fixed_words.is_none() {
            let ceiling = ceiling.min(ZEROED_CEILING_WORDS);
            mt_heap::HeapConfig {
                zeroed_semispaces: true,
                max_words: ceiling / 2,
                ceiling_words: Some(ceiling),
                initial_words: config.initial_words.min(ceiling / 2),
                ..config
            }
        } else {
            mt_heap::HeapConfig {
                zeroed_semispaces: self.zeroed_semispaces,
                ..config
            }
        };
        config
    }

    /// The threads the session's collections copy with (`HeapConfig::copy_threads`): one under
    /// the reference executor with a Level 0 form — unless every collection compacts, `always`
    /// (ADR-034 A.8, question 7: a compaction's layout is its one-thread layout at any count, and
    /// the heap keeps every copy at one thread there, `HeapConfig::serial_copies`); under `auto`,
    /// the default, whose compactions are rare, the start stays as it was there, one thread and
    /// no count-up (slice WS-RC2) —, [`gc_threads`](Self::gc_threads) otherwise.
    /// ADR-032 question 2's scope, amended on 2026-11-12 (slice WS-R1P.1's notes): Level 0's
    /// summary byte and candidacy live at the method cache's entry, direct-mapped by the
    /// selector's address until 0.6.0, so a heap's layout reached restricted and broader Level 0's
    /// decisions, and with them the deterministic form's schedule; a copy at one thread lays the
    /// heap out the same way at every run, so a seed repeats. The flag-off reference executor
    /// copies with threads, its collection points repeating by exact counts. Since 0.7.0 the cache
    /// sets by the selector's identity hash (ADR-026 B.5 as amended, D153), which may lift the
    /// restriction: not measured yet, so the copy at one thread stays here.
    pub fn copy_threads(&self) -> u32 {
        if !self.is_parallel()
            && self.level0.is_on()
            && self.gc_compact() != mt_heap::Compaction::Always
        {
            1
        } else {
            self.gc_threads()
        }
    }

    /// Which full collections compact (ADR-034 B.1: the option first): `--gc-compact`, else
    /// `MANYTALK_GC_COMPACT`, else `auto`, the default since slice WS-RC2.
    pub fn gc_compact(&self) -> mt_heap::Compaction {
        self.gc_compact.or_else(env_gc_compact).unwrap_or_default()
    }

    /// The local space's settings (ADR-037 A.2, H; slice WS-Y3): the budget — `--gc-local-budget`,
    /// else `MANYTALK_GC_LOCAL_BUDGET`, else 1 MiB — and the checking settings the environment
    /// gives (`MANYTALK_LOCAL_STRESS`, `MANYTALK_LOCAL_POISON`, `MANYTALK_LOCAL_VERIFY`,
    /// `MANYTALK_LOCAL_FOOTPRINT`; a malformed one is reported and ignored).
    pub fn local_config(&self) -> mt_heap::LocalConfig {
        static READ: std::sync::OnceLock<mt_heap::LocalConfig> = std::sync::OnceLock::new();
        let base = *READ.get_or_init(|| {
            mt_heap::LocalConfig::from_env().unwrap_or_else(|e| {
                errln!("manytalk: a local space's setting ignored: {e}");
                mt_heap::LocalConfig::default()
            })
        });
        mt_heap::LocalConfig {
            budget_words: self
                .gc_local_budget
                .or_else(env_gc_local_budget)
                .unwrap_or(mt_heap::DEFAULT_BUDGET_WORDS),
            ..base
        }
    }

    /// The idle trigger's setting (ADR-032 E.10: the option first): `--gc-idle`, else
    /// `MANYTALK_GC_IDLE`, else [`mt_sched::IdleSetting::DEFAULT`] where the command turns it on
    /// ([`idle_default`](Self::idle_default)); `None` off.
    pub fn gc_idle(&self) -> Option<mt_sched::IdleSetting> {
        match self.gc_idle.or_else(env_gc_idle) {
            Some(setting) => setting,
            None => self.idle_default.then_some(mt_sched::IdleSetting::DEFAULT),
        }
    }

    /// Whether the session's load forms the frozen code region (ADR-033 stage C, H.3: the option
    /// first): `--gc-frozen-code`, else `MANYTALK_GC_FROZEN_CODE`, else
    /// [`DEFAULT_GC_FROZEN_CODE`] (on since slice WS-FC4, D136).
    pub fn gc_frozen_code(&self) -> bool {
        self.gc_frozen_code
            .or_else(env_gc_frozen_code)
            .unwrap_or(DEFAULT_GC_FROZEN_CODE)
    }

    /// Whether the session runs compiled code (ADR-036 B.1, B.8: the option first): under the
    /// parallel executor `--jit`, else `MANYTALK_JIT`, else [`DEFAULT_JIT`] (on since slice
    /// WS-J5a); under the reference executor never, nor under either Level 0 form (D.4 (b)), whose
    /// session therefore makes no code region — no 64 MiB of address space, on Windows of commit
    /// charge, for code it never compiles (slice WS-J5a's review). `run_for` still tests Level 0
    /// before the JIT (slice WS-J4), for a world that has both.
    pub fn jit(&self) -> bool {
        self.is_parallel()
            && self.level0 == mt_interp::Level0Form::Off
            && self.jit.or_else(env_jit).unwrap_or(DEFAULT_JIT)
    }

    /// Whether the session asked for the JIT itself (slice WS-J5a): `--jit on`, else
    /// `MANYTALK_JIT=on` where `--jit` is absent — not the default. Such a session is told when the
    /// system gives it no code region (ADR-036 C.1); one that runs the JIT by default runs
    /// interpreted without a word.
    pub fn jit_asked(&self) -> bool {
        self.jit.or_else(env_jit) == Some(true)
    }

    /// Whether compiled code carries B.1's exit stress (`MANYTALK_JIT_STRESS=exit`).
    pub fn jit_stress(&self) -> bool {
        env_jit_stress()
    }

    /// The session's code region's first size and its limit (ADR-036 A.4 as amended by slice
    /// WS-K80, D185): `MANYTALK_JIT_CODE_BUDGET`'s fixed size for both where it is set (the test
    /// knob, the limit ignored); else [`mt_interp::JIT_DEFAULT_BUDGET`] (64M), at most the limit,
    /// growing up to `--jit-code-limit`, else `MANYTALK_JIT_CODE_LIMIT`, else
    /// [`mt_interp::JIT_DEFAULT_LIMIT`] (1G).
    pub fn jit_code_size(&self) -> (usize, usize) {
        if let Some(budget) = env_jit_code_budget() {
            return (budget, budget);
        }
        let limit = self
            .jit_code_limit
            .or_else(env_jit_code_limit)
            .unwrap_or(mt_interp::JIT_DEFAULT_LIMIT);
        (mt_interp::JIT_DEFAULT_BUDGET.min(limit), limit)
    }

    /// The threads a collection copies with (ADR-032 D.4: the option first): `--gc-threads`, else
    /// `MANYTALK_GC_THREADS`, else [`default_gc_threads`].
    pub fn gc_threads(&self) -> u32 {
        self.gc_threads
            .or_else(env_gc_threads)
            .unwrap_or_else(default_gc_threads)
    }

    /// Whether the session's start counts the copy threads up (ADR-032 D.4; slice WS-R1P.4):
    /// unless `--gc-threads` or a usable `MANYTALK_GC_THREADS` sets the count, the reference
    /// executor runs a Level 0 form (one thread whatever is counted) or the machine leaves one
    /// thread (D.6's count 1). On every platform since slice WS-R1P.2, Windows' reservation arm
    /// included, whose collections copy in parallel too (F item 4).
    pub fn counts_up(&self) -> bool {
        self.gc_threads.is_none() && env_gc_threads().is_none() && self.copy_threads() != 1
    }

    /// Where the copy threads go (ADR-032 D.3, D.4): `--gc-placement`, else
    /// `MANYTALK_GC_PLACEMENT`, else `compact` where the count-up runs — its order, a slice's
    /// cores and then the next's — and `spread` where it does not (D.6). On every platform since
    /// slice WS-R1P.2: the `none` default of Windows' reservation arm while its copy was serial
    /// (the integrator's ruling of 2026-11-13 on the review's n2) ended with it.
    pub fn gc_placement(&self) -> mt_platform::Placement {
        self.gc_placement
            .or_else(env_gc_placement)
            .unwrap_or(if self.counts_up() {
                mt_platform::Placement::Compact
            } else {
                mt_platform::Placement::Spread
            })
    }

    /// The heap's bound as the low-space reporter's line names it (ADR-032 E.11.4 part 1; slice
    /// WS-LS1): `--heap-fixed 24M`, `--heap-limit 64M`, or the default ceiling with its size.
    pub fn heap_setting_text(&self) -> String {
        let size = |words: usize| {
            let bytes = (words as u64).saturating_mul(8);
            match bytes {
                b if b % (1 << 30) == 0 => format!("{}G", b >> 30),
                b if b % (1 << 20) == 0 => format!("{}M", b >> 20),
                b if b % (1 << 10) == 0 => format!("{}K", b >> 10),
                b => format!("{b}"),
            }
        };
        match (self.heap_fixed_words, self.heap_limit_words) {
            (Some(fixed), _) => format!("--heap-fixed {}", size(fixed)),
            (None, Some(limit)) => format!("--heap-limit {}", size(limit)),
            (None, None) => format!(
                "the default ceiling of {}, a quarter of memory",
                size(default_ceiling_words())
            ),
        }
    }

    /// The session's own heap ceiling in bytes, its memory over both semispaces (ADR-032 E.8):
    /// `--heap-limit`, twice `--heap-fixed` (its two semispaces each held at the size), else the
    /// default ([`default_ceiling_words`]: a quarter of the memory, a cgroup's or a Job Object's
    /// limit where lower). The count-up's scratch heap stays under it (the integrator's ruling of
    /// 2026-11-13).
    pub fn heap_ceiling_bytes(&self) -> u64 {
        let words = match (self.heap_fixed_words, self.heap_limit_words) {
            (Some(fixed), _) => fixed.saturating_mul(2),
            (None, Some(limit)) => limit,
            (None, None) => default_ceiling_words(),
        };
        (words as u64).saturating_mul(8)
    }

    /// The copy threads of the session's start (ADR-032 B.4, D.3 to D.6; slice WS-R1P.4): the
    /// machine's processors read, a pool placed as [`gc_placement`](Self::gc_placement) says, and
    /// where [`counts_up`](Self::counts_up) the count-up on a scratch heap of its own, in the
    /// start's path (D96) and within its 100 ms (D97) — V₀ first, then the knee on a copy beyond
    /// the machine's largest cache (D95) —: its knee and V₀ the collections' count, its threads
    /// the pool's. Without a count-up, [`copy_threads`](Self::copy_threads) and no break-even,
    /// the pool's threads created after the first collection past 32 MiB live (B.4). Where the
    /// count-up cannot count (`CountUp::falls_back`: one core, its scratch heap refused, the copy
    /// beyond the cache over the session's ceiling or 256 MiB, or its budget spent before the
    /// knee's first step), D.6's count: the processors less one within 1 and 16, placed `spread`,
    /// with the V₀ its sweep found and its result kept for the diagnostics. Nothing is kept
    /// between starts.
    pub fn copy_setting(&self) -> CopySetting {
        let placement = self.gc_placement();
        let counts_up = self.counts_up();
        let topology =
            (counts_up || placement != mt_platform::Placement::None).then(mt_platform::topology);
        let pool = |placement| {
            mt_heap::CopyPool::new(
                topology
                    .as_ref()
                    .map(|t| mt_platform::ThreadPlacement::new(t, placement)),
            )
        };
        let (Some(machine), true) = (&topology, counts_up) else {
            return CopySetting {
                pool: pool(placement),
                threads: self.copy_threads(),
                break_even_words: 0,
                scratch: None,
            };
        };
        // D.4, D.6, D95: the cores less one, and no more than the processors the process may use
        // less one (the review's m2: `available_parallelism` honours a cgroup's CPU quota), steps
        // doubling from two, the copy beyond the machine's largest cache, its scratch under the
        // session's own ceiling (the integrator's ruling of 2026-11-13 on the review's M1).
        let processors = std::thread::available_parallelism().map_or(1, |n| n.get());
        let cap = machine.cores().min(processors).saturating_sub(1).max(1);
        // Slice WS-K88: the test knob's V₀, the sweep not run, where it is set.
        let plan = mt_heap::count_up::CountUpPlan {
            fallback: default_gc_threads() as usize,
            ceiling_bytes: self.heap_ceiling_bytes(),
            break_even_words: env_count_up_break_even(),
            ..mt_heap::count_up::CountUpPlan::for_machine(cap, machine.cache_bytes)
        };
        let counted = pool(placement);
        let (result, scratch) = mt_heap::count_up::count_up_held(&counted, &plan);
        if result.falls_back() {
            // D.6's count, placed `spread`, the count-up's result kept on the pool so that the
            // diagnostics report why (the review's m1 and n1).
            let fallback = pool(mt_platform::Placement::Spread);
            fallback.record_count_up(result.clone());
            return CopySetting {
                pool: fallback,
                threads: u32::try_from(result.knee).unwrap_or(1),
                break_even_words: result.break_even_words,
                scratch,
            };
        }
        CopySetting {
            pool: counted,
            threads: u32::try_from(result.knee).unwrap_or(1),
            break_even_words: result.break_even_words,
            scratch,
        }
    }

    /// Whether the parallel executor runs.
    pub fn is_parallel(&self) -> bool {
        matches!(self.executor, ExecutorMode::Parallel { .. })
    }

    /// The `run.mode` of the results schema (`docs/maintain/conformance.md`).
    pub fn mode_name(&self) -> &'static str {
        if self.is_parallel() {
            "parallel"
        } else {
            "reference"
        }
    }

    /// The scheduler's mode for these options.
    pub fn scheduler_mode(&self) -> Mode {
        match self.executor {
            ExecutorMode::Reference => Mode::Reference { seed: self.seed },
            ExecutorMode::Parallel { workers } => Mode::Parallel {
                workers: workers.max(1),
            },
        }
    }

    /// The wall-clock limit of one test: `--timeout`, or 10 s in parallel mode (ADR-011 A.1;
    /// reference mode has none: its deadlock detection is structural).
    pub fn effective_timeout(&self) -> Option<Duration> {
        self.timeout
            .or_else(|| self.is_parallel().then_some(PARALLEL_TIMEOUT))
    }

    /// The per-test budget of a soak (ADR-022 J row 8, the runner WS-K8 recommended): the wall
    /// time one test's seeds may use together, `--test-budget` times the per-test limit
    /// ([`effective_timeout`](Self::effective_timeout)); once it is spent the test's remaining
    /// seeds are not run and the test fails. `None` outside a soak (`--seeds`), with
    /// `--test-budget 0`, and without a per-test limit — the reference executor without
    /// `--timeout`, whose seeds have no limit to multiply.
    pub fn test_budget_limit(&self) -> Option<Duration> {
        if self.seeds.is_none() || self.test_budget == 0 {
            return None;
        }
        self.effective_timeout()
            .map(|limit| limit.saturating_mul(self.test_budget))
    }
}

/// The status of a program whose main thread panics, and of one that [`ending_with_a_panic`] ends.
const PANICKED: i32 = 101;

/// Runs `worker`, a pool worker's whole life, and ends the program by `end` if it panics, as a panic of the
/// main thread's worker does. The panic has lost the process that ran there: nobody settles it, and what it
/// held stays held, so whoever waits for it waits for ever, and the program would go on with wrong
/// answers or none. The message and the place are printed by then.
///
/// What a person can do then, a server says before ([`WordAtAPanic`]).
fn ending_with_a_panic(end: impl FnOnce(i32), worker: impl FnOnce()) {
    if std::panic::catch_unwind(std::panic::AssertUnwindSafe(worker)).is_err() {
        errln!(
            "manytalk: a worker thread ended by the panic above, a fault of the runtime: the program ends"
        );
        if let Some(word) = WORD_AT_A_PANIC.get() {
            errln!("{word}");
        }
        end(PANICKED);
    }
}

static WORD_AT_A_PANIC: OnceLock<&str> = OnceLock::new();

/// What a command says when a panic ends it, in whichever thread: a pool worker's end says it, and this, kept by
/// the main thread as long as it serves, says it as the main thread's own panic drops it.
pub struct WordAtAPanic(&'static str);

impl WordAtAPanic {
    /// From now on `word` is said.
    pub fn new(word: &'static str) -> WordAtAPanic {
        let _ = WORD_AT_A_PANIC.set(word);
        WordAtAPanic(word)
    }
}

impl Drop for WordAtAPanic {
    fn drop(&mut self) {
        if std::thread::panicking() {
            errln!("{}", self.0);
        }
    }
}

/// The worker threads of a parallel session (ADR-011 A.2): each runs
/// `Executor::pool_worker(..).run_worker()` over its own interpreter and heap handle until the
/// pool is dropped, which sets their stop bits, wakes them and joins them.
pub struct WorkerPool {
    heap: Arc<SharedHeap>,
    sched: Arc<Scheduler>,
    threads: Vec<std::thread::JoinHandle<()>>,
}

impl WorkerPool {
    /// Number of pool threads (the host's worker 0 not counted).
    pub fn len(&self) -> usize {
        self.threads.len()
    }

    /// Sets the pool workers' stop bits, wakes them and joins them. What waited in their deques is
    /// left to the host's worker then (`Scheduler::gather_deques`).
    fn stop_and_join(&mut self) {
        for i in 1..=self.threads.len() {
            if let Some(slot) = self.heap.worker_slot_of(WorkerId(i as u32)) {
                slot.request_stop();
            }
        }
        self.sched.wake_workers();
        for thread in self.threads.drain(..) {
            let _ = thread.join();
        }
        self.sched.gather_deques();
    }
}

impl Drop for WorkerPool {
    fn drop(&mut self) {
        self.stop_and_join();
    }
}

/// The primitive registry of this binary (ADR-011 C.4): the interpreter's kernel table first,
/// then the facilities' table (`mt-facilities`: shared storage, transfer units, boundary
/// assessment, failure publication, actors, structured execution, shared regions), then the
/// transactions' (`mt-tx`, ADR-019 A.7).
pub fn primitive_registry() -> PrimitiveRegistry {
    PrimitiveRegistry::with(&[
        mt_interp::primitives::PRIMITIVES,
        mt_facilities::PRIMITIVES,
        mt_tx::PRIMITIVES,
    ])
}

/// The primitive table of this binary as the planner and compiler want it.
pub fn primitive_effects() -> BTreeMap<String, EffectCategory> {
    primitive_registry()
        .table()
        .into_iter()
        .map(|(name, effect)| (name.to_string(), effect))
        .collect()
}

/// How a run ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The interpreter's own outcome (`Done`, `Terminated`, `Error`).
    Step(Step),
    /// The step budget ran out.
    Looped,
    /// Nothing can run and the process is parked (ADR-011 A.1); the report.
    Deadlock(String),
    /// The wall-clock limit passed.
    Timeout,
}

impl From<Run> for Outcome {
    fn from(run: Run) -> Outcome {
        match run {
            Run::Done(v) => Outcome::Step(Step::Done(v)),
            Run::Terminated(t) => Outcome::Step(Step::Terminated(t)),
            Run::Error(e) => Outcome::Step(Step::Error(e)),
            Run::Deadlock(report) => Outcome::Deadlock(report),
            Run::Looped => Outcome::Looped,
            Run::Timeout => Outcome::Timeout,
            Run::Missing => Outcome::Step(Step::Error(VmError::NotRunnable)),
        }
    }
}

/// Refuses to build the kernel's sources under `root` unless they name this binary's runtime layout
/// (`corpus/Kernel-Objects/runtime-layout.st`; ADR-005's note on runtime layout 16). A kernel of
/// another layout compiles without an error, and its image then reads slots that have another
/// meaning: an old `corpus/` in the working directory and a new binary are enough. A root without the
/// kernel's root package is no kernel, and is not refused. Every command that builds a kernel, and
/// `verify`, asks here before it plans; `lint`, `convert` and `inspect` only read sources and don't.
///
/// The message names the folder and leads to the right one, since "rebuild it with `manytalk
/// build`", which an old image is refused with, may be how its reader came here. `next` is the
/// corpus that a search which found `root` comes to when `root` is gone, `None` for a folder that
/// the command line names: only where `next` is this binary's own does moving `root` away help.
/// `line` makes the command to run instead from the right corpus, as [`command_line`] writes it: the
/// refused command's own, so that the image it was to write or to compare is the same. `None` stands
/// for a command with `--project`, which takes `--kernel`.
pub fn check_kernel_layout(
    root: &Path,
    next: Option<PathBuf>,
    line: Option<&dyn Fn(Word) -> String>,
) -> Result<(), String> {
    let Some(package) = kernel_root_package(root) else {
        return Ok(());
    };
    let layout = read_runtime_layout(&package).map_err(|error| error.to_string())?;
    if layout == Some(RUNTIME_LAYOUT_VERSION) {
        return Ok(());
    }
    let own = own_kernel();
    let moving_helps = own.is_some() && own == next;
    Err(wrong_kernel_layout(
        root,
        layout,
        own.as_deref(),
        moving_helps,
        line,
    ))
}

/// [`own_corpus`] where its kernel is of this binary's runtime layout, which a binary exchanged
/// alone does not have beside it.
fn own_kernel() -> Option<PathBuf> {
    own_corpus().filter(|corpus| {
        kernel_root_package(corpus).is_some_and(|package| {
            matches!(read_runtime_layout(&package), Ok(Some(l)) if l == RUNTIME_LAYOUT_VERSION)
        })
    })
}

/// The corpus that came with this binary: the one next to the executable, or its cargo checkout's.
/// It is also where [`find_corpus`] goes on to when the working directory has none.
pub fn own_corpus() -> Option<PathBuf> {
    find_corpus_from(Path::new(""), executable_dir().as_deref()).map(|(corpus, _)| corpus)
}

/// The refusal of [`check_kernel_layout`]: `layout` is what the sources under `root` name, `own` the
/// corpus that belongs to this binary, when there is one beside it, and `moving_helps` says that the
/// same command takes `own` once `root` is gone.
fn wrong_kernel_layout(
    root: &Path,
    layout: Option<u16>,
    own: Option<&Path>,
    moving_helps: bool,
    line: Option<&dyn Fn(Word) -> String>,
) -> String {
    let theirs = match layout {
        Some(layout) => format!("are written for runtime layout {layout}"),
        None => "name no runtime layout, so they are older than layout 16".to_string(),
    };
    let (place, corpus) = match own {
        Some(own) => ("take this binary's own", own),
        None => (
            "take the corpus/ that came with this binary, with its path for path/to/corpus",
            Path::new("path/to/corpus"),
        ),
    };
    let corpus = Word::Path(corpus);
    let kernel = command_line("--kernel", &[corpus]);
    let instead = match line {
        Some(line) => format!("{}, or with `--project` add {kernel}", line(corpus)),
        None => format!("add {kernel}"),
    };
    let root = std::path::absolute(root).unwrap_or_else(|_| root.to_path_buf());
    let root = root.display();
    let moved = if moving_helps {
        format!("; or move {root} away, and this command finds this binary's own")
    } else {
        String::new()
    };
    format!(
        "the kernel's sources in {root} belong to another version of ManyTalk: they {theirs}, and this binary has runtime layout {RUNTIME_LAYOUT_VERSION}; {place}: {instead}{moved}"
    )
}

/// Resolves the image path in the order ADR-021 G.1 fixes (slice H1.1): `--image` (which must
/// exist), then `$MANYTALK_IMAGE` (which must exist), then [`DEFAULT_IMAGE`] in the working
/// directory, then [`BUNDLED_IMAGE`] next to the executable — the archive's layout. When none is
/// found, the default image is built into the working directory from the corpus, looked up the
/// same way: `corpus/` in the working directory, then next to the executable — never the cargo
/// checkout's that [`find_corpus`] finds for a project (slice WS-CC3, its review's m1): a
/// checkout's binary, which has no `kernel.mtimage` beside it, would then write
/// `build/kernel.mtimage` into any directory it runs in, where a release binary takes the image
/// beside it and writes nothing; it fails here instead, naming the places it looked. An image that
/// this binary does not run is refused with the remedy ([`image_to_run`]), and so is a corpus of
/// another runtime layout ([`check_kernel_layout`]).
pub fn ensure_image(image: Option<&Path>, command: &str) -> Result<PathBuf, String> {
    if let Some(path) = image {
        return if path.is_file() {
            image_to_run(path.to_path_buf(), ImageFrom::Option)
        } else {
            Err(format!("{} does not exist", path.display()))
        };
    }
    if let Some(value) = std::env::var_os(IMAGE_ENV).filter(|value| !value.is_empty()) {
        let path = PathBuf::from(value);
        return if path.is_file() {
            image_to_run(path, ImageFrom::Environment)
        } else {
            Err(format!(
                "${IMAGE_ENV} names {}, which does not exist",
                path.display()
            ))
        };
    }
    let path = PathBuf::from(DEFAULT_IMAGE);
    if path.is_file() {
        return image_to_run(path, ImageFrom::WorkingDirectory);
    }
    if let Some(bundled) = executable_dir().map(|dir| dir.join(BUNDLED_IMAGE))
        && bundled.is_file()
    {
        return image_to_run(bundled, ImageFrom::Executable);
    }
    let corpus = [PathBuf::from(DEFAULT_CORPUS)]
        .into_iter()
        .chain(executable_dir().map(|dir| dir.join(DEFAULT_CORPUS)))
        .find(|dir| dir.is_dir())
        .ok_or_else(|| {
            format!(
                "no image: {} is not set, neither {} nor {} next to the executable exists, and no {}/ to build one from is in the working directory or next to the executable (give --image)",
                IMAGE_ENV, DEFAULT_IMAGE, BUNDLED_IMAGE, DEFAULT_CORPUS
            )
        })?;
    check_kernel_layout(
        &corpus,
        executable_dir().map(|dir| dir.join(DEFAULT_CORPUS)),
        Some(&|corpus| {
            let image = Word::Path(Path::new(DEFAULT_IMAGE));
            command_line("manytalk build", &[corpus, Word::Option("-o"), image])
        }),
    )?;
    errln!(
        "manytalk {command}: {} does not exist; building it from {}/",
        path.display(),
        corpus.display()
    );
    let options = BootOptions {
        primitive_effects: primitive_effects(),
        ..BootOptions::default()
    };
    let plan = plan_corpus(&corpus, &options).map_err(|e| e.to_string())?;
    if !plan.is_ok() {
        for error in &plan.errors {
            errln!("{error}");
        }
        return Err("the corpus does not compile; no image built".to_string());
    }
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
    }
    crate::build::build(&plan, &options, true, &path)?;
    errln!(
        "manytalk {command}: built {} from {}/",
        path.display(),
        corpus.display()
    );
    Ok(path)
}

/// Which of the places [`ensure_image`] looks in gave the image.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ImageFrom {
    /// `--image`.
    Option,
    /// [`IMAGE_ENV`].
    Environment,
    /// [`DEFAULT_IMAGE`] in the working directory.
    WorkingDirectory,
    /// [`BUNDLED_IMAGE`] next to the executable.
    Executable,
}

/// The image at `path`, unless this binary does not run it: one of another image format, runtime
/// layout or bytecode version (`mt_boot::check_runnable`; ADR-039 G, slice WS-S1; ADR-023 G.8).
/// Every loader refuses such an image (the administrator's decision D201 (1)); here the refusal also
/// says how the command came to it and gives the command that rebuilds it where it lies
/// ([`rebuild_line`]), so that the same command runs afterwards. The working directory's takes
/// precedence over the image next to the executable, so that a release unpacked into an old
/// checkout meets the checkout's. No image is rebuilt behind the user's back. Any other fault of the
/// file is the load's to report.
fn image_to_run(path: PathBuf, from: ImageFrom) -> Result<PathBuf, String> {
    use std::io::Read;
    let mut head = Vec::new();
    let read = std::fs::File::open(&path)
        .and_then(|file| file.take(VERSIONS_BYTES as u64).read_to_end(&mut head));
    if read.is_err() {
        return Ok(path);
    }
    let error = match check_runnable(&head) {
        Err(
            error @ (InspectError::Image(mt_heap::ImageError::UnsupportedVersion(_))
            | InspectError::RuntimeLayout(_)
            | InspectError::BytecodeVersion(_)),
        ) => error,
        _ => return Ok(path),
    };
    let bundled = executable_dir()
        .map(|dir| dir.join(BUNDLED_IMAGE))
        .filter(|bundled| bundled.is_file());
    let named = if from == ImageFrom::Environment {
        format!("${IMAGE_ENV} names ")
    } else {
        String::new()
    };
    let precedence = if from == ImageFrom::WorkingDirectory {
        let over = bundled.as_ref().map_or(String::new(), |bundled| {
            format!(" over {}", bundled.display())
        });
        format!("; the working directory's image takes precedence{over}: rebuild or remove it")
    } else {
        String::new()
    };
    // The archive's own image is no place to write to: the working directory's comes before it
    // where the search found it, and nothing helps where it was named.
    let archives = bundled.is_some_and(
        |bundled| matches!((bundled.canonicalize(), path.canonicalize()), (Ok(a), Ok(b)) if a == b),
    );
    let line = match (archives, from) {
        (false, _) => rebuild_line(&path, own_kernel().as_deref()),
        (true, ImageFrom::Executable) => {
            rebuild_line(Path::new(DEFAULT_IMAGE), own_kernel().as_deref())
        }
        (true, _) => String::new(),
    };
    Err(format!(
        "{named}{}: {error}{line}{precedence}",
        path.display()
    ))
}

/// The whole command that builds the image at `path` anew, for its refusal. An application
/// project's image, `<dir>/build/<name>.mtimage` beside its `project.st`, is the project's to build.
/// Of any other the message says that the command builds the kernel alone, since an image of an
/// application may have been written there. `own` is this binary's corpus, when it has one.
fn rebuild_line(path: &Path, own: Option<&Path>) -> String {
    let project = std::path::absolute(path).ok().and_then(|path| {
        let dir = path.parent()?.parent()?;
        let project = read_project(dir).ok()?;
        (project.image_path() == path).then(|| dir.to_path_buf())
    });
    if let Some(dir) = project {
        let words = [Word::Option("--project"), Word::Path(&dir)];
        return format!("; here: {}", command_line("manytalk build", &words));
    }
    let (with, corpus) = match own {
        Some(own) => ("", own),
        None => (
            ", with the path of the corpus/ that came with this binary for path/to/corpus",
            Path::new("path/to/corpus"),
        ),
    };
    let words = [Word::Path(corpus), Word::Option("-o"), Word::Path(path)];
    format!(
        "; for the kernel alone{with}: {}",
        command_line("manytalk build", &words)
    )
}

/// The default ceiling in words this process's system granted after refusing a larger one, 0 until
/// one was refused (ADR-032 E.9): later opens start there, and the lowering is said once.
static GRANTED_CEILING: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// Opens `image` into the heap `options` configure (ADR-032 E.8, E.9): a ceiling or fixed heap the
/// options chose is opened as it is, its refusal the caller's usage error; the default ceiling, a
/// quarter of physical memory, is halved while the system refuses its reservation, down to
/// [`LEAST_DEFAULT_CEILING_BYTES`], the ceiling lowered with it and said once on standard error.
fn open_heap(
    image: &Path,
    options: &RuntimeOptions,
    setting: &CopySetting,
) -> Result<OpenedImage, InspectError> {
    use std::sync::atomic::Ordering;
    // ADR-032 D.4 (slice WS-R1P.4): the start's copy threads — the count-up's knee and V₀ — and
    // its pool lent to the heap the load makes.
    let open = |config: mt_heap::HeapConfig| {
        let config = mt_heap::HeapConfig {
            copy_threads: setting.threads,
            copy_break_even_words: setting.break_even_words,
            ..config
        };
        // ADR-037 A.2, H (slice WS-Y3): the local space's budget and its checking settings, for
        // the heap the load makes on this thread.
        mt_heap::with_local_config(options.local_config(), || {
            setting.pool.lend(|| open_image_with(image, config))
        })
    };
    if options.heap_limit_words.is_some() || options.heap_fixed_words.is_some() {
        return open(options.heap_config());
    }
    let least = usize::try_from(LEAST_DEFAULT_CEILING_BYTES / 8).unwrap_or(usize::MAX);
    let first = match GRANTED_CEILING.load(Ordering::Acquire) {
        0 => default_ceiling_words(),
        granted => granted,
    };
    let (opened, lowered) = halving(first, least, |ceiling| {
        open(options.heap_config_under(ceiling))
    });
    if let Some((bytes, ceiling)) = lowered
        && GRANTED_CEILING.swap(ceiling, Ordering::AcqRel) == 0
    {
        errln!(
            // ADR-032 E.9.
            "manytalk: the system refused to reserve {bytes} bytes for the heap; its ceiling is \
             lowered to {} bytes",
            ceiling as u64 * 8
        );
    }
    opened
}

/// Opens with `open` under the ceiling `first` (words), halved while the system refuses the
/// reservation, down to `least` (ADR-032 E.9); answers what the last open answered and, when it
/// opened under a lowered ceiling, the bytes first refused and the ceiling granted.
fn halving<T>(
    first: usize,
    least: usize,
    mut open: impl FnMut(usize) -> Result<T, InspectError>,
) -> (Result<T, InspectError>, Option<(u64, usize)>) {
    let mut ceiling = first;
    let mut refused = None;
    loop {
        match open(ceiling) {
            Err(InspectError::Image(mt_heap::ImageError::ReservationRefused { bytes }))
                if ceiling > least =>
            {
                refused.get_or_insert(bytes);
                ceiling = (ceiling / 2).max(least);
            }
            opened => {
                let lowered = refused
                    .filter(|_| opened.is_ok())
                    .map(|bytes| (bytes, ceiling));
                return (opened, lowered);
            }
        }
    }
}

/// Why [`Session::open_with`] could not open its image.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OpenError {
    /// What to tell the user, the image named.
    message: String,
    /// A usage error (ADR-031 J.2, ADR-032 E.8, E.9: `--heap-limit` or `--heap-fixed` below what
    /// the image needs, or more than the system grants), exit status 2.
    usage: bool,
}

impl OpenError {
    /// The status the command ends with: 2 for a usage error, 1 otherwise.
    pub fn exit_code(&self) -> std::process::ExitCode {
        std::process::ExitCode::from(if self.usage { 2 } else { 1 })
    }
}

impl std::fmt::Display for OpenError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

/// A heap with its interpreter, value semantics, host, scheduler and ledger.
pub struct Session {
    /// The heap.
    pub heap: Heap,
    /// The interpreter (adapters and host installed).
    pub interp: Interpreter,
    /// The scheduler every process of this session runs under (the interpreter shares it, as
    /// it shares the admission ledger, `Interpreter::ledger`).
    pub sched: Arc<Scheduler>,
    /// The image's value-semantics state, shared with the adapters and the hosts of every
    /// worker.
    pub values: Arc<Values>,
    /// Unhandled-exception reports and the transcript buffer.
    pub reports: Arc<ReportSink>,
    /// Host policy the command may adjust: transcript retention, file access.
    pub settings: Arc<HostSettings>,
    /// This binary's primitive table.
    pub effects: BTreeMap<String, EffectCategory>,
    /// Whether the heap is post-boot (`image_flags::IMAGE_FLAG_BOOTED`).
    pub booted: bool,
    /// The steps the run of the boot process took ([`boot`](Self::boot) or
    /// [`boot_except`](Self::boot_except)): every step the executor ran until it settled, 0
    /// before a boot. `manytalk build` reports it (slice WS-K94, the size audit's F22).
    pub boot_steps: u64,
    /// The runtime options the session was created with.
    pub options: RuntimeOptions,
    /// The worker threads of parallel mode (empty in reference mode).
    pub workers: WorkerPool,
    /// The blocking-service pool the hosts of every worker share, created on first use (slice
    /// WS-RJ2: kept here so that a supervised child adopts its private listener,
    /// [`Session::adopt_listener`]).
    net: Arc<NetPool>,
}

impl Session {
    /// Wires an interpreter over `heap` with the default runtime options; `echo` copies the
    /// transcript to standard output as it is written.
    pub fn over(heap: Heap, values: Values, echo: bool, booted: bool) -> Session {
        Session::over_with(heap, values, echo, booted, &RuntimeOptions::default())
    }

    /// Wires an interpreter, a reference-mode scheduler and a ledger over `heap`.
    pub fn over_with(
        heap: Heap,
        values: Values,
        echo: bool,
        booted: bool,
        options: &RuntimeOptions,
    ) -> Session {
        let values = Arc::new(values);
        let effects = primitive_effects();
        let reports = Arc::new(ReportSink::default());
        let settings = Arc::new(HostSettings::default());
        let mut scheduler = Scheduler::new(options.scheduler_mode())
            .with_weights(options.band_weights)
            .with_quantum(options.quantum)
            .with_clock(options.clock);
        if let Some(workers) = options.secondary_pool {
            scheduler = scheduler.with_secondary_pool(workers);
        }
        // ADR-032 E.10 (slice WS-K92): the idle trigger, over every worker thread.
        scheduler = scheduler.with_idle(options.gc_idle());
        // Shared so that on Windows its sleeps on the monotonic clock end through its timer
        // thread, not on the system's tick (ADR-026 B.4); elsewhere `Arc::new`.
        let sched = scheduler.shared();
        let ledger = Arc::new(Ledger::new(options.capacities));
        // A debugging aid (docs/maintain/development.md): `MANYTALK_GC_STRESS=N` collects at every N-th
        // allocation of each worker, which turns a missed root into a prompt failure.
        if let Some(every) = env_gc_stress() {
            heap.set_gc_stress_every(every);
        }
        // ADR-034 E.4 (the test binary `heap-verify`; slice WS-RC0): `MANYTALK_SLIDE_ORACLE=1` has
        // every full and requested collection compact by the layout oracle, the roots visited
        // twice and their records compared, a third visit and the heap verifier after each; under
        // `--gc-compact never` they copy (slice WS-K24).
        #[cfg(feature = "heap-verify")]
        if std::env::var_os("MANYTALK_SLIDE_ORACLE").is_some_and(|v| v == "1") {
            mt_heap::slide_oracle::set_slide_oracle_always(true);
        }
        let net = Arc::new(NetPool::default());
        let host = |values: &Arc<Values>| {
            CliHost::with_pool(
                Arc::clone(values),
                effects.clone(),
                echo,
                Arc::clone(&reports),
                Arc::clone(&settings),
                Arc::clone(&sched),
                Arc::clone(&net),
            )
        };
        // ADR-032 A.1 (the review's finding M1): this thread waits in the session's managed waits,
        // whichever thread loaded the image; a collection's leader unparks it while it holds it.
        heap.register_idle_thread();
        let mut interp = Interpreter::new(&heap);
        interp.set_registry(primitive_registry());
        mt_facilities::install(&mut interp);
        mt_tx::install(&mut interp);
        // The session's striped orecs (ADR-019 D.1), before anything runs; `--orec-stripes` was
        // checked when it was parsed.
        let stripes = mt_authority::StripeTable::new(options.orec_stripes)
            .unwrap_or_else(|_| mt_authority::StripeTable::default());
        let _ = interp.authority.set_stripes(stripes);
        // ADR-020 J.2: the speculation window, read at every transactional admission (WS-F4.2).
        interp
            .world
            .set_speculation_window(options.speculation_window);
        // ADR-022 A.1, C.4 (slice M8.0): the Level 0 switch, read by `run_for`'s dispatch and
        // `RuntimeDiagnostics levelZeroMode`; the workers' siblings share the world. Since slice
        // M9.0 the session's form (ADR-028 A.2: off, restricted or broad).
        interp.world.set_level0_form(options.level0);
        // The bound of each process's stacks (ADR-003's amendment of that name): a small heap ceiling
        // brings it down with it.
        interp.world.set_stack_bound(
            usize::try_from(options.heap_ceiling_bytes())
                .unwrap_or(usize::MAX)
                .min(mt_interp::DEFAULT_STACK_BOUND),
        );
        // ADR-039 I (slice WS-M2): the method cache's sets where the session fixes them, before the
        // workers' siblings take this one's size.
        if let Some(sets) = options.method_cache_sets.or_else(env_method_cache_sets) {
            interp.set_method_cache_sets(sets);
        }
        interp.set_scheduler(Arc::clone(&sched));
        interp.set_ledger(Arc::clone(&ledger));
        // ADR-036 B.1, C.1 (slice WS-J1a): the session's JIT, its region made before anything
        // runs; where the system refuses executable memory, or the build makes no region, the
        // session runs interpreted, with one notice a process where it asked for the JIT
        // (`jit_asked`). `RuntimeDiagnostics jit` answers `#off` then in any case.
        let (code_size, code_limit) = options.jit_code_size();
        if options.jit()
            && let Err(refused) =
                interp
                    .world
                    .enable_jit(options.jit_stress(), code_size, code_limit)
            && options.jit_asked()
        {
            static NOTICE: std::sync::Once = std::sync::Once::new();
            // ADR-036 C.1.
            NOTICE.call_once(|| {
                errln!("manytalk: the JIT is off: {refused}; the program runs interpreted")
            });
        }
        // ADR-023 B.2, C (slice WS-W2.1): the collection hooks — the tag census and the weak
        // policy — eagerly, the scheduler being final, before anything runs or collects.
        interp.install_tag_census();
        interp.set_value_semantics(Box::new(ValuesAdapter(values.clone())));
        interp.set_big_integers(Box::new(BigIntegerAdapter(values.clone())));
        interp.set_host(Box::new(host(&values)));
        // The pool workers of parallel mode (ADR-011 A.2): worker 0 is this thread; the default
        // pool's workers come first, then a secondary pool's (`Scheduler::worker_threads`).
        let mut threads = Vec::new();
        if let ExecutorMode::Parallel { .. } = options.executor {
            let shared = Arc::clone(heap.shared());
            let workers = sched.worker_threads();
            shared.ensure_workers(workers.max(1));
            // ADR-024's section "Windows' processor groups for the workers" (slice WS-N5): in the
            // measuring build `worker-groups` on Windows each worker may be given its processor
            // group, by the rule `MANYTALK_WORKER_GROUPS` names, the workers of a secondary pool
            // counted; a shipped build gives none at any count (the administrator's decision D123:
            // Windows' own placement), nor does any other platform. A refused call leaves that
            // worker where Windows puts it, never fatal; the counts of given and refused
            // (`outcomes`) are read by the measuring build's line alone (the review's n3).
            #[cfg(all(windows, feature = "worker-groups"))]
            let groups = mt_platform::WorkerPlacement::new(
                &mt_platform::topology(),
                workers.max(1) as usize,
                worker_group_spread(),
            );
            // Every handle is attached before the first worker runs: `attach` waits for a round in
            // progress, and a round a running worker leads waits for this thread's own handle. No
            // process is ready here today, so none leads one; a saved image's would be.
            let others: Vec<_> = (1..workers.max(1))
                .map(|i| {
                    let worker_heap = shared.attach(WorkerId(i));
                    let worker_interp = interp.sibling(
                        &worker_heap,
                        Box::new(ValuesAdapter(values.clone())),
                        Box::new(BigIntegerAdapter(values.clone())),
                        Box::new(host(&values)),
                    );
                    (i, worker_interp, worker_heap)
                })
                .collect();
            for (i, worker_interp, worker_heap) in others {
                let thread = std::thread::Builder::new()
                    .name(format!("mt-worker-{i}"))
                    .spawn(move || {
                        let (mut interp, mut heap) = (worker_interp, worker_heap);
                        ending_with_a_panic(
                            |status| std::process::exit(status),
                            || {
                                Executor::pool_worker(&mut interp, &mut heap).run_worker();
                            },
                        );
                    })
                    .expect("a worker thread can be spawned");
                #[cfg(all(windows, feature = "worker-groups"))]
                groups.on_spawn(i as usize, &thread);
                threads.push(thread);
            }
            #[cfg(all(windows, feature = "worker-groups"))]
            report_worker_groups(&groups, workers);
        }
        let workers = WorkerPool {
            heap: Arc::clone(heap.shared()),
            sched: Arc::clone(&sched),
            threads,
        };
        Session {
            heap,
            interp,
            sched,
            values,
            reports,
            settings,
            effects,
            booted,
            boot_steps: 0,
            options: options.clone(),
            workers,
            net,
        }
    }

    /// Adopts `listener`, which the host bound on loopback, into the session's blocking-service
    /// pool, so that the image serves it through the answered handle as if `netListen` had bound
    /// it; every connection it accepts is held to `handshake` first (ADR-035 J.6, slice WS-RJ2: a
    /// supervised child's private listener, `mt_net::ServicePool::adopt_listener`). Answers the
    /// handle and the port.
    pub fn adopt_listener(
        &self,
        listener: std::net::TcpListener,
        handshake: Option<mt_net::Handshake>,
    ) -> Result<(u64, u16), String> {
        self.net
            .adopt_listener(&self.sched, listener, handshake)
            .map_err(|error| format!("cannot adopt the listener: {error}"))
    }

    /// Holds every listener the image's `netListen` binds from now on to `rule`, `None` to none
    /// (slice WS-RJ3; [`mt_net::ServicePool::admit_listens`]): set around the doit that binds a
    /// server's port, so that its accepts answer a connection only once it sent a request.
    pub fn admit_listens(&self, rule: Option<mt_net::AdmissionRule>) {
        self.net.admit_listens(&self.sched, rule);
    }

    /// Grants the image the addresses of `reach` to listen on and to connect to (TESSERA's
    /// decisions T32 and T70; [`mt_net::ServicePool::grant`]): `manytalk run`'s, before
    /// anything runs.
    pub fn grant_network(&self, reach: mt_net::Reach) {
        self.net.grant(&self.sched, reach);
    }

    /// Opens `image` and wires the interpreter with `options`.
    pub fn open_with(
        image: &Path,
        echo: bool,
        options: &RuntimeOptions,
    ) -> Result<Session, OpenError> {
        let failed = |message: String, usage: bool| OpenError {
            message: format!("{}: {message}", image.display()),
            usage,
        };
        // ADR-032 D.4 (slice WS-R1P.4): the count-up before the image loads, its copy threads
        // lent to the heap the load makes, its knee and V₀ the heap's per-collection count, its
        // scratch blocks held, pages given back, until the load is done (below).
        let setting = options.copy_setting();
        // Into the heap the options configure (`heap_config`; ADR-027 B.2, ADR-032 E.8), a default
        // ceiling the system refuses halved (E.9).
        let opened = open_heap(image, options, &setting).map_err(|error| {
            let chosen = options.heap_limit_words.is_some() || options.heap_fixed_words.is_some();
            match error {
                InspectError::Image(mt_heap::ImageError::BelowHeapLimit { .. }) => {
                    failed(error.to_string(), true)
                }
                // E.9 (the review's minor finding 9): a refused `--heap-limit` or `--heap-fixed`
                // is a usage error naming the refusal, never an abort.
                InspectError::Image(mt_heap::ImageError::ReservationRefused { .. }) if chosen => {
                    failed(
                        format!(
                            // ADR-032 E.9.
                            "{error}: the heap's size is more than this system grants \
                             (`--heap-limit`, `--heap-fixed`)"
                        ),
                        true,
                    )
                }
                _ => failed(error.to_string(), false),
            }
        });
        // The heap has its semispaces and the image is loaded (or the load failed): the count-up's
        // scratch blocks are freed only now, so that no zeroed allocation of the load reused and
        // cleared them (the integrator's ruling of 2026-11-13).
        drop(setting.scratch);
        let opened = opened?;
        let OpenedImage {
            heap,
            values,
            meta,
            roots,
            ..
        } = opened;
        let mut session =
            Session::over_with(heap, values, echo, image_flags::booted(meta.flags), options);
        // ADR-032 E.11.4 part 1 (slice WS-LS1): the low-space reporter's lines on standard error
        // for every session a command opens from an image (`run`, `test`, `serve`, `mcp`).
        session
            .heap
            .shared()
            .set_low_space_reporter(Some(options.heap_setting_text()));
        // The image's idle actors (ADR-017 H), before anything allocates: nothing has run yet,
        // so the persisted roots are where the load put them.
        session
            .interp
            .restore_actors(&session.heap, &roots)
            .map_err(|e| failed(e.to_string(), false))?;
        Ok(session)
    }

    /// Warns on standard error when the heap is pre-boot: global services are then
    /// uninitialised (`run`/`test` never initialise anything, ADR-009).
    pub fn warn_if_pre_boot(&self, command: &str) {
        if !self.booted {
            errln!(
                "manytalk {command}: warning: the image is pre-boot (built without the boot phase); global services such as Transcript are uninitialised"
            );
        }
    }

    /// The executor over this session's interpreter and heap.
    pub fn executor(&mut self) -> Executor<'_> {
        Executor::new(&mut self.interp, &mut self.heap)
    }

    /// Admits a process (its entry activation pushed) into the scheduler; answers its pid.
    pub fn admit(&mut self, process: Process) -> Result<Pid, VmError> {
        self.executor().admit(process)
    }

    /// A process running `method` (a compiled doit taking no arguments) on `nil`, admitted.
    pub fn spawn_eval(&mut self, method: Oop) -> Result<Pid, VmError> {
        let process = self.eval_process(method)?;
        self.admit(process)
    }

    /// The process that [`spawn_eval`](Self::spawn_eval) admits, not admitted yet, for a caller that
    /// first sets what the process runs under: once admitted it runs at once under the parallel
    /// executor, on another worker. Nothing may allocate in between.
    pub fn eval_process(&mut self, method: Oop) -> Result<Process, VmError> {
        let nil = self.interp.nil();
        self.interp.spawn(&mut self.heap, nil, method, &[])
    }

    /// A process sending `selector` (a Symbol) with `args` to `receiver`, admitted.
    pub fn spawn_send(
        &mut self,
        receiver: Oop,
        selector: Oop,
        args: &[Oop],
    ) -> Result<Pid, VmError> {
        let process = self
            .interp
            .spawn_send(&mut self.heap, receiver, selector, args)?;
        self.admit(process)
    }

    /// Runs the executor until `pid` settles, the budget is spent, the deadline passes or
    /// nothing can run.
    pub fn run(&mut self, pid: Pid, budget: Option<u64>, deadline: Option<Instant>) -> Outcome {
        self.executor().run_until(pid, budget, deadline).into()
    }

    /// [`run`](Self::run) whose step budget counts the quanta of the processes whose pid is at
    /// least `first` (`Executor::run_until_since`; `manytalk test`, slice WS-K77): a test's
    /// process and every process begun after it, never one an earlier test left running.
    /// Answers the outcome and the steps the budget counted.
    pub fn run_since(
        &mut self,
        pid: Pid,
        first: Pid,
        budget: Option<u64>,
        deadline: Option<Instant>,
    ) -> (Outcome, u64) {
        let (run, steps) = self
            .executor()
            .run_until_since(pid, first, budget, deadline);
        (run.into(), steps)
    }

    /// Runs `pid` with the step budget and no wall-clock limit.
    pub fn run_bounded(&mut self, pid: Pid) -> Outcome {
        self.run(pid, Some(STEP_BUDGET), None)
    }

    /// [`run_bounded`](Self::run_bounded) answering the steps it ran too
    /// (`Executor::run_until_counted`): the boot's count.
    pub fn run_bounded_counted(&mut self, pid: Pid) -> (Outcome, u64) {
        let (run, steps) = self
            .executor()
            .run_until_counted(pid, Some(STEP_BUDGET), None);
        (run.into(), steps)
    }

    /// Runs `pid` with the step budget counting its own steps only and no wall-clock limit
    /// (`manytalk run --reference`; ADR-028 O.4 item 3, slice WS-K12): the quanta its worker runs for
    /// other work while it waits — the children of a `parallelCollect:`, a helped producer —
    /// spend none of it, and its own count on every worker (`Executor::run_until_own`), so a long
    /// parallel doit answers instead of ending at the budget (ADR-024's notes of slice N2.1,
    /// finding 6), and an endless one ends.
    pub fn run_own_bounded(&mut self, pid: Pid) -> Outcome {
        self.executor()
            .run_until_own(pid, Some(STEP_BUDGET), None)
            .into()
    }

    /// [`run_own_bounded`](Self::run_own_bounded) without the step budget: `pid` runs until it
    /// settles, every process is parked (a deadlock) or the process is stopped (`manytalk run`,
    /// D271; with `--reference` under `--no-step-limit`, ADR-T01 F row H12, TESSERA's decision T28).
    pub fn run_own_unbounded(&mut self, pid: Pid) -> Outcome {
        self.executor().run_until_own(pid, None, None).into()
    }

    /// Re-arms the settled process `pid` with the send of `selector` (by name) to `receiver`,
    /// re-admits it and runs it with a budget of its own steps and a wall-clock limit: what other
    /// processes run on this worker meanwhile, one that never ends for instance, spends none of it.
    pub fn send_with(
        &mut self,
        pid: Pid,
        receiver: Oop,
        selector: &str,
        args: &[Oop],
        budget: Option<u64>,
        deadline: Option<Instant>,
    ) -> Result<Outcome, VmError> {
        self.rearm(pid, receiver, selector, args)?;
        Ok(self.executor().run_until_own(pid, budget, deadline).into())
    }

    /// [`send_with`](Self::send_with) whose step budget counts the quanta of `pid` and of every
    /// process begun after it ([`run_since`](Self::run_since); `manytalk test`, slice WS-K77).
    /// Answers the outcome and the steps the budget counted.
    pub fn send_since(
        &mut self,
        pid: Pid,
        receiver: Oop,
        selector: &str,
        args: &[Oop],
        budget: Option<u64>,
        deadline: Option<Instant>,
    ) -> Result<(Outcome, u64), VmError> {
        self.rearm(pid, receiver, selector, args)?;
        Ok(self.run_since(pid, pid, budget, deadline))
    }

    /// Re-arms the settled process `pid` with the send of `selector` (by name) to `receiver`
    /// and re-admits it.
    fn rearm(
        &mut self,
        pid: Pid,
        receiver: Oop,
        selector: &str,
        args: &[Oop],
    ) -> Result<(), VmError> {
        let Some(selector) = self.symbol(selector) else {
            return Err(VmError::MissingSelector("selector"));
        };
        let Some(mut process) = self.sched.take_terminal(pid) else {
            return Err(VmError::NotRunnable);
        };
        self.interp
            .start_send(&mut self.heap, &mut process, receiver, selector, args)?;
        self.executor().readmit(process)?;
        Ok(())
    }

    /// The in-image boot phase of `manytalk build` (ADR-009): sends `Smalltalk bootstrap` from
    /// a shared-region process and runs it to completion under the executor; the process is
    /// dropped with the session afterwards so that nothing of it survives in the image. An
    /// unhandled exception, a fatal interpreter error or an exhausted step budget fails the
    /// build with the report.
    pub fn boot(&mut self) -> Result<(), String> {
        let smalltalk = self
            .heap
            .slot(self.heap.image_root(), special_objects::SMALLTALK);
        if !smalltalk.is_reference() || smalltalk == self.interp.nil() {
            return Err("the image binds no Smalltalk (SystemDictionary) instance".to_string());
        }
        let Some(selector) = self.symbol("bootstrap") else {
            return Err("the corpus defines no SystemDictionary>>bootstrap".to_string());
        };
        let mut process = self
            .interp
            .new_shared_process(&mut self.heap)
            .map_err(|e| format!("cannot create the boot process: {e}"))?;
        // Read afresh: creating the process allocates, a GC point (`MANYTALK_GC_STRESS`).
        let smalltalk = self
            .heap
            .slot(self.heap.image_root(), special_objects::SMALLTALK);
        let selector = self.symbol("bootstrap").unwrap_or(selector);
        self.interp
            .start_send(&mut self.heap, &mut process, smalltalk, selector, &[])
            .map_err(|e| format!("cannot start Smalltalk bootstrap: {e}"))?;
        let pid = self
            .admit(process)
            .map_err(|e| format!("cannot admit the boot process: {e}"))?;
        let (outcome, steps) = self.run_bounded_counted(pid);
        self.boot_steps = steps;
        match outcome {
            Outcome::Step(Step::Done(_)) => {
                self.booted = true;
                Ok(())
            }
            Outcome::Step(Step::Terminated(mt_process::Termination::Unhandled(
                mt_process::Failed { exception, .. },
            ))) => {
                let report = self
                    .reports
                    .last
                    .borrow()
                    .clone()
                    .unwrap_or_else(|| self.describe_exception(pid, exception));
                Err(format!("Smalltalk bootstrap failed: {report}"))
            }
            Outcome::Step(Step::Terminated(mt_process::Termination::Cancelled)) => {
                Err("Smalltalk bootstrap was cancelled".to_string())
            }
            Outcome::Step(Step::Error(error)) => Err(format!(
                "Smalltalk bootstrap: fatal interpreter error: {error}"
            )),
            Outcome::Looped => Err("Smalltalk bootstrap exhausted the step budget".to_string()),
            Outcome::Deadlock(report) => Err(format!("Smalltalk bootstrap: {report}")),
            Outcome::Timeout => Err("Smalltalk bootstrap timed out".to_string()),
            Outcome::Step(Step::Continue | Step::Yield | Step::Parked(_) | Step::ModeSwitch) => {
                unreachable!("the executor runs through these")
            }
        }
    }

    /// The boot phase of an application's build (`manytalk build --project`; ADR-035 B.7, the
    /// administrator's decision D119 question 5 (a); slice WS-AP1): `Smalltalk bootstrapExcept:`
    /// with the names of the classes the application's packages define, run in the shared-region
    /// boot process as [`boot`](Self::boot) runs `bootstrap` — the kernel's classes initialised
    /// and sealed, the globals sealed, the application's classes left alone, never sent a
    /// message. The doit is compiled into the pre-boot image and started in the boot process
    /// (`Interpreter::continue_with`). An empty list is [`boot`](Self::boot).
    pub fn boot_except(&mut self, application_classes: &[String]) -> Result<(), String> {
        if application_classes.is_empty() {
            return self.boot();
        }
        let names: Vec<String> = application_classes
            .iter()
            .map(|name| format!("#'{}'", name.replace('\'', "''")))
            .collect();
        let source = format!("Smalltalk bootstrapExcept: #({})", names.join(" "));
        let method = self
            .compile(&source)
            .map_err(|e| format!("cannot compile the boot phase's doit ({source}): {e}"))?;
        // Pinned across the boot process's creation, which allocates (a GC point).
        self.interp.pinned().push(method);
        let process = self.interp.new_shared_process(&mut self.heap);
        let method = self.interp.pinned().pop().expect("the doit pinned above");
        let mut process = process.map_err(|e| format!("cannot create the boot process: {e}"))?;
        let nil = self.interp.nil();
        self.interp
            .continue_with(&self.heap, &mut process, nil, method, &[])
            .map_err(|e| format!("cannot start Smalltalk bootstrapExcept: {e}"))?;
        let pid = self
            .admit(process)
            .map_err(|e| format!("cannot admit the boot process: {e}"))?;
        let (outcome, steps) = self.run_bounded_counted(pid);
        self.boot_steps = steps;
        self.settled("Smalltalk bootstrapExcept:", pid, outcome)?;
        self.booted = true;
        Ok(())
    }

    /// `Ok` when `outcome`, the run of `pid` doing `what`, ended with the process done; else the
    /// report naming `what`: the unhandled exception's, a fatal error, an exhausted step budget, a
    /// deadlock, a time-out or a cancellation.
    pub fn settled(&self, what: &str, pid: Pid, outcome: Outcome) -> Result<Oop, String> {
        match outcome {
            Outcome::Step(Step::Done(value)) => Ok(value),
            Outcome::Step(Step::Terminated(mt_process::Termination::Unhandled(
                mt_process::Failed { exception, .. },
            ))) => {
                let report = self
                    .reports
                    .last
                    .borrow()
                    .clone()
                    .unwrap_or_else(|| self.describe_exception(pid, exception));
                Err(format!("{what} failed: {report}"))
            }
            Outcome::Step(Step::Terminated(mt_process::Termination::Cancelled)) => {
                Err(format!("{what} was cancelled"))
            }
            Outcome::Step(Step::Error(error)) => {
                Err(format!("{what}: fatal interpreter error: {error}"))
            }
            Outcome::Looped => Err(format!("{what} exhausted the step budget")),
            Outcome::Deadlock(report) => Err(format!("{what}: {report}")),
            Outcome::Timeout => Err(format!("{what} timed out")),
            Outcome::Step(Step::Continue | Step::Yield | Step::Parked(_) | Step::ModeSwitch) => {
                unreachable!("the executor runs through these")
            }
        }
    }

    /// Runs every process the boot phase left to quiescence (ADR-017 H): the init turns and
    /// messages of the actors the boot spawned run before the image is saved. Work that can never
    /// finish fails the build with the deadlock report.
    pub fn drain(&mut self) -> Result<(), String> {
        match self.executor().run_all(Some(STEP_BUDGET)) {
            Run::Done(_) => Ok(()),
            Run::Deadlock(report) => Err(format!(
                "the boot phase left work that cannot finish: {report}"
            )),
            Run::Looped => Err("draining the boot phase exhausted the step budget".to_string()),
            other => Err(format!("draining the boot phase failed: {other:?}")),
        }
    }

    /// Forgets `pid` once it has settled and will not be re-armed (`Executor::forget`).
    pub fn forget(&mut self, pid: Pid) {
        self.executor().forget(pid);
    }

    /// A stop-the-world collection led by this thread, worker 0, over the interpreter's roots
    /// (`mt_heap::Heap::collect`; every other worker parks or lends its roots): the test runner's
    /// after a test that left idle actors of its own, which it reclaims when nothing reaches them
    /// (ADR-023 D.4; slice WS-W2.3).
    pub fn collect(&mut self) {
        // ADR-031 I.1 (measuring build `gc-log`; slice WS-P8.0d): recorded as the runner's.
        #[cfg(feature = "gc-log")]
        let _label = mt_heap::gc_log::Label::set("runner");
        self.interp.retire_before_collection();
        let mut roots: [&mut dyn Roots; 1] = [&mut self.interp];
        self.heap.collect(&mut roots);
    }

    /// Drains the `Transcript` service (ADR-017 J) before the command reads the transcript
    /// device: `Transcript flush` — a request the service answers only after every message
    /// accepted before it, so after everything written so far has reached the device — runs in a
    /// fresh process until it settles or `deadline` passes. The step budget counts the flush's own
    /// steps: with every step this worker ran it was spent by processes that never end, and the
    /// lines still on their way were lost without a word. Quiet: an
    /// image without the service (pre-boot) only flushes the device, and a drain that cannot
    /// finish reports nothing and leaves the device as it is. Answers the flush's process, settled
    /// or not, or `None` when there was none: the service's turn that answers the request carries
    /// it as its message's sender (slice WS-WK), and the parallel executor may still be ending
    /// that turn when its reply has settled the flush here.
    pub fn drain_transcript(&mut self, deadline: Option<Instant>) -> Option<Pid> {
        let transcript = self.interp.global(&self.heap, "Transcript")?;
        if transcript == self.interp.nil() {
            return None;
        }
        let flush = self.symbol("flush")?;
        let quiet = self.reports.quiet.get();
        self.reports.quiet.set(true);
        let pid = self.spawn_send(transcript, flush, &[]).ok();
        if let Some(pid) = pid {
            self.executor()
                .run_until_own(pid, Some(STEP_BUDGET), deadline);
            self.forget(pid);
        }
        self.reports.quiet.set(quiet);
        pid
    }

    /// Stops the pool workers of parallel mode (ADR-011 A.2) while this thread — worker 0 —
    /// waits idle with its roots lent: a worker that collects meanwhile neither waits for this
    /// thread nor misses the shared roots this interpreter traces. Dropping the session stops
    /// the pool as well, but only after worker 0's heap handle is gone, so the commands call
    /// this first. A no-op in reference mode.
    pub fn stop_workers(&mut self) {
        if self.workers.len() == 0 {
            return;
        }
        let pool = &mut self.workers;
        let mut roots: [&mut dyn Roots; 1] = [&mut self.interp];
        self.heap.idle(&mut roots, || pool.stop_and_join());
    }

    /// The interned Symbol spelled `name`, if the image has it.
    pub fn symbol(&self, name: &str) -> Option<Oop> {
        // Under the world's symbol lock: a worker may be interning on another thread.
        self.interp.symbol_named(&self.heap, name)
    }

    /// The boundary-capture warnings of `source` as a doit on `nil` (slice A13).
    pub fn doit_warnings(&self, source: &str) -> Vec<LiveWarning> {
        doit_warnings_in_image(&self.heap, source, self.interp.nil(), None).unwrap_or_default()
    }

    /// Compiles `source` as a doit on `nil` into the image.
    pub fn compile(&mut self, source: &str) -> Result<Oop, LiveError> {
        self.compile_entry(source, true)
    }

    /// [`compile`](Self::compile) for an image that is to be saved, which keeps the source when
    /// `keep_source` is set.
    pub fn compile_entry(&mut self, source: &str, keep_source: bool) -> Result<Oop, LiveError> {
        let nil = self.interp.nil();
        compile_doit_into_image(
            &mut self.heap,
            &mut self.interp,
            &self.values,
            source,
            nil,
            None,
            &self.effects,
            keep_source,
        )
    }

    /// `value printString`, sent inside the settled process `pid` (the process that produced
    /// `value`), with a `budget` of its own steps; a class-based description when that fails (with a
    /// note on standard error saying why).
    pub fn print_string(&mut self, pid: Pid, value: Oop, budget: Option<u64>) -> String {
        let (printed, value) = self.ask_text(pid, value, "printString", budget, None);
        printed.unwrap_or_else(|| {
            let report = self.reports.last.borrow().clone();
            let why = match report.as_deref() {
                Some(report) => report.lines().next().unwrap_or(report),
                None => "it answered no text",
            };
            errln!("manytalk: printString failed ({why}); showing the class instead");
            self.describe(value)
        })
    }

    /// The text that `object` answers to the unary `selector`, sent inside the settled process `pid`
    /// without a report of its failure, or `None`; and `object` again, which the send may have moved.
    fn ask_text(
        &mut self,
        pid: Pid,
        object: Oop,
        selector: &str,
        budget: Option<u64>,
        deadline: Option<Instant>,
    ) -> (Option<String>, Oop) {
        self.reports.quiet.set(true);
        *self.reports.last.borrow_mut() = None;
        // Pinned across the send, which may collect: the caller reads it again.
        let at = self.interp.pinned().len();
        self.interp.pinned().push(object);
        let text = match self.send_with(pid, object, selector, &[], budget, deadline) {
            Ok(Outcome::Step(Step::Done(text)))
                if text.is_reference() && self.heap.format(text) == Format::Bytes =>
            {
                Some(String::from_utf8_lossy(self.heap.bytes(text)).into_owned())
            }
            _ => None,
        };
        let object = self.interp.pinned()[at];
        self.interp.pinned().truncate(at);
        self.reports.quiet.set(false);
        (text, object)
    }

    /// The first line of `report`, the report of `exception` with which the process `pid` has ended,
    /// completed with the text that the exception's class makes itself (`description`, `messageText`), or
    /// `None` where it needs no completion or there is no such text. The runtime's report runs no method
    /// of the exception (`Interpreter::describe_exception`), so it names the class alone then; now that
    /// the process has ended the exception can be asked, for a second at most.
    pub fn completed_first_line(
        &mut self,
        pid: Pid,
        exception: Oop,
        report: &str,
    ) -> Option<String> {
        let class = self.interp.class_name_of(&self.heap, exception);
        let first = report.lines().next()?;
        if first != format!("Unhandled {class}") {
            return None;
        }
        let deadline = Instant::now() + std::time::Duration::from_secs(1);
        let budget = Some(STEP_BUDGET);
        let (text, _) = self.ask_text(pid, exception, "messageText", budget, Some(deadline));
        text.filter(|text| !text.is_empty() && *text != class)
            .map(|text| format!("{first}: {text}"))
    }

    /// `Interpreter::describe_exception` for the settled process `pid`.
    pub fn describe_exception(&self, pid: Pid, exception: Oop) -> String {
        let interp = &self.interp;
        let heap = &self.heap;
        self.sched
            .with_process(pid, |process| {
                interp.describe_exception(heap, process, exception)
            })
            .unwrap_or_else(|| {
                format!(
                    "Unhandled {}",
                    self.interp.class_name_of(&self.heap, exception)
                )
            })
    }

    /// Restarts the scheduler's decision stream from `seed` (`--seeds A..B`).
    pub fn reseed(&self, seed: u64) {
        self.sched.reseed(seed);
    }

    /// A description that needs no Smalltalk code.
    pub fn describe(&self, value: Oop) -> String {
        if let Some(n) = value.small_integer_value() {
            return n.to_string();
        }
        if let Some(c) = value.character_value().and_then(char::from_u32) {
            return format!("${c}");
        }
        if value == self.interp.nil() {
            return "nil".to_string();
        }
        if value == self.interp.true_object() {
            return "true".to_string();
        }
        if value == self.interp.false_object() {
            return "false".to_string();
        }
        let class = self.interp.class_name_of(&self.heap, value);
        let article = if class
            .chars()
            .next()
            .is_some_and(|c| "AEIOUaeiou".contains(c))
        {
            "an"
        } else {
            "a"
        };
        format!("{article} {class}")
    }

    /// Whether `object`'s class or one of its superclasses is named `name`.
    pub fn is_kind_of(&self, object: Oop, name: &str) -> bool {
        let Ok(view) = ImageView::new(&self.heap) else {
            return false;
        };
        view.class_of(object).is_some_and(|class| {
            view.superclass_chain(class)
                .into_iter()
                .any(|c| view.class_name(c).as_deref() == Some(name))
        })
    }

    /// The `messageText` of an exception object, if it has one.
    pub fn message_text(&self, exception: Oop) -> Option<String> {
        let view = ImageView::new(&self.heap).ok()?;
        let class = view.class_of(exception)?;
        let position = view
            .superclass_chain(class)
            .into_iter()
            .flat_map(|c| view.instance_variable_names(c))
            .position(|name| name == "messageText")?;
        view.text(view.slot(exception, position)?)
    }
}

// The `placement` build's own.
#[cfg(feature = "placement")]
use crate::placement::{Executor, open_image_with};
#[cfg(not(feature = "placement"))]
use mt_boot::open_image_with;
#[cfg(not(feature = "placement"))]
use mt_interp::Executor;

#[cfg(test)]
mod tests {
    use super::*;

    /// A worker that panics ends the program with the status of a panic, one that returns does not.
    #[test]
    fn a_worker_that_panics_ends_the_program() {
        let ended = std::cell::Cell::new(None);
        ending_with_a_panic(|status| ended.set(Some(status)), || {});
        assert_eq!(ended.get(), None);
        let end = |status| ended.set(Some(status));
        ending_with_a_panic(end, || panic!("a fault that this test makes"));
        assert_eq!(ended.get(), Some(101));
    }

    /// ADR-005's note on runtime layout 16: the kernel's sources of this checkout name the layout of
    /// this checkout's binary, so that no binary of another layout builds them without a word.
    #[test]
    fn the_kernels_sources_name_the_runtime_layout() {
        let corpus = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus");
        let package = kernel_root_package(&corpus).expect("corpus/ holds the kernel");
        assert_eq!(
            read_runtime_layout(&package).unwrap(),
            Some(RUNTIME_LAYOUT_VERSION),
            "corpus/Kernel-Objects/runtime-layout.st must have the number of \
             mt_core::layout::RUNTIME_LAYOUT_VERSION. Whoever changes the runtime layout writes the \
             new number there in the same commit (ADR-005's note on runtime layout 16); a merge of \
             two layouts gives both places the number of the merged one"
        );
        assert_eq!(check_kernel_layout(&corpus, None, None), Ok(()));
    }

    /// The refusal leads on: the folder, both numbers, where the right sources are, and that moving
    /// the folder away helps, where it does. No placeholder that a shell would read as a redirection.
    #[test]
    fn a_kernel_of_another_layout_is_refused_with_the_way_out() {
        // As the message shows it, with this system's separators.
        let old = std::path::absolute(std::env::temp_dir().join("old/corpus")).unwrap();
        let own = Path::new("/opt/many talk/corpus");
        let line = |corpus: Word| {
            let image = Word::Path(Path::new(DEFAULT_IMAGE));
            command_line("manytalk build", &[corpus, Word::Option("-o"), image])
        };
        // A path with a space, in the quotes of this system's shells.
        let own_word = if cfg!(windows) {
            "\"/opt/many talk/corpus\""
        } else {
            "'/opt/many talk/corpus'"
        };
        let alone = wrong_kernel_layout(&old, None, None, false, Some(&line));
        let named = wrong_kernel_layout(&old, Some(14), Some(own), false, Some(&line));
        let found = wrong_kernel_layout(&old, Some(14), Some(own), true, Some(&line));
        let project = wrong_kernel_layout(&old, Some(14), Some(own), false, None);
        assert!(project.contains(&format!("add `--kernel {own_word}`")));
        assert!(!project.contains("manytalk build"), "{project}");
        for part in [
            &*format!("the kernel's sources in {} belong to", old.display()),
            "name no runtime layout, so they are older than layout 16",
            &format!("this binary has runtime layout {RUNTIME_LAYOUT_VERSION}"),
            "take the corpus/ that came with this binary",
            "`manytalk build path/to/corpus -o build/kernel.mtimage`",
            "`--kernel path/to/corpus`",
        ] {
            assert!(alone.contains(part), "{part}: {alone}");
        }
        for part in [
            "are written for runtime layout 14",
            &*format!("`manytalk build {own_word} -o build/kernel.mtimage`"),
            &*format!("`--kernel {own_word}`"),
        ] {
            assert!(named.contains(part), "{part}: {named}");
            assert!(found.contains(part), "{part}: {found}");
        }
        let moved = format!("move {} away", old.display());
        assert!(found.contains(&moved), "{found}");
        for err in [&alone, &named] {
            assert!(!err.contains("move "), "{err}");
        }
        for err in [alone, named, found] {
            assert!(!err.contains(['<', '>']), "{err}");
        }
    }

    /// The command that rebuilds a refused image: where it lies, a project's by the project, and
    /// any other as the kernel's alone.
    #[test]
    fn a_refused_image_has_the_command_that_rebuilds_it() {
        let own = Path::new("/opt/many talk/corpus");
        assert_eq!(
            rebuild_line(Path::new("my images/a.mtimage"), Some(own)),
            if cfg!(windows) {
                "; for the kernel alone: `manytalk build \"/opt/many talk/corpus\" -o \"my images/a.mtimage\"`"
            } else {
                "; for the kernel alone: `manytalk build '/opt/many talk/corpus' -o 'my images/a.mtimage'`"
            }
        );
        assert_eq!(
            rebuild_line(Path::new(DEFAULT_IMAGE), None),
            "; for the kernel alone, with the path of the corpus/ that came with this binary for \
             path/to/corpus: `manytalk build path/to/corpus -o build/kernel.mtimage`"
        );
        let app = std::env::temp_dir().join(format!("manytalk-rebuild-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&app);
        std::fs::create_dir_all(app.join("src")).unwrap();
        std::fs::write(app.join("project.st"), "Project { #name : 'App' }").unwrap();
        assert_eq!(
            rebuild_line(&app.join("build/App.mtimage"), Some(own)),
            format!(
                "; here: {}",
                command_line(
                    "manytalk build",
                    &[Word::Option("--project"), Word::Path(&app)]
                )
            )
        );
        let other = rebuild_line(&app.join("build/other.mtimage"), Some(own));
        assert!(other.contains("for the kernel alone"), "{other}");
        let _ = std::fs::remove_dir_all(&app);
    }

    /// The kernel is found by its root package's `#name`, as the reader finds it, and not by the
    /// name of a folder.
    #[test]
    fn a_kernel_is_known_by_the_name_of_its_package() {
        let root = std::env::temp_dir().join(format!("manytalk-kernel-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let write = |path: &str, text: &str| {
            let path = root.join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        };
        write(
            "other/Kernel-Objects/package.st",
            "Package { #name : #App }",
        );
        assert_eq!(check_kernel_layout(&root.join("other"), None, None), Ok(()));
        let kernel = root.join("kernel");
        write(
            "kernel/Renamed/package.st",
            "Package { #name : #'Kernel-Objects' }",
        );
        let err = check_kernel_layout(&kernel, None, None).unwrap_err();
        assert!(err.contains("name no runtime layout"), "{err}");
        write(
            "kernel/Renamed/runtime-layout.st",
            &format!("RuntimeLayout {{ #version : {RUNTIME_LAYOUT_VERSION} }}"),
        );
        assert_eq!(check_kernel_layout(&kernel, None, None), Ok(()));
        let _ = std::fs::remove_dir_all(&root);
    }

    /// Slice WS-J1c (the re-review of ae6551b6): `MANYTALK_GC_STRESS` takes a whole number, and
    /// what is none — `10k`, `1e4`, a sign, nothing — is refused, so that the session reports it
    /// ignored instead of dropping it unseen.
    #[test]
    fn gc_stress_takes_a_whole_number_alone() {
        assert_eq!(parse_gc_stress("10000"), Ok(10_000));
        assert_eq!(parse_gc_stress("0"), Ok(0));
        assert_eq!(parse_gc_stress("1"), Ok(1));
        for text in ["10k", "1e4", "-1", "", " 10", "10000000000", "1000.0"] {
            let refused = parse_gc_stress(text).unwrap_err();
            assert!(
                refused.contains("is not a whole number"),
                "{text}: {refused}"
            );
        }
    }

    /// ADR-024's section "Windows' processor groups for the workers", item 5 (slice WS-N5): the
    /// three options of the default worker count on the administrator's Windows machine (two
    /// groups, each of 64 processors and 32 cores, 128 in all), and on a machine of one group (16
    /// processors).
    #[test]
    fn the_worker_default_options() {
        use mt_platform::{GroupSpread, ProcessorGroup, assign_groups};
        let group = |number| ProcessorGroup {
            group: number,
            mask: u64::MAX,
            processors: 64,
            cores: 32,
        };
        let groups = [group(0), group(1)];
        let shares = |option: WorkerDefault| {
            let n = option.workers(64, 128) as usize;
            let out = assign_groups(&groups, 0, n, option.spread());
            (
                n,
                (0..2)
                    .map(|g| out.iter().filter(|&&x| x == g).count())
                    .collect::<Vec<_>>(),
            )
        };
        // (a): 63, nothing spread at any count (D123); (b): 127, 64 and 63; (c): 63, 32 and 31.
        assert_eq!(shares(WorkerDefault::OneGroupPacked), (63, vec![0, 0]));
        assert_eq!(shares(WorkerDefault::AllGroupsSpread), (127, vec![64, 63]));
        assert_eq!(shares(WorkerDefault::OneGroupSpread), (63, vec![32, 31]));
        // `--workers 127` spreads under (b) and (c), never under (a); `--workers 40` under (c).
        let never = WorkerDefault::OneGroupPacked.spread();
        assert_eq!(never, GroupSpread::Never);
        assert!(assign_groups(&groups, 0, 127, never).is_empty());
        let past = WorkerDefault::AllGroupsSpread.spread();
        assert_eq!(past, GroupSpread::PastProcessors);
        assert!(!assign_groups(&groups, 0, 127, past).is_empty());
        assert!(assign_groups(&groups, 0, 40, past).is_empty());
        assert_eq!(
            WorkerDefault::OneGroupSpread.spread(),
            GroupSpread::PastCores
        );
        assert!(!assign_groups(&groups, 0, 40, GroupSpread::PastCores).is_empty());
        // One group: the processors less one under every option, never fewer than one.
        for option in [
            WorkerDefault::OneGroupPacked,
            WorkerDefault::AllGroupsSpread,
            WorkerDefault::OneGroupSpread,
        ] {
            assert_eq!(option.workers(16, 16), 15);
            assert_eq!(option.workers(1, 1), 1);
        }
    }

    /// The administrator's decision D123: the shipped rule spreads no worker count over two groups
    /// of 64 — Windows' own placement at every count, `--workers 65` and above included — and a
    /// shipped build has no call that would give a worker a group (`worker_group_spread` and the
    /// session's `on_spawn` are the measuring build's alone).
    #[test]
    fn the_shipped_default_never_spreads() {
        use mt_platform::{GroupSpread, ProcessorGroup, assign_groups};
        let rule = WORKER_DEFAULT.spread();
        assert_eq!(rule, GroupSpread::Never);
        let group = |number| ProcessorGroup {
            group: number,
            mask: u64::MAX,
            processors: 64,
            cores: 32,
        };
        let groups = [group(0), group(1)];
        for n in [2, 33, 63, 64, 65, 127, 4096] {
            assert!(assign_groups(&groups, 0, n, rule).is_empty());
        }
    }

    /// The administrator's decision as built: `default_workers` follows [`WORKER_DEFAULT`], (a) by
    /// D123 — on this machine the processors `available_parallelism` answers less one, under (b)
    /// every group's — and the measuring build's names parse.
    #[test]
    fn the_default_workers_follow_the_decision() {
        let one = std::thread::available_parallelism().map_or(2, |n| n.get());
        let processors = match WORKER_DEFAULT {
            WorkerDefault::AllGroupsSpread => mt_platform::active_processors().max(one),
            WorkerDefault::OneGroupPacked | WorkerDefault::OneGroupSpread => one,
        };
        assert_eq!(
            default_workers() as usize,
            processors.saturating_sub(1).max(1)
        );
        assert_eq!(
            mt_platform::GroupSpread::parse("cores"),
            Some(mt_platform::GroupSpread::PastCores)
        );
    }

    /// ADR-032 E.9 (the review's minor finding 9; "to be verified by WS-R1P.3"): a default ceiling
    /// the system refuses is halved until it is granted, down to 2 GiB, the lowering answered once
    /// with the bytes first refused and the ceiling granted; a refusal at 2 GiB, or any other
    /// error, is answered as it is.
    #[test]
    fn a_refused_default_ceiling_is_halved_down_to_two_gib() {
        let least = (LEAST_DEFAULT_CEILING_BYTES / 8) as usize;
        let refuse_above = |grant: usize| {
            move |ceiling: usize| {
                if ceiling > grant {
                    Err(InspectError::Image(
                        mt_heap::ImageError::ReservationRefused {
                            bytes: ceiling as u64 * 16,
                        },
                    ))
                } else {
                    Ok(ceiling)
                }
            }
        };
        let first = (32usize << 30) / 8;
        let mut asked = Vec::new();
        let (opened, lowered) = halving(first, least, |c| {
            asked.push(c);
            refuse_above(first / 5)(c)
        });
        assert_eq!(asked, [first, first / 2, first / 4, first / 8]);
        assert_eq!(opened.unwrap(), first / 8);
        assert_eq!(lowered, Some((first as u64 * 16, first / 8)));
        // Granted at once: nothing said.
        let (opened, lowered) = halving(first, least, refuse_above(first));
        assert_eq!((opened.unwrap(), lowered), (first, None));
        // Refused down to 2 GiB: the refusal at 2 GiB is the answer.
        let (opened, lowered) = halving(first, least, refuse_above(least / 2));
        assert!(matches!(
            opened,
            Err(InspectError::Image(mt_heap::ImageError::ReservationRefused { bytes }))
                if bytes == least as u64 * 16
        ));
        assert_eq!(lowered, None);
        // Never below 2 GiB, a first ceiling under it tried as it is.
        let (opened, _) = halving(least / 4, least, refuse_above(least / 8));
        assert!(opened.is_err());
    }

    #[test]
    fn runtime_options_default_to_seed_one_and_one_seed() {
        let options = RuntimeOptions::default();
        assert_eq!(options.seed, 1);
        assert_eq!(options.seed_range(), 1..=1);
        assert_eq!(options.timeout, None);
        assert_eq!(options.band_weights, [1, 4, 16]);
        assert_eq!(options.capacities.children, 65_536);
        assert_eq!(
            options.clock,
            Clock::Virtual,
            "the virtual clock is the default: `manytalk test` keeps it"
        );
        let soak = RuntimeOptions {
            seeds: Some((3, 7)),
            ..RuntimeOptions::default()
        };
        assert_eq!(soak.seed_range(), 3..=7);
        assert_eq!(Outcome::from(Run::Looped), Outcome::Looped);
        assert_eq!(
            Outcome::from(Run::Deadlock("d".into())),
            Outcome::Deadlock("d".into())
        );
        assert_eq!(
            Outcome::from(Run::Missing),
            Outcome::Step(Step::Error(VmError::NotRunnable))
        );
        assert!(primitive_effects().contains_key("childCreate"));
    }

    #[test]
    fn a_soaks_budget_is_its_factor_times_the_per_test_limit() {
        // ADR-022 J row 8: 20 times the per-test limit by default, in a soak only, and none
        // without a limit (the reference executor without --timeout) or with --test-budget 0.
        let parallel = ExecutorMode::Parallel { workers: 4 };
        let soak = RuntimeOptions {
            seeds: Some((1, 1000)),
            executor: parallel,
            ..RuntimeOptions::default()
        };
        assert_eq!(RuntimeOptions::default().test_budget, DEFAULT_TEST_BUDGET);
        assert_eq!(soak.test_budget_limit(), Some(Duration::from_secs(200)));
        let timed = RuntimeOptions {
            timeout: Some(Duration::from_millis(500)),
            test_budget: 3,
            ..soak.clone()
        };
        assert_eq!(timed.test_budget_limit(), Some(Duration::from_millis(1500)));
        let reference = RuntimeOptions {
            seeds: Some((1, 300)),
            ..RuntimeOptions::default()
        };
        assert_eq!(reference.test_budget_limit(), None);
        let reference_timed = RuntimeOptions {
            timeout: Some(Duration::from_secs(2)),
            ..reference
        };
        assert_eq!(
            reference_timed.test_budget_limit(),
            Some(Duration::from_secs(40))
        );
        let none = RuntimeOptions {
            test_budget: 0,
            ..soak.clone()
        };
        assert_eq!(none.test_budget_limit(), None);
        let single = RuntimeOptions {
            seeds: None,
            ..soak
        };
        assert_eq!(single.test_budget_limit(), None);
    }
}
