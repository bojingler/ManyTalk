//! The offer point of a governed block, and the restarts it offers (§19.12.3, §19.12.4; ADR-041
//! A–C).
//!
//! A block that a failure can leave — the body of a process, a transaction's scope — has an offer
//! point where a signal raised in it has found no handler and is about to end it. It lies before
//! anything is unwound: where the default action gives up (`Interpreter::unhandled`), and where the
//! handler search meets an abort boundary (`Interpreter::abort_boundary_crossing`). A cancellation
//! has none, nor an `Error` that leaves the body of a task scope: the `ScopeFailure` signalled for it
//! below the scope has its own.
//!
//! **The offered restarts** (`Interpreter::offered_restarts`) are those that the signal sees,
//! innermost first, the first of each name; of them those that declare their parameters and were
//! established in the block. A local restart so hides an outer one of its name. The signal's own
//! restart, `#resume`, comes before all. It is offered when the escape schema of the exception's
//! class declares a resumption kind; when it is not, it hides the name.
//!
//! **The limit is the description's** ([`RESTART_LIMIT`]): it lists the innermost, and whoever chooses
//! from it chooses among these. An answer plan names a restart without having seen a description, so
//! where one governs the block it finds every restart on offer.
//!
//! **What the runtime knows of resumability.** Nothing is sent to the exception here (§19.12.3). A
//! reconstruction cannot be resumed. For any other exception the runtime reads the method
//! `isResumable` of its exact class: one that does nothing but answer `true` or `false` tells. The
//! kernel's methods do so after the primitive that knows a reconstruction (`IS_RESUMABLE`). Where the
//! answer is computed, `#resume` is not offered, and hides.
//!
//! **What is kept.** An offer that nobody answers lapses (a supervised process waits for an answer
//! first, `channels`): the restarts are recorded in an Array before their frames go,
//! `[cut, name, report, declaration, standard, name, …]` ([`RECORD_CUT`], [`RECORD_ROWS`],
//! [`offered_restart`]), and travel with the exception ([`Failed::offer`]) to the encoder, which
//! describes the exception and the offer together (`mt_facilities::offers`). For `#resume` the record
//! holds the kind of the resumption value in the declaration's place. An offer whose record cannot be
//! allocated is marked with `true`; the failure then says that one was omitted (§27.6.4).

use mt_bytecode::{Instruction, layout::method};
use mt_core::layout::{
    class_object, exception_escape_schema as es, offered_restart, primitive_declaration,
    well_known_classes,
};
use mt_core::{AllocationClass, FaultOperation, InjectionPoint, Oop};
use mt_heap::{AllocRequest, Heap};
use mt_process::{Failed, Frame, FrameKind, Marker, NativeKind, Process};

use crate::answer_plans;
use crate::runtime::{rt_bytes, rt_set_slot, rt_slot};
use crate::unwind::{RESTART_DECLARATION, RESTART_NAME, RESTART_REPORT};
use crate::{Interpreter, Step, VmError};

/// The most restarts the description of an offer lists; the outermost are left out, and it says so
/// (§19.12.3, §19.11.9).
pub const RESTART_LIMIT: usize = 32;

/// The element of an offer's record that tells whether restarts were left out: a Boolean.
pub const RECORD_CUT: usize = 0;
/// The first element of an offer's record that belongs to a restart: [`offered_restart::LENGTH`]
/// for each, in that module's order.
pub const RECORD_ROWS: usize = 1;

/// The primitive before whose failure a method `isResumable` answers for a reconstruction
/// (`primitives::exceptions::exception_is_resumable`). Its body is read as a method without one is.
const IS_RESUMABLE: &str = "exceptionIsResumable";

/// The restarts a block offers for one signal ([`Interpreter::offered_restarts`]). The oops are
/// valid until the next allocation.
#[derive(Default)]
pub(crate) struct Offered {
    /// The frame of each restart: of its establishment, for `#resume` of the signal.
    pub(crate) frames: Vec<usize>,
    /// `offered_restart::LENGTH` oops for each restart.
    pub(crate) rows: Vec<Oop>,
}

impl Offered {
    fn add(&mut self, frame: usize, row: [Oop; offered_restart::LENGTH]) {
        self.frames.push(frame);
        self.rows.extend(row);
    }

    /// Whether there are more than a description lists.
    fn is_cut(&self) -> bool {
        self.frames.len() > RESTART_LIMIT
    }
}

impl Interpreter {
    /// The offer point for `exception`, whose signal is about to end the innermost governed block
    /// (§19.12.4): the scope of the innermost transaction or layer, else the body of the process.
    /// Answers the failure that leaves the block, with its offer; `Err` with the step that the
    /// process goes on with when nothing leaves it: at the body of a supervised process the offer is
    /// posted and waits for an answer ([`offer_live`](Self::offer_live)). No channel reaches into a
    /// transaction (§19.12.7). An error of the posting itself, `InvalidSchedule` at one of its
    /// checkpoints, is not offered in its turn: it would arrive at the checkpoint again, without end.
    pub(crate) fn offer_point(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        exception: Oop,
    ) -> Result<Failed, Step> {
        let posting = |f: &Frame| matches!(f.kind, FrameKind::Native(NativeKind::OfferWait { .. }));
        if process.frames.iter().any(posting) {
            return Ok(exception.into());
        }
        let base = (process.frames.iter()).rposition(|f| f.marker == Marker::AbortBoundary);
        let governing = answer_plans::governing(process, base);
        let offered = (self.offered_restarts(heap, process, exception, base, governing.is_some()))
            .map_err(Step::Error)?;
        if offered.frames.is_empty() {
            return Ok(exception.into());
        }
        // The first step: the answer plan that governs the block (§19.12.6).
        if let Some(governed) = governing
            && let Some(step) = (self.apply_plan(heap, process, exception, governed, &offered))
                .map_err(Step::Error)?
        {
            return Err(step);
        }
        let failed = (self.record_offer(heap, process, exception, offered)).map_err(Step::Error)?;
        if base.is_some() {
            return Ok(failed);
        }
        self.offer_live(process, failed)
    }

    /// The restarts that the governed block above the frame `base` — the body of the process without
    /// one — offers for the signal `exception` is in. None when that signal was raised outside the
    /// block, as one that `pass` forwards may have been. All of them where a plan is to choose
    /// (`for_plan`); else no more than a description needs, which is one beyond its limit.
    pub(crate) fn offered_restarts(
        &self,
        heap: &Heap,
        process: &Process,
        exception: Oop,
        base: Option<usize>,
        for_plan: bool,
    ) -> Result<Offered, VmError> {
        let mut offered = Offered::default();
        let within = |index: &usize| base.is_none_or(|base| *index > base);
        let Some(signal) = process.signal_of(exception).filter(within) else {
            return Ok(offered);
        };
        // The names seen, by their words: a plan's walk may see many.
        let mut names = std::collections::HashSet::new();
        if let Some((name, kind)) = self.standard_restart(heap, exception)? {
            names.insert(name.raw());
            if let Some(kind) = kind {
                offered.add(signal, [name, self.nil, kind, self.true_object]);
            }
        }
        for index in process.restarts_below(signal).map(|(index, _)| index) {
            if !within(&index) || (offered.is_cut() && !for_plan) {
                break;
            }
            let slot = |i| self.read_temp(heap, process, index, i);
            let name = slot(RESTART_NAME)?;
            if !names.insert(name.raw()) {
                continue;
            }
            let declaration = slot(RESTART_DECLARATION)?;
            if declaration == self.nil {
                continue;
            }
            let row = [name, slot(RESTART_REPORT)?, declaration, self.false_object];
            offered.add(index, row);
        }
        Ok(offered)
    }

    /// The name of the standard restart of `exception`'s signal, `#resume`, with the kind of the
    /// value it takes where it may be offered; `None` when the signal has no such restart, so that
    /// one a program established may have the name.
    fn standard_restart(
        &self,
        heap: &Heap,
        exception: Oop,
    ) -> Result<Option<(Oop, Option<Oop>)>, VmError> {
        if self.refuses_resumption(heap, exception).is_some() {
            return Ok(None);
        }
        let class = self.class_of(heap, exception)?;
        let kind = match self.constant_resumability(heap, class)? {
            Some(false) => return Ok(None),
            Some(true) => self.resumption_kind(heap, class)?,
            None => None,
        };
        Ok(crate::runtime::find_symbol(heap, self, "resume").map(|name| (name, kind)))
    }

    /// What `isResumable` answers for an instance of `class` that is no reconstruction, when its
    /// method does nothing but answer it.
    fn constant_resumability(&self, heap: &Heap, class: Oop) -> Result<Option<bool>, VmError> {
        let Some(selector) = crate::runtime::find_symbol(heap, self, "isResumable") else {
            return Ok(None);
        };
        let Some(found) = self.lookup_method(heap, class, selector)? else {
            return Ok(None);
        };
        let declaration = rt_slot(heap, found, method::PRIMITIVE)?;
        if declaration != self.nil {
            let name = rt_slot(heap, declaration, primitive_declaration::NAME)?;
            if Some(name) != crate::runtime::find_symbol(heap, self, IS_RESUMABLE) {
                return Ok(None);
            }
        }
        let code = rt_bytes(heap, rt_slot(heap, found, method::BYTECODES)?)?;
        let instruction = |pc| Instruction::decode(code, pc).ok();
        let Some((first, next)) = instruction(0) else {
            return Ok(None);
        };
        let answered = match first {
            Instruction::PushTrue => true,
            Instruction::PushFalse => false,
            _ => return Ok(None),
        };
        let returns = matches!(instruction(next), Some((Instruction::ReturnMethod, _)));
        Ok(returns.then_some(answered))
    }

    /// The kind of the value a signal of exactly `class` may be resumed with from outside, as its
    /// escape schema declares it (§19.11.2).
    fn resumption_kind(&self, heap: &Heap, class: Oop) -> Result<Option<Oop>, VmError> {
        let schema = rt_slot(heap, class, class_object::DESCRIPTOR)?;
        let schemas = self.global_class(heap, "ExceptionEscapeSchema");
        if schemas.is_none()
            || heap.class_index_of(schema) != schemas
            || heap.len(schema) < es::SLOT_COUNT
        {
            return Ok(None);
        }
        let kind = rt_slot(heap, schema, es::RESUMPTION)?;
        Ok((kind != self.nil).then_some(kind))
    }

    /// `exception` with the record of `offered`, of the innermost [`RESTART_LIMIT`] where there are
    /// more, or with `true` where that cannot be allocated.
    fn record_offer(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        exception: Oop,
        offered: Offered,
    ) -> Result<Failed, VmError> {
        let mark = self.scratch.len();
        let cut = self.boolean(offered.is_cut());
        self.scratch.extend([exception, cut]);
        let listed = RESTART_LIMIT * offered_restart::LENGTH;
        self.scratch.extend(offered.rows.into_iter().take(listed));
        let len = self.scratch.len() - mark - 1;
        let record = self.alloc_record(heap, process, len);
        let exception = self.scratch[mark];
        let filled = match record {
            Ok(record) => (0..len)
                .try_for_each(|i| rt_set_slot(heap, record, i, self.scratch[mark + 1 + i]))
                .map(|()| record),
            Err(VmError::Allocation(_) | VmError::AllocFault(_)) => Ok(self.true_object),
            Err(e) => Err(e),
        };
        self.scratch.truncate(mark);
        filled.map(|offer| Failed { exception, offer })
    }

    /// An Array of `len` for the runtime alone: charged to no lease, as the description made from it
    /// (`mt_facilities::failure::Placement`), and behind the same fault hook.
    fn alloc_record(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        len: usize,
    ) -> Result<Oop, VmError> {
        let class = self.require_class(well_known_classes::ARRAY)?;
        let tag = self.runtime_tag(process)?;
        let request = AllocRequest::pointers(class, len)
            .with_tag(tag)
            .for_runtime()
            .in_class(AllocationClass::Reporting);
        mt_ledger::check(
            InjectionPoint::DuringFailureEncoding,
            AllocationClass::Reporting,
            FaultOperation::FailureEncode,
        )
        .map_err(|_| mt_heap::AllocError::InjectedFault(AllocationClass::Reporting))?;
        self.alloc(heap, process, request)
    }
}
