//! Characters, strings, symbols and bytes (`corpus/PRIMITIVES.md` "Text, symbols, bytes,
//! characters").

use mt_authority::{AccessFault, Denied, read_bytes};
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
    let len = bytes.len() as i64;
    if start < 1 || stop < start - 1 || stop > len || start > len + 1 {
        return Ok(PrimResult::Fail);
    }
    let slice = &bytes[(start - 1) as usize..stop as usize];
    let text = String::from_utf8_lossy(slice).into_owned();
    Ok(PrimResult::Return(interp.new_string(heap, process, &text)?))
}
