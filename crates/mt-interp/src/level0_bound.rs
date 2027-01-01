//! The Level 0 levers' **census** (ADR-029 A.2, A.3; slice WS-P7.1): a measuring build, never
//! shipped, compiled only with the feature `level0-bound`, which instruments a flag-off run under
//! the reference executor and records, per activation of a compiled method or of a block
//! evaluated by `value:` — on a side stack beside the process's frames —, its inclusive steps
//! `D`, its effect bits `E` and the class `N` of the caller's next bytecode at its return. From
//! them it derives `F(L)` for every lever of A.2's table and the numbers of A.3's report. No
//! attempt issues and no Level 0 mode runs: it is a census, no prototype, and every number is a
//! ceiling in steps over a program's work, never a bound on elapsed time (A.1).
//!
//! The default build compiles none of it: the module and every hook (`exec`, `send`, `unwind`,
//! `primitives::blocks`, `mt-authority`'s barrier, `level0`'s predictor) are
//! `#[cfg(feature = "level0-bound")]`; `scripts/check.sh` lints the feature, and the default
//! binary's machine code is unchanged (the notes of slice WS-P7.1 in ADR-029).
//!
//! # What an activation is, and when a record is pushed and popped
//!
//! A record is pushed for every frame of kind `Method` and for a `Block` frame the `value`
//! primitives activated (`block_by_value`), at the start of the first step after the frame
//! appeared (`step`: the frames are compared with the side stack by frame generation, so that
//! every way a frame can appear — a send, a primitive that re-enters Smalltalk, an unwind's
//! continuation — is covered by one check). The record is popped at the normal return
//! (`on_return`, from `Interpreter::return_from_top`), or, for a frame dropped by an unwind
//! (a non-local return's intermediates, an exception's, a cancellation's), at the next step as
//! a stale record, never admitted: a frame that did not return has no `N`.
//!
//! # The effect bits (A.2; D79's third pass: per activation, never OR-ed)
//!
//! `w` and `o` are set **per activation**, at each access, on exactly the activations on the side
//! stack whose allocation mark lies above the object's address (*older than the extent*:
//! the object was allocated before the activation's entry). Marks grow with depth within a
//! collection cycle, so one binary search finds the outermost such activation and the bit covers
//! every activation from there up to the top: an **event** carries the index it starts at, and
//! the set is applied lazily (`Recorder::event`, `Recorder::finish_top`), one comparison per
//! activation that returns. `l`, `s` and `g` are events starting at index 0: every activation on
//! the side stack. After a collection during an extent, marks taken before it are void and such
//! a record reads every object fresh, which over-admits and so keeps the census a ceiling (A.2,
//! "to be verified by the slice": answered in the notes of slice WS-P7.1).
//!
//! # `N` (exhaustive)
//!
//! `next_class` classifies the caller's next bytecode at the return pc: `store`, `temp`, `push`,
//! `drop`, `ret`, `seen`, an unconditional `Jump` followed to its target, a `Dup` and every
//! bytecode the list does not name counted as `temp` so that an unlisted shape over-admits, a
//! native frame's caller counted as `temp` by the same rule, and a process's root activation
//! (which has no caller) as `N::Root`, which no lever admits.
//!
//! # `F(L)`, the maximal admitted activations
//!
//! Per lever, the steps inside at least one activation the lever admits, at any depth, are the
//! maximal admitted activations' `D`: nested admitted activations are counted once. Each
//! process's stack keeps per lever an arena of the admitted activations not yet covered by an
//! admitted parent: an admitted activation truncates the arena to its own start (its nested
//! entries are covered) and appends itself; at the bottom of the stack the arena is committed to
//! the totals. The arena is bounded: past `ARENA_DRAIN` entries a lever's arena is committed as
//! it stands (`drained` in the report), which can only count a step twice, an over-admission.
//!
//! # The report
//!
//! [`report_from_env`], which `manytalk`'s `main` calls as its command returns, appends one line
//! of JSON to the file `MANYTALK_LEVEL0_BOUND` names (standard error for `1` or `stderr`): the
//! census's counts, or, under `--level0`, K row 6's no-record candidacies and, with
//! `MANYTALK_LEVEL0_BOUND_TIMING=FILE` instead, A.3's timed run for `π`: a sampling thread reads,
//! once per 100 µs of sleep (about 6 500 times a second on the release machine), whether the
//! interpreter is inside a primitive or a collection — two relaxed flags the hot path writes, in
//! place of a clock around every primitive, which would slow the run and put part of the clock
//! inside `π` — and every other hook stays idle. `tools/level0_bound.py` reads the lines into A.3's table.

use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;
use std::io::Write as _;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use mt_authority::bound::{self, Event};
use mt_authority::{AuthorityContext, SharedTables};
use mt_bytecode::Instruction;
use mt_bytecode::layout::{block, method};
use mt_core::layout::IMAGE_SHARED_TAG;
use mt_core::{Oop, Tag};
use mt_heap::Heap;
use mt_process::{Frame, FrameKind, Process};

use crate::runtime::{rt_bytes, rt_slot};
use crate::{Interpreter, World};

// The levers (A.2's table) and the two information rows.
const BROAD: usize = 0;
const HEAP: usize = 1;
const HEAP_BLOCKS: usize = 2;
const OWNED: usize = 3;
const HEAP_OWNED: usize = 4;
const BORROWED: usize = 5;
/// Information: `E` empty, any kind, any `N` (A.3's "how much pure work is `seen` at once").
const PURE: usize = 6;
/// Information: `borrowed` without A.2's general `N` exclusion (`seen`, `ret`): the literal
/// reading of the table's row; the verdict reads `BORROWED` (the notes of slice WS-P7.1).
const BORROWED_ANY: usize = 7;
const LEVERS: usize = 8;
const LEVER_NAMES: [&str; LEVERS] = [
    "broad",
    "heap",
    "heap-blocks",
    "owned",
    "heap-owned",
    "borrowed",
    "pure",
    "borrowed-any-n",
];

/// A bit of `E` (A.2).
const E_W: usize = 0;
const E_O: usize = 1;
const E_L: usize = 2;
const E_S: usize = 3;
const E_G: usize = 4;
const BITS: usize = 5;

/// A set of `E` bits as one byte (bit `b` is `1 << b`).
const fn bit(b: usize) -> u8 {
    1 << b
}

/// The class of the caller's next bytecode at the return pc (A.2's `N`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
enum N {
    Store = 0,
    Temp = 1,
    Push = 2,
    Drop = 3,
    Ret = 4,
    Seen = 5,
    /// A process's root activation: no caller, so no `N`; admitted by no lever.
    Root = 6,
}
const N_CLASSES: usize = 7;
const N_NAMES: [&str; N_CLASSES] = ["store", "temp", "push", "drop", "ret", "seen", "root"];

/// The kind of activation: a compiled method, or a block by `value:`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
enum Kind {
    Method = 0,
    Block = 1,
}

/// Whether lever `l` admits an activation (A.2's table). `heap-owned`'s `o`-bearing rows and the
/// reading of `borrowed`'s row are in the notes of slice WS-P7.1.
fn admits(l: usize, kind: Kind, e: u8, n: N) -> bool {
    let tpd = matches!(n, N::Temp | N::Push | N::Drop);
    let stpd = tpd || n == N::Store;
    let broad = kind == Kind::Method && e == 0 && tpd;
    let heap = broad || (kind == Kind::Method && e == 0 && n == N::Store);
    let heap_blocks = heap || (kind == Kind::Block && e == 0 && stpd);
    let owned = broad || (kind == Kind::Method && e == bit(E_O) && tpd);
    match l {
        BROAD => broad,
        HEAP => heap,
        HEAP_BLOCKS => heap_blocks,
        OWNED => owned,
        HEAP_OWNED => heap_blocks || owned || (e == bit(E_O) && stpd),
        BORROWED => broad || (kind == Kind::Method && e == bit(E_L) && tpd),
        PURE => e == 0,
        BORROWED_ANY => broad || (kind == Kind::Method && e == bit(E_L)),
        _ => false,
    }
}

/// An arena's commit threshold (the module documentation).
const ARENA_DRAIN: usize = 1 << 22;

/// An index for `from` that no record reaches.
const NONE: u32 = u32::MAX;

/// One activation on the side stack.
#[derive(Clone, Debug)]
struct Record {
    /// Its frame's index and generation.
    frame: u32,
    generation: u64,
    kind: Kind,
    /// `Process.steps` at the entry.
    entry_steps: u64,
    /// The allocation mark at the entry, in words, and the collection count it was taken under.
    mark: usize,
    epoch: u64,
    /// Per bit, the outermost side-stack index of an event seen while this record was the top.
    from: [u32; BITS],
    /// Per lever, the virtual arena length at the entry (the module documentation).
    arena_start: [usize; LEVERS],
}

/// A maximal-admitted-activation candidate: its method, its `D` and its `N`.
#[derive(Clone, Copy, Debug)]
struct Entry {
    key: u64,
    d: u64,
    n: N,
}

/// One process's side stack.
#[derive(Debug, Default)]
struct Stack {
    records: Vec<Record>,
    /// The generation of the block frame the `value` primitives just activated.
    by_value: u64,
    /// Per lever: the admitted activations not yet covered by an admitted parent.
    arena: [Vec<Entry>; LEVERS],
    /// Per lever: how many entries have left the arena by a drain (virtual-index offset).
    arena_base: [usize; LEVERS],
}

/// Per lever, the totals A.3's report reads.
#[derive(Clone, Copy, Debug, Default)]
struct LeverTotals {
    /// `ΣF`: the steps inside the maximal admitted activations.
    f: u64,
    /// The maximal admitted activations.
    count: u64,
    /// Admitted `D` under 200, 200 to 2 000, more: activations and steps.
    buckets: [(u64, u64); 3],
    /// The maximal admitted activations' steps by `N`.
    by_n: [u64; N_CLASSES],
}

impl LeverTotals {
    fn add(&mut self, e: Entry) {
        self.f += e.d;
        self.count += 1;
        let b = if e.d < 200 {
            0
        } else if e.d <= 2000 {
            1
        } else {
            2
        };
        self.buckets[b].0 += 1;
        self.buckets[b].1 += e.d;
        self.by_n[e.n as usize] += e.d;
    }
}

/// One method's row: its returned activations, and per lever its maximal admitted steps.
#[derive(Clone, Debug, Default)]
struct MethodRow {
    calls: u64,
    steps: u64,
    /// OR and AND of `E` over its activations; the `N` classes seen.
    e_or: u8,
    e_and: u8,
    n_mask: u8,
    admitted: [u64; LEVERS],
}

/// The census's whole state (one lock: the reference executor has one worker).
struct Recorder {
    /// When the first step ran (the timed run's clock starts here).
    started: Option<Instant>,
    /// The session runs under a `--level0` form: no census, the no-record counts.
    flagged: bool,
    world: Option<Arc<World>>,
    /// Steps, `W`.
    steps: u64,
    current_pid: u64,
    current: Stack,
    others: HashMap<u64, Stack>,
    seen: HashSet<u64>,
    activations: u64,
    dropped: u64,
    drained: u64,
    kinds: [u64; 2],
    /// By exact `E` (32 subsets): activations and their inclusive steps.
    effects: [u64; 32],
    effect_steps: [u64; 32],
    levers: [LeverTotals; LEVERS],
    /// Stale-mark reads (a collection during the extent; A.2's over-admission).
    collections_seen: u64,
    methods: HashMap<u64, MethodRow>,
    names: HashMap<u64, String>,
    // K row 6 (the flagged runs): candidacies without a predictor record. Since slice WS-K69
    // the predictor places every candidate method (ADR-022 H.2 as amended), so case (a) —
    // `no_record_sends` and `no_record_classified`, a candidate method classified without a
    // record and its sends — stays 0, reported for the report's shape; `no_record_consider`
    // counts case (b), a record gone since the classification, placed afresh at the candidacy.
    no_record_sends: u64,
    no_record_consider: u64,
    no_record_classified: u64,
}

impl Recorder {
    fn new() -> Recorder {
        Recorder {
            started: None,
            flagged: false,
            world: None,
            steps: 0,
            current_pid: 0,
            current: Stack::default(),
            others: HashMap::new(),
            seen: HashSet::new(),
            activations: 0,
            dropped: 0,
            drained: 0,
            kinds: [0; 2],
            effects: [0; 32],
            effect_steps: [0; 32],
            levers: [LeverTotals::default(); LEVERS],
            collections_seen: 0,
            methods: HashMap::new(),
            names: HashMap::new(),
            no_record_sends: 0,
            no_record_consider: 0,
            no_record_classified: 0,
        }
    }

    /// Makes `pid`'s stack current.
    fn switch(&mut self, pid: u64) {
        let old = std::mem::replace(
            &mut self.current,
            self.others.remove(&pid).unwrap_or_default(),
        );
        if !old.records.is_empty() || old.arena.iter().any(|a| !a.is_empty()) {
            self.others.insert(self.current_pid, old);
        }
        self.current_pid = pid;
        self.seen.insert(pid);
    }

    /// Records an event of `bit` covering the side stack's records from `start` to the top.
    fn event(&mut self, bit: usize, start: usize) {
        if let Some(top) = self.current.records.last_mut() {
            top.from[bit] = top.from[bit].min(start as u32);
        }
    }

    /// A `w` or `o` event: the object at word index `addr` is older than the activations
    /// from the outermost one whose mark lies above it up to the top, within the collection
    /// cycle `epoch` (a record of another cycle reads it fresh: A.2).
    fn older(&mut self, bit: usize, addr: usize, epoch: u64) {
        let k = self
            .current
            .records
            .partition_point(|r| !(r.epoch == epoch && r.mark > addr));
        if k < self.current.records.len() {
            self.event(bit, k);
        }
    }

    /// Commits lever `l`'s arena to the totals.
    fn commit(&mut self, l: usize) {
        let drained = self.current.arena[l].len();
        self.current.arena_base[l] += drained;
        for entry in self.current.arena[l].drain(..) {
            self.levers[l].add(entry);
            self.methods.entry(entry.key).or_default().admitted[l] += entry.d;
        }
    }

    /// Pops the top record: `returned` carries its `N` and method key when the activation
    /// returned, `None` when its frame was dropped. `steps` is `Process.steps` now.
    fn finish_top(&mut self, returned: Option<(N, u64)>, steps: u64) {
        let index = self.current.records.len() - 1;
        let record = self.current.records.pop().expect("a record");
        // The lazy event sets (the module documentation): an event at or below this index covers
        // this record; one below it is handed to the parent.
        let mut e = 0u8;
        for (b, &from) in record.from.iter().enumerate() {
            if (from as usize) <= index {
                e |= bit(b);
                if index > 0 && (from as usize) < index {
                    let parent = &mut self.current.records[index - 1];
                    parent.from[b] = parent.from[b].min(from);
                }
            }
        }
        let Some((n, key)) = returned else {
            self.dropped += 1;
            if self.current.records.is_empty() {
                self.commit_all();
            }
            return;
        };
        let d = steps.saturating_sub(record.entry_steps);
        self.activations += 1;
        self.kinds[record.kind as usize] += 1;
        self.effects[e as usize] += 1;
        self.effect_steps[e as usize] += d;
        let row = self.methods.entry(key).or_default();
        if row.calls == 0 {
            row.e_and = e;
        }
        row.calls += 1;
        row.steps += d;
        row.e_or |= e;
        row.e_and &= e;
        row.n_mask |= 1 << (n as u8);
        for l in 0..LEVERS {
            if admits(l, record.kind, e, n) {
                let base = self.current.arena_base[l];
                let keep = record.arena_start[l].saturating_sub(base);
                let arena = &mut self.current.arena[l];
                if keep < arena.len() {
                    arena.truncate(keep);
                }
                arena.push(Entry { key, d, n });
                if self.current.arena[l].len() >= ARENA_DRAIN {
                    self.drained += self.current.arena[l].len() as u64;
                    self.commit(l);
                }
            }
        }
        if self.current.records.is_empty() {
            self.commit_all();
        }
    }

    /// Commits every lever's arena: the stack is empty.
    fn commit_all(&mut self) {
        for l in 0..LEVERS {
            self.commit(l);
            self.current.arena_base[l] = 0;
        }
    }

    /// The step's check (the module documentation): frames that left without returning, then
    /// frames that appeared since the last step.
    fn reconcile(&mut self, process: &Process, mark: usize, epoch: u64) {
        while let Some(top) = self.current.records.last() {
            let live = process
                .frames
                .get(top.frame as usize)
                .is_some_and(|f| f.generation == top.generation);
            if live {
                break;
            }
            self.finish_top(None, process.steps);
        }
        let from = self
            .current
            .records
            .last()
            .map_or(0, |top| top.frame as usize + 1);
        for (i, frame) in process.frames.iter().enumerate().skip(from) {
            let kind = match frame.kind {
                FrameKind::Method => Kind::Method,
                FrameKind::Block if frame.generation == self.current.by_value => Kind::Block,
                _ => continue,
            };
            let mut arena_start = [0; LEVERS];
            for (l, start) in arena_start.iter_mut().enumerate() {
                *start = self.current.arena_base[l] + self.current.arena[l].len();
            }
            self.current.records.push(Record {
                frame: i as u32,
                generation: frame.generation,
                kind,
                entry_steps: process.steps,
                mark,
                epoch,
                from: [NONE; BITS],
                arena_start,
            });
        }
    }
}

/// Whether the interpreter is inside a primitive's function (A.3's `π`, the timed run).
static IN_PRIMITIVE: AtomicBool = AtomicBool::new(false);
/// The timed run's samples: every one, inside a primitive, inside a collection.
static SAMPLES: [AtomicU64; 3] = [AtomicU64::new(0), AtomicU64::new(0), AtomicU64::new(0)];
/// When the timed run's first step ran, and that its sampler is started.
static TIMED_START: OnceLock<Instant> = OnceLock::new();

/// The sampler: one reading of the flags per 100 µs, until the process ends.
fn start_sampler() {
    let _ = std::thread::Builder::new()
        .name("level0-bound-sampler".into())
        .spawn(|| {
            loop {
                std::thread::sleep(Duration::from_micros(100));
                SAMPLES[0].fetch_add(1, Ordering::Relaxed);
                if mt_heap::LEVEL0_BOUND_IN_GC.load(Ordering::Relaxed) {
                    SAMPLES[2].fetch_add(1, Ordering::Relaxed);
                } else if IN_PRIMITIVE.load(Ordering::Relaxed) {
                    SAMPLES[1].fetch_add(1, Ordering::Relaxed);
                }
            }
        });
}

/// The census's configuration, read once from the environment; `MANYTALK_LEVEL0_BOUND`
/// registers the barrier's hook.
struct Config {
    census: Option<String>,
    timing: Option<String>,
}

fn config() -> &'static Config {
    static CONFIG: OnceLock<Config> = OnceLock::new();
    CONFIG.get_or_init(|| {
        let census = std::env::var("MANYTALK_LEVEL0_BOUND").ok();
        let timing = std::env::var("MANYTALK_LEVEL0_BOUND_TIMING").ok();
        if census.is_some() {
            bound::set_hook(on_access);
        }
        Config { census, timing }
    })
}

static RECORDER: Mutex<Option<Recorder>> = Mutex::new(None);

fn lock() -> MutexGuard<'static, Option<Recorder>> {
    RECORDER.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The barrier's hook: an access it admitted, classified into `E`'s bits (A.2).
fn on_access(
    heap: &Heap,
    tables: &SharedTables,
    ctx: Option<&AuthorityContext>,
    oop: Oop,
    event: Event,
) {
    let mut guard = lock();
    let Some(recorder) = guard.as_mut() else {
        return;
    };
    if recorder.flagged || !oop.is_reference() {
        return;
    }
    let tag = heap.tag(oop);
    // A tag-1 read (ADR-022 B.2) and a runtime object's are free; a store into tag 1 faults, and
    // the fault's signal sets `g`. A runtime-protected object is never reported by the barrier
    // but for a class-side slot, which the bytecode's arm reports itself (`note_class_side`).
    if tag == Tag::VALUE || tag == Tag::RUNTIME {
        return;
    }
    if tag.0 == IMAGE_SHARED_TAG || mt_authority::shares(tables, heap, oop) {
        recorder.event(E_S, 0);
        return;
    }
    let addr = heap.level0_bound_index(oop);
    let epoch = heap.collections();
    match event {
        Event::Write => recorder.older(E_W, addr, epoch),
        Event::Read => match ctx {
            Some(ctx) if tag == ctx.home_tag() => recorder.older(E_O, addr, epoch),
            // Storage of another tag (lent read-only, or another subdivision of the process):
            // A.2's `l`, on every activation.
            _ => recorder.event(E_L, 0),
        },
    }
}

/// `exec::step`'s hook (before `Process.steps` advances): the step counted, the current
/// process's side stack brought up to date.
pub(crate) fn step(interp: &Interpreter, heap: &Heap, process: &Process) {
    let cfg = config();
    if cfg.timing.is_some() {
        // The timed run: the sampler starts at the first step; no lock on the hot path.
        TIMED_START.get_or_init(|| {
            start_sampler();
            Instant::now()
        });
    }
    if cfg.census.is_none() {
        return;
    }
    let mut guard = lock();
    let recorder = guard.get_or_insert_with(Recorder::new);
    if recorder.started.is_none() {
        recorder.started = Some(Instant::now());
        recorder.flagged = interp.world.level0();
        recorder.world = Some(Arc::clone(&interp.world));
    }
    if recorder.flagged {
        return;
    }
    recorder.steps += 1;
    recorder.collections_seen = heap.collections();
    if process.pid != recorder.current_pid {
        recorder.switch(process.pid);
    }
    recorder.reconcile(process, heap.level0_bound_mark(), heap.collections());
}

/// `Interpreter::return_from_top`'s hook, after the frame `popped` left the stack: a normal
/// return, with the caller's next bytecode.
pub(crate) fn on_return(interp: &Interpreter, heap: &Heap, process: &Process, popped: &Frame) {
    if config().census.is_none() {
        return;
    }
    let mut guard = lock();
    let Some(recorder) = guard.as_mut() else {
        return;
    };
    if recorder.flagged || process.pid != recorder.current_pid {
        return;
    }
    // Stale records above the returning frame's (frames an unwind dropped in this step).
    while let Some(top) = recorder.current.records.last() {
        if top.generation == popped.generation {
            let kind = top.kind;
            let n = match process.frames.last() {
                None => N::Root,
                Some(caller) => next_class(heap, caller),
            };
            let key = key_of(heap, popped);
            recorder
                .names
                .entry(key)
                .or_insert_with(|| name_of(interp, heap, popped));
            let _ = kind;
            recorder.finish_top(Some((n, key)), process.steps);
            return;
        }
        let live = process
            .frames
            .get(top.frame as usize)
            .is_some_and(|f| f.generation == top.generation);
        if live {
            return;
        }
        recorder.finish_top(None, process.steps);
    }
}

/// Marks the block frame on top as activated by a `value` primitive (the record pushed at the
/// next step reads it).
pub(crate) fn block_by_value(process: &Process) {
    if config().census.is_none() {
        return;
    }
    let mut guard = lock();
    let Some(recorder) = guard.as_mut() else {
        return;
    };
    if recorder.flagged || process.pid != recorder.current_pid {
        return;
    }
    if let Some(frame) = process.frames.last() {
        recorder.current.by_value = frame.generation;
    }
}

/// `g` on every activation on the side stack: a primitive an attempt cannot run, `thisContext`,
/// a signal (A.2).
pub(crate) fn guard_event() {
    if config().census.is_none() {
        return;
    }
    let mut guard = lock();
    if let Some(recorder) = guard.as_mut()
        && !recorder.flagged
    {
        recorder.event(E_G, 0);
    }
}

/// The primitive gate: `g` when the row is not admitted (A.2).
pub(crate) fn primitive(entry: &crate::primitives::PrimitiveEntry) {
    if crate::L0Class::of_entry(entry) != crate::L0Class::Admitted {
        guard_event();
    }
}

/// A non-local return leaving frames above the home frame `home`: `g` on the activations it
/// exits (their frames lie above `home`), not on the home's nor on its callers (A.2).
pub(crate) fn non_local_return(process: &Process, home: usize) {
    if config().census.is_none() {
        return;
    }
    let mut guard = lock();
    let Some(recorder) = guard.as_mut() else {
        return;
    };
    if recorder.flagged || process.pid != recorder.current_pid {
        return;
    }
    let k = recorder
        .current
        .records
        .partition_point(|r| r.frame as usize <= home);
    if k < recorder.current.records.len() {
        recorder.event(E_G, k);
    }
}

/// An outer temporary read from a context older than the extent, unless the block's manifest
/// names it immutable (A.2; ADR-022 B.2): `o` for the activations it is older for.
pub(crate) fn outer_read(heap: &Heap, process: &Process, ctx: Oop, readable: bool) {
    if readable || config().census.is_none() {
        return;
    }
    let mut guard = lock();
    let Some(recorder) = guard.as_mut() else {
        return;
    };
    if recorder.flagged || process.pid != recorder.current_pid {
        return;
    }
    recorder.older(E_O, heap.level0_bound_index(ctx), heap.collections());
}

/// A store into a context older than the extent (`StoreOuterTemporary`): `w` for the activations
/// it is older for.
pub(crate) fn outer_write(heap: &Heap, process: &Process, ctx: Oop) {
    if config().census.is_none() {
        return;
    }
    let mut guard = lock();
    let Some(recorder) = guard.as_mut() else {
        return;
    };
    if recorder.flagged || process.pid != recorder.current_pid {
        return;
    }
    recorder.older(E_W, heap.level0_bound_index(ctx), heap.collections());
}

/// A class-side slot read or written (`PushReceiverVariable` and `StoreReceiverVariable` on a
/// class object): a `var` slot is shared storage, `s` on every activation (A.2); a sealed one is
/// code metadata, free (ADR-022 B.2), and the sealed store's refusal signals (`g`).
pub(crate) fn note_class_side(sealed: bool) {
    if sealed || config().census.is_none() {
        return;
    }
    let mut guard = lock();
    if let Some(recorder) = guard.as_mut()
        && !recorder.flagged
    {
        recorder.event(E_S, 0);
    }
}

/// `level0_consider`'s hook (K row 6): a candidacy whose record has gone since the entry was
/// classified — since slice WS-K69 placed afresh there, until then a candidacy lost.
pub(crate) fn no_record_consider() {
    if config().census.is_none() {
        return;
    }
    let mut guard = lock();
    if let Some(recorder) = guard.as_mut() {
        recorder.no_record_consider += 1;
    }
}

/// `send_at`'s flag around a primitive's function (A.3's `π`): set in the timed run alone.
#[inline]
pub(crate) fn prim_begin() {
    if config().timing.is_some() {
        IN_PRIMITIVE.store(true, Ordering::Relaxed);
    }
}

/// `prim_begin`'s other half.
#[inline]
pub(crate) fn prim_end() {
    if config().timing.is_some() {
        IN_PRIMITIVE.store(false, Ordering::Relaxed);
    }
}

/// The class of the instruction at `frame.pc` (A.2's `N`), an unconditional `Jump` followed.
fn next_class(heap: &Heap, frame: &Frame) -> N {
    // A native frame's caller is an unlisted shape: `temp`, so that it over-admits (A.2).
    if frame.is_native() {
        return N::Temp;
    }
    let Ok(code) = rt_bytes(heap, frame.bytecodes) else {
        return N::Temp;
    };
    let mut pc = frame.pc as usize;
    for _ in 0..64 {
        let Ok((instruction, next)) = Instruction::decode(code, pc) else {
            return N::Temp;
        };
        use Instruction as I;
        match instruction {
            I::Jump(d) => {
                pc = next + d as usize;
                continue;
            }
            I::PushReceiverVariable(_)
            | I::PushReceiverVariableByName(_)
            | I::PushTemporary(_)
            | I::PushOuterTemporary { .. }
            | I::PushLiteral(_)
            | I::PushGlobal(_)
            | I::PushSelf
            | I::PushNil
            | I::PushTrue
            | I::PushFalse
            | I::PushThisContext
            | I::CreateBlock { .. } => return N::Push,
            I::Pop => return N::Drop,
            I::StoreReceiverVariable(_)
            | I::PopStoreReceiverVariable(_)
            | I::StoreReceiverVariableByName(_)
            | I::PopStoreReceiverVariableByName(_) => return N::Store,
            I::Send { selector, arity: 2 } => {
                let name = rt_slot(heap, frame.code, method::LITERALS_START + selector as usize)
                    .ok()
                    .and_then(|s| rt_bytes(heap, s).ok());
                return match name {
                    Some(b"at:put:") | Some(b"basicAt:put:") => N::Store,
                    _ => N::Seen,
                };
            }
            I::Send { .. } | I::SuperSend { .. } | I::SendSpecial(_) => return N::Seen,
            I::JumpIfTrue(_) | I::JumpIfFalse(_) => return N::Seen,
            I::ReturnMethod | I::ReturnBlock | I::ReturnNonLocal => return N::Ret,
            // Stores into temporaries, a `Dup`, and every bytecode the list does not name
            // (`JumpBackward`, a store into an outer temporary or a global): `temp` (A.2).
            _ => return N::Temp,
        }
    }
    N::Temp
}

/// A method's key: its identity hash and its selector's, stable across collections (a block
/// activation is keyed by its compiled block's own hash, a block marker in the low half).
fn key_of(heap: &Heap, frame: &Frame) -> u64 {
    if frame.kind == FrameKind::Block {
        (u64::from(heap.ident_hash(frame.code)) << 32) | 1
    } else {
        let selector = rt_slot(heap, frame.code, method::SELECTOR).unwrap_or(Oop::NULL);
        let selector_hash = if selector.is_reference() {
            heap.ident_hash(selector)
        } else {
            0
        };
        (u64::from(heap.ident_hash(frame.code)) << 32) | u64::from(selector_hash) << 1
    }
}

/// `Class>>selector`, with `[]` for a block (the home method's name).
fn name_of(interp: &Interpreter, heap: &Heap, frame: &Frame) -> String {
    let (home, suffix) = if frame.kind == FrameKind::Block {
        (
            rt_slot(heap, frame.code, block::HOME_METHOD).unwrap_or(Oop::NULL),
            "[]",
        )
    } else {
        (frame.code, "")
    };
    if !home.is_reference() {
        return format!("?{suffix}");
    }
    let class = rt_slot(heap, home, method::CLASS)
        .ok()
        .and_then(|class| crate::compiled_code::behavior_name(interp, heap, class).ok())
        .unwrap_or_else(|| "?".to_string());
    let selector = rt_slot(heap, home, method::SELECTOR)
        .ok()
        .and_then(|s| {
            rt_bytes(heap, s)
                .ok()
                .map(|b| String::from_utf8_lossy(b).into_owned())
        })
        .unwrap_or_else(|| "?".to_string());
    format!("{class}>>{selector}{suffix}")
}

/// A JSON string literal of `text`.
fn json_str(text: &str, out: &mut String) {
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

impl Recorder {
    /// The census's report (A.3): one JSON object per run (`tools/level0_bound.py` reads them).
    fn census_json(&mut self, label: &str) -> String {
        // Whatever is still on a side stack was left unreturned (a parked process at the end of
        // the run, a cancelled one): dropped.
        let mut others: Vec<(u64, Stack)> = self.others.drain().collect();
        others.push((self.current_pid, std::mem::take(&mut self.current)));
        for (pid, stack) in others {
            self.current = stack;
            self.current_pid = pid;
            while !self.current.records.is_empty() {
                self.finish_top(None, 0);
            }
        }
        let mut out = String::with_capacity(1 << 20);
        out.push_str("{\"schema\":1,\"mode\":\"census\",\"command\":");
        json_str(label, &mut out);
        let _ = write!(
            out,
            ",\"W\":{},\"processes\":{},\"collections\":{},\"activations\":{},\"dropped\":{},\"drained\":{},\"kinds\":{{\"method\":{},\"block\":{}}}",
            self.steps,
            self.seen.len(),
            self.collections_seen,
            self.activations,
            self.dropped,
            self.drained,
            self.kinds[0],
            self.kinds[1]
        );
        out.push_str(",\"levers\":{");
        for (l, name) in LEVER_NAMES.iter().enumerate() {
            if l > 0 {
                out.push(',');
            }
            let t = &self.levers[l];
            let _ = write!(
                out,
                "\"{name}\":{{\"F\":{},\"count\":{},\"buckets\":[[{},{}],[{},{}],[{},{}]],\"n\":{{",
                t.f,
                t.count,
                t.buckets[0].0,
                t.buckets[0].1,
                t.buckets[1].0,
                t.buckets[1].1,
                t.buckets[2].0,
                t.buckets[2].1,
            );
            for (i, class) in N_NAMES.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                let _ = write!(out, "\"{class}\":{}", t.by_n[i]);
            }
            out.push_str("}}");
        }
        out.push_str("},\"effects\":{");
        let mut first = true;
        for e in 0..32usize {
            if self.effects[e] == 0 {
                continue;
            }
            if !first {
                out.push(',');
            }
            first = false;
            let mut name = String::new();
            for (b, letter) in ["w", "o", "l", "s", "g"].iter().enumerate() {
                if e & (1 << b) != 0 {
                    name.push_str(letter);
                }
            }
            let _ = write!(
                out,
                "\"{name}\":[{},{}]",
                self.effects[e], self.effect_steps[e]
            );
        }
        out.push_str("},\"methods\":{");
        let mut rows: Vec<(&u64, &MethodRow)> = self.methods.iter().collect();
        rows.sort_by_key(|(key, _)| **key);
        for (i, (key, row)) in rows.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            let name = self.names.get(*key).map_or("?", String::as_str);
            json_str(name, &mut out);
            let _ = write!(
                out,
                ":{{\"calls\":{},\"steps\":{},\"eor\":{},\"eand\":{},\"nmask\":{},\"admitted\":[",
                row.calls, row.steps, row.e_or, row.e_and, row.n_mask
            );
            for (l, v) in row.admitted.iter().enumerate() {
                if l > 0 {
                    out.push(',');
                }
                let _ = write!(out, "{v}");
            }
            out.push_str("]}");
        }
        out.push_str("}}\n");
        out
    }

    /// K row 6's report (a flagged run): the no-record candidacies and the session's candidacies.
    fn no_record_json(&self, label: &str) -> String {
        let candidates = self
            .world
            .as_ref()
            .map_or(0, |world| world.level0_counters().snapshot()[0]);
        let mut out = String::from("{\"schema\":1,\"mode\":\"no-record\",\"command\":");
        json_str(label, &mut out);
        let _ = writeln!(
            out,
            ",\"candidates\":{candidates},\"no_record_sends\":{},\"no_record_consider\":{},\"no_record_classified\":{}}}",
            self.no_record_sends, self.no_record_consider, self.no_record_classified
        );
        out
    }
}

/// The timed run's report (A.3's `π`): the samples, inside a primitive, inside a collection, and
/// the run's wall time from its first step.
fn timing_json(label: &str) -> String {
    let run_ns = TIMED_START
        .get()
        .map_or(0, |start| start.elapsed().as_nanos() as u64);
    let mut out = String::from("{\"schema\":1,\"mode\":\"timing\",\"command\":");
    json_str(label, &mut out);
    let _ = writeln!(
        out,
        ",\"samples\":{},\"prim_samples\":{},\"gc_samples\":{},\"run_ns\":{run_ns}}}",
        SAMPLES[0].load(Ordering::Relaxed),
        SAMPLES[1].load(Ordering::Relaxed),
        SAMPLES[2].load(Ordering::Relaxed),
    );
    out
}

/// Writes `text` to the destination `spec` names (`1` or `stderr`: standard error, else appended
/// to a file).
fn emit(spec: &str, text: &str) {
    if spec == "1" || spec == "stderr" {
        eprint!("{text}");
    } else if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(spec)
    {
        let _ = file.write_all(text.as_bytes());
    }
}

/// `manytalk`'s `main` calls this as its command returns: the report the environment asks for.
pub fn report_from_env(label: &str) {
    let cfg = config();
    if let Some(spec) = &cfg.timing {
        emit(spec, &timing_json(label));
    }
    let mut guard = lock();
    let Some(recorder) = guard.as_mut() else {
        return;
    };
    if let Some(spec) = &cfg.census {
        let text = if recorder.flagged {
            recorder.no_record_json(label)
        } else {
            recorder.census_json(label)
        };
        emit(spec, &text);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_levers_admit_a_2s_table() {
        // ADR-029 A.2's table: broad.
        assert!(admits(BROAD, Kind::Method, 0, N::Temp));
        assert!(admits(BROAD, Kind::Method, 0, N::Push));
        assert!(admits(BROAD, Kind::Method, 0, N::Drop));
        assert!(!admits(BROAD, Kind::Method, 0, N::Store));
        assert!(!admits(BROAD, Kind::Method, 0, N::Seen));
        assert!(!admits(BROAD, Kind::Method, 0, N::Ret));
        assert!(!admits(BROAD, Kind::Block, 0, N::Temp));
        assert!(!admits(BROAD, Kind::Method, bit(E_O), N::Temp));
        // heap adds a method's store; heap-blocks a block by value:.
        assert!(admits(HEAP, Kind::Method, 0, N::Store));
        assert!(!admits(HEAP, Kind::Block, 0, N::Store));
        assert!(admits(HEAP_BLOCKS, Kind::Block, 0, N::Store));
        assert!(admits(HEAP_BLOCKS, Kind::Block, 0, N::Temp));
        assert!(!admits(HEAP_BLOCKS, Kind::Block, bit(E_O), N::Store));
        // owned adds `o` on a method's temp, push or drop, not a store.
        assert!(admits(OWNED, Kind::Method, bit(E_O), N::Push));
        assert!(!admits(OWNED, Kind::Method, bit(E_O), N::Store));
        // heap-owned: `o` also for a store, a method's or a block's (K3's shape).
        assert!(admits(HEAP_OWNED, Kind::Method, bit(E_O), N::Store));
        assert!(admits(HEAP_OWNED, Kind::Block, bit(E_O), N::Store));
        assert!(!admits(HEAP_OWNED, Kind::Method, bit(E_W), N::Temp));
        // borrowed adds `l`.
        assert!(admits(BORROWED, Kind::Method, bit(E_L), N::Temp));
        assert!(!admits(
            BORROWED,
            Kind::Method,
            bit(E_L) | bit(E_O),
            N::Temp
        ));
    }

    #[test]
    fn nothing_is_admitted_without_a_caller() {
        for l in [BROAD, HEAP, HEAP_BLOCKS, OWNED, HEAP_OWNED, BORROWED] {
            assert!(!admits(l, Kind::Method, 0, N::Root), "{}", LEVER_NAMES[l]);
        }
        assert!(admits(PURE, Kind::Method, 0, N::Root));
    }

    fn push(recorder: &mut Recorder, frame: u32, mark: usize, epoch: u64) {
        let mut arena_start = [0; LEVERS];
        for (l, start) in arena_start.iter_mut().enumerate() {
            *start = recorder.current.arena_base[l] + recorder.current.arena[l].len();
        }
        recorder.current.records.push(Record {
            frame,
            generation: u64::from(frame),
            kind: Kind::Method,
            entry_steps: 0,
            mark,
            epoch,
            from: [NONE; BITS],
            arena_start,
        });
    }

    fn e_of(recorder: &mut Recorder, n: N, steps: u64) -> (u64, u64) {
        // Finishes the top record and reports the bits through the effects histogram's delta.
        let before = recorder.effects;
        recorder.finish_top(Some((n, 1)), steps);
        let changed = (0..32).find(|&e| recorder.effects[e] != before[e]);
        (changed.expect("an effects row changed") as u64, 0)
    }

    #[test]
    fn the_older_test_sets_a_suffix_and_never_ors_into_a_caller() {
        // ADR-029 A.2 (D79's third pass): two activations, marks 100 (outer) and 200 (inner).
        let mut r = Recorder::new();
        push(&mut r, 0, 100, 1);
        push(&mut r, 1, 200, 1);
        // An object below the outer mark: older for both.
        r.older(E_O, 50, 1);
        // An object between the marks: older for the inner alone (fresh for the outer).
        r.older(E_W, 150, 1);
        let (inner, _) = e_of(&mut r, N::Temp, 10);
        assert_eq!(inner as u8, bit(E_O) | bit(E_W));
        let (outer, _) = e_of(&mut r, N::Temp, 20);
        assert_eq!(
            outer as u8,
            bit(E_O),
            "the write of the object fresh for the outer"
        );
    }

    #[test]
    fn an_object_allocated_inside_the_extent_reads_fresh_for_that_activation() {
        // A fresh object has an address at or above the activation's mark: no bit on it, whatever
        // a callee reads of it (a callee's mark lies above the object: older for the callee).
        let mut r = Recorder::new();
        push(&mut r, 0, 100, 1);
        // The object allocated by the outer at 120, above its mark, read in a callee entered
        // later with mark 130.
        push(&mut r, 1, 130, 1);
        r.older(E_O, 120, 1);
        let (callee, _) = e_of(&mut r, N::Temp, 5);
        assert_eq!(callee as u8, bit(E_O), "older for the accessor");
        let (outer, _) = e_of(&mut r, N::Drop, 9);
        assert_eq!(outer as u8, 0, "fresh for the allocator (A.2's fresh test)");
    }

    #[test]
    fn a_collection_during_the_extent_reads_fresh_for_older_records() {
        // A.2: after a collection during an extent everything older reads fresh (over-admits).
        let mut r = Recorder::new();
        push(&mut r, 0, 100, 1);
        // The collection (epoch 2) happens, a new activation enters after it.
        push(&mut r, 1, 40, 2);
        // An access below both marks, under epoch 2: older for the new record only.
        r.older(E_O, 10, 2);
        let (inner, _) = e_of(&mut r, N::Temp, 3);
        assert_eq!(inner as u8, bit(E_O));
        let (outer, _) = e_of(&mut r, N::Temp, 7);
        assert_eq!(
            outer as u8, 0,
            "the record of the older cycle reads it fresh"
        );
    }

    #[test]
    fn l_s_and_g_are_set_on_every_activation() {
        let mut r = Recorder::new();
        push(&mut r, 0, 100, 1);
        push(&mut r, 1, 200, 1);
        r.event(E_L, 0);
        r.event(E_G, 0);
        let (inner, _) = e_of(&mut r, N::Temp, 3);
        assert_eq!(inner as u8, bit(E_L) | bit(E_G));
        let (outer, _) = e_of(&mut r, N::Temp, 7);
        assert_eq!(outer as u8, bit(E_L) | bit(E_G));
    }

    #[test]
    fn a_maximal_admitted_activation_covers_its_nested_ones() {
        // Two nested activations both admitted: F counts the outer's steps once.
        let mut r = Recorder::new();
        push(&mut r, 0, 100, 1);
        push(&mut r, 1, 200, 1);
        r.current.records[1].entry_steps = 3;
        // The inner returns with D = 5, admitted under broad.
        r.finish_top(Some((N::Temp, 7)), 8);
        // Not yet committed: the outer is the stack's bottom and still open.
        assert_eq!(r.levers[BROAD].f, 0);
        // The outer returns with D = 40, admitted: it covers the inner.
        r.finish_top(Some((N::Temp, 9)), 40);
        assert_eq!(r.levers[BROAD].f, 40, "the outer's D alone");
        assert_eq!(r.levers[BROAD].count, 1);
        // An inner admitted while the outer is not: the inner counts.
        let mut r = Recorder::new();
        push(&mut r, 0, 100, 1);
        push(&mut r, 1, 200, 1);
        r.current.records[1].entry_steps = 3;
        r.finish_top(Some((N::Temp, 7)), 8);
        r.finish_top(Some((N::Seen, 9)), 40);
        assert_eq!(
            r.levers[BROAD].f, 5,
            "the inner's D, the outer not admitted"
        );
    }

    #[test]
    fn the_d_distribution_has_three_buckets() {
        let mut t = LeverTotals::default();
        t.add(Entry {
            key: 0,
            d: 199,
            n: N::Temp,
        });
        t.add(Entry {
            key: 0,
            d: 200,
            n: N::Push,
        });
        t.add(Entry {
            key: 0,
            d: 2000,
            n: N::Push,
        });
        t.add(Entry {
            key: 0,
            d: 2001,
            n: N::Drop,
        });
        assert_eq!(t.buckets[0], (1, 199));
        assert_eq!(t.buckets[1], (2, 2200));
        assert_eq!(t.buckets[2], (1, 2001));
        assert_eq!(t.f, 199 + 200 + 2000 + 2001);
    }
}
