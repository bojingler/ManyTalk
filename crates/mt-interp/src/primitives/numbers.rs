//! SmallInteger arithmetic and comparison with the `BigIntegerOps` fallback
//! (`corpus/PRIMITIVES.md` "Numbers").

use mt_core::Oop;
use mt_core::layout::well_known_classes;
use mt_heap::{Heap, Roots};
use mt_process::Process;

use super::{PrimCall, PrimResult};
use crate::exec::{floor_div, floor_mod};
use crate::runtime::{rt_bytes, small};
use crate::traits::{AllocContext, CompareOp, IntegerOp, StubBigIntegers};
use crate::{Interpreter, VmError};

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
    let alloc = AllocContext {
        worker: interp.worker,
        tag: interp.alloc_tag(process),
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
    Ok(match result {
        Some(v) => PrimResult::Return(v),
        None => PrimResult::Fail,
    })
}

/// Two root holders presented as one.
struct BothRoots<'a>(&'a mut [&'a mut dyn Roots; 2]);

impl Roots for BothRoots<'_> {
    fn trace(&mut self, visitor: &mut dyn FnMut(&mut Oop)) {
        for r in self.0.iter_mut() {
            r.trace(visitor);
        }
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
    if !is_integer(interp, heap, a) || !is_integer(interp, heap, b) {
        return Ok(PrimResult::Fail);
    }
    Ok(match interp.bigints.compare(heap, op, a, b) {
        Some(r) => PrimResult::Return(interp.boolean(r)),
        None => PrimResult::Fail,
    })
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
