//! Stand-ins of remote objects (`corpus/PRIMITIVES.md` "Objects and reflection", the rows
//! `standInNew`, `standInOid` and `standInTimeline`; ADR-T01 B.1, D.1–D.4, F row H1; the
//! decision T10; slice tessera-hood-standin), and the maker of a resident with its OID's identity
//! hash (`residentNew`; ADR-T01 B.4).
//!
//! A **stand-in** is the form a remote object has outside its home: an object whose header names
//! the remote object's own class (`CLASS_INDEX`, a subclass of `RemoteObject`) and has H0's
//! `REMOTE` bit, identity branch, format `Bytes`, its body the OID (16 bytes) and the timeline (8
//! bytes, big-endian, `0 ≤ t < 2^64`; `mt_core::layout::stand_in`), its H1 the OID's hash and tag
//! 1, immutable contents — so that every process may read it and none write it. `standInNew` is
//! the one maker (`RemoteStandIn class >> privateFor:oid:timeline:`), `basicNew` never makes one; the
//! send path dispatches a stand-in's sends into the stand-ins' protocol and forwards the rest
//! (`crate::send`); the runtime's `==` compares two stand-ins by their bodies (`mt_values`).

use mt_authority::Plain;
use mt_core::layout::{stand_in, well_known_classes};
use mt_core::{Branch, Format, Oop};
use mt_heap::{AllocRequest, Heap, Roots, Visit};
use mt_process::Process;
use mt_values::Integer;

use super::{PrimCall, PrimResult};
use crate::{Interpreter, VmError};

type Out = Result<PrimResult, VmError>;

/// The deepest superclass chain `inherits_from_remote_object` follows (a chain is acyclic; the
/// bound only keeps a corrupt one from looping).
const MAX_CHAIN: usize = 256;

/// `RemoteStandIn class >> for: aClass oid: aByteArray timeline: anInteger` (ADR-T01 D.1): a
/// fresh stand-in of the remote object `aByteArray` names on timeline `anInteger`, of class
/// `aClass`. Its identity hash is the OID's last four bytes read as a big-endian unsigned Integer,
/// modulo 2^30 (TESSERA edition 18 R5.4, primitive 22's rule, which residents will use too). The
/// object is allocated in the process's home region, as an object the runtime makes for the
/// execution (ADR-018 C.2), and sealed: tag 1 from its completion on, never written again. Fails
/// into the method body, before any allocation, for a receiver that is not `RemoteStandIn`, a
/// class the class table does not record or that is not a strict subclass of `RemoteObject`
/// other than `RemoteStandIn`, an OID that is not a 16-byte `ByteArray`, and a timeline that is
/// not an Integer in `0 ≤ t < 2^64`.
pub fn stand_in_new(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let receiver = call.receiver(process);
    let (class, oid, timeline) = (
        call.arg(process, 0),
        call.arg(process, 1),
        call.arg(process, 2),
    );
    let (Some(protocol), Some(root)) = (
        interp.well_known_class(well_known_classes::REMOTE_STAND_IN),
        interp.well_known_class(well_known_classes::REMOTE_OBJECT),
    ) else {
        return Ok(PrimResult::Fail);
    };
    if interp.recorded_behavior_index(heap, receiver) != Some(protocol) {
        return Ok(PrimResult::Fail);
    }
    let Some(index) = interp.recorded_behavior_index(heap, class) else {
        return Ok(PrimResult::Fail);
    };
    if index == protocol || index == root || !inherits_from(interp, heap, class, root) {
        return Ok(PrimResult::Fail);
    }
    let Some(oid) = oid_bytes(interp, heap, oid) else {
        return Ok(PrimResult::Fail);
    };
    let Some(timeline) = timeline_value(interp, heap, timeline) else {
        return Ok(PrimResult::Fail);
    };
    let mut body = [0u8; stand_in::SIZE];
    body[stand_in::OID..stand_in::OID + stand_in::OID_SIZE].copy_from_slice(&oid);
    body[stand_in::TIMELINE..stand_in::SIZE].copy_from_slice(&timeline.to_be_bytes());
    let tag = interp.runtime_tag(process)?;
    let object = interp.alloc(
        heap,
        process,
        AllocRequest::bytes(index, stand_in::SIZE)
            .in_branch(Branch::Identity)
            .with_tag(tag)
            .for_runtime(),
    )?;
    heap.set_bytes(object, &body);
    heap.seal_stand_in(object, stand_in::oid_hash(&oid));
    Ok(PrimResult::Return(object))
}

/// `RemoteObject class >> privateNewWithOid: aByteArray` (ADR-T01 B.4): a fresh **resident**, an
/// instance of the receiver as `basicNew` makes one, whose identity hash is that of the OID
/// `aByteArray` (TESSERA edition 18 R5.4), as its stand-ins' is, in place of the one its allocation
/// drew. It is written before anybody can reach the object, so no object's hash ever changes once it
/// was seen (§2.2). The object is otherwise `basicNew`'s: it does not hold the OID, which its home's
/// table keeps. Fails into the method body, before any allocation, for a receiver that is not a
/// strict subclass of `RemoteObject` other than `RemoteStandIn`, for a class `basicNew` refuses, and
/// for an OID that is not a 16-byte `ByteArray`.
pub fn resident_new(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let (class, oid) = (call.receiver(process), call.arg(process, 0));
    let (Some(protocol), Some(root)) = (
        interp.well_known_class(well_known_classes::REMOTE_STAND_IN),
        interp.well_known_class(well_known_classes::REMOTE_OBJECT),
    ) else {
        return Ok(PrimResult::Fail);
    };
    let Some(index) = interp.recorded_behavior_index(heap, class) else {
        return Ok(PrimResult::Fail);
    };
    if index == protocol || index == root || !inherits_from(interp, heap, class, root) {
        return Ok(PrimResult::Fail);
    }
    let Some(oid) = oid_bytes(interp, heap, oid) else {
        return Ok(PrimResult::Fail);
    };
    let made = super::objects::basic_new::<Plain>(interp, heap, process, call)?;
    if let PrimResult::Return(object) = made {
        heap.set_fresh_hash(object, stand_in::oid_hash(&oid));
    }
    Ok(made)
}

/// `RemoteStandIn >> oid` (ADR-T01 D.3): a fresh `ByteArray` of the stand-in's 16 OID bytes.
/// Fails for a receiver that is not a stand-in.
pub fn stand_in_oid(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let Some(body) = body_of(heap, call.receiver(process)) else {
        return Ok(PrimResult::Fail);
    };
    let oid = &body[stand_in::OID..stand_in::OID + stand_in::OID_SIZE];
    let value = interp.new_byte_value(heap, process, well_known_classes::BYTE_ARRAY, oid)?;
    Ok(PrimResult::Return(value))
}

/// `RemoteStandIn >> timeline` (ADR-T01 D.3): the stand-in's timeline, an Integer in
/// `0 ≤ t < 2^64` (a LargeInteger from 2^62 on). Fails for a receiver that is not a stand-in.
pub fn stand_in_timeline(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let Some(body) = body_of(heap, call.receiver(process)) else {
        return Ok(PrimResult::Fail);
    };
    let mut bytes = [0u8; stand_in::TIMELINE_SIZE];
    bytes.copy_from_slice(&body[stand_in::TIMELINE..stand_in::SIZE]);
    let timeline = Integer::from_u64(u64::from_be_bytes(bytes));
    Ok(PrimResult::Return(alloc_integer(
        interp, heap, process, &timeline,
    )?))
}

/// The body of the stand-in `oop` (a copy, the caller may allocate), `None` for anything else.
fn body_of(heap: &Heap, oop: Oop) -> Option<[u8; stand_in::SIZE]> {
    if !heap.is_remote(oop) || heap.format(oop) != Format::Bytes {
        return None;
    }
    heap.bytes(oop).try_into().ok()
}

/// The 16 bytes of `oop` when it is a completed `ByteArray` of that size (every `ByteArray` is a
/// completed value, tag 1, which any process reads).
fn oid_bytes(interp: &Interpreter, heap: &Heap, oop: Oop) -> Option<[u8; stand_in::OID_SIZE]> {
    if !interp.is_instance_of_well_known(heap, oop, well_known_classes::BYTE_ARRAY)
        || heap.branch(oop) != Branch::Value
        || !heap.is_completed(oop)
        || heap.format(oop) != Format::Bytes
    {
        return None;
    }
    heap.bytes(oop).try_into().ok()
}

/// The timeline `oop` denotes when it is an Integer in `0 ≤ t < 2^64`.
fn timeline_value(interp: &Interpreter, heap: &Heap, oop: Oop) -> Option<u64> {
    let integer = interp.numeric_values(heap)?.integer_of(heap, oop)?;
    u64::try_from(integer.to_i128()?).ok()
}

/// Whether the class object `class` has `root`'s class among its superclasses.
fn inherits_from(interp: &Interpreter, heap: &Heap, class: Oop, root: mt_core::ClassIndex) -> bool {
    let Ok(root) = interp.class_object(heap, root) else {
        return false;
    };
    let mut at = class;
    for _ in 0..MAX_CHAIN {
        let Ok(superclass) =
            crate::runtime::rt_slot(heap, at, mt_core::layout::class_object::SUPERCLASS)
        else {
            return false;
        };
        if superclass == root {
            return true;
        }
        if superclass.is_null() || superclass == interp.nil {
            return false;
        }
        at = superclass;
    }
    false
}

/// Two root holders presented as one.
struct BothRoots<'a>(&'a mut [&'a mut dyn Roots; 2]);

impl Roots for BothRoots<'_> {
    fn trace(&mut self, visit: Visit, visitor: &mut dyn FnMut(&mut Oop)) {
        for r in self.0.iter_mut() {
            r.trace(visit, visitor);
        }
    }

    fn held(&mut self, see: &mut dyn FnMut(mt_heap::Held)) {
        self.0.iter_mut().for_each(|r| r.held(see));
    }

    fn recall(&mut self, nil: Oop, reaches: &mut dyn FnMut(mt_heap::Reached) -> bool) {
        self.0.iter_mut().for_each(|r| r.recall(nil, reaches));
    }
}

/// An Integer as an oop (a SmallInteger when it fits), the process and the interpreter rooted.
fn alloc_integer(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    value: &Integer,
) -> Result<Oop, VmError> {
    if let Some(small) = value.to_small_integer() {
        return Ok(small);
    }
    let values = interp
        .numeric_values(heap)
        .ok_or(VmError::MissingClass("LargeInteger"))?;
    let worker = interp.worker;
    let mut roots: [&mut dyn Roots; 2] = [process, interp];
    let mut both = BothRoots(&mut roots);
    values
        .alloc_integer(heap, worker, &mut both, value)
        .map_err(VmError::Allocation)
}
