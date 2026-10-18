//! The access barrier (ADR-002): the only path from interpreter code to the physical heap
//! accessors.
//!
//! Every function here is total: wrong formats and out-of-range indices are reported as
//! [`AccessFault::NoSuchSlot`] instead of panicking, so reflection primitives can turn them
//! into `SubscriptOutOfBounds` failures without a pre-check.

use mt_core::layout::IMAGE_SHARED_TAG;
use mt_core::{Format, Oop, Tag};
use mt_heap::Heap;

use crate::boundary::{self, Mode, Recipient, Violation};
use crate::context::{Access, AuthorityContext};
use crate::grants::Verdict;
use crate::shared_tables::SharedTables;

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

/// What a write stores, for the slow path (ADR-018 B.4 step 5): a write admitted by a lease
/// validates the stored reference against the domain that owns the target. `None` for reads and
/// for byte and word stores, which store no reference.
type Stored<'h> = Option<(&'h Heap, Oop)>;

/// The dispatch of ADR-002 on the H1 tag for an application-level access. `Ok(())` means the
/// physical access may proceed now; `Err(Denied::Retry)` means the cache was refilled and the
/// caller must re-execute; `Err(Denied::Fault(_))` is a refusal. A write under a lease is never
/// cached (ADR-018 B.4 step 5): every such write reaches the slow path, which validates `stored`
/// and answers `Ok(())` for this one access.
#[inline]
fn dispatch(
    tables: &SharedTables,
    ctx: &mut AuthorityContext,
    tag: Tag,
    op: Access,
    stored: Stored<'_>,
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
    match barrier_miss(tables, ctx, tag, op, stored) {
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
    /// validated).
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
/// `Retry`, admits one uncached write under a lease after validating what it stores, or a
/// self-contained denial. Kept out of line so the fast path spills nothing.
#[cold]
#[inline(never)]
fn barrier_miss(
    tables: &SharedTables,
    ctx: &mut AuthorityContext,
    tag: Tag,
    op: Access,
    stored: Stored<'_>,
) -> Miss {
    match tables.verdict(ctx, tag, op) {
        Ok(Verdict::Owner) => {
            ctx.admit(tag, op);
            Miss::Retry
        }
        Ok(Verdict::Lease(_)) if op == Access::Read => {
            ctx.admit(tag, Access::Read);
            Miss::Retry
        }
        Ok(Verdict::Lease(domain)) => {
            // B.4 step 5: what a lease installs belongs to the destination's graph.
            if let Some((heap, value)) = stored
                && let Err(violation) = boundary::validate(
                    heap,
                    tables,
                    value,
                    Recipient::Owner(domain),
                    Mode::RepeatedSharing,
                )
            {
                return Miss::Fault(AccessFault::Boundary(violation));
            }
            Miss::Proceed
        }
        Err(fault) => Miss::Fault(fault),
    }
}

/// Runs the slow path for `tag` and `op` inline (for primitives, which are not dispatch-bound):
/// `Ok` after a refill, or the fault. A tag-only check cannot honour what a bulk write under a
/// lease must do per stored reference (ADR-018 B.4 step 5), so such a write answers
/// `OwnershipError` here: primitives that hold the object use [`resolve_object`].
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

/// [`resolve`] for a bulk access of the whole of `oop` by a primitive (ADR-018 B.4): the
/// object's tag is resolved for `op`, and a write under a lease answers
/// [`Resolution::ValidateStores`], which the primitive honours for every reference it stores.
/// An immediate answers [`Resolution::Plain`] (it has no storage to protect).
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
    match tables.verdict(ctx, tag, op)? {
        Verdict::Owner => {
            ctx.admit(tag, op);
            Ok(Resolution::Plain)
        }
        Verdict::Lease(_) if op == Access::Read => {
            ctx.admit(tag, Access::Read);
            Ok(Resolution::Plain)
        }
        Verdict::Lease(domain) => Ok(Resolution::ValidateStores(domain)),
    }
}

/// Validates `value` for a store under `resolution` (ADR-018 B.4 step 5): nothing to do for
/// [`Resolution::Plain`]; `Recipient::Owner(domain)` for [`Resolution::ValidateStores`].
pub fn validate_store(
    tables: &SharedTables,
    heap: &Heap,
    resolution: Resolution,
    value: Oop,
) -> Result<(), AccessFault> {
    match resolution {
        Resolution::Plain => Ok(()),
        Resolution::ValidateStores(domain) => boundary::validate(
            heap,
            tables,
            value,
            Recipient::Owner(domain),
            Mode::RepeatedSharing,
        )
        .map_err(AccessFault::Boundary),
    }
}

/// Reads oop slot `index` of `oop` with the authority of `ctx` (bytecode fast path).
#[inline]
pub fn read_slot(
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
    dispatch(tables, ctx, tag, Access::Read, None)?;
    if tag.0 == IMAGE_SHARED_TAG {
        // Region 0 is shared storage (`var` class variables, class-side cells, `#globals`
        // instances): one sequentially consistent load, as every shared access (§3.3–3.4,
        // ADR-015 §1).
        return Ok(heap.slot_seqcst(oop, index));
    }
    Ok(heap.slot(oop, index))
}

/// Writes oop slot `index` of `oop` with the authority of `ctx` (bytecode fast path).
#[inline]
pub fn write_slot(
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
    dispatch(tables, ctx, tag, Access::Write, Some((heap, value)))?;
    if tag.0 == IMAGE_SHARED_TAG {
        shared_store_check(tables, heap, value).map_err(Denied::Fault)?;
        heap.set_slot_seqcst(oop, index, value);
        return Ok(());
    }
    heap.set_slot(oop, index, value);
    Ok(())
}

/// [`read_slot`] for primitives: a miss is resolved inline instead of being reported.
pub fn read_slot_resolving(
    tables: &SharedTables,
    ctx: &mut AuthorityContext,
    heap: &Heap,
    oop: Oop,
    index: usize,
) -> Result<Oop, AccessFault> {
    match read_slot(tables, ctx, heap, oop, index) {
        Ok(v) => Ok(v),
        Err(Denied::Retry) => read_slot(tables, ctx, heap, oop, index).map_err(fault_after_refill),
        Err(Denied::Fault(f)) => Err(f),
    }
}

/// [`write_slot`] for primitives: a miss is resolved inline instead of being reported.
pub fn write_slot_resolving(
    tables: &SharedTables,
    ctx: &mut AuthorityContext,
    heap: &mut Heap,
    oop: Oop,
    index: usize,
    value: Oop,
) -> Result<(), AccessFault> {
    match write_slot(tables, ctx, heap, oop, index, value) {
        Ok(()) => Ok(()),
        Err(Denied::Retry) => {
            write_slot(tables, ctx, heap, oop, index, value).map_err(fault_after_refill)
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

/// Reads byte `index` of a byte object with the authority of `ctx`.
pub fn read_byte(
    tables: &SharedTables,
    ctx: &mut AuthorityContext,
    heap: &Heap,
    oop: Oop,
    index: usize,
) -> Result<u8, Denied> {
    if !byte_ok(heap, oop, index) {
        return Err(Denied::Fault(AccessFault::NoSuchSlot));
    }
    dispatch(tables, ctx, heap.tag(oop), Access::Read, None)?;
    Ok(heap.byte(oop, index))
}

/// Writes byte `index` of a byte object with the authority of `ctx`.
pub fn write_byte(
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
    dispatch(tables, ctx, heap.tag(oop), Access::Write, None)?;
    heap.set_byte(oop, index, value);
    Ok(())
}

/// Reads word `index` of a word object with the authority of `ctx`.
pub fn read_word(
    tables: &SharedTables,
    ctx: &mut AuthorityContext,
    heap: &Heap,
    oop: Oop,
    index: usize,
) -> Result<u64, Denied> {
    if !word_ok(heap, oop, index) {
        return Err(Denied::Fault(AccessFault::NoSuchSlot));
    }
    dispatch(tables, ctx, heap.tag(oop), Access::Read, None)?;
    Ok(heap.word(oop, index))
}

/// Writes word `index` of a word object with the authority of `ctx`.
pub fn write_word(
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
    dispatch(tables, ctx, heap.tag(oop), Access::Write, None)?;
    heap.set_word(oop, index, value);
    Ok(())
}

/// The whole byte content of a byte object with the authority of `ctx` (string primitives).
pub fn read_bytes<'h>(
    tables: &SharedTables,
    ctx: &mut AuthorityContext,
    heap: &'h Heap,
    oop: Oop,
) -> Result<&'h [u8], Denied> {
    if !(oop.is_reference() && heap.format(oop) == Format::Bytes) {
        return Err(Denied::Fault(AccessFault::NoSuchSlot));
    }
    dispatch(tables, ctx, heap.tag(oop), Access::Read, None)?;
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
        assert_eq!(read_slot(&tables, &mut ca, &heap, value, 0), Ok(nil));
        assert_eq!(
            write_slot(&tables, &mut ca, &heap, value, 0, one),
            Err(Denied::Fault(AccessFault::Immutable))
        );
        // 2. runtime-protected: ownership error from application code, fine when trusted.
        assert_eq!(
            read_slot(&tables, &mut ca, &heap, runtime, 0),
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
        assert_eq!(write_slot(&tables, &mut ca, &heap, shared, 1, one), Ok(()));
        assert_eq!(read_slot(&tables, &mut ca, &heap, shared, 1), Ok(one));
        assert!(!ca.permits(Tag(IMAGE_SHARED_TAG), Access::Read));
        let owned_for_store = object(&mut heap, &mut roots, ca.home_tag(), Format::Pointers, 1);
        assert_eq!(
            write_slot(&tables, &mut ca, &heap, shared, 1, owned_for_store),
            Err(Denied::Fault(AccessFault::Boundary(
                Violation::ProcessOwned { tag: ca.home_tag() }
            )))
        );
        assert_eq!(read_slot(&tables, &mut ca, &heap, shared, 1), Ok(one));
        assert_eq!(
            write_slot_resolving(&tables, &mut ca, &mut heap, shared, 1, owned_for_store),
            Err(AccessFault::Boundary(Violation::ProcessOwned {
                tag: ca.home_tag()
            }))
        );
        assert_eq!(
            write_slot(&tables, &mut ca, &heap, shared, 1, value),
            Ok(()),
            "a read-only object of literals is shareable"
        );
        assert_eq!(
            write_slot(&tables, &mut ca, &heap, shared, 1, shared),
            Ok(()),
            "a shared object is shareable"
        );
        assert_eq!(write_slot(&tables, &mut ca, &heap, shared, 1, one), Ok(()));
        // 4. private region: miss → refill → retry → hit.
        assert_eq!(
            read_slot(&tables, &mut ca, &heap, owned, 0),
            Err(Denied::Retry)
        );
        assert!(ca.permits(ca.home_tag(), Access::Read));
        assert!(!ca.permits(ca.home_tag(), Access::Write));
        assert_eq!(read_slot(&tables, &mut ca, &heap, owned, 0), Ok(nil));
        assert_eq!(
            write_slot(&tables, &mut ca, &heap, owned, 0, one),
            Err(Denied::Retry)
        );
        assert_eq!(write_slot(&tables, &mut ca, &heap, owned, 0, one), Ok(()));
        // A foreign process is denied before touching contents, and nothing is cached.
        assert_eq!(
            read_slot(&tables, &mut cb, &heap, owned, 0),
            Err(Denied::Fault(AccessFault::Ownership))
        );
        assert!(!cb.permits(ca.home_tag(), Access::Read));
        // Resolving variants for primitives.
        assert_eq!(
            read_slot_resolving(&tables, &mut cb, &heap, owned, 0),
            Err(AccessFault::Ownership)
        );
        let mut cb2 = cb.clone();
        let owned_b = object(&mut heap, &mut roots, cb.home_tag(), Format::Pointers, 1);
        assert_eq!(
            write_slot_resolving(&tables, &mut cb2, &mut heap, owned_b, 0, one),
            Ok(())
        );
        assert_eq!(
            read_slot_resolving(&tables, &mut cb, &heap, owned_b, 0),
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
            read_slot(&tables, &mut ca, &heap, owned, 2),
            Err(Denied::Fault(AccessFault::NoSuchSlot))
        );
        assert_eq!(
            read_slot(&tables, &mut ca, &heap, one, 0),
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
            write_byte(&tables, &mut ca, &mut heap, bytes, 1, 7),
            Err(Denied::Retry)
        );
        assert_eq!(write_byte(&tables, &mut ca, &mut heap, bytes, 1, 7), Ok(()));
        assert_eq!(read_byte(&tables, &mut ca, &heap, bytes, 1), Ok(7));
        assert_eq!(
            read_bytes(&tables, &mut ca, &heap, bytes),
            Ok(&[0u8, 7, 0][..])
        );
        assert_eq!(
            read_byte(&tables, &mut ca, &heap, bytes, 3),
            Err(Denied::Fault(AccessFault::NoSuchSlot))
        );
        assert_eq!(
            read_byte(&tables, &mut cb, &heap, bytes, 0),
            Err(Denied::Fault(AccessFault::Ownership))
        );
        assert_eq!(
            write_word(&tables, &mut ca, &mut heap, words, 0, 42),
            Ok(())
        );
        assert_eq!(read_word(&tables, &mut ca, &heap, words, 0), Ok(42));
        assert_eq!(
            read_word(&tables, &mut ca, &heap, bytes, 0),
            Err(Denied::Fault(AccessFault::NoSuchSlot))
        );
        assert_eq!(
            read_bytes(&tables, &mut ca, &heap, words),
            Err(Denied::Fault(AccessFault::NoSuchSlot))
        );
        assert_eq!(
            read_bytes(&tables, &mut cb, &heap, value_bytes),
            Ok(&b"hi"[..])
        );
        assert_eq!(
            write_byte(&tables, &mut ca, &mut heap, value_bytes, 0, 1),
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
            read_word(&tables, &mut ca, &heap, words, 5),
            Err(Denied::Fault(AccessFault::NoSuchSlot))
        );
        assert_eq!(
            write_word(&tables, &mut cb, &mut heap, words, 0, 1),
            Err(Denied::Fault(AccessFault::Ownership))
        );
        assert_eq!(
            write_byte(&tables, &mut ca, &mut heap, words, 0, 1),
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
            write_slot_resolving(&tables, &mut owner, &mut heap, lent, 0, nil),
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
            read_slot_resolving(&tables, &mut owner, &heap, lent, 0),
            Err(AccessFault::Ownership),
            "the owner's retained alias faults (§4.15.6)"
        );
        assert_eq!(
            read_slot_resolving(&tables, &mut owner, &heap, kept, 0),
            Ok(nil)
        );
        // The holder: a read verdict is cached ...
        assert_eq!(
            read_slot(&tables, &mut child, &heap, lent, 0),
            Err(Denied::Retry)
        );
        assert!(child.permits(sub.tag(), Access::Read));
        assert_eq!(read_slot(&tables, &mut child, &heap, lent, 0), Ok(nil));
        // ... a write never is: each one is validated.
        assert_eq!(
            write_slot(&tables, &mut child, &heap, lent, 1, kept),
            Ok(())
        );
        assert!(!child.permits(sub.tag(), Access::Write));
        assert_eq!(read_slot(&tables, &mut child, &heap, lent, 1), Ok(kept));
        assert_eq!(
            write_slot(&tables, &mut child, &heap, lent, 0, private),
            Err(Denied::Fault(AccessFault::Boundary(
                Violation::ProcessOwned {
                    tag: child.home_tag()
                }
            ))),
            "a reference into the writer's own region never enters borrowed storage"
        );
        assert_eq!(
            read_slot(&tables, &mut child, &heap, lent, 0),
            Ok(nil),
            "unchanged"
        );
        let one = Oop::small_integer(1).unwrap();
        assert_eq!(write_slot(&tables, &mut child, &heap, lent, 0, one), Ok(()));
        // Bulk access by a primitive: reads plain, writes validated per reference.
        assert_eq!(
            resolve_object(&tables, &mut child, &heap, lent, Access::Read),
            Ok(Resolution::Plain)
        );
        let resolution = resolve_object(&tables, &mut child, &heap, lent, Access::Write).unwrap();
        assert_eq!(resolution, Resolution::ValidateStores(Domain::Process(1)));
        assert_eq!(validate_store(&tables, &heap, resolution, kept), Ok(()));
        assert!(validate_store(&tables, &heap, resolution, private).is_err());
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
            read_slot_resolving(&tables, &mut owner, &heap, lent, 0),
            Ok(one)
        );
        assert_eq!(
            read_slot_resolving(&tables, &mut child, &heap, lent, 0),
            Err(AccessFault::Ownership)
        );
        assert_eq!(
            resolve_object(&tables, &mut owner, &heap, lent, Access::Write),
            Ok(Resolution::Plain)
        );
    }
}
