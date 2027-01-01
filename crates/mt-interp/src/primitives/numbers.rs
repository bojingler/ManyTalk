//! SmallInteger arithmetic and comparison with the `BigIntegerOps` fallback
//! (`corpus/PRIMITIVES.md` "Numbers").

use mt_core::layout::well_known_classes;
use mt_core::{Format, Oop};
use mt_heap::{Heap, Roots, Visit};
use mt_process::Process;

use super::{PrimCall, PrimResult};
use crate::exec::{floor_div, floor_mod};
use crate::runtime::{rt_bytes, small};
use crate::traits::{AllocContext, CompareOp, IntegerOp, StubBigIntegers};
use crate::{Interpreter, VmError};
use mt_values::{Integer, Values};

type Out = Result<PrimResult, VmError>;

fn integer_op(selector: &[u8]) -> Option<IntegerOp> {
    Some(match selector {
        b"+" => IntegerOp::Add,
        b"-" => IntegerOp::Sub,
        b"*" => IntegerOp::Mul,
        b"//" => IntegerOp::FloorDiv,
        b"\\\\" => IntegerOp::FloorMod,
        b"quo:" => IntegerOp::Quo,
        b"rem:" => IntegerOp::Rem,
        b"bitAnd:" => IntegerOp::BitAnd,
        b"bitOr:" => IntegerOp::BitOr,
        b"bitXor:" => IntegerOp::BitXor,
        b"bitShift:" => IntegerOp::BitShift,
        _ => return None,
    })
}

fn compare_op(selector: &[u8]) -> Option<CompareOp> {
    Some(match selector {
        b"<" => CompareOp::Less,
        b">" => CompareOp::Greater,
        b"<=" => CompareOp::LessOrEqual,
        b">=" => CompareOp::GreaterOrEqual,
        _ => return None,
    })
}

/// The SmallInteger result of `x op y`, `None` on overflow or division by zero.
pub(crate) fn small_arithmetic(op: IntegerOp, x: i64, y: i64) -> Option<i64> {
    let r = match op {
        IntegerOp::Add => x.checked_add(y)?,
        IntegerOp::Sub => x.checked_sub(y)?,
        IntegerOp::Mul => x.checked_mul(y)?,
        IntegerOp::FloorDiv => floor_div(x, y)?,
        IntegerOp::FloorMod => {
            if y == 0 {
                return None;
            }
            floor_mod(x, y)
        }
        IntegerOp::Quo => x.checked_div(y)?,
        IntegerOp::Rem => x.checked_rem(y)?,
        IntegerOp::BitAnd => x & y,
        IntegerOp::BitOr => x | y,
        IntegerOp::BitXor => x ^ y,
        IntegerOp::BitShift => {
            if y >= 0 {
                if y >= 63 {
                    if x == 0 { 0 } else { return None }
                } else {
                    let shifted = x.checked_shl(y as u32)?;
                    if shifted >> y != x {
                        return None;
                    }
                    shifted
                }
            } else {
                x >> (-y).min(63)
            }
        }
    };
    Oop::fits_small_integer(r).then_some(r)
}

fn is_integer(interp: &Interpreter, heap: &Heap, oop: Oop) -> bool {
    oop.is_small_integer()
        || interp.is_instance_of_well_known(heap, oop, well_known_classes::LARGE_INTEGER)
}

/// The bytes of two operands that [`is_integer`] takes for Integers, which an operation copies.
fn lengths(heap: &Heap, a: Oop, b: Oop) -> usize {
    let length = |integer: Oop| {
        if integer.is_reference() {
            heap.len(integer)
        } else {
            0
        }
    };
    length(a) + length(b)
}

/// How many times the length of its operands an operation holds beside the heap at its most, its answer
/// included ([`mt_values::has_memory_for`]): measured over operands of every relation of lengths.
mod holds {
    use super::IntegerOp;

    /// `integerArithmetic`: the operands, the answer and its encoding in two steps; the bit operations take
    /// their operands in two's complement too. A shift to the left by less than the receiver's length has an
    /// answer of twice that length.
    pub(super) fn arithmetic(op: IntegerOp) -> usize {
        match op {
            IntegerOp::BitShift => 7,
            IntegerOp::BitAnd | IntegerOp::BitOr | IntegerOp::BitXor => 5,
            _ => 4,
        }
    }

    /// `integerCompare` of two Integers.
    pub(super) const COMPARE: usize = 1;
    /// A comparison across the kinds of numbers, by exact value.
    pub(super) const DOMAIN_COMPARE: usize = 3;
    /// `integerAsFloat`.
    pub(super) const INTEGER_AS_FLOAT: usize = 2;
    /// `numberAsFloat`.
    pub(super) const NUMBER_AS_FLOAT: usize = 6;
}

/// `Integer >> + - * // \\ quo: rem: bitAnd: bitOr: bitXor: bitShift:`.
pub fn integer_arithmetic(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let (a, b) = (call.receiver(process), call.arg(process, 0));
    let Some(op) = integer_op(rt_bytes(heap, call.selector(interp))?) else {
        return Ok(PrimResult::Fail);
    };
    if let (Some(x), Some(y)) = (a.small_integer_value(), b.small_integer_value()) {
        if y == 0
            && matches!(
                op,
                IntegerOp::FloorDiv | IntegerOp::FloorMod | IntegerOp::Quo | IntegerOp::Rem
            )
        {
            return Ok(PrimResult::Fail);
        }
        if let Some(r) = small_arithmetic(op, x, y) {
            return Ok(PrimResult::Return(small(r)));
        }
    }
    if !is_integer(interp, heap, a) || !is_integer(interp, heap, b) {
        return Ok(PrimResult::Fail);
    }
    // A product is as long as both together but for a byte or two. The heap is asked for that much first,
    // since a product of long numbers takes hours.
    let has_room = op != IntegerOp::Mul
        || (heap.could_hold_bytes(lengths(heap, a, b).saturating_sub(2))).is_ok();
    let has_memory =
        has_room && mt_values::has_memory_for(lengths(heap, a, b), holds::arithmetic(op));
    let shifted = (has_memory && op == IntegerOp::BitShift)
        .then(|| shift_left(interp, heap, process, a, b))
        .flatten();
    let result = match shifted {
        _ if !has_memory => None,
        Some(shifted) => shifted.ok(),
        None => large_arithmetic(interp, heap, process, op, a, b)?,
    };
    match result {
        Some(v) => Ok(PrimResult::Return(v)),
        // The method's body signals a failure, for a zero divisor or a shift out of range, and for
        // no room too.
        None => without_room(heap, process),
    }
}

/// The end of a primitive that has no room for its answer or for its copies: it fails, and the method's body
/// signals. Beside a live attempt, whose rewind point may hold the room, the signal would stand; so it
/// counts as an error there and goes back to the send (ADR-022 C.8 as amended). Met again without
/// one, it is the failure it always was.
///
/// Where the limit of the run refused the answer (`Transaction allocationLimit:during:`), the body does not
/// run: nothing in the attempt may handle that.
fn without_room(heap: &Heap, process: &Process) -> Out {
    if heap.refused_by_run_limit() {
        return Err(VmError::AllocationLimit);
    }
    if Interpreter::level0_error_goes_back(process) {
        return Err(no_room(heap));
    }
    Ok(PrimResult::Fail)
}

fn no_room(heap: &Heap) -> VmError {
    VmError::Allocation(mt_heap::AllocError::OutOfMemory {
        requested_words: 0,
        capacity_words: heap.capacity_words(),
    })
}

/// `a op b` by the session's big integers; `None` where they decline it, or where the heap has no room for the
/// answer.
fn large_arithmetic(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    op: IntegerOp,
    a: Oop,
    b: Oop,
) -> Result<Option<Oop>, VmError> {
    // A large integer is a value completed at once, never fresh storage (ADR-018 C.2).
    let alloc = AllocContext {
        worker: interp.worker,
        tag: interp.runtime_tag(process)?,
    };
    // Hand the interpreter's own roots to the implementation as well: take the box out so that
    // `interp` can be a root while it runs.
    let big = std::mem::replace(&mut interp.bigints, Box::new(StubBigIntegers));
    let result = {
        let mut roots: [&mut dyn Roots; 2] = [process, interp];
        let mut both = BothRoots(&mut roots);
        big.arithmetic(heap, &mut both, alloc, op, a, b)
    };
    interp.bigints = big;
    Ok(result)
}

/// `a bitShift: b` to the left ([`Values::alloc_shifted`]): a short number can ask for an answer of any
/// length, so the heap is asked for it before it is built. A refusal is the answer of the heap; the method's
/// body signals it, as for any other selector. `None` for a shift to the right, whose answer is no longer
/// than `a`, and for one beyond what any representation could hold.
fn shift_left(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    a: Oop,
    b: Oop,
) -> Option<Result<Oop, mt_heap::AllocError>> {
    let values = interp.numeric_values(heap)?;
    let value = values.integer_of(heap, a)?;
    let count = mt_values::shift_count(&values.integer_of(heap, b)?)?;
    let bits = u64::try_from(count).ok()?;
    let worker = interp.worker;
    let mut roots: [&mut dyn Roots; 2] = [process, interp];
    let mut both = BothRoots(&mut roots);
    Some(values.alloc_shifted(heap, worker, &mut both, &value, bits))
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

/// `Integer >> < > <= >=`.
pub fn integer_compare(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let (a, b) = (call.receiver(process), call.arg(process, 0));
    let Some(op) = compare_op(rt_bytes(heap, call.selector(interp))?) else {
        return Ok(PrimResult::Fail);
    };
    if let (Some(x), Some(y)) = (a.small_integer_value(), b.small_integer_value()) {
        let r = match op {
            CompareOp::Less => x < y,
            CompareOp::Greater => x > y,
            CompareOp::LessOrEqual => x <= y,
            CompareOp::GreaterOrEqual => x >= y,
        };
        return Ok(PrimResult::Return(interp.boolean(r)));
    }
    if is_integer(interp, heap, a) && is_integer(interp, heap, b) {
        if !mt_values::has_memory_for(lengths(heap, a, b), holds::COMPARE) {
            return without_room(heap, process);
        }
        return Ok(match interp.bigints.compare(heap, op, a, b) {
            Some(r) => PrimResult::Return(interp.boolean(r)),
            None => PrimResult::Fail,
        });
    }
    // A Fraction or Float argument: the total order of the numeric domain (§1.8.4).
    domain_compare(interp, heap, op, a, b)
}

/// `a op b` in the total order of the numeric domain (§1.8.4): exact for finite numbers, the
/// infinities around them, every NaN above every other number and equal to every NaN. Fails
/// when either operand is no number, so the method body decides. Where the system has no memory for the
/// copies of long ones that is an allocation without room: the body would compare with the
/// nearest Float, and might answer what is not so.
fn domain_compare(interp: &Interpreter, heap: &Heap, op: CompareOp, a: Oop, b: Oop) -> Out {
    let Some(values) = interp.numeric_values(heap) else {
        return Ok(PrimResult::Fail);
    };
    let length = values.number_length(heap, a) + values.number_length(heap, b);
    if !mt_values::has_memory_for(length, holds::DOMAIN_COMPARE) {
        return Err(no_room(heap));
    }
    let (Some(x), Some(y)) = (values.number_of(heap, a), values.number_of(heap, b)) else {
        return Ok(PrimResult::Fail);
    };
    let ordering = mt_values::numeric_compare(&x, &y);
    let r = match op {
        CompareOp::Less => ordering.is_lt(),
        CompareOp::Greater => ordering.is_gt(),
        CompareOp::LessOrEqual => ordering.is_le(),
        CompareOp::GreaterOrEqual => ordering.is_ge(),
    };
    Ok(PrimResult::Return(interp.boolean(r)))
}

/// `Fraction >> < > <= >=` (and any number against any number): the total order of the numeric
/// domain (§1.8.4), exact across representations.
pub fn number_compare(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let (a, b) = (call.receiver(process), call.arg(process, 0));
    let Some(op) = compare_op(rt_bytes(heap, call.selector(interp))?) else {
        return Ok(PrimResult::Fail);
    };
    domain_compare(interp, heap, op, a, b)
}

/// `SmallInteger class >> maxVal`.
pub fn small_integer_max_val(
    _: &mut Interpreter,
    _: &mut Heap,
    _: &mut Process,
    _: &PrimCall,
) -> Out {
    Ok(PrimResult::Return(small(Oop::SMALL_INTEGER_MAX)))
}

/// The `mt_values` view, or a failing primitive when the image lacks a privileged class.
fn values(interp: &Interpreter, heap: &Heap) -> Option<Values> {
    interp.numeric_values(heap)
}

fn float_of(interp: &Interpreter, heap: &Heap, oop: Oop) -> Option<f64> {
    values(interp, heap)?.float_of(heap, oop)
}

/// Allocates a completed Float with the process and the interpreter as roots.
pub(super) fn alloc_float(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    value: f64,
) -> Result<Oop, VmError> {
    let values = interp
        .numeric_values(heap)
        .ok_or(VmError::MissingClass("Float"))?;
    let worker = interp.worker;
    let mut roots: [&mut dyn Roots; 2] = [process, interp];
    let mut both = BothRoots(&mut roots);
    values
        .alloc_float(heap, worker, &mut both, value)
        .map_err(VmError::from)
}

/// Allocates an Integer (a SmallInteger when it fits).
pub(super) fn alloc_integer(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    value: &Integer,
) -> Result<Oop, VmError> {
    let values = interp
        .numeric_values(heap)
        .ok_or(VmError::MissingClass("LargeInteger"))?;
    let worker = interp.worker;
    let mut roots: [&mut dyn Roots; 2] = [process, interp];
    let mut both = BothRoots(&mut roots);
    values
        .alloc_integer(heap, worker, &mut both, value)
        .map_err(VmError::from)
}

/// `Integer >> asFloat`: the nearest binary64 (round to nearest even), ±infinity out of range.
pub fn integer_as_float(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let receiver = call.receiver(process);
    let Some(values) = values(interp, heap) else {
        return Ok(PrimResult::Fail);
    };
    if !mt_values::has_memory_for(
        values.number_length(heap, receiver),
        holds::INTEGER_AS_FLOAT,
    ) {
        return without_room(heap, process);
    }
    let Some(i) = values.integer_of(heap, receiver) else {
        return Ok(PrimResult::Fail);
    };
    let f = mt_values::integer_as_float(&i);
    Ok(PrimResult::Return(alloc_float(interp, heap, process, f)?))
}

/// `Fraction >> asFloat`, `ScaledDecimal >> asFloat`: the nearest Float to the exact value, rounded
/// once, whatever the size of its parts.
pub fn number_as_float(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let receiver = call.receiver(process);
    let Some(values) = values(interp, heap) else {
        return Ok(PrimResult::Fail);
    };
    if !mt_values::has_memory_for(values.number_length(heap, receiver), holds::NUMBER_AS_FLOAT) {
        return without_room(heap, process);
    }
    let Some(n) = values.number_of(heap, receiver) else {
        return Ok(PrimResult::Fail);
    };
    Ok(PrimResult::Return(alloc_float(
        interp,
        heap,
        process,
        n.to_f64(),
    )?))
}

/// `Float >> + - * /` with a Float argument (IEEE 754 binary64; `/` by zero answers an infinity
/// or NaN).
pub fn float_arithmetic(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let (Some(x), Some(y)) = (
        float_of(interp, heap, call.receiver(process)),
        float_of(interp, heap, call.arg(process, 0)),
    ) else {
        return Ok(PrimResult::Fail);
    };
    let r = match rt_bytes(heap, call.selector(interp))? {
        b"+" => x + y,
        b"-" => x - y,
        b"*" => x * y,
        b"/" => x / y,
        _ => return Ok(PrimResult::Fail),
    };
    Ok(PrimResult::Return(alloc_float(interp, heap, process, r)?))
}

/// `Float >> < > <= >=` against any number: the total order of the numeric domain (§1.8.4),
/// exact across representations, every NaN above every other number. `Float >> ieeeEquals:
/// ieeeLessThan: ieeeLessOrEqual:` with a Float argument: IEEE 754, a comparison involving a NaN
/// false and `-0.0` equal to `0.0` (§1.5); another argument fails, and the body converts it.
pub fn float_compare(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let (a, b) = (call.receiver(process), call.arg(process, 0));
    let selector = rt_bytes(heap, call.selector(interp))?;
    if let Some(op) = compare_op(selector) {
        return domain_compare(interp, heap, op, a, b);
    }
    let (Some(x), Some(y)) = (float_of(interp, heap, a), float_of(interp, heap, b)) else {
        return Ok(PrimResult::Fail);
    };
    let r = match selector {
        b"ieeeEquals:" => mt_values::ieee_equal(x, y),
        b"ieeeLessThan:" => x < y,
        b"ieeeLessOrEqual:" => x <= y,
        _ => return Ok(PrimResult::Fail),
    };
    Ok(PrimResult::Return(interp.boolean(r)))
}

/// `Float >> sqrt exp ln sin cos arcTan`, and since slice WS-L1a `tan arcSin arcCos log` (`log`
/// the decimal logarithm, as Pharo's and VisualWorks'), NaN for domain errors.
pub fn float_function(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let Some(x) = float_of(interp, heap, call.receiver(process)) else {
        return Ok(PrimResult::Fail);
    };
    let r = match rt_bytes(heap, call.selector(interp))? {
        b"sqrt" => x.sqrt(),
        b"exp" => x.exp(),
        b"ln" => x.ln(),
        b"sin" => x.sin(),
        b"cos" => x.cos(),
        b"arcTan" => x.atan(),
        b"tan" => x.tan(),
        b"arcSin" => x.asin(),
        b"arcCos" => x.acos(),
        b"log" => x.log10(),
        _ => return Ok(PrimResult::Fail),
    };
    Ok(PrimResult::Return(alloc_float(interp, heap, process, r)?))
}

/// `Float >> truncated`: the Integer part toward zero (fails for NaN and the infinities).
pub fn float_truncated(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let Some(x) = float_of(interp, heap, call.receiver(process)) else {
        return Ok(PrimResult::Fail);
    };
    let Some(i) = mt_values::float_truncated(x) else {
        return Ok(PrimResult::Fail);
    };
    Ok(PrimResult::Return(alloc_integer(
        interp, heap, process, &i,
    )?))
}

/// `Float >> shortestPrintString`.
pub fn float_print_string(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let Some(x) = float_of(interp, heap, call.receiver(process)) else {
        return Ok(PrimResult::Fail);
    };
    let text = mt_values::float_print_string(x);
    Ok(PrimResult::Return(interp.new_string(heap, process, &text)?))
}

/// `Float >> ieeeBytes` (ADR-T01 E.2, F row H9; TESSERA's decision T12; slice
/// tessera-hood-tx-float): the receiver's eight IEEE 754 binary64 bytes, most significant first,
/// as a fresh completed `ByteArray` ([`mt_values::float_ieee_bytes`]) — TESSERA's float item,
/// CBOR's binary64. A Float holds the canonical NaN for every NaN, whose bytes are
/// `7ff8000000000000`. Pure; fails for a receiver that is no Float.
pub fn float_ieee_bytes(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let Some(x) = float_of(interp, heap, call.receiver(process)) else {
        return Ok(PrimResult::Fail);
    };
    let bytes = mt_values::float_ieee_bytes(x);
    Ok(PrimResult::Return(interp.new_byte_value(
        heap,
        process,
        well_known_classes::BYTE_ARRAY,
        &bytes,
    )?))
}

/// `Float class >> fromIeeeBytes: aByteArray` (ADR-T01 E.2, F row H9; T12): the Float whose
/// IEEE 754 binary64 bytes, most significant first, the argument holds
/// ([`mt_values::float_from_ieee_bytes`]; the bytes of any NaN build the canonical NaN). The
/// argument is a completed `ByteArray` — a value, immutable storage every execution reads with a
/// plain load (ADR-019 C.9), as `float_of` reads a Float — of exactly eight bytes; anything else
/// fails into the method body before any effect. The receiver is not read. Pure.
pub fn float_from_ieee_bytes(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    if call.arity != 1 {
        return Ok(PrimResult::Fail);
    }
    let argument = call.arg(process, 0);
    if !interp.is_instance_of_well_known(heap, argument, well_known_classes::BYTE_ARRAY)
        || heap.format(argument) != Format::Bytes
        || !heap.is_completed(argument)
    {
        return Ok(PrimResult::Fail);
    }
    let Ok(bytes) = <[u8; 8]>::try_from(heap.bytes(argument)) else {
        return Ok(PrimResult::Fail);
    };
    let value = mt_values::float_from_ieee_bytes(bytes);
    Ok(PrimResult::Return(alloc_float(
        interp, heap, process, value,
    )?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_arithmetic_follows_smalltalk_rounding_and_overflows_to_none() {
        assert_eq!(small_arithmetic(IntegerOp::FloorDiv, -7, 2), Some(-4));
        assert_eq!(small_arithmetic(IntegerOp::FloorMod, -7, 2), Some(1));
        assert_eq!(small_arithmetic(IntegerOp::FloorMod, 7, -2), Some(-1));
        assert_eq!(small_arithmetic(IntegerOp::Quo, -7, 2), Some(-3));
        assert_eq!(small_arithmetic(IntegerOp::Rem, -7, 2), Some(-1));
        assert_eq!(small_arithmetic(IntegerOp::FloorDiv, 1, 0), None);
        assert_eq!(small_arithmetic(IntegerOp::BitShift, 1, 10), Some(1024));
        assert_eq!(small_arithmetic(IntegerOp::BitShift, -1024, -3), Some(-128));
        assert_eq!(small_arithmetic(IntegerOp::BitShift, 1, 62), None);
        assert_eq!(small_arithmetic(IntegerOp::BitShift, 0, 100), Some(0));
        assert_eq!(small_arithmetic(IntegerOp::BitShift, 1, 100), None);
        assert_eq!(
            small_arithmetic(IntegerOp::Mul, Oop::SMALL_INTEGER_MAX, 2),
            None
        );
        assert_eq!(
            small_arithmetic(IntegerOp::Add, Oop::SMALL_INTEGER_MAX, 1),
            None
        );
        assert_eq!(small_arithmetic(IntegerOp::BitAnd, 12, 10), Some(8));
        assert_eq!(small_arithmetic(IntegerOp::BitOr, 12, 10), Some(14));
        assert_eq!(small_arithmetic(IntegerOp::BitXor, 12, 10), Some(6));
        assert_eq!(integer_op(b"\\\\"), Some(IntegerOp::FloorMod));
        assert_eq!(integer_op(b"foo"), None);
        assert_eq!(compare_op(b">="), Some(CompareOp::GreaterOrEqual));
        assert_eq!(compare_op(b"="), None);
    }
}
