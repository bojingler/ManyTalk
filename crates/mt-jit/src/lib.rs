//! The JIT's baseline tier (ADR-036; the administrator's decisions D164 and D167): each method's
//! bytecodes become arm64 code by templates (A.1's T1, A.2's G1) that run on the interpreter's own
//! frame records and value stack, so that every exit is an interpreter frame at a `pc` (B.1).
//! Off by default (`--jit on|off`, `MANYTALK_JIT`; `mt-interp`'s `run_jit`), the `Plain` mode
//! alone (D.1), arm64 on macOS alone until slice J2.
//!
//! **What slice J1a builds** (ADR-036 F, the J1 row): the crate, the region (C.2, through
//! `mt-platform`'s [`CodeRegion`]), the entry into compiled code with its entry points and entry
//! tables, the exits and the re-entry (B.1), the polls with the masking rule and the quantum's
//! budget (B.3), ADR-002's access check inline with its misses exiting (B.4), every reference
//! store through the store site's helper (B.5), no oop in machine code (B.2), `locate`'s address
//! computation with its two checks (B.7), and the templates without sends: every `send`,
//! `superSend` and return exits to the interpreter, which executes it, and compiled code is
//! entered again at the next entry point. `sendSpecial`'s SmallInteger and identity fast paths
//! run inline, its other cases exit. `createBlock` is a helper call into the runtime. Slice J1b
//! adds the inline caches, linked frames and returns, the closures' activations and the region's
//! flush (A.4); J1c the oracle, the stresses, the gates and the readings.
//!
//! **Code per worker** (slice J1a; A.3's P1, its P2 J1b's): each worker's [`Jit`] compiles its own
//! code into the session's one [`Region`] (C.1), keeps its own code table and never runs another
//! worker's code, so no instruction stream meets code another thread wrote (B.6's `isb` comes
//! with J1b's shared table). A frame's code field (`Frame::jit_index`, `Frame::jit_flush`) names
//! an entry of the table whose flush count it carries; every table counts from a number no other
//! table uses, so a frame another worker ran last finds its index stale and is looked up afresh.
//!
//! **Where the `unsafe` lives** (B.10; ADR-007's amendment of slice WS-J1a): in this crate, the
//! entry into compiled code ([`Jit::run`]) and the `extern "C"` shim compiled code calls, which
//! turns the context's raw pointers back into references for the runtime's half — a safe trait,
//! [`Runtime`], which `mt-interp` implements without `unsafe` — besides `mt-core`'s stack type and
//! `mt-platform`'s executable memory. Each block has its `// SAFETY:` comment.
//!
//! **Memory safety does not rest on the runtime.** [`Jit::run`] enters code only where the top
//! frame is a method or block activation with the code's temporaries, standing at the entry's
//! `pc` with exactly the operand depth the code's static analysis gives there, after reserving the
//! value stack's room for the code's deepest point; compiled code reaches heap words only through
//! `locate`'s checks and `rt_slot`'s check of the slot — a reference whose format holds oops, the
//! slot within its size, every word up to it below the space's allocated top, whatever the word in
//! hand —, frame records and the value stack only within what that entry check vouches for. After
//! every call of the runtime the shim checks that it left the frame and its operands as the
//! contract says, reserves the value stack's room again (the runtime may have replaced its
//! storage) and takes the process's addresses and the heap's view afresh; the view borrows the heap
//! it names ([`View`]), so a runtime cannot hand over the addresses of a heap it does not hold.
//! What a safe runtime can still break is correctness — the answers —, never memory.
#![allow(unsafe_code)]

pub mod a64;
mod compile;
#[cfg(test)]
mod tests;

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use mt_core::Oop;
use mt_platform::CodeRegion;
use mt_process::{Frame, FrameKind, Process};

pub use compile::{CompileError, MethodInfo};
pub use mt_platform::Refused;

/// An instruction left to the interpreter (a send, a return, the instructions of A.5's "always"
/// row and the ones J1a leaves to it): the interpreter executes it, then compiled code is entered
/// again at the next entry point.
pub const EXIT_STEP_INSTR: u32 = 1;
/// A check's miss (B.4's barrier, a slot's bounds, a refused store): the interpreter executes the
/// instruction again, refilling the authority caches or raising what it raises.
pub const EXIT_STEP_MISS: u32 = 2;
/// Attention or a deliverable cancellation request at a poll (B.3): the interpreter's step yields
/// or delivers.
pub const EXIT_STEP_POLL: u32 = 3;
/// `sendSpecial`'s case without a fast path: the interpreter sends.
pub const EXIT_STEP_SEND: u32 = 4;
/// A non-Boolean at a conditional jump: the interpreter sends `mustBeBoolean`.
pub const EXIT_STEP_BOOL: u32 = 5;
/// The quantum's budget spent at a poll (B.3): the process yields.
pub const EXIT_BUDGET: u32 = 6;
/// The exit stress at an entry point (B.1): `run_jit` enters again at the same `pc`, past it.
pub const EXIT_STRESS: u32 = 7;
/// A helper's step that ends the run (an error), kept by the runtime.
pub const EXIT_RESULT: u32 = 8;
/// `locate`'s checks failed (B.7): an oop outside the heap, a fatal error as the interpreter's
/// `locate` makes it.
pub const EXIT_FATAL: u32 = 9;
/// The number of exit causes (the counts' length).
pub const EXIT_CAUSES: usize = 10;

/// The causes' names, for reports.
pub const EXIT_NAMES: [&str; EXIT_CAUSES] = [
    "none",
    "step_instr",
    "step_miss",
    "step_poll",
    "step_send",
    "step_bool",
    "budget",
    "stress",
    "result",
    "fatal",
];

/// Whether an exit asks the interpreter to execute the instruction at the frame's `pc` next.
pub fn exit_steps(cause: u32) -> bool {
    (EXIT_STEP_INSTR..=EXIT_STEP_BOOL).contains(&cause)
}

/// The region's size: 64 MiB of address space (C.1's judgement), committed by the system as it is
/// touched.
pub const REGION_BYTES: usize = 64 << 20;

/// The session's code region (C.1): one `MAP_JIT` mapping on macOS on arm64, appended to under a
/// lock by every worker's [`Jit`], never written once published, holding the trampoline every
/// entry goes through. Shared by the workers (`Arc`), dropped after the last of them.
pub struct Region {
    code: Mutex<CodeRegion>,
    trampoline: usize,
    exit: usize,
}

impl Region {
    /// The session's region with its trampoline; [`Refused`] where the system gives no executable
    /// memory (C.1: the session then runs interpreted, with one notice).
    pub fn new() -> Result<Arc<Region>, Refused> {
        let region = CodeRegion::new(REGION_BYTES)?;
        let mut region = Region {
            code: Mutex::new(region),
            trampoline: 0,
            exit: 0,
        };
        let (bytes, exit_at) = compile::trampoline();
        let at = region
            .append(&bytes)
            .ok_or_else(|| Refused("no room for the trampoline".to_string()))?;
        region.trampoline = at;
        region.exit = at + exit_at;
        Ok(Arc::new(region))
    }

    /// Appends `bytes` (whole instructions) at the next 16-byte boundary above the published part
    /// and publishes them: their address, or `None` when the region is full.
    fn append(&self, bytes: &[u8]) -> Option<usize> {
        let mut code = self.code.lock().unwrap_or_else(PoisonError::into_inner);
        let at = code.published().next_multiple_of(16);
        code.write(at, bytes).ok()?;
        code.publish(at + bytes.len()).ok()?;
        Some(code.base() + at)
    }

    /// The bytes published so far, the trampoline's included.
    pub fn used(&self) -> usize {
        self.code
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .published()
    }
}

impl std::fmt::Debug for Region {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Region")
            .field("used", &self.used())
            .finish()
    }
}

/// What compiled code reads of the runtime, taken again at every entry and after every helper call
/// (each a point at which a collection may run, B.2): the heap's view — the worker's attention
/// word and the space table (B.3, B.7) — and the constants, `nil`, `true` and `false`, which a
/// collection may move. The heap's view borrows the heap (`'h`), so a runtime can hand over only
/// the view of a heap it holds; it is taken again after every call of the runtime, so compiled
/// code never runs on the addresses of a heap the runtime let go of.
#[derive(Clone, Copy, Debug)]
pub struct View<'h> {
    /// The worker's heap, as compiled code reads it.
    pub heap: mt_heap::JitView<'h>,
    /// `nil`.
    pub nil: Oop,
    /// `true`.
    pub true_object: Oop,
    /// `false`.
    pub false_object: Oop,
}

/// The runtime's half (B.10): what compiled code asks of the interpreter, which `mt-interp`
/// implements in safe code over its interpreter, heap and process. This crate's shims call it
/// with the value stack's length written back and the process's steps synchronised, and read the
/// stacks again afterwards.
pub trait Runtime {
    /// What compiled code reads of the runtime now ([`View`]); `None` where the heap gives
    /// compiled code no view (Windows' reservation arm, slice J2's), and no code is entered.
    fn view(&mut self) -> Option<View<'_>>;

    /// `createBlock` of block literal `literal` in the top frame, its closure pushed, as the
    /// interpreter's instruction makes it (a point at which a collection may run): `true` to go
    /// on; `false` when it failed and the runtime kept the step that ends the run
    /// ([`EXIT_RESULT`]). The frames and the operands below the closure stay as they were.
    fn create_block(&mut self, process: &mut Process, literal: u32) -> bool;
}

/// A place compiled code may be entered at (B.1): an entry point of one compiled method or block
/// at one `pc`, as [`Jit::entry`] answers it; only this crate makes one.
#[derive(Clone, Copy, Debug)]
pub struct EntryPoint {
    address: usize,
    pc: u32,
    depth: u32,
    num_temps: u16,
    reserve: u32,
    table: u32,
}

/// An entry point of compiled code: the `pc`, the code's address there and past its stress exit,
/// and the operand depth the code's analysis gives there.
#[derive(Clone, Copy, Debug)]
struct EntryRecord {
    pc: u32,
    entry: usize,
    resume: usize,
    depth: u32,
}

/// A compiled method or block.
#[derive(Clone, Debug)]
struct Compiled {
    /// Entry points, sorted by `pc` (B.1).
    entries: Vec<EntryRecord>,
    /// The temporaries the code was compiled for.
    num_temps: u16,
    /// The deepest operand depth the code reaches.
    max_depth: u32,
}

/// What a code-table entry holds.
#[derive(Clone, Debug)]
enum State {
    /// Not compiled yet.
    Uncompiled,
    /// Refused for good: the method runs interpreted.
    Refused,
    /// Compiled.
    Compiled(Compiled),
}

/// One entry of a worker's code table: a method or block by its identity hash (H1, stable across
/// moves: ADR-001), its code when compiled. The runtime keeps the entry's oop beside, at the same
/// index, in its traced roots (B.2).
#[derive(Clone, Debug)]
struct CodeEntry {
    hash: u32,
    state: State,
}

/// The counts a report gives (ADR-036 E.5's "read beside"): code compiled, exits by cause.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    /// Methods and blocks compiled.
    pub compiled: u64,
    /// Compilations refused (the method runs interpreted).
    pub refused: u64,
    /// The compiled methods' bytecodes, in bytes.
    pub bytecode_bytes: u64,
    /// Their code, in bytes.
    pub code_bytes: u64,
    /// The time spent compiling, in nanoseconds.
    pub compile_ns: u64,
    /// Entries into compiled code.
    pub entries: u64,
    /// Entries refused by [`Jit::run`]'s check (the frame not as the code expects).
    pub not_entered: u64,
    /// Interpreter steps `run_jit` executed between entries (counted by the runtime).
    pub interpreted: u64,
    /// Exits by cause.
    pub exits: [u64; EXIT_CAUSES],
}

impl Stats {
    /// Adds `other` into `self`.
    pub fn add(&mut self, other: &Stats) {
        self.compiled += other.compiled;
        self.refused += other.refused;
        self.bytecode_bytes += other.bytecode_bytes;
        self.code_bytes += other.code_bytes;
        self.compile_ns += other.compile_ns;
        self.entries += other.entries;
        self.not_entered += other.not_entered;
        self.interpreted += other.interpreted;
        for (a, b) in self.exits.iter_mut().zip(other.exits.iter()) {
            *a += b;
        }
    }

    /// The exits of every cause.
    pub fn total_exits(&self) -> u64 {
        self.exits.iter().sum()
    }
}

/// The flush counts the tables take: every table, and every flush of one (J1b), a number no other
/// table holds, never 0 (a frame's "not looked up").
static FLUSH_COUNTS: AtomicU32 = AtomicU32::new(1);

fn next_flush_count() -> u32 {
    loop {
        let n = FLUSH_COUNTS.fetch_add(1, Ordering::Relaxed);
        if n != 0 {
            return n;
        }
    }
}

/// A worker's JIT: its code table, its counts, and the session's region its code goes into.
pub struct Jit {
    region: Arc<Region>,
    entries: Vec<CodeEntry>,
    /// Open addressing over `entries` by identity hash: index + 1, 0 empty.
    index: Vec<u32>,
    flush: u32,
    stress: bool,
    full: bool,
    stats: Stats,
}

impl std::fmt::Debug for Jit {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Jit")
            .field("entries", &self.entries.len())
            .field("flush", &self.flush)
            .field("stress", &self.stress)
            .finish()
    }
}

impl Jit {
    /// A worker's JIT over the session's region; `stress` compiles B.1's exit stress into its code
    /// (every entry point exits once before it runs).
    pub fn new(region: Arc<Region>, stress: bool) -> Jit {
        Jit {
            region,
            entries: Vec::new(),
            index: vec![0; 1 << 10],
            flush: next_flush_count(),
            stress,
            full: false,
            stats: Stats::default(),
        }
    }

    /// The table's flush count, which a frame's code field carries beside the index.
    pub fn flush_count(&self) -> u32 {
        self.flush
    }

    /// Whether code is compiled with the exit stress.
    pub fn stress(&self) -> bool {
        self.stress
    }

    /// The entries in the table.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether the table is empty.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    fn slot_of(&self, hash: u32) -> usize {
        (hash as usize).wrapping_mul(0x9E37_79B9) & (self.index.len() - 1)
    }

    /// The entry indexed by `hash` that `is_it` accepts (the runtime compares the oops it keeps at
    /// the entry's index).
    pub fn lookup(&self, hash: u32, is_it: impl Fn(u32) -> bool) -> Option<u32> {
        let mask = self.index.len() - 1;
        let mut i = self.slot_of(hash);
        loop {
            let e = self.index[i];
            if e == 0 {
                return None;
            }
            let idx = e - 1;
            if self.entries[idx as usize].hash == hash && is_it(idx) {
                return Some(idx);
            }
            i = (i + 1) & mask;
        }
    }

    /// Adds an entry for a method or block of identity hash `hash`: its index, at which the
    /// runtime records its oop; `None` once the region is full (no entry is added then, so that
    /// the table holds no method it cannot compile: A.4's flush is slice J1b's).
    pub fn add(&mut self, hash: u32) -> Option<u32> {
        if self.full {
            return None;
        }
        let idx = u32::try_from(self.entries.len()).ok()?;
        self.entries.push(CodeEntry {
            hash,
            state: State::Uncompiled,
        });
        if self.entries.len() * 2 > self.index.len() {
            self.index = vec![0; self.index.len() * 2];
            for k in 0..self.entries.len() {
                self.insert(self.entries[k].hash, k as u32);
            }
        } else {
            self.insert(hash, idx);
        }
        Some(idx)
    }

    fn insert(&mut self, hash: u32, idx: u32) {
        let mask = self.index.len() - 1;
        let mut i = self.slot_of(hash);
        while self.index[i] != 0 {
            i = (i + 1) & mask;
        }
        self.index[i] = idx + 1;
    }

    /// Whether entry `idx` waits for its compilation.
    pub fn uncompiled(&self, idx: u32) -> bool {
        matches!(self.entries[idx as usize].state, State::Uncompiled)
    }

    /// Whether entry `idx` was refused (it runs interpreted).
    pub fn refused(&self, idx: u32) -> bool {
        matches!(self.entries[idx as usize].state, State::Refused)
    }

    /// Refuses entry `idx` for good without compiling it (its method could not be read): it runs
    /// interpreted.
    pub fn refuse(&mut self, idx: u32) {
        self.stats.refused += 1;
        self.entries[idx as usize].state = State::Refused;
    }

    /// Compiles entry `idx` from `info` (A.4: at its first activation): `Err` when its bytecodes
    /// cannot be compiled or the region is full, the entry then refused for good.
    pub fn compile(&mut self, idx: u32, info: &MethodInfo<'_>) -> Result<(), CompileError> {
        let started = std::time::Instant::now();
        let result = compile::compile(info, self.stress, self.region.exit, helper_addresses())
            .and_then(|out| {
                let base = self
                    .region
                    .append(&out.bytes)
                    .ok_or(CompileError::RegionFull)?;
                Ok((out, base))
            });
        self.stats.compile_ns += u64::try_from(started.elapsed().as_nanos()).unwrap_or(u64::MAX);
        let entry = &mut self.entries[idx as usize];
        match result {
            Ok((out, base)) => {
                self.stats.compiled += 1;
                self.stats.bytecode_bytes += info.bytecodes.len() as u64;
                self.stats.code_bytes += out.bytes.len() as u64;
                entry.state = State::Compiled(Compiled {
                    entries: out
                        .entries
                        .iter()
                        .map(|e| EntryRecord {
                            pc: e.pc,
                            entry: base + e.entry as usize,
                            resume: base + e.resume as usize,
                            depth: e.depth,
                        })
                        .collect(),
                    num_temps: info.num_temps,
                    max_depth: out.max_depth,
                });
                Ok(())
            }
            Err(e) => {
                if e == CompileError::RegionFull {
                    self.full = true;
                }
                self.stats.refused += 1;
                entry.state = State::Refused;
                Err(e)
            }
        }
    }

    /// The entry point of entry `idx`'s code at `pc`, if `pc` is one (B.1); with `resume`, past
    /// the exit stress's exit there (the re-entry after [`EXIT_STRESS`]).
    pub fn entry(&self, idx: u32, pc: u32, resume: bool) -> Option<EntryPoint> {
        let State::Compiled(code) = &self.entries.get(idx as usize)?.state else {
            return None;
        };
        let k = code.entries.binary_search_by_key(&pc, |e| e.pc).ok()?;
        let e = code.entries[k];
        Some(EntryPoint {
            address: if resume { e.resume } else { e.entry },
            pc,
            depth: e.depth,
            num_temps: code.num_temps,
            reserve: code.max_depth + 1,
            table: self.flush,
        })
    }

    /// This worker's counts.
    pub fn stats(&self) -> &Stats {
        &self.stats
    }

    /// This worker's counts, mutably (the runtime counts its interpreted steps there).
    pub fn stats_mut(&mut self) -> &mut Stats {
        &mut self.stats
    }

    /// Takes this worker's counts, leaving zeros.
    pub fn take_stats(&mut self) -> Stats {
        std::mem::take(&mut self.stats)
    }

    /// Enters compiled code at `at` for `process` with `budget` steps of its quantum (B.1, B.3):
    /// the exit's cause and the steps compiled code charged, already added to `Process.steps`;
    /// `None`, entering nothing, when the top frame is not as the code expects there (a method or
    /// block activation with the code's temporaries at the entry's `pc` and operand depth) or the
    /// runtime gives no view.
    pub fn run(
        &mut self,
        process: &mut Process,
        rt: &mut dyn Runtime,
        at: EntryPoint,
        budget: i64,
    ) -> Option<(u32, i64)> {
        let top = process.frames.last().copied();
        let fits = at.table == self.flush
            && top.is_some_and(|f| {
                matches!(f.kind, FrameKind::Method | FrameKind::Block)
                    && f.num_temps == at.num_temps
                    && f.pc == at.pc
                    && process.stack.len()
                        == f.base as usize + usize::from(f.num_temps) + at.depth as usize
            });
        if !fits {
            self.stats.not_entered += 1;
            return None;
        }
        let view = rt.view()?;
        self.stats.entries += 1;
        // The room the code's deepest point needs above the entry's operands (the code checks no
        // capacity of its own).
        process.stack.reserve(at.reserve as usize);
        let mut ctx = Ctx::new(budget);
        ctx.reserve = at.reserve as usize;
        ctx.lend(process);
        ctx.take(&view);
        ctx.process = std::ptr::from_mut(process);
        // SAFETY: only the trait object's lifetime is erased; the pointer is used by the shim
        // while compiled code runs below, inside this call, while `rt` stays borrowed by it.
        ctx.rt = unsafe {
            std::mem::transmute::<*mut (dyn Runtime + '_), *mut (dyn Runtime + 'static)>(
                std::ptr::from_mut(rt),
            )
        };
        let trampoline = self.region.trampoline;
        // SAFETY: `trampoline` is the trampoline compiled into the session's region and published
        // (written with the thread's protection off, then made coherent) when the region was made,
        // and the region outlives this call (`self.region`); it follows the C calling convention,
        // saves and restores the callee-saved registers, keeps the stack pointer 16-aligned and
        // returns once, with the exit's cause. `at.address` is an entry point this table's code
        // published (`at.table` is this table's flush count, which no other table holds). What
        // the code touches: the top frame record (`ctx.frame_top`, inside the frame stack's
        // storage), the value stack within its capacity — the entry check above vouches that the
        // stack holds the frame's temporaries and exactly the operands the code's analysis gives
        // at this `pc`, and the reserve gives room for its deepest point, reserved again by the
        // shim after every call of the runtime — and its header's length, which it writes back (≤
        // capacity, every element below written as a word, which any `Oop` is); heap words through
        // `locate`'s checks and a slot's bounds; the words the view and `ctx.lend` name (the
        // attention word, the space table, the process's mask depth, request word and tag sets):
        // the process's taken from `process`, borrowed by this call, and the heap's from a view
        // that borrowed a heap the runtime holds, both taken again after every call of the
        // runtime, the only code that runs between. `process` and `rt` are not used between here
        // and the return but through `ctx`'s pointers, by the shim.
        let cause = unsafe {
            let enter: unsafe extern "C" fn(*mut Ctx, usize) -> u64 = std::mem::transmute::<
                usize,
                unsafe extern "C" fn(*mut Ctx, usize) -> u64,
            >(trampoline);
            enter(&raw mut ctx, at.address)
        } as u32;
        ctx.sync(process);
        assert!(
            process.stack.len() <= process.stack.capacity(),
            "compiled code left the value stack past its capacity"
        );
        let consumed = budget - ctx.budget;
        if let Some(count) = self.stats.exits.get_mut(cause as usize) {
            *count += 1;
        }
        Some((cause, consumed))
    }
}

/// The context compiled code runs with (B.10), its address in `x19`: the value stack's header,
/// the top frame record, the quantum's budget and the words compiled code reads, then the Rust
/// side's pointers for the shim. Built at every entry, refreshed after every helper call.
#[repr(C)]
pub(crate) struct Ctx {
    /// `Process.stack`'s header (`mt_core::Stack`): compiled code reads its base and length and
    /// writes the length back at every exit and before every helper call.
    pub(crate) stack: usize,
    /// The top frame record's address (or `empty`'s when a helper left no frame).
    pub(crate) frame_top: usize,
    /// The quantum's budget left (B.3), charged by compiled code.
    pub(crate) budget: i64,
    /// The worker's attention word's address (an `AtomicU32`; ADR-011 A.2).
    pub(crate) attention: usize,
    /// `nil`.
    pub(crate) nil: u64,
    /// `true` (beside `false_object`: one paired load).
    pub(crate) true_object: u64,
    /// `false`.
    pub(crate) false_object: u64,
    /// The process's cancellation mask depth's address (a `u32`; §8.2).
    pub(crate) mask_depth: usize,
    /// The process's cancellation request word's address (an `AtomicBool`).
    pub(crate) request: usize,
    /// The process's read tag set's address (`AuthorityContext::cache_rd`, `u32`s; ADR-002).
    pub(crate) cache_rd: usize,
    /// The process's write tag set's address (`AuthorityContext::cache_wr`).
    pub(crate) cache_wr: usize,
    /// `locate`'s base: the first space's virtual base (B.7).
    pub(crate) space_base: u64,
    /// Per space: the words' address and the bump pointer's address.
    pub(crate) spaces: [[usize; 2]; 4],
    /// The budget at the last synchronisation of `Process.steps`.
    synced_budget: i64,
    /// The room the entry reserved above the value stack's length (the code's deepest point
    /// above the entry's operands), reserved again after every call of the runtime.
    reserve: usize,
    /// The record `frame_top` names when a helper left no frame: compiled code's reload reads it
    /// harmlessly before it exits on the helper's answer.
    empty: Frame,
    process: *mut Process,
    rt: *mut (dyn Runtime + 'static),
}

/// A runtime that is never called: the context's placeholder before the entry fills it in.
struct Unset;

impl Runtime for Unset {
    fn view(&mut self) -> Option<View<'_>> {
        None
    }

    fn create_block(&mut self, _: &mut Process, _: u32) -> bool {
        false
    }
}

impl Ctx {
    fn new(budget: i64) -> Ctx {
        Ctx {
            stack: 0,
            frame_top: 0,
            budget,
            attention: 0,
            nil: 0,
            true_object: 0,
            false_object: 0,
            mask_depth: 0,
            request: 0,
            cache_rd: 0,
            cache_wr: 0,
            space_base: 0,
            spaces: [[0; 2]; 4],
            synced_budget: budget,
            reserve: 0,
            empty: Frame::new(FrameKind::Method, Oop::NULL, 0, 0, Oop::NULL),
            process: std::ptr::null_mut(),
            rt: std::ptr::null_mut::<Unset>() as *mut (dyn Runtime + 'static),
        }
    }

    /// The process's addresses compiled code reads, taken by safe code from `process` (B.10).
    fn lend(&mut self, process: &mut Process) {
        self.stack = std::ptr::from_mut(&mut process.stack) as usize;
        self.frame_top = match process.frames.last_mut() {
            Some(top) => std::ptr::from_mut(top) as usize,
            None => std::ptr::from_ref(&self.empty) as usize,
        };
        self.mask_depth = std::ptr::from_ref(&process.cancel.mask_depth) as usize;
        self.request = std::ptr::from_ref(process.cancel.request_word()) as usize;
        self.cache_rd = process.authority.cache_rd.as_ptr() as usize;
        self.cache_wr = process.authority.cache_wr.as_ptr() as usize;
    }

    /// The runtime's words compiled code reads.
    fn take(&mut self, view: &View<'_>) {
        self.attention = view.heap.attention();
        self.nil = view.nil.raw();
        self.true_object = view.true_object.raw();
        self.false_object = view.false_object.raw();
        self.space_base = view.heap.base();
        self.spaces = view.heap.spaces();
    }

    /// Adds the steps compiled code charged since the last synchronisation to `Process.steps`.
    fn sync(&mut self, process: &mut Process) {
        let charged = self.synced_budget - self.budget;
        process.steps = process.steps.wrapping_add(charged as u64);
        self.synced_budget = self.budget;
    }
}

/// The helpers' addresses, which compiled code calls.
#[derive(Clone, Copy)]
pub(crate) struct Helpers {
    pub(crate) create_block: usize,
}

fn helper_addresses() -> Helpers {
    Helpers {
        create_block: helper_create_block as *const () as usize,
    }
}

/// `createBlock`'s helper (A.5): the runtime's `create_block`, a point at which a collection may
/// run. `0` to go on, [`EXIT_RESULT`] when the runtime kept the step that ends the run. `depth` is
/// the operand depth compiled code expects after the closure's push, checked.
///
/// # Safety
///
/// Called by compiled code alone, with the context of the [`Jit::run`] call that runs it on this
/// thread; compiled code has written the value stack's length and the budget into it and holds no
/// reference to anything the context points at.
unsafe extern "C" fn helper_create_block(ctx: *mut Ctx, literal: u64, depth: u64) -> u64 {
    // SAFETY: the function's contract: `ctx` is the live context of the running `Jit::run` call,
    // which is suspended in compiled code below this call; nothing else refers to it now.
    let ctx = unsafe { &mut *ctx };
    // SAFETY: `ctx.process` and `ctx.rt` point at the distinct values `Jit::run` borrowed for
    // this entry, which it does not use until compiled code returns to it; the references made
    // here end before this function returns into compiled code.
    let (process, rt) = unsafe { (&mut *ctx.process, &mut *ctx.rt) };
    ctx.sync(process);
    let frames = process.frames.len();
    let before = process.frames.last().map(|f| (f.base, f.num_temps, f.kind));
    let done = rt.create_block(process, literal as u32);
    if !done {
        ctx.lend(process);
        return u64::from(EXIT_RESULT);
    }
    // The contract compiled code goes on under: the same frame on top, its operands as compiled
    // code counts them. Not its method: a collection inside the call moves it, and the frame's
    // `code` follows (compiled code checks every word it reads of the method in any case).
    let after = process.frames.last().map(|f| (f.base, f.num_temps, f.kind));
    let expected = before.map_or(0, |(base, temps, _)| {
        base as usize + usize::from(temps) + depth as usize
    });
    assert!(
        process.frames.len() == frames && after == before && process.stack.len() == expected,
        "the runtime's create_block left the frame or its operands otherwise than the JIT's \
         contract says (ADR-036 B.10)"
    );
    // The value stack's room again: the runtime may have replaced its storage (a clone's capacity
    // is its length), and compiled code checks no capacity of its own. One compare where the room
    // is there.
    process.stack.reserve(ctx.reserve);
    ctx.lend(process);
    match rt.view() {
        Some(view) => ctx.take(&view),
        // A runtime that gives no view now: compiled code exits at once, reading no heap word.
        None => return u64::from(EXIT_RESULT),
    }
    0
}
