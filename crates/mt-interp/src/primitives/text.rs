//! Characters, strings, symbols and bytes (`corpus/PRIMITIVES.md` "Text, symbols, bytes,
//! characters").

use mt_authority::{
    Access, AccessFault, Denied, Trusted, read_bytes, resolve, write_byte_trusted,
    write_slot_resolving,
};
use mt_core::Tag;
use mt_heap::AllocRequest;

use crate::placeholders::string_builder_object as sb;
use crate::runtime::{rt_bytes, rt_slot};
use mt_core::Oop;
use mt_core::layout::well_known_classes;
use mt_heap::Heap;
use mt_process::Process;

use super::{PrimCall, PrimResult, fault, int_arg};
use crate::runtime::small;
use crate::{Interpreter, VmError};

type Out = Result<PrimResult, VmError>;

/// The bytes of `oop` read with the process's authority, or the fault.
fn app_bytes(
    interp: &mut Interpreter,
    heap: &Heap,
    process: &mut Process,
    oop: Oop,
) -> Result<Vec<u8>, AccessFault> {
    for _ in 0..2 {
        match read_bytes(&interp.authority, &mut process.authority, heap, oop) {
            Ok(b) => return Ok(b.to_vec()),
            Err(Denied::Retry) => continue,
            Err(Denied::Fault(f)) => return Err(f),
        }
    }
    Err(AccessFault::Ownership)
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

/// `String >> at:` (1-based character index into UTF-8).
pub fn string_at(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let Some(index) = int_arg(call, process, 0) else {
        return Ok(PrimResult::Fail);
    };
    let bytes = match app_bytes(interp, heap, process, call.receiver(process)) {
        Ok(b) => b,
        Err(AccessFault::NoSuchSlot) => return Ok(PrimResult::Fail),
        Err(f) => return Ok(fault(interp, heap, process, call, f)),
    };
    if index < 1 {
        return Ok(PrimResult::Fail);
    }
    let text = String::from_utf8_lossy(&bytes);
    Ok(
        match text
            .chars()
            .nth(index as usize - 1)
            .and_then(|c| Oop::character(u32::from(c)))
        {
            Some(c) => PrimResult::Return(c),
            None => PrimResult::Fail,
        },
    )
}

/// `String >> size` (characters).
pub fn string_size(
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
    Ok(PrimResult::Return(small(
        String::from_utf8_lossy(&bytes).chars().count() as i64,
    )))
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
fn append_to_builder(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
    bytes: &[u8],
    chars: i64,
) -> Result<Option<PrimResult>, VmError> {
    let builder = call.receiver(process);
    if !builder.is_reference()
        || !heap.format(builder).holds_oops()
        || heap.len(builder) <= sb::PLACEHOLDER_CHARACTER_COUNT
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
    if let Err(f) = resolve(
        &interp.authority,
        &mut process.authority,
        tag,
        Access::Write,
    ) {
        return Ok(Some(fault(interp, heap, process, call, f)));
    }
    // The builder is authorized (Write includes Read): its slots are read directly.
    let buffer = rt_slot(heap, builder, sb::PLACEHOLDER_BUFFER)?;
    let Some(count) = rt_slot(heap, builder, sb::PLACEHOLDER_BYTE_COUNT)?.small_integer_value()
    else {
        return Ok(Some(PrimResult::Fail));
    };
    let Some(chars_before) =
        rt_slot(heap, builder, sb::PLACEHOLDER_CHARACTER_COUNT)?.small_integer_value()
    else {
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
    if let Err(f) = resolve(
        &interp.authority,
        &mut process.authority,
        heap.tag(buffer),
        if grow { Access::Read } else { Access::Write },
    ) {
        return Ok(Some(fault(interp, heap, process, call, f)));
    }
    if grow {
        let new_len = (capacity * 2).max(count + bytes.len()).max(16);
        let class = heap.class_index(buffer);
        let tag = interp.alloc_tag(process);
        let grown = interp.alloc(
            heap,
            process,
            AllocRequest::bytes(class, new_len).with_tag(tag),
        )?;
        // The allocation was a GC point: re-read the builder and its (authorized) old buffer.
        let builder = call.receiver(process);
        let old = rt_slot(heap, builder, sb::PLACEHOLDER_BUFFER)?;
        let kept = rt_bytes(heap, old)?[..count].to_vec();
        for (i, b) in kept.iter().enumerate() {
            write_byte_trusted(heap, grown, i, *b, Trusted::primitive())
                .map_err(|_| VmError::Layout("buffer copy"))?;
        }
        if let Err(f) = write_slot_resolving(
            &interp.authority,
            &mut process.authority,
            heap,
            builder,
            sb::PLACEHOLDER_BUFFER,
            grown,
        ) {
            return Ok(Some(fault(interp, heap, process, call, f)));
        }
    }
    let builder = call.receiver(process);
    let buffer = rt_slot(heap, builder, sb::PLACEHOLDER_BUFFER)?;
    for (i, b) in bytes.iter().enumerate() {
        write_byte_trusted(heap, buffer, count + i, *b, Trusted::primitive())
            .map_err(|_| VmError::Layout("buffer append"))?;
    }
    for (slot, value) in [
        (
            sb::PLACEHOLDER_BYTE_COUNT,
            small((count + bytes.len()) as i64),
        ),
        (sb::PLACEHOLDER_CHARACTER_COUNT, small(chars_before + chars)),
    ] {
        write_slot_resolving(
            &interp.authority,
            &mut process.authority,
            heap,
            builder,
            slot,
            value,
        )
        .map_err(|_| VmError::Layout("builder counts"))?;
    }
    interp.epoch_store_hook(0);
    Ok(None)
}

/// `StringBuilder >> nextPut: aCharacter`: appends the UTF-8 bytes of the character.
pub fn string_builder_next_put(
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
    if let Some(r) = append_to_builder(interp, heap, process, call, encoded.as_bytes(), 1)? {
        return Ok(r);
    }
    Ok(PrimResult::Return(character))
}

/// `StringBuilder >> nextPutAll: aString` (a String or Symbol).
pub fn string_builder_next_put_all(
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
    let chars = String::from_utf8_lossy(&bytes).chars().count() as i64;
    if let Some(r) = append_to_builder(interp, heap, process, call, &bytes, chars)? {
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
