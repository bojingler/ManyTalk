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

/// Numbers that take fewer bytes than this together are copied without a question to the system.
const LONG: usize = 1 << 20;

/// Whether the system has memory for a computation with numbers of `bytes` together that holds at most
/// `times` as much beside the heap, its answer included. True for less than a megabyte.
///
/// A computation copies its numbers out of the heap. The heap's limit says nothing about what the system
/// still has for that, and a copy that it refuses ends the whole program, whatever handlers there are. So a
/// primitive asks first, for all of it at once, and gives it back.
///
/// It is a question and no promise. Another thread may take the memory before the copies are made, and a
/// system may grant what it does not have. So that end becomes rare and is not ruled out; only buffers that
/// reserve for themselves and can fail would do that, and the operators of [`Integer`] cannot.
#[inline]
pub fn has_memory_for(bytes: usize, times: usize) -> bool {
    bytes < LONG || system_has(bytes.saturating_mul(times))
}

#[cold]
#[inline(never)]
fn system_has(bytes: usize) -> bool {
    let mut asked = Vec::<u8>::new();
    let has = asked.try_reserve_exact(bytes).is_ok();
    // Without this the compiler may leave out an allocation that nobody uses, and answer yes.
    std::hint::black_box(&mut asked);
    has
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

    /// The Integer `value · 2^bits` as an oop.
    ///
    /// Its length follows from `bits`, a number, and not from an object that has found its room already.
    /// So the heap is asked for the object before anything of that length is built, and a request that it
    /// refuses takes no other memory. In two's complement the bytes below `value`'s are zero, as the
    /// heap hands them out; only those of `value` are written. A shift that adds less than `value` holds is
    /// built as any other result.
    pub fn alloc_shifted(
        &self,
        heap: &mut Heap,
        worker: WorkerId,
        roots: &mut dyn Roots,
        value: &Integer,
        bits: u64,
    ) -> Result<Oop, AllocError> {
        let high = (value << (bits % 8)).to_le_twos_complement();
        let zeros = usize::try_from(bits / 8).unwrap_or(usize::MAX);
        if value.is_zero() || zeros < high.len().max(8) {
            // Not held beside the answer, which is long as well.
            drop(high);
            return self.alloc_integer(heap, worker, roots, &(value << bits));
        }
        let oop = heap.alloc(
            worker,
            roots,
            AllocRequest::bytes(self.known().large_integer, zeros.saturating_add(high.len()))
                .in_branch(Branch::Value)
                .with_tag(CONSTRUCTION_TAG)
                .in_class(AllocationClass::Application),
        )?;
        for (i, &byte) in high.iter().enumerate() {
            heap.set_byte(oop, zeros + i, byte);
        }
        self.ctx()
            .complete_indexed(heap, oop)
            .expect("a minimal LargeInteger outside the SmallInteger range completes");
        Ok(oop)
    }

    /// The Float `value`, every NaN as the canonical NaN (§1.8.4): an immediate where it fits one,
    /// else a completed object. Nothing else makes a Float at run time.
    pub fn alloc_float(
        &self,
        heap: &mut Heap,
        worker: WorkerId,
        roots: &mut dyn Roots,
        value: f64,
    ) -> Result<Oop, AllocError> {
        if let Some(immediate) = Oop::small_float(value) {
            return Ok(immediate);
        }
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

    /// A completed ScaledDecimal holding the reduced `value` and `scale` (D175).
    ///
    /// # Panics
    ///
    /// Panics when the known classes name no ScaledDecimal, when it has no descriptor yet, or
    /// when `scale` exceeds [`Number::MAX_SCALE`]: like [`Values::alloc_fraction`]'s, a caller's
    /// error, not a runtime condition.
    pub fn alloc_scaled_decimal(
        &self,
        heap: &mut Heap,
        worker: WorkerId,
        roots: &mut dyn Roots,
        value: &Rational,
        scale: u64,
    ) -> Result<Oop, AllocError> {
        let class = self
            .known()
            .scaled_decimal
            .expect("the known classes name a ScaledDecimal");
        let scale = Some(scale)
            .filter(|&s| s <= Number::MAX_SCALE)
            .and_then(|s| i64::try_from(s).ok())
            .and_then(Oop::small_integer)
            .expect("a scale of at most Number::MAX_SCALE");
        let mut parts = vec![Oop::NULL; 2];
        parts[0] = self.alloc_integer(
            heap,
            worker,
            &mut Pair(roots, &mut parts),
            value.numerator(),
        )?;
        parts[1] = self.alloc_integer(
            heap,
            worker,
            &mut Pair(roots, &mut parts),
            value.denominator(),
        )?;
        let oop = heap.alloc(
            worker,
            &mut Pair(roots, &mut parts),
            AllocRequest::pointers(class, 3)
                .in_branch(Branch::Value)
                .with_tag(CONSTRUCTION_TAG)
                .in_class(AllocationClass::Application),
        )?;
        heap.set_slot(oop, 0, parts[0]);
        heap.set_slot(oop, 1, parts[1]);
        heap.set_slot(oop, 2, scale);
        self.ctx()
            .complete(heap, oop)
            .expect("a reduced ScaledDecimal of completed Integers completes");
        Ok(oop)
    }

    /// The oop of any number: SmallInteger immediate, LargeInteger, Fraction, ScaledDecimal or
    /// Float (see [`Values::alloc_fraction`] and [`Values::alloc_scaled_decimal`] for their
    /// preconditions).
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
            Number::ScaledDecimal(r, scale) => {
                self.alloc_scaled_decimal(heap, worker, roots, r, *scale)
            }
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
