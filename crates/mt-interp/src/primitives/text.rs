//! Characters, strings, symbols and bytes (`corpus/PRIMITIVES.md` "Text, symbols, bytes,
//! characters").

use mt_authority::{
    Access, AccessFault, Denied, Trusted, read_bytes, write_byte_trusted, write_slot_resolving,
};
use std::borrow::Cow;

use mt_core::Tag;
use mt_heap::AllocRequest;

use crate::placeholders::string_builder_object as sb;
use crate::runtime::rt_set_owned_byte;
use mt_core::Oop;
use mt_core::layout::well_known_classes;
use mt_heap::Heap;
use mt_process::Process;

use super::{PrimCall, PrimResult, fault, int_arg};
use crate::runtime::small;
use crate::transactions::{InAttempt, Mode};
use crate::{Interpreter, VmError};

type Out = Result<PrimResult, VmError>;

/// The bytes of `oop` read with the process's authority, copied, or the fault.
fn app_bytes(
    interp: &mut Interpreter,
    heap: &Heap,
    process: &mut Process,
    oop: Oop,
) -> Result<Vec<u8>, AccessFault> {
    app_bytes_in(interp, heap, process, oop).map(Cow::into_owned)
}

/// The bytes of `oop` read with the process's authority, borrowed from the heap, or the fault:
/// for the primitives that only look at them (`String >> at:` and `size`), so that a look
/// costs no copy of the whole string. In the process's own mode (ADR-019 C.11): the attempt's
/// when it runs in one, `Plain`'s otherwise — one load of `Process.attempt`. A byte object whose
/// 64-bit units are shared locations — a region-0 object's or a shared region's (D.1, D.7,
/// J.3) — is read unit by unit through the mode into a copy (`mt_authority::read_bytes`,
/// WS-A9.4's audit of bulk reads): `Plain`'s versioned reads, an attempt's view.
fn app_bytes_in<'h>(
    interp: &Interpreter,
    heap: &'h Heap,
    process: &mut Process,
    oop: Oop,
) -> Result<Cow<'h, [u8]>, AccessFault> {
    for _ in 0..2 {
        // ADR-022 C.4 (slice WS-L1.1): a speculative attempt's shell reads through the guarded
        // barrier — tag 1 and its own chunks —, never the attempt's TL2 view or `Plain`'s slow
        // path.
        let read = if process.kind.is_shell() {
            read_bytes(
                &mut crate::transactions::Speculative::access(&mut process.attempt),
                &interp.authority,
                &mut process.authority,
                heap,
                oop,
            )
        } else {
            read_bytes(
                &mut InAttempt::access(&mut process.attempt),
                &interp.authority,
                &mut process.authority,
                heap,
                oop,
            )
        };
        match read {
            Ok(b) => return Ok(b),
            Err(Denied::Retry) => continue,
            Err(Denied::Fault(f)) => return Err(f),
            Err(Denied::Wait(lease)) => return Err(AccessFault::Coordinate(lease)),
            Err(Denied::Turn) => return Err(AccessFault::Turn),
        }
    }
    Err(AccessFault::Ownership)
}

/// The characters of the UTF-8 `bytes` of a String as [`String::from_utf8_lossy`] reads them
/// (every invalid sequence one U+FFFD), decoded lazily: nothing is copied, and nothing after
/// the last character asked for is looked at.
fn lossy_chars(bytes: &[u8]) -> impl Iterator<Item = char> + '_ {
    bytes.utf8_chunks().flat_map(|chunk| {
        chunk
            .valid()
            .chars()
            .chain((!chunk.invalid().is_empty()).then_some(char::REPLACEMENT_CHARACTER))
    })
}

/// The character at the 0-based character `index` of the UTF-8 `bytes` (as [`lossy_chars`]
/// counts them), `None` past the end. `ascii` says the bytes are those of a value of the ASCII
/// kind (`variableByteAscii`, ADR-021 E.4 b: completion found every byte below 0x80,
/// [`mt_heap::SharedHeap::is_ascii`]): each byte is one character, so the answer is the byte at
/// `index`, in O(1). Otherwise — a String with other bytes, or one completed before the kind
/// existed — when every byte up to `index` is ASCII, checked a word at a time, it is the byte at
/// `index`; otherwise the bytes are decoded up to it. That cost is proportional to `index` with a
/// small constant, and nothing is allocated: `String >> at:` used to copy and decode the whole
/// string, so a loop over the characters of a string was quadratic in its length with a large
/// constant (a search through the `Transcript` service's 16 KB of recent output took over a
/// second; ADR-017, "Fix notes (WS-K2, M4)").
fn char_at(bytes: &[u8], index: usize, ascii: bool) -> Option<char> {
    if ascii {
        return bytes.get(index).map(|&b| char::from(b));
    }
    match bytes.get(..=index) {
        Some(prefix) if prefix.is_ascii() => Some(char::from(prefix[index])),
        _ => lossy_chars(bytes).nth(index),
    }
}

/// The number of characters of the UTF-8 `bytes` (as [`lossy_chars`] counts them), without a
/// copy: the byte count, at once when `ascii` says the bytes are a value's of the ASCII kind
/// (ADR-021 E.4 b; see [`char_at`]), after a check a word at a time when they are otherwise all
/// ASCII.
fn char_count(bytes: &[u8], ascii: bool) -> usize {
    if ascii || bytes.is_ascii() {
        bytes.len()
    } else {
        lossy_chars(bytes).count()
    }
}

/// `Character class >> value:`.
pub fn character_from_code_point(
    _: &mut Interpreter,
    _: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    Ok(
        match int_arg(call, process, 0)
            .and_then(|v| u32::try_from(v).ok())
            .and_then(Oop::character)
        {
            Some(c) => PrimResult::Return(c),
            None => PrimResult::Fail,
        },
    )
}

/// `Character >> codePoint`.
pub fn character_code_point(
    _: &mut Interpreter,
    _: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    Ok(match call.receiver(process).character_value() {
        Some(c) => PrimResult::Return(small(i64::from(c))),
        None => PrimResult::Fail,
    })
}

/// `String >> at:` (1-based character index into UTF-8; [`char_at`]: no copy, in O(1) for a
/// value of the ASCII kind, ADR-021 E.4 b, the prefix checked a word at a time otherwise). The
/// receiver is read under the process's authority first, whatever its kind.
pub fn string_at(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let Some(index) = int_arg(call, process, 0) else {
        return Ok(PrimResult::Fail);
    };
    let receiver = call.receiver(process);
    let found = match app_bytes_in(interp, heap, process, receiver) {
        Ok(bytes) if index >= 1 => char_at(&bytes, index as usize - 1, heap.is_ascii(receiver)),
        Ok(_) | Err(AccessFault::NoSuchSlot) => return Ok(PrimResult::Fail),
        Err(f) => return Ok(fault(interp, heap, process, call, f)),
    };
    Ok(match found.and_then(|c| Oop::character(u32::from(c))) {
        Some(c) => PrimResult::Return(c),
        None => PrimResult::Fail,
    })
}

/// `String >> size` (characters; [`char_count`]: no copy, the byte count — at once for a value
/// of the ASCII kind, ADR-021 E.4 b, after a check a word at a time when the bytes are otherwise
/// ASCII).
pub fn string_size(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let receiver = call.receiver(process);
    let count = match app_bytes_in(interp, heap, process, receiver) {
        Ok(bytes) => char_count(&bytes, heap.is_ascii(receiver)),
        Err(AccessFault::NoSuchSlot) => return Ok(PrimResult::Fail),
        Err(f) => return Ok(fault(interp, heap, process, call, f)),
    };
    Ok(PrimResult::Return(small(count as i64)))
}

/// `RuntimeDiagnostics class >> isAscii: anObject` (§31 diagnostics; ADR-021 E.4 b): whether
/// anObject is a byte value of the ASCII kind (`variableByteAscii`) — a String, Symbol or
/// ByteArray whose bytes completion found all ASCII, so that `String >> at:` and `size` answer
/// it in O(1). `false` for anything else, a value with other bytes or one completed before the
/// kind existed included. An implementation observation for tests and the bootstrap fixpoint
/// (which compares the kinds of the two compilers' literals); equality, hashing and reflection
/// never read the kind.
pub fn value_is_ascii(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let value = call.arg(process, 0);
    Ok(PrimResult::Return(interp.boolean(heap.is_ascii(value))))
}

/// `String >> asSymbol`.
pub fn string_as_symbol(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let bytes = match app_bytes(interp, heap, process, call.receiver(process)) {
        Ok(b) => b,
        Err(AccessFault::NoSuchSlot) => return Ok(PrimResult::Fail),
        Err(f) => return Ok(fault(interp, heap, process, call, f)),
    };
    Ok(PrimResult::Return(interp.intern(heap, process, &bytes)?))
}

/// `Symbol >> asString`.
pub fn symbol_as_string(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let bytes = match app_bytes(interp, heap, process, call.receiver(process)) {
        Ok(b) => b,
        Err(AccessFault::NoSuchSlot) => return Ok(PrimResult::Fail),
        Err(f) => return Ok(fault(interp, heap, process, call, f)),
    };
    Ok(PrimResult::Return(interp.new_byte_value(
        heap,
        process,
        well_known_classes::STRING,
        &bytes,
    )?))
}

/// `String >> asByteArray`.
pub fn string_encode_utf8(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let bytes = match app_bytes(interp, heap, process, call.receiver(process)) {
        Ok(b) => b,
        Err(AccessFault::NoSuchSlot) => return Ok(PrimResult::Fail),
        Err(f) => return Ok(fault(interp, heap, process, call, f)),
    };
    Ok(PrimResult::Return(interp.new_byte_value(
        heap,
        process,
        well_known_classes::BYTE_ARRAY,
        &bytes,
    )?))
}

/// `ByteArray >> decodeUtf8From:to:` (invalid sequences become U+FFFD).
pub fn bytes_decode_utf8(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let (Some(start), Some(stop)) = (int_arg(call, process, 0), int_arg(call, process, 1)) else {
        return Ok(PrimResult::Fail);
    };
    let bytes = match app_bytes(interp, heap, process, call.receiver(process)) {
        Ok(b) => b,
        Err(AccessFault::NoSuchSlot) => return Ok(PrimResult::Fail),
        Err(f) => return Ok(fault(interp, heap, process, call, f)),
    };
    let len = interp
        .logical_len(heap, call.receiver(process))
        .min(bytes.len()) as i64;
    if start < 1 || stop < start - 1 || stop > len || start > len + 1 {
        return Ok(PrimResult::Fail);
    }
    let slice = &bytes[(start - 1) as usize..stop as usize];
    let text = String::from_utf8_lossy(slice).into_owned();
    Ok(PrimResult::Return(interp.new_string(heap, process, &text)?))
}

/// Slot `slot` of the builder `object`, which the caller authorized: a plain load, or — for a
/// builder that is a region-0 or shared region's object — one shared access through the
/// process's mode (ADR-019 J.3, C.11; `rt_shared_slot`). A conflict answers
/// `AccessFault::Conflict`, which `fault` turns into the attempt's retry.
fn builder_slot<M: Mode>(
    interp: &Interpreter,
    heap: &Heap,
    process: &mut Process,
    object: Oop,
    slot: usize,
) -> Result<Oop, AccessFault> {
    crate::runtime::rt_shared_slot(
        &mut M::access(&mut process.attempt),
        &interp.authority,
        heap,
        object,
        slot,
    )
}

/// Appends `bytes` (`chars` characters) to the `StringBuilder` receiver. The builder and its
/// buffer are application storage, and both go through the barrier under the process's
/// authority (§4.1, ADR-002). The builder must be writable. The `ByteBuffer` in its slot
/// `buffer` is authorized on its own, because authority over the builder does not extend to
/// what it references (§4.4): a reflective `instVarAt:put:`, or the transfer of the buffer's
/// region, makes the buffer another principal's while the builder stays the process's. An
/// append in place writes the buffer and needs Write. When the buffer is full, it is only read:
/// it is copied into a larger one (same class, the process's allocation domain) that replaces
/// it, so it needs Read. Every check precedes the first effect, so a refused buffer leaves the
/// builder and the buffer untouched (`OwnershipError`). The builder's own slots are stored
/// through the barrier too: a builder in region 0 refuses a process-owned buffer
/// (`BoundaryViolation`, §4.9; ADR-011 E.3).
fn append_to_builder<M: Mode>(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
    bytes: &[u8],
    chars: i64,
) -> Result<Option<PrimResult>, VmError> {
    let builder = call.receiver(process);
    // Slice WS-K40: never a closure, whose slots the runtime alone writes
    // (`Interpreter::is_closure`; a method may name the primitive in `BlockClosure`).
    if !builder.is_reference()
        || !heap.format(builder).holds_oops()
        || heap.len(builder) <= sb::PLACEHOLDER_CHARACTER_COUNT
        || interp.is_closure(heap, builder)
    {
        return Ok(Some(PrimResult::Fail));
    }
    let tag = heap.tag(builder);
    if tag == Tag::VALUE {
        return Ok(Some(fault(
            interp,
            heap,
            process,
            call,
            AccessFault::Immutable,
        )));
    }
    if let Err(f) =
        crate::local_grants::resolve_object_of(interp, heap, process, builder, Access::Write)
    {
        return Ok(Some(fault(interp, heap, process, call, f)));
    }
    // The builder is authorized (Write includes Read): its slots are read as plain loads, the
    // attempt's mode's own read of owner-only storage (ADR-019 C.1, C.11), or — a builder that is
    // a region-0 or shared region's object — through the mode, each slot one shared access in
    // `Plain`'s versioned protocol or the attempt's view, its own redo first (J.3; WS-A9.4's
    // audit of `resolve_object`'s callers).
    let (buffer, count, chars_before) = match (|| {
        Ok::<_, AccessFault>((
            builder_slot::<M>(interp, heap, process, builder, sb::PLACEHOLDER_BUFFER)?,
            builder_slot::<M>(interp, heap, process, builder, sb::PLACEHOLDER_BYTE_COUNT)?,
            builder_slot::<M>(
                interp,
                heap,
                process,
                builder,
                sb::PLACEHOLDER_CHARACTER_COUNT,
            )?,
        ))
    })() {
        Ok((buffer, count, chars)) => (buffer, count, chars),
        Err(AccessFault::NoSuchSlot) => return Err(VmError::Layout("builder slots")),
        Err(f) => return Ok(Some(fault(interp, heap, process, call, f))),
    };
    let Some(count) = count.small_integer_value() else {
        return Ok(Some(PrimResult::Fail));
    };
    let Some(chars_before) = chars_before.small_integer_value() else {
        return Ok(Some(PrimResult::Fail));
    };
    if !buffer.is_reference()
        || heap.format(buffer) != mt_core::Format::Bytes
        || heap.tag(buffer) == Tag::VALUE
        || count < 0
    {
        return Ok(Some(PrimResult::Fail));
    }
    let count = count as usize;
    let capacity = interp.logical_len(heap, buffer);
    if count > capacity {
        // A count beyond the buffer (planted with `instVarAt:put:`): a malformed builder.
        return Ok(Some(PrimResult::Fail));
    }
    let grow = count + bytes.len() > capacity;
    if let Err(f) = crate::local_grants::resolve_object_of(
        interp,
        heap,
        process,
        buffer,
        if grow { Access::Read } else { Access::Write },
    ) {
        return Ok(Some(fault(interp, heap, process, call, f)));
    }
    if grow {
        let new_len = (capacity * 2).max(count + bytes.len()).max(16);
        let class = heap.class_index(buffer);
        let tag = interp.alloc_tag(process)?;
        let grown = interp.alloc(
            heap,
            process,
            AllocRequest::bytes(class, new_len).with_tag(tag),
        )?;
        // The allocation was a GC point: re-read the builder and its (authorized) old buffer —
        // a shared one through the mode, unit by unit (ADR-019 J.3). The copy fills the fresh
        // buffer, an object the attempt allocated inside one (C.11): the trusted store. A builder
        // that is a shared object takes the fresh buffer only when it is admissible for repeated
        // sharing — allocated in a shared region the process selected —, as any store into it
        // (J.4): `BoundaryViolation` otherwise, the builder unchanged.
        let builder = call.receiver(process);
        let old = builder_slot::<M>(interp, heap, process, builder, sb::PLACEHOLDER_BUFFER)
            .and_then(|old| {
                mt_authority::bytes_in_trusted(
                    &mut M::access(&mut process.attempt),
                    &interp.authority,
                    heap,
                    old,
                    Trusted::primitive(),
                )
                .map(|bytes| bytes.get(..count).map(<[u8]>::to_vec))
            });
        let kept = match old {
            Ok(Some(kept)) => kept,
            Ok(None) | Err(AccessFault::NoSuchSlot) => return Err(VmError::Layout("buffer copy")),
            Err(f) => return Ok(Some(fault(interp, heap, process, call, f))),
        };
        for (i, b) in kept.iter().enumerate() {
            write_byte_trusted(heap, grown, i, *b, Trusted::primitive())
                .map_err(|_| VmError::Layout("buffer copy"))?;
        }
        let written = write_slot_resolving(
            &mut M::access(&mut process.attempt),
            &interp.authority,
            &mut process.authority,
            heap,
            builder,
            sb::PLACEHOLDER_BUFFER,
            grown,
        );
        if let Err(f) = written {
            return Ok(Some(fault(interp, heap, process, call, f)));
        }
    }
    let builder = call.receiver(process);
    let buffer = match builder_slot::<M>(interp, heap, process, builder, sb::PLACEHOLDER_BUFFER) {
        Ok(buffer) => buffer,
        Err(AccessFault::NoSuchSlot) => return Err(VmError::Layout("builder buffer")),
        Err(f) => return Ok(Some(fault(interp, heap, process, call, f))),
    };
    // The append writes the buffer in place through the mode (ADR-019 C.2, C.11): inside an
    // attempt a buffer older than the attempt has each 64-bit unit's old contents undo-logged
    // first, so an abort restores its bytes as well as the builder's counts; the attempt's own
    // buffer is written in place. A buffer that is a shared object — a region-0 or shared
    // region's byte object (J.3) — is written unit by unit through the mode's shared write
    // instead: `Plain`'s versioned writes, an attempt's redo entries, which an abort drops.
    let shared = mt_authority::shares(&interp.authority, heap, buffer);
    for (i, b) in bytes.iter().enumerate() {
        let appended = {
            let mut mode = M::access(&mut process.attempt);
            if shared {
                mt_authority::write_shared_byte_trusted(
                    &mut mode,
                    &interp.authority,
                    heap,
                    buffer,
                    count + i,
                    *b,
                    Trusted::primitive(),
                )
            } else {
                rt_set_owned_byte(&mut mode, &interp.authority, heap, buffer, count + i, *b)
            }
        };
        match appended {
            Ok(()) => {}
            Err(AccessFault::NoSuchSlot | AccessFault::Immutable) => {
                return Err(VmError::Layout("buffer append"));
            }
            Err(f) => return Ok(Some(fault(interp, heap, process, call, f))),
        }
    }
    for (slot, value) in [
        (
            sb::PLACEHOLDER_BYTE_COUNT,
            small((count + bytes.len()) as i64),
        ),
        (sb::PLACEHOLDER_CHARACTER_COUNT, small(chars_before + chars)),
    ] {
        let written = write_slot_resolving(
            &mut M::access(&mut process.attempt),
            &interp.authority,
            &mut process.authority,
            heap,
            builder,
            slot,
            value,
        );
        match written {
            Ok(()) => {}
            Err(AccessFault::NoSuchSlot) => return Err(VmError::Layout("builder counts")),
            // A builder the mode refuses — a region-0 one inside an attempt — is an
            // exception of the attempt, not a fatal error; the bytes written past its count are
            // no contents of it, and an abort restores them.
            Err(f) => return Ok(Some(fault(interp, heap, process, call, f))),
        }
    }
    Ok(None)
}

/// `StringBuilder >> nextPut: aCharacter`: appends the UTF-8 bytes of the character. In mode `M`
/// (ADR-019 C.5): inside an attempt the builder's buffer and counts are written through the
/// attempt's undo log, so an abort restores a builder older than the attempt — the bytes appended
/// past its restored count are no longer its contents.
pub fn string_builder_next_put<M: Mode>(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let character = call.arg(process, 0);
    let Some(c) = character.character_value().and_then(char::from_u32) else {
        return Ok(PrimResult::Fail);
    };
    let mut buf = [0u8; 4];
    let encoded = c.encode_utf8(&mut buf);
    if let Some(r) = append_to_builder::<M>(interp, heap, process, call, encoded.as_bytes(), 1)? {
        return Ok(r);
    }
    Ok(PrimResult::Return(character))
}

/// `StringBuilder >> nextPutAll: aString` (a String or Symbol), in mode `M` (see
/// [`string_builder_next_put`]).
pub fn string_builder_next_put_all<M: Mode>(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let text = call.arg(process, 0);
    if !interp.is_instance_of_well_known(heap, text, well_known_classes::STRING)
        && !interp.is_instance_of_well_known(heap, text, well_known_classes::SYMBOL)
    {
        return Ok(PrimResult::Fail);
    }
    let bytes = match app_bytes(interp, heap, process, text) {
        Ok(b) => b,
        Err(f) => return Ok(fault(interp, heap, process, call, f)),
    };
    let chars = char_count(&bytes, heap.is_ascii(text)) as i64;
    if let Some(r) = append_to_builder::<M>(interp, heap, process, call, &bytes, chars)? {
        return Ok(r);
    }
    Ok(PrimResult::Return(call.arg(process, 0)))
}

/// `ByteBuffer >> byteArrayFrom:to:`: a completed ByteArray copy of bytes `start..stop`.
pub fn byte_buffer_as_byte_array(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let (Some(start), Some(stop)) = (int_arg(call, process, 0), int_arg(call, process, 1)) else {
        return Ok(PrimResult::Fail);
    };
    let receiver = call.receiver(process);
    let bytes = match app_bytes(interp, heap, process, receiver) {
        Ok(b) => b,
        Err(AccessFault::NoSuchSlot) => return Ok(PrimResult::Fail),
        Err(f) => return Ok(fault(interp, heap, process, call, f)),
    };
    let len = interp.logical_len(heap, receiver).min(bytes.len()) as i64;
    if start < 1 || stop < start - 1 || stop > len || start > len + 1 {
        return Ok(PrimResult::Fail);
    }
    let slice = bytes[(start - 1) as usize..stop as usize].to_vec();
    Ok(PrimResult::Return(interp.new_byte_value(
        heap,
        process,
        well_known_classes::BYTE_ARRAY,
        &slice,
    )?))
}

#[cfg(test)]
mod tests {
    use super::{char_at, char_count, lossy_chars};

    /// Byte strings covering ASCII, multi-byte characters before, after and around an index,
    /// and invalid sequences (each one U+FFFD under `from_utf8_lossy`).
    fn samples() -> Vec<Vec<u8>> {
        let mut long = b"keptmissed".repeat(1638);
        long.extend_from_slice("a marker \u{2192} for contents".as_bytes());
        vec![
            Vec::new(),
            b"a".to_vec(),
            b"one two\r3".to_vec(),
            "h\u{e9}llo w\u{f6}rld".as_bytes().to_vec(),
            "\u{2192} at the start".as_bytes().to_vec(),
            "ends with \u{fc}".as_bytes().to_vec(),
            "\u{1d11e} and \u{65e5}\u{672c}".as_bytes().to_vec(),
            vec![b'a', 0xFF, b'b', 0xC3, b'c', 0xE2, 0x86, b'd', 0x80, 0x80],
            vec![0xF0, 0x9D, 0x84],
            long,
        ]
    }

    #[test]
    fn characters_are_read_as_from_utf8_lossy_reads_them() {
        for bytes in samples() {
            let expected: Vec<char> = String::from_utf8_lossy(&bytes).chars().collect();
            assert_eq!(
                lossy_chars(&bytes).collect::<Vec<_>>(),
                expected,
                "{bytes:?}"
            );
            assert_eq!(char_count(&bytes, false), expected.len(), "{bytes:?}");
            for (i, c) in expected.iter().enumerate() {
                assert_eq!(char_at(&bytes, i, false), Some(*c), "{bytes:?} at {i}");
            }
            assert_eq!(char_at(&bytes, expected.len(), false), None, "{bytes:?}");
            assert_eq!(char_at(&bytes, usize::MAX, false), None, "{bytes:?}");
        }
    }

    #[test]
    fn ascii_characters_are_read_without_decoding_the_rest() {
        // The bytes after an ASCII index are not looked at: invalid UTF-8 there does not change
        // what `at:` answers before it, and the count of an ASCII string is its length.
        let mut bytes = b"abc".repeat(10_000);
        assert_eq!(char_count(&bytes, false), 30_000);
        bytes.push(0xFF);
        assert_eq!(char_at(&bytes, 29_999, false), Some('c'));
        assert_eq!(
            char_at(&bytes, 30_000, false),
            Some(char::REPLACEMENT_CHARACTER)
        );
        assert_eq!(char_count(&bytes, false), 30_001);
    }

    #[test]
    fn a_value_of_the_ascii_kind_answers_what_the_decoding_answers() {
        // ADR-021 E.4 b: the kind's O(1) path and the word-at-a-time path agree on every byte
        // string the kind is set on — completion sets it only when every byte is below 0x80.
        let mut long = b"keptmissed".repeat(1638);
        long.extend_from_slice(b"\x00\x7F end");
        for bytes in [Vec::new(), b"a".to_vec(), b"one two\r3".to_vec(), long] {
            assert!(bytes.is_ascii());
            assert_eq!(char_count(&bytes, true), char_count(&bytes, false));
            for i in 0..bytes.len() {
                assert_eq!(
                    char_at(&bytes, i, true),
                    char_at(&bytes, i, false),
                    "at {i}"
                );
            }
            assert_eq!(char_at(&bytes, bytes.len(), true), None);
            assert_eq!(char_at(&bytes, usize::MAX, true), None);
        }
    }
}
