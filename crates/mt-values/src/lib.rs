//! Value descriptors, nominal and exceptional equality domains, completion, semantic equality
//! and hashing.
//!
//! Specification: §1.1 (`==` and `=` coincide for values, `identityHash = hash`, false across
//! branches), §1.2 (value laws, descriptors), §1.3 (construction storage versus completed
//! value), §1.4 (embedded identity references contribute identity, direct value graph acyclic),
//! §1.5 (floating-point values and reflexive `=`), §1.7 (declarative values: validated
//! descriptors, fresh nominal domains, runtime-derived keys, enforced equality, derived hashing),
//! §1.8 (the privileged numeric, text, symbol, bytes and character domains), §1.11 (array
//! literals, a domain of their own: elements compared in order; ADR-042), §1.9 (completion
//! validation and the constraint vocabulary), §1.10 (descriptors are immutable; a changed
//! declaration is a new class), §2.4 (identity contributions are the definitive identity
//! hashes). ADR-001 fixes where the semantic hash lives (H1 `IDENT_HASH`, written once by
//! `Heap::complete_value`), ADR-004 the corpus vocabulary this crate validates (`#fields`,
//! `#equalityKey`, `#constraints`, `#domain`).
//!
//! # Invariants maintained
//!
//! - **One descriptor per concrete value class, established atomically.** [`Values::declare_value_class`]
//!   validates the complete declaration before it allocates anything and links the descriptor
//!   into `ClassRecord::descriptor` last; a rejected or failed declaration leaves the class
//!   table and the domain generator exactly as they were (apart from a possibly consumed id,
//!   which is never re-issued). A class with a descriptor cannot be redeclared (§1.10).
//! - **Fresh nominal domains.** Every ordinary declaration draws a new 48-bit [`DomainId`]
//!   from the [`DomainGenerator`]; two classes never share one, whatever their names or fields
//!   (§1.7.2). The generator's next id is the only state beyond the heap and travels with the
//!   image as [`ValuesState`]. Privileged domains have fixed ids below the nominal range.
//! - **Completion is all-or-nothing and happens once.** [`Values::complete`] checks every field
//!   (initialised, no deferred reference, no construction storage, no self reference, declared
//!   constraints hold, privileged representations well formed) and only then calls
//!   `Heap::complete_value`, which sets COMPLETED with the reference-free mark (ADR-016 §2),
//!   writes the semantic hash and the value tag.
//!   Because every value component must already be completed, the direct value-to-value graph
//!   is acyclic by construction (§1.4, §1.9.1).
//! - **Protected equality.** [`Values::semantic_equal`] and [`Values::semantic_hash`] read
//!   descriptors and fields through the heap only: no application code runs, identity components
//!   contribute identity and `ident_hash`, immediates their value, value components their own
//!   protected key (§1.7.3–1.7.5). Operands from different branches or domains are unequal.
//! - **Stable hashes.** A semantic hash is a function of the image's hash salt, the domain id
//!   and the key contributions, all of which survive relocation and save/restore; it is cached
//!   in the header at completion and never recomputed for a completed value (§1.7.5).
//! - **The numeric domain is a canonical-key construction** ([`Number::exact`]): equality and
//!   hashing of SmallInteger, LargeInteger, Fraction, ScaledDecimal and Float go through the
//!   exact rational (or the NaN / infinity kind), which makes the value laws hold across every
//!   representation at once (§1.8.2); a ScaledDecimal's scale is not part of the key (§1.8.4 as
//!   the administrator's decision D175 revised it, a compatible revision under §1.8.3).
//!
//! - **Comparisons are bounded** (`compare`, the module): after some 1024 pairs of parts `=` and
//!   `==` look at no more pairs than the operands have parts, however many paths reach them, in
//!   working storage linear in the operands' stored size, and their native stack does not grow with
//!   the nesting. Flat and small values need no working storage; where a large comparison's cannot
//!   be reserved, the answer is [`ComparisonExhausted`], not an abort.
//!
//! - **A size limit counts representations** (`representation`, the module): [`Representations`]
//!   measures values under nested limits, each distinct representation once and a number by its
//!   bits, so that two values that are `==` meet every limit alike (§1.4, §19.8).
//!
//! The equality and hashing paths never allocate in the heap, and the crate performs no `unsafe`
//! operation. Allocation (descriptors, large integers, floats, fractions, scaled decimals,
//! text) always goes through `Heap::allocator` with every oop the operation still needs
//! registered as a root.
//!
//! # How the pieces fit
//!
//! [`Values`] is the runtime's value-semantics state: the domain generator, the hash salt and
//! the [`KnownClasses`] of the privileged domains. It holds no heap reference on purpose: a
//! collection can run inside any allocation, including the ones [`Values`] itself performs on
//! behalf of a primitive, and a cached oop that some caller forgot to register as a root would
//! silently go stale. Descriptors live in the heap and are reached through
//! `ClassRecord::descriptor`, which the heap traces and the image persists, so equality never
//! depends on a copy that could go stale; the `mt_heap::Roots` implementation of [`Values`] is
//! therefore empty and exists so that holders register it like every other runtime structure.
//! [`layout`] fixes the descriptor's slot indices for the image builder.

mod alloc;
mod bigint;
mod compare;
mod complete;
mod descriptor;
mod domain;
mod equality;
mod error;
mod hash;
pub mod layout;
mod numeric;
mod representation;

pub use alloc::has_memory_for;
pub use bigint::Integer;
pub use compare::ComparisonExhausted;
pub use descriptor::{Declaration, DeclaredDomain, Descriptor};
pub use domain::{Constraint, DomainGenerator, DomainId, DomainsExhausted, PrivilegedDomain};
pub use equality::{representation_identical, stand_ins_identical};
pub use error::{
    ByteValueError, CompletionError, DeclarationError, DeclarationPart, NumericClassError,
    StateError,
};
pub use numeric::{
    ArithmeticError, Exact, IntegerOp, Number, Rational, canonical_float_bits, float_exact,
    float_from_ieee_bytes, float_ieee_bytes, float_print_string, float_truncated, ieee_equal,
    integer_arithmetic, integer_as_float, integer_compare, numeric_compare, numeric_equal,
    numeric_hash, shift_count,
};
pub use representation::{Added, Mark, Refusal, Representations, number_bytes};

use std::sync::OnceLock;

use mt_core::{ClassIndex, Format, Oop, OopKind};
/// The one hash of a Symbol's name (ADR-038 A), at home below this crate, where the symbol table's
/// loader needs it too.
pub use mt_heap::symbol_hash;
use mt_heap::{Heap, Roots, Visit};

/// The class indices the privileged domains and the descriptor objects are made of. The image
/// builder fills it from `mt_core::layout::well_known_classes`; tests from the classes they
/// define. Membership in a privileged domain is decided by exact class index (subclassing
/// confers none, §1.7.2).
///
/// `ScaledDecimal` has no well-known position (D175 changed no runtime layout): the builder
/// names it from the corpus by name, as it names every class, and a loaded image is searched for
/// it by class, as the one class besides the four other numeric ones whose descriptor declares
/// the numeric domain ([`KnownClasses::with_scaled_decimal_of`]), which the declaration's
/// validation grants no other class.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KnownClasses {
    /// `ValueDescriptor`: the class of descriptor objects.
    pub value_descriptor: ClassIndex,
    /// `Array`: the class of the descriptor's field-name, key and constraint arrays.
    pub array: ClassIndex,
    /// `Symbol` (`#symbol` domain, `Format::Bytes`, UTF-8).
    pub symbol: ClassIndex,
    /// `String` (`#text` domain, `Format::Bytes`, UTF-8).
    pub string: ClassIndex,
    /// `ByteArray` (`#bytes` domain, `Format::Bytes`).
    pub byte_array: ClassIndex,
    /// `SmallInteger` (`#numeric`, immediate).
    pub small_integer: ClassIndex,
    /// `LargeInteger` (`#numeric`, `Format::Bytes`, minimal two's complement).
    pub large_integer: ClassIndex,
    /// `Float` (`#numeric`, `Format::Words`, one word of IEEE bits).
    pub float: ClassIndex,
    /// `Fraction` (`#numeric`, two pointer fields `numerator`, `denominator`).
    pub fraction: ClassIndex,
    /// `ScaledDecimal` (`#numeric`, three pointer fields `numerator`, `denominator`, `scale`;
    /// D175), when the corpus has it.
    pub scaled_decimal: Option<ClassIndex>,
    /// `Character` (`#character`, immediate).
    pub character: ClassIndex,
    /// `LiteralArray` (`#literalArray`, pointer elements and no named field; §1.11).
    pub literal_array: ClassIndex,
    /// `UndefinedObject`, whose instance `nil` an array literal may hold (§1.11).
    pub undefined_object: ClassIndex,
    /// `True`, for the same reason.
    pub true_class: ClassIndex,
    /// `False`, for the same reason.
    pub false_class: ClassIndex,
}

impl KnownClasses {
    /// The privileged domain whose representation `class` is, if any.
    pub fn privileged_domain_of(&self, class: ClassIndex) -> Option<PrivilegedDomain> {
        if [
            self.small_integer,
            self.large_integer,
            self.float,
            self.fraction,
        ]
        .contains(&class)
            || self.scaled_decimal == Some(class)
        {
            Some(PrivilegedDomain::Numeric)
        } else if class == self.string {
            Some(PrivilegedDomain::Text)
        } else if class == self.symbol {
            Some(PrivilegedDomain::Symbol)
        } else if class == self.byte_array {
            Some(PrivilegedDomain::Bytes)
        } else if class == self.character {
            Some(PrivilegedDomain::Character)
        } else if class == self.literal_array {
            Some(PrivilegedDomain::LiteralArray)
        } else {
            None
        }
    }

    /// Whether an array literal may hold an instance of `class` (§1.11): a number, a character, a
    /// symbol, a string, a byte sequence, `nil`, `true`, `false` or another array literal. By
    /// exact class: a subclass of one of them is no member of its domain (§1.7.2).
    pub fn is_literal_element(&self, class: ClassIndex) -> bool {
        self.privileged_domain_of(class).is_some()
            || [self.undefined_object, self.true_class, self.false_class].contains(&class)
    }

    /// These known classes with `scaled_decimal` found in `heap`'s class table: the one class,
    /// none of the four other numeric classes, whose descriptor declares the numeric domain
    /// (`ScaledDecimal`, which has no well-known position: the administrator's decision D175
    /// changed no runtime layout). Declaring a class into a privileged domain is refused for
    /// every class but the known one (§1.8.1), so a built image holds at most the class it was
    /// built with, found by class whatever global names it — a boot phase or a package that
    /// rebinds the global `ScaledDecimal` demotes no instance. None leaves `scaled_decimal`
    /// unset.
    ///
    /// # Errors
    ///
    /// [`NumericClassError`] for a class table no build or declaration makes: two such
    /// classes, or one that is not a pointer class of three fields (`numerator`,
    /// `denominator`, `scale`).
    pub fn with_scaled_decimal_of(mut self, heap: &Heap) -> Result<Self, NumericClassError> {
        let ctx = Ctx {
            known: self,
            salt: 0,
        };
        let numeric = [
            self.small_integer,
            self.large_integer,
            self.float,
            self.fraction,
        ];
        let mut found = None;
        for (class, record) in heap.classes().iter() {
            let declares_numeric = !numeric.contains(&class)
                && record
                    .descriptor
                    .is_some_and(|d| ctx.descriptor_domain(heap, d) == Some(DomainId::NUMERIC));
            if !declares_numeric {
                continue;
            }
            if let Some(first) = found {
                return Err(NumericClassError::Ambiguous(first, class));
            }
            if record.format != Format::Pointers || record.instance_size != 3 {
                return Err(NumericClassError::Shape(class));
            }
            found = Some(class);
        }
        self.scaled_decimal = found;
        Ok(self)
    }

    /// The heap format a known privileged class's instances must have.
    pub fn privileged_format(&self, class: ClassIndex) -> Option<Format> {
        self.privileged_domain_of(class).map(|_| {
            if class == self.float {
                Format::Words
            } else if [
                self.large_integer,
                self.string,
                self.symbol,
                self.byte_array,
            ]
            .contains(&class)
            {
                Format::Bytes
            } else {
                Format::Pointers
            }
        })
    }
}

/// The state of a [`Values`] beyond the heap: the next nominal domain id. The image builder
/// stores [`ValuesState::to_bytes`] with the image and restores a `Values` from it, so that
/// classes declared after a restore never reuse a domain id a saved descriptor holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ValuesState {
    /// The id the next ordinary declaration receives (`DomainGenerator::next_raw`).
    pub next_domain: u64,
}

impl ValuesState {
    /// Format version written as the first word.
    pub const VERSION: u64 = 1;
    /// Encoded size: two little-endian `u64` words, the version and `next_domain`.
    pub const BYTES: usize = 16;

    /// The persisted encoding.
    pub fn to_bytes(&self) -> [u8; ValuesState::BYTES] {
        let mut out = [0u8; ValuesState::BYTES];
        out[..8].copy_from_slice(&ValuesState::VERSION.to_le_bytes());
        out[8..].copy_from_slice(&self.next_domain.to_le_bytes());
        out
    }

    /// Decodes [`ValuesState::to_bytes`], rejecting a wrong length, an unknown version or a
    /// next id outside the nominal range.
    pub fn from_bytes(bytes: &[u8]) -> Result<ValuesState, StateError> {
        if bytes.len() != ValuesState::BYTES {
            return Err(StateError::BadLength(bytes.len()));
        }
        let word = |i: usize| u64::from_le_bytes(bytes[i..i + 8].try_into().expect("8 bytes"));
        let version = word(0);
        if version != ValuesState::VERSION {
            return Err(StateError::UnsupportedVersion(version));
        }
        let next_domain = word(8);
        if DomainGenerator::restore(next_domain).is_none() {
            return Err(StateError::DomainOutOfRange(next_domain));
        }
        Ok(ValuesState { next_domain })
    }
}

/// The immutable inputs of every protected operation: the known classes and the hash salt.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Ctx {
    pub(crate) known: KnownClasses,
    pub(crate) salt: u64,
}

/// The value-semantics state of a runtime: domain generator, hash salt and known classes. One
/// per heap; it holds no heap reference (see the crate documentation).
#[derive(Debug)]
pub struct Values {
    generator: DomainGenerator,
    ctx: Ctx,
    compiler_classes: OnceLock<CompilerClasses>,
}

/// The kernel's classes besides [`KnownClasses`] and those of the image's table of well-known classes
/// that a compilation at run time needs: it makes instances of them, laid out by their instance
/// variables, and reads the packages' records. The compiler finds them itself, once a session
/// ([`Values::compiler_classes`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CompilerClasses {
    /// `CapturePlan`: capture-plan literals.
    pub capture_plan: Option<ClassIndex>,
    /// `ExceptionEscapeSchema`: the schema of an exception class.
    pub escape_schema: Option<ClassIndex>,
    /// `ProcessLocal`, the facility of a `local` binding.
    pub process_local: Option<ClassIndex>,
    /// `DynamicBinding`, the facility of a `dynamic` binding.
    pub dynamic_binding: Option<ClassIndex>,
    /// `WriteOnce`, the facility of a `once` binding.
    pub write_once: Option<ClassIndex>,
    /// `Package`: the records of the packages, whose temporaries policy a method is compiled under.
    pub package: Option<ClassIndex>,
    /// `SystemDictionary`, whose class variable holds the records.
    pub system_dictionary: Option<ClassIndex>,
}

impl Values {
    /// A fresh state for `heap` (salt from `Heap::hash_salt`), with no domain issued yet.
    pub fn new(heap: &Heap, known: KnownClasses) -> Values {
        Values {
            generator: DomainGenerator::new(),
            ctx: Ctx {
                known,
                salt: heap.hash_salt(),
            },
            compiler_classes: OnceLock::new(),
        }
    }

    /// The classes a compilation needs, which `find` finds at the session's first one.
    pub fn compiler_classes(&self, find: impl FnOnce() -> CompilerClasses) -> CompilerClasses {
        *self.compiler_classes.get_or_init(find)
    }

    /// The state restored from a saved image: `heap` is the loaded heap (its class table
    /// already carries the descriptors), `state` the persisted [`ValuesState`].
    pub fn restore(
        heap: &Heap,
        known: KnownClasses,
        state: ValuesState,
    ) -> Result<Values, StateError> {
        let generator = DomainGenerator::restore(state.next_domain)
            .ok_or(StateError::DomainOutOfRange(state.next_domain))?;
        Ok(Values {
            generator,
            ..Values::new(heap, known)
        })
    }

    /// The state to persist with the image.
    pub fn state(&self) -> ValuesState {
        ValuesState {
            next_domain: self.generator.next_raw(),
        }
    }

    /// The known classes.
    pub fn known(&self) -> &KnownClasses {
        &self.ctx.known
    }

    /// The hash salt (§1.7.5), the heap's.
    pub fn hash_salt(&self) -> u64 {
        self.ctx.salt
    }

    /// The descriptor object of `class`, if one was established (`ClassRecord::descriptor`).
    pub fn descriptor_of(&self, heap: &Heap, class: ClassIndex) -> Option<Oop> {
        heap.classes().get(class).and_then(|r| r.descriptor)
    }

    /// Whether `oop` is a completed value: immediates always are, a heap object when its
    /// COMPLETED bit is set (`valueIsCompleted`); the null word and the deferred pattern never.
    pub fn is_completed(&self, heap: &Heap, oop: Oop) -> bool {
        match oop.kind() {
            OopKind::SmallInteger | OopKind::Character | OopKind::SmallFloat => true,
            OopKind::Reference => heap.is_completed(oop),
            OopKind::Null | OopKind::Deferred => false,
        }
    }

    pub(crate) fn ctx(&self) -> Ctx {
        self.ctx
    }

    pub(crate) fn generator(&self) -> &DomainGenerator {
        &self.generator
    }
}

/// `Values` owns no heap reference: the descriptors it reads hang off the class table, which
/// the heap traces itself. Registering it as a root is therefore harmless and keeps the
/// registration protocol uniform for every runtime structure (ADR-006 hook 11).
impl Roots for Values {
    fn trace(&mut self, _visit: Visit, _visitor: &mut dyn FnMut(&mut Oop)) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn state_bytes_round_trip_and_validate() {
        let s = ValuesState { next_domain: 1234 };
        let bytes = s.to_bytes();
        assert_eq!(bytes.len(), ValuesState::BYTES);
        assert_eq!(ValuesState::from_bytes(&bytes), Ok(s));
        assert_eq!(
            ValuesState::from_bytes(&bytes[..15]),
            Err(StateError::BadLength(15))
        );
        let mut bad = bytes;
        bad[0] = 9;
        assert_eq!(
            ValuesState::from_bytes(&bad),
            Err(StateError::UnsupportedVersion(9))
        );
        let low = ValuesState { next_domain: 3 }.to_bytes();
        assert_eq!(
            ValuesState::from_bytes(&low),
            Err(StateError::DomainOutOfRange(3))
        );
        let exhausted = ValuesState {
            next_domain: DomainId::MAX + 1,
        };
        assert_eq!(
            ValuesState::from_bytes(&exhausted.to_bytes()),
            Ok(exhausted)
        );
        assert_eq!(
            StateError::BadLength(15).to_string(),
            "values state has 15 bytes"
        );
    }
}
