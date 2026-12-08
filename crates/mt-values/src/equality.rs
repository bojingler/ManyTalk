//! Semantic equality and hashing (§1.1, §1.7.3–1.7.5, §1.8): protected operations that read
//! descriptors and fields through the heap and never dispatch to application code.

use mt_core::{Branch, ClassIndex, Format, Oop, OopKind};
use mt_heap::Heap;

use crate::bigint::Integer;
use crate::domain::{DomainId, PrivilegedDomain};
use crate::hash::Mixer;
use crate::numeric::{Number, Rational, numeric_equal, numeric_hash};
use crate::{Ctx, Values};

/// What an oop is to the equality relation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Member {
    /// The null word, the deferred pattern or the reserved SmallFloat: never equal to anything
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
    /// A declared value class of a nominal domain.
    Nominal(DomainId),
    /// A value class without a descriptor (never completed through this crate).
    Undeclared,
}

/// Representation identity (`identityEqual` for a value receiver, §1.1–1.2): the same word, or
/// two completed values of the same class whose representations are identical — byte and word
/// representations equal element for element (a Float's bits, so `0.0` and `-0.0` differ and the
/// canonical NaN equals itself), and pointer fields pairwise the same identity object or
/// identical values, every field, not only the equality key. §1.4's acyclicity makes the
/// recursion terminate. Two different immediates are never identical: an immediate's encoding is
/// its representation. Defined by representations, never by allocations, so a value and any copy
/// the runtime makes of it are identical. Construction storage is identical only to itself.
///
/// **Stand-ins** (ADR-T01 D.4; the decision T10; slice tessera-hood-standin): two objects with
/// H0's `REMOTE` are identical when their bodies — the OID and the timeline — are equal
/// ([`stand_ins_identical`]), whatever their words, so that a value whose field holds a stand-in
/// is identical to one holding another stand-in of the same remote object; a stand-in is never
/// identical to anything else.
pub fn representation_identical(heap: &Heap, a: Oop, b: Oop) -> bool {
    if a == b {
        return true;
    }
    if !(a.is_reference() && b.is_reference()) {
        return false;
    }
    let (ha, hb) = (heap.header0(a), heap.header0(b));
    if ha.remote() || hb.remote() {
        return ha.remote() && hb.remote() && same_body(heap, a, b);
    }
    let is_value = |h: mt_core::Header0| h.branch() == Branch::Value && h.completed();
    if !is_value(ha) || !is_value(hb) || ha.class_index() != hb.class_index() {
        return false;
    }
    let format = heap.format(a);
    if format != heap.format(b) {
        return false;
    }
    match format {
        Format::Bytes => heap.bytes(a) == heap.bytes(b),
        Format::Words => {
            heap.len(a) == heap.len(b)
                && (0..heap.len(a)).all(|i| heap.word(a, i) == heap.word(b, i))
        }
        _ => {
            heap.len(a) == heap.len(b)
                && (0..heap.len(a))
                    .all(|i| representation_identical(heap, heap.slot(a, i), heap.slot(b, i)))
        }
    }
}

/// Whether `a` and `b` are two stand-ins of one remote object (ADR-T01 D.4; slice
/// tessera-hood-standin): both references with H0's `REMOTE`, their 24-byte bodies — the OID and
/// the timeline (`mt_core::layout::stand_in`) — equal. The identity of a stand-in is its body's,
/// never its allocation's.
pub fn stand_ins_identical(heap: &Heap, a: Oop, b: Oop) -> bool {
    heap.is_remote(a) && heap.is_remote(b) && same_body(heap, a, b)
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
    /// semantic equality, identity components by identity, immediates by value); numbers by
    /// exact value; text, symbols and bytes by content; characters by scalar. Construction
    /// storage equals only itself.
    pub fn semantic_equal(&self, heap: &Heap, a: Oop, b: Oop) -> bool {
        self.ctx().semantic_equal(heap, a, b)
    }

    /// The semantic hash (`semanticHash`, §1.7.5): a SmallInteger hashes as a number, a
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

    /// The Integer a SmallInteger or completed LargeInteger denotes.
    pub fn integer_of(&self, heap: &Heap, oop: Oop) -> Option<Integer> {
        self.ctx().integer_of(heap, oop)
    }

    /// The `f64` a completed Float holds.
    pub fn float_of(&self, heap: &Heap, oop: Oop) -> Option<f64> {
        self.ctx().float_of(heap, oop)
    }
}

impl Ctx {
    pub(crate) fn classify(&self, heap: &Heap, oop: Oop) -> Member {
        match oop.kind() {
            OopKind::Null | OopKind::Deferred | OopKind::SmallFloat => Member::Opaque,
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

    fn is_number(m: Member) -> bool {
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

    pub(crate) fn semantic_equal(&self, heap: &Heap, a: Oop, b: Oop) -> bool {
        if a == b {
            return true;
        }
        let (ma, mb) = (self.classify(heap, a), self.classify(heap, b));
        if Self::is_number(ma) && Self::is_number(mb) {
            return match (self.number_of(heap, a), self.number_of(heap, b)) {
                (Some(x), Some(y)) => numeric_equal(&x, &y),
                _ => false,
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
                | (Repr::ByteArray, Repr::ByteArray) => heap.bytes(a) == heap.bytes(b),
                (Repr::Nominal(da), Repr::Nominal(db)) if da == db && ca == cb => {
                    match heap.format(a) {
                        Format::Bytes => heap.bytes(a) == heap.bytes(b),
                        Format::Words => {
                            heap.len(a) == heap.len(b)
                                && (0..heap.len(a)).all(|i| heap.word(a, i) == heap.word(b, i))
                        }
                        _ => self.key_fields_equal(heap, ca, a, b),
                    }
                }
                _ => false,
            },
            // ADR-T01 D.4: two stand-ins of one remote object are identical, so equal (`==`
            // implies `=`), as an identity component of a value's key too.
            (Member::Identity, Member::Identity) => stand_ins_identical(heap, a, b),
            _ => false,
        }
    }

    fn key_fields_equal(&self, heap: &Heap, class: ClassIndex, a: Oop, b: Oop) -> bool {
        let Some(descriptor) = heap.classes().get(class).and_then(|r| r.descriptor) else {
            return false;
        };
        let n = heap.len(a);
        if n != heap.len(b) {
            return false;
        }
        self.descriptor_key(heap, descriptor)
            .into_iter()
            .all(|i| i < n && self.semantic_equal(heap, heap.slot(a, i), heap.slot(b, i)))
    }

    pub(crate) fn semantic_hash(&self, heap: &Heap, oop: Oop) -> u32 {
        match oop.kind() {
            OopKind::SmallInteger => numeric_hash(
                &Number::Integer(Integer::from_i64(
                    oop.small_integer_value().expect("small integer"),
                )),
                self.salt,
            ),
            OopKind::Character => {
                let mut mixer = Mixer::new(self.salt, PrivilegedDomain::Character.id());
                mixer.word(oop.character_value().expect("character") as u64);
                mixer.finish()
            }
            OopKind::Reference => heap.ident_hash(oop),
            OopKind::Null | OopKind::Deferred | OopKind::SmallFloat => 0,
        }
    }
}
