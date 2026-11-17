//! Creating completed values of the privileged domains: the interpreter's result path for
//! `integerArithmetic`, `floatArithmetic`, `stringAsSymbol`, `stringEncodeUtf8` and friends.

use mt_core::{AllocationClass, Branch, ClassIndex, Oop, WorkerId};
use mt_heap::{AllocError, AllocRequest, Heap, Roots, Visit};

use crate::bigint::Integer;
use crate::descriptor::CONSTRUCTION_TAG;
use crate::error::ByteValueError;
use crate::numeric::{Number, Rational, canonical_float_bits};
use crate::{PrivilegedDomain, Values};

/// Two root holders presented as one.
struct Pair<'a>(&'a mut dyn Roots, &'a mut Vec<Oop>);

impl Roots for Pair<'_> {
    fn trace(&mut self, visit: Visit, visitor: &mut dyn FnMut(&mut Oop)) {
        self.0.trace(visit, visitor);
        self.1.trace(visit, visitor);
    }
}

impl Values {
    /// The Integer `value` as an oop: the SmallInteger immediate when it fits, otherwise a
    /// completed LargeInteger (minimal two's complement bytes). `roots` must hold every oop the
    /// caller still needs.
    pub fn alloc_integer(
        &self,
        heap: &mut Heap,
        worker: WorkerId,
        roots: &mut dyn Roots,
        value: &Integer,
    ) -> Result<Oop, AllocError> {
        if let Some(small) = value.to_small_integer() {
            return Ok(small);
        }
        let bytes = value.to_le_twos_complement();
        let oop = heap.alloc(
            worker,
            roots,
            AllocRequest::bytes(self.known().large_integer, bytes.len())
                .in_branch(Branch::Value)
                .with_tag(CONSTRUCTION_TAG)
                .in_class(AllocationClass::Application),
        )?;
        heap.set_bytes(oop, &bytes);
        self.ctx()
            .complete_indexed(heap, oop)
            .expect("a minimal LargeInteger outside the SmallInteger range completes");
        Ok(oop)
    }

    /// A completed Float holding `value`, every NaN as the canonical NaN (§1.8.4).
    pub fn alloc_float(
        &self,
        heap: &mut Heap,
        worker: WorkerId,
        roots: &mut dyn Roots,
        value: f64,
    ) -> Result<Oop, AllocError> {
        let oop = heap.alloc(
            worker,
            roots,
            AllocRequest::words(self.known().float, 1)
                .in_branch(Branch::Value)
                .with_tag(CONSTRUCTION_TAG)
                .in_class(AllocationClass::Application),
        )?;
        heap.set_word(oop, 0, canonical_float_bits(value));
        self.ctx()
            .complete_indexed(heap, oop)
            .expect("a one-word Float completes");
        Ok(oop)
    }

    /// A completed Fraction holding the reduced `value`.
    ///
    /// # Panics
    ///
    /// Panics when the Fraction class has no descriptor yet: the image builder declares it
    /// before any arithmetic can run, so this is a boot-order error, not a runtime condition.
    pub fn alloc_fraction(
        &self,
        heap: &mut Heap,
        worker: WorkerId,
        roots: &mut dyn Roots,
        value: &Rational,
    ) -> Result<Oop, AllocError> {
        let mut parts = vec![Oop::NULL; 2];
        let num = self.alloc_integer(
            heap,
            worker,
            &mut Pair(roots, &mut parts),
            value.numerator(),
        )?;
        parts[0] = num;
        let den = self.alloc_integer(
            heap,
            worker,
            &mut Pair(roots, &mut parts),
            value.denominator(),
        )?;
        parts[1] = den;
        let oop = heap.alloc(
            worker,
            &mut Pair(roots, &mut parts),
            AllocRequest::pointers(self.known().fraction, 2)
                .in_branch(Branch::Value)
                .with_tag(CONSTRUCTION_TAG)
                .in_class(AllocationClass::Application),
        )?;
        heap.set_slot(oop, 0, parts[0]);
        heap.set_slot(oop, 1, parts[1]);
        self.ctx()
            .complete(heap, oop)
            .expect("a reduced Fraction of completed Integers completes");
        Ok(oop)
    }

    /// The oop of any number: SmallInteger immediate, LargeInteger, Fraction or Float (see
    /// [`Values::alloc_fraction`] for the Fraction precondition).
    pub fn alloc_number(
        &self,
        heap: &mut Heap,
        worker: WorkerId,
        roots: &mut dyn Roots,
        value: &Number,
    ) -> Result<Oop, AllocError> {
        match value {
            Number::Integer(i) => self.alloc_integer(heap, worker, roots, i),
            Number::Fraction(r) => self.alloc_fraction(heap, worker, roots, r),
            Number::Float(f) => self.alloc_float(heap, worker, roots, *f),
        }
    }

    /// A completed String, Symbol or ByteArray (by `class`) holding `bytes`; text must be
    /// UTF-8.
    pub fn alloc_byte_value(
        &self,
        heap: &mut Heap,
        worker: WorkerId,
        roots: &mut dyn Roots,
        class: ClassIndex,
        bytes: &[u8],
    ) -> Result<Oop, ByteValueError> {
        match self.known().privileged_domain_of(class) {
            Some(PrivilegedDomain::Text | PrivilegedDomain::Symbol) => {
                if std::str::from_utf8(bytes).is_err() {
                    return Err(ByteValueError::InvalidUtf8);
                }
            }
            Some(PrivilegedDomain::Bytes) => {}
            _ => return Err(ByteValueError::NotAByteValueClass(class)),
        }
        let oop = heap.alloc(
            worker,
            roots,
            AllocRequest::bytes(class, bytes.len())
                .in_branch(Branch::Value)
                .with_tag(CONSTRUCTION_TAG)
                .in_class(AllocationClass::Application),
        )?;
        heap.set_bytes(oop, bytes);
        self.ctx()
            .complete_indexed(heap, oop)
            .expect("validated bytes complete");
        Ok(oop)
    }
}
