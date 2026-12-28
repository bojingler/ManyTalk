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
//! spends, which its boundary forgets when the answer is that very object.
//!
//! **Slice WS-X2.1** (ADR-020 F.2, F.5, F.6, G.4) gave the bodies their M6 form, described below:
//! a layer's reservation in the enclosing label's chunks, the export placed where the boundary's
//! reconstruction lands, the member's recipient, and arming at delivery.
//!
//! # The export (L.3; ADR-020 F.2, F.5)
//!
//! Before the rollback, with the crossing exception rooted, the export computes the
//! [`mt_interp::Arming`] a delivery under exhaustion carries — the tag Symbol (the schema's tag
//! name, else the class name; `failure::tag_of`), which is also its `messageText`, and the
//! `origin`, `#error` when the exception is an `Error` and `#nonError` otherwise, decided by
//! `Interpreter::is_error`'s class test, since extraction runs no application method,
//! `isResumable` included (L.6) — and answers it in its `Export`, **writing nothing into any
//! reservation**. Then the trusted encoder runs with `Recipient::AbortBoundary { attempt,
//! receiving }` for the innermost open label — the attempt's at the outer boundary, a layer's at a
//! nested one, a member's at its boundary —, `receiving` the process's own domain (its actor's in a
//! turn; `Principal::domain`), for a member the invoker's: no reference into the aborted label's
//! chunks survives, a value it allocated is copied out, after the fault hook
//! `(DuringFailureEncoding, Reporting, FailureEncode)` (the module documentation of
//! `mt_facilities::failure`). The child failures that a structured failure retains are among the
//! description's causes (`Limits::children`; §19.11.9): descriptions of the aborted label, so they
//! are made again under the same rules. Its allocations lie outside the attempt at the outer boundary and,
//! at a closed child's, in the worker's current allocation frame — the enclosing label's chunks
//! for a layer, whose own label its boundary detached first, the member's report label for a
//! member (`Placement::CurrentLabel`). The encoder's minimal record is `Export::Minimal`; a read
//! that could not be made consistent is `Export::Retry`, which the boundary turns into a retry
//! (§19.2; WS-T1.2's transition), and one that could not join the read set `Export::Exhausted`,
//! F.6's path.
//!
//! # The reconstruction (L.4–L.6; ADR-020 G.4)
//!
//! After the rollback — or a layer's discard — and the boundary frame's pop, after the fault hook
//! `(DuringFailureEncoding, Reporting, FailureReconstruct)`, with the tag `runtime_tag` answers,
//! in the worker's current allocation frame: outside any attempt at the outer boundary, the
//! enclosing label's chunks at a layer's (§19.9: "after a child abort, they belong to the parent
//! transaction"). A `#typed` description becomes a fresh instance of the schema's class
//! (`failure::reconstruct_in`: by position, the omission defaults installed, no constructor, no
//! `initialize`; F-34.3-057), recorded `NonResumable::Boundary`, so resuming it signals
//! `TransactionBoundaryError` (L.5, §18.3); any other description becomes a fresh
//! `TransactionFailure` (L.6, §19.8) carrying it, its tag (also its `messageText`), the export's
//! origin and the reason `#descriptive` — `#unsupported` when the description is typed but its
//! schema names no class a reconstruction could establish —, of the boundary kind by its class.
//! The boundary signals the result at the `atomic:` or `atomicNested:` send.
//!
//! # Exhaustion (L.7; §27.6.4, §27.6.10 row 3; X-27.6.10-03, F-34.3-184; ADR-020 F.5)
//!
//! When the encoding cannot allocate or its fault hook fires (`Export::Minimal`), or the
//! reconstruction cannot (its hook, the instance or its non-resumable record, the
//! `TransactionFailure`), the rollback has completed regardless — it allocates nothing (B.7) —
//! and the receiving domain gets the reserved instance the boundary passes, **armed now** inside a
//! `NoAllocZone`: the export's tag, message text and origin with the reason
//! (`#encodingExhaustion`, `#reconstructionExhaustion`) and the packed minimal record, no
//! description, so no rejected reference is kept — at the outer boundary its
//! `Process.reserved_failure`, at a layer's the layer's own reservation. The reservation is spent;
//! the next entry takes a new one. Causal depth is the encoder's: the schema's `causalLimit`, by
//! default `Limits::causal_depth` (16), the chain cut by identity.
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
//! consistent — a failed extension — answers `Export::Retry`, and
//! the boundary retries the attempt for the conflict the answer carries
//! (`Interpreter::retry_attempt_for`; `RetryWait::None`; ADR-020 E.1–E.3): nothing of
//! it is delivered, neither a description nor the minimal record (§19.2), and the next attempt's
//! export delivers. Nothing of the retried export stays in the reservation, which is armed only at
//! its delivery (ADR-020 F.5; WS-X1.2 had armed it at the export, so a retried export left the
//! retried attempt's tag and origin in it). A reference read out of a shared location, possibly
//! out of the redo buffer, is validated against the discarded chunks like every other
//! (§19.4–19.5). A closed child's export reads in its own view the same way, its
//! `Process.attempt` being the child's, and a member's boundary verdicts join its witness log,
//! which its establishment validates before its description is used (ADR-020 D.3, F.2).
//!
//! # The trusted accessors (ADR-019 C.11; WS-T1.4)
//!
//! The export stores nothing into an older object: the encoder fills only what it allocated, as
//! bookkeeping outside the attempt at the outer boundary, and at a closed child's into objects of
//! the label the worker allocates for, which the debug check of the trusted stores confirms. The
//! reconstruction runs after the rollback, outside any attempt, or after a layer's discard, in the
//! enclosing label: its stores fill the fresh `TransactionFailure` or the reservation it delivers,
//! and its reads are of the frozen description.

use mt_authority::tm::Conflict;
use mt_authority::{Principal, Recipient};
use mt_core::layout::{failure_description as fd, transaction_failure as tf, well_known_classes};
use mt_core::no_alloc::NoAllocZone;
use mt_core::{AllocationClass, FaultOperation, InjectionPoint, Oop, Tag};
use mt_facilities::failure::{
    self, Encoded, Limits, MinimalFailure, Placement, Reason, Rebuild, Rebuilt,
};
use mt_heap::{AllocRequest, Heap};
use mt_interp::{Arming, Export, Interpreter, NonResumable, ReservationSite, VmError};
use mt_ledger::flags;
use mt_process::{Failed, Process};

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
/// `runtime_tag` answers now, else a `TransactionFailure` allocated with that tag after the fault
/// hook (`AttemptEntry` for an outer entry, `NestedEntry` for a layer's): outside any attempt for
/// an outer entry, in the enclosing label's chunks — the worker's current allocation frame — for
/// a layer's (slice WS-X2.1). A held spare a layer's entry reuses lies in those chunks already: the
/// enclosing layer keeps it. `Ok(None)` when the hook fires or the tag or the heap refuses: the
/// entry then signals `ResourceExhausted` before any effect, and the caller keeps what it held.
/// The answer is the caller's to keep (`Process.reserved_failure` for `atomicRun`'s entry, the
/// layer's `Layer.reserved`); nothing is armed (F.5: a reservation is armed only when it is
/// delivered).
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
    // ADR-020 F.5 (slice WS-X2.1): the outer boundary's reservation outside any attempt (ADR-019
    // B.4 step 1), a layer's in the worker's current allocation frame — the enclosing label's
    // chunks, the domain its reconstruction lands in (§19.9), since the layer's own label is not
    // open yet.
    let request = AllocRequest {
        class,
        format: record.format,
        branch: record.branch,
        tag,
        len: record.instance_size as usize,
        alloc_class: AllocationClass::Reporting,
        runtime: true,
        outside_attempt: site == ReservationSite::Entry,
    };
    match interp.alloc(heap, process, request) {
        Ok(failure) => Ok(Some(failure)),
        Err(VmError::Allocation(_) | VmError::AllocFault(_)) => Ok(None),
        Err(e) => Err(e),
    }
}

/// `TxHooks::export` (ADR-019 L.3, L.6–L.7; §18.2 step 4; ADR-020 F.2, F.5, G.4): before the
/// rollback, the trusted encoder for the abort boundary of the running attempt — of its
/// innermost open label —, and the [`Arming`] a delivery of the reservation will write: the tag
/// Symbol (the schema's tag name, else the class name; `failure::tag_of`), which is also its
/// `messageText`, and the origin Symbol, `#error` when the exception is an `Error` and
/// `#nonError` otherwise, by `Interpreter::is_error`'s class test, since extraction runs no
/// application method, `isResumable` included (L.6). **Nothing is written into a reservation**:
/// it is armed only when it is delivered (F.5), so an export that retries leaves it unarmed. The
/// exception, the tag and the origin are rooted across the allocations; the boundary frame's
/// transfer holds the exception too. So with what the scope offered, whose description the failure's
/// has as its lapsed offer (§19.12.11; ADR-041 H).
///
/// - **The recipient** is `Recipient::AbortBoundary { attempt: the innermost open label,
///   receiving }`: the layer's label at a nested boundary — a reference into the layer's chunks,
///   or a deeper layer merged into it, is refused, a value it allocated copied out (ADR-020 G.4;
///   the integrator's correction after WS-T3.1) —, the member's at a member's boundary, the
///   attempt's at the outer one, where no layer is open any more. `receiving` is the process's own
///   domain (its actor's in a turn), and for a family member the invoker's, the domain its
///   aggregate entry is delivered in (F.2; `Interpreter::member_receiving_domain`).
/// - **The placement** (F.2, F.5; slice WS-X2.1): outside the attempt at the outer boundary
///   (ADR-019 L.3), and at a closed child's in the worker's current allocation frame — the
///   enclosing label's chunks, which a layer's boundary made current by detaching the layer's
///   own label, or the member's report label, which a member's boundary opened for the encoding
///   (`failure::Placement::CurrentLabel`).
/// - **The witness** (ADR-020 D.3, F.2): the export's shared reads join the record's read set
///   (WS-X1.2) and its boundary verdicts the record's witness log, which a member's establishment
///   validates before its description is used.
pub fn export(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    failed: Failed,
) -> Result<Export, VmError> {
    let Some((attempt, code_epoch, member, layered)) = process.attempt.as_ref().map(|a| {
        (
            a.innermost_label(),
            a.code_epoch,
            a.member.is_some(),
            !a.layers.is_empty(),
        )
    }) else {
        return Err(VmError::Layout(
            "an abort boundary's export outside its attempt (ADR-019 L.3)",
        ));
    };
    // B.10 (L.3's validity; WS-T1.3): an attempt that began under code a change has replaced
    // exports nothing it computed with the old code — it retries under the new code instead,
    // and the failure, if it recurs, is exported from the next attempt.
    if code_epoch != interp.code_epoch() {
        return Ok(Export::Retry(Conflict::CodeChanged));
    }
    let own = Principal::of(&process.authority).domain();
    let receiving = if member {
        interp.member_receiving_domain(heap, process).unwrap_or(own)
    } else {
        own
    };
    let placement = if member || layered {
        Placement::CurrentLabel
    } else {
        Placement::OutsideAttempt
    };
    let mark = interp.pinned().len();
    // The exception at `mark`, what the scope offered at `mark + 1`, the origin at `mark + 2`, the
    // tag at `mark + 3`.
    interp.pinned().extend([failed.exception, failed.offer]);
    let result = (|| -> Result<Export, VmError> {
        let crossed = match first_crossing(interp, heap, process, mark) {
            Ok(crossed) => crossed,
            Err(conflict) => return Ok(Export::Retry(conflict)),
        };
        if !crossed {
            // L.6: a class test, no application method — `isResumable` included. The exception read anew:
            // interning a Symbol for the first crossing may have moved it.
            let exception = interp.pinned_roots()[mark];
            let origin = if interp.is_error(heap, exception) {
                "error"
            } else {
                "nonError"
            };
            let origin = symbol(interp, heap, process, origin);
            interp.pinned().push(origin);
            let exception = interp.pinned_roots()[mark];
            let tag = failure::tag_of(interp, heap, exception)?;
            interp.pinned().push(tag);
        }
        let recipient = Recipient::AbortBoundary { attempt, receiving };
        let encoded = failure::encode_placed(
            interp,
            heap,
            process,
            Failed {
                exception: interp.pinned_roots()[mark],
                offer: interp.pinned_roots()[mark + 1],
            },
            recipient,
            &Limits {
                children: true,
                ..Limits::default()
            },
            placement,
        )?;
        // Read afresh: the encoder's allocations may have moved them.
        let arming = Arming {
            origin: interp.pinned_roots()[mark + 2],
            tag: interp.pinned_roots()[mark + 3],
        };
        Ok(match encoded {
            Encoded::Description(description) => Export::Description {
                description,
                arming,
            },
            Encoded::Minimal(minimal) => Export::Minimal { minimal, arming },
            Encoded::Retry(conflict) => Export::Retry(conflict),
            Encoded::Exhausted => Export::Exhausted,
        })
    })();
    interp.pinned().truncate(mark);
    result
}

/// The origin and the tag of a `TransactionFailure`, exactly that class, which it has from the
/// exception that crossed the first boundary: a delivery under exhaustion says them at a later one as
/// well (L.6). Pins both above what is pinned; the exception is pinned at `mark`. They go into a failure
/// that outlives the attempt, so each is the interned Symbol, whoever made the one in the exception
/// (§19.11.5). `false`, with nothing pinned, for any other exception, where a program has put something
/// else there, where the process may not read the exception now, and where memory is too short to intern
/// one: the exception's own class says them then, as it does in the description (`failure::encode_one`).
/// The conflict where the attempt has to begin again.
fn first_crossing(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    mark: usize,
) -> Result<bool, Conflict> {
    let exception = interp.pinned_roots()[mark];
    // Whoever has borrowed the exception exclusively can have written something else there.
    if !interp.is_instance_of_well_known(heap, exception, well_known_classes::TRANSACTION_FAILURE)
        || !is_failure_record(heap, exception)
        || !failure::may_read(interp, heap, process, exception)?
    {
        return Ok(false);
    }
    // Both are read by this one verdict, before an allocation: interning a Symbol can be one.
    let above = interp.pinned().len();
    let found = [tf::ORIGIN, tf::TAG].map(|slot| heap.slot(exception, slot));
    interp.pinned().extend(found);
    for at in [above, above + 1] {
        let value = interp.pinned_roots()[at];
        let Ok(Some(symbol)) = interp.interned_symbol(heap, process, value) else {
            interp.pinned().truncate(above);
            return Ok(false);
        };
        interp.pinned()[at] = symbol;
    }
    Ok(true)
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

/// `TxHooks::reconstruct` (ADR-019 L.4–L.7; §18.2 steps 7–8, §19.9; ADR-020 F.5, A.6, G.4):
/// after the rollback, the fresh exception the boundary signals at the `atomic:` or
/// `atomicNested:` send — the typed reconstruction, a `TransactionFailure` for any other
/// description, or under exhaustion `reserved`, the reservation the boundary passes (`Oop::NULL`
/// for none), armed now with the export's [`Arming`] and then spent: the answer is that very
/// object, and the boundary forgets its slot. Its allocations go to the worker's current
/// allocation frame: outside any attempt after the outer rollback (ADR-019 L.4), the enclosing
/// label's chunks after a layer's discard, where the reconstruction belongs (G.4, §19.9; slice
/// WS-X2.1). The oops the export holds and the reservation are rooted here across the
/// allocations.
pub fn reconstruct(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    export: Export,
    reserved: Oop,
) -> Result<Oop, VmError> {
    let (arming, description, minimal) = match export {
        Export::Minimal { minimal, arming } => (arming, None, Some(minimal)),
        Export::Description {
            description,
            arming,
        } => (arming, Some(description), None),
        Export::Retry(_) | Export::Exhausted => {
            return Err(VmError::Layout(
                "a retried or exhausted attempt delivers no failure (ADR-019 L.3, B.6; ADR-020 F.6)",
            ));
        }
    };
    // G.4: in the enclosing attempt after a layer's discard, outside any attempt after the outer
    // rollback.
    let placement = if process.attempt.is_some() {
        Placement::CurrentLabel
    } else {
        Placement::OutsideAttempt
    };
    let mark = interp.pinned().len();
    // The reservation at `mark`, the arming's tag at `mark + 1` and origin at `mark + 2`, the
    // description (when there is one) at `mark + 3`.
    interp.pinned().push(reserved);
    interp.pinned().push(arming.tag);
    interp.pinned().push(arming.origin);
    let result = (|| -> Result<Oop, VmError> {
        if let Some(minimal) = minimal {
            return deliver_reserved(interp, heap, mark, minimal);
        }
        let Some(description) = description else {
            return Err(VmError::Layout("an export without its description"));
        };
        let mut exhausted = failure::minimal_failure(Reason::ReconstructionExhaustion, process.pid);
        // §27.6.4: a delivery without the description says that its offer is missing.
        if heap.slot(description, fd::LAPSED_OFFER) != interp.nil() {
            exhausted = exhausted.with_flag(flags::OFFER_OMITTED);
        }
        if !reconstruction_check(interp) {
            return deliver_reserved(interp, heap, mark, exhausted);
        }
        interp.pinned().push(description);
        let rebuild = Rebuild {
            placement,
            alloc_class: AllocationClass::Reporting,
            kind: NonResumable::Boundary,
        };
        let reason = match failure::reconstruct_in(interp, heap, process, description, rebuild)? {
            Rebuilt::Typed(exception) => return Ok(exception),
            Rebuilt::Exhausted => return deliver_reserved(interp, heap, mark, exhausted),
            Rebuilt::Descriptive => "descriptive",
            Rebuilt::Unsupported => "unsupported",
        };
        descriptive(interp, heap, process, mark, reason, exhausted, placement)
    })();
    interp.pinned().truncate(mark);
    result
}

/// The descriptive delivery (L.6; §19.8, §19.11.7): a fresh `TransactionFailure` with the runtime
/// tag, placed by `placement` (outside any attempt at the outer boundary, in the enclosing label
/// at a layer's), after the fault hook, carrying the description pinned at `mark + 3`, `reason`, and
/// the tag (also the `messageText`) and the origin the export answered, pinned at `mark + 1` and
/// `mark + 2` (ADR-020 F.5: `descriptive` takes them from the `Export`, never from the reservation) —
/// of the boundary kind by its class, so no record is needed. The reservation pinned at `mark`
/// under exhaustion.
fn descriptive(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    mark: usize,
    reason: &str,
    exhausted: MinimalFailure,
    placement: Placement,
) -> Result<Oop, VmError> {
    let reason = symbol(interp, heap, process, reason);
    interp.pinned().push(reason);
    if !reconstruction_check(interp) {
        return deliver_reserved(interp, heap, mark, exhausted);
    }
    let Some(fresh) = fresh_failure(interp, heap, process, placement)? else {
        return deliver_reserved(interp, heap, mark, exhausted);
    };
    // Nothing allocates below: the pinned oops are current. C.11: this runs after the rollback
    // or the layer's discard — reads of the frozen description, stores into the fresh
    // `TransactionFailure` just allocated in the worker's current allocation frame.
    let origin = interp.pinned_roots()[mark + 2];
    let description = interp.pinned_roots()[mark + 3];
    let reason = interp.pinned_roots()[mark + 4];
    let tag = interp.pinned_roots()[mark + 1];
    let origin = if origin.is_reference() && origin != interp.nil() {
        origin
    } else {
        find(interp, heap, "error")
    };
    let lapsed = heap.slot(description, fd::LAPSED_OFFER);
    for (slot, value) in [
        (tf::MESSAGE_TEXT, tag),
        (tf::LAPSED_OFFER, lapsed),
        (tf::DESCRIPTION, description),
        (tf::TAG, tag),
        (tf::REASON, reason),
        (tf::ORIGIN, origin),
    ] {
        heap.set_slot(fresh, slot, value);
    }
    Ok(fresh)
}

/// `TxHooks::value_lost` (§18.2; ADR-019's amendment on the default action after a crossing): the default
/// action of `crossed`, a reconstruction that nobody took, has returned. A fresh `TransactionFailure` in the
/// process's current allocation frame, with that exception as its cause, its tag and origin, and the reason
/// `#defaultActionReturned`; it has no description, since the cause is there. Under a shortage
/// `reserved`, armed as [`reconstruct`] arms it, with the cause; the caller forgets it then. `reserved` is
/// `Oop::NULL` where `crossed` is itself the reservation, delivered in an earlier shortage. Its default
/// action does not return (§18.2) but in a program that has changed the method (§28.3). Nobody has taken it,
/// so it is free for a second delivery (§27.6.5), as it was armed for the first.
pub fn value_lost(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    crossed: Oop,
    reserved: Oop,
) -> Result<Oop, VmError> {
    let mark = interp.pinned().len();
    // As `deliver_reserved` has them: the reservation, the tag, the origin; then the cause.
    let tag = failure::tag_of(interp, heap, crossed)?;
    interp.pinned().extend([reserved, tag, crossed, crossed]);
    let origin = if interp.is_error(heap, crossed) {
        "error"
    } else {
        "nonError"
    };
    let origin = symbol(interp, heap, process, origin);
    interp.pinned()[mark + 2] = origin;
    let result = (|| -> Result<Oop, VmError> {
        let reason = symbol(interp, heap, process, "defaultActionReturned");
        interp.pinned().push(reason);
        let allocated = if reconstruction_check(interp) {
            fresh_failure(interp, heap, process, Placement::OutsideAttempt)?
        } else {
            None
        };
        let Some(fresh) = allocated else {
            let [reserved, crossed] = [0, 3].map(|i| interp.pinned_roots()[mark + i]);
            let class = well_known_classes::TRANSACTION_FAILURE;
            if reserved.is_null() && interp.is_instance_of_well_known(heap, crossed, class) {
                return Ok(crossed);
            }
            let minimal = failure::minimal_failure(Reason::ReconstructionExhaustion, process.pid);
            let failure = deliver_reserved(interp, heap, mark, minimal)?;
            heap.set_slot(failure, tf::CAUSE, interp.pinned_roots()[mark + 3]);
            return Ok(failure);
        };
        let [tag, origin, cause, reason] = [1, 2, 3, 4].map(|i| interp.pinned_roots()[mark + i]);
        for (slot, value) in [
            (tf::MESSAGE_TEXT, tag),
            (tf::CAUSE, cause),
            (tf::TAG, tag),
            (tf::REASON, reason),
            (tf::ORIGIN, origin),
        ] {
            heap.set_slot(fresh, slot, value);
        }
        Ok(fresh)
    })();
    interp.pinned().truncate(mark);
    result
}

/// A `TransactionFailure` with the runtime tag, placed by `placement`, its slots `nil`; `None` when the
/// heap refuses it.
fn fresh_failure(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    placement: Placement,
) -> Result<Option<Oop>, VmError> {
    let missing = || VmError::MissingClass("TransactionFailure");
    let class = interp
        .well_known_class(well_known_classes::TRANSACTION_FAILURE)
        .ok_or_else(missing)?;
    let record = heap.classes().get(class).ok_or_else(missing)?;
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
    let allocated = placement
        .request(interp, process, request)
        .and_then(|request| interp.alloc(heap, process, request));
    match allocated {
        Ok(fresh) if is_failure_record(heap, fresh) => Ok(Some(fresh)),
        Ok(_) => Err(VmError::Layout(
            "a TransactionFailure's slots (ADR-019 A.2)",
        )),
        Err(VmError::Allocation(_) | VmError::AllocFault(_)) => Ok(None),
        Err(e) => Err(e),
    }
}

/// The delivery under exhaustion (L.7; §27.6.4, §27.6.5, §19.11.11; ADR-020 F.5): the
/// reservation pinned at `mark` — the one the boundary passed — **armed now**, without
/// allocating — inside a `NoAllocZone`, whose guard panics on an allocation in debug builds —:
/// `TAG`, `MESSAGE_TEXT`, `ORIGIN`, `REASON` and `MINIMAL` written together — the export's tag
/// and origin pinned at `mark + 1` and `mark + 2`, the reason of `minimal` and the packed record
/// —, its description, signal context and cause `nil`, so no rejected reference is kept, and
/// `LAPSED_OFFER` `true` when the record says that an offer was omitted (§27.6.4);
/// answered, it is spent (its boundary forgets it). Arming at delivery is the fix of WS-X1.2's
/// armed reservation: an export that retried left nothing in it.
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
    let nil = interp.nil();
    let tag = interp.pinned_roots()[mark + 1];
    let origin = match interp.pinned_roots()[mark + 2] {
        origin if origin.is_reference() && origin != nil => origin,
        _ => find(interp, heap, "error"),
    };
    let reason = minimal
        .reason()
        .map_or(nil, |reason| find(interp, heap, reason.symbol()));
    let lapsed = if minimal.flags & flags::OFFER_OMITTED != 0 {
        interp.true_object()
    } else {
        nil
    };
    // C.11 bookkeeping: the reservation (L.7), finished after the rollback — outside any attempt
    // — or after a layer's discard — in the enclosing label's chunks, where its entry allocated
    // it (F.5) —, with direct stores inside the `NoAllocZone`.
    for (slot, value) in [
        (tf::MESSAGE_TEXT, tag),
        (tf::SIGNAL_CONTEXT, nil),
        (tf::CAUSE, nil),
        (tf::LAPSED_OFFER, lapsed),
        (tf::DESCRIPTION, nil),
        (tf::TAG, tag),
        (tf::REASON, reason),
        (tf::MINIMAL, small(minimal.pack())),
        (tf::ORIGIN, origin),
    ] {
        heap.set_slot(failure, slot, value);
    }
    Ok(failure)
}
