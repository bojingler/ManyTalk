//! Bulk byte copies (`corpus/PRIMITIVES.md` "Text, symbols, bytes, characters"; branch TESSERA,
//! ADR-T01 F row H11; slice tessera-hood-bytes).
//!
//! The kernel copied bytes through image loops: `SequenceableCollection >>
//! replaceFrom:to:with:startingAt:` stores index by index through `at:put:`, and
//! `ValueSequence >> copyFrom:to:` collects the bytes into an `OrderedCollection` and builds a
//! `ByteArray` of it, so TESSERA's canonical encoding of a 983,000-byte string took about 1 s and
//! its decoding about 1.9 s. Two rows copy in one primitive each:
//!
//! - [`byte_buffer_replace_from`], the row `byteBufferReplaceFrom` behind `ByteBuffer >>
//!   replaceFrom:to:with:startingAt:`, a managed write generic over the access mode (ADR-019 C.5):
//!   the receiver's bytes `start..stop` replaced by the replacement's from `repStart`, the
//!   replacement a completed `ByteArray`, another `ByteBuffer` or the receiver itself.
//!   `SequenceableCollection`'s `copyFrom:to:` and `,`, `ByteArray >> asByteBuffer` and a
//!   `WriteStream`'s growth reach it through the inherited methods, which fill a fresh buffer
//!   with that message.
//! - [`byte_array_copy_from`], the row `byteArrayCopyFrom` behind `ByteArray >> copyFrom:to:`,
//!   pure: a fresh completed `ByteArray` of the receiver's bytes `start..stop`.
//!
//! **The loop's result for every input.** The replace stores what the inherited loop stores,
//! overlapping ranges of one buffer included: the loop copies forward, index by index, each read
//! seeing the stores before it ([`forward_copy_within`]). An empty range (`stop < start`) runs no
//! iteration, so it answers the receiver before anything is checked. Everything else the loop
//! would treat otherwise fails into the method body, which runs the loop, so that its errors and
//! the stores it makes before one stay what they are: a bound outside the receiver or the
//! source, a source of another kind (an `Array`, an `Interval`, a `String`), a receiver or a
//! `ByteBuffer` source of a subclass (which may redefine `at:put:` or `at:`), a read-only
//! receiver, and a receiver that is a shared location (a region-0 or shared region's object,
//! whose units the loop's stores write through the mode's shared write). An authority refusal —
//! `OwnershipError`, `AccessSuspended` — fails into the body too: the loop meets it at its first
//! access of that object, before any effect, and decides byte by byte where a grant covers a
//! range. A refusal that is no error — a wait for a grant or a turn, an attempt's retry, a
//! speculative attempt's guard, broader Level 0's barrier — ends the primitive through
//! [`fault`], before any store.
//!
//! **Transactions.** The store goes through the mode once per 64-bit unit of the range
//! (`mt_authority::write_owned_bytes_trusted`): inside an attempt each unit older than the
//! attempt joins the undo log before the first store — the record a byte store makes (ADR-019
//! C.2), so an abort restores the range as it restores the loop's stores —, and a buffer the
//! attempt allocated is written in place, with no entry.
//!
//! **One primitive, the whole range**, unpolled, as `sha384Digest` hashes a whole message
//! (ADR-T01's implementation notes of slice tessera-hood-sha384): a copy of 1 MiB, the largest
//! entry a turn hands the encoding, runs within the one step of its send — in a release build a
//! replace of 1 MiB takes about 0.55 ms (the loop 0.50 s), `copyFrom:to:` about 0.85 ms (the
//! inherited method 2.24 s), and inside an attempt a replace into a buffer older than it about
//! 3.9 ms for its 131,072 undo entries (ADR-T01's implementation notes of slice
//! tessera-hood-bytes).

use std::borrow::Cow;

use mt_authority::{Access, AccessFault, Denied, Resolution, Trusted};
use mt_bytecode::layout::method;
use mt_core::layout::well_known_classes;
use mt_core::{Branch, Format, Oop, Tag};
use mt_heap::Heap;
use mt_process::Process;

use super::{PrimCall, PrimResult, fault, int_arg};
use crate::transactions::Mode;
use crate::{Interpreter, VmError};

type Out = Result<PrimResult, VmError>;

/// The bytes the loop copies, for a range it runs without meeting a bound: `count` bytes from the
/// source's 0-based index `from` into the receiver's 0-based index `to`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Span {
    to: usize,
    from: usize,
    count: usize,
}

/// The copy the loop makes for the 1-based `start ..= stop`, read from the 1-based `rep_start` on,
/// over a receiver of `size` bytes and a source of `source_size` bytes, when every index it
/// reaches is in bounds; `None` when it would meet a bound, which it signals. `start <= stop`:
/// the caller answers an empty range first. SmallIntegers, so nothing overflows.
fn copy_of(start: i64, stop: i64, rep_start: i64, size: usize, source_size: usize) -> Option<Span> {
    debug_assert!(start <= stop, "an empty range is answered before");
    let count = stop - start + 1;
    let size = i64::try_from(size).ok()?;
    let source_size = i64::try_from(source_size).ok()?;
    if start < 1 || stop > size || rep_start < 1 || rep_start - 1 > source_size - count {
        return None;
    }
    Some(Span {
        to: usize::try_from(start - 1).ok()?,
        from: usize::try_from(rep_start - 1).ok()?,
        count: usize::try_from(count).ok()?,
    })
}

/// The bytes the loop stores into `bytes[to .. to + count]` when its source is the receiver
/// itself, read from `from` on: the loop copies forward, index by index, each read seeing the
/// stores before it. A source at or after the destination, or one that ends before it, reads only
/// bytes the loop has not written yet — the source's bytes as they were, a move. A source that
/// starts before the destination and overlaps it reads, from the destination on, what the loop
/// stored `to - from` indices earlier: its first `to - from` bytes, repeated.
fn forward_copy_within(bytes: &[u8], to: usize, from: usize, count: usize) -> Vec<u8> {
    if from >= to || from + count <= to {
        return bytes[from..from + count].to_vec();
    }
    bytes[from..to]
        .iter()
        .copied()
        .cycle()
        .take(count)
        .collect()
}

/// Whether `oop` is a byte object of the identity branch whose class is the one the primitive's
/// method is installed in (its `CLASS` slot): `ByteBuffer` for the corpus's method. A subclass's
/// instance answers `false`, so that the loop sends the `at:put:` or `at:` it may redefine.
fn of_the_methods_class(interp: &Interpreter, heap: &Heap, call: &PrimCall, oop: Oop) -> bool {
    if !oop.is_reference() || heap.format(oop) != Format::Bytes || heap.branch(oop) == Branch::Value
    {
        return false;
    }
    let code = call.method(interp);
    if !code.is_reference() || !heap.format(code).holds_oops() || heap.len(code) <= method::CLASS {
        return false;
    }
    let class = heap.slot(code, method::CLASS);
    interp.class_of(heap, oop).is_ok_and(|own| own == class)
}

/// Where the replace reads its bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Source {
    /// A completed `ByteArray`: immutable storage, read with plain loads (ADR-019 C.9).
    Value,
    /// Another `ByteBuffer`: application storage, read through the barrier in the mode.
    Buffer,
    /// The receiver itself, which the write's authorization covers.
    Receiver,
}

/// The bytes of the `ByteBuffer` `oop` read through the barrier with the process's authority in
/// mode `M`: borrowed for owner-only storage, a copy read unit by unit through the mode for a
/// shared object (`mt_authority::read_bytes`), or the fault.
fn read_buffer<'h, M: Mode>(
    interp: &Interpreter,
    heap: &'h Heap,
    process: &mut Process,
    oop: Oop,
) -> Result<Cow<'h, [u8]>, AccessFault> {
    for _ in 0..2 {
        let read = mt_authority::read_bytes(
            &mut M::access(&mut process.attempt),
            &interp.authority,
            &mut process.authority,
            heap,
            oop,
        );
        match read {
            Ok(bytes) => return Ok(bytes),
            Err(Denied::Retry) => continue,
            Err(Denied::Fault(f)) => return Err(f),
            Err(Denied::Wait(lease)) => return Err(AccessFault::Coordinate(lease)),
            Err(Denied::Turn) => return Err(AccessFault::Turn),
            Err(Denied::HeldBack(mark)) => return Err(AccessFault::HeldBack(mark)),
        }
    }
    Err(AccessFault::Ownership)
}

/// How the replace ends on a refusal of the barrier or the mode, before any store: a refusal the
/// loop signals fails into the body, whose loop meets it at its first access of that object
/// before any effect — byte by byte, where a grant covers a range of it —, so the error is
/// today's; a refusal that is no error is the primitive's own ([`fault`]): a wait for another
/// attempt's grant, a candidate's turn or the end of a transaction's pause, an attempt's retry, a speculative attempt's guard,
/// broader Level 0's barrier.
fn refused(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
    refusal: AccessFault,
) -> PrimResult {
    match refusal {
        AccessFault::Ownership
        | AccessFault::Suspended
        | AccessFault::Immutable
        | AccessFault::Boundary(_)
        | AccessFault::NoSuchSlot => PrimResult::Fail,
        AccessFault::TransactionEffect(_)
        | AccessFault::Conflict(_)
        | AccessFault::Coordinate(_)
        | AccessFault::Turn
        | AccessFault::HeldBack(_)
        | AccessFault::Guard => fault(interp, heap, process, call, refusal),
    }
}

/// `ByteBuffer >> replaceFrom: start to: stop with: replacement startingAt: repStart` (ADR-T01 F
/// row H11; slice tessera-hood-bytes), in mode `M` (ADR-019 C.5): the receiver's bytes
/// `start..stop` replaced by `replacement`'s from `repStart`, exactly as the inherited loop
/// replaces them (the module documentation), and the receiver answered.
///
/// An empty range (`stop < start`, the three arguments SmallIntegers) answers the receiver at once.
/// Otherwise the receiver is a writable `ByteBuffer` that is no shared location and the
/// replacement a completed `ByteArray`, the receiver, or another `ByteBuffer`; every index the
/// loop would reach lies in bounds. The source is read first — a `ByteBuffer` through the
/// barrier (Read), as the loop's first `at:` reads it —, then the receiver is authorized for the
/// write (`resolve_object`, Write) and its bytes read when it is its own source; the range is
/// stored by `mt_authority::write_owned_bytes_trusted`, each 64-bit unit told to the mode before
/// the first store. Anything else fails into the body before any effect, which runs the loop.
/// Nothing is allocated on the heap.
pub fn byte_buffer_replace_from<M: Mode>(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    if call.arity != 4 {
        return Ok(PrimResult::Fail);
    }
    let (Some(start), Some(stop), Some(rep_start)) = (
        int_arg(call, process, 0),
        int_arg(call, process, 1),
        int_arg(call, process, 3),
    ) else {
        return Ok(PrimResult::Fail);
    };
    let receiver = call.receiver(process);
    // The loop computes `repStart - start` and runs no iteration: nothing is read, checked or
    // written, whatever the receiver and the replacement are.
    if stop < start {
        return Ok(PrimResult::Return(receiver));
    }
    if !of_the_methods_class(interp, heap, call, receiver)
        || heap.tag(receiver) == Tag::VALUE
        || mt_authority::shares(&interp.authority, heap, receiver)
    {
        return Ok(PrimResult::Fail);
    }
    let replacement = call.arg(process, 2);
    let source = if replacement == receiver {
        Source::Receiver
    } else if interp.is_instance_of_well_known(heap, replacement, well_known_classes::BYTE_ARRAY)
        && heap.format(replacement) == Format::Bytes
        && heap.is_completed(replacement)
    {
        Source::Value
    } else if of_the_methods_class(interp, heap, call, replacement) {
        Source::Buffer
    } else {
        return Ok(PrimResult::Fail);
    };
    let size = interp.logical_len(heap, receiver);
    let source_size = match source {
        Source::Receiver => size,
        Source::Value | Source::Buffer => interp.logical_len(heap, replacement),
    };
    let Some(Span { to, from, count }) = copy_of(start, stop, rep_start, size, source_size) else {
        return Ok(PrimResult::Fail);
    };
    // The source first, as the loop's first iteration reads it before it stores.
    let read = match source {
        Source::Value => Some(heap.bytes(replacement)[from..from + count].to_vec()),
        Source::Buffer => match read_buffer::<M>(interp, heap, process, replacement) {
            Ok(all) => match all.get(from..from + count) {
                Some(range) => Some(range.to_vec()),
                None => return Ok(PrimResult::Fail),
            },
            Err(refusal) => return Ok(refused(interp, heap, process, call, refusal)),
        },
        Source::Receiver => None,
    };
    // The write: the receiver as a whole (ADR-018 B.4: a receiver with a lent range the caller may
    // not write is refused here, and the loop decides byte by byte). Bytes store no reference, so
    // a write under a lease validates nothing.
    match crate::local_grants::resolve_object_of(interp, heap, process, receiver, Access::Write) {
        Ok(Resolution::Plain | Resolution::ValidateStores(_)) => {}
        // A shared region's object (ADR-019 J.3): its units are shared locations.
        Ok(Resolution::Shared) => return Ok(PrimResult::Fail),
        Err(refusal) => return Ok(refused(interp, heap, process, call, refusal)),
    }
    // Write includes Read: the receiver, owner-only storage, is read with plain loads in every
    // mode (ADR-019 C.1). On the branch TESSERA (ADR-T01 H14; C.12 as amended) the mode is told of
    // that read, so an attempt that records its owned reads sees it.
    if read.is_none() {
        let told = mt_authority::read_owned_trusted(
            &mut M::access(&mut process.attempt),
            heap,
            receiver,
            Trusted::primitive(),
        );
        if let Err(refusal) = told {
            return Ok(refused(interp, heap, process, call, refusal));
        }
    }
    let bytes = read.unwrap_or_else(|| forward_copy_within(heap.bytes(receiver), to, from, count));
    let stored = mt_authority::write_owned_bytes_trusted(
        &mut M::access(&mut process.attempt),
        &interp.authority,
        heap,
        receiver,
        to,
        &bytes,
        Trusted::primitive(),
    );
    match stored {
        Ok(()) => Ok(PrimResult::Return(receiver)),
        Err(refusal) => Ok(refused(interp, heap, process, call, refusal)),
    }
}

/// The 0-based index and the length of the bytes `start..stop` (1-based) of `size` bytes, the
/// empty range `stop = start - 1` from 1 to `size + 1` included; `None` for anything else.
fn slice_of(start: i64, stop: i64, size: usize) -> Option<(usize, usize)> {
    let size = i64::try_from(size).ok()?;
    if start < 1 || stop < start - 1 || stop > size {
        return None;
    }
    Some((
        usize::try_from(start - 1).ok()?,
        usize::try_from(stop - start + 1).ok()?,
    ))
}

/// `ByteArray >> copyFrom: start to: stop` (ADR-T01 F row H11; slice tessera-hood-bytes): a fresh
/// completed `ByteArray` of the receiver's bytes `start..stop`, empty for `stop = start - 1`. The
/// receiver is a completed `ByteArray`, immutable storage read with plain loads (ADR-019 C.9), as
/// `sha384Digest` reads its argument. Anything else fails into the body, the inherited
/// `ValueSequence >> copyFrom:to:`: another `stop` below `start` answers an empty ByteArray
/// there, a bound outside the receiver signals `SubscriptOutOfBounds`. Pure: the row runs as it is
/// inside a transaction's attempt and in a speculative attempt of Level 0, where the answer is
/// allocated into the attempt's chunks.
pub fn byte_array_copy_from(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    if call.arity != 2 {
        return Ok(PrimResult::Fail);
    }
    let (Some(start), Some(stop)) = (int_arg(call, process, 0), int_arg(call, process, 1)) else {
        return Ok(PrimResult::Fail);
    };
    let receiver = call.receiver(process);
    if !interp.is_instance_of_well_known(heap, receiver, well_known_classes::BYTE_ARRAY)
        || heap.format(receiver) != Format::Bytes
        || !heap.is_completed(receiver)
    {
        return Ok(PrimResult::Fail);
    }
    let Some((from, count)) = slice_of(start, stop, interp.logical_len(heap, receiver)) else {
        return Ok(PrimResult::Fail);
    };
    let bytes = heap.bytes(receiver)[from..from + count].to_vec();
    Ok(PrimResult::Return(interp.new_byte_value(
        heap,
        process,
        well_known_classes::BYTE_ARRAY,
        &bytes,
    )?))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The inherited loop, spelled out over a copy of `bytes` as its own source
    /// (`SequenceableCollection >> replaceFrom:to:with:startingAt:`, 0-based): forward, index by
    /// index.
    fn the_loop(bytes: &[u8], to: usize, from: usize, count: usize) -> Vec<u8> {
        let mut v = bytes.to_vec();
        for i in 0..count {
            v[to + i] = v[from + i];
        }
        v
    }

    #[test]
    fn the_receiver_as_its_own_source_stores_what_the_loop_stores() {
        // ADR-T01 F row H11: every range of buffers of 0 to 19 bytes and every source start —
        // after the destination (a move toward the front), at it, before it and overlapping (a
        // repetition), before it and disjoint, at both ends — gives the forward loop's bytes.
        for len in 0..20usize {
            let bytes: Vec<u8> = (0..len).map(|i| (i * 37 + 11) as u8).collect();
            for count in 0..=len {
                for to in 0..=len - count {
                    for from in 0..=len - count {
                        let mut stored = bytes.clone();
                        stored[to..to + count]
                            .copy_from_slice(&forward_copy_within(&bytes, to, from, count));
                        assert_eq!(
                            stored,
                            the_loop(&bytes, to, from, count),
                            "{len} bytes, {count} from {from} to {to}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn an_overlap_from_before_repeats_and_one_from_after_moves() {
        // The two directions of one buffer's overlap, as `ByteCopyTest` states them.
        let bytes: Vec<u8> = (1..=10).collect();
        // `replaceFrom: 3 to: 10 with: self startingAt: 1`: the first two bytes, repeated.
        assert_eq!(
            forward_copy_within(&bytes, 2, 0, 8),
            [1, 2, 1, 2, 1, 2, 1, 2]
        );
        // `replaceFrom: 1 to: 8 with: self startingAt: 3`: bytes 3 to 10, moved.
        assert_eq!(
            forward_copy_within(&bytes, 0, 2, 8),
            [3, 4, 5, 6, 7, 8, 9, 10]
        );
        // A source one before the destination: its first byte, everywhere.
        assert_eq!(forward_copy_within(&bytes, 1, 0, 9), [1; 9]);
        // A source at the destination changes nothing.
        assert_eq!(forward_copy_within(&bytes, 4, 4, 6), [5, 6, 7, 8, 9, 10]);
    }

    #[test]
    fn a_range_is_copied_only_when_every_index_is_in_bounds() {
        // `copy_of`: 1-based, both ends inside the receiver and the source; the loop would
        // signal anything else, so the primitive fails into it.
        assert_eq!(
            copy_of(1, 13, 1, 13, 13),
            Some(Span {
                to: 0,
                from: 0,
                count: 13
            })
        );
        assert_eq!(
            copy_of(13, 13, 20, 13, 20),
            Some(Span {
                to: 12,
                from: 19,
                count: 1
            })
        );
        assert_eq!(
            copy_of(5, 7, 2, 10, 4),
            Some(Span {
                to: 4,
                from: 1,
                count: 3
            })
        );
        // The receiver's ends.
        assert_eq!(copy_of(0, 3, 1, 13, 13), None);
        assert_eq!(copy_of(12, 14, 1, 13, 13), None);
        // The source's ends.
        assert_eq!(copy_of(1, 3, 0, 13, 13), None);
        assert_eq!(copy_of(1, 3, 12, 13, 13), None);
        assert_eq!(copy_of(1, 4, 1, 13, 3), None);
        // SmallIntegers at their extremes overflow nothing.
        let big = (1i64 << 60) - 1;
        assert_eq!(copy_of(-big, big, 1, 13, 13), None);
        assert_eq!(copy_of(1, 1, big, 13, 13), None);
        assert_eq!(copy_of(1, 1, -big, 13, 13), None);
    }

    #[test]
    fn a_copy_takes_every_range_with_the_empty_one_at_each_end() {
        // `slice_of`: `stop = start - 1` is empty from 1 to size + 1; every other range with
        // `stop` below `start - 1` or an end outside fails into the inherited method.
        assert_eq!(slice_of(1, 13, 13), Some((0, 13)));
        assert_eq!(slice_of(13, 13, 13), Some((12, 1)));
        assert_eq!(slice_of(1, 0, 13), Some((0, 0)));
        assert_eq!(slice_of(14, 13, 13), Some((13, 0)));
        assert_eq!(slice_of(1, 0, 0), Some((0, 0)));
        assert_eq!(slice_of(15, 14, 13), None);
        assert_eq!(slice_of(5, 2, 13), None);
        assert_eq!(slice_of(0, 2, 13), None);
        assert_eq!(slice_of(12, 14, 13), None);
        let big = (1i64 << 60) - 1;
        assert_eq!(slice_of(-big, big, 13), None);
    }
}
