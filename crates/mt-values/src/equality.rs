//! Semantic equality and hashing (§1.1, §1.7.3–1.7.5, §1.8): protected operations that read
//! descriptors and fields through the heap and never dispatch to application code.

use mt_core::{Branch, ClassIndex, Format, Oop, OopKind};
use mt_heap::Heap;

use crate::bigint::Integer;
use crate::compare::{ComparisonExhausted, Look, Parts, Relation, compare};
use crate::domain::{DomainId, PrivilegedDomain};
use crate::hash::Mixer;
use crate::layout::value_descriptor;
use crate::numeric::{Number, Rational, numeric_equal, small_integer_hash};
use crate::{Ctx, Values};

/// What an oop is to the equality relation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Member {
    /// The null word or the deferred pattern: never equal to anything
    /// but the same word.
    Opaque,
    /// An identity object: equal only to itself.
    Identity,
    /// A SmallInteger immediate (numeric domain).
    SmallInteger,
    /// A Character immediate (character domain).
    Character,
    /// A heap value of `class`, completed or still construction storage.
    Value {
        /// The class.
        class: ClassIndex,
        /// Its domain membership.
        repr: Repr,
        /// COMPLETED.
        completed: bool,
    },
}

/// The representation a heap value has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Repr {
    LargeInteger,
    Float,
    Fraction,
    /// A ScaledDecimal (D175): numeric by its exact value, whatever its scale.
    ScaledDecimal,
    String,
    Symbol,
    ByteArray,
    /// An array literal (§1.11): compared element by element.
    LiteralArray,
    /// A declared value class of a nominal domain.
    Nominal(DomainId),
    /// A value class without a descriptor (never completed through this crate).
    Undeclared,
}

/// Representation identity (`==` of two values, §1.1–1.2): the same word, or
/// two completed values of the same class whose representations are identical — byte and word
/// representations equal element for element (a Float's bits, so `0.0` and `-0.0` differ and the
/// canonical NaN equals itself), and pointer fields pairwise the same identity object or
/// identical values, every field, not only the equality key. §1.4's acyclicity makes the
/// comparison well-founded. Two different immediates are never identical: an immediate's encoding
/// is its representation. Defined by representations, never by allocations, so a value and any copy
/// the runtime makes of it are identical. Construction storage is identical only to itself.
///
/// **Stand-ins** (ADR-T01 D.4; the decision T10; slice tessera-hood-standin): two objects with
/// H0's `REMOTE` are identical when their bodies — the OID and the timeline — are equal
/// ([`stand_ins_identical`]), whatever their words, so that a value whose field holds a stand-in
/// is identical to one holding another stand-in of the same remote object; a stand-in is never
/// identical to anything else.
///
/// Time, but for the lookups in its working storage, and working storage are linear in the
/// operands' stored size, each shared part counted once; no native stack grows with their nesting
/// (`compare`, the module).
///
/// # Errors
///
/// [`ComparisonExhausted`] when the working storage of a large comparison cannot be reserved. Flat
/// and small values need none.
// Out of line, so that a caller decides the same word without a frame.
#[inline(never)]
pub fn representation_identical(heap: &Heap, a: Oop, b: Oop) -> Result<bool, ComparisonExhausted> {
    compare(Identical, heap, a, b)
}

/// `==`, one pair at a time.
#[derive(Clone, Copy)]
pub(crate) struct Identical;

impl Relation for Identical {
    #[inline(always)]
    fn look(self, heap: &Heap, a: Oop, b: Oop) -> Look {
        if a == b {
            return Look::Same { words: 0 };
        }
        if !(a.is_reference() && b.is_reference()) {
            return Look::Different;
        }
        let is_value = |o: Oop| heap.branch(o) == Branch::Value && heap.is_completed(o);
        if !is_value(a) || !is_value(b) {
            // ADR-T01 D.4: a stand-in's branch is identity.
            return stand_ins_look(heap, a, b);
        }
        if heap.class_index(a) != heap.class_index(b) {
            return Look::Different;
        }
        let format = heap.format(a);
        if format != heap.format(b) {
            return Look::Different;
        }
        match format {
            Format::Bytes | Format::Words => same_content(heap, format, a, b),
            _ if heap.len(a) == heap.len(b) => Look::Parts(Parts::fields(heap, a, b)),
            _ => Look::Different,
        }
    }
}

/// The look at two byte or two word representations: equal element for element.
fn same_content(heap: &Heap, format: Format, a: Oop, b: Oop) -> Look {
    if format == Format::Bytes {
        let (a, b) = (heap.bytes(a), heap.bytes(b));
        Look::content(a == b, a.len() / 8)
    } else {
        let len = heap.len(a);
        let equal = len == heap.len(b) && (0..len).all(|i| heap.word(a, i) == heap.word(b, i));
        Look::content(equal, len)
    }
}

/// `=`, one pair at a time.
#[derive(Clone, Copy)]
pub(crate) struct Semantic(pub(crate) Ctx);

impl Relation for Semantic {
    #[inline(always)]
    fn look(self, heap: &Heap, a: Oop, b: Oop) -> Look {
        self.0.semantic_look(heap, a, b)
    }
}

/// Whether `a` and `b` are two stand-ins of one remote object (ADR-T01 D.4; slice
/// tessera-hood-standin): both references with H0's `REMOTE`, their 24-byte bodies — the OID and
/// the timeline (`mt_core::layout::stand_in`) — equal. The identity of a stand-in is its body's,
/// never its allocation's.
pub fn stand_ins_identical(heap: &Heap, a: Oop, b: Oop) -> bool {
    heap.is_remote(a) && heap.is_remote(b) && same_body(heap, a, b)
}

/// The look, of either relation, at two different words of which one at least is an identity
/// object: alike exactly when they are two stand-ins of one remote object. The equality of their
/// bodies is an equivalence, as the walk needs it (`compare`, the module).
fn stand_ins_look(heap: &Heap, a: Oop, b: Oop) -> Look {
    Look::content(
        stand_ins_identical(heap, a, b),
        mt_core::layout::stand_in::SIZE / 8,
    )
}

/// Whether two stand-ins' byte bodies are equal (the heap verifier and the image loader keep
/// `REMOTE` on byte objects; the format is tested all the same, so that nothing panics).
fn same_body(heap: &Heap, a: Oop, b: Oop) -> bool {
    heap.format(a) == Format::Bytes
        && heap.format(b) == Format::Bytes
        && heap.bytes(a) == heap.bytes(b)
}

impl Values {
    /// Semantic equality (`semanticEqual` for a value receiver, §1.1):
    /// identity objects by identity; operands from different branches or domains unequal;
    /// values of the same nominal domain componentwise over the key (value components by
    /// semantic equality, identity components by identity, immediates by value); array literals of
    /// one length element by element (§1.11); numbers by exact value; text, symbols and bytes by
    /// content; characters by scalar. Construction storage equals only itself.
    ///
    /// Bounded as [`representation_identical`] is.
    ///
    /// # Errors
    ///
    /// [`ComparisonExhausted`] when the working storage of a large comparison cannot be reserved.
    /// Flat and small values need none.
    pub fn semantic_equal(&self, heap: &Heap, a: Oop, b: Oop) -> Result<bool, ComparisonExhausted> {
        self.ctx().semantic_equal(heap, a, b)
    }

    /// The semantic hash (`semanticHash`, §1.7.5): a SmallInteger and a SmallFloat hash as numbers, a
    /// Character by scalar, a heap object answers its header hash, which for a completed value
    /// is the semantic hash cached at completion (`identityHash = hash`, §1.1) and for an
    /// identity object the definitive identity hash (§2.2). Construction storage answers its
    /// provisional allocation hash: hashing it is not meaningful (§1.3).
    pub fn semantic_hash(&self, heap: &Heap, oop: Oop) -> u32 {
        self.ctx().semantic_hash(heap, oop)
    }

    /// The equality domain of a value (immediates included); `None` for identity objects,
    /// the null word, the deferred pattern and undeclared classes.
    pub fn domain_of(&self, heap: &Heap, oop: Oop) -> Option<DomainId> {
        match self.ctx().classify(heap, oop) {
            Member::SmallInteger => Some(DomainId::NUMERIC),
            Member::Character => Some(DomainId::CHARACTER),
            Member::Value { repr, .. } => match repr {
                Repr::LargeInteger | Repr::Float | Repr::Fraction | Repr::ScaledDecimal => {
                    Some(DomainId::NUMERIC)
                }
                Repr::String => Some(DomainId::TEXT),
                Repr::Symbol => Some(DomainId::SYMBOL),
                Repr::ByteArray => Some(DomainId::BYTES),
                Repr::LiteralArray => Some(DomainId::LITERAL_ARRAY),
                Repr::Nominal(d) => Some(d),
                Repr::Undeclared => None,
            },
            Member::Opaque | Member::Identity => None,
        }
    }

    /// The number a numeric-domain member denotes; `None` for anything else (including
    /// uncompleted LargeInteger, Float, Fraction or ScaledDecimal storage, and a ScaledDecimal
    /// whose scale exceeds [`Number::MAX_SCALE`], which only a crafted image holds).
    pub fn number_of(&self, heap: &Heap, oop: Oop) -> Option<Number> {
        self.ctx().number_of(heap, oop)
    }

    /// The bytes that hold the magnitudes of the number `oop`, in whole words; none for anything that
    /// [`Values::number_of`] does not take for a number.
    pub fn number_length(&self, heap: &Heap, oop: Oop) -> usize {
        if Ctx::is_number(self.ctx().classify(heap, oop)) {
            number_words(heap, oop) * 8
        } else {
            0
        }
    }

    /// The Integer a SmallInteger or completed LargeInteger denotes.
    pub fn integer_of(&self, heap: &Heap, oop: Oop) -> Option<Integer> {
        self.ctx().integer_of(heap, oop)
    }

    /// The `f64` a Float holds, an immediate or a completed object.
    pub fn float_of(&self, heap: &Heap, oop: Oop) -> Option<f64> {
        self.ctx().float_of(heap, oop)
    }
}

impl Ctx {
    pub(crate) fn classify(&self, heap: &Heap, oop: Oop) -> Member {
        match oop.kind() {
            OopKind::Null | OopKind::Deferred => Member::Opaque,
            OopKind::SmallFloat => Member::Value {
                class: self.known.float,
                repr: Repr::Float,
                completed: true,
            },
            OopKind::SmallInteger => Member::SmallInteger,
            OopKind::Character => Member::Character,
            OopKind::Reference => {
                if heap.branch(oop) == Branch::Identity {
                    return Member::Identity;
                }
                let class = heap.class_index(oop);
                let k = &self.known;
                let repr = if class == k.large_integer {
                    Repr::LargeInteger
                } else if class == k.float {
                    Repr::Float
                } else if class == k.fraction {
                    Repr::Fraction
                } else if k.scaled_decimal == Some(class) {
                    Repr::ScaledDecimal
                } else if class == k.string {
                    Repr::String
                } else if class == k.symbol {
                    Repr::Symbol
                } else if class == k.byte_array {
                    Repr::ByteArray
                } else if class == k.literal_array {
                    Repr::LiteralArray
                } else {
                    heap.classes()
                        .get(class)
                        .and_then(|r| r.descriptor)
                        .and_then(|d| self.descriptor_domain(heap, d))
                        .map_or(Repr::Undeclared, Repr::Nominal)
                };
                Member::Value {
                    class,
                    repr,
                    completed: heap.is_completed(oop),
                }
            }
        }
    }

    pub(crate) fn is_number(m: Member) -> bool {
        matches!(
            m,
            Member::SmallInteger
                | Member::Value {
                    repr: Repr::LargeInteger | Repr::Float | Repr::Fraction | Repr::ScaledDecimal,
                    completed: true,
                    ..
                }
        )
    }

    pub(crate) fn integer_of(&self, heap: &Heap, oop: Oop) -> Option<Integer> {
        if let Some(v) = oop.small_integer_value() {
            return Some(Integer::from_i64(v));
        }
        (oop.is_reference()
            && heap.class_index(oop) == self.known.large_integer
            && heap.format(oop) == Format::Bytes
            && heap.is_completed(oop))
        .then(|| Integer::from_le_twos_complement(heap.bytes(oop)))
    }

    pub(crate) fn float_of(&self, heap: &Heap, oop: Oop) -> Option<f64> {
        if let Some(value) = oop.small_float_value() {
            return Some(value);
        }
        (oop.is_reference()
            && heap.class_index(oop) == self.known.float
            && heap.format(oop) == Format::Words
            && heap.len(oop) == 1
            && heap.is_completed(oop))
        .then(|| f64::from_bits(heap.word(oop, 0)))
    }

    pub(crate) fn number_of(&self, heap: &Heap, oop: Oop) -> Option<Number> {
        match self.classify(heap, oop) {
            Member::SmallInteger => Some(Number::Integer(Integer::from_i64(
                oop.small_integer_value().expect("small integer"),
            ))),
            Member::Value {
                repr: Repr::LargeInteger,
                completed: true,
                ..
            } => self.integer_of(heap, oop).map(Number::Integer),
            Member::Value {
                repr: Repr::Float,
                completed: true,
                ..
            } => self.float_of(heap, oop).map(Number::Float),
            Member::Value {
                repr: Repr::Fraction,
                completed: true,
                ..
            } => {
                let num = self.integer_of(heap, heap.slot(oop, 0))?;
                let den = self.integer_of(heap, heap.slot(oop, 1))?;
                Some(Number::Fraction(Rational::from_normalized(num, den)))
            }
            Member::Value {
                repr: Repr::ScaledDecimal,
                completed: true,
                ..
            } => {
                // Completion checked the three fields (`Ctx::complete_pointers`). A scale beyond
                // `Number::MAX_SCALE`, which only a crafted image holds (completion refuses it;
                // the loader checks no completion rule), makes the object no number: an O(1)
                // check where the value is used, instead of a walk over every loaded heap.
                let num = self.integer_of(heap, heap.slot(oop, 0))?;
                let den = self.integer_of(heap, heap.slot(oop, 1))?;
                let scale = u64::try_from(heap.slot(oop, 2).small_integer_value()?)
                    .ok()
                    .filter(|&scale| scale <= Number::MAX_SCALE)?;
                Some(Number::ScaledDecimal(
                    Rational::from_normalized(num, den),
                    scale,
                ))
            }
            _ => None,
        }
    }

    /// The numerator and the denominator of a completed number where they lie, the denominator of an Integer
    /// being 1; `None` for a Float, for a scale out of range and for whatever is no number. Two numbers that
    /// have them are equal exactly when these are, since each is in lowest terms (§1.8.4).
    fn parts_there(&self, heap: &Heap, oop: Oop, member: Member) -> Option<(Oop, Oop)> {
        let one = Oop::small_integer(1)?;
        let integer = |part: Oop| match self.classify(heap, part) {
            Member::SmallInteger
            | Member::Value {
                repr: Repr::LargeInteger,
                completed: true,
                ..
            } => Some(part),
            _ => None,
        };
        let Member::Value {
            repr,
            completed: true,
            ..
        } = member
        else {
            return integer(oop).map(|oop| (oop, one));
        };
        match repr {
            Repr::LargeInteger => Some((oop, one)),
            Repr::Fraction => Some((integer(heap.slot(oop, 0))?, integer(heap.slot(oop, 1))?)),
            Repr::ScaledDecimal => {
                let scale = u64::try_from(heap.slot(oop, 2).small_integer_value()?).ok()?;
                (scale <= Number::MAX_SCALE).then_some(())?;
                Some((integer(heap.slot(oop, 0))?, integer(heap.slot(oop, 1))?))
            }
            _ => None,
        }
    }

    #[inline(never)]
    pub(crate) fn semantic_equal(
        &self,
        heap: &Heap,
        a: Oop,
        b: Oop,
    ) -> Result<bool, ComparisonExhausted> {
        compare(Semantic(*self), heap, a, b)
    }

    /// `=` of `a` and `b` but for the parts that their equality key names (§1.7.3).
    #[inline(always)]
    fn semantic_look(&self, heap: &Heap, a: Oop, b: Oop) -> Look {
        if a == b {
            return Look::Same { words: 0 };
        }
        let (ma, mb) = (self.classify(heap, a), self.classify(heap, b));
        if Self::is_number(ma) && Self::is_number(mb) {
            let words = number_words(heap, a) + number_words(heap, b);
            if let (Some(x), Some(y)) =
                (self.parts_there(heap, a, ma), self.parts_there(heap, b, mb))
            {
                let same = same_integer(heap, x.0, y.0) && same_integer(heap, x.1, y.1);
                return Look::content(same, words);
            }
            // One of them is a Float, whose exact value no long number has.
            if words > FLOAT_WORDS {
                return Look::Different;
            }
            return match (self.number_of(heap, a), self.number_of(heap, b)) {
                (Some(x), Some(y)) => Look::content(numeric_equal(&x, &y), words),
                _ => Look::Different,
            };
        }
        match (ma, mb) {
            (
                Member::Value {
                    class: ca,
                    repr: ra,
                    completed: true,
                },
                Member::Value {
                    class: cb,
                    repr: rb,
                    completed: true,
                },
            ) => match (ra, rb) {
                (Repr::String, Repr::String)
                | (Repr::Symbol, Repr::Symbol)
                | (Repr::ByteArray, Repr::ByteArray) => same_content(heap, Format::Bytes, a, b),
                (Repr::LiteralArray, Repr::LiteralArray) if heap.len(a) == heap.len(b) => {
                    Look::Parts(Parts::fields(heap, a, b))
                }
                (Repr::Nominal(da), Repr::Nominal(db)) if da == db && ca == cb => {
                    match heap.format(a) {
                        format @ (Format::Bytes | Format::Words) => {
                            same_content(heap, format, a, b)
                        }
                        _ => self.key_parts(heap, ca, a, b),
                    }
                }
                _ => Look::Different,
            },
            // ADR-T01 D.4: two stand-ins of one remote object are identical, so equal (`==`
            // implies `=`), as an identity component of a value's key too.
            (Member::Identity, Member::Identity) => stand_ins_look(heap, a, b),
            _ => Look::Different,
        }
    }

    /// The parts of two values of `class` that its equality key names.
    fn key_parts(&self, heap: &Heap, class: ClassIndex, a: Oop, b: Oop) -> Look {
        let Some(descriptor) = heap.classes().get(class).and_then(|r| r.descriptor) else {
            return Look::Different;
        };
        if heap.len(a) != heap.len(b) {
            return Look::Different;
        }
        let key = heap.slot(descriptor, value_descriptor::EQUALITY_KEY);
        Look::Parts(Parts::key(heap, key, a, b))
    }

    pub(crate) fn semantic_hash(&self, heap: &Heap, oop: Oop) -> u32 {
        match oop.kind() {
            OopKind::SmallInteger => {
                small_integer_hash(oop.small_integer_value().expect("small integer"), self.salt)
            }
            OopKind::Character => {
                let mut mixer = Mixer::new(self.salt, PrivilegedDomain::Character.id());
                mixer.word(oop.character_value().expect("character") as u64);
                mixer.finish()
            }
            OopKind::SmallFloat => {
                crate::numeric::float_hash(oop.small_float_value().expect("small float"), self.salt)
            }
            OopKind::Reference => heap.ident_hash(oop),
            OopKind::Null | OopKind::Deferred => 0,
        }
    }
}

/// More words than the exact value of a Float takes: 1,074 bits in the denominator and 1,024 in the numerator.
const FLOAT_WORDS: usize = 64;

/// Whether two completed integers are the same: one word, or the same bytes, since each has one
/// representation (§1.8). Nothing is copied: a number may be as long as the heap has room.
fn same_integer(heap: &Heap, a: Oop, b: Oop) -> bool {
    a == b || (a.is_reference() && b.is_reference() && heap.bytes(a) == heap.bytes(b))
}

/// The words that hold the magnitudes of a number, which a comparison of it reads. Its fields are read, so it
/// is asked of what is known to be one.
pub(crate) fn number_words(heap: &Heap, number: Oop) -> usize {
    if !number.is_reference() {
        return 0;
    }
    match heap.format(number) {
        Format::Bytes => heap.len(number) / 8,
        Format::Words => heap.len(number),
        // A Fraction or a ScaledDecimal: its integers.
        _ => (0..heap.len(number))
            .map(|i| heap.slot(number, i))
            .filter(|part| part.is_reference())
            .map(|integer| heap.len(integer) / 8)
            .sum(),
    }
}
