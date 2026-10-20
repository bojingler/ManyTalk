//! The access barrier (ADR-002): the only path from interpreter code to the physical heap
//! accessors.
//!
//! Every function here is total: wrong formats and out-of-range indices are reported as
//! [`AccessFault::NoSuchSlot`] instead of panicking, so reflection primitives can turn them
//! into `SubscriptOutOfBounds` failures without a pre-check.
//!
//! **Generic over the access mode** since slice M5.0 (ADR-019 A.5, C.1): the slot, byte and word
//! accessors take the mode as their first argument — `mode::Plain` in ordinary execution, an
//! attempt's mode inside a transaction (WS-T1.1) — and, once the dispatch has admitted the
//! access, hand the mode what it must see: the owned write about to happen
//! ([`AccessMode::write_owned`], before the store) and every read and write of a region-0 slot
//! ([`AccessMode::read_shared`], [`AccessMode::write_shared`], the store validated first). With
//! `Plain` the code is what it was: the owned-write hook is empty, and a region-0 slot is one
//! sequentially consistent load or store. Byte and word objects are read plainly in every
//! region, as before, and their writes go through `write_owned` (D.1's units; WS-T2.2 and
//! WS-A9.4 bring shared byte and word units under their orecs). The trusted accessors bypass the
//! mode; ADR-019 C.11's audit (WS-T1.4) decides their call sites.

use mt_core::layout::IMAGE_SHARED_TAG;
use mt_core::{Format, Oop, Tag};
use mt_heap::Heap;

use crate::boundary::{self, Mode, Recipient, Violation};
use crate::context::{Access, AuthorityContext};
use crate::grants::{SlotProbe, Verdict};
use crate::mode::{AccessMode, ModeFault};
use crate::shared_tables::SharedTables;
use crate::tm::Location;

/// A token proving that the caller is a trusted runtime path (a primitive implementation or
/// the interpreter reading its own structures). Application-level accesses never hold one, so
/// a `Tag::RUNTIME` object is unreachable from bytecodes and reflection.
///
/// The accessors that take the token skip the ownership check, so their use follows one rule
/// (ADR-002, the note on primitives in its ADR-017 amendment). A primitive that receives
/// application storage reads and writes it through the barrier: [`read_slot_resolving`],
/// [`write_slot_resolving`], [`read_bytes`], or [`resolve`] for the object's tag and the
/// operation before a bulk access.
/// It does so under the calling process's authority and before its first effect. Application
/// storage is anything but a runtime-protected object or a completed value, whether it is the
/// receiver, an argument, or an object reached through them (§4.4). The trusted accessors serve
/// runtime-protected objects and completed values, storage the primitive has just allocated,
/// and storage it has authorized that way for the same access. Receiving an object is never
/// authority to touch its contents (§4.1).
#[derive(Clone, Copy, Debug)]
pub struct Trusted(());

impl Trusted {
    /// Constructs the token. Only primitive implementations and the interpreter's runtime
    /// paths (method lookup, closure and context handling) may call this; it is never derived
    /// from a Smalltalk-visible argument.
    pub const fn primitive() -> Trusted {
        Trusted(())
    }
}

/// Why an access was refused (§4.11.4 `OwnershipError`, the immutability rule of §1.3 and
/// ADR-004, and the physical slot check).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AccessFault {
    /// Missing authority: a runtime-protected object, another owner's region, an unknown tag.
    Ownership,
    /// A write to a completed value or other read-only storage.
    Immutable,
    /// No such slot: an immediate receiver, a wrong format or an index out of bounds.
    NoSuchSlot,
    /// A store into shared storage (region 0) of a value that may not be shared (§4.9, §7;
    /// ADR-011 E.3): the corpus signals `BoundaryViolation`; nothing was stored.
    Boundary(Violation),
    /// Authority present but suspended by a live ordinary grant (§4.11.3–4.11.4, §4.15.6;
    /// ADR-019 I.1): the access would be admitted were the live ordinary grants that exclude the
    /// context removed — the owner's or a holder's alias into a footprint lent exclusively to
    /// another holder, the owner's alias into another holder's fresh storage, a write under a
    /// read-only grant, an access to a `SharedStorage` a grant suspends. The interpreter signals
    /// `AccessSuspended`, a subclass of `OwnershipError` that every `OwnershipError` handler
    /// receives (F-34.3-215). Declared by slice M5.0; since WS-A9.1 the slow path classifies
    /// every refusal of the grant table by the rule (`AuthorityTables::verdict_at`, the `grants`
    /// module documentation), and `AuthorityTables::shared_access` answers it for every refusal.
    Suspended,
    /// The access is refused inside a transaction's attempt before effect (§16.6; ADR-019 H.1's
    /// staged limitations, R): the interpreter signals `TransactionEffectError` with this text,
    /// which names the slice that lifts the limitation. Only an attempt's mode answers it —
    /// slice WS-T1.1's round-1 refusal of region-0 writes ("region 0 inside transactions arrives
    /// with WS-T2.2", R) — so ordinary execution never meets it.
    TransactionEffect(&'static str),
    /// The attempt the access belongs to must retry (§16.3, §16.5; ADR-019 B.6, B.9): its mode
    /// answered a [`ModeFault::Conflict`] — a read that could not be made consistent (D.3). It is
    /// internal conflict recovery, never an application exception: the interpreter's
    /// `raise_fault` turns it into the attempt's retry (`Interpreter::retry_attempt` with
    /// `RetryWait::None`, slice WS-T1.2), never into a re-execution of the access, which would
    /// re-read the same inconsistent view, and never into a signal. Only an attempt's mode
    /// answers it, and in round 1 no slot access does (region-0 reads inside an attempt are plain
    /// loads until WS-T2.2, ADR-019 R), so ordinary execution never meets it.
    Conflict(crate::tm::Conflict),
}

/// The outcome of a barrier miss.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Denied {
    /// The slow path admitted the tag into the cache; re-execute the access (it will hit).
    Retry,
    /// The access is refused.
    Fault(AccessFault),
}

#[inline]
fn slot_ok(heap: &Heap, oop: Oop, index: usize) -> bool {
    oop.is_reference() && heap.format(oop).holds_oops() && index < heap.len(oop)
}

#[inline]
fn byte_ok(heap: &Heap, oop: Oop, index: usize) -> bool {
    oop.is_reference() && heap.format(oop) == Format::Bytes && index < heap.len(oop)
}

#[inline]
fn word_ok(heap: &Heap, oop: Oop, index: usize) -> bool {
    oop.is_reference() && heap.format(oop) == Format::Words && index < heap.len(oop)
}

/// What the slow path may need of an access besides its tag (ADR-018 B.4 steps 4–5): the object
/// and the slots it touches — for a subdivision with live range grants — and the reference a slot
/// write stores, which a write under a lease validates. Read only on a miss.
#[derive(Clone, Copy)]
struct At<'h> {
    heap: &'h Heap,
    /// The object accessed.
    oop: Oop,
    /// The physical slot, byte or word index, or `None` for the whole object.
    index: Option<usize>,
    /// The reference a slot write stores (`None` for reads and for bytes and words).
    value: Option<Oop>,
}

impl At<'_> {
    /// The slots touched, as the range verdict reads them: logical indexed slots, the named
    /// slots of a pointer object apart (ranges never cover them).
    fn probe(self) -> SlotProbe {
        let heap = self.heap;
        let fixed = if heap.format(self.oop).holds_oops() {
            heap.class_index_of(self.oop)
                .and_then(|c| heap.classes().get(c))
                .map_or(0, |r| r.instance_size as usize)
        } else {
            0
        };
        let len = heap.len(self.oop);
        let (first, count, named) = match self.index {
            // A named slot k is range slot NAMED_SLOTS + k: only a temporary footprint over named
            // slots covers it (ADR-018 C.7; WS-A8), every indexed range stays below.
            Some(i) if i < fixed => (crate::fresh::NAMED_SLOTS as usize + i, 1, false),
            Some(i) => (i - fixed, 1, false),
            None => (0, len.saturating_sub(fixed), fixed > 0),
        };
        SlotProbe {
            target: self.oop,
            hash: heap.ident_hash(self.oop),
            first: u32::try_from(first).unwrap_or(u32::MAX),
            len: u32::try_from(count).unwrap_or(u32::MAX),
            named,
        }
    }
}

/// The dispatch of ADR-002 on the H1 tag for an application-level access. `Ok(())` means the
/// physical access may proceed now; `Err(Denied::Retry)` means the cache was refilled and the
/// caller must re-execute; `Err(Denied::Fault(_))` is a refusal. Two verdicts are never cached
/// (ADR-018 B.4): a write under a lease, whose stored value the slow path validates, and any
/// access to a subdivision with live range grants, decided for its object and slots; for those
/// the slow path answers `Ok(())` for this one access. `at` describes the access for them
/// (`None`: a check by tag alone, which they refuse).
#[inline]
fn dispatch(
    tables: &SharedTables,
    ctx: &mut AuthorityContext,
    tag: Tag,
    op: Access,
    at: Option<At<'_>>,
) -> Result<(), Denied> {
    if tag == Tag::VALUE {
        return match op {
            Access::Read => Ok(()),
            Access::Write => Err(Denied::Fault(AccessFault::Immutable)),
        };
    }
    if tag == Tag::RUNTIME {
        return Err(Denied::Fault(AccessFault::Ownership));
    }
    if tag.0 == IMAGE_SHARED_TAG {
        // Region 0 (ADR-011 E.3): reads proceed; writes are boundary validated by the caller
        // (`write_slot`) before the store. Both are sequentially consistent single-word
        // accesses (shared storage, §3.3–3.4; ADR-015 §1).
        return Ok(());
    }
    if ctx.permits(tag, op) {
        return Ok(());
    }
    match barrier_miss(tables, ctx, tag, op, at) {
        Miss::Retry => Err(Denied::Retry),
        Miss::Proceed => Ok(()),
        Miss::Fault(fault) => Err(Denied::Fault(fault)),
    }
}

/// The answer of the slow path.
enum Miss {
    /// The verdict was cached; re-execute the access (it will hit).
    Retry,
    /// Admitted for this one access, not cached (a write under a lease, its stored value
    /// validated; an access decided per object and slot).
    Proceed,
    /// Refused.
    Fault(AccessFault),
}

/// How a primitive may perform a bulk access [`resolve_object`] admitted (ADR-018 B.4 steps 4–5).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Resolution {
    /// Every access of the requested kind is admitted as is (ownership, a read under a lease, a
    /// value, region 0 — whose stores the primitive validates as before).
    Plain,
    /// A write under a lease into storage of this domain: every reference the primitive stores
    /// must first pass `boundary::validate(.., Recipient::Owner(domain), ..)`; immediates and
    /// reference-free values pass at once, and bytes and words store no reference.
    ValidateStores(crate::tables::Domain),
    /// An object of a shared region of ordinary objects (§4.14.5; ADR-019 J.3): every slot is a
    /// shared location, so the primitive reads and writes the object slot by slot through the
    /// mode (`AccessMode::read_shared`, `write_shared`), never in bulk, and every reference it
    /// stores must first pass `Recipient::Shared` (J.4). Declared by slice M5.0; WS-A9.4 answers
    /// it and audits the callers of [`resolve_object`].
    Shared,
}

/// The shared branch of the barrier for writes (ADR-011 E.3): a value stored into a region-0
/// object — a global binding, a class-side slot, a slot of a `#globals` instance — must be
/// admissible for repeated sharing (§4.9: a globally accessible binding must not expose an
/// exclusively owned reference). Immediates and shared objects pass without a walk.
#[inline]
pub fn shared_store_check(
    tables: &SharedTables,
    heap: &Heap,
    value: Oop,
) -> Result<(), AccessFault> {
    boundary::validate(
        heap,
        tables,
        value,
        Recipient::Shared,
        Mode::RepeatedSharing,
    )
    .map_err(AccessFault::Boundary)
}

/// The slow path: one cold out-of-line call that refills the per-operation set and reports
/// `Retry`, admits one uncached access (a write under a lease after validating what it stores,
/// an access to range-granted storage after deciding it per slot), or a self-contained denial.
/// Kept out of line so the fast path spills nothing.
#[cold]
#[inline(never)]
fn barrier_miss(
    tables: &SharedTables,
    ctx: &mut AuthorityContext,
    tag: Tag,
    op: Access,
    at: Option<At<'_>>,
) -> Miss {
    match tables.verdict_at(ctx, tag, op, || at.map(At::probe)) {
        Ok(Verdict::Owner) => {
            ctx.admit(tag, op);
            Miss::Retry
        }
        Ok(Verdict::Lease(_)) if op == Access::Read => {
            ctx.admit(tag, Access::Read);
            Miss::Retry
        }
        Ok(verdict) => {
            // B.4 step 5: what a lease installs belongs to the destination's graph.
            if op == Access::Write
                && let Some(domain) = verdict.lease_domain()
                && let Some(At {
                    heap,
                    value: Some(value),
                    ..
                }) = at
                && let Err(violation) =
                    boundary::validate_store_into(heap, tables, value, domain, tag)
            {
                return Miss::Fault(AccessFault::Boundary(violation));
            }
            Miss::Proceed
        }
        Err(fault) => Miss::Fault(fault),
    }
}

/// Runs the slow path for `tag` and `op` inline (for primitives, which are not dispatch-bound):
/// `Ok` after a refill, or the fault. A check by tag alone cannot honour what a bulk write under
/// a lease must do per stored reference (ADR-018 B.4 step 5), nor decide for storage with live
/// range grants (step 4), so both refuse here — the first with `OwnershipError`, the second
/// classified as every refusal of the grant table is (ADR-019 I.1: the owner's is
/// `AccessSuspended`): primitives that hold the object use [`resolve_object`].
pub fn resolve(
    tables: &SharedTables,
    ctx: &mut AuthorityContext,
    tag: Tag,
    op: Access,
) -> Result<(), AccessFault> {
    match dispatch(tables, ctx, tag, op, None) {
        Ok(()) if op == Access::Write && !ctx.permits(tag, op) && is_dynamic(tag) => {
            Err(AccessFault::Ownership)
        }
        Ok(()) | Err(Denied::Retry) => Ok(()),
        Err(Denied::Fault(f)) => Err(f),
    }
}

/// Whether `tag` names a run-time subdivision (neither reserved nor region 0).
fn is_dynamic(tag: Tag) -> bool {
    tag != Tag::VALUE && tag != Tag::RUNTIME && tag.0 != IMAGE_SHARED_TAG
}

/// [`resolve`] for a bulk access of the whole of `oop` by a primitive (ADR-018 B.4, range-aware):
/// the access is decided for the object — every slot of it when its subdivision has live range
/// grants, so it is admitted only when the whole object is —, and a write under a lease answers
/// [`Resolution::ValidateStores`], which the primitive honours for every reference it stores. An
/// immediate answers [`Resolution::Plain`] (it has no storage to protect).
pub fn resolve_object(
    tables: &SharedTables,
    ctx: &mut AuthorityContext,
    heap: &Heap,
    oop: Oop,
    op: Access,
) -> Result<Resolution, AccessFault> {
    if !oop.is_reference() {
        return Ok(Resolution::Plain);
    }
    let tag = heap.tag(oop);
    if !is_dynamic(tag) || ctx.permits(tag, op) {
        return match dispatch(tables, ctx, tag, op, None) {
            Ok(()) | Err(Denied::Retry) => Ok(Resolution::Plain),
            Err(Denied::Fault(f)) => Err(f),
        };
    }
    let at = At {
        heap,
        oop,
        index: None,
        value: None,
    };
    let verdict = tables.verdict_at(ctx, tag, op, || Some(at.probe()))?;
    match verdict {
        Verdict::Owner => ctx.admit(tag, op),
        Verdict::Lease(_) if op == Access::Read => ctx.admit(tag, Access::Read),
        Verdict::Lease(_) | Verdict::RangeChecked(_) => {}
    }
    Ok(match (op, verdict.lease_domain()) {
        (Access::Write, Some(domain)) => Resolution::ValidateStores(domain),
        _ => Resolution::Plain,
    })
}

/// Validates `value` for a store under `resolution` into an object tagged `target` (ADR-018
/// B.4 step 5): nothing to do for [`Resolution::Plain`]; `Recipient::Owner(domain)` for
/// [`Resolution::ValidateStores`], marking the default allocation leases an admitted reference
/// escapes from (A9.1, `boundary::validate_store_into`).
pub fn validate_store(
    tables: &SharedTables,
    heap: &Heap,
    resolution: Resolution,
    target: Tag,
    value: Oop,
) -> Result<(), AccessFault> {
    match resolution {
        Resolution::Plain => Ok(()),
        Resolution::ValidateStores(domain) => {
            boundary::validate_store_into(heap, tables, value, domain, target)
                .map_err(AccessFault::Boundary)
        }
        // ADR-019 J.4: a store into a shared region's object is validated for repeated sharing.
        Resolution::Shared => shared_store_check(tables, heap, value),
    }
}

/// The barrier's outcome for a mode's refusal (ADR-019 A.5). `Plain` refuses no slot access, so
/// in ordinary execution none of these arms is reached. A conflict is the attempt's retry
/// ([`AccessFault::Conflict`], which the interpreter's `raise_fault` turns into
/// `Interpreter::retry_attempt`; ADR-019 B.6, slice WS-T1.2), never [`Denied::Retry`]: that
/// re-executes the instruction, as an authority refill needs, and would re-read the same
/// inconsistent view. No slot access conflicts before WS-T2.2 (round 1 makes region-0 slot reads
/// inside an attempt plain loads, ADR-019 R), which needs nothing more here.
#[inline]
fn denied(fault: ModeFault) -> Denied {
    match fault {
        ModeFault::Access(f) => Denied::Fault(f),
        // A cell is no slot: the barrier never names one.
        ModeFault::Cell(_) => Denied::Fault(AccessFault::NoSuchSlot),
        ModeFault::Conflict(conflict) => Denied::Fault(AccessFault::Conflict(conflict)),
    }
}

/// Reads oop slot `index` of `oop` with the authority of `ctx` in `mode` (bytecode fast path).
/// A region-0 slot is a shared location the mode reads (ADR-019 D.2, D.7); any other admitted
/// slot is a plain load in every mode.
#[inline]
pub fn read_slot<M: AccessMode>(
    mode: &mut M,
    tables: &SharedTables,
    ctx: &mut AuthorityContext,
    heap: &Heap,
    oop: Oop,
    index: usize,
) -> Result<Oop, Denied> {
    if !slot_ok(heap, oop, index) {
        return Err(Denied::Fault(AccessFault::NoSuchSlot));
    }
    let tag = heap.tag(oop);
    let at = At {
        heap,
        oop,
        index: Some(index),
        value: None,
    };
    dispatch(tables, ctx, tag, Access::Read, Some(at))?;
    if tag.0 == IMAGE_SHARED_TAG {
        // Region 0 is shared storage (`var` class variables, class-side cells, `#globals`
        // instances): with `Plain` one sequentially consistent load, as every shared access
        // (§3.3–3.4, ADR-015 §1).
        let location = Location::Slot {
            object: oop,
            slot: index,
        };
        return mode.read_shared(tables, heap, location).map_err(denied);
    }
    Ok(heap.slot(oop, index))
}

/// Writes oop slot `index` of `oop` with the authority of `ctx` in `mode` (bytecode fast path).
/// A region-0 slot is a shared location: the value is validated for repeated sharing, then the
/// mode writes it (ADR-019 D.2, D.4); any other admitted slot is told to the mode as an owned
/// write about to happen (C.2) and stored.
#[inline]
pub fn write_slot<M: AccessMode>(
    mode: &mut M,
    tables: &SharedTables,
    ctx: &mut AuthorityContext,
    heap: &Heap,
    oop: Oop,
    index: usize,
    value: Oop,
) -> Result<(), Denied> {
    if !slot_ok(heap, oop, index) {
        return Err(Denied::Fault(AccessFault::NoSuchSlot));
    }
    let tag = heap.tag(oop);
    let at = At {
        heap,
        oop,
        index: Some(index),
        value: Some(value),
    };
    dispatch(tables, ctx, tag, Access::Write, Some(at))?;
    let location = Location::Slot {
        object: oop,
        slot: index,
    };
    if tag.0 == IMAGE_SHARED_TAG {
        shared_store_check(tables, heap, value).map_err(Denied::Fault)?;
        return mode
            .write_shared(tables, heap, location, value)
            .map_err(denied);
    }
    mode.write_owned(heap, location).map_err(denied)?;
    heap.set_slot(oop, index, value);
    Ok(())
}

/// [`read_slot`] for primitives: a miss is resolved inline instead of being reported.
pub fn read_slot_resolving<M: AccessMode>(
    mode: &mut M,
    tables: &SharedTables,
    ctx: &mut AuthorityContext,
    heap: &Heap,
    oop: Oop,
    index: usize,
) -> Result<Oop, AccessFault> {
    match read_slot(mode, tables, ctx, heap, oop, index) {
        Ok(v) => Ok(v),
        Err(Denied::Retry) => {
            read_slot(mode, tables, ctx, heap, oop, index).map_err(fault_after_refill)
        }
        Err(Denied::Fault(f)) => Err(f),
    }
}

/// [`write_slot`] for primitives: a miss is resolved inline instead of being reported.
pub fn write_slot_resolving<M: AccessMode>(
    mode: &mut M,
    tables: &SharedTables,
    ctx: &mut AuthorityContext,
    heap: &mut Heap,
    oop: Oop,
    index: usize,
    value: Oop,
) -> Result<(), AccessFault> {
    match write_slot(mode, tables, ctx, heap, oop, index, value) {
        Ok(()) => Ok(()),
        Err(Denied::Retry) => {
            write_slot(mode, tables, ctx, heap, oop, index, value).map_err(fault_after_refill)
        }
        Err(Denied::Fault(f)) => Err(f),
    }
}

fn fault_after_refill(d: Denied) -> AccessFault {
    match d {
        // A second miss right after a refill cannot happen for one tag; treat it as a denial
        // rather than looping.
        Denied::Retry => AccessFault::Ownership,
        Denied::Fault(f) => f,
    }
}

/// Reads byte `index` of a byte object with the authority of `ctx` in `mode` (a plain load in
/// every mode and region, as before slice M5.0).
pub fn read_byte<M: AccessMode>(
    _mode: &mut M,
    tables: &SharedTables,
    ctx: &mut AuthorityContext,
    heap: &Heap,
    oop: Oop,
    index: usize,
) -> Result<u8, Denied> {
    if !byte_ok(heap, oop, index) {
        return Err(Denied::Fault(AccessFault::NoSuchSlot));
    }
    let at = At {
        heap,
        oop,
        index: Some(index),
        value: None,
    };
    dispatch(tables, ctx, heap.tag(oop), Access::Read, Some(at))?;
    Ok(heap.byte(oop, index))
}

/// Writes byte `index` of a byte object with the authority of `ctx` in `mode`: the mode is told
/// that the byte's 64-bit unit is about to change (ADR-019 C.2, D.1), then the byte is stored.
pub fn write_byte<M: AccessMode>(
    mode: &mut M,
    tables: &SharedTables,
    ctx: &mut AuthorityContext,
    heap: &mut Heap,
    oop: Oop,
    index: usize,
    value: u8,
) -> Result<(), Denied> {
    if !byte_ok(heap, oop, index) {
        return Err(Denied::Fault(AccessFault::NoSuchSlot));
    }
    let at = At {
        heap,
        oop,
        index: Some(index),
        value: None,
    };
    dispatch(tables, ctx, heap.tag(oop), Access::Write, Some(at))?;
    mode.write_owned(heap, Location::byte_unit(oop, index))
        .map_err(denied)?;
    heap.set_byte(oop, index, value);
    Ok(())
}

/// Reads word `index` of a word object with the authority of `ctx` in `mode` (a plain load in
/// every mode and region, as before slice M5.0).
pub fn read_word<M: AccessMode>(
    _mode: &mut M,
    tables: &SharedTables,
    ctx: &mut AuthorityContext,
    heap: &Heap,
    oop: Oop,
    index: usize,
) -> Result<u64, Denied> {
    if !word_ok(heap, oop, index) {
        return Err(Denied::Fault(AccessFault::NoSuchSlot));
    }
    let at = At {
        heap,
        oop,
        index: Some(index),
        value: None,
    };
    dispatch(tables, ctx, heap.tag(oop), Access::Read, Some(at))?;
    Ok(heap.word(oop, index))
}

/// Writes word `index` of a word object with the authority of `ctx` in `mode`: the mode is told
/// that the word is about to change (ADR-019 C.2), then it is stored.
pub fn write_word<M: AccessMode>(
    mode: &mut M,
    tables: &SharedTables,
    ctx: &mut AuthorityContext,
    heap: &mut Heap,
    oop: Oop,
    index: usize,
    value: u64,
) -> Result<(), Denied> {
    if !word_ok(heap, oop, index) {
        return Err(Denied::Fault(AccessFault::NoSuchSlot));
    }
    let at = At {
        heap,
        oop,
        index: Some(index),
        value: None,
    };
    dispatch(tables, ctx, heap.tag(oop), Access::Write, Some(at))?;
    let location = Location::Slot {
        object: oop,
        slot: index,
    };
    mode.write_owned(heap, location).map_err(denied)?;
    heap.set_word(oop, index, value);
    Ok(())
}

/// The whole byte content of a byte object with the authority of `ctx` in `mode` (string
/// primitives; a plain read in every mode and region, as before slice M5.0).
pub fn read_bytes<'h, M: AccessMode>(
    _mode: &mut M,
    tables: &SharedTables,
    ctx: &mut AuthorityContext,
    heap: &'h Heap,
    oop: Oop,
) -> Result<&'h [u8], Denied> {
    if !(oop.is_reference() && heap.format(oop) == Format::Bytes) {
        return Err(Denied::Fault(AccessFault::NoSuchSlot));
    }
    let at = At {
        heap,
        oop,
        index: None,
        value: None,
    };
    dispatch(tables, ctx, heap.tag(oop), Access::Read, Some(at))?;
    Ok(heap.bytes(oop))
}

/// Trusted read of oop slot `index`: no ownership check (the runtime reads its own
/// structures), only the physical slot check. Application storage only after the barrier
/// admitted the read ([`Trusted`]).
#[inline]
pub fn read_slot_trusted(
    heap: &Heap,
    oop: Oop,
    index: usize,
    _: Trusted,
) -> Result<Oop, AccessFault> {
    if !slot_ok(heap, oop, index) {
        return Err(AccessFault::NoSuchSlot);
    }
    Ok(heap.slot(oop, index))
}

/// Trusted write of oop slot `index`: a completed value still refuses
/// ([`AccessFault::Immutable`], §1.3); everything else is written, without the ownership check
/// and without the region-0 store validation. Application storage only after the barrier
/// admitted the write ([`Trusted`]).
#[inline]
pub fn write_slot_trusted(
    heap: &mut Heap,
    oop: Oop,
    index: usize,
    value: Oop,
    _: Trusted,
) -> Result<(), AccessFault> {
    if !slot_ok(heap, oop, index) {
        return Err(AccessFault::NoSuchSlot);
    }
    if heap.tag(oop) == Tag::VALUE {
        return Err(AccessFault::Immutable);
    }
    heap.set_slot(oop, index, value);
    Ok(())
}

/// Trusted publish-once of oop slot `index`: when the slot still holds `expected` it becomes
/// `value` in one sequentially consistent compare-exchange, otherwise it keeps what another
/// worker published first. Answers the slot's value afterwards — `value`, or the winner's —
/// so concurrent publishers of a lazily materialised object agree on one identity (ADR-011
/// A.2). A completed value refuses like [`write_slot_trusted`].
pub fn publish_slot_once_trusted(
    heap: &Heap,
    oop: Oop,
    index: usize,
    expected: Oop,
    value: Oop,
    _: Trusted,
) -> Result<Oop, AccessFault> {
    if !slot_ok(heap, oop, index) {
        return Err(AccessFault::NoSuchSlot);
    }
    if heap.tag(oop) == Tag::VALUE {
        return Err(AccessFault::Immutable);
    }
    Ok(heap
        .compare_exchange_slot(oop, index, expected, value)
        .map_or_else(|winner| winner, |_| value))
}

/// Trusted byte read.
pub fn read_byte_trusted(
    heap: &Heap,
    oop: Oop,
    index: usize,
    _: Trusted,
) -> Result<u8, AccessFault> {
    if !byte_ok(heap, oop, index) {
        return Err(AccessFault::NoSuchSlot);
    }
    Ok(heap.byte(oop, index))
}

/// Trusted byte write (completed values refuse).
pub fn write_byte_trusted(
    heap: &mut Heap,
    oop: Oop,
    index: usize,
    value: u8,
    _: Trusted,
) -> Result<(), AccessFault> {
    if !byte_ok(heap, oop, index) {
        return Err(AccessFault::NoSuchSlot);
    }
    if heap.tag(oop) == Tag::VALUE {
        return Err(AccessFault::Immutable);
    }
    heap.set_byte(oop, index, value);
    Ok(())
}

/// Trusted word read.
pub fn read_word_trusted(
    heap: &Heap,
    oop: Oop,
    index: usize,
    _: Trusted,
) -> Result<u64, AccessFault> {
    if !word_ok(heap, oop, index) {
        return Err(AccessFault::NoSuchSlot);
    }
    Ok(heap.word(oop, index))
}

/// Trusted word write (completed values refuse).
pub fn write_word_trusted(
    heap: &mut Heap,
    oop: Oop,
    index: usize,
    value: u64,
    _: Trusted,
) -> Result<(), AccessFault> {
    if !word_ok(heap, oop, index) {
        return Err(AccessFault::NoSuchSlot);
    }
    if heap.tag(oop) == Tag::VALUE {
        return Err(AccessFault::Immutable);
    }
    heap.set_word(oop, index, value);
    Ok(())
}

/// Trusted read of the whole byte content of a byte object (symbol names, bytecodes).
/// Application storage only after the barrier admitted the read ([`Trusted`]).
pub fn bytes_trusted(heap: &Heap, oop: Oop, _: Trusted) -> Result<&[u8], AccessFault> {
    if !(oop.is_reference() && heap.format(oop) == Format::Bytes) {
        return Err(AccessFault::NoSuchSlot);
    }
    Ok(heap.bytes(oop))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mode::Plain;
    use crate::tables::{Domain, SubdivisionId};
    use mt_core::{AllocationClass, Branch, ClassIndex, WorkerId};
    use mt_heap::{AllocRequest, HeapConfig, RootSet};

    fn heap() -> Heap {
        Heap::new(HeapConfig {
            initial_words: 1 << 12,
            max_words: 1 << 16,
            ..HeapConfig::default()
        })
    }

    fn object(heap: &mut Heap, roots: &mut RootSet, tag: Tag, format: Format, len: usize) -> Oop {
        let req = AllocRequest::new(ClassIndex::new(1).unwrap(), format, len).with_tag(tag);
        let oop = heap.alloc(WorkerId(0), roots, req).unwrap();
        roots.push(oop);
        oop
    }

    fn world() -> (SharedTables, AuthorityContext, AuthorityContext) {
        let tables = SharedTables::new();
        let a = tables.create_region(Domain::Process(1));
        let b = tables.create_region(Domain::Process(2));
        let ca = AuthorityContext::new(1, a, SubdivisionId(tables.root_tag(a).0));
        let cb = AuthorityContext::new(2, b, SubdivisionId(tables.root_tag(b).0));
        (tables, ca, cb)
    }

    #[test]
    fn dispatch_order_follows_adr_002() {
        let (tables, mut ca, mut cb) = world();
        let mut heap = heap();
        let mut roots = RootSet::new();
        // `nil` is a completed value in a real image (tag 1).
        let nil = object(&mut heap, &mut roots, Tag::VALUE, Format::Pointers, 0);
        heap.set_nil(nil);
        let value = object(&mut heap, &mut roots, Tag::VALUE, Format::Pointers, 2);
        let runtime = object(&mut heap, &mut roots, Tag::RUNTIME, Format::Pointers, 2);
        let shared = object(
            &mut heap,
            &mut roots,
            Tag(IMAGE_SHARED_TAG),
            Format::Pointers,
            2,
        );
        let owned = object(&mut heap, &mut roots, ca.home_tag(), Format::Pointers, 2);
        let one = Oop::small_integer(1).unwrap();
        // 1. completed value: reads succeed, writes are immutable.
        assert_eq!(
            read_slot(&mut Plain, &tables, &mut ca, &heap, value, 0),
            Ok(nil)
        );
        assert_eq!(
            write_slot(&mut Plain, &tables, &mut ca, &heap, value, 0, one),
            Err(Denied::Fault(AccessFault::Immutable))
        );
        // 2. runtime-protected: ownership error from application code, fine when trusted.
        assert_eq!(
            read_slot(&mut Plain, &tables, &mut ca, &heap, runtime, 0),
            Err(Denied::Fault(AccessFault::Ownership))
        );
        let t = Trusted::primitive();
        assert_eq!(read_slot_trusted(&heap, runtime, 0, t), Ok(nil));
        assert_eq!(write_slot_trusted(&mut heap, runtime, 0, one, t), Ok(()));
        assert_eq!(read_slot_trusted(&heap, runtime, 0, t), Ok(one));
        assert_eq!(
            write_slot_trusted(&mut heap, value, 0, one, t),
            Err(AccessFault::Immutable)
        );
        // Publish-once (a lazily materialised description, ADR-011 A.2): the first publication
        // wins, a later one with a stale expectation answers the winner and changes nothing.
        let two = Oop::small_integer(2).unwrap();
        let three = Oop::small_integer(3).unwrap();
        assert_eq!(
            publish_slot_once_trusted(&heap, runtime, 1, nil, two, t),
            Ok(two)
        );
        assert_eq!(
            publish_slot_once_trusted(&heap, runtime, 1, nil, three, t),
            Ok(two)
        );
        assert_eq!(read_slot_trusted(&heap, runtime, 1, t), Ok(two));
        assert_eq!(
            publish_slot_once_trusted(&heap, value, 0, one, two, t),
            Err(AccessFault::Immutable)
        );
        assert_eq!(
            publish_slot_once_trusted(&heap, runtime, 9, nil, two, t),
            Err(AccessFault::NoSuchSlot)
        );
        // 3. image-shared: plain access, no cache involvement; a store is boundary validated
        //    (ADR-011 E.3): an owned object is refused and the slot keeps its contents.
        assert_eq!(
            write_slot(&mut Plain, &tables, &mut ca, &heap, shared, 1, one),
            Ok(())
        );
        assert_eq!(
            read_slot(&mut Plain, &tables, &mut ca, &heap, shared, 1),
            Ok(one)
        );
        assert!(!ca.permits(Tag(IMAGE_SHARED_TAG), Access::Read));
        let owned_for_store = object(&mut heap, &mut roots, ca.home_tag(), Format::Pointers, 1);
        assert_eq!(
            write_slot(
                &mut Plain,
                &tables,
                &mut ca,
                &heap,
                shared,
                1,
                owned_for_store
            ),
            Err(Denied::Fault(AccessFault::Boundary(
                Violation::ProcessOwned { tag: ca.home_tag() }
            )))
        );
        assert_eq!(
            read_slot(&mut Plain, &tables, &mut ca, &heap, shared, 1),
            Ok(one)
        );
        assert_eq!(
            write_slot_resolving(
                &mut Plain,
                &tables,
                &mut ca,
                &mut heap,
                shared,
                1,
                owned_for_store
            ),
            Err(AccessFault::Boundary(Violation::ProcessOwned {
                tag: ca.home_tag()
            }))
        );
        assert_eq!(
            write_slot(&mut Plain, &tables, &mut ca, &heap, shared, 1, value),
            Ok(()),
            "a read-only object of literals is shareable"
        );
        assert_eq!(
            write_slot(&mut Plain, &tables, &mut ca, &heap, shared, 1, shared),
            Ok(()),
            "a shared object is shareable"
        );
        assert_eq!(
            write_slot(&mut Plain, &tables, &mut ca, &heap, shared, 1, one),
            Ok(())
        );
        // 4. private region: miss → refill → retry → hit.
        assert_eq!(
            read_slot(&mut Plain, &tables, &mut ca, &heap, owned, 0),
            Err(Denied::Retry)
        );
        assert!(ca.permits(ca.home_tag(), Access::Read));
        assert!(!ca.permits(ca.home_tag(), Access::Write));
        assert_eq!(
            read_slot(&mut Plain, &tables, &mut ca, &heap, owned, 0),
            Ok(nil)
        );
        assert_eq!(
            write_slot(&mut Plain, &tables, &mut ca, &heap, owned, 0, one),
            Err(Denied::Retry)
        );
        assert_eq!(
            write_slot(&mut Plain, &tables, &mut ca, &heap, owned, 0, one),
            Ok(())
        );
        // A foreign process is denied before touching contents, and nothing is cached.
        assert_eq!(
            read_slot(&mut Plain, &tables, &mut cb, &heap, owned, 0),
            Err(Denied::Fault(AccessFault::Ownership))
        );
        assert!(!cb.permits(ca.home_tag(), Access::Read));
        // Resolving variants for primitives.
        assert_eq!(
            read_slot_resolving(&mut Plain, &tables, &mut cb, &heap, owned, 0),
            Err(AccessFault::Ownership)
        );
        let mut cb2 = cb.clone();
        let owned_b = object(&mut heap, &mut roots, cb.home_tag(), Format::Pointers, 1);
        assert_eq!(
            write_slot_resolving(&mut Plain, &tables, &mut cb2, &mut heap, owned_b, 0, one),
            Ok(())
        );
        assert_eq!(
            read_slot_resolving(&mut Plain, &tables, &mut cb, &heap, owned_b, 0),
            Ok(one)
        );
        assert_eq!(
            resolve(&tables, &mut cb, Tag(IMAGE_SHARED_TAG), Access::Write),
            Ok(())
        );
        assert_eq!(
            resolve(&tables, &mut cb, ca.home_tag(), Access::Read),
            Err(AccessFault::Ownership)
        );
        // Physical checks are total.
        assert_eq!(
            read_slot(&mut Plain, &tables, &mut ca, &heap, owned, 2),
            Err(Denied::Fault(AccessFault::NoSuchSlot))
        );
        assert_eq!(
            read_slot(&mut Plain, &tables, &mut ca, &heap, one, 0),
            Err(Denied::Fault(AccessFault::NoSuchSlot))
        );
        assert_eq!(
            read_slot_trusted(&heap, Oop::NULL, 0, t),
            Err(AccessFault::NoSuchSlot)
        );
    }

    #[test]
    fn bytes_and_words_follow_the_same_dispatch() {
        let (tables, mut ca, mut cb) = world();
        let mut heap = heap();
        let mut roots = RootSet::new();
        let t = Trusted::primitive();
        let tag = ca.home_tag();
        let bytes = object(&mut heap, &mut roots, tag, Format::Bytes, 3);
        let words = object(&mut heap, &mut roots, tag, Format::Words, 2);
        let value_bytes = {
            let req = AllocRequest::bytes(ClassIndex::new(1).unwrap(), 2)
                .in_branch(Branch::Value)
                .in_class(AllocationClass::Application);
            let oop = heap.alloc(WorkerId(0), &mut roots, req).unwrap();
            heap.set_bytes(oop, b"hi");
            heap.complete_value(oop, 5).unwrap();
            oop
        };
        assert_eq!(
            write_byte(&mut Plain, &tables, &mut ca, &mut heap, bytes, 1, 7),
            Err(Denied::Retry)
        );
        assert_eq!(
            write_byte(&mut Plain, &tables, &mut ca, &mut heap, bytes, 1, 7),
            Ok(())
        );
        assert_eq!(
            read_byte(&mut Plain, &tables, &mut ca, &heap, bytes, 1),
            Ok(7)
        );
        assert_eq!(
            read_bytes(&mut Plain, &tables, &mut ca, &heap, bytes),
            Ok(&[0u8, 7, 0][..])
        );
        assert_eq!(
            read_byte(&mut Plain, &tables, &mut ca, &heap, bytes, 3),
            Err(Denied::Fault(AccessFault::NoSuchSlot))
        );
        assert_eq!(
            read_byte(&mut Plain, &tables, &mut cb, &heap, bytes, 0),
            Err(Denied::Fault(AccessFault::Ownership))
        );
        assert_eq!(
            write_word(&mut Plain, &tables, &mut ca, &mut heap, words, 0, 42),
            Ok(())
        );
        assert_eq!(
            read_word(&mut Plain, &tables, &mut ca, &heap, words, 0),
            Ok(42)
        );
        assert_eq!(
            read_word(&mut Plain, &tables, &mut ca, &heap, bytes, 0),
            Err(Denied::Fault(AccessFault::NoSuchSlot))
        );
        assert_eq!(
            read_bytes(&mut Plain, &tables, &mut ca, &heap, words),
            Err(Denied::Fault(AccessFault::NoSuchSlot))
        );
        assert_eq!(
            read_bytes(&mut Plain, &tables, &mut cb, &heap, value_bytes),
            Ok(&b"hi"[..])
        );
        assert_eq!(
            write_byte(&mut Plain, &tables, &mut ca, &mut heap, value_bytes, 0, 1),
            Err(Denied::Fault(AccessFault::Immutable))
        );
        assert_eq!(
            write_byte_trusted(&mut heap, value_bytes, 0, 1, t),
            Err(AccessFault::Immutable)
        );
        assert_eq!(write_byte_trusted(&mut heap, bytes, 2, 9, t), Ok(()));
        assert_eq!(read_byte_trusted(&heap, bytes, 2, t), Ok(9));
        assert_eq!(bytes_trusted(&heap, bytes, t), Ok(&[0u8, 7, 9][..]));
        assert_eq!(write_word_trusted(&mut heap, words, 1, 3, t), Ok(()));
        assert_eq!(read_word_trusted(&heap, words, 1, t), Ok(3));
        assert_eq!(
            write_word_trusted(&mut heap, bytes, 0, 3, t),
            Err(AccessFault::NoSuchSlot)
        );
        assert_eq!(bytes_trusted(&heap, words, t), Err(AccessFault::NoSuchSlot));
        assert_eq!(
            read_word(&mut Plain, &tables, &mut ca, &heap, words, 5),
            Err(Denied::Fault(AccessFault::NoSuchSlot))
        );
        assert_eq!(
            write_word(&mut Plain, &tables, &mut cb, &mut heap, words, 0, 1),
            Err(Denied::Fault(AccessFault::Ownership))
        );
        assert_eq!(
            write_byte(&mut Plain, &tables, &mut ca, &mut heap, words, 0, 1),
            Err(Denied::Fault(AccessFault::NoSuchSlot))
        );
    }

    #[test]
    fn writes_under_a_lease_are_validated_and_never_cached() {
        // ADR-018 B.4 steps 3 and 5: the owner's alias faults while the exclusive lease lives;
        // the holder reads through the cache, but every write reaches the slow path, which
        // admits the owner's objects and refuses the holder's own private ones before the store.
        use crate::grants::{Coverage, Delegation, GrantRequest};
        use mt_core::{LeaseIdx, Pid};
        use mt_ledger::{GrantClass, LeaseKind};
        let (tables, mut owner, mut child) = world();
        let mut heap = heap();
        let mut roots = RootSet::new();
        let nil = object(&mut heap, &mut roots, Tag::VALUE, Format::Pointers, 0);
        heap.set_nil(nil);
        let region = owner.home.region;
        let (sub, footprint) = tables
            .register_subregion(1, owner.home.subdivision)
            .unwrap();
        let lent = object(&mut heap, &mut roots, sub.tag(), Format::Pointers, 2);
        let kept = object(&mut heap, &mut roots, owner.home_tag(), Format::Pointers, 1);
        let private = object(&mut heap, &mut roots, child.home_tag(), Format::Pointers, 1);
        let lease = LeaseIdx::new(0, 0);
        let mut requests = vec![GrantRequest {
            kind: LeaseKind::Exclusive,
            class: GrantClass::Ordinary,
            delegation: Delegation::None,
            footprint,
            region: Some(region),
            coverage: Coverage::Subtree(sub),
            holder: Pid(child.pid),
            parent: None,
            manager: false,
        }];
        // The owner's verdict was cached before the grant; acceptance flushes it (B.3).
        assert_eq!(
            write_slot_resolving(&mut Plain, &tables, &mut owner, &mut heap, lent, 0, nil),
            Ok(())
        );
        {
            let mut t = tables.write();
            t.reserve_grants(&requests);
            t.install_grants(&owner, &mut requests, &[lease]).unwrap();
        }
        owner.flush();
        child.leases.push(lease);
        assert_eq!(
            read_slot_resolving(&mut Plain, &tables, &mut owner, &heap, lent, 0),
            Err(AccessFault::Suspended),
            "the owner's retained alias faults, its authority suspended (§4.15.6; ADR-019 I.1)"
        );
        assert_eq!(
            read_slot_resolving(&mut Plain, &tables, &mut owner, &heap, kept, 0),
            Ok(nil)
        );
        // The holder: a read verdict is cached ...
        assert_eq!(
            read_slot(&mut Plain, &tables, &mut child, &heap, lent, 0),
            Err(Denied::Retry)
        );
        assert!(child.permits(sub.tag(), Access::Read));
        assert_eq!(
            read_slot(&mut Plain, &tables, &mut child, &heap, lent, 0),
            Ok(nil)
        );
        // ... a write never is: each one is validated.
        assert_eq!(
            write_slot(&mut Plain, &tables, &mut child, &heap, lent, 1, kept),
            Ok(())
        );
        assert!(!child.permits(sub.tag(), Access::Write));
        assert_eq!(
            read_slot(&mut Plain, &tables, &mut child, &heap, lent, 1),
            Ok(kept)
        );
        assert_eq!(
            write_slot(&mut Plain, &tables, &mut child, &heap, lent, 0, private),
            Err(Denied::Fault(AccessFault::Boundary(
                Violation::ProcessOwned {
                    tag: child.home_tag()
                }
            ))),
            "a reference into the writer's own region never enters borrowed storage"
        );
        assert_eq!(
            read_slot(&mut Plain, &tables, &mut child, &heap, lent, 0),
            Ok(nil),
            "unchanged"
        );
        let one = Oop::small_integer(1).unwrap();
        assert_eq!(
            write_slot(&mut Plain, &tables, &mut child, &heap, lent, 0, one),
            Ok(())
        );
        // Bulk access by a primitive: reads plain, writes validated per reference.
        assert_eq!(
            resolve_object(&tables, &mut child, &heap, lent, Access::Read),
            Ok(Resolution::Plain)
        );
        let resolution = resolve_object(&tables, &mut child, &heap, lent, Access::Write).unwrap();
        assert_eq!(resolution, Resolution::ValidateStores(Domain::Process(1)));
        assert_eq!(
            validate_store(&tables, &heap, resolution, heap.tag(lent), kept),
            Ok(())
        );
        assert!(validate_store(&tables, &heap, resolution, heap.tag(lent), private).is_err());
        assert_eq!(
            resolve(&tables, &mut child, sub.tag(), Access::Write),
            Err(AccessFault::Ownership),
            "a tag-only resolve cannot validate a bulk write under a lease"
        );
        assert_eq!(
            resolve(&tables, &mut child, sub.tag(), Access::Read),
            Ok(())
        );
        // The return restores the owner; the holder's index then names nothing.
        assert!(tables.write().remove_grant(lease).is_some());
        child.flush();
        assert_eq!(
            read_slot_resolving(&mut Plain, &tables, &mut owner, &heap, lent, 0),
            Ok(one)
        );
        assert_eq!(
            read_slot_resolving(&mut Plain, &tables, &mut child, &heap, lent, 0),
            Err(AccessFault::Ownership)
        );
        assert_eq!(
            resolve_object(&tables, &mut owner, &heap, lent, Access::Write),
            Ok(Resolution::Plain)
        );
    }

    #[test]
    fn range_grants_are_checked_per_slot_and_never_cached() {
        // ADR-018 B.4 step 4 (ADR-002's `RangeChecked`): an object with a lent range is decided
        // per slot for everyone touching its subdivision, nothing is cached, a bulk access over
        // a lent slot fails, bytes follow the same rule, and the return restores the cache.
        use crate::grants::{Coverage, Delegation, GrantRequest};
        use mt_core::{LeaseIdx, Pid};
        use mt_ledger::{GrantClass, LeaseKind};
        let (tables, mut owner, mut child) = world();
        let mut heap = heap();
        let mut roots = RootSet::new();
        let nil = object(&mut heap, &mut roots, Tag::VALUE, Format::Pointers, 0);
        heap.set_nil(nil);
        let tag = owner.home_tag();
        let array = object(&mut heap, &mut roots, tag, Format::Pointers, 4);
        let other = object(&mut heap, &mut roots, tag, Format::Pointers, 4);
        let bytes = object(&mut heap, &mut roots, tag, Format::Bytes, 4);
        let one = Oop::small_integer(1).unwrap();
        let (hash, byte_hash) = (heap.ident_hash(array), heap.ident_hash(bytes));
        let (region, root) = (owner.home.region, owner.home.subdivision);
        let lend = |first, len, target: Oop, hash, footprint| GrantRequest {
            kind: LeaseKind::Exclusive,
            class: GrantClass::Ordinary,
            delegation: Delegation::None,
            footprint,
            region: Some(region),
            coverage: Coverage::Range {
                target,
                hash,
                first,
                len,
                layout: 0,
                sub: root,
            },
            holder: Pid(2),
            parent: None,
            manager: false,
        };
        let fp = tables.register_range(1, region, hash, 4, 1, 2).unwrap();
        let bfp = tables
            .register_range(1, region, byte_hash, 4, 0, 2)
            .unwrap();
        // The owner's write verdict was cached before; acceptance flushes it.
        assert_eq!(
            write_slot_resolving(&mut Plain, &tables, &mut owner, &mut heap, array, 0, one),
            Ok(())
        );
        let mut requests = vec![
            lend(1, 2, array, hash, fp),
            lend(0, 2, bytes, byte_hash, bfp),
        ];
        let leases = [LeaseIdx::new(0, 0), LeaseIdx::new(1, 0)];
        {
            let mut t = tables.write();
            t.reserve_grants(&requests);
            t.install_grants(&owner, &mut requests, &leases).unwrap();
        }
        owner.flush();
        child.leases.extend(leases);
        // The owner: outside the lent slots, every access proceeds at once and nothing is cached.
        assert_eq!(
            read_slot(&mut Plain, &tables, &mut owner, &heap, array, 0),
            Ok(one)
        );
        assert_eq!(
            write_slot(&mut Plain, &tables, &mut owner, &heap, array, 3, one),
            Ok(())
        );
        assert!(!owner.permits(tag, Access::Read) && !owner.permits(tag, Access::Write));
        // The owner over a lent slot: its authority suspended (ADR-019 I.1).
        assert_eq!(
            read_slot(&mut Plain, &tables, &mut owner, &heap, array, 1),
            Err(Denied::Fault(AccessFault::Suspended))
        );
        assert_eq!(
            read_slot(&mut Plain, &tables, &mut owner, &heap, other, 1),
            Ok(nil),
            "another object"
        );
        assert_eq!(
            read_byte(&mut Plain, &tables, &mut owner, &heap, bytes, 3),
            Ok(0)
        );
        assert_eq!(
            read_byte(&mut Plain, &tables, &mut owner, &heap, bytes, 1),
            Err(Denied::Fault(AccessFault::Suspended))
        );
        assert_eq!(
            read_bytes(&mut Plain, &tables, &mut owner, &heap, bytes),
            Err(Denied::Fault(AccessFault::Suspended)),
            "a whole-object read over a lent byte"
        );
        assert_eq!(
            resolve_object(&tables, &mut owner, &heap, array, Access::Read),
            Err(AccessFault::Suspended)
        );
        assert_eq!(
            resolve_object(&tables, &mut owner, &heap, other, Access::Read),
            Ok(Resolution::Plain)
        );
        assert_eq!(
            resolve(&tables, &mut owner, tag, Access::Read),
            Err(AccessFault::Suspended),
            "never decided by tag alone: refused, the owner's authority suspended"
        );
        // The holder: the lent slots only, writes validated.
        assert_eq!(
            write_slot(&mut Plain, &tables, &mut child, &heap, array, 2, one),
            Ok(())
        );
        assert_eq!(
            read_slot(&mut Plain, &tables, &mut child, &heap, array, 2),
            Ok(one)
        );
        assert_eq!(
            read_slot(&mut Plain, &tables, &mut child, &heap, array, 0),
            Err(Denied::Fault(AccessFault::Ownership))
        );
        let private = object(&mut heap, &mut roots, child.home_tag(), Format::Pointers, 0);
        assert!(matches!(
            write_slot(&mut Plain, &tables, &mut child, &heap, array, 1, private),
            Err(Denied::Fault(AccessFault::Boundary(_)))
        ));
        assert_eq!(
            write_byte(&mut Plain, &tables, &mut child, &mut heap, bytes, 1, 7),
            Ok(())
        );
        assert_eq!(
            write_byte(&mut Plain, &tables, &mut child, &mut heap, bytes, 2, 7),
            Err(Denied::Fault(AccessFault::Ownership))
        );
        assert!(!child.permits(tag, Access::Read));
        assert_eq!(
            resolve_object(&tables, &mut child, &heap, array, Access::Read),
            Err(AccessFault::Ownership),
            "the holder's range is not the whole object"
        );
        // The return: back on the cached path.
        {
            let mut t = tables.write();
            t.remove_grant(leases[0]);
            t.remove_grant(leases[1]);
        }
        assert_eq!(
            read_slot(&mut Plain, &tables, &mut owner, &heap, array, 2),
            Err(Denied::Retry)
        );
        assert_eq!(
            read_slot(&mut Plain, &tables, &mut owner, &heap, array, 2),
            Ok(one)
        );
        assert!(owner.permits(tag, Access::Read));
    }
}
