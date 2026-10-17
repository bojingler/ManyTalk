//! Adapters from `mt-values` to the interpreter's pluggable semantics: [`ValuesAdapter`]
//! implements `mt_interp::ValueSemantics`, [`BigIntegerAdapter`] implements
//! `mt_interp::BigIntegerOps`. Both share one `mt_values::Values` (the image's restored
//! value-domain state) with the host.

use std::cell::RefCell;
use std::cmp::Ordering;
use std::rc::Rc;

use mt_core::Oop;
use mt_heap::{Heap, Roots};
use mt_interp::{
    AllocContext, BigIntegerOps, CompareOp, CompletionFailure, IntegerOp, ValueSemantics,
};
use mt_values::{Values, integer_arithmetic, integer_compare};

/// Value semantics over `mt-values` (§1.1, §1.7–1.10).
pub struct ValuesAdapter(pub Rc<RefCell<Values>>);

/// Maps `mt-values`' completion errors onto the interpreter's two failure kinds: an object
/// that is not construction storage, or storage whose contents are not admissible.
fn failure(error: mt_values::CompletionError) -> CompletionFailure {
    use mt_values::CompletionError as E;
    match error {
        E::NotAHeapObject | E::NotValueBranch | E::AlreadyCompleted => {
            CompletionFailure::NotConstructionStorage
        }
        _ => CompletionFailure::Invalid,
    }
}

impl ValueSemantics for ValuesAdapter {
    fn semantic_equal(&self, heap: &Heap, a: Oop, b: Oop) -> bool {
        self.0.borrow().semantic_equal(heap, a, b)
    }

    fn semantic_hash(&self, heap: &Heap, value: Oop) -> u32 {
        self.0.borrow().semantic_hash(heap, value)
    }

    fn complete(&self, heap: &mut Heap, value: Oop) -> Result<(), CompletionFailure> {
        self.0.borrow().complete(heap, value).map_err(failure)
    }

    fn complete_bytes(&self, heap: &mut Heap, value: Oop) -> Result<(), CompletionFailure> {
        self.0.borrow().complete_bytes(heap, value).map_err(failure)
    }
}

/// Arbitrary-precision Integer arithmetic over `mt-values` (`integerArithmetic`,
/// `integerCompare`).
pub struct BigIntegerAdapter(pub Rc<RefCell<Values>>);

/// The two `IntegerOp` enums name the same operations.
fn map_op(op: IntegerOp) -> mt_values::IntegerOp {
    use mt_values::IntegerOp as V;
    match op {
        IntegerOp::Add => V::Add,
        IntegerOp::Sub => V::Sub,
        IntegerOp::Mul => V::Mul,
        IntegerOp::FloorDiv => V::FloorDiv,
        IntegerOp::FloorMod => V::FloorMod,
        IntegerOp::Quo => V::Quo,
        IntegerOp::Rem => V::Rem,
        IntegerOp::BitAnd => V::BitAnd,
        IntegerOp::BitOr => V::BitOr,
        IntegerOp::BitXor => V::BitXor,
        IntegerOp::BitShift => V::BitShift,
    }
}

impl BigIntegerOps for BigIntegerAdapter {
    fn arithmetic(
        &self,
        heap: &mut Heap,
        roots: &mut dyn Roots,
        alloc: AllocContext,
        op: IntegerOp,
        a: Oop,
        b: Oop,
    ) -> Option<Oop> {
        let values = self.0.borrow();
        let a = values.integer_of(heap, a)?;
        let b = values.integer_of(heap, b)?;
        let result = integer_arithmetic(map_op(op), &a, &b).ok()?;
        values
            .alloc_integer(heap, alloc.worker, roots, &result)
            .ok()
    }

    fn compare(&self, heap: &Heap, op: CompareOp, a: Oop, b: Oop) -> Option<bool> {
        let values = self.0.borrow();
        let a = values.integer_of(heap, a)?;
        let b = values.integer_of(heap, b)?;
        let ordering = integer_compare(&a, &b);
        Some(match op {
            CompareOp::Less => ordering == Ordering::Less,
            CompareOp::Greater => ordering == Ordering::Greater,
            CompareOp::LessOrEqual => ordering != Ordering::Greater,
            CompareOp::GreaterOrEqual => ordering != Ordering::Less,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn completion_failures_map_by_kind() {
        use mt_values::CompletionError as E;
        assert_eq!(
            failure(E::NotAHeapObject),
            CompletionFailure::NotConstructionStorage
        );
        assert_eq!(
            failure(E::AlreadyCompleted),
            CompletionFailure::NotConstructionStorage
        );
        assert_eq!(
            failure(E::FieldNotInitialised { field: 0 }),
            CompletionFailure::Invalid
        );
        assert_eq!(failure(E::InvalidUtf8), CompletionFailure::Invalid);
    }

    #[test]
    fn integer_operations_map_one_to_one() {
        assert_eq!(map_op(IntegerOp::Add), mt_values::IntegerOp::Add);
        assert_eq!(map_op(IntegerOp::FloorMod), mt_values::IntegerOp::FloorMod);
        assert_eq!(map_op(IntegerOp::BitShift), mt_values::IntegerOp::BitShift);
    }
}
