//! The interpreter's side of ADR-037's process-local young space (the administrator's decisions
//! D193 and D195; slice WS-Y3): the allocation route (B.1, B.2), a local collection's trigger and
//! roots (D.1, D.2), the freezes the interpreter asks for (D.3: an attempt's entry, an unaudited
//! primitive, a native step), the escapes of the runtime's crossings (C.4) and the checks (H: I1
//! over the holders outside D.2's roots, at every local collection and every domain's end).
//!
//! Everything here runs under `--low-latency` alone: `Interpreter::alloc` tests the switch once
//! and comes here out of line, `Plain`'s on twin calls the rest by its mode's constant
//! (`Mode::LOW_LATENCY`), and the executor's paths test the switch where they run.

use std::sync::Arc;

use mt_core::layout::well_known_classes as wk;
use mt_core::{Format, Oop, Tag};
use mt_heap::{AllocRequest, FreezeCause, Heap, LocalCollection, LocalRefused, Roots, Visit};
use mt_process::Process;

use crate::{ExportedValues, Interpreter, VmError};

/// What the retention check keeps across a safe row's call (the brief's merge gate 3, RV-Y1's
/// item (b)): the row, its receiver and arguments, and every oop the Rust holders outside D.2's
/// roots named before the call.
pub(crate) struct Retention {
    row: &'static str,
    pid: u64,
    before: std::collections::HashSet<u64>,
}

/// `MANYTALK_LOCAL_RETAIN`'s N, read once a process (0: the retention check off).
static RETAIN_EVERY: std::sync::OnceLock<u64> = std::sync::OnceLock::new();

/// `MANYTALK_LOCAL_RETAIN`'s N (0 without it), read once a process.
#[inline(always)]
fn retention_every() -> u64 {
    *RETAIN_EVERY.get_or_init(|| {
        std::env::var("MANYTALK_LOCAL_RETAIN")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(0)
    })
}

/// Whether the retention check is set at all (`MANYTALK_LOCAL_RETAIN` above 0): the on twin's
/// test at a safe row's call (`send_at`), inline, before [`Interpreter::local_retention_before`]
/// (slice WS-Y7).
#[inline(always)]
pub(crate) fn retention_set() -> bool {
    retention_every() > 0
}

/// Whether the retention check runs at this safe row's call (`MANYTALK_LOCAL_RETAIN=N`: every
/// N-th call of a worker, `1` every call — the audit's probes —, a larger N for the whole suite,
/// whose every call would trace every holder twice), the setting read once a process.
fn retention_due() -> bool {
    thread_local! {
        static CALLS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
    }
    let every = retention_every();
    every > 0
        && CALLS.with(|c| {
            let n = c.get() + 1;
            c.set(n);
            n % every == 0
        })
}

/// A native frame kind's name for the report's freezes by cause (`MANYTALK_LOCAL_REPORT`).
fn native_kind_name(kind: &mt_process::NativeKind) -> &'static str {
    use mt_process::NativeKind as K;
    match kind {
        K::ScopeExit { .. } => "nativeScopeExit",
        K::StructuredJoin { .. } => "nativeStructuredJoin",
        K::AtomicBoundary { .. } => "nativeAtomicBoundary",
        K::NestedBoundary { .. } => "nativeNestedBoundary",
        K::ChildBoundary { .. } => "nativeChildBoundary",
        K::AccessWait { .. } => "nativeAccessWait",
        K::BuildDictionary { .. } => "nativeBuildDictionary",
        K::HandlerSearch { .. } => "nativeHandlerSearch",
        K::HandlerRun { .. } => "nativeHandlerRun",
        K::UnwindContinue(_) => "nativeUnwindContinue",
        K::AfterFault(_) => "nativeAfterFault",
        K::Crossed { .. } => "nativeCrossed",
        K::Forwarded { .. } => "nativeForwarded",
        K::AllocateDuring { .. } => "nativeAllocateDuring",
        K::Resend { .. } => "nativeResend",
        K::FaultScope => "nativeFaultScope",
        K::ReExecute { .. } => "nativeReExecute",
        K::OfferWait { .. } => "nativeOfferWait",
        _ => "nativeOther",
    }
}

/// The interpreter's side of the local space: the route, the collections, the freezes, the
/// escapes and the checks (`RuntimeDiagnostics localSpace` reads the heap's own counters).
/// The oops that the interpreter itself holds, roots of a local collection of any domain: `scratch`,
/// `pinned` and what an export under way holds.
fn trace_own_holders(
    scratch: &[Oop],
    pinned: &[Oop],
    exported: &mut ExportedValues,
    visit: &mut dyn FnMut(Oop),
) {
    scratch.iter().for_each(|&o| visit(o));
    pinned.iter().for_each(|&o| visit(o));
    for values in [&mut exported.carried, &mut exported.described] {
        values.trace(&mut |o: &mut Oop| visit(*o));
    }
    exported.made.iter().for_each(|&o| visit(o));
}

impl Interpreter {
    /// The on twin's native step (ADR-037 B.2; WS-Y1's audit, slice WS-Y3b's per kind): the
    /// kinds the audit read run as the bytecodes do — `BuildDictionary`'s steps (read with its
    /// row), a handler search's `handles:` sends and a handler's return (`HandlerSearch`,
    /// `HandlerRun`), an unwind's continuation (`UnwindContinue`), a fault's completion
    /// (`AfterFault`; `Crossed` and `Forwarded`, unless the value is lost, for then the step makes a
    /// failure as a boundary's does), `allocateDuring:`'s return (`AllocateDuring`), a parked send reissued
    /// (`Resend`: the reissued primitive is routed by its own row at `send_at`), the fault
    /// scope's answer (`FaultScope`) and a parked access re-executed (`ReExecute`): each moves its
    /// own process's frames and stack, sends in its own process and keeps nothing past the step
    /// in Rust memory; the unwinder's exit protocols it may begin are those a bytecode's return
    /// begins too. Every other kind — a scope's exit and a structured join, which close records
    /// and deliver outcomes across processes, a transaction's boundaries, the Level 0 frames —
    /// is a `Freeze` row's: the domain frozen by marking first and the route global while the
    /// step runs. Out of line, so that `step_native` stays the function it was in every other
    /// mode.
    #[inline(never)]
    pub(crate) fn step_native_low_latency(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        index: usize,
        kind: mt_process::NativeKind,
    ) -> crate::Step {
        use mt_process::NativeKind as K;
        type On = crate::transactions::PlainLowLatency;
        let read = matches!(
            kind,
            K::BuildDictionary { .. }
                | K::HandlerSearch { .. }
                | K::HandlerRun { .. }
                | K::UnwindContinue(_)
                | K::AfterFault(_)
                | K::Crossed { lost: false, .. }
                | K::Forwarded { lost: false, .. }
                | K::AllocateDuring { .. }
                | K::Resend { .. }
                | K::FaultScope
                | K::ReExecute { .. }
        );
        // The report's native steps by kind (`MANYTALK_LOCAL_REPORT` alone): what a domain's
        // process steps through, frozen or not.
        if heap.local_attached() == Some(process.pid) && !heap.local_quiet() {
            mt_heap::local_note_native(native_kind_name(&kind));
        }
        if process.kind == mt_process::ProcessKind::Rule {
            // §4.9.5: the native frames' sends are the rule's mode's. A rule is no hot path: the
            // rest of the audit is as below.
            if read || heap.local_blocked() {
                return self.step_native::<crate::rules::InRule<On>>(heap, process, index, kind);
            }
            self.local_freeze_for(heap, process, mt_heap::FreezeCause::Native);
            let step = self.step_native::<crate::rules::InRule<On>>(heap, process, index, kind);
            heap.local_unblock();
            return step;
        }
        if read || heap.local_blocked() {
            return self.step_native::<On>(heap, process, index, kind);
        }
        if heap.local_attached() == Some(process.pid) && !heap.local_quiet() {
            heap.local_note_freeze(native_kind_name(&kind), false);
        }
        self.local_freeze_for(heap, process, mt_heap::FreezeCause::Native);
        let step = self.step_native::<On>(heap, process, index, kind);
        heap.local_unblock();
        step
    }

    /// The retention check's snapshot before a safe row's call (merge gate 3): under
    /// `MANYTALK_LOCAL_RETAIN=1` and the on twin alone, every oop the Rust holders outside D.2's
    /// roots name — the shared world, the authority tables, the ledger, the scheduler, and this
    /// interpreter's String positions and code places (the method cache and the operation cache
    /// key code and runtime objects, global by B.3).
    pub(crate) fn local_retention_before(
        &mut self,
        heap: &Heap,
        process: &Process,
        entry: &crate::primitives::PrimitiveEntry,
        base: usize,
        arity: usize,
    ) -> Option<Box<Retention>> {
        if entry.escape != crate::primitives::EscapeClass::Safe
            || !heap.low_latency()
            || !retention_due()
        {
            return None;
        }
        let _ = (base, arity);
        Some(Box::new(Retention {
            row: entry.name,
            pid: process.pid,
            before: self.local_holder_oops(),
        }))
    }

    /// The retention check after the call: no holder names anew a plain local object of the
    /// caller's domain — the receiver, an argument, an object the call allocated; each finding a
    /// violation.
    #[allow(clippy::boxed_local)] // boxed in `send_at`, so that its frame keeps its size
    pub(crate) fn local_retention_after(&mut self, heap: &Heap, retention: Box<Retention>) {
        let after = self.local_holder_oops();
        for raw in after.difference(&retention.before) {
            let o = Oop::from_raw(*raw);
            // A plain local object of the caller's domain — its receiver, an argument or what
            // the call allocated: what no holder outside D.2's roots may name. Another domain's
            // objects come and go with the other workers' processes, which the scheduler holds.
            if heap.is_plain_local_of(retention.pid, o) {
                heap.local_violation(&format!(
                    "retention: the safe row {} left {o:?} in a Rust holder outside D.2's roots",
                    retention.row
                ));
            }
        }
    }

    /// Every oop the Rust holders outside D.2's roots name (the retention check's reading). The
    /// worker's String positions are not read: they keep an address as a key, which space 3's
    /// recycling count qualifies at every lookup (B.2's `stringAt`, safe on that fix; RV-Y1's
    /// case is its own test).
    fn local_holder_oops(&mut self) -> std::collections::HashSet<u64> {
        let mut oops = std::collections::HashSet::new();
        let mut add = |o: &mut Oop| {
            oops.insert(o.raw());
        };
        self.world.trace(Visit::Read, &mut add);
        self.authority.trace_roots(Visit::Read, &mut add);
        crate::actors::trace_ledger(&self.ledger, &mut add);
        self.sched.trace_roots(Visit::Read, &mut add);
        oops.extend(self.code_places.keys().map(Oop::raw));
        oops
    }

    /// `Interpreter::alloc` under `--low-latency` (B.1): the local route where every condition
    /// holds — a due local collection first (D.1) —, else the global path. A space 3 carved out
    /// asks a global stop, which empties it, and the request tries the route once more (build
    /// notes 1).
    ///
    /// Since slice WS-Y7 (the administrator's decision D197 (3)) its first part is **the fast
    /// path**: where B.1's conditions on the request and the process hold
    /// ([`local_route_holds`](Self::local_route_holds)) and the worker's fast frame is open for
    /// the process (`Heap::alloc_local_fast`: the domain attached, no stretch blocked, below the
    /// due point, within the frame), the object is bumped there; anything else takes the route,
    /// the due collection and the refill as before, out of line, which open the fast frame again.
    #[inline(never)]
    pub(crate) fn alloc_low_latency(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        request: AllocRequest,
    ) -> Result<Oop, VmError> {
        #[cfg(debug_assertions)]
        self.held_at(heap, process, crate::held::Point::Allocation(request.len));
        if self.local_route_holds(process, &request)
            && let Some(oop) = heap.alloc_local_fast(&request, process.pid)
        {
            // Every object the fast path places is one the route and B.1's size cut, headers
            // counted, would place (review RV-Y7: the cut once missed the headers).
            debug_assert!(
                self.local_route(heap, process, &request).is_ok()
                    && heap.object_words(oop) <= mt_heap::MAX_LOCAL_WORDS,
                "the fast path placed an object the slow path would not"
            );
            #[cfg(feature = "fault-injection")]
            self.injected_shortage(process, &request)?;
            return Ok(oop);
        }
        self.alloc_low_latency_slow(heap, process, request)
    }

    /// B.1's conditions on the request and the process alone, every one of
    /// [`local_route`](Self::local_route)'s but the worker's slot's (the domain attached for
    /// the process, no stretch blocked), which the fast frame holds (slice WS-Y7): `true` where
    /// the route would take the request local. Inline, so that the fast path reads each field
    /// once; the slow path keeps the route's order, which names a refusal's reason.
    #[inline(always)]
    fn local_route_holds(&self, process: &Process, request: &AllocRequest) -> bool {
        if request.outside_attempt
            || process.txn.is_some()
            || process.attempt.is_some()
            || process.kind.is_shell()
            || process.invocation.is_some()
            || !process.authority.alloc_stack.is_empty()
            || matches!(request.format, Format::Weak | Format::Ephemeron)
        {
            return false;
        }
        let class = Some(request.class);
        if [
            wk::SYMBOL,
            wk::COMPILED_METHOD,
            wk::COMPILED_BLOCK,
            wk::SAFE_CALLABLE,
        ]
        .into_iter()
        .any(|k| self.well_known_class(k) == class)
        {
            return false;
        }
        let own = match process.authority.default {
            // Beneath a lease with a quota the global path charges the words (ADR-018 A9.3, C.6).
            Some(mt_authority::DefaultLease {
                sub: Some(sub),
                quota: None,
                ..
            }) => request.tag == sub.tag(),
            Some(_) => false,
            None => process.authority.has_home() && process.authority.home_tag() == request.tag,
        };
        own || (request.tag == Tag::RUNTIME && self.is_class_of_activations(class))
    }

    /// Whether `class` is that of an activation's environment or of its view.
    #[inline]
    fn is_class_of_activations(&self, class: Option<mt_core::ClassIndex>) -> bool {
        self.well_known_class(wk::VARIABLE_ENVIRONMENT) == class
            || self.well_known_class(wk::CONTEXT) == class
    }

    /// [`alloc_low_latency`](Self::alloc_low_latency)'s slow path (slice WS-Y7: its body before
    /// the fast path): B.1's route with its reasons, a due local collection first (D.1), the
    /// local allocation with its refill, else the global path.
    #[inline(never)]
    fn alloc_low_latency_slow(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        request: AllocRequest,
    ) -> Result<Oop, VmError> {
        match self.local_route(heap, process, &request) {
            Ok(()) => {
                if heap.local_due() {
                    self.local_collect(heap, process, None);
                }
                if heap.local_scan_wants_stop() {
                    self.local_stop_for_the_checks(heap, process);
                }
                match heap.alloc_local(request) {
                    Ok(oop) => {
                        #[cfg(feature = "fault-injection")]
                        self.injected_shortage(process, &request)?;
                        return Ok(oop);
                    }
                    Err(LocalRefused::Full) => loop {
                        // Counted as the local space's stop, not a request (slice WS-E11); led
                        // only while still refused after a stop this worker parked through
                        // (ADR-032 E.11.7's F3 (a); slice WS-LS0).
                        let led = {
                            let mut roots: [&mut dyn Roots; 2] = [process, self];
                            heap.collect_for_local_space(&mut roots)
                        };
                        if self.local_route(heap, process, &request).is_ok() {
                            match heap.alloc_local(request) {
                                Ok(oop) => {
                                    #[cfg(feature = "fault-injection")]
                                    self.injected_shortage(process, &request)?;
                                    return Ok(oop);
                                }
                                Err(LocalRefused::Full) if !led => continue,
                                Err(_) => {}
                            }
                        }
                        heap.local_note_global(8, &request);
                        break;
                    },
                    Err(LocalRefused::Global) => heap.local_note_global(7, &request),
                }
            }
            Err(reason) => heap.local_note_global(reason, &request),
        }
        self.alloc_unengaged(heap, process, request)
    }

    /// B.1's route, every condition on the request (B.1 as WS-Y1 amended it): the domain's own
    /// process makes it — attached on this worker, outside an open attempt (tested on the
    /// process's attempt, never the frame: C.6's `outside_attempt` allocations go global while one
    /// runs, the review RV-Y2's condition (b)), no Level 0 shell or chain, no structured
    /// invocation's process (G) —, under its own tag (its home region's, or its default lease's
    /// fresh subdivision, unless that lease descends from one with a quota, which only the global
    /// path charges; a frame's `Context` under the runtime tag), no lease or region selected,
    /// outside a `Freeze` row or a native step, not a weak format, an `Ephemeron`, a Symbol, code
    /// or a safe callable (B.3). The size cut (8 KiB) is the heap's.
    /// A refusal names its reason, an index into `mt_heap::GLOBAL_REASONS` (the words each rule
    /// leaves global, counted for `MANYTALK_LOCAL_REPORT`).
    fn local_route(
        &self,
        heap: &Heap,
        process: &Process,
        request: &AllocRequest,
    ) -> Result<(), usize> {
        if request.outside_attempt || process.txn.is_some() || process.attempt.is_some() {
            return Err(0);
        }
        if process.kind.is_shell() || process.level0_chain_open() || process.invocation.is_some() {
            return Err(1);
        }
        if !process.authority.alloc_stack.is_empty() {
            return Err(2);
        }
        if heap.local_attached() != Some(process.pid) {
            return Err(3);
        }
        if heap.local_blocked() {
            return Err(4);
        }
        if matches!(request.format, Format::Weak | Format::Ephemeron) {
            return Err(5);
        }
        let class = Some(request.class);
        if [
            wk::SYMBOL,
            wk::COMPILED_METHOD,
            wk::COMPILED_BLOCK,
            wk::SAFE_CALLABLE,
        ]
        .into_iter()
        .any(|k| self.well_known_class(k) == class)
        {
            return Err(6);
        }
        let own = match process.authority.default {
            // Beneath a lease with a quota the global path charges the words (ADR-018 A9.3, C.6).
            Some(mt_authority::DefaultLease {
                sub: Some(sub),
                quota: None,
                ..
            }) => request.tag == sub.tag(),
            Some(_) => false,
            None => process.authority.has_home() && process.authority.home_tag() == request.tag,
        };
        // A frame's environment and the view of it (`materialise`: runtime-protected, never `for_runtime`, slice
        // WS-Y3b's finding — the suite's 67 M words the tag rule left global were these): the
        // process's own record, B.1's hint.
        if own || (request.tag == Tag::RUNTIME && self.is_class_of_activations(class)) {
            Ok(())
        } else {
            Err(2)
        }
    }

    /// A local collection of the attached domain (D.2), `escape` making it a freeze by marking
    /// (D.3): its roots the process, the worker's `scratch`, the interpreter's `pinned`,
    /// `exported` and `parked` (RV-Y1), read-only. Under the checking setting I1 is checked over the holders
    /// outside those roots first.
    pub(crate) fn local_collect(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        escape: Option<FreezeCause>,
    ) -> LocalCollection {
        // The stack's low-water mark (RV-Y3's hazard 7; slice WS-Y4): the frames below the
        // topmost one that existed at the domain's last collection that left nothing plain
        // reachable were not written since, so the roots are read from it up — a deep recursion
        // through a `Freeze` row reads a few frames a freeze, not the whole stack.
        let mark = heap.local_stack_mark();
        let (frame, stack) = if heap.local_attached() == Some(process.pid) {
            process.local_roots_from(mark.generation, mark.frame)
        } else {
            (0, 0)
        };
        if heap.local_config().verify {
            self.local_check_holders(heap, process.pid, "a local collection");
            Self::local_check_below_the_mark(heap, process, frame, stack);
        }
        let frames_read = process.frames.len() - frame;
        let scratch = &self.scratch;
        let pinned = &self.pinned;
        let exported = &mut self.exported;
        let parked = &mut self.parked;
        let collected = heap.local_collect(
            &mut |visit: &mut dyn FnMut(Oop)| {
                process.trace_local_roots(frame, stack, &mut |o: &mut Oop| visit(*o));
                trace_own_holders(scratch, pinned, exported, visit);
                parked
                    .iter_mut()
                    .for_each(|p| p.trace(Visit::Read, &mut |o: &mut Oop| visit(*o)));
            },
            escape,
        );
        if collected.collected {
            heap.local_note_frames(frames_read);
        }
        // Nothing plain is reachable from the process any more: its frames now are the mark's.
        if collected.escaped || collected.froze {
            heap.local_set_stack_mark(process.generation());
        }
        collected
    }

    /// The primitive row `entry`'s audit column in the on twin (B.2; WS-Y1's column): `Safe`,
    /// nothing; `EscapeArgs`, the receiver's and the `arity` arguments' closures escape (from the
    /// process's stack at `base`); `Freeze`, the domain freezes by marking and the route
    /// allocates global while the row runs — answered `true`, the caller closing the stretch.
    #[inline(never)]
    pub(crate) fn local_before_row(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        entry: &crate::primitives::PrimitiveEntry,
        base: usize,
        arity: usize,
    ) -> bool {
        match entry.escape {
            crate::primitives::EscapeClass::Safe => false,
            crate::primitives::EscapeClass::EscapeArgs => {
                for &o in &process.stack[base.saturating_sub(1)..base + arity] {
                    heap.local_escape(o);
                }
                false
            }
            crate::primitives::EscapeClass::Handover => {
                // B.2's handover (slice WS-Y3b; G's "a new process's roots"): what the row hands
                // other processes — its receiver's and arguments' closures, a creator's dynamic
                // bindings — escapes first; the row's allocations are global while it runs; the
                // domain's other objects stay local.
                for &o in &process.stack[base.saturating_sub(1)..base + arity] {
                    heap.local_escape(o);
                }
                for &(key, value) in &process.dyn_bindings {
                    heap.local_escape(key);
                    heap.local_escape(value);
                }
                heap.local_block();
                true
            }
            crate::primitives::EscapeClass::Freeze => {
                if heap.local_attached() == Some(process.pid) && !heap.local_quiet() {
                    heap.local_note_freeze(entry.name, true);
                }
                self.local_freeze_for(heap, process, FreezeCause::Primitive)
            }
        }
    }

    /// The freeze by marking before a `Freeze` row or a native step runs (B.2; D.3), and the
    /// stretch in which the route allocates global opened: `true`, the caller closing it with
    /// `Heap::local_unblock`. Nothing without a domain attached for `process`.
    pub(crate) fn local_freeze_for(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        cause: FreezeCause,
    ) -> bool {
        if heap.local_attached() == Some(process.pid) {
            self.local_collect(heap, process, Some(cause));
        }
        heap.local_block();
        true
    }

    /// The freeze at an attempt's entry (D.3; E.5's persist + collect, parked by D192): before the
    /// first `InAttempt` step of `process`, interpreted or compiled, however its `Process.txn` was
    /// set (RV-Y2's condition (a)) — the survivors escape in place unless nothing was allocated
    /// locally since the last freeze. Its domain is attached for the collection where it is
    /// parked, and detached again.
    #[inline(never)]
    pub(crate) fn local_attempt_entry(&mut self, heap: &mut Heap, process: &mut Process) {
        if process.kind.is_shell() {
            return;
        }
        if heap.local_attached() == Some(process.pid) {
            if !heap.local_quiet() {
                heap.local_note_freeze("attemptEntry", false);
                self.local_collect(heap, process, Some(FreezeCause::Attempt));
            }
            return;
        }
        let other = heap.local_attached();
        heap.local_attach(process.pid);
        if !heap.local_quiet() {
            heap.local_note_freeze("attemptEntry", false);
            self.local_collect(heap, process, Some(FreezeCause::Attempt));
        }
        heap.local_detach();
        if let Some(pid) = other {
            heap.local_attach(pid);
        }
    }

    /// Escapes every plain local object `process`'s roots reach (C.4): a new process's first
    /// frames and bindings, which its creator filled, and an ending process's remains — its
    /// result, its failure, what its settlement hands on.
    pub(crate) fn local_escape_process(heap: &Heap, process: &mut Process) {
        if !heap.low_latency() {
            return;
        }
        process.trace(Visit::Read, &mut |o: &mut Oop| heap.local_escape(*o));
    }

    /// The global stop that the checks ask for where what they read has grown by nothing but what waits
    /// for one ([`Heap::local_scan_wants_stop`]), after every check of every domain: the running one's
    /// at a local collection of its own, the others' at once. So the stop hides nothing that their own
    /// collections would have found. The checks and the collection are one stop of the world, in which no
    /// other worker comes in between.
    #[cold]
    fn local_stop_for_the_checks(&mut self, heap: &mut Heap, process: &mut Process) {
        let mut roots: [&mut dyn Roots; 2] = [process, self];
        let mut stop = heap.stop_for_the_checks(&mut roots);
        // Another worker may have come while this one waited, or a collection.
        if !stop.local_scan_wants_stop() {
            return;
        }
        self.local_collect(&mut stop, process, None);
        self.local_check_shared_holders(&stop, process.pid);
        let sched = Arc::clone(&self.sched);
        let check_stack = |parked: &mut Process| {
            let mark = stop.local_parked_stack_mark(parked.pid);
            let (frame, stack) = parked.local_roots_from(mark.generation, mark.frame);
            Self::local_check_below_the_mark(&stop, parked, frame, stack);
        };
        for pid in sched.pids() {
            sched.with_process(pid, check_stack);
        }
        self.parked.iter_mut().for_each(check_stack);
        let (scratch, pinned) = (&self.scratch, &self.pinned);
        let (exported, parked) = (&mut self.exported, &mut self.parked);
        let all = stop.local_verify_every_domain(&mut |visit| {
            let mut held_by = |process: &mut Process| {
                let pid = Some(process.pid);
                process.trace(Visit::Read, &mut |o: &mut Oop| visit(pid, *o));
            };
            held_by(process);
            for pid in sched.pids() {
                sched.with_process(pid, &mut held_by);
            }
            parked.iter_mut().for_each(held_by);
            trace_own_holders(scratch, pinned, exported, &mut |o| visit(None, o));
        });
        if all {
            let mut roots: [&mut dyn Roots; 2] = [process, self];
            stop.collect_local_space(&mut roots);
        }
    }

    /// The frames of `process` below `frame` and its slots below `stack`, which its stack's mark lets a
    /// local collection skip, name no plain local object of its domain.
    fn local_check_below_the_mark(heap: &Heap, process: &mut Process, frame: usize, stack: usize) {
        let pid = process.pid;
        let mut found = Vec::new();
        process.trace_below(frame, stack, &mut |o: &mut Oop| {
            if heap.is_plain_local_of(pid, *o) {
                found.push(*o);
            }
        });
        for o in found {
            heap.local_violation(&format!(
                "below the stack's mark (frame {frame}, slot {stack}) of process {pid} lies the \
                 plain local object {o:?}"
            ));
        }
    }

    /// I1 over the shared holders for every domain but `pid`'s: the world, the authority tables and the
    /// ledger name no plain local object at all.
    fn local_check_shared_holders(&mut self, heap: &Heap, pid: u64) {
        let mut found: Vec<(&'static str, Oop)> = Vec::new();
        let mut check = |kind: &'static str, o: Oop| {
            if heap.is_plain_local(o) && !heap.is_plain_local_of(pid, o) {
                found.push((kind, o));
            }
        };
        self.world
            .trace(Visit::Read, &mut |o: &mut Oop| check("the world", *o));
        self.authority.trace_roots(Visit::Read, &mut |o: &mut Oop| {
            check("the authority tables", *o)
        });
        crate::actors::trace_ledger(&self.ledger, &mut |o: &mut Oop| check("the ledger", *o));
        for (kind, o) in found {
            heap.local_violation(&format!(
                "before a stop of the checks: {kind} names the plain local object {o:?}"
            ));
        }
    }

    /// I1 over the holders outside D.2's roots (H; the brief's item 10: no holder outside them
    /// names a plain local object of `pid`'s domain): the shared world, the scheduler's processes
    /// but `pid`'s own, the ledger's records and the authority tables. Each finding is counted and
    /// reported (`SharedHeap::local_violation`).
    pub(crate) fn local_check_holders(&mut self, heap: &Heap, pid: u64, when: &str) {
        let mut found: Vec<(&'static str, Oop)> = Vec::new();
        let mut check = |kind: &'static str, o: Oop| {
            if heap.is_plain_local_of(pid, o) {
                found.push((kind, o));
            }
        };
        self.world
            .trace(Visit::Read, &mut |o: &mut Oop| check("the world", *o));
        self.authority.trace_roots(Visit::Read, &mut |o: &mut Oop| {
            check("the authority tables", *o)
        });
        crate::actors::trace_ledger(&self.ledger, &mut |o: &mut Oop| check("the ledger", *o));
        // The running process is no scheduler's while it runs or settles: what the scheduler holds
        // is every other process's.
        self.sched.trace_roots(Visit::Read, &mut |o: &mut Oop| {
            check("the scheduler's processes", *o);
        });
        for (kind, o) in found {
            heap.local_violation(&format!(
                "at {when}: {kind} names {o:?}, a plain local object of process {pid}"
            ));
        }
    }

    /// Ends `process`'s domain at its settlement (C.4): its remains escape first, I1 is checked
    /// under the checking setting, and the heap ends the domain — its L chunks to the pool, its
    /// LX chunks global in place.
    pub(crate) fn local_end_of(&mut self, heap: &mut Heap, process: &mut Process) {
        if !heap.low_latency() {
            return;
        }
        Self::local_escape_process(heap, process);
        if heap.local_config().verify {
            self.local_check_holders(heap, process.pid, "a domain's end");
        }
        heap.local_end(process.pid);
    }
}
