//! The bodies of [`mt_interp::TxHooks`] (ADR-019 A.6, L.3–L.7; §18.2 steps 4–8, §19, §27.6.4):
//! [`reserve_failure`] at an attempt's entry, [`export`] at its abort boundary before the
//! rollback, [`reconstruct`] after it. `crate::install` sets them; `mt_interp::transactions`'
//! boundary frame calls them (WS-T1.1), and their bodies are slice WS-X1.1's.
//!
//! # The reservation (L.7; B.4 step 1)
//!
//! Every entry of `Transaction atomic:` outside an attempt secures one receiving-domain
//! `TransactionFailure`, which the entry keeps in `Process.reserved_failure`: the one held when
//! it was allocated with the tag `Interpreter::runtime_tag` answers now — the same receiving
//! domain, a structured child's default lease or the home region —, else a fresh one, allocated
//! outside any attempt (`AllocationClass::Reporting`) after the fault hook
//! `(BeforeCompoundAcceptance, Reporting, AttemptEntry)`. When it cannot be had the entry signals
//! `ResourceExhausted` before any effect (F-34.3-184). The steady state allocates nothing at
//! entry: an unused reservation stays for the next one. A `TransactionFailure` needs no
//! non-resumable record: `exceptionResume` takes its class for the boundary kind (L.5), so
//! delivering the reservation allocates nothing.
//!
//! **The signatures of slice M6.0** (ADR-020 F.5, A.6): [`reserve_failure`] answers the
//! reservation it secured for the boundary its [`ReservationSite`] names, instead of writing
//! `Process.reserved_failure` — `atomicRun`'s entry keeps it there as before; a layer's entry
//! (`NestedEntry`, WS-T3.1) keeps it in its `Layer` —, and [`reconstruct`] takes the reservation it
//! spends, which its boundary forgets when the answer is that very object. The bodies changed with
//! the signatures only: the reservation is still armed in `Process.reserved_failure` at the
//! export, and allocated outside any attempt; WS-X2.1 arms it at delivery and places a layer's in
//! the enclosing layer's chunks.
//!
//! # The export (L.3)
//!
//! Before the rollback, with the crossing exception rooted: the reservation is **armed** first —
//! filled, without allocating, with what a delivery under exhaustion carries: the tag Symbol
//! (the schema's tag name, else the class name; `failure::tag_of`), which is also its
//! `messageText`, and the `origin`, `#error` when the exception is an `Error` and `#nonError`
//! otherwise, decided by `Interpreter::is_error`'s class test, since extraction runs no
//! application method, `isResumable` included (L.6). Then the trusted encoder runs with
//! `Recipient::AbortBoundary { attempt, receiving }`, `receiving` the process's own domain (its
//! actor's in a turn; `Principal::domain`): no reference into the attempt's chunks survives,
//! a value the attempt allocated is copied out, every allocation lies outside the chunks, after
//! the fault hook `(DuringFailureEncoding, Reporting, FailureEncode)` (the module documentation
//! of `mt_facilities::failure`). The encoder's minimal record is `Export::Minimal`; a read that
//! could not be made consistent is `Export::Retry`, which the boundary turns into a retry
//! (§19.2; WS-T1.2's transition).
//!
//! # The reconstruction (L.4–L.6)
//!
//! After the rollback and the boundary frame's pop, after the fault hook
//! `(DuringFailureEncoding, Reporting, FailureReconstruct)`, with the tag `runtime_tag` answers
//! and outside any attempt: a `#typed` description becomes a fresh instance of the schema's
//! class (`failure::reconstruct_in`: by position, the omission defaults installed, no
//! constructor, no `initialize`; F-34.3-057), recorded `NonResumable::Boundary`, so resuming it
//! signals `TransactionBoundaryError` (L.5, §18.3); any other description becomes a fresh
//! `TransactionFailure` (L.6, §19.8) carrying it, its tag (also its `messageText`), the armed
//! origin and the reason `#descriptive` — `#unsupported` when the description is typed but its
//! schema names no class a reconstruction could establish —, of the boundary kind by its class.
//! The boundary signals the result at the `atomic:` send.
//!
//! # Exhaustion (L.7; §27.6.4, §27.6.10 row 3; X-27.6.10-03, F-34.3-184)
//!
//! When the encoding cannot allocate or its fault hook fires (`Export::Minimal`), or the
//! reconstruction cannot (its hook, the instance or its non-resumable record, the
//! `TransactionFailure`), the rollback has completed regardless — it allocates nothing (B.7) —
//! and the receiving domain gets the reserved instance, armed at the export and finished now
//! inside a `NoAllocZone`: the reason (`#encodingExhaustion`, `#reconstructionExhaustion`), the
//! packed minimal record, no description, so no rejected reference is kept. The reservation is
//! spent; the next entry takes a new one. Causal depth is the encoder's: the schema's
//! `causalLimit`, by default `Limits::causal_depth` (16), the chain cut by identity.
//!
//! # Code changes (B.10; WS-T1.3)
//!
//! The export compares the attempt's code epoch with the session's first: an attempt that began
//! under code a change has replaced answers `Export::Retry`, so it retries under the new code
//! rather than exporting what the old code computed (L.3's validity bullet). Since WS-T1.3 every
//! exception but a `Warning` or `Notification` that no handler inside forwarded crosses (L.1), so
//! a non-`Error` reaches the export directly with the origin `#nonError`.
//!
//! # The attempt's view (L.3; WS-X1.2)
//!
//! The export runs before the rollback with the attempt's record in place, so every read the
//! encoder makes of a shared location — a field of a region-0 exception or of a cause, a slot or
//! unit of a region-0 or shared region's object a projection describes — is the attempt's: its
//! own redo first, a read-set entry otherwise, validated with the attempt's other reads
//! (`mt_facilities::failure`, "Reading in the attempt's view"). A read that cannot be made
//! consistent — a failed extension, a hold beyond the wait budget — answers `Export::Retry`, and
//! the boundary retries the attempt (`Interpreter::retry_attempt`, `RetryWait::None`): nothing of
//! it is delivered, neither a description nor the minimal record (§19.2), and the next attempt's
//! export delivers. The reservation armed before the encoder ran keeps the retried attempt's tag
//! and origin, which every later export arms again before a delivery reads them. A reference read
//! out of a shared location, possibly out of the redo buffer, is validated against the discarded
//! chunks like every other (§19.4–19.5).
//!
//! What is left: M6's closed children add witness validation before the export and the
//! reservation per nested boundary.
//!
//! # The trusted accessors (ADR-019 C.11; WS-T1.4)
//!
//! The one store this module makes while the attempt is attached is the arming of the
//! reservation, an object allocated outside any attempt: bookkeeping
//! (`mt_authority::write_bookkeeping_slot_trusted`), which the rollback leaves armed. The
//! reconstruction runs after the rollback, outside any attempt: its stores fill the fresh
//! `TransactionFailure` or finish the reservation, and its reads are of the frozen description
//! and of the reservation.

use mt_authority::{Principal, Recipient, Trusted, write_bookkeeping_slot_trusted};
use mt_core::layout::{failure_description as fd, transaction_failure as tf, well_known_classes};
use mt_core::no_alloc::NoAllocZone;
use mt_core::{AllocationClass, FaultOperation, InjectionPoint, Oop, Tag};
use mt_facilities::failure::{
    self, Encoded, Limits, MinimalFailure, Placement, Reason, Rebuild, Rebuilt,
};
use mt_heap::{AllocRequest, Heap};
use mt_interp::{Export, Interpreter, NonResumable, ReservationSite, VmError};
use mt_process::Process;

/// `Oop::small_integer` for a packed minimal record (24 bits, always a SmallInteger).
fn small(v: i64) -> Oop {
    Oop::small_integer(v).expect("a packed minimal record fits a SmallInteger")
}

/// The interned Symbol `name` if the image has it, else `nil`: allocation-free, for the fill
/// under exhaustion. The corpus names every Symbol it asks for as a literal of
/// `TransactionFailure` (`TransactionFailure class >> reasons`, `origins`), so it is interned.
fn find(interp: &Interpreter, heap: &Heap, name: &str) -> Oop {
    mt_interp::runtime::find_symbol(heap, interp, name).unwrap_or_else(|| interp.nil())
}

/// The interned Symbol `name`, interned when absent (outside any attempt's chunks, C.6); `nil`
/// when that allocation fails. A GC point only when the image lacks the Symbol.
fn symbol(interp: &mut Interpreter, heap: &mut Heap, process: &mut Process, name: &str) -> Oop {
    if let Some(existing) = mt_interp::runtime::find_symbol(heap, interp, name) {
        return existing;
    }
    interp
        .intern(heap, process, name.as_bytes())
        .unwrap_or_else(|_| interp.nil())
}

/// Whether `failure` has a `TransactionFailure`'s slots (`mt_core::layout::transaction_failure`).
fn is_failure_record(heap: &Heap, failure: Oop) -> bool {
    failure.is_reference()
        && heap.format(failure).holds_oops()
        && heap.len(failure) >= tf::SLOT_COUNT
}

/// `TxHooks::reserve_failure` (ADR-019 B.4 step 1, L.7; ADR-020 F.5, A.6): the reporting
/// reservation of the entry `site` names — `held` when it was allocated with the tag
/// `runtime_tag` answers now, else a `TransactionFailure` allocated with that tag outside any
/// attempt after the fault hook (`AttemptEntry` for an outer entry, `NestedEntry` for a layer's).
/// `Ok(None)` when the hook fires or the tag or the heap refuses: the entry then signals
/// `ResourceExhausted` before any effect, and the caller keeps what it held. The answer is the
/// caller's to keep (`Process.reserved_failure` for `atomicRun`'s entry).
pub fn reserve_failure(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    site: ReservationSite,
    held: Oop,
) -> Result<Option<Oop>, VmError> {
    let Ok(tag) = interp.runtime_tag(process) else {
        return Ok(None);
    };
    if held.is_reference() && heap.tag(held) == tag {
        return Ok(Some(held));
    }
    let operation = match site {
        ReservationSite::Entry => FaultOperation::AttemptEntry,
        ReservationSite::NestedEntry => FaultOperation::NestedEntry,
    };
    if interp
        .ledger
        .check(
            InjectionPoint::BeforeCompoundAcceptance,
            AllocationClass::Reporting,
            operation,
        )
        .is_err()
    {
        return Ok(None);
    }
    let Some(class) = interp.well_known_class(well_known_classes::TRANSACTION_FAILURE) else {
        return Ok(None);
    };
    let Some(record) = heap.classes().get(class) else {
        return Ok(None);
    };
    let request = AllocRequest {
        class,
        format: record.format,
        branch: record.branch,
        tag,
        len: record.instance_size as usize,
        alloc_class: AllocationClass::Reporting,
        runtime: true,
        outside_attempt: true,
    };
    match interp.alloc(heap, process, request) {
        Ok(failure) => Ok(Some(failure)),
        Err(VmError::Allocation(_) | VmError::AllocFault(_)) => Ok(None),
        Err(e) => Err(e),
    }
}

/// Arms the reservation for the export under way (L.7): the tag Symbol, which is also its
/// `messageText`, and the origin Symbol, every other field `nil` — what a delivery under
/// exhaustion carries, written without allocating while the crossing exception still exists. A
/// process without a reservation (a test driving the hooks by hand) has nothing to arm.
///
/// ADR-019 C.11: runs before the rollback, the attempt attached, into the reservation, which was
/// allocated outside any attempt (B.4 step 1) — runtime bookkeeping of the process's reporting
/// reservation, which the rollback must leave as armed, so the stores are
/// `write_bookkeeping_slot_trusted`, exempt from the debug check of the trusted stores.
fn arm(heap: &mut Heap, process: &Process, nil: Oop, tag: Oop, origin: Oop) {
    let failure = process.reserved_failure;
    if !is_failure_record(heap, failure) {
        return;
    }
    for (slot, value) in [
        (tf::MESSAGE_TEXT, tag),
        (tf::SIGNAL_CONTEXT, nil),
        (tf::CAUSE, nil),
        (tf::DESCRIPTION, nil),
        (tf::TAG, tag),
        (tf::REASON, nil),
        (tf::MINIMAL, nil),
        (tf::ORIGIN, origin),
    ] {
        // C.11 bookkeeping: the reserved failure, outside the attempt's chunks (L.7).
        let _ = write_bookkeeping_slot_trusted(heap, failure, slot, value, Trusted::primitive());
    }
}

/// `TxHooks::export` (ADR-019 L.3, L.6–L.7; §18.2 step 4): before the rollback, arms the
/// reservation and runs the trusted encoder for the abort boundary of the running attempt, with
/// the process's own domain as the receiving one. The exception is rooted across the
/// allocations; the boundary frame's transfer holds it too.
///
/// The aborted scope the encoder copies completed values out of, and refuses references into,
/// is the innermost open label (ADR-020 G.4, F.5): the layer's at a nested boundary, the
/// attempt's at the outer one, where no layer is open any more. Naming the attempt's id at a
/// nested boundary let a value the layer allocated cross uncopied into a reconstruction that the
/// layer's discard left dangling (found by WS-T3.1; the recipient is the first of F.5's
/// corrections, made by the integrator ahead of WS-X2.1).
pub fn export(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    exception: Oop,
) -> Result<Export, VmError> {
    let Some((attempt, code_epoch)) = process
        .attempt
        .as_ref()
        .map(|a| (a.innermost_label(), a.code_epoch))
    else {
        return Err(VmError::Layout(
            "an abort boundary's export outside its attempt (ADR-019 L.3)",
        ));
    };
    // B.10 (L.3's validity; WS-T1.3): an attempt that began under code a change has replaced
    // exports nothing it computed with the old code — it retries under the new code instead,
    // and the failure, if it recurs, is exported from the next attempt.
    if code_epoch != interp.code_epoch() {
        return Ok(Export::Retry);
    }
    let receiving = Principal::of(&process.authority).domain();
    let mark = interp.pinned().len();
    interp.pinned().push(exception);
    let result = (|| -> Result<Export, VmError> {
        // L.6: a class test, no application method — `isResumable` included.
        let origin = if interp.is_error(heap, exception) {
            "error"
        } else {
            "nonError"
        };
        let origin = symbol(interp, heap, process, origin);
        let exception = interp.pinned_roots()[mark];
        let tag = failure::tag_of(interp, heap, exception)?;
        arm(heap, process, interp.nil(), tag, origin);
        let recipient = Recipient::AbortBoundary { attempt, receiving };
        Ok(
            match failure::encode(
                interp,
                heap,
                process,
                exception,
                recipient,
                &Limits::default(),
            )? {
                Encoded::Description(description) => Export::Description(description),
                Encoded::Minimal(minimal) => Export::Minimal(minimal),
                Encoded::Retry => Export::Retry,
            },
        )
    })();
    interp.pinned().truncate(mark);
    result
}

/// The fault hook of the reconstruction (ADR-019 L.4; A.3's `FailureReconstruct`).
fn reconstruction_check(interp: &Interpreter) -> bool {
    interp
        .ledger
        .check(
            InjectionPoint::DuringFailureEncoding,
            AllocationClass::Reporting,
            FaultOperation::FailureReconstruct,
        )
        .is_ok()
}

/// `TxHooks::reconstruct` (ADR-019 L.4–L.7; §18.2 steps 7–8, §19.9; ADR-020 F.5, A.6): after the
/// rollback, the fresh exception the boundary signals at the `atomic:` send — the typed
/// reconstruction, a `TransactionFailure` for any other description, or under exhaustion
/// `reserved`, the reservation the boundary passes (`Oop::NULL` for none), which is then spent:
/// the answer is that very object, and the boundary forgets its slot. An oop the export holds and
/// the reservation are rooted here across the allocations.
pub fn reconstruct(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    export: Export,
    reserved: Oop,
) -> Result<Oop, VmError> {
    let mark = interp.pinned().len();
    // The reservation at `mark`, the description (when there is one) at `mark + 1`.
    interp.pinned().push(reserved);
    let result = (|| -> Result<Oop, VmError> {
        let description = match export {
            Export::Minimal(minimal) => {
                return deliver_reserved(interp, heap, mark, minimal);
            }
            Export::Retry => {
                return Err(VmError::Layout(
                    "a retried attempt delivers no failure (ADR-019 L.3, B.6)",
                ));
            }
            Export::Description(description) => description,
        };
        let exhausted = failure::minimal_failure(Reason::ReconstructionExhaustion, process.pid);
        if !reconstruction_check(interp) {
            return deliver_reserved(interp, heap, mark, exhausted);
        }
        interp.pinned().push(description);
        let rebuild = Rebuild {
            placement: Placement::OutsideAttempt,
            alloc_class: AllocationClass::Reporting,
            kind: NonResumable::Boundary,
        };
        let reason = match failure::reconstruct_in(interp, heap, process, description, rebuild)? {
            Rebuilt::Typed(exception) => return Ok(exception),
            Rebuilt::Exhausted => return deliver_reserved(interp, heap, mark, exhausted),
            Rebuilt::Descriptive => "descriptive",
            Rebuilt::Unsupported => "unsupported",
        };
        descriptive(interp, heap, process, mark, reason, exhausted)
    })();
    interp.pinned().truncate(mark);
    result
}

/// The descriptive delivery (L.6; §19.8, §19.11.7): a fresh `TransactionFailure` outside any
/// attempt with the runtime tag, after the fault hook, carrying the description pinned at
/// `mark + 1`, its tag (also the `messageText`), `reason`, and the origin the export armed the
/// reservation pinned at `mark` with — of the boundary kind by its class, so no record is needed.
/// The reservation under exhaustion.
fn descriptive(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    mark: usize,
    reason: &str,
    exhausted: MinimalFailure,
) -> Result<Oop, VmError> {
    let reason = symbol(interp, heap, process, reason);
    interp.pinned().push(reason);
    if !reconstruction_check(interp) {
        return deliver_reserved(interp, heap, mark, exhausted);
    }
    let Some(class) = interp.well_known_class(well_known_classes::TRANSACTION_FAILURE) else {
        return Err(VmError::MissingClass("TransactionFailure"));
    };
    let Some(record) = heap.classes().get(class) else {
        return Err(VmError::MissingClass("TransactionFailure"));
    };
    let request = AllocRequest {
        class,
        format: record.format,
        branch: record.branch,
        tag: Tag::RUNTIME,
        len: record.instance_size as usize,
        alloc_class: AllocationClass::Reporting,
        runtime: false,
        outside_attempt: false,
    };
    let allocated = Placement::OutsideAttempt
        .request(interp, process, request)
        .and_then(|request| interp.alloc(heap, process, request));
    let fresh = match allocated {
        Ok(fresh) => fresh,
        Err(VmError::Allocation(_) | VmError::AllocFault(_)) => {
            return deliver_reserved(interp, heap, mark, exhausted);
        }
        Err(e) => return Err(e),
    };
    if !is_failure_record(heap, fresh) {
        return Err(VmError::Layout(
            "a TransactionFailure's slots (ADR-019 A.2)",
        ));
    }
    // Nothing allocates below: the pinned oops are current. C.11: this runs after the rollback,
    // outside any attempt — reads of the frozen description and of the reservation, stores into
    // the fresh `TransactionFailure` just allocated.
    let armed = interp.pinned_roots()[mark];
    let description = interp.pinned_roots()[mark + 1];
    let reason = interp.pinned_roots()[mark + 2];
    let tag = if heap.len(description) > fd::TAG {
        heap.slot(description, fd::TAG)
    } else {
        interp.nil()
    };
    let origin = if is_failure_record(heap, armed) && heap.slot(armed, tf::ORIGIN) != interp.nil() {
        heap.slot(armed, tf::ORIGIN)
    } else {
        find(interp, heap, "error")
    };
    for (slot, value) in [
        (tf::MESSAGE_TEXT, tag),
        (tf::DESCRIPTION, description),
        (tf::TAG, tag),
        (tf::REASON, reason),
        (tf::ORIGIN, origin),
    ] {
        heap.set_slot(fresh, slot, value);
    }
    Ok(fresh)
}

/// The delivery under exhaustion (L.7; §27.6.4, §27.6.5, §19.11.11): the reservation pinned at
/// `mark` — the one the boundary passed, armed at the export — finished without allocating —
/// inside a `NoAllocZone`, whose guard panics on an allocation in debug builds — with the reason
/// of `minimal` and the packed record, its description `nil`; answered, it is spent (ADR-020 F.5:
/// its boundary forgets it).
fn deliver_reserved(
    interp: &mut Interpreter,
    heap: &mut Heap,
    mark: usize,
    minimal: MinimalFailure,
) -> Result<Oop, VmError> {
    let _zone = NoAllocZone::enter();
    let failure = interp.pinned_roots()[mark];
    if !is_failure_record(heap, failure) {
        return Err(VmError::Layout(
            "an exhausted export without a reserved TransactionFailure (ADR-019 L.7)",
        ));
    }
    let reason = minimal.reason().map_or_else(
        || interp.nil(),
        |reason| find(interp, heap, reason.symbol()),
    );
    // C.11 bookkeeping: the reservation (L.7), finished after the rollback, outside any attempt,
    // with direct stores inside the `NoAllocZone`.
    heap.set_slot(failure, tf::DESCRIPTION, interp.nil());
    heap.set_slot(failure, tf::REASON, reason);
    heap.set_slot(failure, tf::MINIMAL, small(minimal.pack()));
    Ok(failure)
}
