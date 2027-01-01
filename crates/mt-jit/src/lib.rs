//! The JIT's baseline tier (ADR-036; the administrator's decisions D164 and D167): each method's
//! bytecodes become arm64 or x86-64 code by templates (A.1's T1, A.2's G1) that run on the
//! interpreter's own frame records and value stack, so that every exit is an interpreter frame at
//! a `pc` (B.1). On by default under the parallel executor since slice WS-J5a, off under the
//! reference executor (`--jit on|off`, `MANYTALK_JIT`; `mt-interp`'s `run_jit`), the `Plain` mode
//! (D.1) and — since slices WS-J3b1 and WS-J3b2 — the `InAttempt` mode (D.3), on
//! macOS on arm64 and — since slice WS-J2a — Windows on x86-64.
//!
//! **What slice J1a built** (ADR-036 F, the J1 row): the crate, the region (C.2, through
//! `mt-platform`'s [`CodeRegion`]), the entry into compiled code with its entry points and entry
//! tables, the exits and the re-entry (B.1), the polls with the masking rule and the quantum's
//! budget (B.3), ADR-002's access check inline with its misses exiting (B.4), every reference
//! store through the store site's helper (B.5), no oop in machine code (B.2), `locate`'s address
//! computation with its two checks (B.7), `sendSpecial`'s SmallInteger and identity fast paths,
//! `createBlock` as a helper call into the runtime.
//!
//! **What slice J1b adds** (F's J1b): compiled sends and returns, inline caches, the closures'
//! activations, code shared across workers and the region's flush (A.4).
//!
//! - *Sends* (A.5): the poll, then the worker's inline cache of the site (B.6) — a hit pushes the
//!   callee's frame record in compiled code and jumps to its code —, else a helper call into the
//!   runtime, which sends as the interpreter's instruction does ([`Runtime::send`]) and answers
//!   how it went: compiled code goes on after a primitive, enters the code of a frame the send
//!   pushed (a method, a block a primitive activated, a marker method), or exits.
//! - *Returns*: the frame popped, the value stored in the receiver's slot and a jump to the
//!   caller's continuation, found in this worker's own table of continuations by the send site the
//!   caller's frame names — never an address read from a frame record —; an exit wherever the
//!   interpreter's return does more (a marker, a handler list not empty, a caller without
//!   compiled code).
//! - *Code shared across workers* (A.3's P2): one [`Region`] holds the session's code and its code
//!   table; methods are compiled once, under the table's lock, whose release and acquire order
//!   the code's publication (B.6), and each worker's [`Jit`] mirrors the records it uses; a
//!   worker's instruction stream is synchronised (`isb`) before its first jump into code of a
//!   generation it has not run. Inline caches stay per worker, as data that holds no oop.
//! - *The flush* (A.4): when the region's budget or its table is full, the next turn of `run_jit`
//!   flushes the region whole in a world stop ([`Region::flush`]): the table emptied, the flush
//!   count advanced — every frame's code field and every worker's caches go stale —, the code's
//!   space taken back once no worker executes compiled code.
//!
//! **What slice WS-K80 adds** (the size audit's F9; the administrator's decision D185): a full
//! region compiles nothing more — its code runs on, every method without code runs interpreted,
//! the workers noting what they found absent or refused so that no step takes the table's lock —
//! and decides in a world stop with the census of its code ([`Region::decide`]): mostly dead
//! ([`DEAD_SHARE`]), it is flushed at once; else, below its limit, where the misses — activations
//! of methods it refused, recompilations — show that its working set does not fit
//! ([`GROW_SHARE`]), it doubles, nothing moving ([`Region::growing`]: the limit's address space
//! reserved up front); else it is flushed only once the JIT's quanta ran
//! [`PAYBACK_STEPS_PER_BYTE`] steps for every byte of code compiled since the last flush (the
//! payback rule), deciding again meanwhile ([`RECHECK_STEPS_PER_BYTE`]). A working set past the
//! region no longer recompiles everything at each pass. Under the exit stress the region flushes
//! at once, as before, and never grows. The workers count their quanta's steps and add them to
//! the region's count in batches ([`Jit::count_steps`]); compiled code is unchanged.
//!
//! **What slice WS-J2a adds** (F's J2, its first part): the x86-64 half — the encoder ([`x64`],
//! its golden encodings and listing checked against the system's assembler), the templates for
//! Microsoft's x64 convention on the analysis both architectures share (an x86-64 build compiles
//! with them), Windows' dual-mapped region (`mt-platform`'s [`CodeRegion`]) and the heap's view of
//! its reservation arm (B.7). B.6's synchronisation is `cpuid` on x86-64 where arm64 executes
//! `isb` (the context's and the `Jit`'s `isb` flags ask for either); helpers are entered by jumps
//! and return by jumps, so that every `call` is paired with its `ret` (C.3's CET note).
//!
//! **What slice WS-J3b1 adds** (F's J3, D.3): the `InAttempt` mode compiled on arm64, a method
//! compiled once per mode it runs in ([`CodeMode`]). The mode is part of the code's identity — a
//! code-table entry is a method in one mode, each mode with its own index ([`Jit::find_or_add`])
//! — and of every stamp compiled code trusts: a frame's code field and the context's flush word
//! carry [`MODE_BIT`] for `InAttempt` code, so that the compiled send's stamp and the compiled
//! return's check of its caller (B.10) never join code of two modes. A run ([`Jit::run`]) is one
//! mode; in debug builds every entry and every helper's return into compiled code asserts that
//! the process's `txn` agrees with the code's mode.
//!
//! **What slice WS-J3b2 adds** (F's J3, D.3): the same `InAttempt` templates on x86-64 — the
//! three code-epoch compares, the window's inline test and the store helper's call —, so that
//! both architectures compile both modes and an attempt runs compiled code wherever the JIT runs.
//!
//! **Where the `unsafe` lives** (B.10; ADR-007's amendment of slice WS-J1a): in this crate, the
//! entry into compiled code ([`Jit::run`]) and the `extern "C"` shims compiled code calls, which
//! turn the context's raw pointers back into references for the runtime's half — a safe trait,
//! [`Runtime`], which `mt-interp` implements without `unsafe` —, and the flush's rewind of the
//! region; besides `mt-core`'s stack type and `mt-platform`'s executable memory. Each block has
//! its `// SAFETY:` comment.
//!
//! **Memory safety does not rest on the runtime.** Compiled code is entered only where the top
//! frame is a method or block activation with the code's temporaries, standing at the entry's
//! `pc` with exactly the operand depth the code's static analysis gives there, after reserving the
//! value stack's room for the code's deepest point ([`Jit::run`]; the send helper's entry into a
//! callee checks the same); compiled code reaches heap words only through `locate`'s checks and
//! `rt_slot`'s check of the slot, frame records and the value stack only within what those checks
//! and its own capacity checks vouch for, and jumps only to addresses of this crate's own tables
//! (the code table's records, the worker's inline caches and continuations). After every call of
//! the runtime the shim checks what the runtime left, reserves the value stack's room again and
//! takes the process's addresses and the heap's view afresh, leaving compiled code — the run's end
//! kept — when the region was flushed meanwhile or the JIT the runtime was lent is no longer of
//! the context's flush count. The flush takes the code's space back only once every worker's flag
//! says it executes no compiled code, read after the flush count advanced; a worker that comes
//! back into compiled code reads the count and enters no code of an older one, nor returns from a
//! helper into it. What a safe runtime can still break is correctness — the answers —, never
//! memory.
#![allow(unsafe_code)]

pub mod a64;
mod compile;
mod compile_x64;
pub mod x64;

// The templates a build runs (ADR-036's notes of slice WS-J2a): x86-64's on x86-64, arm64's
// elsewhere; both compile, and are tested as bytes, on every system.
#[cfg(not(target_arch = "x86_64"))]
use compile as templates;
#[cfg(target_arch = "x86_64")]
use compile_x64 as templates;
#[cfg(test)]
mod tests;

use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};

use mt_core::Oop;
use mt_platform::CodeRegion;
use mt_process::{Frame, FrameKind, Marker, Process};

pub use compile::{CompileError, MethodInfo};
pub use mt_platform::Refused;

/// An instruction left to the interpreter (A.5's `storeGlobal`, `createBlock` with copied values,
/// an index the method does not have, unreached code): the interpreter executes it, then compiled
/// code is entered again at the next entry point.
pub const EXIT_STEP_INSTR: u32 = 1;
/// A check's miss (B.4's barrier, a slot's bounds, a refused store): the interpreter executes the
/// instruction again, refilling the authority caches or raising what it raises.
pub const EXIT_STEP_MISS: u32 = 2;
/// Attention or a deliverable cancellation request at a poll (B.3): the interpreter's step yields
/// or delivers.
pub const EXIT_STEP_POLL: u32 = 3;
/// A send left to the interpreter (a selector index the method does not have).
pub const EXIT_STEP_SEND: u32 = 4;
/// A non-Boolean at a conditional jump: the interpreter sends `mustBeBoolean`.
pub const EXIT_STEP_BOOL: u32 = 5;
/// A return compiled code does not link (B.1): a marker, a handler list not empty, a caller
/// without compiled code or without its continuation in this worker's table.
pub const EXIT_STEP_RETURN: u32 = 6;
/// `returnNonLocal` (A.5: always the unwinder's).
pub const EXIT_STEP_NONLOCAL: u32 = 7;
/// `pushThisContext` (A.5: always the interpreter's `materialise`).
pub const EXIT_STEP_CONTEXT: u32 = 8;
/// `storeGlobal`, `popStoreGlobal` (A.5: always the interpreter's boundary validation).
pub const EXIT_STEP_STORE: u32 = 9;
/// The quantum's budget spent at a poll (B.3): the process yields.
pub const EXIT_BUDGET: u32 = 10;
/// The exit stress at an entry point (B.1): `run_jit` enters again at the same `pc`, past it.
pub const EXIT_STRESS: u32 = 11;
/// A helper's step that ends the run (an error, a park, a mode switch, …), kept by the runtime.
pub const EXIT_RESULT: u32 = 12;
/// `locate`'s checks failed (B.7): an oop outside the heap, a fatal error as the interpreter's
/// `locate` makes it.
pub const EXIT_FATAL: u32 = 13;
/// The frames as a helper left them, for `run_jit` to look at again without a step: a send that
/// pushed a native frame, a callee without compiled code, a frame compiled code may not enter.
pub const EXIT_REENTER: u32 = 14;
/// The region was flushed while a helper ran: the helper trampoline left compiled code without
/// returning into it, and `run_jit` looks at the frames again.
pub const EXIT_FLUSHED: u32 = 15;
/// The number of exit causes (the counts' length).
pub const EXIT_CAUSES: usize = 16;

/// The causes' names, for reports.
pub const EXIT_NAMES: [&str; EXIT_CAUSES] = [
    "none",
    "step_instr",
    "step_miss",
    "step_poll",
    "step_send",
    "step_bool",
    "step_return",
    "step_nonlocal",
    "step_context",
    "step_store",
    "budget",
    "stress",
    "result",
    "fatal",
    "reenter",
    "flushed",
];

/// Whether an exit asks the interpreter to execute the instruction at the frame's `pc` next.
pub fn exit_steps(cause: u32) -> bool {
    (EXIT_STEP_INSTR..=EXIT_STEP_STORE).contains(&cause)
}

/// The region's first size (C.1's judgement): 64 MiB of code, committed by the system as it is
/// touched (on Windows since slice WS-K80 as the region grows); a region of the test knob
/// `MANYTALK_JIT_CODE_BUDGET` keeps the size it is given.
pub const REGION_BYTES: usize = 64 << 20;
/// The smallest code budget a region takes.
pub const MIN_BUDGET: usize = 16 << 10;
/// The largest fixed code budget a region takes (`MANYTALK_JIT_CODE_BUDGET`).
pub const MAX_BUDGET: usize = 1 << 30;
/// The size a region grows up to by default (slice WS-K80, the administrator's decision D185):
/// `--jit-code-limit` lowers or raises it.
pub const DEFAULT_LIMIT: usize = 1 << 30;
/// The largest limit a region takes (slice WS-K80): on Windows on x86-64 the unwind table's
/// offsets from the region's base are 32 bits (`RUNTIME_FUNCTION`), so the region with its
/// trampolines stays below 4 GiB; elsewhere the code table's entry indices, 32 bits and
/// [`ENTRY_LIMIT`] at most, bound nothing below the address space, and 1 TiB is the reservation
/// the limit asks of it at most (calls from compiled code to the trampolines and helpers are
/// absolute on both back ends: no branch range binds).
#[cfg(all(windows, target_arch = "x86_64"))]
pub const MAX_LIMIT: usize = (4 << 30) - (1 << 20);
/// The largest limit a region takes (slice WS-K80): see the Windows arm's.
#[cfg(not(all(windows, target_arch = "x86_64")))]
pub const MAX_LIMIT: usize = 1 << 40;
/// The code table's entries stay below this index (slice WS-K80): the indices above are
/// `mt-interp`'s "no entry" stamps, a frame's code field holding the region's growth count.
pub const ENTRY_LIMIT: u32 = 0xFFFF_0000;
/// The growth rule (slice WS-K80, D185): a full region below its limit doubles instead of
/// flushing once the misses since its last flush or growth reach the compilations since the last
/// flush divided by this. A miss is an activation of a method the region refused while full, the
/// first on each worker excepted, or a compilation of a method the payback rule's last flush took
/// away; so the misses count activations, not methods: one hot refused method activated about a
/// [`GROW_SHARE`]th as often as the region compiled since its flush is enough to grow it, as is
/// a working set an eighth larger than the region, recompiled after a flush.
pub const GROW_SHARE: u64 = 8;
/// The observation window (slice WS-K80): a full region below its limit is not flushed before
/// its workers ran this many steps per byte of its code while it was full, so that the misses can
/// show whether its working set fits — at 64 MiB about 67 million steps.
pub const WINDOW_STEPS_PER_BYTE: u64 = 1;
/// The dead-code rule (slice WS-K80, D185 as the integrator widened it): a full region whose
/// census finds at least this share of its code dead — the methods the runtime's weak array let
/// go: edited methods' old code, doits run once — is flushed at once, whatever its payback. The
/// live part is the smaller half, recompiled in milliseconds (10 MB in about 13 ms), and the next
/// fill needs as much new code again, so no cycle of flushes follows.
pub const DEAD_SHARE: usize = 2;
/// The decision's repetition (slice WS-K80): a full region waiting for its payback takes its
/// decision again ([`Region::decide`]) once its workers ran this many steps per byte of its code
/// since the last — at least [`MIN_RECHECK_STEPS`] —, so that code the collector found dead since
/// is flushed: the census sees dead only what a collection let go, and collections space out as
/// the heap grows (a doit series' census, ADR-036's notes of the slice).
pub const RECHECK_STEPS_PER_BYTE: u64 = 1;
/// The fewest steps between two of a full region's decisions (slice WS-K80): a small region (the
/// test knob's 16K) would otherwise stop the world every few thousand steps.
pub const MIN_RECHECK_STEPS: u64 = 1 << 24;
/// [`Region::stop_wanted`]'s request of the flush.
const WANT_FLUSH: u8 = 1;
/// [`Region::stop_wanted`]'s request of the decision with the census (slice WS-K80,
/// [`Region::decide`]).
const WANT_DECIDE: u8 = 2;
/// The misses a worker counts before it adds them to its region's count (under the table's lock,
/// while the region is full; never on compiled code's path).
pub(crate) const MISS_BATCH: u64 = 16;
/// The trampolines' part of the region, never flushed.
const PREFIX: usize = 4096;
/// The inline caches' sites a table numbers before it asks for a flush.
const MAX_SITES: u32 = 1 << 22;
/// The payback rule (ADR-036 A.4 as amended by slice WS-K80): a full region is flushed once the
/// JIT's quanta ran this many steps per byte of the code compiled since the last flush; until
/// then it compiles nothing more, its code running on and every other method interpreted.
/// Compiling costs about 1.2 ns a byte of code (the suite's 131 MB in 160 ms, the round robin's
/// 591 MB in 677 ms, ADR-036's notes of the slice) and sixteen steps at least about 20 ns
/// (compiled code runs about ten times the interpreter's steps a µs, which take 12 to 30 ns:
/// ADR-036 A.4 as amended), so sixteen steps a byte keep a cycle's compilations to about 6 % of
/// its time at most.
pub const PAYBACK_STEPS_PER_BYTE: u64 = 16;
/// The steps a worker counts before it adds them to its region's count (one atomic addition per
/// this many steps, never on compiled code's path).
const STEP_BATCH: u64 = 1 << 16;
/// A worker's note in its own index (slice WS-K80): the table held no entry of the hash while the
/// region waited for its payback, so the method runs interpreted without the table's lock until
/// the flush count moves.
const ABSENT: u32 = u32::MAX - 1;

/// The receiver's key of an immediate in the inline caches: this bit with its tag (no class
/// index reaches it: `ClassIndex::MAX` is 24 bits).
pub const IMMEDIATE_KEY: u32 = 0x8000_0000;
/// The key of a super send's inline cache: its lookup class is the method's, not the receiver's.
pub const SUPER_KEY: u32 = 0xFFFF_FFFE;
/// An entry of an inline cache that holds nothing.
const EMPTY_KEY: u32 = 0xFFFF_FFFF;
/// A helper call outside any inline cache's site.
pub(crate) const NO_SITE: u64 = u64::MAX;
/// The helper trampoline's signal to leave compiled code at once (B.1: the region was flushed
/// while the helper ran).
pub(crate) const ABORT: u64 = u64::MAX;

/// The mode compiled code runs in (ADR-036 D.3; slice WS-J3b1), a compile-time parameter of the
/// templates as `M` is of the interpreter's `step::<M>`: a method is compiled once per mode it
/// runs in, each compilation a code-table entry of its own. `Plain` outside transactions,
/// `InAttempt` inside a transaction's attempt (ADR-019 C.1); Level 0's modes are never compiled
/// (D.4 (b)).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum CodeMode {
    /// Outside transactions (D.1).
    Plain = 0,
    /// Inside a transaction's attempt (D.3).
    InAttempt = 1,
}

impl CodeMode {
    /// The bit a frame's code field (`Frame::jit_flush`) and the context's flush word carry for
    /// code of this mode: [`MODE_BIT`] for `InAttempt`, none for `Plain`.
    pub const fn bit(self) -> u32 {
        match self {
            CodeMode::Plain => 0,
            CodeMode::InAttempt => MODE_BIT,
        }
    }

    /// The mode's index into per-mode tables.
    const fn index(self) -> usize {
        self as usize
    }
}

/// The mode's bit in a frame's code field (ADR-036 B.10 as slice WS-J3b1 amends it): bit 31 of
/// `Frame::jit_flush`, which a flush count never carries (`next_flush_count` masks it), set for
/// `InAttempt` code. A frame stamped in one mode reads as stale to the other — the interpreter's
/// turn looks its code up again, a compiled return into it exits —, so no stamp joins code of two
/// modes.
pub const MODE_BIT: u32 = 1 << 31;

/// The receiver's key of an immediate `oop` in the inline caches, `None` for a reference, the
/// null word or a deferred one (the runtime keys a reference by its class index): its class's
/// tag with [`IMMEDIATE_KEY`] — a SmallInteger's one bit, whatever its value's low bits.
pub fn immediate_key(oop: Oop) -> Option<u32> {
    if oop.is_small_integer() {
        return Some(IMMEDIATE_KEY | Oop::TAG_SMALL_INTEGER as u32);
    }
    let tag = oop.tag();
    (tag != Oop::TAG_REFERENCE && tag != Oop::TAG_DEFERRED).then_some(IMMEDIATE_KEY | tag as u32)
}

/// The session's code region (C.1) and its code table (A.3's P2): one `MAP_JIT` mapping on macOS
/// on arm64, one dual-mapped section on Windows on x86-64, appended to under a lock by every
/// worker's [`Jit`], never written once published but after a flush (A.4), holding the
/// trampolines every entry and helper call go through. Shared by the workers (`Arc`), dropped
/// after the last of them.
pub struct Region {
    code: Mutex<CodeRegion>,
    trampoline: usize,
    exit: usize,
    helper: usize,
    floats: compile::FloatRoutines,
    /// The bytes a flush keeps: the trampolines.
    prefix: usize,
    /// The code budget, the bytes above them: the region's usable size, which grows up to
    /// `limit` (slice WS-K80). Written under the table's lock and the code's.
    size: AtomicUsize,
    /// The size the region grows up to, its reservation's (`size` where it does not grow).
    limit: usize,
    /// The region's growths (slice WS-K80): a worker's notes of methods deferred while it was
    /// full go stale when it moves ([`Jit::sync`]), as `mt-interp`'s "no entry" stamps do.
    grows: AtomicU32,
    table: Mutex<Table>,
    /// The flush count (A.4, B.10): never 0, a number no other table or flush used.
    flush: AtomicU32,
    /// The publications so far (B.6's generation).
    generation: AtomicU64,
    /// What the region asks of the next turn of `run_jit`, in a world stop: [`WANT_FLUSH`], and
    /// since slice WS-K80 [`WANT_DECIDE`] — one load tests both.
    wanted: AtomicU8,
    /// The region or its table is full (A.4): nothing more is compiled until the flush, which the
    /// payback rule times ([`PAYBACK_STEPS_PER_BYTE`]; slice WS-K80). Written under the table's
    /// lock.
    full: AtomicBool,
    /// The steps the workers' JIT quanta ran, added in batches ([`Jit::count_steps`]).
    steps: AtomicU64,
    /// The step count at which a full region is flushed: `u64::MAX` while it is not full.
    /// Written under the table's lock.
    payback: AtomicU64,
    /// `steps` at the last flush (or when the region was made). Written under the table's lock.
    steps_at_flush: AtomicU64,
    /// The step count at which a full region takes its decision again ([`RECHECK_STEPS_PER_BYTE`];
    /// slice WS-K80): `u64::MAX` while it is not full or its decision is asked for. Written under
    /// the table's lock.
    recheck: AtomicU64,
    flushes: AtomicU64,
    stress: bool,
    /// Whether `Plain` code is compiled with ADR-037 C.3's predicate in every reference store
    /// (`--low-latency`; slice WS-Y2): set from the session's heap before anything compiles
    /// ([`Region::set_low_latency`]).
    low_latency: AtomicBool,
    /// Every worker's flag "executing compiled code", read by the flush.
    workers: Mutex<Vec<Weak<Executing>>>,
}

/// A worker's flag: set while its thread executes compiled code (not inside a helper), in a line
/// of its own.
#[derive(Debug, Default)]
#[repr(align(128))]
struct Executing(AtomicBool);

/// The code table: entries by index, an index by identity hash for each mode ([`CodeMode`]), the
/// inline caches' sites numbered so far.
#[derive(Default)]
struct Table {
    entries: Vec<Entry>,
    index: [HashIndex; 2],
    sites: u32,
    /// A flush took the table back and waits for the moment no worker executes compiled code to
    /// take the code's space back (compilations wait meanwhile).
    rewind_pending: bool,
    /// Compilations since the last flush (slice WS-K80: the growth rule's measure).
    compiled: u64,
    /// Misses since the last flush or growth (slice WS-K80, [`GROW_SHARE`]): activations of
    /// methods refused while the region was full, compilations of methods the last flush took.
    misses: u64,
    /// The identity hashes of the methods whose code the payback rule's last flush took, sorted:
    /// a compilation of one of them is a recompilation, a miss (slice WS-K80). Exact, but for two
    /// methods of one 32-bit hash. A dead-code flush ([`DEAD_SHARE`]) adds none and takes out
    /// those it flushed: the live part it drops is compiled again because the region dropped it,
    /// not because the working set did not fit.
    previous: Vec<u32>,
    /// The system refused the region's growth (on Windows the commit limit): it grows no more
    /// until the next flush (slice WS-K80).
    no_growth: bool,
    /// The region is full because the inline caches' sites are ([`MAX_SITES`]), which a growth
    /// does not change: it grows no more until the next flush (slice WS-K80).
    sites_full: bool,
    /// The flush asked for is the dead-code rule's ([`Region::decide`]; slice WS-K80).
    dead_flush: bool,
}

/// An open-addressed index of `(hash, index)` pairs: several entries may share a hash (each
/// lookup asks the runtime whether an entry is its method).
#[derive(Clone, Debug)]
struct HashIndex {
    slots: Vec<u64>,
    len: usize,
}

impl Default for HashIndex {
    fn default() -> HashIndex {
        HashIndex {
            slots: vec![0; 1 << 8],
            len: 0,
        }
    }
}

impl HashIndex {
    fn slot_of(&self, hash: u32) -> usize {
        (hash as usize).wrapping_mul(0x9E37_79B9) & (self.slots.len() - 1)
    }

    /// The index of an entry of `hash` that `is_it` accepts.
    fn find(&self, hash: u32, is_it: &impl Fn(u32) -> bool) -> Option<u32> {
        let mask = self.slots.len() - 1;
        let mut i = self.slot_of(hash);
        loop {
            let s = self.slots[i];
            if s == 0 {
                return None;
            }
            let (h, idx) = ((s >> 32) as u32, (s as u32).wrapping_sub(1));
            if h == hash && is_it(idx) {
                return Some(idx);
            }
            i = (i + 1) & mask;
        }
    }

    fn insert(&mut self, hash: u32, idx: u32) {
        if (self.len + 1) * 2 > self.slots.len() {
            let doubled = vec![0; self.slots.len() * 2];
            let old = std::mem::replace(&mut self.slots, doubled);
            self.len = 0;
            for s in old.into_iter().filter(|&s| s != 0) {
                self.put(s);
            }
        }
        self.put((u64::from(hash) << 32) | u64::from(idx + 1));
    }

    fn put(&mut self, s: u64) {
        let mask = self.slots.len() - 1;
        let mut i = self.slot_of((s >> 32) as u32);
        while self.slots[i] != 0 {
            i = (i + 1) & mask;
        }
        self.slots[i] = s;
        self.len += 1;
    }
}

/// One entry of the code table, found by its method's identity hash (H1, stable across moves:
/// ADR-001) in its mode's index: its code in that mode once compiled. The runtime keeps the
/// entry's method and bytecodes beside, at the same index, held weakly (B.2).
struct Entry {
    state: State,
    mode: CodeMode,
    /// Its method's identity hash (slice WS-K80: the flush keeps the compiled ones'.)
    hash: u32,
}

/// What a code-table entry holds.
#[derive(Clone)]
enum State {
    /// Not compiled yet.
    Uncompiled,
    /// Refused for good: the method runs interpreted.
    Refused,
    /// Compiled.
    Compiled(Arc<Compiled>),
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

/// The continuation of one send site of a compiled method (B.10), as compiled returns read it from
/// the worker's table: the entry point after the send, its `pc` and operand depth, the code's
/// temporaries and the room its deepest point needs above the depth there.
#[derive(Clone, Copy, Debug, Default)]
#[repr(C)]
pub(crate) struct Cont {
    pub(crate) address: u64,
    pub(crate) pc: u32,
    pub(crate) depth: u32,
    pub(crate) temps: u32,
    pub(crate) room: u32,
    pub(crate) pad: u64,
}

/// A worker's view of one entry's continuations (compiled returns read it by the entry's index):
/// the first record's address and their count; zeros where the worker mirrors no code.
#[derive(Clone, Copy, Debug, Default)]
#[repr(C)]
pub(crate) struct ContTable {
    pub(crate) records: usize,
    pub(crate) len: usize,
}

/// A compiled method or block, immutable once published.
#[derive(Debug)]
struct Compiled {
    /// Entry points, sorted by `pc` (B.1).
    entries: Vec<EntryRecord>,
    /// The send sites' continuations, by the site's ordinal in the method.
    conts: Box<[Cont]>,
    /// The temporaries the code was compiled for.
    num_temps: u16,
    /// The arguments.
    num_args: u16,
    /// The deepest operand depth the code reaches.
    max_depth: u32,
    /// Its publication's generation (B.6).
    generation: u64,
    /// Its first send site's number in the inline caches.
    sites: u32,
    /// The mode it was compiled for.
    mode: CodeMode,
    /// Its code's bytes (slice WS-K80: the census, [`Region::census`]).
    bytes: usize,
}

/// An entry of a send site's inline cache (B.6): one resolution in one worker, as data — the
/// receiver's key, the code-table index of the method it resolved to (a compiled method without a
/// primitive or a marker), the epoch it was filled under, the callee code's entry at `pc` 0, its
/// temporaries, and the value stack's room its activation needs. Never an oop (B.2).
///
/// A site has one entry of its own. When a second class comes to it, it gets three more, the block
/// `more` of [`InlineCaches`]; until then `more` is 0. No key is in two entries of a site.
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub(crate) struct IcEntry {
    pub(crate) key: u32,
    pub(crate) index: u32,
    pub(crate) epoch: u64,
    pub(crate) entry: u64,
    pub(crate) temps: u16,
    pub(crate) extra: u16,
    /// The block with the site's other entries, in its own entry alone.
    pub(crate) more: u32,
}

impl IcEntry {
    const EMPTY: IcEntry = IcEntry {
        key: EMPTY_KEY,
        index: 0,
        epoch: 0,
        entry: 0,
        temps: 0,
        extra: 0,
        more: 0,
    };
}

/// The entries a site has beside its own once two classes came to it.
pub(crate) const MORE_ENTRIES: usize = 3;
type IcBlock = [IcEntry; MORE_ENTRIES];

/// A worker's inline caches (B.6). Every site has an entry of its own, and a block of three more once
/// a second class comes to it, so that the sites of one class, nearly all, take 32 bytes each.
struct InlineCaches {
    own: Vec<IcEntry>,
    /// The blocks; the first is no site's.
    more: Vec<IcBlock>,
}

impl InlineCaches {
    fn new() -> InlineCaches {
        InlineCaches {
            own: Vec::new(),
            more: vec![[IcEntry::EMPTY; MORE_ENTRIES]],
        }
    }

    fn clear(&mut self) {
        self.own.clear();
        self.more.truncate(1);
    }

    /// The entry of `site` for the resolution of `key` under `epoch`: the one that has the key, or
    /// else one that holds nothing of this epoch, or else any. Which one that is changes with the
    /// number `n` of the fill, without a period: were it the oldest, five classes in turn would each
    /// find that their entry has just been taken.
    fn slot(&mut self, site: usize, key: u32, epoch: u64, n: u64) -> &mut IcEntry {
        let holds_nothing = |e: &IcEntry| e.key == EMPTY_KEY || e.epoch != epoch;
        let own = &self.own[site];
        let mut block = own.more as usize;
        let others = &self.more[block];
        let entry = if own.key == key {
            0
        } else if let Some(k) = others.iter().position(|e| e.key == key) {
            k + 1
        } else if holds_nothing(own) {
            0
        } else if let Some(k) = others.iter().position(holds_nothing) {
            k + 1
        } else {
            let n = n.wrapping_mul(0x9E37_79B9_7F4A_7C15);
            ((n ^ (n >> 29)) >> 7) as usize % (1 + MORE_ENTRIES)
        };
        if entry == 0 {
            return &mut self.own[site];
        }
        if block == 0 {
            block = self.more.len();
            self.more.push([IcEntry::EMPTY; MORE_ENTRIES]);
            self.own[site].more = block as u32;
        }
        &mut self.more[block][entry - 1]
    }
}

// The templates reckon with both.
const _: () = assert!(std::mem::size_of::<IcEntry>() == 32 && MORE_ENTRIES == 3);
const _: () = assert!(std::mem::size_of::<Cont>() == 32);
const _: () = assert!(std::mem::size_of::<ContTable>() == 16);

/// A number for the calling thread, never 0, which no other thread holds ([`Jit::run`]'s check
/// of where a `Jit`'s instruction-stream record was made).
fn thread_token() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    thread_local! {
        static TOKEN: u64 = NEXT.fetch_add(1, Ordering::Relaxed);
    }
    TOKEN.with(|t| *t)
}

/// The flush counts the tables take: every region, and every flush of one, a number no other
/// holds, never 0 (a frame's "not looked up").
static FLUSH_COUNTS: AtomicU32 = AtomicU32::new(1);

fn next_flush_count() -> u32 {
    loop {
        if let Some(n) = flush_count_of(FLUSH_COUNTS.fetch_add(1, Ordering::Relaxed)) {
            return n;
        }
    }
}

/// The flush count a raw counter value gives (slice WS-J3b1): its bits below [`MODE_BIT`], which
/// the mode's bit leaves free; `None` for 0. The process-wide counter wraps through the bit (the
/// review's note 8: a loop skipping it would spin 2^31 times once the counter reached it), so a
/// count recurs after 2^31 tables and flushes, where it recurred after 2^32 before.
fn flush_count_of(raw: u32) -> Option<u32> {
    let n = raw & !MODE_BIT;
    (n != 0).then_some(n)
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Region {
    /// The session's region with its trampolines, its code under `budget` bytes (clamped to
    /// [`MIN_BUDGET`]..[`MAX_BUDGET`]; `MANYTALK_JIT_CODE_BUDGET`), a size it keeps, `stress`
    /// compiling B.1's exit stress into its code; [`Refused`] where the system gives no executable
    /// memory (C.1: the session then runs interpreted, with one notice).
    pub fn new(budget: usize, stress: bool) -> Result<Arc<Region>, Refused> {
        let budget = budget.clamp(MIN_BUDGET, MAX_BUDGET);
        Region::growing(budget, budget, stress)
    }

    /// A region that starts at `size` bytes of code and grows up to `limit` (slice WS-K80, D185;
    /// both clamped to [`MIN_BUDGET`]..[`MAX_LIMIT`], the limit at least the size, the size under
    /// the exit stress): the limit's
    /// address space reserved at once, the size usable, the rest made usable as the growth rule
    /// asks ([`GROW_SHARE`]) — on Windows committed then —, the code never moving.
    pub fn growing(size: usize, limit: usize, stress: bool) -> Result<Arc<Region>, Refused> {
        let budget = size.clamp(MIN_BUDGET, MAX_LIMIT);
        // Under the exit stress the region never grows: the stress is the flush's test, a full
        // region flushed at once.
        let limit = if stress {
            budget
        } else {
            limit.clamp(budget, MAX_LIMIT)
        };
        let mut region = CodeRegion::reserve(PREFIX + limit, PREFIX + budget)?;
        let prefix = templates::prefix();
        if prefix.bytes.len() > PREFIX {
            return Err(Refused("no room for the trampolines".to_string()));
        }
        region
            .write(0, &prefix.bytes)
            .map_err(|e| Refused(format!("no room for the trampolines ({e:?})")))?;
        // Windows on x86-64: the unwind data of the trampolines and the code, in the trampolines'
        // page after their bytes, so that a stack walk passes through the region (ADR-036's notes
        // of slice WS-J2b), and the `int3` the code's unwind range begins at, the page's last byte
        // (slice WS-J2c: no method's first byte begins a function, which a jump back to it might
        // make a tail call for an unwinder that follows the documented epilogue rule).
        // `unwind_data` asserts that its bytes end below that byte; their size is fixed, and
        // `the_x64_unwind_data_describes_the_trampolines_frames` holds it on every system.
        #[cfg(all(windows, target_arch = "x86_64"))]
        let unwind = {
            let at = prefix.bytes.len().next_multiple_of(16);
            let unwind = compile_x64::unwind_data(at, PREFIX, PREFIX + limit);
            region
                .write(at, &unwind.bytes)
                .and_then(|()| region.write(PREFIX - 1, &[compile_x64::INT3]))
                .map_err(|e| Refused(format!("no room for the unwind data ({e:?})")))?;
            unwind
        };
        region
            .publish(PREFIX)
            .map_err(|e| Refused(format!("no room for the trampolines ({e:?})")))?;
        // SAFETY: the table and the infos `unwind_data` built lie in the trampolines' page, just
        // published and never rewound (the flush keeps `PREFIX` bytes); its four entries are
        // sorted, disjoint and inside the region, and describe its frames: the trampolines'
        // prologues as the encoder emitted them, compiled code at the entry's depth from the
        // `int3` before it.
        #[cfg(all(windows, target_arch = "x86_64"))]
        unsafe {
            region.register_unwind(unwind.table, unwind.count)?;
        }
        let base = region.base();
        Ok(Arc::new(Region {
            code: Mutex::new(region),
            trampoline: base,
            exit: base + prefix.exit,
            helper: base + prefix.helper,
            floats: prefix.floats.map(|at| base + at),
            prefix: PREFIX,
            size: AtomicUsize::new(budget),
            limit,
            grows: AtomicU32::new(0),
            table: Mutex::new(Table::default()),
            flush: AtomicU32::new(next_flush_count()),
            generation: AtomicU64::new(0),
            wanted: AtomicU8::new(0),
            full: AtomicBool::new(false),
            steps: AtomicU64::new(0),
            payback: AtomicU64::new(u64::MAX),
            steps_at_flush: AtomicU64::new(0),
            recheck: AtomicU64::new(u64::MAX),
            flushes: AtomicU64::new(0),
            stress,
            low_latency: AtomicBool::new(false),
            workers: Mutex::new(Vec::new()),
        }))
    }

    /// The bytes published so far, the trampolines' included.
    pub fn used(&self) -> usize {
        lock(&self.code).published()
    }

    /// The code budget: the region's usable bytes above the trampolines, its size now (slice
    /// WS-K80: it grows up to [`limit`](Self::limit)).
    pub fn budget(&self) -> usize {
        self.size.load(Ordering::Acquire)
    }

    /// The size the region grows up to (slice WS-K80): its budget where it does not grow.
    pub fn limit(&self) -> usize {
        self.limit
    }

    /// The region's growths so far (slice WS-K80).
    pub fn grows(&self) -> u32 {
        self.grows.load(Ordering::Acquire)
    }

    /// The entries the table holds at the region's size now: one per 256 bytes of code, at least
    /// 64, below [`ENTRY_LIMIT`].
    fn max_entries(&self) -> usize {
        (self.budget() / 256).clamp(64, ENTRY_LIMIT as usize)
    }

    /// Whether code is compiled with the exit stress.
    pub fn stress(&self) -> bool {
        self.stress
    }

    /// Compiles `Plain` code with ADR-037 C.3's predicate in every reference store, or without
    /// it (the administrator's decision D195 (3): "the JIT emits today's store and allocation
    /// sequences when the switch is off"; slice WS-Y2): the session's switch `--low-latency`, as
    /// its heap holds it (`mt_heap::SharedHeap::low_latency`), set before anything compiles — the
    /// worker that makes its JIT sets it, every worker of a session the same value. `InAttempt`
    /// code never tests: no plain local object exists while an attempt runs (ADR-037 H, F.3).
    pub fn set_low_latency(&self, on: bool) {
        self.low_latency.store(on, Ordering::Relaxed);
    }

    /// Whether `Plain` code is compiled with C.3's predicate ([`Region::set_low_latency`]).
    pub fn low_latency(&self) -> bool {
        self.low_latency.load(Ordering::Relaxed)
    }

    /// The flush count, which a frame's code field carries beside the index (B.10).
    pub fn flush_count(&self) -> u32 {
        self.flush.load(Ordering::Acquire)
    }

    /// The flushes so far.
    pub fn flushes(&self) -> u64 {
        self.flushes.load(Ordering::Relaxed)
    }

    /// The entries in the code table.
    pub fn entries(&self) -> usize {
        lock(&self.table).entries.len()
    }

    /// Whether the region asks for its flush (A.4): it is full and, since slice WS-K80, its code
    /// has paid for itself ([`PAYBACK_STEPS_PER_BYTE`]) — at once under the exit stress.
    pub fn flush_wanted(&self) -> bool {
        self.wanted.load(Ordering::Relaxed) & WANT_FLUSH != 0
    }

    /// Whether the region asks for a world stop at the next turn of `run_jit` (slice WS-K80): its
    /// flush, or its decision ([`decision_wanted`](Self::decision_wanted)).
    #[inline]
    pub fn stop_wanted(&self) -> bool {
        self.wanted.load(Ordering::Relaxed) != 0
    }

    /// Whether the region asks for its decision with the census (slice WS-K80,
    /// [`decide`](Self::decide)): it filled, or below its limit its misses reached the growth
    /// rule's share.
    pub fn decision_wanted(&self) -> bool {
        self.wanted.load(Ordering::Relaxed) & WANT_DECIDE != 0
    }

    /// Takes the decision's request (slice WS-K80): whether it was there.
    pub fn take_decision_wanted(&self) -> bool {
        self.wanted.fetch_and(!WANT_DECIDE, Ordering::Relaxed) & WANT_DECIDE != 0
    }

    /// Whether the region or its table is full (A.4): nothing more is compiled until the flush,
    /// which waits for the payback rule (slice WS-K80).
    pub fn full(&self) -> bool {
        self.full.load(Ordering::Acquire)
    }

    /// The steps the workers' JIT quanta reported so far ([`Jit::count_steps`], in batches).
    pub fn steps(&self) -> u64 {
        self.steps.load(Ordering::Relaxed)
    }

    /// The step count at which the full region is flushed (the payback rule, slice WS-K80):
    /// `None` while it is not full.
    pub fn payback(&self) -> Option<u64> {
        let at = self.payback.load(Ordering::Relaxed);
        (at != u64::MAX).then_some(at)
    }

    /// Marks the region full (A.4), under the table's lock: the step count at which it is
    /// flushed fixed — the steps at the last flush and [`PAYBACK_STEPS_PER_BYTE`] for every byte
    /// of code compiled since, and below the limit at least [`WINDOW_STEPS_PER_BYTE`] a byte from
    /// now (the growth rule's observation window); none under the exit stress, whose region
    /// flushes at once as before slice WS-K80 (`scripts/check.sh`'s stress lane counts its
    /// flushes) —, its decision asked for (slice WS-K80, [`decide`](Self::decide): the dead-code
    /// rule, the growth rule), then the payback's test.
    fn mark_full(&self, _table: &mut Table) {
        if !self.full.load(Ordering::Relaxed) {
            let bytes = lock(&self.code).published().saturating_sub(self.prefix) as u64;
            let at = if self.stress {
                0
            } else {
                let paid = self
                    .steps_at_flush
                    .load(Ordering::Relaxed)
                    .saturating_add(bytes.saturating_mul(PAYBACK_STEPS_PER_BYTE));
                if self.budget() < self.limit {
                    let window = self
                        .steps
                        .load(Ordering::Relaxed)
                        .saturating_add(bytes.saturating_mul(WINDOW_STEPS_PER_BYTE));
                    paid.max(window)
                } else {
                    paid
                }
            };
            self.payback.store(at, Ordering::Relaxed);
            self.full.store(true, Ordering::Release);
            if !self.stress {
                self.ask_decision();
            }
        }
        self.check_payback();
    }

    /// Asks for the full region's decision at the next turn of `run_jit` (slice WS-K80), under the
    /// table's lock: its repetition waits until that decision is taken.
    fn ask_decision(&self) {
        self.recheck.store(u64::MAX, Ordering::Relaxed);
        self.wanted.fetch_or(WANT_DECIDE, Ordering::Relaxed);
    }

    /// The step count at which a full region that decided to wait takes its decision again
    /// (slice WS-K80, [`RECHECK_STEPS_PER_BYTE`]), under the table's lock.
    fn schedule_recheck(&self) {
        let bytes = lock(&self.code).published().saturating_sub(self.prefix) as u64;
        let after = bytes
            .saturating_mul(RECHECK_STEPS_PER_BYTE)
            .max(MIN_RECHECK_STEPS);
        self.recheck.store(
            self.steps.load(Ordering::Relaxed).saturating_add(after),
            Ordering::Relaxed,
        );
    }

    /// Whether the misses show that the working set does not fit (the growth rule, slice WS-K80,
    /// D185), under the table's lock: the region is below its limit, the system has not refused its
    /// growth since the last flush, its sites are not what filled it (a growth would not make room
    /// for more), and the misses since its last flush or growth reach the compilations since its
    /// last flush divided by [`GROW_SHARE`].
    fn misses_show(&self, table: &Table) -> bool {
        self.budget() < self.limit
            && !table.no_growth
            && !table.sites_full
            && table.misses.saturating_mul(GROW_SHARE) >= table.compiled.max(1)
    }

    /// The growth rule's test (slice WS-K80), under the table's lock: a full region whose flush is
    /// not asked for and whose misses show that its working set does not fit asks for its
    /// decision ([`decide`](Self::decide)) — which grows it unless its code is mostly dead.
    fn consider_growth(&self, table: &mut Table) {
        if self.full.load(Ordering::Relaxed) && !self.flush_wanted() && self.misses_show(table) {
            self.ask_decision();
        }
    }

    /// The full region's decision (slice WS-K80; D185 as the integrator widened it), in the world
    /// stop that [`decision_wanted`](Self::decision_wanted) asked for, with the census of its code
    /// (`mt-interp` takes it from the runtime's weak array, which holds still meanwhile):
    ///
    /// 1. at least [`DEAD_SHARE`]'s share of its code dead: the flush, at once, whatever the
    ///    payback ([`flush_wanted`](Self::flush_wanted) then answers `true`, and the caller
    ///    flushes in the same stop);
    /// 2. otherwise, the misses showing that its working set does not fit ([`GROW_SHARE`]): it
    ///    doubles, at most to its limit — on Windows its new pages committed first; a refusal (the
    ///    commit limit) leaves it full and stops its growth until the next flush. It is no longer
    ///    full, and every worker's notes of methods it deferred go stale with its growth count.
    ///    Nothing moves: the code, the table's entries, the inline caches and the frames keep
    ///    their addresses and indices;
    /// 3. otherwise it waits for its payback ([`PAYBACK_STEPS_PER_BYTE`]), and takes its decision
    ///    again after [`RECHECK_STEPS_PER_BYTE`] steps a byte of its code (at least
    ///    [`MIN_RECHECK_STEPS`]), when the collector may have found more of it dead.
    ///
    /// A region no longer full, or whose flush is asked for already, decides nothing more.
    pub fn decide(&self, census: &Census) -> Decision {
        let mut table = lock(&self.table);
        if self.flush_wanted() {
            return Decision::Flush;
        }
        if !self.full.load(Ordering::Relaxed) {
            return Decision::Wait;
        }
        if census.dead_bytes > 0 && census.dead_bytes.saturating_mul(DEAD_SHARE) >= census.used {
            table.dead_flush = true;
            self.wanted.fetch_or(WANT_FLUSH, Ordering::Relaxed);
            return Decision::Flush;
        }
        if self.misses_show(&table) {
            if self.grow_to(&mut table, self.budget().saturating_mul(2)) {
                return Decision::Grow;
            }
            table.no_growth = true;
        }
        self.schedule_recheck();
        Decision::Wait
    }

    /// Grows the region to `size` bytes of code (at most its limit), under the table's lock: on
    /// Windows its new pages committed first, `false` where the system refuses them or the region
    /// is that large already. It is no longer full, its payback forgotten, its misses counted
    /// afresh, its growth count advanced.
    fn grow_to(&self, table: &mut Table, size: usize) -> bool {
        let grown = size.min(self.limit);
        {
            let mut code = lock(&self.code);
            if grown <= self.budget() || code.commit(self.prefix + grown).is_err() {
                return false;
            }
            self.size.store(grown, Ordering::Release);
        }
        table.misses = 0;
        self.payback.store(u64::MAX, Ordering::Relaxed);
        self.recheck.store(u64::MAX, Ordering::Relaxed);
        self.full.store(false, Ordering::Release);
        self.grows.fetch_add(1, Ordering::AcqRel);
        true
    }

    /// Grows the region, doubling, until code of `bytes` fits its whole size (slice WS-K80): a
    /// method larger than the region can hold empty — the misses could not show it, and flushing
    /// would free nothing for it —, at most to the limit; whether it now fits.
    fn grow_to_fit(&self, table: &mut Table, bytes: usize) -> bool {
        let mut size = self.budget();
        if bytes <= size {
            return false;
        }
        while size < bytes && size < self.limit {
            size = size.saturating_mul(2).min(self.limit);
        }
        bytes <= size && self.grow_to(table, size)
    }

    /// Adds `misses` a worker counted while the region was full to the table's (slice WS-K80),
    /// under its lock, then the growth rule's test (which asks for the decision).
    fn add_misses(&self, misses: u64) {
        let mut table = lock(&self.table);
        table.misses = table.misses.saturating_add(misses);
        self.consider_growth(&mut table);
    }

    /// Asks for the flush when the region is full and its steps reached the payback — or, short
    /// of it, for its decision again when they reached its repetition (slice WS-K80) — under the
    /// table's lock, which every writer of `full`, `payback` and `recheck` holds.
    fn check_payback(&self) {
        if !self.full.load(Ordering::Relaxed) {
            return;
        }
        let steps = self.steps.load(Ordering::Relaxed);
        if steps >= self.payback.load(Ordering::Relaxed) {
            self.wanted.fetch_or(WANT_FLUSH, Ordering::Relaxed);
        } else if steps >= self.recheck.load(Ordering::Relaxed) {
            self.ask_decision();
        }
    }

    /// Adds `steps` a worker's JIT quanta ran to the region's count (slice WS-K80): one atomic
    /// addition, and the payback's test under the table's lock while the region is full.
    fn add_steps(&self, steps: u64) {
        self.steps.fetch_add(steps, Ordering::Relaxed);
        if self.full.load(Ordering::Relaxed) {
            let _table = lock(&self.table);
            self.check_payback();
        }
    }

    /// Flushes the region whole (A.4): the code table emptied, the flush count advanced — every
    /// frame's code field, every worker's inline caches and mirrored records go stale —, and the
    /// code's space taken back once no worker executes compiled code: at once when called in a
    /// world stop, as `mt-interp` calls it, else at the first compilation that finds no worker in
    /// compiled code. The runtime empties its half of the table (the methods it holds weakly).
    /// Since slice WS-K80 the region is no longer full, and its payback counts from here.
    pub fn flush(&self) {
        self.flush_for(true);
    }

    /// [`flush`](Self::flush) because the code is wrong and not because the region is full (§28.3: a
    /// changed class layout; slice WS-LY2): what is compiled again after it is no miss that the
    /// growth rule counts.
    pub fn drop_code(&self) {
        self.flush_for(false);
    }

    fn flush_for(&self, room: bool) {
        let mut table = lock(&self.table);
        // The growth rule's memory (slice WS-K80): the methods compiled until now, whose next
        // compilation is a recompilation, a miss, where the payback rule flushes them; a
        // dead-code flush takes them out instead (the live half it drops recompiles because it
        // was dropped: counted, its next fill would grow a region whose working set fits).
        let mut flushed: Vec<u32> = table
            .entries
            .iter()
            .filter(|e| matches!(e.state, State::Compiled(_)))
            .map(|e| e.hash)
            .collect();
        flushed.sort_unstable();
        flushed.dedup();
        if !room {
            table.previous.clear();
        } else if table.dead_flush {
            table.previous.retain(|h| flushed.binary_search(h).is_err());
        } else {
            table.previous = flushed;
        }
        table.dead_flush = false;
        table.sites_full = false;
        table.compiled = 0;
        table.misses = 0;
        table.no_growth = false;
        table.entries.clear();
        table.index = Default::default();
        table.sites = 0;
        table.rewind_pending = true;
        self.flush.store(next_flush_count(), Ordering::SeqCst);
        self.wanted
            .fetch_and(!(WANT_FLUSH | WANT_DECIDE), Ordering::Relaxed);
        self.payback.store(u64::MAX, Ordering::Relaxed);
        self.recheck.store(u64::MAX, Ordering::Relaxed);
        self.full.store(false, Ordering::Release);
        self.steps_at_flush
            .store(self.steps.load(Ordering::Relaxed), Ordering::Relaxed);
        self.flushes.fetch_add(1, Ordering::Relaxed);
        self.try_rewind(&mut table);
    }

    /// Grows the region as the growth rule would, its code all live (tests only, where the JIT
    /// compiles, as `tests::running`): `false` at its limit.
    #[cfg(all(
        test,
        any(
            all(target_os = "macos", target_arch = "aarch64"),
            all(any(windows, target_os = "linux"), target_arch = "x86_64")
        )
    ))]
    pub(crate) fn grow_for_test(&self) -> bool {
        {
            let mut table = lock(&self.table);
            self.full.store(true, Ordering::Release);
            table.misses = table.compiled.max(1);
        }
        let grown = self.decide(&self.census(|_| true)) == Decision::Grow;
        self.full.store(false, Ordering::Release);
        self.wanted.fetch_and(!WANT_DECIDE, Ordering::Relaxed);
        grown
    }

    /// Writes four bytes at `offset` above the trampolines, unpublished (tests only): whether the
    /// region's usable part reaches there.
    #[cfg(all(
        test,
        any(
            all(target_os = "macos", target_arch = "aarch64"),
            all(any(windows, target_os = "linux"), target_arch = "x86_64")
        )
    ))]
    pub(crate) fn write_for_test(&self, offset: usize) -> bool {
        lock(&self.code)
            .write(self.prefix + offset, &[0; 4])
            .is_ok()
    }

    /// The census of the region's code (slice WS-K80; [`decide`](Self::decide)'s input, and a
    /// compacting flush's case): its compiled entries' code bytes whose method `live` answers
    /// live — the runtime's weak array still holds it — and dead, and the live entries. The
    /// caller holds the world stopped where `live` reads the weak array, so that its slots do not
    /// change meanwhile; a `live` that reads nothing of the runtime needs no stop:
    /// `RuntimeDiagnostics jit` (slice WS-E11) passes `|_| true` from a running process, counting
    /// every entry with code, under the table's and the code's locks as here.
    pub fn census(&self, live: impl Fn(u32) -> bool) -> Census {
        let table = lock(&self.table);
        let mut census = Census {
            size: self.budget(),
            used: lock(&self.code).published().saturating_sub(self.prefix),
            entries: table.entries.len(),
            ..Census::default()
        };
        for (i, e) in table.entries.iter().enumerate() {
            if let State::Compiled(record) = &e.state {
                if live(i as u32) {
                    census.live_bytes += record.bytes;
                    census.live_entries += 1;
                } else {
                    census.dead_bytes += record.bytes;
                }
            }
        }
        census
    }

    /// Takes the code's space back after a flush once no worker executes compiled code; `false`
    /// while one does.
    fn try_rewind(&self, table: &mut Table) -> bool {
        if !table.rewind_pending {
            return true;
        }
        let executing = {
            let mut workers = lock(&self.workers);
            workers.retain(|w| w.strong_count() > 0);
            workers
                .iter()
                .filter_map(Weak::upgrade)
                .any(|w| w.0.load(Ordering::SeqCst))
        };
        if executing {
            return false;
        }
        // SAFETY: the flush count was advanced (a sequentially consistent store) before every
        // worker's flag was read (sequentially consistent loads) and found clear: each worker is
        // outside compiled code, and when it sets its flag again (sequentially consistent) it
        // reads the new count and enters no code of the old one — `Jit::run` compares the entry's
        // count, the shims abort instead of returning into compiled code —, so no thread executes
        // or will execute the bytes above the trampolines until they are written and published
        // anew. No code compiled since the flush lies there: compilations wait for this rewind
        // (`Jit::compile`), under the table's lock, which this holds.
        unsafe { lock(&self.code).rewind(self.prefix) };
        table.rewind_pending = false;
        true
    }

    /// Appends `bytes` (whole instructions) at the next 16-byte boundary above the published part
    /// and publishes them: their address, or `None` when the budget is spent.
    fn append(&self, bytes: &[u8]) -> Option<usize> {
        let mut code = lock(&self.code);
        let at = code.published().next_multiple_of(16);
        // The region's size now (slice WS-K80): the usable part may run a page further.
        if at + bytes.len() > self.prefix + self.budget() {
            return None;
        }
        code.write(at, bytes).ok()?;
        code.publish(at + bytes.len()).ok()?;
        Some(code.base() + at)
    }
}

/// What a full region's [`decide`](Region::decide) chose (slice WS-K80).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    /// Its flush, at once: its code mostly dead ([`DEAD_SHARE`]), or the flush asked for already.
    Flush,
    /// It grew: its misses showed that its working set does not fit ([`GROW_SHARE`]).
    Grow,
    /// It waits for its payback ([`PAYBACK_STEPS_PER_BYTE`]), or is no longer full.
    Wait,
}

impl Decision {
    /// The decision's name in a census line (`mt-interp`'s `MANYTALK_JIT_CENSUS`).
    pub fn name(self) -> &'static str {
        match self {
            Decision::Flush => "flush",
            Decision::Grow => "grow",
            Decision::Wait => "wait",
        }
    }
}

/// The region's code by whether its method lives (slice WS-K80, [`Region::census`]): what the
/// dead-code rule weighs, and what a compacting flush would keep and drop.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Census {
    /// The region's size.
    pub size: usize,
    /// The bytes published above the trampolines (the code's, with its alignment).
    pub used: usize,
    /// The table's entries.
    pub entries: usize,
    /// The compiled entries whose method lives.
    pub live_entries: usize,
    /// Their code's bytes.
    pub live_bytes: usize,
    /// The code's bytes of compiled entries whose method the weak array let go.
    pub dead_bytes: usize,
}

impl std::fmt::Debug for Region {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Region")
            .field("used", &self.used())
            .field("flush", &self.flush_count())
            .finish()
    }
}

/// What compiled code reads of the runtime, taken again at every entry and after every helper call
/// (each a point at which a collection may run, B.2): the heap's view — the worker's attention
/// word and the space table (B.3, B.7) —, the constants `nil`, `true` and `false`, which a
/// collection may move, the code table's methods (the runtime's weak array's body: method and
/// bytecodes by entry, B.2) and the session's code-modification epoch (B.6). Everything borrows
/// the runtime (`'h`), so a runtime can hand over only addresses it holds; it is taken again after
/// every call of the runtime, so compiled code never runs on the addresses of a heap the runtime
/// let go of.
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
    /// The code table's methods and bytecodes, two words an entry (`mt_heap::Heap::jit_body` of
    /// the runtime's weak array); empty where it holds none yet.
    pub methods: &'h [AtomicU64],
    /// The session's code-modification epoch (§28.3; ADR-006 hook 8), which every inline cache's
    /// hit compares.
    pub code_epoch: &'h AtomicU64,
}

/// Which send a helper call makes: the selector of literal `n` of the frame's method, a super
/// send's, or special selector `s` (`sendSpecial`'s case without a fast path).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SendKind {
    /// `send`: the selector literal.
    Literal(u32),
    /// `superSend`: the selector literal, looked up from the method's class's superclass.
    Super(u32),
    /// `sendSpecial`: the special selector's index.
    Special(u16),
}

impl SendKind {
    fn encode(self) -> u64 {
        match self {
            SendKind::Literal(n) => u64::from(n),
            SendKind::Super(n) => (1 << 32) | u64::from(n),
            SendKind::Special(s) => (2 << 32) | u64::from(s),
        }
    }

    fn decode(word: u64) -> SendKind {
        let n = word as u32;
        match word >> 32 {
            1 => SendKind::Super(n),
            2 => SendKind::Special(n as u16),
            _ => SendKind::Literal(n),
        }
    }
}

/// What an inline cache may record of a send the runtime made (B.6): the receiver's key and the
/// code-modification epoch its lookup ran under. Answered only for a send resolved to a compiled
/// method without a primitive or a marker, whose receiver needed nothing before the lookup.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IcFill {
    /// The receiver's key: its class index, [`immediate_key`]'s, or [`SUPER_KEY`].
    pub key: u32,
    /// The epoch the lookup ran under.
    pub epoch: u64,
}

/// How a send the runtime made went ([`Runtime::send`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SendOutcome {
    /// The send went as an interpreter step answering `Continue` does, no yield asked: a
    /// primitive's answer pushed, or the frames a send pushes; with what an inline cache may
    /// record of it.
    Went(Option<IcFill>),
    /// The runtime kept the step that ends the run ([`EXIT_RESULT`]): a park, an error, a mode
    /// switch, a yield.
    Ended,
}

/// The runtime's half (B.10): what compiled code asks of the interpreter, which `mt-interp`
/// implements in safe code over its interpreter, heap and process. This crate's shims call it
/// with the value stack's length written back and the process's steps synchronised, and read the
/// stacks again afterwards.
pub trait Runtime {
    /// What compiled code reads of the runtime now ([`View`]); `None` where the runtime gives
    /// compiled code no view now, and no code is entered.
    fn view(&mut self) -> Option<View<'_>>;

    /// `createBlock` of block literal `literal` in the top frame, its closure pushed, as the
    /// interpreter's instruction makes it (a point at which a collection may run): `true` to go
    /// on; `false` when it failed and the runtime kept the step that ends the run
    /// ([`EXIT_RESULT`]). The frames and the operands below the closure stay as they were.
    fn create_block(&mut self, process: &mut Process, literal: u32) -> bool;

    /// The send of the top frame's instruction (`send`, `superSend`, `sendSpecial`'s case without
    /// a fast path) with `arity` arguments, as the interpreter's instruction makes it once its
    /// polls passed (compiled code polled), the frame's `pc` already past it: the interpreter's
    /// send — its prelude, its lookup, primitives, markers, `doesNotUnderstand:` —, then its
    /// yield request. A point at which a collection may run. The default ends the run.
    fn send(&mut self, process: &mut Process, kind: SendKind, arity: u32) -> SendOutcome {
        let _ = (process, kind, arity);
        SendOutcome::Ended
    }

    /// The entry point of the top frame's code at its `pc` (B.1's turn, `run_jit`'s look), the
    /// method compiled at its first activation (A.4); `None` where there is none. The default
    /// answers none.
    fn top_entry(&mut self, jit: &mut Jit, process: &mut Process) -> Option<EntryPoint> {
        let _ = (jit, process);
        None
    }

    /// What `InAttempt` code reads of `process`'s attempt (slice WS-J3b1), taken at the entry and
    /// after every helper: [`AttemptView`]. The default knows nothing
    /// ([`AttemptView::UNKNOWN`]): every inline compare fails and every store goes out of line.
    fn attempt_view(&mut self, process: &Process) -> AttemptView {
        let _ = process;
        AttemptView::UNKNOWN
    }

    /// The owned store of `InAttempt` code that missed its window (slice WS-J3b1; ADR-019 C.2,
    /// C.3): `value` into slot `slot` of `object`, whose write the barrier admitted — or an outer
    /// context, which the runtime writes on the program's behalf —, through the attempt's mode,
    /// its old contents undo-logged unless the innermost label allocated the object, as the
    /// interpreter's `rt_set_owned_slot` stores. `true` when stored; `false`, nothing stored, for
    /// any fault, and the interpreter executes the instruction again. Allocates nothing managed:
    /// no collection runs. The default stores nothing.
    fn owned_store(&mut self, process: &mut Process, object: Oop, slot: usize, value: Oop) -> bool {
        let _ = (process, object, slot, value);
        false
    }
}

/// What `InAttempt` code reads of its process's attempt (ADR-036 D.3; slice WS-J3b1), copied into
/// the worker's context at the entry and after every helper call — the only places where the
/// attempt's record or its label's ranges change while compiled code runs: a stamp moves, a
/// collection runs, a layer opens only in Rust, inside a call (ADR-036's notes of the slice).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AttemptView {
    /// The code-modification epoch the attempt began under (ADR-019 B.10), which compiled code
    /// compares with the session's at an inline cache's hit, a backward jump and a sealed
    /// binding's read: a change goes to the interpreter, whose step retries the attempt.
    pub code_epoch: u64,
    /// The window: `[start, end)`, addresses the innermost open label allocated, read under the
    /// worker's current stamp — the range of the label's last hit —, `(0, 0)` for none. A store
    /// into an object inside it needs no undo entry (the label's discard takes the object away)
    /// and is made inline; any other goes to [`Runtime::owned_store`].
    pub owned: (u64, u64),
}

impl AttemptView {
    /// Nothing known: an epoch no session reaches, so that every compare fails, and no window.
    pub const UNKNOWN: AttemptView = AttemptView {
        code_epoch: u64::MAX,
        owned: (0, 0),
    };
}

/// A place compiled code may be entered at (B.1): an entry point of one compiled method or block
/// at one `pc`, as [`Jit::entry`] answers it; only this crate makes one.
#[derive(Clone, Copy, Debug)]
pub struct EntryPoint {
    address: usize,
    pc: u32,
    depth: u32,
    num_temps: u16,
    num_args: u16,
    reserve: u32,
    table: u32,
    index: u32,
    mode: CodeMode,
}

impl EntryPoint {
    /// The mode of the code it enters (slice WS-J3b1).
    pub fn mode(&self) -> CodeMode {
        self.mode
    }
}

/// The counts a report gives (ADR-036 E.5's "read beside"): code compiled, exits by cause, the
/// helpers' sends.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    /// Methods and blocks compiled.
    pub compiled: u64,
    /// Of them, compiled in the `InAttempt` mode (slice WS-J3b1).
    pub attempt_compiled: u64,
    /// Compilations refused (the method runs interpreted).
    pub refused: u64,
    /// The compiled methods' bytecodes, in bytes.
    pub bytecode_bytes: u64,
    /// Their code, in bytes.
    pub code_bytes: u64,
    /// The time spent compiling, in nanoseconds.
    pub compile_ns: u64,
    /// Entries into compiled code from `run_jit`.
    pub entries: u64,
    /// Of them, into `InAttempt` code (slice WS-J3b1).
    pub attempt_entries: u64,
    /// Entries refused by [`Jit::run`]'s check (the frame not as the code expects).
    pub not_entered: u64,
    /// Interpreter steps `run_jit` executed between entries (counted by the runtime).
    pub interpreted: u64,
    /// Exits by cause.
    pub exits: [u64; EXIT_CAUSES],
    /// Sends compiled code made through the send helper (inline caches' misses, sends without a
    /// cache, `sendSpecial`'s cases without a fast path).
    pub helper_sends: u64,
    /// Stores of `InAttempt` code outside its window, made through the runtime
    /// (`helper_store`; slice WS-J3b1).
    pub helper_stores: u64,
    /// Callees the send helper entered directly in compiled code.
    pub entered: u64,
    /// Inline caches filled.
    pub ic_fills: u64,
    /// Records of other workers' compilations this worker mirrored.
    pub mirrored: u64,
    /// The region's flushes this worker made.
    pub flushes: u64,
    /// The steps this worker's JIT quanta ran, compiled and interpreted (slice WS-K80: the
    /// payback rule's count, taken from the quanta's budgets).
    pub steps: u64,
    /// Methods and blocks left interpreted because the region was full and waited for its
    /// payback (slice WS-K80): lookups that found no entry, compilations not made.
    pub deferred: u64,
    /// The most bytes a worker's inline caches took (32 a site, and 96 more for one that saw a
    /// second class; slices WS-K80, WS-SP1): merged by the maximum, not the sum.
    pub ic_bytes: u64,
    /// The most sites of a worker that saw a second class: merged by the maximum.
    pub ic_wide: u64,
    /// The region's code budget, in bytes (slice WS-K80): its size when last read, merged by the
    /// maximum.
    pub budget: u64,
    /// The region's growths (slice WS-K80): merged by the maximum.
    pub grows: u64,
    /// The reference stores compiled under `--low-latency` (ADR-037 F.3; slices WS-Y2, WS-Y5),
    /// each with C.3's predicate inline: what shows a run's code serves the switch.
    pub local_stores: u64,
}

impl Stats {
    /// Adds `other` into `self`.
    pub fn add(&mut self, other: &Stats) {
        self.compiled += other.compiled;
        self.attempt_compiled += other.attempt_compiled;
        self.refused += other.refused;
        self.bytecode_bytes += other.bytecode_bytes;
        self.code_bytes += other.code_bytes;
        self.compile_ns += other.compile_ns;
        self.entries += other.entries;
        self.attempt_entries += other.attempt_entries;
        self.not_entered += other.not_entered;
        self.interpreted += other.interpreted;
        for (a, b) in self.exits.iter_mut().zip(other.exits.iter()) {
            *a += b;
        }
        self.helper_sends += other.helper_sends;
        self.helper_stores += other.helper_stores;
        self.entered += other.entered;
        self.ic_fills += other.ic_fills;
        self.mirrored += other.mirrored;
        self.flushes += other.flushes;
        self.steps += other.steps;
        self.deferred += other.deferred;
        self.ic_bytes = self.ic_bytes.max(other.ic_bytes);
        self.ic_wide = self.ic_wide.max(other.ic_wide);
        self.budget = self.budget.max(other.budget);
        self.grows = self.grows.max(other.grows);
        self.local_stores += other.local_stores;
    }

    /// The exits of every cause.
    pub fn total_exits(&self) -> u64 {
        self.exits.iter().sum()
    }

    /// The counts as one line of `name=value` pairs, the exits by cause among them.
    pub fn line(&self) -> String {
        let mut s = format!(
            "compiled={} refused={} bytecode_bytes={} code_bytes={} compile_ns={} entries={} \
             not_entered={} interpreted={} helper_sends={} entered={} ic_fills={} mirrored={} \
             flushes={} attempt_compiled={} attempt_entries={} helper_stores={} steps={} \
             deferred={} ic_bytes={} budget={} grows={} local_stores={} ic_wide={}",
            self.compiled,
            self.refused,
            self.bytecode_bytes,
            self.code_bytes,
            self.compile_ns,
            self.entries,
            self.not_entered,
            self.interpreted,
            self.helper_sends,
            self.entered,
            self.ic_fills,
            self.mirrored,
            self.flushes,
            self.attempt_compiled,
            self.attempt_entries,
            self.helper_stores,
            self.steps,
            self.deferred,
            self.ic_bytes,
            self.budget,
            self.grows,
            self.local_stores,
            self.ic_wide,
        );
        for (name, n) in EXIT_NAMES.iter().zip(self.exits.iter()).skip(1) {
            s.push_str(&format!(" exit_{name}={n}"));
        }
        s
    }
}

/// How a lookup in the code table went ([`Jit::find_or_add`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lookup {
    /// The entry's index.
    Found(u32),
    /// The table is full or flushing — since slice WS-K80 full until its payback —: the method
    /// runs interpreted until the flush.
    Full,
    /// The runtime's half had no room for the new entry's method (its weak array grows first).
    NoRoom,
}

/// What a worker's mirror holds of an entry ([`Jit::mirror`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mirror {
    /// Compiled, mirrored: entry points answer.
    Compiled,
    /// Refused for good, or not an entry: the method runs interpreted.
    Refused,
    /// Not compiled yet: the runtime reads the method and calls [`Jit::compile`].
    Uncompiled,
}

/// A worker's JIT (A.3's P2): the session's region and code table, this worker's mirror of the
/// records it uses, its continuations' table, its inline caches, its counts and its flag.
pub struct Jit {
    region: Arc<Region>,
    /// The flush count the mirror and the caches belong to.
    flush: u32,
    mirror: Vec<Option<Arc<Compiled>>>,
    conts: Vec<ContTable>,
    /// This worker's copy of the table's indexes, one per mode.
    local: [HashIndex; 2],
    ic: InlineCaches,
    /// The generation this worker's instruction stream is synchronised at (B.6).
    synced: u64,
    /// An `isb` before the next jump into compiled code.
    isb: bool,
    /// The thread `synced` and `isb` were recorded on ([`thread_token`]): a `Jit` moved to
    /// another thread synchronises that thread's instruction stream afresh (the review of
    /// 038eee19: `Jit` is `Send`).
    thread: u64,
    executing: Arc<Executing>,
    stats: Stats,
    /// Steps counted since the last addition to the region's count ([`Jit::count_steps`]).
    steps_pending: u64,
    /// The entries this worker found refused for good, one bit an index (slice WS-K80): answered
    /// [`Mirror::Refused`] without the table's lock until the flush count moves.
    skip: Vec<u64>,
    /// The entries this worker found uncompiled while the region was full, one bit an index:
    /// answered [`Mirror::Refused`] without the table's lock, each a miss, until the flush or
    /// growth count moves.
    wait: Vec<u64>,
    /// The region's growth count this worker's notes belong to (slice WS-K80).
    grows: u32,
    /// Misses counted since the last addition to the region's ([`MISS_BATCH`]).
    misses_pending: u64,
}

impl std::fmt::Debug for Jit {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Jit")
            .field("mirror", &self.mirror.len())
            .field("flush", &self.flush)
            .finish()
    }
}

impl Jit {
    /// A worker's JIT over the session's region.
    pub fn new(region: Arc<Region>) -> Jit {
        let executing = Arc::new(Executing::default());
        let region_grows = region.grows();
        lock(&region.workers).push(Arc::downgrade(&executing));
        Jit {
            flush: region.flush_count(),
            region,
            mirror: Vec::new(),
            conts: Vec::new(),
            local: Default::default(),
            ic: InlineCaches::new(),
            synced: 0,
            // The first entry synchronises the instruction stream.
            isb: true,
            thread: 0,
            executing,
            stats: Stats::default(),
            steps_pending: 0,
            skip: Vec::new(),
            wait: Vec::new(),
            grows: region_grows,
            misses_pending: 0,
        }
    }

    /// The session's region.
    pub fn region(&self) -> &Arc<Region> {
        &self.region
    }

    /// The flush count this worker's mirror and caches belong to, which a frame's code field
    /// carries beside the index (call [`sync`](Self::sync) first).
    pub fn flush_count(&self) -> u32 {
        self.flush
    }

    /// The stamp a frame's code field (`Frame::jit_flush`) carries for code of `mode` under this
    /// worker's flush count: the count with the mode's bit ([`CodeMode::bit`]; slice WS-J3b1), as
    /// a compiled send stamps its callee's frame and a compiled return compares its caller's.
    #[inline]
    pub fn stamp(&self, mode: CodeMode) -> u32 {
        self.flush | mode.bit()
    }

    /// The code-table index frame `frame`'s code field names for code of `mode`, while it carries
    /// [`stamp`](Self::stamp)`(mode)`; `None` for a field of another flush count or of the other
    /// mode — a frame stamped by `Plain` code is looked up again by an `InAttempt` turn, and the
    /// reverse (slice WS-J3b1) — or never stamped.
    #[inline]
    pub fn current(&self, frame: &Frame, mode: CodeMode) -> Option<u32> {
        (frame.jit_flush == self.stamp(mode)).then_some(frame.jit_index)
    }

    /// Whether code is compiled with the exit stress.
    pub fn stress(&self) -> bool {
        self.region.stress
    }

    /// Follows a flush of the region: the mirror, the continuations and the inline caches emptied
    /// when the flush count moved (A.4: every worker's caches emptied), and with them (slice
    /// WS-K80) the notes of entries refused or deferred while the region waited for its payback —
    /// its own index's `ABSENT` notes and the refused entries' bits —, so that a method refused
    /// then compiles after the flush; frames stamped "no entry" under the old count go stale
    /// with every other stamp.
    pub fn sync(&mut self) {
        let flush = self.region.flush_count();
        if flush != self.flush {
            self.mirror.clear();
            self.conts.clear();
            self.local = Default::default();
            self.ic.clear();
            self.skip.clear();
            self.wait.clear();
            self.flush = flush;
        }
        // A growth (slice WS-K80) moves no code: the mirror, the continuations and the inline
        // caches stay; the notes of methods deferred while the region was full go, so that they
        // compile now.
        let grows = self.region.grows();
        if grows != self.grows {
            self.local = Default::default();
            self.wait.clear();
            self.grows = grows;
        }
    }

    /// The region's growth count this worker follows (slice WS-K80; call [`sync`](Self::sync)
    /// first): `mt-interp`'s "no entry" stamp carries it, so that a growth makes the stamp stale.
    pub fn grows(&self) -> u32 {
        self.grows
    }

    /// Counts a miss (slice WS-K80): an activation of a method the full region refused before on
    /// this worker — its note or bit found —, added to the region's count every [`MISS_BATCH`].
    /// A first refusal is no miss: a method activated once (a doit, each compiled once) shows
    /// nothing of a working set that does not fit, and growing for a stream of them would fill
    /// the region with dead code (the census of ADR-036's notes of the slice).
    fn count_miss(&mut self) {
        self.stats.deferred += 1;
        self.misses_pending += 1;
        if self.misses_pending >= MISS_BATCH {
            self.region
                .add_misses(std::mem::take(&mut self.misses_pending));
        }
    }

    /// Counts `steps` a JIT quantum of this worker ran, compiled and interpreted (the quantum's
    /// budget spent, slice WS-K80), adding them to the region's count every 65 536
    /// steps (`STEP_BATCH`): the payback rule's clock ([`PAYBACK_STEPS_PER_BYTE`]).
    pub fn count_steps(&mut self, steps: u64) {
        self.stats.steps += steps;
        self.stats.budget = self.region.budget() as u64;
        self.stats.grows = u64::from(self.region.grows());
        self.steps_pending += steps;
        if self.steps_pending >= STEP_BATCH {
            self.region
                .add_steps(std::mem::take(&mut self.steps_pending));
        }
    }

    /// Whether bit `idx` of `bits` is set.
    fn bit(bits: &[u64], idx: u32) -> bool {
        bits.get(idx as usize / 64)
            .is_some_and(|w| w & (1 << (idx % 64)) != 0)
    }

    /// Sets bit `idx` of `bits`.
    fn set_bit(bits: &mut Vec<u64>, idx: u32) {
        let w = idx as usize / 64;
        if bits.len() <= w {
            bits.resize(w + 1, 0);
        }
        bits[w] |= 1 << (idx % 64);
    }

    /// Notes entry `idx` refused for good under this worker's flush count.
    fn note_skip(&mut self, idx: u32) {
        Jit::set_bit(&mut self.skip, idx);
    }

    /// Notes entry `idx` deferred while the region is full (slice WS-K80): a miss at each later
    /// activation, until the flush or growth count moves.
    fn note_wait(&mut self, idx: u32) {
        Jit::set_bit(&mut self.wait, idx);
        self.stats.deferred += 1;
    }

    /// A quantum's start (B.6): [`sync`](Self::sync), and an `isb` before the next jump into
    /// compiled code when code was published since this worker last synchronised — which covers
    /// the lower frames' code of a process that moved from another worker.
    pub fn quantum(&mut self) {
        self.sync();
        let generation = self.region.generation.load(Ordering::Acquire);
        if generation > self.synced {
            self.synced = generation;
            self.isb = true;
        }
    }

    /// The code-table index of the method or block of identity hash `hash` that `is_it` accepts
    /// (the runtime compares the method it keeps at the index) in mode `mode`, added when absent:
    /// `add` records the method at the new index under the table's lock and answers whether it had
    /// room. Each mode has its own index (slice WS-J3b1), so a lookup of one mode never answers
    /// the other's entry of the same method.
    pub fn find_or_add(
        &mut self,
        hash: u32,
        mode: CodeMode,
        is_it: impl Fn(u32) -> bool,
        add: impl FnOnce(u32) -> bool,
    ) -> Lookup {
        self.sync();
        let m = mode.index();
        if let Some(idx) = self.local[m].find(hash, &|i| i != ABSENT && is_it(i)) {
            return Lookup::Found(idx);
        }
        // A hash this worker found absent while the region waited for its payback (slice WS-K80)
        // answers at once, without the table's lock, until the flush count moves; an entry of
        // another method of the same hash is found above first.
        if self.local[m].find(hash, &|i| i == ABSENT).is_some() {
            self.count_miss();
            return Lookup::Full;
        }
        let region = Arc::clone(&self.region);
        let mut table = lock(&region.table);
        // The flush count read under the lock: a flush between `sync` and here is followed.
        if region.flush_count() != self.flush {
            drop(table);
            self.sync();
            return Lookup::Full;
        }
        if let Some(idx) = table.index[m].find(hash, &is_it) {
            self.local[m].insert(hash, idx);
            return Lookup::Found(idx);
        }
        // A flush waiting for its rewind: taken now if no worker executes compiled code.
        if table.rewind_pending && !region.try_rewind(&mut table) {
            return Lookup::Full;
        }
        // Full, until the payback's flush or a growth (slice WS-K80): no entry added, the hash
        // noted, a miss.
        if region.full.load(Ordering::Relaxed) || table.entries.len() >= region.max_entries() {
            region.mark_full(&mut table);
            drop(table);
            self.local[m].insert(hash, ABSENT);
            self.stats.deferred += 1;
            return Lookup::Full;
        }
        let Ok(idx) = u32::try_from(table.entries.len()) else {
            return Lookup::Full;
        };
        if !add(idx) {
            return Lookup::NoRoom;
        }
        table.entries.push(Entry {
            state: State::Uncompiled,
            mode,
            hash,
        });
        table.index[m].insert(hash, idx);
        self.local[m].insert(hash, idx);
        Lookup::Found(idx)
    }

    /// Runs `f` under the code table's lock, which every entry's addition holds while the
    /// runtime records the entry's method ([`find_or_add`](Self::find_or_add)'s `add`): the
    /// runtime replaces the array of its half of the table there, so that no addition meanwhile
    /// writes into the array it leaves.
    pub fn with_table<T>(&self, f: impl FnOnce() -> T) -> T {
        let _table = lock(&self.region.table);
        f()
    }

    /// What this worker holds of entry `idx`, mirroring a record another worker compiled.
    pub fn mirror(&mut self, idx: u32) -> Mirror {
        if self.mirror.get(idx as usize).is_some_and(Option::is_some) {
            return Mirror::Compiled;
        }
        // Refused, or deferred while the region is full (slice WS-K80): noted once under this
        // flush count (and growth count), answered without the table's lock.
        if Jit::bit(&self.skip, idx) {
            return Mirror::Refused;
        }
        if Jit::bit(&self.wait, idx) {
            self.count_miss();
            return Mirror::Refused;
        }
        let region = Arc::clone(&self.region);
        let table = lock(&region.table);
        if region.flush_count() != self.flush {
            return Mirror::Refused;
        }
        let state = table.entries.get(idx as usize).map(|e| e.state.clone());
        let full = region.full.load(Ordering::Relaxed);
        drop(table);
        match state {
            Some(State::Compiled(record)) => {
                self.stats.mirrored += 1;
                self.hold(idx, record);
                Mirror::Compiled
            }
            // Nothing is compiled while the region is full (slice WS-K80): the method runs
            // interpreted until the flush.
            Some(State::Uncompiled) if full => {
                self.note_wait(idx);
                Mirror::Refused
            }
            Some(State::Uncompiled) => Mirror::Uncompiled,
            Some(State::Refused) => {
                self.note_skip(idx);
                Mirror::Refused
            }
            None => Mirror::Refused,
        }
    }

    /// Records `record` as entry `idx`'s code in this worker's mirror and continuations, its
    /// inline caches' sites covered, an `isb` planned when its generation is newer than this
    /// worker's instruction stream.
    fn hold(&mut self, idx: u32, record: Arc<Compiled>) {
        let i = idx as usize;
        if self.mirror.len() <= i {
            self.mirror.resize(i + 1, None);
            self.conts.resize(i + 1, ContTable::default());
        }
        self.conts[i] = ContTable {
            records: record.conts.as_ptr() as usize,
            len: record.conts.len(),
        };
        let sites = record.sites as usize + record.conts.len();
        if self.ic.own.len() < sites {
            self.ic.own.resize(sites, IcEntry::EMPTY);
            self.count_ic_bytes();
        }
        if record.generation > self.synced {
            self.synced = record.generation;
            self.isb = true;
        }
        self.mirror[i] = Some(record);
    }

    /// Counts the most bytes this worker's inline caches took, and the most sites with a block.
    fn count_ic_bytes(&mut self) {
        let wide = self.ic.more.len() - 1;
        let bytes = std::mem::size_of_val(&self.ic.own[..]) + wide * std::mem::size_of::<IcBlock>();
        self.stats.ic_bytes = self.stats.ic_bytes.max(bytes as u64);
        self.stats.ic_wide = self.stats.ic_wide.max(wide as u64);
    }

    /// Refuses entry `idx` for good without compiling it (its method could not be read): it runs
    /// interpreted.
    pub fn refuse(&mut self, idx: u32) {
        let mut table = lock(&self.region.table);
        if self.region.flush_count() != self.flush {
            return;
        }
        if let Some(e) = table.entries.get_mut(idx as usize)
            && matches!(e.state, State::Uncompiled)
        {
            e.state = State::Refused;
            self.stats.refused += 1;
        }
    }

    /// Compiles entry `idx` from `info` (A.4: at its first activation), under the table's lock,
    /// unless another worker did meanwhile: `Ok` once this worker mirrors its code. `Err` when its
    /// bytecodes cannot be compiled (the entry refused for good) or the region is full or still
    /// flushing (the entry left uncompiled; since slice WS-K80 the region marked full, its flush
    /// asked for once its code paid for itself, [`PAYBACK_STEPS_PER_BYTE`]).
    pub fn compile(&mut self, idx: u32, info: &MethodInfo<'_>) -> Result<(), CompileError> {
        let region = Arc::clone(&self.region);
        let mut table = lock(&region.table);
        if region.flush_count() != self.flush {
            return Err(CompileError::RegionFull);
        }
        let mode = match table
            .entries
            .get(idx as usize)
            .map(|e| (e.state.clone(), e.mode))
        {
            Some((State::Compiled(record), _)) => {
                drop(table);
                self.stats.mirrored += 1;
                self.hold(idx, record);
                return Ok(());
            }
            Some((State::Refused, _)) | None => return Err(CompileError::Unverified),
            Some((State::Uncompiled, mode)) => mode,
        };
        if table.rewind_pending && !region.try_rewind(&mut table) {
            return Err(CompileError::RegionFull);
        }
        // Full, until the payback's flush (slice WS-K80): refused before any work, the entry
        // noted so that this worker asks no more until the flush count moves.
        if region.full.load(Ordering::Relaxed) {
            drop(table);
            self.note_wait(idx);
            return Err(CompileError::RegionFull);
        }
        let started = std::time::Instant::now();
        let sites = table.sites;
        // ADR-037 F.3 (slice WS-Y2): `Plain` code with C.3's predicate under `--low-latency`.
        let compiled = templates::compile_as(
            info,
            region.stress,
            region.exit,
            region.helper,
            helper_addresses(region.floats),
            sites,
            mode,
            region.low_latency() && mode == CodeMode::Plain,
            // ADR-037 A.4 (slice WS-Y3): every mode's code under the switch locates space 3.
            region.low_latency(),
        );
        self.stats.compile_ns += u64::try_from(started.elapsed().as_nanos()).unwrap_or(u64::MAX);
        let out = match compiled {
            Ok(out) => out,
            Err(e) => {
                self.stats.refused += 1;
                table.entries[idx as usize].state = State::Refused;
                return Err(e);
            }
        };
        let nsites = u32::try_from(out.conts.len()).unwrap_or(u32::MAX);
        let Some(end) = sites.checked_add(nsites).filter(|&end| end <= MAX_SITES) else {
            table.sites_full = true;
            region.mark_full(&mut table);
            drop(table);
            self.note_wait(idx);
            return Err(CompileError::RegionFull);
        };
        // Code larger than the region can ever be would ask for a flush at every look: refused
        // for good.
        if out.bytes.len() > region.limit {
            self.stats.refused += 1;
            table.entries[idx as usize].state = State::Refused;
            return Err(CompileError::RegionFull);
        }
        let mut appended = region.append(&out.bytes);
        // Code larger than the region's whole size grows it at once (slice WS-K80).
        if appended.is_none() && region.grow_to_fit(&mut table, out.bytes.len()) {
            appended = region.append(&out.bytes);
        }
        let Some(base) = appended else {
            region.mark_full(&mut table);
            drop(table);
            self.note_wait(idx);
            return Err(CompileError::RegionFull);
        };
        let generation = region.generation.fetch_add(1, Ordering::AcqRel) + 1;
        let record = Arc::new(Compiled {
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
            conts: out
                .conts
                .iter()
                .map(|c| Cont {
                    address: if c.entry == u32::MAX {
                        0
                    } else {
                        (base + c.entry as usize) as u64
                    },
                    pc: c.pc,
                    depth: c.depth,
                    temps: u32::from(info.num_temps),
                    room: out.max_depth + 1 - c.depth.min(out.max_depth + 1),
                    pad: 0,
                })
                .collect(),
            num_temps: info.num_temps,
            num_args: info.num_args,
            max_depth: out.max_depth,
            generation,
            sites,
            mode,
            bytes: out.bytes.len(),
        });
        let entry = &mut table.entries[idx as usize];
        entry.state = State::Compiled(Arc::clone(&record));
        let hash = entry.hash;
        table.sites = end;
        // The growth rule's measure (slice WS-K80): a compilation, a miss when the last flush took
        // the method's code.
        table.compiled += 1;
        if table.previous.binary_search(&hash).is_ok() {
            table.misses += 1;
        }
        drop(table);
        self.stats.compiled += 1;
        if mode == CodeMode::InAttempt {
            self.stats.attempt_compiled += 1;
        }
        self.stats.bytecode_bytes += info.bytecodes.len() as u64;
        self.stats.code_bytes += out.bytes.len() as u64;
        self.stats.local_stores += u64::from(out.local_stores);
        self.hold(idx, record);
        Ok(())
    }

    /// The entry point of entry `idx`'s code at `pc`, if this worker mirrors it and `pc` is one
    /// (B.1); with `resume`, past the exit stress's exit there (the re-entry after
    /// [`EXIT_STRESS`]).
    pub fn entry(&self, idx: u32, pc: u32, resume: bool) -> Option<EntryPoint> {
        let code = self.mirror.get(idx as usize)?.as_ref()?;
        let k = code.entries.binary_search_by_key(&pc, |e| e.pc).ok()?;
        let e = code.entries[k];
        Some(EntryPoint {
            address: if resume { e.resume } else { e.entry },
            pc,
            depth: e.depth,
            num_temps: code.num_temps,
            num_args: code.num_args,
            reserve: code.max_depth + 1,
            table: self.flush,
            index: idx,
            mode: code.mode,
        })
    }

    /// Whether the top frame of `process` is as entry point `at` expects (B.10): a method or
    /// block activation with the code's temporaries at the entry's `pc` with exactly the operand
    /// depth the code's analysis gives there, under this worker's flush count.
    fn fits(&self, process: &Process, at: &EntryPoint) -> bool {
        at.table == self.flush
            && process.frames.last().is_some_and(|f| {
                matches!(f.kind, FrameKind::Method | FrameKind::Block)
                    && f.num_temps == at.num_temps
                    && f.pc == at.pc
                    && process.stack.len()
                        == f.base as usize + usize::from(f.num_temps) + at.depth as usize
            })
    }

    /// B.6 on the calling thread: a `Jit` another thread used last owes this one an `isb` (its
    /// record of the generation it synchronised at is that thread's), taken at the next entry.
    fn on_this_thread(&mut self) {
        let thread = thread_token();
        if self.thread != thread {
            self.thread = thread;
            self.synced = self.region.generation.load(Ordering::Acquire);
            self.isb = true;
        }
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

    /// Flushes the region (A.4; [`Region::flush`]) and follows the flush.
    pub fn flush(&mut self) {
        self.region.flush();
        self.stats.flushes += 1;
        self.sync();
    }

    /// The worker comes back into compiled code (from `run`'s entry, or a helper's return): its
    /// flag set, then the flush count read; `false`, its flag cleared again, when the count is no
    /// longer `flush` — the code it would run may be taken back.
    fn enter_code(&self, flush: u32) -> bool {
        self.executing.0.store(true, Ordering::SeqCst);
        if self.region.flush.load(Ordering::SeqCst) == flush {
            return true;
        }
        self.executing.0.store(false, Ordering::SeqCst);
        false
    }

    /// The worker leaves compiled code (into a helper, or out of `run`).
    fn leave_code(&self) {
        self.executing.0.store(false, Ordering::SeqCst);
    }

    /// Records an inline cache's fill at `site` (B.6): the send's resolution `at`, a compiled
    /// method's code at `pc` 0 entered for a frame of its own, with `arity` arguments.
    fn fill_ic(&mut self, site: u64, fill: IcFill, at: &EntryPoint, arity: u32) {
        let Some(site) = usize::try_from(site)
            .ok()
            .filter(|&s| s < self.ic.own.len())
        else {
            return;
        };
        if at.pc != 0
            || u32::from(at.num_args) != arity
            || at.num_temps < at.num_args
            || fill.key == EMPTY_KEY
        {
            return;
        }
        // A callee that needs more room than an entry can say is entered by the helper each time.
        let extra = u32::from(at.num_temps - at.num_args) + at.reserve;
        let Ok(extra) = u16::try_from(extra) else {
            return;
        };
        self.stats.ic_fills += 1;
        let blocks = self.ic.more.len();
        let slot = (self.ic).slot(site, fill.key, fill.epoch, self.stats.ic_fills);
        *slot = IcEntry {
            key: fill.key,
            index: at.index,
            epoch: fill.epoch,
            entry: at.address as u64,
            temps: at.num_temps,
            extra,
            more: slot.more,
        };
        if self.ic.more.len() > blocks {
            self.count_ic_bytes();
        }
    }

    /// Enters compiled code at `at` for `process` with `budget` steps of its quantum (B.1, B.3):
    /// the exit's cause and the steps compiled code charged, already added to `Process.steps`;
    /// `None`, entering nothing, when the top frame is not as the code expects there (a method or
    /// block activation with the code's temporaries at the entry's `pc` and operand depth), the
    /// region was flushed since the entry was looked up, or the runtime gives no view.
    pub fn run(
        &mut self,
        process: &mut Process,
        rt: &mut dyn Runtime,
        at: EntryPoint,
        budget: i64,
    ) -> Option<(u32, i64)> {
        if !self.fits(process, &at) {
            self.stats.not_entered += 1;
            return None;
        }
        // ADR-036 D.2, D.3 (slice WS-J3b1): a run is one mode, its code's, and inside an attempt
        // exactly when the process is.
        debug_assert_eq!(
            process.txn.is_some(),
            at.mode == CodeMode::InAttempt,
            "compiled code of the {:?} mode entered for a process {} an attempt",
            at.mode,
            if process.txn.is_some() {
                "inside"
            } else {
                "outside"
            },
        );
        self.on_this_thread();
        let view = rt.view()?;
        // The room the code's deepest point needs above the entry's operands (the code checks no
        // capacity of its own there).
        process.stack.reserve(at.reserve as usize);
        let mut ctx = Ctx::new(budget);
        ctx.reserve = at.reserve as usize;
        // The mode's bit beside the flush count (slice WS-J3b1): the compiled send's stamp of its
        // callee's frame and the compiled return's check of its caller's carry it.
        ctx.flush = u64::from(self.flush | at.mode.bit());
        ctx.lend(process);
        ctx.lend_jit(self);
        ctx.take(&view);
        ctx.take_attempt(process, rt);
        if !self.enter_code(at.table) {
            self.stats.not_entered += 1;
            return None;
        }
        ctx.isb = u64::from(std::mem::take(&mut self.isb));
        self.stats.entries += 1;
        if at.mode == CodeMode::InAttempt {
            self.stats.attempt_entries += 1;
        }
        let trampoline = self.region.trampoline;
        ctx.process = std::ptr::from_mut(process);
        // SAFETY: only the trait object's lifetime is erased; the pointer is used by the shims
        // while compiled code runs below, inside this call, while `rt` stays borrowed by it.
        ctx.rt = unsafe {
            std::mem::transmute::<*mut (dyn Runtime + '_), *mut (dyn Runtime + 'static)>(
                std::ptr::from_mut(rt),
            )
        };
        ctx.jit = std::ptr::from_mut(self);
        // SAFETY: `trampoline` is the entry trampoline compiled into the session's region and
        // published (written with the thread's protection off, then made coherent) when the
        // region was made, in the part no flush takes back, and the region outlives this call
        // (`self.region`); it follows the C calling convention, saves and restores the
        // callee-saved registers, keeps the stack pointer 16-aligned and returns once, with the
        // exit's cause, after an `isb` when `ctx.isb` asks (B.6). `at.address` is an entry point
        // of a record this worker mirrors, compiled under the flush count `at.table`, which
        // `enter_code` found current after setting this worker's flag, so no flush takes the code
        // back while it runs (`Region::try_rewind`). What the code touches: the frame records
        // (inside the frame stack's storage: the top, the caller found below it, a callee pushed
        // within the capacity it checks), the value stack within its capacity — the entry check
        // above vouches that the stack holds the frame's temporaries and exactly the operands the
        // code's analysis gives at this `pc`, the reserve gives room for its deepest point,
        // reserved again by the shims after every call of the runtime, and compiled sends and
        // returns check the room their frames need — and its header's length, which it writes back
        // (≤ capacity, every element below written as a word, which any `Oop` is); heap words
        // through `locate`'s checks and a slot's bounds, and the code table's methods through the
        // view's body (`View::methods`, an index checked against its length); this worker's own
        // inline caches and continuations (`ctx.lend_jit`, each index checked against its
        // length); the words the view and `ctx.lend` name (the attention word, the space table,
        // the epoch, the process's mask depth, request word, tag sets, frame stack header and
        // epoch): the process's taken from `process`, borrowed by this call, and the runtime's
        // from a view that borrowed what the runtime holds, all taken again after every call of
        // the runtime, the only code that runs between. It jumps only to addresses of this
        // worker's records (inline caches, continuations, the shims' answers). `process`, `rt`
        // and `self` are not used between here and the return but through `ctx`'s pointers, by
        // the shims.
        let cause = unsafe {
            let enter: unsafe extern "C" fn(*mut Ctx, usize) -> u64 = std::mem::transmute::<
                usize,
                unsafe extern "C" fn(*mut Ctx, usize) -> u64,
            >(trampoline);
            enter(&raw mut ctx, at.address)
        } as u32;
        self.leave_code();
        ctx.sync(process);
        assert!(
            process.stack.len() <= process.stack.capacity()
                && process.frames.len() <= process.frames.capacity(),
            "compiled code left a stack past its capacity"
        );
        let consumed = budget - ctx.budget;
        if let Some(count) = self.stats.exits.get_mut(cause as usize) {
            *count += 1;
        }
        Some((cause, consumed))
    }
}

/// The context compiled code runs with (B.10), its address in `x19` (`rbx` on x86-64): the value
/// stack's header, the top frame record, the quantum's budget and the words compiled code reads,
/// then the Rust side's pointers for the shims. Built at every entry, refreshed after every helper
/// call.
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
    /// `Process.frames`' address (`mt_process::FrameStack`: the records' header, then the
    /// generation counter).
    pub(crate) frames: usize,
    /// `Process.epoch`'s address (a `u64`): the attempt epoch a pushed frame copies.
    pub(crate) epoch: usize,
    /// The session's code-modification epoch's address (an `AtomicU64`).
    pub(crate) code_epoch: usize,
    /// The code table's methods: the first word's address, two words an entry (method,
    /// bytecodes).
    pub(crate) methods: usize,
    /// Their count in words.
    pub(crate) methods_len: usize,
    /// This worker's inline caches, each site's own entry: the first's address.
    pub(crate) ic: usize,
    /// Their count.
    pub(crate) ic_len: usize,
    /// This worker's continuations' tables, by entry index: the first's address.
    pub(crate) conts: usize,
    /// Their count.
    pub(crate) conts_len: usize,
    /// The flush count the worker's code and caches belong to, with the running code's mode's bit
    /// ([`MODE_BIT`] for `InAttempt`; slice WS-J3b1): the stamp compiled sends write into their
    /// callees' frames and the value compiled returns compare their callers' with.
    pub(crate) flush: u64,
    /// 1 when the process's handler list is empty (a compiled return links only then).
    pub(crate) handlers_empty: u64,
    /// 1 when the entry trampoline synchronises first (B.6): an `isb`, `cpuid` on x86-64.
    pub(crate) isb: u64,
    /// The room above the value stack's length reserved again after every call of the runtime:
    /// the running code's deepest point, written by compiled code before every helper call.
    pub(crate) reserve: usize,
    /// `InAttempt` code's copy of its attempt's code epoch ([`AttemptView::code_epoch`]; slice
    /// WS-J3b1), taken at the entry and after every helper.
    pub(crate) attempt_epoch: u64,
    /// `InAttempt` code's window ([`AttemptView::owned`]), its start and end.
    pub(crate) own_lo: u64,
    pub(crate) own_hi: u64,
    /// The budget at the last synchronisation of `Process.steps`.
    synced_budget: i64,
    /// The record `frame_top` names when a helper left no frame: compiled code's reload reads it
    /// harmlessly before it exits on the helper's answer.
    empty: Frame,
    process: *mut Process,
    rt: *mut (dyn Runtime + 'static),
    jit: *mut Jit,
    /// Space 3's base, `base + 3·SPACE_STRIDE` (ADR-037 A.4, C.3 (i); slice WS-Y2): what the
    /// predicate of `Plain` code compiled under `--low-latency` subtracts from a stored value.
    /// Last, so that no field compiled code read before the switch moves.
    pub(crate) local_base: u64,
    /// Space 3's owner table's first word (ADR-037 A.4, C.3 (ii); slice WS-Y3): a word a granule,
    /// which the predicate's (ii) compares with [`running_domain`](Self::running_domain).
    pub(crate) local_owner: u64,
    /// The running domain's owner entry (ADR-037 C.3's last bullet; slice WS-Y3): the domain's
    /// number, an L chunk's entry; `u64::MAX`, which no entry is, where the worker runs none.
    pub(crate) running_domain: u64,
    /// Space 3's escaped bitmap's first word (ADR-037 C.3 (ii); slice WS-Y4): the predicate reads
    /// a holder's bit where its granule's entry is the running domain's LX.
    pub(crate) local_escaped: u64,
    /// This worker's inline caches, the blocks of the sites that saw more than one class: the first's
    /// address.
    pub(crate) ic_more: usize,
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
            frames: 0,
            epoch: 0,
            code_epoch: 0,
            methods: 0,
            methods_len: 0,
            ic: 0,
            ic_len: 0,
            conts: 0,
            conts_len: 0,
            flush: 0,
            handlers_empty: 0,
            isb: 0,
            reserve: 0,
            attempt_epoch: AttemptView::UNKNOWN.code_epoch,
            own_lo: 0,
            own_hi: 0,
            synced_budget: budget,
            empty: Frame::new(FrameKind::Method, Oop::NULL, 0, 0, Oop::NULL),
            process: std::ptr::null_mut(),
            rt: std::ptr::null_mut::<Unset>() as *mut (dyn Runtime + 'static),
            jit: std::ptr::null_mut(),
            local_base: 0,
            local_owner: 0,
            running_domain: u64::MAX,
            local_escaped: 0,
            ic_more: 0,
        }
    }

    /// The process's addresses compiled code reads, taken by safe code from `process` (B.10).
    fn lend(&mut self, process: &mut Process) {
        self.stack = std::ptr::from_mut(&mut process.stack) as usize;
        self.frames = std::ptr::from_mut(&mut process.frames) as usize;
        self.frame_top = match process.frames.last_mut() {
            Some(top) => std::ptr::from_mut(top) as usize,
            None => std::ptr::from_ref(&self.empty) as usize,
        };
        self.epoch = std::ptr::from_ref(&process.epoch) as usize;
        self.mask_depth = std::ptr::from_ref(&process.cancel.mask_depth) as usize;
        self.request = std::ptr::from_ref(process.cancel.request_word()) as usize;
        self.cache_rd = process.authority.cache_rd.as_ptr() as usize;
        self.cache_wr = process.authority.cache_wr.as_ptr() as usize;
        self.handlers_empty = u64::from(process.handlers.is_empty());
    }

    /// The worker's tables compiled code reads: its inline caches and continuations.
    fn lend_jit(&mut self, jit: &Jit) {
        self.ic = jit.ic.own.as_ptr() as usize;
        self.ic_len = jit.ic.own.len();
        self.ic_more = jit.ic.more.as_ptr() as usize;
        self.conts = jit.conts.as_ptr() as usize;
        self.conts_len = jit.conts.len();
    }

    /// The runtime's words compiled code reads.
    fn take(&mut self, view: &View<'_>) {
        self.attention = view.heap.attention();
        self.nil = view.nil.raw();
        self.true_object = view.true_object.raw();
        self.false_object = view.false_object.raw();
        self.space_base = view.heap.base();
        self.local_base = view
            .heap
            .base()
            .wrapping_add(mt_heap::LOCAL_SPACE as u64 * mt_heap::SPACE_STRIDE);
        self.spaces = view.heap.spaces();
        // ADR-037 C.3 (ii) (slice WS-Y3): the owner table and the running domain of the quantum.
        self.local_owner = view.heap.local_owner() as u64;
        self.local_escaped = view.heap.local_escaped() as u64;
        self.running_domain = match view.heap.running_domain() {
            0 => u64::MAX,
            d => u64::from(d),
        };
        self.methods = view.methods.as_ptr() as usize;
        self.methods_len = view.methods.len();
        self.code_epoch = std::ptr::from_ref(view.code_epoch) as usize;
    }

    /// What `InAttempt` code reads of its attempt, taken from the runtime (slice WS-J3b1): at the
    /// entry and after every helper call, for `InAttempt` code alone.
    fn take_attempt(&mut self, process: &Process, rt: &mut dyn Runtime) {
        if self.mode() == CodeMode::InAttempt {
            let view = rt.attempt_view(process);
            self.attempt_epoch = view.code_epoch;
            (self.own_lo, self.own_hi) = view.owned;
        }
    }

    /// The flush count of the code running ([`flush`](Self::flush) without the mode's bit).
    fn table(&self) -> u32 {
        self.flush as u32 & !MODE_BIT
    }

    /// The mode of the code running (the mode's bit in [`flush`](Self::flush)).
    fn mode(&self) -> CodeMode {
        if self.flush as u32 & MODE_BIT == 0 {
            CodeMode::Plain
        } else {
            CodeMode::InAttempt
        }
    }

    /// Adds the steps compiled code charged since the last synchronisation to `Process.steps`.
    fn sync(&mut self, process: &mut Process) {
        let charged = self.synced_budget - self.budget;
        process.steps = process.steps.wrapping_add(charged as u64);
        self.synced_budget = self.budget;
    }
}

/// The helpers' addresses, which compiled code calls through the helper trampoline.
#[derive(Clone, Copy)]
pub(crate) struct Helpers {
    pub(crate) create_block: usize,
    pub(crate) send: usize,
    pub(crate) store: usize,
    /// The region's Float routines (`compile::FLOAT_SPECIALS`), which compiled code calls itself.
    pub(crate) floats: compile::FloatRoutines,
}

fn helper_addresses(floats: compile::FloatRoutines) -> Helpers {
    Helpers {
        floats,
        create_block: helper_create_block as *const () as usize,
        send: helper_send as *const () as usize,
        store: helper_store as *const () as usize,
    }
}

/// A helper's answer, in `x0` and `x1` (AAPCS64 returns a 16-byte composite in two registers;
/// Microsoft's x64 convention through a buffer whose address the caller passes first, which the
/// helper trampoline reads into `rax` and `rdx`): the cause, a code address or 0 to go on, or
/// [`ABORT`]; and 1 for an `isb` (`cpuid` on x86-64) before compiled code goes on (B.6) — after
/// [`ABORT`] the exit's cause ([`EXIT_RESULT`] when the run ended, [`EXIT_FLUSHED`] else).
#[repr(C)]
pub(crate) struct Answer {
    a: u64,
    b: u64,
}

/// The context, the process, the runtime and the worker's JIT a helper works with.
///
/// # Safety
///
/// `ctx` is the live context of the `Jit::run` call that runs compiled code below on this
/// thread, which does not use what its pointers name until compiled code returns to it.
unsafe fn parts<'a>(
    ctx: *mut Ctx,
) -> (
    &'a mut Ctx,
    &'a mut Process,
    &'a mut dyn Runtime,
    &'a mut Jit,
) {
    // SAFETY: the function's contract: `ctx` is the live context of the running `Jit::run`
    // call, suspended in compiled code below this call; nothing else refers to it now.
    let ctx = unsafe { &mut *ctx };
    // SAFETY: `ctx.process`, `ctx.rt` and `ctx.jit` point at the distinct values `Jit::run`
    // borrowed for this entry, which it does not use until compiled code returns to it; the
    // references made here end before the helper returns into compiled code.
    let (process, rt, jit) = unsafe { (&mut *ctx.process, &mut *ctx.rt, &mut *ctx.jit) };
    (ctx, process, rt, jit)
}

/// The end of every helper: the process's addresses and the runtime's view taken afresh, then
/// back into compiled code — or out of it at once ([`ABORT`]) when the region was flushed while
/// the helper ran (the code may be taken back) —, with an `isb` when a newer generation was
/// mirrored (B.6).
fn back_into_code(
    ctx: &mut Ctx,
    process: &mut Process,
    rt: &mut dyn Runtime,
    jit: &mut Jit,
    answer: u64,
) -> Answer {
    ctx.lend(process);
    ctx.lend_jit(jit);
    let answer = match rt.view() {
        Some(view) => {
            ctx.take(&view);
            answer
        }
        // A runtime that gives no view now: compiled code exits at once, reading no heap word.
        None => u64::from(EXIT_RESULT),
    };
    // The attempt's epoch and window again (slice WS-J3b1): the call may have moved the worker's
    // stamp, collected, opened or closed a layer.
    ctx.take_attempt(process, rt);
    // Out of compiled code at once — the run's end kept (the review of 038eee19: a send that
    // ended the run during a flush answered `flushed`) — when the region was flushed during the
    // call, or the JIT the runtime was lent is no longer one of the context's flush count (a safe
    // runtime may swap it: its caches and continuations may name code the flush took back).
    let flush = ctx.table();
    if jit.flush != flush || !jit.enter_code(flush) {
        let cause = if answer == u64::from(EXIT_RESULT) {
            EXIT_RESULT
        } else {
            EXIT_FLUSHED
        };
        return Answer {
            a: ABORT,
            b: u64::from(cause),
        };
    }
    // ADR-036 D.2, D.3 (slice WS-J3b1; the review's finding 3): where execution goes on in
    // compiled code — the helper's answer 0 or a callee's code —, the process is inside an attempt
    // exactly when the running code is `InAttempt` code. An answer that leaves compiled code
    // asserts nothing: a send of `atomic:` from `Plain` code ends the run with `txn` set.
    debug_assert!(
        !(answer == 0 || answer >= EXIT_CAUSES as u64)
            || process.txn.is_some() == (ctx.mode() == CodeMode::InAttempt),
        "a helper went on in {:?} code for a process {} an attempt",
        ctx.mode(),
        if process.txn.is_some() {
            "inside"
        } else {
            "outside"
        },
    );
    // B.6 on this thread (the re-review of def8e510): a runtime may have run the JIT it was lent
    // on another thread meanwhile, whose record of the generation it synchronised at is not this
    // thread's.
    jit.on_this_thread();
    Answer {
        a: answer,
        b: u64::from(std::mem::take(&mut jit.isb)),
    }
}

/// `createBlock`'s helper (A.5): the runtime's `create_block`, a point at which a collection may
/// run. `0` to go on, [`EXIT_RESULT`] when the runtime kept the step that ends the run. `depth` is
/// the operand depth compiled code expects after the closure's push, checked.
///
/// # Safety
///
/// Called by compiled code alone, through the helper trampoline, with the context of the
/// [`Jit::run`] call that runs it on this thread; compiled code has written the value stack's
/// length, the budget and its reserve into it and holds no reference to anything the context
/// points at.
unsafe extern "C" fn helper_create_block(ctx: *mut Ctx, literal: u64, depth: u64) -> Answer {
    // SAFETY: the function's contract is `parts`'.
    let (ctx, process, rt, jit) = unsafe { parts(ctx) };
    jit.leave_code();
    ctx.sync(process);
    let frames = process.frames.len();
    let before = process.frames.last().map(|f| (f.base, f.num_temps, f.kind));
    let done = rt.create_block(process, literal as u32);
    if !done {
        return back_into_code(ctx, process, rt, jit, u64::from(EXIT_RESULT));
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
    // is its length), and compiled code checks no capacity of its own here. One compare where the
    // room is there.
    process.stack.reserve(ctx.reserve);
    back_into_code(ctx, process, rt, jit, 0)
}

/// The owned store's helper (slice WS-J3b1; ADR-019 C.2, C.3): `InAttempt` code's store whose
/// object lies outside its window, the top of the value stack into slot `slot` of `object`
/// through [`Runtime::owned_store`] — the receiver's instance variable after the barrier's
/// admission, or an outer context's temporary. `next` is the instruction's following `pc`, bit
/// 32 set for a store that pops. Compiled code charged the instruction and wrote the frame's `pc`
/// as the instruction's before the call (`createBlock`'s discipline, ADR-036's notes of the
/// slice), so that an exit at the helper's return — a flush meanwhile — leaves the frame as the
/// interpreter would: on a store the helper pops and advances the `pc` to `next`, and `0` goes
/// on; on a refusal nothing is stored, the instruction's charge is given back and
/// [`EXIT_STEP_MISS`] leaves the instruction to the interpreter. No collection runs here.
///
/// # Safety
///
/// As [`helper_create_block`]'s.
unsafe extern "C" fn helper_store(ctx: *mut Ctx, object: u64, slot: u64, next: u64) -> Answer {
    // SAFETY: the function's contract is `parts`'.
    let (ctx, process, rt, jit) = unsafe { parts(ctx) };
    jit.leave_code();
    ctx.sync(process);
    jit.stats.helper_stores += 1;
    let frames = process.frames.len();
    let before = process.frames.last().map(|f| (f.base, f.num_temps, f.kind));
    let depth = process.stack.len();
    let stored = match process.stack.last().copied() {
        Some(value) => rt.owned_store(process, Oop::from_raw(object), slot as usize, value),
        None => false,
    };
    if !stored {
        // Nothing stored: the instruction's charge back (its earlier instructions' stays), the
        // frame's `pc` the instruction's, the interpreter's step executing it from its start.
        ctx.budget += 1;
        ctx.sync(process);
        return back_into_code(ctx, process, rt, jit, u64::from(EXIT_STEP_MISS));
    }
    // A store made is never left to the interpreter to make again (its undo entry would log the
    // new contents as the old): the contract is the frames and the operands as they were.
    assert!(
        process.frames.len() == frames
            && process.frames.last().map(|f| (f.base, f.num_temps, f.kind)) == before
            && process.stack.len() == depth,
        "the runtime's owned_store left the frames or the operands otherwise than the JIT's \
         contract says (slice WS-J3b1)"
    );
    if next >> 32 != 0 {
        process.stack.pop();
    }
    if let Some(frame) = process.frames.last_mut() {
        frame.pc = next as u32;
    }
    back_into_code(ctx, process, rt, jit, 0)
}

/// The send helper (A.5, B.1): the runtime's send of the top frame's instruction ([`SendKind`] in
/// `kind`'s encoding, `arity` arguments), a point at which a collection may run, with the frame's
/// `pc`, its continuation's `pc` and site already written by compiled code. Answers:
///
/// - `0`: the send answered in place (a primitive's value pushed): compiled code goes on at the
///   continuation, the frame and its operands as compiled code counts them (`depth` after the
///   send), checked;
/// - a code address: the send pushed one method or block activation, whose code at `pc` 0 this
///   worker mirrors and whose frame fits it (as [`Jit::run`] checks), its room reserved: compiled
///   code jumps there; a cacheable resolution fills the inline cache of `site`;
/// - an exit's cause: [`EXIT_RESULT`] when the runtime kept the step that ends the run,
///   [`EXIT_REENTER`] for any other frames, which `run_jit` looks at again.
///
/// # Safety
///
/// As [`helper_create_block`]'s.
unsafe extern "C" fn helper_send(
    ctx: *mut Ctx,
    kind: u64,
    arity: u64,
    site: u64,
    depth: u64,
) -> Answer {
    // SAFETY: the function's contract is `parts`'.
    let (ctx, process, rt, jit) = unsafe { parts(ctx) };
    jit.leave_code();
    ctx.sync(process);
    jit.stats.helper_sends += 1;
    let frames = process.frames.len();
    // The frame and its `pc` past the send, as compiled code wrote it.
    let before = process
        .frames
        .last()
        .map(|f| (f.base, f.num_temps, f.kind, f.pc));
    let arity = arity as u32;
    let answer = match rt.send(process, SendKind::decode(kind), arity) {
        SendOutcome::Ended => u64::from(EXIT_RESULT),
        SendOutcome::Went(fill) => {
            let after = process
                .frames
                .last()
                .map(|f| (f.base, f.num_temps, f.kind, f.pc));
            let expected = before.map_or(0, |(base, temps, _, _)| {
                base as usize + usize::from(temps) + depth as usize
            });
            if process.frames.len() == frames && after == before {
                if process.stack.len() == expected {
                    process.stack.reserve(ctx.reserve);
                    0
                } else {
                    u64::from(EXIT_REENTER)
                }
            } else if process.frames.len() == frames + 1
                && matches!(after, Some((_, _, FrameKind::Method | FrameKind::Block, _)))
            {
                match rt.top_entry(jit, process) {
                    Some(at) if jit.fits(process, &at) && at.pc == 0 => {
                        process.stack.reserve(at.reserve as usize);
                        ctx.reserve = at.reserve as usize;
                        let plain_method = process.frames.last().is_some_and(|f| {
                            f.kind == FrameKind::Method && f.marker == Marker::None
                        });
                        // The callee's code is the running code's mode (the runtime's look is the
                        // run's mode): what the context's stamp says of the frames it pushes.
                        debug_assert_eq!(at.mode, ctx.mode(), "a callee of another mode");
                        // Not after a flush inside the call: the site's number is the old
                        // table's.
                        if let Some(fill) = fill
                            && site != NO_SITE
                            && plain_method
                            && jit.flush == ctx.table()
                        {
                            jit.fill_ic(site, fill, &at, arity);
                        }
                        jit.stats.entered += 1;
                        at.address as u64
                    }
                    _ => u64::from(EXIT_REENTER),
                }
            } else {
                u64::from(EXIT_REENTER)
            }
        }
    };
    back_into_code(ctx, process, rt, jit, answer)
}
