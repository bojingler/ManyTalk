//! Closures and contexts: lazy materialisation of frames as heap `Context` objects, temporary
//! access through the stack or the context, the outer-context chain, block activation and the
//! home check of non-local returns (§5.4, §6.8.1, §6.8.8, ADR-005 "Closures copy nothing").
//!
//! # Materialisation rules
//!
//! A frame becomes a `Context` (layout `mt_core::layout::context`, tagged `Tag::RUNTIME`)
//! exactly when (1) a block is created in it (`createBlock`: the closure's `OUTER_CONTEXT`),
//! (2) `thisContext` is pushed, (3) it is recorded as a `signalContext` by `exceptionSignal`,
//! or (4) a `Context` primitive asks for its sender. At that moment its arguments and
//! temporaries move into the context's indexed part and the frame reads and writes them there
//! for the rest of its life; a block created later in the same frame shares the same context. A
//! method context's `HOME` is itself; a block context's `HOME` is its outer context's `HOME`,
//! so a block frame's home is known from its closure at activation (`closure.OUTER_CONTEXT.HOME`).
//! The body of a child or of a safe callable's invocation is activated without a closure, over an
//! imported environment: its home is `nil`, and so is that of every block made in it (§6.8.8).
//! `CannotReturn` fires when the home is `nil`, when its `PROCESS` is not the executing process
//! (§5.4) or when its `(FRAME_ID, GENERATION)` no longer denotes a live frame.
//!
//! The value-stack slots the temporaries leave (`base..base + num_temps`) are set to `nil` in the
//! same step (ADR-032 F item 1; slice WS-R1P.5, after WS-P8.0c's finding): the process's trace
//! reads its whole value stack (`Process::trace`), so a slot left as it was would keep its value
//! alive for the frame's life — rung 4a of ADR-031's ladder kept its first iteration's buffer
//! through every collection of its loop. Nothing reads those slots as temporaries once the frame is
//! materialised: `Process::temp_location` answers the context, and with it every read and write of
//! a temporary (`read_temp`, `write_temp`, `arm_cleanup`'s cleanup block), and a frame's every
//! reflective view reads its context (`Context>>tempAt:`); the slots are not read otherwise but as
//! a range of the frame's region, which Level 0 copies at an issue (`issue.temps`, ADR-022 C.7) and
//! writes back at a rewind (`level0_restore`) or a chain's recovery (ADR-028 D.4) and searches at
//! an acceptance for deferred references (D.5), all of it `nil` from here on. Materialisation never
//! falls between an issue and its rewind: each of its four occasions is a barrier that resolves
//! every live slot first — `thisContext` (E.1 row 8), a signal (row 9), a block's creation (row 11
//! with D.2) and a sender's request (`contextSender`, a `ProcessState` primitive the gate stops) —,
//! in broader Level 0's chain as well (ADR-028 I.1), so a frame materialised at a rewind was
//! materialised at the issue, and its snapshot holds `nil` in those slots. A transaction's entry
//! checkpoint keeps no stack contents (ADR-019 C.4), and a frame keeps its context for good: only
//! `materialise` sets `Frame::context`, and a context of a frame older than an attempt outlives the
//! attempt's discard (C.3). Clearing the slots rather than skipping them in the trace keeps every
//! slot the trace visits a valid reference: a skipped slot would hold an address the next
//! collection leaves behind, which Level 0's snapshot copies into its own traced record.

use mt_bytecode::layout::{block, method};
use mt_core::layout::{
    block_closure, capture_manifest_object as cm, context, environment, manifest_entry,
    well_known_classes,
};
use mt_core::{Oop, Tag};
use mt_heap::{AllocRequest, Heap};
use mt_process::{Frame, FrameKind, FrameRef, Process, TempLocation};

use crate::runtime::{require, rt_int, rt_set_bookkeeping_slot_as, rt_set_slot_as, rt_slot, small};
use crate::{Interpreter, Step, VmError};

/// Whether a block's home activation can still receive a non-local return.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HomeStatus {
    /// Live in the executing process.
    Live(FrameRef),
    /// Returned already (stale generation) or never materialised.
    Dead,
    /// Belongs to another process (§5.4).
    Foreign,
}

impl Interpreter {
    /// The `Context` of frame `index`, created on first request (see the module documentation).
    /// Its fill's post-write half is `mt_heap::ByFlag`'s (ADR-037 F.3): the runtime's callers;
    /// the interpreter's `PushThisContext` and `PushClosure` materialise in their mode's form
    /// (`materialise_in`).
    pub fn materialise(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        index: usize,
    ) -> Result<Oop, VmError> {
        self.materialise_as::<mt_heap::ByFlag>(heap, process, index)
    }

    /// [`materialise`](Self::materialise) in the off twins' form, `mt_heap::Unengaged` (ADR-037
    /// F.3; slice WS-Y2): its own function, public as `materialise` is, so that the off twins call
    /// code of `materialise`'s calling convention and instructions before the switch existed (the
    /// listing's comparison, ADR-029 H.2).
    pub fn materialise_unengaged(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        index: usize,
    ) -> Result<Oop, VmError> {
        self.materialise_as::<mt_heap::Unengaged>(heap, process, index)
    }

    /// [`materialise`](Self::materialise) in `Plain`'s on twin's form, `mt_heap::Engaged`
    /// (ADR-037 F.3; slice WS-Y2).
    pub fn materialise_engaged(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        index: usize,
    ) -> Result<Oop, VmError> {
        self.materialise_as::<mt_heap::Engaged>(heap, process, index)
    }

    /// [`materialise`](Self::materialise) in form `F` (ADR-037 F.3): the form's own function.
    #[inline(always)]
    pub(crate) fn materialise_in<F: mt_heap::StoreForm>(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        index: usize,
    ) -> Result<Oop, VmError> {
        match F::LOCAL {
            mt_heap::LocalForm::Off => self.materialise_unengaged(heap, process, index),
            mt_heap::LocalForm::On => self.materialise_engaged(heap, process, index),
            mt_heap::LocalForm::Flag => self.materialise(heap, process, index),
        }
    }

    /// [`materialise`](Self::materialise)'s body with its fill's post-write half in form `F`
    /// (ADR-037 C.3, F.3; slice WS-Y2), inlined into each form's function.
    #[inline(always)]
    fn materialise_as<F: mt_heap::StoreForm>(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        index: usize,
    ) -> Result<Oop, VmError> {
        let existing = process.frames[index].context;
        if !existing.is_null() {
            return Ok(existing);
        }
        if process.frames[index].is_native() {
            return Err(VmError::Layout("a native frame has no context"));
        }
        // The measuring build `interp-stats` (slice WS-J0A): a context materialised.
        #[cfg(feature = "interp-stats")]
        crate::interp_stats::count(crate::interp_stats::Counter::ContextsMaterialised);
        let class = self.require_class(well_known_classes::VARIABLE_ENVIRONMENT)?;
        let num_temps = process.frames[index].num_temps as usize;
        let request = AllocRequest::pointers(class, environment::NAMED_SLOTS + num_temps)
            .with_tag(Tag::RUNTIME);
        let ctx = self.alloc_for_frame::<F>(heap, process, index, request)?;
        // Re-read the frame: the collector may have moved everything it refers to.
        let f = process.frames[index];
        // C.11 bookkeeping: the fill of a fresh `Context` before anything can reach it — inside
        // an attempt one of its own frames' (in its chunks) or an older frame's, allocated
        // outside them to outlive the attempt (C.3, C.6), which takes the frame's temporaries
        // as they were before the attempt (no older frame runs while it does).
        let mut fill =
            |slot: usize, value: Oop| rt_set_bookkeeping_slot_as::<F>(heap, ctx, slot, value);
        fill(environment::PROCESS, process.object)?;
        fill(environment::CODE, f.code)?;
        fill(environment::RECEIVER, f.receiver)?;
        fill(environment::OUTER, f.outer)?;
        debug_assert!(
            !f.home.is_null() || f.kind == FrameKind::Method,
            "a block's frame names its home, or nil where it has none"
        );
        let home = if f.home.is_null() { ctx } else { f.home };
        fill(environment::HOME, home)?;
        fill(environment::FRAME_ID, small(index as i64))?;
        fill(environment::GENERATION, small(f.generation as i64))?;
        let base = f.base as usize;
        for i in 0..num_temps {
            fill(environment::NAMED_SLOTS + i, process.stack[base + i])?;
        }
        // ADR-032 F item 1 (slice WS-R1P.5): the stack slots the temporaries left hold `nil`, so
        // that the process's trace keeps nothing alive through them (the module documentation).
        process.stack[base..base + num_temps].fill(self.nil);
        process.frames[index].context = ctx;
        // ADR-037 D.2's roots (slice WS-Y4): an older frame written (`Context >> sender`'s)
        // lowers the stack's mark to it, so that the domain's next collection reads it. The off
        // twins' form has nothing here; the other forms test it out of line.
        match F::LOCAL {
            mt_heap::LocalForm::Off => {}
            mt_heap::LocalForm::On | mt_heap::LocalForm::Flag => {
                if index + 1 < process.frames.len() {
                    Self::local_frame_below_top(heap, index);
                }
            }
        }
        Ok(ctx)
    }

    /// Allocates what belongs to frame `index` for as long as an object may name it: its environment, or the
    /// view of it that the environment names.
    #[inline(always)]
    fn alloc_for_frame<F: mt_heap::StoreForm>(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        index: usize,
        mut request: AllocRequest,
    ) -> Result<Oop, VmError> {
        // ADR-019 C.3: the environment of a frame older than the running attempt (a smaller epoch)
        // takes the frame's temporaries for good, so it must survive the attempt's discard: it
        // is allocated outside the attempt's chunks, and the attempt's stores into it are
        // undo-logged. A context of one of the attempt's own frames is tentative. Inside
        // `atomicNested:` layers the running epoch is the innermost layer's label (ADR-020 B.2;
        // WS-T3.1), and a frame of the attempt or of an enclosing layer — older than the
        // innermost layer, its epoch the label it was pushed under — keeps its context with that
        // label's allocations: in its chunks, never in the layer's, whose discard the frame
        // outlives, and the runtime's own stores into it once that label is the innermost again
        // hold to C.11. A layer's stores into it are undo-logged, as into any older object.
        let epoch = process.frames[index].epoch;
        let enclosing = match process.attempt.as_deref() {
            Some(attempt) if epoch < attempt.epoch => {
                request = request.outside_attempt();
                None
            }
            Some(_) if epoch < process.epoch => Some(mt_core::AttemptId(epoch)),
            _ => None,
        };
        match enclosing {
            Some(label) => self.alloc_in_enclosing_label(heap, process, request, label),
            None => self.alloc_as::<F>(heap, process, request),
        }
    }

    /// The `Context` of frame `index`'s activation (§28.1): what `thisContext`, a walk of the senders and a signal give
    /// a program. Two questions about one activation answer the same object, which its environment keeps. It has the
    /// position of the last question.
    pub fn view_of_frame(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        index: usize,
    ) -> Result<Oop, VmError> {
        self.view_as::<mt_heap::ByFlag>(heap, process, index)
    }

    /// [`view_of_frame`](Self::view_of_frame) in form `F` (ADR-037 F.3).
    pub(crate) fn view_as<F: mt_heap::StoreForm>(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        index: usize,
    ) -> Result<Oop, VmError> {
        let environment = self.materialise_in::<F>(heap, process, index)?;
        let pc = small(i64::from(process.frames[index].pc));
        let view = rt_slot(heap, environment, environment::VIEW)?;
        if view != self.nil {
            // ADR-037 C.5: the position is an immediate, which escapes nothing. C.11: no undo entry; it is
            // no state of the program's.
            rt_set_bookkeeping_slot_as::<mt_heap::Unengaged>(heap, view, context::PC, pc)?;
            return Ok(view);
        }
        let class = self.require_class(well_known_classes::CONTEXT)?;
        let request = AllocRequest::pointers(class, context::SLOT_COUNT).with_tag(Tag::RUNTIME);
        let view = self.alloc_for_frame::<F>(heap, process, index, request)?;
        // The allocation was a GC point.
        let environment = process.frames[index].context;
        fill_view::<F>(heap, view, environment, pc)?;
        Ok(view)
    }

    /// The `Context` of the activation of `environment`, one of the calling process's that may have ended. One that
    /// nobody had asked for before the end has the position 0: where it ended is not written down.
    pub(crate) fn view_of_environment(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        environment: Oop,
    ) -> Result<Oop, VmError> {
        if let Some(index) = self.live_frame_of_environment(heap, process, environment)? {
            return self.view_of_frame(heap, process, index);
        }
        let view = rt_slot(heap, environment, environment::VIEW)?;
        if view != self.nil {
            return Ok(view);
        }
        let class = self.require_class(well_known_classes::CONTEXT)?;
        // The environment can be older than the running attempt, and keeps the view then.
        let request = AllocRequest::pointers(class, context::SLOT_COUNT)
            .with_tag(Tag::RUNTIME)
            .outside_attempt();
        let mark = self.scratch.len();
        self.scratch.push(environment);
        let view = self.alloc(heap, process, request);
        let environment = self.scratch[mark];
        self.scratch.truncate(mark);
        let view = view?;
        fill_view::<mt_heap::ByFlag>(heap, view, environment, small(0))?;
        Ok(view)
    }

    /// [`materialise_as`](Self::materialise_as)'s note of a frame written below the top (slice
    /// WS-Y4): the attached domain's stack mark lowered to it, under the switch alone.
    #[cold]
    #[inline(never)]
    fn local_frame_below_top(heap: &Heap, index: usize) {
        if heap.low_latency() {
            heap.local_frame_written(index);
        }
    }

    /// Reads a temporary of frame `index` from the stack or its context.
    pub fn read_temp(
        &self,
        heap: &Heap,
        process: &Process,
        index: usize,
        i: usize,
    ) -> Result<Oop, VmError> {
        self.read_location(
            heap,
            process,
            process.temp_location(index, i, environment::NAMED_SLOTS),
        )
    }

    /// Writes a temporary of frame `index`. Inside a transaction's attempt the running frame is
    /// one of the attempt's own, which a rollback discards, so the store needs no undo entry
    /// (ADR-019 C.3); a store into an older frame's materialised `Context` goes through
    /// `StoreOuterTemporary` or `contextTempAt:put:`, which log it. The store into a
    /// materialised `Context` takes `mt_heap::ByFlag`'s post-write half (ADR-037 F.3), as every
    /// store under an old name does; the bytecodes store in their mode's form (`write_temp_in`).
    pub fn write_temp(
        &self,
        heap: &mut Heap,
        process: &mut Process,
        index: usize,
        i: usize,
        value: Oop,
    ) -> Result<(), VmError> {
        self.write_temp_as::<mt_heap::ByFlag>(heap, process, index, i, value)
    }

    /// [`write_temp`](Self::write_temp) in the off twins' form, `mt_heap::Unengaged` (ADR-037
    /// F.3; slice WS-Y2): its own function, public as `write_temp` is, so that the off twins call
    /// code of `write_temp`'s calling convention and instructions before the switch existed (the
    /// listing's comparison, ADR-029 H.2).
    pub fn write_temp_unengaged(
        &self,
        heap: &mut Heap,
        process: &mut Process,
        index: usize,
        i: usize,
        value: Oop,
    ) -> Result<(), VmError> {
        self.write_temp_as::<mt_heap::Unengaged>(heap, process, index, i, value)
    }

    /// [`write_temp`](Self::write_temp) in `Plain`'s on twin's form, `mt_heap::Engaged` (ADR-037
    /// F.3; slice WS-Y2).
    pub fn write_temp_engaged(
        &self,
        heap: &mut Heap,
        process: &mut Process,
        index: usize,
        i: usize,
        value: Oop,
    ) -> Result<(), VmError> {
        self.write_temp_as::<mt_heap::Engaged>(heap, process, index, i, value)
    }

    /// [`write_temp`](Self::write_temp) in form `F` (ADR-037 F.3): `StoreTemporary`,
    /// `PopStoreTemporary` and `PopBindTemporary` in their mode's form, the form's own function.
    #[inline(always)]
    pub(crate) fn write_temp_in<F: mt_heap::StoreForm>(
        &self,
        heap: &mut Heap,
        process: &mut Process,
        index: usize,
        i: usize,
        value: Oop,
    ) -> Result<(), VmError> {
        match F::LOCAL {
            mt_heap::LocalForm::Off => self.write_temp_unengaged(heap, process, index, i, value),
            mt_heap::LocalForm::On => self.write_temp_engaged(heap, process, index, i, value),
            mt_heap::LocalForm::Flag => self.write_temp(heap, process, index, i, value),
        }
    }

    /// [`write_temp`](Self::write_temp)'s body with the store's post-write half in form `F`
    /// (ADR-037 C.3, F.3; slice WS-Y2), inlined into each form's function.
    #[inline(always)]
    fn write_temp_as<F: mt_heap::StoreForm>(
        &self,
        heap: &mut Heap,
        process: &mut Process,
        index: usize,
        i: usize,
        value: Oop,
    ) -> Result<(), VmError> {
        match process.temp_location(index, i, environment::NAMED_SLOTS) {
            TempLocation::Stack(s) => {
                process.stack[s] = value;
                Ok(())
            }
            TempLocation::Context { context, slot } => {
                rt_set_slot_as::<F>(heap, context, slot, value)
            }
        }
    }

    /// Reads the value at a temporary location.
    pub fn read_location(
        &self,
        heap: &Heap,
        process: &Process,
        location: TempLocation,
    ) -> Result<Oop, VmError> {
        match location {
            TempLocation::Stack(s) => process.stack.get(s).copied().ok_or(VmError::StackUnderflow),
            TempLocation::Context { context, slot } => rt_slot(heap, context, slot),
        }
    }

    /// The context `level` lexical scopes out of block frame `frame` (level 1 is the closure's
    /// defining context).
    pub fn outer_context(&self, heap: &Heap, frame: &Frame, level: u16) -> Result<Oop, VmError> {
        if level == 0 {
            return Err(VmError::Layout("outer level 0"));
        }
        let mut ctx = frame.outer;
        for _ in 1..level {
            if ctx.is_null() || ctx == self.nil {
                return Err(VmError::Layout("outer context chain too short"));
            }
            ctx = rt_slot(heap, ctx, environment::OUTER)?;
        }
        if ctx.is_null() || ctx == self.nil {
            return Err(VmError::Layout("no outer context"));
        }
        Ok(ctx)
    }

    /// Creates a closure over block literal `literal` of frame `index`'s code: materialises the
    /// frame and allocates `BlockClosure { COMPILED_BLOCK, OUTER_CONTEXT, RECEIVER }` in the
    /// process's home region whatever allocation domain is selected — a closure is an object the
    /// runtime creates for the execution itself (ADR-018 C.2), so under an allocation lease it
    /// stays child-private and a store of it into fresh storage is refused (§6.8.11). Nothing is
    /// copied. The frame's materialisation and the closure's fill take `mt_heap::ByFlag`'s
    /// post-write half (ADR-037 F.3), as every store under an old name does; `PushClosure`
    /// creates in its mode's form, interpreted and compiled (`create_block_in`).
    pub fn create_block(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        index: usize,
        literal: usize,
    ) -> Result<Oop, VmError> {
        self.create_block_as::<mt_heap::ByFlag>(heap, process, index, literal)
    }

    /// [`create_block`](Self::create_block) in the off twins' form, `mt_heap::Unengaged`
    /// (ADR-037 F.3; slice WS-Y2): its own function, public as `create_block` is, so that the off
    /// twins call code of `create_block`'s calling convention and instructions before the switch
    /// existed (the listing's comparison, ADR-029 H.2).
    pub fn create_block_unengaged(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        index: usize,
        literal: usize,
    ) -> Result<Oop, VmError> {
        self.create_block_as::<mt_heap::Unengaged>(heap, process, index, literal)
    }

    /// [`create_block`](Self::create_block) in `Plain`'s on twin's form, `mt_heap::Engaged`
    /// (ADR-037 F.3; slice WS-Y2): the closure's fill tests the predicate, since the route that
    /// allocates the closure may differ from its context's.
    pub fn create_block_engaged(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        index: usize,
        literal: usize,
    ) -> Result<Oop, VmError> {
        self.create_block_as::<mt_heap::Engaged>(heap, process, index, literal)
    }

    /// [`create_block`](Self::create_block) in form `F` (ADR-037 F.3), the form's own function.
    #[inline(always)]
    pub(crate) fn create_block_in<F: mt_heap::StoreForm>(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        index: usize,
        literal: usize,
    ) -> Result<Oop, VmError> {
        match F::LOCAL {
            mt_heap::LocalForm::Off => self.create_block_unengaged(heap, process, index, literal),
            mt_heap::LocalForm::On => self.create_block_engaged(heap, process, index, literal),
            mt_heap::LocalForm::Flag => self.create_block(heap, process, index, literal),
        }
    }

    /// [`create_block`](Self::create_block)'s body with the stores' post-write half in form `F`
    /// (ADR-037 C.3, F.3; slice WS-Y2), inlined into each form's function.
    #[inline(always)]
    fn create_block_as<F: mt_heap::StoreForm>(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        index: usize,
        literal: usize,
    ) -> Result<Oop, VmError> {
        // The measuring build `interp-stats` (slice WS-J0A): a closure created.
        #[cfg(feature = "interp-stats")]
        crate::interp_stats::count(crate::interp_stats::Counter::ClosuresCreated);
        self.materialise_in::<F>(heap, process, index)?;
        let class = self.require_class(well_known_classes::BLOCK_CLOSURE)?;
        let tag = self.runtime_tag(process)?;
        let closure = self.alloc_as::<F>(
            heap,
            process,
            AllocRequest::pointers(class, block_closure::SLOT_COUNT)
                .with_tag(tag)
                .for_runtime(),
        )?;
        let f = process.frames[index];
        let compiled_block = rt_slot(heap, f.code, method::LITERALS_START + literal)?;
        rt_set_slot_as::<F>(heap, closure, block_closure::COMPILED_BLOCK, compiled_block)?;
        rt_set_slot_as::<F>(heap, closure, block_closure::OUTER_CONTEXT, f.context)?;
        rt_set_slot_as::<F>(heap, closure, block_closure::RECEIVER, f.receiver)?;
        Ok(closure)
    }

    /// Whether the `BlockClosure` `closure` closes over code and a context the runtime made (slice
    /// WS-K34; §28.2, §28.3): its `COMPILED_BLOCK` a runtime-protected `CompiledBlock`
    /// ([`Interpreter::is_runtime_code`]) and its `OUTER_CONTEXT` `nil` or a runtime-protected
    /// `Context`, as [`Interpreter::create_block`] fills them. A closure is the creating process's
    /// own object and `BlockClosure basicNew:` makes one with any slots: over a `CompiledBlock
    /// basicNew:` its activation ran bytecodes nothing verified, and over a forged outer context
    /// the block's outer accesses would read the object named there. The block primitives and
    /// [`Interpreter::invoke_block`] activate such a closure only. Since slice WS-K40 the closure
    /// also has the three slots [`Interpreter::create_block`] makes (a `BlockClosure basicNew` has
    /// none, the copy of a closure `basicResize:` shrank fewer), and no program writes a closure's
    /// slots ([`Interpreter::is_closure`]), so that the pair is the one the runtime made it over.
    pub fn is_runtime_closure(&self, heap: &Heap, closure: Oop) -> bool {
        // Off the activation's path (`valueWithArguments:`, the captures), so the whole shape is
        // asked here: the captures read the receiver slot too.
        if !closure.is_reference() || heap.len(closure) != block_closure::SLOT_COUNT {
            return false;
        }
        let Ok(cb) = rt_slot(heap, closure, block_closure::COMPILED_BLOCK) else {
            return false;
        };
        let Ok(outer) = rt_slot(heap, closure, block_closure::OUTER_CONTEXT) else {
            return false;
        };
        self.is_runtime_block(heap, cb)
            && (outer.is_null() || outer == self.nil || self.is_environment(heap, outer))
    }

    /// Whether `oop` is a `BlockClosure`, its class exactly (slice WS-K40): an object whose slots
    /// the runtime alone writes — [`Interpreter::create_block`] fills them, and `shallowCopy`
    /// copies a closure's three as they are. The primitives that write a program's object on its
    /// behalf refuse one: `instVarAt:put:` and `basicAt:put:` signal `OwnershipError` (§6.8.1: a
    /// closure's representation grants no authority over its home activation; §28.2, §4.11.4),
    /// the string builder and `exceptionSignal` fail into their methods. No receiver-variable
    /// store reaches a closure, without a check of its own: a method is installed only in the
    /// class it was compiled for or a subclass of it (the administrator's decision D141,
    /// `behaviorInstallMethod`; §28.3), the verifier bounds its receiver-variable indices by that
    /// class's instance variables, and `BlockClosure`, `IdentityObject` and `Object` declare none.
    /// A closure is the creating process's own object, so the barrier admits those stores: before
    /// the slice a closure's copy given another context of its own process wrote that context's
    /// argument slots, returned from it and, given another method's block, ended the run with a
    /// fatal error (WS-K34's open m1).
    #[inline]
    pub fn is_closure(&self, heap: &Heap, oop: Oop) -> bool {
        oop.is_reference()
            && self
                .well_known_class(well_known_classes::BLOCK_CLOSURE)
                .is_some_and(|class| heap.class_index(oop) == class)
    }

    /// Whether `oop` is a `CompiledBlock` the runtime made: its class `CompiledBlock` and its tag
    /// `Tag::RUNTIME`, header reads alone (slice WS-K34): what a closure's block must be.
    pub fn is_runtime_block(&self, heap: &Heap, oop: Oop) -> bool {
        oop.is_reference()
            && heap.tag(oop) == Tag::RUNTIME
            && self.is_instance_of_well_known(heap, oop, well_known_classes::COMPILED_BLOCK)
    }

    /// Whether `oop` is an activation's environment (runtime-protected, as [`Interpreter::materialise`]
    /// allocates every one; slice WS-K34): what a closure's outer one must be.
    pub fn is_environment(&self, heap: &Heap, oop: Oop) -> bool {
        oop.is_reference()
            && heap.tag(oop) == Tag::RUNTIME
            && self.is_instance_of_well_known(heap, oop, well_known_classes::VARIABLE_ENVIRONMENT)
    }

    /// Whether `oop` is a `Context` the runtime made, the view of an activation.
    pub fn is_runtime_context(&self, heap: &Heap, oop: Oop) -> bool {
        oop.is_reference()
            && heap.tag(oop) == Tag::RUNTIME
            && self.is_instance_of_well_known(heap, oop, well_known_classes::CONTEXT)
    }

    /// The arity of a `BlockClosure`, or `None` for anything else — since slice WS-K34 also for a
    /// closure over a block the runtime did not make ([`Interpreter::is_runtime_block`]), whose
    /// `NUM_ARGS` would be whatever slot 0 of the object its maker named holds.
    pub fn block_arity(&self, heap: &Heap, block: Oop) -> Option<usize> {
        if !self.is_closure(heap, block) {
            return None;
        }
        let cb = rt_slot(heap, block, block_closure::COMPILED_BLOCK).ok()?;
        if !self.is_runtime_block(heap, cb) {
            return None;
        }
        usize::try_from(rt_int(heap, cb, block::NUM_ARGS).ok()?).ok()
    }

    /// Pushes the activation of `closure` over its receiver slot and `nargs` arguments already
    /// on the stack (`WrongArity` when the block takes another number). A block another process
    /// created is activated only when it lies in no storage the process gave back with an
    /// allocation lease, its environment holds no mutable lexical cell and its code no non-local
    /// return (`Interpreter::admit_foreign`; §6.8.1, §6.8.11, §4.21.9; ADR-018 A9.1): a captured
    /// cell is managed storage of its creator's activation, which a closure's representation
    /// grants no authority over, while immutable bindings read as values. A block of the process's
    /// own is asked for its creator alone. Since slice WS-K34 a
    /// closure over a block or an outer context the runtime did not make is refused the same way,
    /// before anything is read through them ([`VmError::ForgedClosure`]; what
    /// [`Interpreter::is_runtime_closure`] asks, checked here on the slots the activation loads
    /// anyway, so that an activation reads nothing more). Since slice WS-K40 a closure without the
    /// runtime's three slots too — a `BlockClosure basicNew` ended the run with a fatal error at
    /// the slot read —, by the bound those reads check.
    pub fn activate_block(
        &mut self,
        heap: &Heap,
        process: &mut Process,
        closure: Oop,
        nargs: usize,
    ) -> Result<(), VmError> {
        // Slice WS-K40: the closure's slot reads check its bound, so a closure without the
        // runtime's three slots is refused as forged here, not ended the run at the read.
        let forged = |_| VmError::ForgedClosure;
        let cb = rt_slot(heap, closure, block_closure::COMPILED_BLOCK).map_err(forged)?;
        if !self.is_runtime_block(heap, cb) {
            return Err(VmError::ForgedClosure);
        }
        let num_args = rt_int(heap, cb, block::NUM_ARGS)?;
        if num_args != nargs as i64 {
            return Err(VmError::WrongArity {
                expected: num_args as u32,
                actual: nargs as u32,
            });
        }
        self.admit_foreign(heap, process, closure, cb)?;
        let num_temps = rt_int(heap, cb, block::NUM_TEMPS)? as u16;
        let bytecodes = rt_slot(heap, cb, block::BYTECODES)?;
        let outer = rt_slot(heap, closure, block_closure::OUTER_CONTEXT).map_err(forged)?;
        let receiver = rt_slot(heap, closure, block_closure::RECEIVER).map_err(forged)?;
        let home = if outer.is_null() || outer == self.nil {
            self.nil
        } else {
            rt_slot(heap, outer, environment::HOME)?
        };
        let base = process.stack.len() - nargs;
        let nil = self.nil;
        for _ in nargs..num_temps as usize {
            process.stack.push(nil);
        }
        let mut frame = Frame::new(FrameKind::Block, cb, base, num_temps, receiver);
        frame.bytecodes = bytecodes;
        frame.closure = closure;
        frame.outer = outer;
        frame.home = home;
        // The measuring build `interp-stats` (slice WS-J0A): a block activation.
        #[cfg(feature = "interp-stats")]
        crate::interp_stats::count(crate::interp_stats::Counter::BlockActivations);
        process.push_frame(frame);
        Ok(())
    }

    /// The checks of §6.8.11 on `closure` (compiled block `cb`) when another process than
    /// `process` created it, before its body begins; a block of the process's own passes at the
    /// comparison of the two processes, and one without an outer context captures nothing.
    ///
    /// 1. [`VmError::ReturnedStorage`]: the block lies in the fresh storage of an allocation lease
    ///    the process has returned (§4.21.9: a settled descendant's, whose storage had consolidated
    ///    into the lease). A block outside the process's authority is not refused for that alone: a
    ///    borrower evaluates one it reads in its footprint, which lies in its creator's domain.
    /// 2. [`VmError::ForeignEnvironment`]: its environment holds a mutable lexical cell, one the
    ///    block or a block nested in it captures from a scope outside the block itself (an entry
    ///    of a manifest at nesting depth `d` whose level exceeds `d`).
    /// 3. [`VmError::ForeignReturn`]: it or a block nested in it contains a non-local return,
    ///    wherever that lies; its home is another process's activation (§5.4).
    fn admit_foreign(
        &self,
        heap: &Heap,
        process: &Process,
        closure: Oop,
        cb: Oop,
    ) -> Result<(), VmError> {
        let outer = rt_slot(heap, closure, block_closure::OUTER_CONTEXT)
            .map_err(|_| VmError::ForgedClosure)?;
        if outer.is_null() || outer == self.nil {
            return Ok(());
        }
        // Slice WS-K34: an outer context the runtime made, before anything is read through it.
        if !self.is_environment(heap, outer) {
            return Err(VmError::ForgedClosure);
        }
        if process.object.is_null() {
            return Ok(());
        }
        if rt_slot(heap, outer, environment::PROCESS)? == process.object {
            return Ok(());
        }
        if self.in_returned_storage(heap, process, closure) {
            return Err(VmError::ReturnedStorage);
        }
        let manifest = rt_slot(heap, cb, block::MANIFEST)?;
        if self.manifest_reaches_out(heap, manifest, 0)? {
            return Err(VmError::ForeignEnvironment);
        }
        // The block's own flag counts the blocks nested in it (`contains_lexical_nlr`).
        if rt_slot(heap, cb, block::CONTAINS_NLR)? == self.true_object {
            return Err(VmError::ForeignReturn);
        }
        Ok(())
    }

    /// Whether `closure`, a block that another process than `process` created, lies in the fresh
    /// storage of an allocation lease that `process` has returned (§4.21.9). It evaluates such a block
    /// no more, and makes nothing of it (`capture::resolve_plan`). A process that holds and held no
    /// lease takes no lock.
    pub(crate) fn in_returned_storage(&self, heap: &Heap, process: &Process, closure: Oop) -> bool {
        !process.authority.leases.is_empty()
            && self
                .authority
                .read()
                .in_returned_lease(&process.authority, heap.tag(closure))
    }

    /// Whether the capture manifest `manifest`, at nesting depth `depth` below the activated
    /// block, or one nested in it, names a mutable cell outside the activated block (also B.2's
    /// manifest rule of a block argument of a candidate send, ADR-022 C.1).
    pub(crate) fn manifest_reaches_out(
        &self,
        heap: &Heap,
        manifest: Oop,
        depth: i64,
    ) -> Result<bool, VmError> {
        if !manifest.is_reference()
            || manifest == self.nil
            || !heap.format(manifest).holds_oops()
            || heap.len(manifest) < cm::SLOT_COUNT
            || depth > 64
        {
            return Ok(false);
        }
        let cells = rt_slot(heap, manifest, cm::MUTABLE_CELLS)?;
        if cells.is_reference() && cells != self.nil && heap.format(cells).holds_oops() {
            for i in 0..heap.len(cells) {
                let entry = rt_slot(heap, cells, i)?;
                if rt_int(heap, entry, manifest_entry::LEVEL)? > depth {
                    return Ok(true);
                }
            }
        }
        let nested = rt_slot(heap, manifest, cm::NESTED_DEPENDENCIES)?;
        if nested.is_reference() && nested != self.nil && heap.format(nested).holds_oops() {
            for i in 0..heap.len(nested) {
                if self.manifest_reaches_out(heap, rt_slot(heap, nested, i)?, depth + 1)? {
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }

    /// Native code "calls" a block: pushes `block` and `args`, then activates it directly when it
    /// is a `BlockClosure` of that arity, or sends `value` / `value:` otherwise (which reaches
    /// `blockValue` and its `numArgsError:` fallback, or signals `OwnershipError` or
    /// `CannotReturn` for a block of another process, `Interpreter::admit_foreign`).
    pub fn invoke_block(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        block: Oop,
        args: &[Oop],
    ) -> Step {
        process.stack.push(block);
        process.stack.extend_from_slice(args);
        let closure =
            self.is_instance_of_well_known(heap, block, well_known_classes::BLOCK_CLOSURE);
        if closure {
            match self.activate_block(heap, process, block, args.len()) {
                Ok(()) => return Step::Continue,
                // Slice WS-K34: a forged closure is sent `value`, whose primitive refuses it the
                // same way.
                Err(
                    VmError::WrongArity { .. }
                    | VmError::ForeignEnvironment
                    | VmError::ForeignReturn
                    | VmError::ReturnedStorage
                    | VmError::ForgedClosure,
                ) => {}
                Err(e) => return Step::Error(e),
            }
        }
        let selector = match args.len() {
            0 => require(self.selectors.value, "value"),
            1 => require(self.selectors.value1, "value:"),
            _ => Err(VmError::MissingSelector("value:value:")),
        };
        match selector {
            // A closure whose activation was refused, at once, whatever the depth: a caller may look at the
            // frame that this pushes, as a step limit does for its meter. The send leads to no chain: it fails
            // into a method's body, or ends in the error's `signal`, which is counted.
            Ok(s) if closure => self.send_now(heap, process, s, args.len(), None),
            // Any other object may be a cleanup (`ensure:`), a handler's block or what `retryUsing:` evaluates.
            // Its `value` is the program's, and can be a primitive that completes a handler, whose unwinding
            // comes here again for the next cleanup: a chain, and counted.
            Ok(s) => self.send(heap, process, s, args.len(), None),
            Err(e) => Step::Error(e),
        }
    }

    /// Whether the home environment `home` can receive a non-local return from `process`.
    pub fn home_status(
        &self,
        heap: &Heap,
        process: &Process,
        home: Oop,
    ) -> Result<HomeStatus, VmError> {
        if home.is_null() || home == self.nil {
            return Ok(HomeStatus::Dead);
        }
        if rt_slot(heap, home, environment::PROCESS)? != process.object {
            return Ok(HomeStatus::Foreign);
        }
        Ok(match self.live_frame_of_environment(heap, process, home)? {
            Some(index) => HomeStatus::Live(process.frame_ref(index)),
            None => HomeStatus::Dead,
        })
    }

    /// The generation at which `process` entered the activation of `home`, live or returned; `None`
    /// for another process's.
    pub(crate) fn home_generation(
        &self,
        heap: &Heap,
        process: &Process,
        home: Oop,
    ) -> Result<Option<u64>, VmError> {
        if home.is_null()
            || home == self.nil
            || rt_slot(heap, home, environment::PROCESS)? != process.object
        {
            return Ok(None);
        }
        Ok(Some(rt_int(heap, home, environment::GENERATION)? as u64))
    }

    /// The index of the live frame whose environment `environment` is in `process`, if its stamp still matches.
    pub fn live_frame_of_environment(
        &self,
        heap: &Heap,
        process: &Process,
        environment: Oop,
    ) -> Result<Option<usize>, VmError> {
        if rt_slot(heap, environment, environment::PROCESS)? != process.object {
            return Ok(None);
        }
        let index = rt_int(heap, environment, environment::FRAME_ID)?;
        let generation = rt_int(heap, environment, environment::GENERATION)?;
        let live = live_frame(process, index, generation)?;
        Ok(live.filter(|&i| process.frames[i].context == environment))
    }

    /// The index of the live frame whose view `view` is in `process`, if its stamp still matches. A frame has an
    /// environment as soon as there is a view of it.
    pub fn live_frame_of_context(
        &self,
        heap: &Heap,
        process: &Process,
        view: Oop,
    ) -> Result<Option<usize>, VmError> {
        if rt_slot(heap, view, context::PROCESS)? != process.object {
            return Ok(None);
        }
        let index = rt_int(heap, view, context::FRAME_ID)?;
        let generation = rt_int(heap, view, context::GENERATION)?;
        live_frame(process, index, generation)
    }
}

/// The frame with these numbers, where it still stands.
fn live_frame(process: &Process, index: i64, generation: i64) -> Result<Option<usize>, VmError> {
    Ok(process.live_index(FrameRef {
        index: u32::try_from(index).map_err(|_| VmError::Layout("FRAME_ID"))?,
        generation: generation as u64,
    }))
}

/// Fills the fresh `view` of the activation of `environment`, at the position `pc`, and has the environment keep it.
/// C.11 bookkeeping, like the fill of an environment: nothing has reached the view, and an environment that outlives
/// the running attempt names one that does too.
fn fill_view<F: mt_heap::StoreForm>(
    heap: &mut Heap,
    view: Oop,
    environment: Oop,
    pc: Oop,
) -> Result<(), VmError> {
    for (to, from) in [
        (context::PROCESS, environment::PROCESS),
        (context::CODE, environment::CODE),
        (context::FRAME_ID, environment::FRAME_ID),
        (context::GENERATION, environment::GENERATION),
    ] {
        let value = rt_slot(heap, environment, from)?;
        rt_set_bookkeeping_slot_as::<F>(heap, view, to, value)?;
    }
    rt_set_bookkeeping_slot_as::<F>(heap, view, context::PC, pc)?;
    rt_set_bookkeeping_slot_as::<F>(heap, environment, environment::VIEW, view)
}
