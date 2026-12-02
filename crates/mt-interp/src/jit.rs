//! The JIT's runtime half (ADR-036 B.1, B.10; slice WS-J1a): `run_jit`, which `run_for` chooses
//! for a `Plain` quantum while the session's JIT is on ([`crate::World::jit`]), and the safe
//! implementation of [`mt_jit::Runtime`] over the interpreter, the heap and the process.
//!
//! **The way back** (B.1). At each turn `run_jit` looks at the top frame — its code field
//! (`Frame::jit_index` under the table's flush count), else the code table by the method's
//! identity hash, the method compiled at its first activation (A.4) — and that code's entry
//! point for the frame's `pc`, and enters there; else it executes one interpreter step and looks
//! again. Every exit leaves an interpreter frame at a `pc`, so the interpreter takes over at any
//! exit, and the caller of a send resumes compiled code at the `pc` after it. The budget is spent
//! alike: compiled code charges what it executes, each interpreter step one (B.3).
//!
//! **What stays the interpreter's.** In slice J1a every send and every return exits, so the
//! interpreter's send path — its lookup, primitives, the activation of markers — stays
//! authoritative; slice J1b's inline caches must keep whatever the interpreter's send does before
//! its lookup. The reference executor never compiles (B.8): a worker of it runs interpreted
//! whatever the session's setting says.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use mt_bytecode::layout::method;
use mt_core::Oop;
use mt_heap::Heap;
use mt_jit::{EntryPoint, Jit, MethodInfo, Runtime, Stats, View};
use mt_process::{FrameKind, Process, ProcessState};

use crate::runtime::{rt_bytes, rt_int, rt_slot};
use crate::{Interpreter, JIT_STRESS, Step, VmError};

/// Whether every quantum merges its worker's counts into [`TOTALS`] ([`collect_stats`]).
static COLLECT: AtomicBool = AtomicBool::new(false);
/// The counts merged since [`collect_stats`] turned collecting on.
static TOTALS: Mutex<Option<Stats>> = Mutex::new(None);

/// Has every JIT quantum merge its worker's counts (compiled code, exits by cause) into the
/// process-wide totals [`take_totals`] answers, from now on; off by default (a test's or a
/// report's).
pub fn collect_stats(on: bool) {
    COLLECT.store(on, Ordering::Relaxed);
}

/// The counts merged since collecting was turned on, and empties them.
pub fn take_totals() -> Stats {
    TOTALS
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .take()
        .unwrap_or_default()
}

/// The frame code field's index for a method the table holds no entry for and never will (the
/// region full): the look finds the frame stamped and goes on interpreted at once.
const NO_ENTRY: u32 = u32::MAX;

impl Interpreter {
    /// A `Plain` quantum through compiled code where it can (B.1): at each turn the top frame's
    /// code and its entry point at the frame's `pc`, entered; else one interpreter step.
    pub(crate) fn run_jit(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        left: &mut u32,
    ) -> Step {
        if self.jit.is_none() && !self.make_jit() {
            return self.run_mode::<mt_authority::Plain>(heap, process, left);
        }
        let mut jit = self.jit.take().expect("made above");
        let step = self.run_compiled(&mut jit, heap, process, left);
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

    /// This worker's JIT, over the session's region: `false`, and the worker runs interpreted for
    /// good, under the reference executor (B.8) or without a region.
    fn make_jit(&mut self) -> bool {
        if self.jit_refused {
            return false;
        }
        let region = match self.sched.mode() {
            mt_sched::Mode::Reference { .. } => None,
            _ => self.world.jit_region().map(Arc::clone),
        };
        match region {
            Some(region) => {
                let stress = self.world.jit_setting() == JIT_STRESS;
                // The table's other half starts with the table: index k of the one is index k of
                // the other (`jit_entry_for`).
                self.jit_methods.clear();
                self.jit = Some(Box::new(Jit::new(region, stress)));
                true
            }
            None => {
                self.jit_refused = true;
                false
            }
        }
    }

    fn run_compiled(
        &mut self,
        jit: &mut Jit,
        heap: &mut Heap,
        process: &mut Process,
        left: &mut u32,
    ) -> Step {
        let mut resume = false;
        loop {
            if *left == 0 {
                return Step::Yield;
            }
            let at = if process.state == ProcessState::Runnable {
                self.jit_entry(jit, heap, process, resume)
            } else {
                None
            };
            resume = false;
            if let Some(at) = at {
                let mut rt = Rt {
                    interp: &mut *self,
                    heap: &mut *heap,
                    result: None,
                };
                if let Some((cause, consumed)) = jit.run(process, &mut rt, at, i64::from(*left)) {
                    let result = rt.result.take();
                    *left = u32::try_from((i64::from(*left) - consumed).max(0)).unwrap_or(0);
                    match cause {
                        mt_jit::EXIT_BUDGET => return Step::Yield,
                        mt_jit::EXIT_RESULT => {
                            return result.unwrap_or(Step::Error(VmError::Layout(
                                "a JIT helper ended the run without its step",
                            )));
                        }
                        mt_jit::EXIT_STRESS => {
                            resume = true;
                            continue;
                        }
                        mt_jit::EXIT_FATAL => panic!(
                            "compiled code's locate met a reference outside the heap (ADR-036 B.7)"
                        ),
                        c if mt_jit::exit_steps(c) => {}
                        c => panic!("compiled code exited with the unknown cause {c}"),
                    }
                    if *left == 0 {
                        return Step::Yield;
                    }
                }
            }
            jit.stats_mut().interpreted += 1;
            *left -= 1;
            match crate::exec::step::<mt_authority::Plain>(self, heap, process) {
                Step::Continue => {}
                other => return other,
            }
        }
    }

    /// The entry point of the top frame's code at its `pc` (B.1's turn): the frame's code field
    /// while it carries the table's flush count, else the code table by the method's identity
    /// hash, the answer written into the frame; the method compiled at its first activation.
    /// `None` for a native frame, a method that cannot be compiled, a `pc` that is no entry point.
    fn jit_entry(
        &mut self,
        jit: &mut Jit,
        heap: &Heap,
        process: &mut Process,
        resume: bool,
    ) -> Option<EntryPoint> {
        let fi = process.frames.len().checked_sub(1)?;
        let f = process.frames[fi];
        if !matches!(f.kind, FrameKind::Method | FrameKind::Block) {
            return None;
        }
        let idx = if f.jit_flush == jit.flush_count() {
            f.jit_index
        } else {
            let idx = self.jit_entry_for(jit, heap, f.code).unwrap_or(NO_ENTRY);
            let frame = &mut process.frames[fi];
            frame.jit_index = idx;
            frame.jit_flush = jit.flush_count();
            idx
        };
        if idx == NO_ENTRY {
            return None;
        }
        if jit.uncompiled(idx) {
            self.jit_compile(jit, heap, idx, f.code);
        }
        jit.entry(idx, f.pc, resume)
    }

    /// The code-table entry of `code` (a `CompiledMethod` or `CompiledBlock`), added when absent
    /// with its oop recorded at the entry's index (B.2); `None` once the region is full.
    fn jit_entry_for(&mut self, jit: &mut Jit, heap: &Heap, code: Oop) -> Option<u32> {
        let hash = heap.ident_hash(code);
        let methods = &self.jit_methods;
        if let Some(idx) = jit.lookup(hash, |i| methods[i as usize] == code) {
            return Some(idx);
        }
        // The two halves stay aligned by construction: both start empty together (`make_jit`) and
        // grow by one entry together, here alone.
        assert_eq!(
            self.jit_methods.len(),
            jit.len(),
            "the code table's halves out of step"
        );
        let idx = jit.add(hash)?;
        self.jit_methods.push(code);
        Some(idx)
    }

    /// Compiles entry `idx`, `code`: its bytecodes, temporaries and literals as the interpreter's
    /// activation reads them; refused for good where they cannot be read or compiled.
    fn jit_compile(&mut self, jit: &mut Jit, heap: &Heap, idx: u32, code: Oop) {
        let bytecodes = rt_slot(heap, code, method::BYTECODES);
        let bytes = bytecodes.and_then(|b| rt_bytes(heap, b));
        // `activate_method`'s and `activate_block`'s reading of the count (the slot is the same
        // in both layouts).
        let temps = rt_int(heap, code, method::NUM_TEMPS).map(|t| t as u16);
        match (bytes, temps) {
            (Ok(bytes), Ok(num_temps)) => {
                let info = MethodInfo {
                    bytecodes: bytes,
                    num_temps,
                    literals: heap.len(code).saturating_sub(method::LITERALS_START),
                };
                let _ = jit.compile(idx, &info);
            }
            _ => jit.refuse(idx),
        }
    }
}

/// The runtime's half for one entry into compiled code: the interpreter and the heap, and the
/// step a helper ended the run with.
struct Rt<'a> {
    interp: &'a mut Interpreter,
    heap: &'a mut Heap,
    result: Option<Step>,
}

impl Runtime for Rt<'_> {
    fn view(&mut self) -> Option<View<'_>> {
        Some(View {
            heap: self.heap.jit_view()?,
            nil: self.interp.nil,
            true_object: self.interp.true_object,
            false_object: self.interp.false_object,
        })
    }

    fn create_block(&mut self, process: &mut Process, literal: u32) -> bool {
        // The interpreter's `createBlock` (`exec`): `create_block`, then the closure pushed; an
        // error ends the run as the interpreter's step answers it.
        let Some(fi) = process.top_index() else {
            self.result = Some(Step::Error(VmError::NotRunnable));
            return false;
        };
        match self
            .interp
            .create_block(self.heap, process, fi, literal as usize)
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
}
