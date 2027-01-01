//! Completion (§1.3, §1.9): construction storage becomes a value only after every check passes.

use mt_core::{Branch, Format, Oop};
use mt_heap::Heap;

use crate::alloc::has_memory_for;
use crate::bigint::Integer;
use crate::domain::{Constraint, DomainId, PrivilegedDomain};
use crate::equality::number_words;
use crate::error::CompletionError;
use crate::hash::Mixer;
use crate::numeric::{Number, Rational, float_hash, integer_hash, numeric_hash};
use crate::{Ctx, Values};

/// How many times the length of its parts the completion of a Fraction or a ScaledDecimal holds beside
/// the heap at its most ([`has_memory_for`]).
const RATIO: usize = 4;

impl Values {
    /// Completes the construction storage `oop` (`valueComplete`, §1.9.1).
    ///
    /// For a pointer-shaped value every field must be initialised (not the null word), hold no
    /// deferred reference, not refer to the value itself and, when it is a value-branch
    /// reference, be completed already; every declared constraint must hold; a Fraction must be
    /// a reduced ratio of Integers with a positive denominator, and a ScaledDecimal (D175) such
    /// a ratio followed by its scale, a non-negative SmallInteger. A LiteralArray has no named
    /// field: each of its elements must be what an array literal may hold (§1.11), and its hash
    /// is made of its elements' in order. Byte and word values go through
    /// [`Values::complete_bytes`]. Then the semantic hash is computed from the descriptor's
    /// domain and key (or the privileged domain's canonical key) and `Heap::complete_value`
    /// sets COMPLETED with the reference-free mark of ADR-016 §2 (FORMAT bit 14, computed from
    /// the fields' marks in O(fields)), the hash and the value tag. On any error the object is
    /// untouched.
    pub fn complete(&self, heap: &mut Heap, oop: Oop) -> Result<(), CompletionError> {
        self.ctx().complete(heap, oop)
    }

    /// Completes a byte or word value: a String or Symbol (UTF-8 required), a ByteArray, a
    /// LargeInteger (minimal two's complement, outside the SmallInteger range), a Float (one
    /// word), or a nominal value class with a byte or word representation (compared by
    /// content). Immediates need no completion.
    pub fn complete_bytes(&self, heap: &mut Heap, oop: Oop) -> Result<(), CompletionError> {
        self.ctx().complete_indexed(heap, oop)
    }
}

impl Ctx {
    fn check_storage(&self, heap: &Heap, oop: Oop) -> Result<(), CompletionError> {
        if !oop.is_reference() {
            return Err(CompletionError::NotAHeapObject);
        }
        if heap.branch(oop) != Branch::Value {
            return Err(CompletionError::NotValueBranch);
        }
        if heap.is_completed(oop) {
            return Err(CompletionError::AlreadyCompleted);
        }
        Ok(())
    }

    pub(crate) fn complete(&self, heap: &mut Heap, oop: Oop) -> Result<(), CompletionError> {
        self.check_storage(heap, oop)?;
        match heap.format(oop) {
            Format::Bytes | Format::Words => self.complete_indexed(heap, oop),
            _ => self.complete_pointers(heap, oop),
        }
    }

    fn complete_pointers(&self, heap: &mut Heap, oop: Oop) -> Result<(), CompletionError> {
        let class = heap.class_index(oop);
        if class == self.known.literal_array {
            return self.complete_literal_array(heap, oop);
        }
        let descriptor = heap
            .classes()
            .get(class)
            .and_then(|r| r.descriptor)
            .ok_or(CompletionError::NoDescriptor(class))?;
        let fields = self.descriptor_field_count(heap, descriptor);
        if heap.len(oop) != fields {
            return Err(CompletionError::RepresentationMismatch {
                expected: fields,
                found: heap.len(oop),
            });
        }
        for field in 0..fields {
            let v = heap.slot(oop, field);
            if v.is_null() {
                return Err(CompletionError::FieldNotInitialised { field });
            }
            if v.is_deferred() {
                return Err(CompletionError::DeferredReference { field });
            }
            if v.is_reference() {
                if v == oop {
                    return Err(CompletionError::DirectCycle { field });
                }
                if heap.branch(v) == Branch::Value && !heap.is_completed(v) {
                    return Err(CompletionError::UnfinishedComponent { field });
                }
            }
            if let Some(constraint) = self.descriptor_constraint(heap, descriptor, field)
                && !self.satisfies(heap, v, constraint)
            {
                return Err(CompletionError::ConstraintViolated { field, constraint });
            }
        }
        let is_ratio = class == self.known.fraction || self.known.scaled_decimal == Some(class);
        if is_ratio && !has_memory_for(number_words(heap, oop) * 8, RATIO) {
            return Err(CompletionError::NoMemory);
        }
        let hash = if class == self.known.fraction {
            let num = self
                .integer_of(heap, heap.slot(oop, 0))
                .ok_or(CompletionError::InvalidFraction)?;
            let den = self
                .integer_of(heap, heap.slot(oop, 1))
                .ok_or(CompletionError::InvalidFraction)?;
            // Lowest terms with a positive denominator; one is admitted (§1.5, §1.8.4).
            if den < Integer::one() || num.gcd(&den) != Integer::one() {
                return Err(CompletionError::InvalidFraction);
            }
            numeric_hash(
                &Number::Fraction(Rational::from_normalized(num, den)),
                self.salt,
            )
        } else if self.known.scaled_decimal == Some(class) {
            // §1.8.4 as D175 revised it: the exact value in lowest terms with a positive
            // denominator (1 for an integral value, one representation per value and scale),
            // then the scale, at most `Number::MAX_SCALE`; the hash is the value's, so the scale
            // does not contribute.
            let invalid = CompletionError::InvalidScaledDecimal;
            let num = self.integer_of(heap, heap.slot(oop, 0)).ok_or(invalid)?;
            let den = self.integer_of(heap, heap.slot(oop, 1)).ok_or(invalid)?;
            let scale = heap
                .slot(oop, 2)
                .small_integer_value()
                .and_then(|s| u64::try_from(s).ok())
                .filter(|&s| s <= Number::MAX_SCALE)
                .ok_or(invalid)?;
            if den < Integer::one() || num.gcd(&den) != Integer::one() {
                return Err(invalid);
            }
            numeric_hash(
                &Number::ScaledDecimal(Rational::from_normalized(num, den), scale),
                self.salt,
            )
        } else {
            let domain = self
                .descriptor_domain(heap, descriptor)
                .ok_or(CompletionError::NoDescriptor(class))?;
            let mut mixer = Mixer::new(self.salt, domain);
            for index in self.descriptor_key(heap, descriptor) {
                mixer.word(self.semantic_hash(heap, heap.slot(oop, index)) as u64);
            }
            mixer.finish()
        };
        heap.complete_value(oop, hash)?;
        Ok(())
    }

    /// Completes an array literal (§1.11): every element of the vocabulary, no identity reference
    /// among them, so that the value is reference-free by its construction. An element is
    /// completed already, hence never the array itself.
    fn complete_literal_array(&self, heap: &mut Heap, oop: Oop) -> Result<(), CompletionError> {
        let len = heap.len(oop);
        let mut mixer = Mixer::new(self.salt, DomainId::LITERAL_ARRAY);
        for field in 0..len {
            let element = heap.slot(oop, field);
            if element.is_null() {
                return Err(CompletionError::FieldNotInitialised { field });
            }
            let admitted = match heap.class_index_of(element) {
                Some(class) => {
                    self.known.is_literal_element(class)
                        && (element.is_immediate() || heap.is_completed(element))
                }
                None => false,
            };
            if !admitted {
                return Err(CompletionError::NotALiteralElement { field });
            }
            mixer.word(self.semantic_hash(heap, element) as u64);
        }
        mixer.word(len as u64);
        heap.complete_value(oop, mixer.finish())?;
        Ok(())
    }

    pub(crate) fn complete_indexed(
        &self,
        heap: &mut Heap,
        oop: Oop,
    ) -> Result<(), CompletionError> {
        self.check_storage(heap, oop)?;
        let class = heap.class_index(oop);
        let format = heap.format(oop);
        let hash = match self.known.privileged_domain_of(class) {
            Some(PrivilegedDomain::Text | PrivilegedDomain::Symbol | PrivilegedDomain::Bytes) => {
                if format != Format::Bytes {
                    return Err(CompletionError::RepresentationMismatch {
                        expected: 0,
                        found: heap.len(oop),
                    });
                }
                let domain = self
                    .known
                    .privileged_domain_of(class)
                    .expect("matched")
                    .id();
                let bytes = heap.bytes(oop);
                if domain != DomainId::BYTES && std::str::from_utf8(bytes).is_err() {
                    return Err(CompletionError::InvalidUtf8);
                }
                let mut mixer = Mixer::new(self.salt, domain);
                mixer.bytes(bytes);
                mixer.finish()
            }
            Some(PrivilegedDomain::Numeric) if class == self.known.large_integer => {
                if format != Format::Bytes {
                    return Err(CompletionError::InvalidLargeInteger);
                }
                // Read where they are: a number may fill most of the heap, and nothing says that the
                // system has room for a second one.
                let bytes = heap.bytes(oop);
                let small = bytes.len() <= 8
                    && Integer::from_le_twos_complement(bytes).fits_small_integer();
                if small || !Integer::is_minimal_twos_complement(bytes) {
                    return Err(CompletionError::InvalidLargeInteger);
                }
                integer_hash(bytes, self.salt)
            }
            Some(PrivilegedDomain::Numeric) if class == self.known.float => {
                if format != Format::Words || heap.len(oop) != 1 {
                    return Err(CompletionError::InvalidFloat);
                }
                // One form for each Float, as for each integer above (`Oop::small_float`).
                let value = f64::from_bits(heap.word(oop, 0));
                if Oop::small_float(value).is_some() {
                    return Err(CompletionError::InvalidFloat);
                }
                float_hash(value, self.salt)
            }
            Some(_) => {
                return Err(CompletionError::RepresentationMismatch {
                    expected: 0,
                    found: heap.len(oop),
                });
            }
            None => {
                let descriptor = heap
                    .classes()
                    .get(class)
                    .and_then(|r| r.descriptor)
                    .ok_or(CompletionError::NoDescriptor(class))?;
                let fields = self.descriptor_field_count(heap, descriptor);
                if fields != 0 || !matches!(format, Format::Bytes | Format::Words) {
                    return Err(CompletionError::RepresentationMismatch {
                        expected: fields,
                        found: heap.len(oop),
                    });
                }
                let domain = self
                    .descriptor_domain(heap, descriptor)
                    .ok_or(CompletionError::NoDescriptor(class))?;
                let mut mixer = Mixer::new(self.salt, domain);
                match format {
                    Format::Bytes => mixer.bytes(heap.bytes(oop)),
                    _ => {
                        for i in 0..heap.len(oop) {
                            mixer.word(heap.word(oop, i));
                        }
                        mixer.word(heap.len(oop) as u64);
                    }
                }
                mixer.finish()
            }
        };
        heap.complete_value(oop, hash)?;
        Ok(())
    }

    /// Whether `v` (an initialised, admissible field value) satisfies `constraint`; a
    /// protected check on class and branch only (§1.9.2).
    fn satisfies(&self, heap: &Heap, v: Oop, constraint: Constraint) -> bool {
        let class = heap.class_index_of(v);
        let numeric_class = |c: Option<mt_core::ClassIndex>| {
            c.is_some_and(|c| {
                [
                    self.known.large_integer,
                    self.known.float,
                    self.known.fraction,
                ]
                .contains(&c)
                    || self.known.scaled_decimal == Some(c)
            })
        };
        match constraint {
            Constraint::Number => v.is_small_integer() || numeric_class(class),
            Constraint::Integer => {
                v.is_small_integer()
                    || (v.is_reference() && class == Some(self.known.large_integer))
            }
            Constraint::Text => v.is_reference() && class == Some(self.known.string),
            Constraint::Value => {
                v.is_immediate() || (v.is_reference() && heap.branch(v) == Branch::Value)
            }
            Constraint::Identity => v.is_reference() && heap.branch(v) == Branch::Identity,
        }
    }
}
