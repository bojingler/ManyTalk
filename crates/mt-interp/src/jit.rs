//! The JIT's runtime half (ADR-036 B.1, B.10; slices WS-J1a, WS-J1b): `run_jit`, which `run_for`
//! chooses for a `Plain` quantum while the session's JIT is on ([`crate::World::jit`]), and the
//! safe implementation of [`mt_jit::Runtime`] over the interpreter, the heap and the process.
//!
//! **The way back** (B.1). At each turn `run_jit` looks at the top frame — its code field
//! (`Frame::jit_index` under the region's flush count), else the code table by the method's
//! identity hash, the method compiled at its first activation (A.4) — and that code's entry
//! point for the frame's `pc`, and enters there; else it executes one interpreter step and looks
//! again. Every exit leaves an interpreter frame at a `pc`, so the interpreter takes over at any
//! exit. The budget is spent alike: compiled code charges what it executes, each interpreter step
//! one (B.3).
//!
//! **Sends** (slice WS-J1b). Compiled code sends through its inline caches and, on a miss, through
//! [`mt_jit::Runtime::send`], which is the interpreter's own send (`Interpreter::send_for_jit`:
//! `send_at`'s prelude, lookup and activation), so that a cache's resolution never bypasses what
//! the interpreter's send does before its lookup (ADR-036's note "For slice J1b"): the cache
//! records only a resolution the prelude answered cacheable, to a compiled method without a
//! primitive or a marker.
//!
//! **The code table's methods** (B.2; slice WS-J1b) are the world's weak array
//! (`World::jit_methods`), grown here by doubling, read by compiled code at its inline caches'
//! hits; **the flush** (A.4) runs here, at a turn's start, in a world stop, when the region asks
//! for it. The reference executor never compiles (B.8): a worker of it runs interpreted whatever
//! the session's setting says. Neither does a session under either Level 0 form (D.4 (b), slice
//! WS-J4): `run_for` tests `World::level0` first — and its attempts' arm (`run_in_attempt`) tests
//! it too, since `Process.txn` is tested before it —, and `run_jit` is the only way into compiled
//! code.
//!
//! **The modes** (ADR-036 D.2, D.3; slice WS-J3b1). `run_jit::<M>` runs one mode, `Plain` or
//! `InAttempt` ([`crate::transactions::Mode::JIT`]): its turns enter that mode's code alone — the
//! code table's entry of the method in the mode, the frame's code field carrying the mode's bit
//! ([`mt_jit::MODE_BIT`]) —, its interpreter steps are `step::<M>`, its helper's sends
//! `send_for_jit::<M>`. Each turn first asks whether the process is still in the run's mode
//! (`Process.txn`, and the attempt's record); where not — a step that began or ended an attempt
//! without a mode switch, as a family member's hand-in does —, the run ends with
//! `Step::ModeSwitch` and `run_for` dispatches again. Without a JIT (the reference executor, a
//! run nested while the worker's JIT is taken out) the mode's own interpreter runs: `InAttempt`
//! code is never run as `Plain`'s.

use std::marker::PhantomData;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use mt_bytecode::layout::{block, method};
use mt_core::Oop;
use mt_core::layout::{class_object, special_objects};
use mt_heap::Heap;
use mt_jit::{
    AttemptView, CodeMode, EntryPoint, IcFill, Jit, Lookup, MethodInfo, Mirror, Runtime, SendKind,
    SendOutcome, Stats, View,
};
use mt_process::{FrameKind, Process, ProcessState};

use crate::runtime::{rt_bytes, rt_int, rt_slot, special};
use crate::transactions::Mode;
use crate::{Interpreter, Step, VmError};

/// The parallel executor's quantum under the JIT, in multiples of the scheduler's (ADR-036 B.3 as
/// amended by slices WS-J6 and WS-J6b; ADR-018 G.4; ADR-011 A.2): `Executor::run_quanta` gives a
/// process a quantum of [`mt_sched::Scheduler::next_quantum`] times this many steps while the
/// session's JIT is on ([`crate::World::jit`]: a region exists), outside Level 0, under the
/// parallel executor (`Executor::quantum_scale`). Outside a transaction's attempt it is one
/// `run_for`; inside one (slice WS-J6b) it is this many sub-quanta of the scheduler's steps, each
/// a `run_for` whose entry polls a family member's doom and turn — ADR-020 E.3's note, at most
/// 1 024 steps apart —, a sub-quantum that spent its budget going on to the next without the
/// scheduler: only the scaled quantum's end, or a `processYield` before its budget's end, asks
/// it. The reference executor's quanta, a session with the JIT off and Level 0's keep the
/// scheduler's. The run-on bound counts the scheduler's quanta (`RUN_ON_QUANTA`, a scaled quantum
/// counting as 8, a sub-quantum as 1), so it is unchanged in steps.
///
/// **The rule**: a power of two below the speed ratio of compiled code to the interpreter on the
/// loops the §34.4 checks size their bodies with, on both platforms — about 10 on arm64 (the
/// release machine: L 947–962 against 96 for a 10 µs body, WS-J5b, WS-P14) and about 18 on x86-64
/// (L 1 330–1 415 against 74–78, WS-JH) —, so that a compiled quantum of such code lasts about as
/// long in time as an interpreted one (8 192 compiled steps about 5.9 µs there, 1 024 interpreted
/// 7.3 µs), as the quantum and ADR-018 G.4's one inline quantum of a claimed invocation meant it.
/// Compiled code charges each instruction it executes as the interpreter counts it (B.3), about
/// ten times as many a µs, so at the scheduler's 1 024 a 10 µs body spanned 14 quanta where the
/// interpreter's spans 2, and each quantum's end in a parallel collection was a round trip through
/// the scheduler — the slot's and the deque's locks, a wake, a steal —, whose cost grows with the
/// workers (G.5's 7.20× against 10.19× with the JIT off at 0.8.0; ADR-036's notes of slice WS-J6).
/// Inside an attempt compiled code gains 2 to 3 times only (D.3), below the rule's premise, but a
/// quantum's end there cost what it costs outside — where another member is runnable a requeue,
/// a pick and the attempt detached and attached again (ADR-019 B.8) —, so since slice WS-J6b the
/// scaled quantum runs there too, as sub-quanta, whose ends cost a `run_for`'s entry alone and
/// keep the poll's bound (ADR-036's notes of slice WS-J6b).
///
/// **Not the same time**: the claim holds for code the JIT speeds up about 8 times or more. Under
/// `--jit on` a process that runs interpreted — a method not yet compiled or refused, the bottom
/// return —, compiled code bound by its entries and its helpers' sends, or compiled `InAttempt`
/// code (2.5 to 4 times an interpreted quantum) gets a quantum up to 8 times longer in time: for
/// interpreted `Plain` code at worst about 58–75 µs, against 7.3 µs before. An interpreted step
/// inside an attempt costs more (barriers, undo logging: `Plain`'s loop 2.5 % more since slice
/// WS-J3a, 28 to 29 % before it, ADR-036 D.3), so interpreted code there gets a longer quantum
/// still, by that factor. §27.2 promises eventual service only; a family member's doom and turn
/// are still polled every 1 024 steps. The steps a process counts are
/// unchanged, and so is every budget below `run_quanta`: `run_for`'s, `run_jit`'s and a step
/// limit's are steps. The time to a safepoint and ADR-031's pauses are unchanged too: attention,
/// cancellation and yields are polled at every send and backward jump whatever the budget, and
/// `run_quanta` parks mid-quantum.
pub const JIT_QUANTUM_SCALE: u32 = 8;

/// Whether every quantum merges its worker's counts into [`TOTALS`] ([`collect_stats`]).
static COLLECT: AtomicBool = AtomicBool::new(false);
/// The counts merged since [`collect_stats`] turned collecting on.
static TOTALS: Mutex<Option<Stats>> = Mutex::new(None);

/// Has every JIT quantum merge its worker's counts (compiled code, exits by cause, the helpers'
/// sends) into the process-wide totals [`take_totals`] answers, from now on; off by default (a
/// test's, or `MANYTALK_JIT_STATS`' report).
pub fn collect_stats(on: bool) {
    COLLECT.store(on, Ordering::Relaxed);
}

/// The counts merged so far, left in place, while collecting is on ([`collect_stats`],
/// `MANYTALK_JIT_STATS`), else `None` (slice WS-E11): `RuntimeDiagnostics jit`'s exits by cause,
/// read where they are already merged — once a quantum, never by a count of its own on the exit
/// path. The quanta under way have not merged theirs yet.
pub fn peek_totals() -> Option<Stats> {
    if !COLLECT.load(Ordering::Relaxed) {
        return None;
    }
    Some(
        TOTALS
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
            .unwrap_or_default(),
    )
}

/// The counts merged since collecting was turned on, and empties them.
pub fn take_totals() -> Stats {
    TOTALS
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .take()
        .unwrap_or_default()
}

/// `MANYTALK_JIT_CENSUS` (slice WS-K80, measuring only): the file a census line is appended to at
/// each decision of the full code region and before each flush, or `None`; read once a process.
pub fn census_path() -> Option<&'static str> {
    static PATH: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
    PATH.get_or_init(|| {
        std::env::var_os("MANYTALK_JIT_CENSUS").map(|v| v.to_string_lossy().into_owned())
    })
    .as_deref()
}

/// Appends one census line — `jit-census: event=… size=… used=… entries=… live_entries=…
/// live_bytes=… dead_bytes=… steps=… grows=… flushes=…` — to [`census_path`]'s file (`1` or
/// `stderr`: standard error). The event is the full region's decision (`flush` — its code mostly
/// dead, or its payback's flush asked for meanwhile —, `grow`, `wait`; `mt_jit::Region::decide`)
/// or `payback`, a flush the payback rule or the exit stress asked for;
/// the census's fields are the code's before the decision, `grows` counts a growth it made and
/// `flushes` not yet its flush.
fn census_line(event: &str, region: &mt_jit::Region, c: &mt_jit::Census) {
    use std::io::Write as _;
    let Some(target) = census_path() else {
        return;
    };
    let text = format!(
        "jit-census: event={event} size={} used={} entries={} live_entries={} live_bytes={} \
         dead_bytes={} steps={} grows={} flushes={}\n",
        c.size,
        c.used,
        c.entries,
        c.live_entries,
        c.live_bytes,
        c.dead_bytes,
        region.steps(),
        region.grows(),
        region.flushes()
    );
    if target == "1" || target == "stderr" {
        eprint!("{text}");
    } else if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(target)
    {
        let _ = file.write_all(text.as_bytes());
    }
}

/// `MANYTALK_JIT_STATS` (ADR-036 E.5's "read beside"; slice WS-J1b): when the variable names a
/// file (or `1` or `stderr`), the JIT's counts are collected from now on ([`collect_stats`]) and
/// [`report_from_env`] writes them as the command returns. Answers whether it is set.
pub fn stats_from_env() -> bool {
    let set = std::env::var_os("MANYTALK_JIT_STATS").is_some();
    if set {
        collect_stats(true);
    }
    set
}

/// The JIT's counts as one line — `jit-stats: <label>: compiled=… exit_…=… gc_stress=…`
/// (`Stats::line`, since slice WS-Y2 the quanta of `Plain`'s on twin, `low_latency_quanta`, then
/// the collections GC stress forced, [`mt_heap::gc_stress_collections`]) —
/// appended to the file `MANYTALK_JIT_STATS` names, or written on standard error for `1` or
/// `stderr`; nothing when it is unset.
pub fn report_from_env(label: &str) {
    use std::io::Write as _;
    let Some(target) = std::env::var_os("MANYTALK_JIT_STATS") else {
        return;
    };
    // Since slice WS-J1c with the collections GC stress forced (`gc_stress`), so that a run that
    // claims `MANYTALK_GC_STRESS` shows it took effect.
    // Since slice WS-Y2 with the quanta `Plain`'s on twin ran (`low_latency_quanta`; ADR-037
    // F.3), so that a run that claims `--low-latency` shows it took effect; `gc_stress` stays
    // the line's last count, as its readers take it.
    let text = format!(
        "jit-stats: {label}: {} low_latency_quanta={} gc_stress={}\n",
        take_totals().line(),
        crate::low_latency_quanta(),
        mt_heap::gc_stress_collections()
    );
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
        eprintln!("jit-stats: cannot append to {target}");
    }
}

/// The frame code field's index for a method the table holds no entry for now (the table full or
/// flushing) or — since slice WS-K80 — no code for (refused, or left uncompiled while the region
/// is full): the look finds the frame stamped and goes on interpreted at once, until the flush
/// count moves and the stamp goes stale with every other — or the region grows: the stamp is
/// [`mt_jit::ENTRY_LIMIT`] and above, the low 16 bits the region's growth count the worker
/// followed ([`no_entry`]), which no table index reaches. Compiled code never enters such a frame:
/// its continuation's ordinal is 0 and its index past every worker's continuations.
const NO_ENTRY: u32 = mt_jit::ENTRY_LIMIT;

/// The "no entry" stamp under the region's growth count `grows` ([`NO_ENTRY`]).
fn no_entry(grows: u32) -> u32 {
    NO_ENTRY | (grows & 0xFFFF)
}

/// The entries the code table's first weak array holds (two slots each).
const FIRST_ENTRIES: usize = 256;

impl Interpreter {
    /// A quantum of mode `M` (`Plain` or `InAttempt`) through compiled code where it can (B.1):
    /// at each turn the top frame's code in `M` and its entry point at the frame's `pc`, entered;
    /// else one interpreter step of `M`. Without a JIT, `M`'s interpreter (the review's finding 1
    /// of slice WS-J3b1: never `Plain`'s for an attempt).
    pub(crate) fn run_jit<M: Mode>(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        left: &mut u32,
    ) -> Step {
        let Some(mut jit) = self.jit.take().or_else(|| self.make_jit(heap)) else {
            return self.run_mode::<M>(heap, process, left);
        };
        // B.6: a quantum's start synchronises with the code published since.
        jit.quantum();
        let budget = *left;
        let step = self.run_compiled::<M>(&mut jit, heap, process, left);
        // The payback rule's clock (ADR-036 A.4 as amended by slice WS-K80): the steps the
        // quantum's budget spent, compiled and interpreted, counted once a quantum — the
        // interpreter's step loop counts nothing more —, the region's count added to every 64K.
        jit.count_steps(u64::from(budget.saturating_sub(*left)));
        if COLLECT.load(Ordering::Relaxed) {
            let stats = jit.take_stats();
            TOTALS
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .get_or_insert_with(Stats::default)
                .add(&stats);
        }
        self.jit = Some(jit);
        step
    }

    /// This worker's JIT over the session's region, made once: `None`, and the worker runs
    /// interpreted, under the reference executor (B.8), without a region, or for a run nested in
    /// a helper call while the worker's JIT is taken out. Since slice WS-Y2 it gives the region
    /// the heap's switch `--low-latency` before this worker compiles anything (ADR-037 F.3:
    /// `Plain` code with C.3's predicate; `mt_jit::Region::set_low_latency`) — every worker of a
    /// session the same value, its heap's.
    fn make_jit(&mut self, heap: &Heap) -> Option<Box<Jit>> {
        if self.jit_made {
            return None;
        }
        self.jit_made = true;
        let region = match self.sched.mode() {
            mt_sched::Mode::Reference { .. } => None,
            _ => self.world.jit_region().map(Arc::clone),
        }?;
        region.set_low_latency(heap.low_latency());
        Some(Box::new(Jit::new(region)))
    }

    fn run_compiled<M: Mode>(
        &mut self,
        jit: &mut Jit,
        heap: &mut Heap,
        process: &mut Process,
        left: &mut u32,
    ) -> Step {
        let mut resume = false;
        loop {
            if *left == 0 {
                self.budget_spent = true;
                return Step::Yield;
            }
            // ADR-036 D.2 (slice WS-J3b1): the run is one mode. A step that began or ended an
            // attempt answering `Continue` — a family member's hand-in clears `Process.txn` so
            // (ADR-020 B.3) — ends it, and `run_for` dispatches again; so does an attempt's mode
            // without its record (a test's `Process.txn` set by hand), which runs interpreted.
            if M::IN_ATTEMPT != process.txn.is_some()
                || (M::IN_ATTEMPT && process.attempt.is_none())
            {
                return Step::ModeSwitch;
            }
            // A.4: the region asks for its flush, made here, outside compiled code — or, since slice
            // WS-K80, for its decision when full (`mt_jit::Region::decide`): one load.
            if jit.region().stop_wanted() {
                self.jit_flush(jit, heap, process);
                resume = false;
            }
            let at = if process.state == ProcessState::Runnable {
                self.jit_entry::<M>(jit, heap, process, resume)
            } else {
                None
            };
            resume = false;
            if let Some(at) = at {
                let mut rt = Rt::<M> {
                    interp: &mut *self,
                    heap: &mut *heap,
                    result: None,
                    mode: PhantomData,
                };
                if let Some((cause, consumed)) = jit.run(process, &mut rt, at, i64::from(*left)) {
                    let result = rt.result.take();
                    *left = u32::try_from((i64::from(*left) - consumed).max(0)).unwrap_or(0);
                    match cause {
                        mt_jit::EXIT_BUDGET => {
                            self.budget_spent = true;
                            return Step::Yield;
                        }
                        mt_jit::EXIT_RESULT => {
                            return result.unwrap_or(Step::Error(VmError::Layout(
                                "a JIT helper ended the run without its step",
                            )));
                        }
                        mt_jit::EXIT_STRESS => {
                            resume = true;
                            continue;
                        }
                        // The frames as a helper left them, or a flush: looked at again — unless
                        // the helper's send ended the run (the review of 038eee19: a flush while
                        // the helper waited at a GC point lost `atomic:`'s mode switch, a park,
                        // an error).
                        mt_jit::EXIT_REENTER | mt_jit::EXIT_FLUSHED => {
                            if let Some(step) = result {
                                return step;
                            }
                            continue;
                        }
                        mt_jit::EXIT_FATAL => panic!(
                            "compiled code's locate met a reference outside the heap (ADR-036 B.7)"
                        ),
                        c if mt_jit::exit_steps(c) => {}
                        c => panic!("compiled code exited with the unknown cause {c}"),
                    }
                    if *left == 0 {
                        self.budget_spent = true;
                        return Step::Yield;
                    }
                }
            }
            jit.stats_mut().interpreted += 1;
            *left -= 1;
            match crate::exec::step::<M>(self, heap, process) {
                Step::Continue => debug_assert!(
                    Self::keeps_no_registration(process),
                    "process {} goes on registered as a waiter (ADR-020 I.5)",
                    process.pid
                ),
                other => return other,
            }
        }
    }

    /// The region's flush (A.4) — and since slice WS-K80 its decision when full, which may ask
    /// for the flush or grow it —: in a world stop — every other worker parked outside compiled
    /// code, or inside a helper call that leaves compiled code on its return —, the decision taken
    /// with the census of the region's code, then, where the flush is asked for, the table's weak
    /// array emptied, the region flushed (`mt_jit::Region::flush`), the flush count advanced.
    /// Another worker may have flushed or decided while this one waited to lead: then nothing is
    /// left to do.
    fn jit_flush(&mut self, jit: &mut Jit, heap: &mut Heap, process: &mut Process) {
        let stop = self.stop_world(heap, process);
        let nil = self.nil;
        let methods = Oop::from_raw(self.world.jit_methods.load(Ordering::Acquire));
        // Slice WS-K80: the census of the region's code by whether its method lives — the weak
        // array's method slot (two slots an entry) not cleared —, the world stopped so that the
        // weak array holds still; the full region's decision weighs it (`mt_jit::Region::decide`:
        // mostly dead, the flush at once; the misses showing a working set that does not fit, its
        // growth; else the payback), and `MANYTALK_JIT_CENSUS` writes it.
        let live = |i: u32| {
            let slot = 2 * i as usize;
            !methods.is_null() && slot < stop.len(methods) && stop.slot(methods, slot) != nil
        };
        let mut written = false;
        if jit.region().take_decision_wanted() {
            let census = jit.region().census(live);
            let decision = jit.region().decide(&census);
            census_line(decision.name(), jit.region(), &census);
            written = true;
        }
        if jit.region().flush_wanted() {
            if census_path().is_some() && !written {
                census_line("payback", jit.region(), &jit.region().census(live));
            }
            if !methods.is_null() {
                for i in 0..stop.len(methods) {
                    stop.set_slot(methods, i, nil);
                }
            }
            jit.flush();
        }
        drop(stop);
        jit.sync();
    }

    /// The entry point of the top frame's code in mode `M` at its `pc` (B.1's turn): the frame's
    /// code field while it carries the region's flush count with `M`'s bit
    /// ([`mt_jit::CodeMode::bit`]; slice WS-J3b1), else the code table by the method's identity
    /// hash in `M`, the answer written into the frame (its continuation cleared: it belongs to
    /// the code the field named before); the method compiled at its first activation in `M`, or
    /// its record mirrored where another worker compiled it. A frame stamped in the other mode
    /// reads as stale and is looked up again. `None` for a native frame, a method that cannot be
    /// compiled, a `pc` that is no entry point.
    pub(crate) fn jit_entry<M: Mode>(
        &mut self,
        jit: &mut Jit,
        heap: &mut Heap,
        process: &mut Process,
        resume: bool,
    ) -> Option<EntryPoint> {
        let mode = M::JIT?;
        // The seeded failure (debug builds): `InAttempt`'s look made in `Plain`'s table.
        #[cfg(debug_assertions)]
        let mode = if M::IN_ATTEMPT && self.jit_seed_plain_in_attempt {
            CodeMode::Plain
        } else {
            mode
        };
        jit.sync();
        let fi = process.frames.len().checked_sub(1)?;
        let f = process.frames[fi];
        if !matches!(f.kind, FrameKind::Method | FrameKind::Block) {
            return None;
        }
        let stale = |idx: u32| idx >= NO_ENTRY && idx != no_entry(jit.grows());
        let idx = if let Some(idx) = jit.current(&f, mode).filter(|&idx| !stale(idx)) {
            idx
        } else {
            let idx = self
                .jit_entry_for(jit, heap, process, fi, mode)
                .unwrap_or(no_entry(jit.grows()));
            let frame = &mut process.frames[fi];
            frame.jit_index = idx;
            frame.jit_flush = jit.stamp(mode);
            frame.jit_cont = 0;
            frame.jit_cont_pc = u32::MAX;
            idx
        };
        if idx >= NO_ENTRY {
            return None;
        }
        let compiled = match jit.mirror(idx) {
            Mirror::Compiled => true,
            Mirror::Refused => false,
            Mirror::Uncompiled => {
                let code = process.frames[fi].code;
                self.jit_compile(jit, heap, idx, code)
            }
        };
        if !compiled {
            // Slice WS-K80: a method refused, or left uncompiled while the region is full, runs
            // interpreted for the rest of the activation — the frame stamped "no entry", so that
            // its turns look nothing up —, until the flush count moves (the stamp goes stale with
            // every other) or the region grows (the stamp carries the growth count): the next
            // turn then looks the method up afresh.
            process.frames[fi].jit_index = no_entry(jit.grows());
            return None;
        }
        jit.entry(idx, process.frames[fi].pc, resume)
    }

    /// The code-table entry of frame `fi`'s method or block in `mode`, added when absent with the
    /// method and its bytecodes recorded in the world's weak array at the entry's index (B.2) —
    /// the method's entry of each mode records it at its own index —, the array grown first where
    /// it has no room (an allocation: a GC point, after which the frame's method is read again);
    /// `None` while the table is full or flushing.
    fn jit_entry_for(
        &mut self,
        jit: &mut Jit,
        heap: &mut Heap,
        process: &mut Process,
        fi: usize,
        mode: CodeMode,
    ) -> Option<u32> {
        loop {
            let code = process.frames[fi].code;
            if !code.is_reference() {
                return None;
            }
            let hash = heap.ident_hash(code);
            let bytecodes = rt_slot(heap, code, method::BYTECODES).ok()?;
            let (lookup, seen) = {
                let world = &self.world;
                let array = Oop::from_raw(world.jit_methods.load(Ordering::Acquire));
                let len = if array.is_null() { 0 } else { heap.len(array) };
                let shared: &Heap = heap;
                let lookup = jit.find_or_add(
                    hash,
                    mode,
                    |i| {
                        let k = 2 * i as usize;
                        k + 1 < len && shared.slot(array, k) == code
                    },
                    // Under the table's lock: the array is still the world's (none replaced it
                    // since it was read), with room.
                    |i| {
                        let k = 2 * i as usize;
                        if k + 1 >= len || world.jit_methods.load(Ordering::Acquire) != array.raw()
                        {
                            return false;
                        }
                        // Runtime bookkeeping (ADR-019 C.11): the session's table, outside every
                        // attempt's chunks; its slots written with the heap's own stores.
                        shared.set_slot(array, k, code);
                        shared.set_slot(array, k + 1, bytecodes);
                        true
                    },
                );
                (lookup, len)
            };
            match lookup {
                Lookup::Found(idx) => return Some(idx),
                Lookup::Full => return None,
                Lookup::NoRoom => {
                    if !self.jit_grow(jit, heap, process, seen) {
                        return None;
                    }
                }
            }
        }
    }

    /// Grows the world's weak array of the code table's methods to twice its slots (at least
    /// [`FIRST_ENTRIES`] entries), its entries copied, `nil` above: an allocation outside every
    /// attempt's chunks, a GC point, under no lock (a collection traces the array), then the copy
    /// and the replacement under the code table's lock. Keeps the current array where another
    /// worker grew it meanwhile. `false` when the allocation failed.
    ///
    /// `seen` is the length of the array in which the caller found no room. Where the world's is
    /// longer by now, another worker has replaced it, and the caller looks again. For whoever waits
    /// for the lock while an array is copied has read the old one: if each of them doubled the new
    /// one, their copies would hold up others in turn, and the array would grow for as long as
    /// several workers bring new methods, whatever room it has.
    fn jit_grow(&mut self, jit: &Jit, heap: &mut Heap, process: &mut Process, seen: usize) -> bool {
        let wanted = {
            let methods = Oop::from_raw(self.world.jit_methods.load(Ordering::Acquire));
            let len = if methods.is_null() {
                0
            } else {
                heap.len(methods)
            };
            if len > seen {
                return true;
            }
            (len * 2).max(2 * FIRST_ENTRIES)
        };
        let array = mt_core::layout::well_known_classes::ARRAY;
        let table = self.require_class(array).and_then(|array| {
            self.alloc(
                heap,
                process,
                mt_heap::AllocRequest::new(array, mt_core::Format::Weak, wanted)
                    .with_tag(mt_core::Tag::RUNTIME)
                    .outside_attempt(),
            )
        });
        let Ok(table) = table else {
            return false;
        };
        let nil = self.nil;
        let world = &self.world;
        let heap: &Heap = heap;
        jit.with_table(|| {
            let current = Oop::from_raw(world.jit_methods.load(Ordering::Acquire));
            let len = if current.is_null() {
                0
            } else {
                heap.len(current)
            };
            if heap.len(table) > len {
                for i in 0..heap.len(table) {
                    let value = if i < len { heap.slot(current, i) } else { nil };
                    heap.set_slot(table, i, value);
                }
                world.jit_methods.store(table.raw(), Ordering::Release);
            }
        });
        true
    }

    /// Compiles entry `idx`, `code`: its bytecodes, temporaries, arguments and literals as the
    /// interpreter's activation reads them; refused for good where they cannot be read. Whether
    /// this worker now holds its code.
    fn jit_compile(&mut self, jit: &mut Jit, heap: &Heap, idx: u32, code: Oop) -> bool {
        let bytecodes = rt_slot(heap, code, method::BYTECODES);
        let bytes = bytecodes.and_then(|b| rt_bytes(heap, b));
        // `activate_method`'s and `activate_block`'s reading of the counts (the slots are the
        // same in both layouts).
        const _: () =
            assert!(method::NUM_TEMPS == block::NUM_TEMPS && method::NUM_ARGS == block::NUM_ARGS);
        let temps = rt_int(heap, code, method::NUM_TEMPS).map(|t| t as u16);
        let args = rt_int(heap, code, method::NUM_ARGS).map(|a| a as u16);
        match (bytes, temps, args) {
            (Ok(bytes), Ok(num_temps), Ok(num_args)) => {
                let info = MethodInfo {
                    bytecodes: bytes,
                    num_temps,
                    num_args,
                    literals: heap.len(code).saturating_sub(method::LITERALS_START),
                };
                jit.compile(idx, &info).is_ok()
            }
            _ => {
                jit.refuse(idx);
                false
            }
        }
    }
}

/// The receiver's key in the inline caches (B.6): a reference's class index (H0's field, as
/// compiled code reads it), an immediate's tag with [`mt_jit::IMMEDIATE_KEY`]; `None` for the
/// null word and a deferred reference.
fn receiver_key(heap: &Heap, receiver: Oop) -> Option<u32> {
    if receiver.is_reference() {
        (!receiver.is_null()).then(|| heap.class_index(receiver).get())
    } else {
        mt_jit::immediate_key(receiver)
    }
}

/// The runtime's half for one entry into compiled code of mode `M`: the interpreter and the heap,
/// and the step a helper ended the run with.
struct Rt<'a, M> {
    interp: &'a mut Interpreter,
    heap: &'a mut Heap,
    result: Option<Step>,
    mode: PhantomData<M>,
}

impl<M: Mode> Rt<'_, M> {
    /// The selector and the lookup class of the top frame's send `kind` (`exec`'s reading of the
    /// instructions).
    fn selector(
        &self,
        process: &Process,
        kind: SendKind,
        arity: usize,
    ) -> Result<(Oop, Option<Oop>), VmError> {
        let heap = &*self.heap;
        let fi = process.top_index().ok_or(VmError::NotRunnable)?;
        let frame = process.frames[fi];
        match kind {
            SendKind::Literal(n) => Ok((
                rt_slot(heap, frame.code, method::LITERALS_START + n as usize)?,
                None,
            )),
            SendKind::Super(n) => {
                let selector = rt_slot(heap, frame.code, method::LITERALS_START + n as usize)?;
                let home_method = match frame.kind {
                    FrameKind::Block => rt_slot(heap, frame.code, block::HOME_METHOD)?,
                    _ => frame.code,
                };
                let class = rt_slot(heap, home_method, method::CLASS)?;
                let superclass = rt_slot(heap, class, class_object::SUPERCLASS)?;
                let lookup_class = if superclass.is_null() || superclass == self.interp.nil {
                    self.interp.rootless_super(heap, process, selector, arity)?
                } else {
                    Some(superclass)
                };
                Ok((selector, lookup_class))
            }
            SendKind::Special(s) => {
                let selectors = special(heap, self.interp, special_objects::SPECIAL_SELECTORS)?;
                Ok((rt_slot(heap, selectors, usize::from(s))?, None))
            }
        }
    }
}

impl<M: Mode> Runtime for Rt<'_, M> {
    fn view(&mut self) -> Option<View<'_>> {
        let methods = Oop::from_raw(self.interp.world.jit_methods.load(Ordering::Acquire));
        let methods = if methods.is_null() {
            &[][..]
        } else {
            self.heap.jit_body(methods).unwrap_or(&[])
        };
        Some(View {
            heap: self.heap.jit_view()?,
            nil: self.interp.nil,
            true_object: self.interp.true_object,
            false_object: self.interp.false_object,
            methods,
            code_epoch: &self.interp.world.code_epoch,
        })
    }

    fn create_block(&mut self, process: &mut Process, literal: u32) -> bool {
        // The interpreter's `createBlock` (`exec`): `create_block`, then the closure pushed; an
        // error ends the run as the interpreter's step answers it.
        let Some(fi) = process.top_index() else {
            self.result = Some(Step::Error(VmError::NotRunnable));
            return false;
        };
        // ADR-037 F.3 (slice WS-Y2): in the mode's form, as the interpreter's `PushClosure`.
        match self
            .interp
            .create_block_in::<M::Store>(self.heap, process, fi, literal as usize)
        {
            Ok(closure) => {
                process.stack.push(closure);
                true
            }
            Err(e) => {
                self.result = Some(Step::Error(e));
                false
            }
        }
    }

    fn send(&mut self, process: &mut Process, kind: SendKind, arity: u32) -> SendOutcome {
        // `exec`'s `send`, `superSend` and `sendSpecial` past their polls: the selector, the send
        // through the interpreter's prelude, lookup and activation, then the yield request.
        let (selector, lookup_class) = match self.selector(process, kind, arity as usize) {
            Ok(found) => found,
            Err(e) => {
                self.result = Some(Step::Error(e));
                return SendOutcome::Ended;
            }
        };
        let arity = arity as usize;
        let Some(receiver) = process
            .stack
            .len()
            .checked_sub(arity + 1)
            .map(|k| process.stack[k])
        else {
            self.result = Some(Step::Error(VmError::StackUnderflow));
            return SendOutcome::Ended;
        };
        let key = match kind {
            SendKind::Literal(_) => receiver_key(self.heap, receiver),
            SendKind::Super(_) => Some(mt_jit::SUPER_KEY),
            SendKind::Special(_) => None,
        };
        let epoch = self.interp.code_epoch();
        let (step, cacheable) =
            self.interp
                .send_for_jit::<M>(self.heap, process, selector, arity, lookup_class);
        match step {
            Step::Continue => {
                if std::mem::take(&mut self.interp.yield_requested) {
                    self.result = Some(Step::Yield);
                    return SendOutcome::Ended;
                }
                // ADR-036 D.2 (slice WS-J3b1): compiled code goes on in its own mode alone. A
                // send that began or ended an attempt and answered `Continue` — main's answer
                // `ModeSwitch` at every such send (`switched`), so this guards what may come —
                // ends the run as `switched` would have.
                if M::IN_ATTEMPT != process.txn.is_some()
                    || (M::IN_ATTEMPT && process.attempt.is_none())
                {
                    self.result = Some(Step::ModeSwitch);
                    return SendOutcome::Ended;
                }
                SendOutcome::Went(key.filter(|_| cacheable).map(|key| IcFill { key, epoch }))
            }
            other => {
                self.result = Some(other);
                SendOutcome::Ended
            }
        }
    }

    fn top_entry(&mut self, jit: &mut Jit, process: &mut Process) -> Option<EntryPoint> {
        self.interp.jit_entry::<M>(jit, self.heap, process, false)
    }

    /// The attempt's code epoch and the window (slice WS-J3b1): the range of the innermost open
    /// label's last hit while its ranges are current under the worker's stamp — what
    /// `log_owned`'s test would find there without a refresh —, else none.
    fn attempt_view(&mut self, process: &Process) -> AttemptView {
        let Some(attempt) = process.attempt.as_deref().filter(|_| M::IN_ATTEMPT) else {
            return AttemptView::UNKNOWN;
        };
        let chunks = attempt.innermost_chunks();
        let owned = if chunks.is_current(self.heap) {
            chunks.hint_range().unwrap_or((0, 0))
        } else {
            (0, 0)
        };
        AttemptView {
            code_epoch: attempt.code_epoch,
            owned,
        }
    }

    /// `InAttempt` code's store outside its window (slice WS-J3b1): the interpreter's
    /// `rt_set_owned_slot` through the attempt's mode — the slot's check, a completed value
    /// refused, the mode's refusal of a shared location, the undo entry unless the innermost
    /// label allocated the object (`log_owned`) —, as `storeOuterTemporary` stores, and as
    /// `storeReceiverVariable` stores after the barrier admitted the write. Any fault stores
    /// nothing: the interpreter executes the instruction and raises it.
    fn owned_store(&mut self, process: &mut Process, object: Oop, slot: usize, value: Oop) -> bool {
        M::IN_ATTEMPT
            && crate::runtime::rt_set_owned_slot::<_, M::Store>(
                &mut M::access(&mut process.attempt),
                &self.interp.authority,
                self.heap,
                object,
                slot,
                value,
            )
            .is_ok()
    }
}

impl Interpreter {
    /// Drops this worker's JIT — its mirror of the code table, its inline caches and its
    /// continuations —, as a process that moved to another worker finds them; the next quantum
    /// makes a fresh one (ADR-036's notes of slice WS-J1b; a test's).
    #[doc(hidden)]
    pub fn jit_forget(&mut self) {
        self.jit = None;
        self.jit_made = false;
    }

    /// Withholds this worker's JIT, as while it is taken out for a run nested in a helper call
    /// (`make_jit` answers none until [`jit_forget`](Self::jit_forget)): `run_jit::<M>` runs `M`'s
    /// interpreter (the review's finding 1 of slice WS-J3b1; a test's).
    #[doc(hidden)]
    pub fn jit_withhold(&mut self) {
        self.jit = None;
        self.jit_made = true;
    }

    /// The slots of the world's array of the code table's methods, two for each entry that it has room
    /// for (a test's).
    #[doc(hidden)]
    pub fn jit_method_slots(&self, heap: &Heap) -> usize {
        let methods = Oop::from_raw(self.world.jit_methods.load(Ordering::Acquire));
        if methods.is_null() {
            0
        } else {
            heap.len(methods)
        }
    }

    /// Asks for a longer array of the code table's methods as a worker does that has found no room in
    /// one of `seen` slots, whatever the world's is by now (a test's). Whether it may look again.
    #[doc(hidden)]
    pub fn jit_grow_from(&mut self, heap: &mut Heap, process: &mut Process, seen: usize) -> bool {
        let Some(jit) = self.jit.take().or_else(|| self.make_jit(heap)) else {
            return false;
        };
        let answer = self.jit_grow(&jit, heap, process, seen);
        self.jit = Some(jit);
        answer
    }

    /// The seeded failure of slice WS-J3b1's tests (debug builds alone): from now on the turns of
    /// `run_jit::<InAttempt>` look the top frame's code up in the `Plain` mode, so that `Plain`
    /// code would run inside an attempt — which the entry's assertion of the code's mode stops.
    #[doc(hidden)]
    #[cfg(debug_assertions)]
    pub fn jit_seed_plain_in_attempt(&mut self) {
        self.jit_seed_plain_in_attempt = true;
    }
}
