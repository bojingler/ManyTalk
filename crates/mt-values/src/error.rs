//! Errors of declaration (§1.7.1), completion (§1.9.1) and state restoration.

use std::fmt;

use mt_core::{ClassIndex, Format};
use mt_heap::AllocError;

use crate::domain::{Constraint, DomainsExhausted, PrivilegedDomain};

/// Which part of a declaration an entry belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeclarationPart {
    /// `fields`.
    Fields,
    /// `equality_key`.
    EqualityKey,
    /// The field side of a `constraints` pair.
    ConstraintField,
    /// The constraint side of a `constraints` pair.
    ConstraintName,
}

/// Why a value declaration was rejected; nothing is established on rejection (§1.7.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeclarationError {
    /// The class index has no record.
    NoSuchClass(ClassIndex),
    /// The class record is in the identity branch.
    NotAValueClass(ClassIndex),
    /// The class already has a descriptor; a changed declaration needs a new class (§1.10).
    AlreadyDeclared(ClassIndex),
    /// An entry of the given part is not a completed Symbol.
    NotASymbol {
        /// The part of the declaration.
        part: DeclarationPart,
        /// Position within that part.
        index: usize,
    },
    /// A field name appears twice.
    DuplicateField {
        /// Position of the second occurrence in `fields`.
        index: usize,
    },
    /// A key entry names no declared field.
    UnknownKeyField {
        /// Position in `equality_key`.
        index: usize,
    },
    /// A key entry repeats an earlier one.
    RepeatedKeyField {
        /// Position of the repetition in `equality_key`.
        index: usize,
    },
    /// A constraint names no declared field.
    UnknownConstraintField {
        /// Position in `constraints`.
        index: usize,
    },
    /// Two constraints name the same field.
    RepeatedConstraintField {
        /// Position of the repetition in `constraints`.
        index: usize,
    },
    /// A constraint is outside the vocabulary `#number #integer #text #value #identity`.
    UnknownConstraint {
        /// Position in `constraints`.
        index: usize,
    },
    /// The number of fields differs from the class's named slots.
    FieldCountMismatch {
        /// Fields declared.
        declared: usize,
        /// `ClassRecord::instance_size`.
        instance_size: u32,
    },
    /// A byte or word class declares fields; its content is its representation.
    FieldsOnIndexedRepresentation(Format),
    /// The class is not the known class of that privileged domain (§1.8.1: ordinary
    /// declarations cannot join an exceptional domain).
    PrivilegedDomainNotAllowed(PrivilegedDomain),
    /// The class is a known member of a privileged domain and must declare it.
    PrivilegedClassRequiresDomain(PrivilegedDomain),
    /// The class record's format does not match the privileged representation.
    PrivilegedFormatMismatch {
        /// The format the representation needs.
        expected: Format,
        /// The format of the class record.
        found: Format,
    },
    /// No nominal domain id is left.
    DomainsExhausted,
    /// Allocating the descriptor failed.
    Alloc(AllocError),
}

impl From<DomainsExhausted> for DeclarationError {
    fn from(_: DomainsExhausted) -> DeclarationError {
        DeclarationError::DomainsExhausted
    }
}

impl From<AllocError> for DeclarationError {
    fn from(e: AllocError) -> DeclarationError {
        DeclarationError::Alloc(e)
    }
}

impl fmt::Display for DeclarationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DeclarationError::NoSuchClass(c) => write!(f, "class index {} has no record", c.get()),
            DeclarationError::NotAValueClass(c) => {
                write!(f, "class {} is not in the value branch", c.get())
            }
            DeclarationError::AlreadyDeclared(c) => {
                write!(f, "class {} already has a value descriptor", c.get())
            }
            DeclarationError::NotASymbol { part, index } => {
                write!(f, "{part:?} entry {index} is not a completed Symbol")
            }
            DeclarationError::DuplicateField { index } => write!(f, "field {index} repeats a name"),
            DeclarationError::UnknownKeyField { index } => {
                write!(f, "key entry {index} names no declared field")
            }
            DeclarationError::RepeatedKeyField { index } => {
                write!(f, "key entry {index} repeats a field")
            }
            DeclarationError::UnknownConstraintField { index } => {
                write!(f, "constraint {index} names no declared field")
            }
            DeclarationError::RepeatedConstraintField { index } => {
                write!(f, "constraint {index} repeats a field")
            }
            DeclarationError::UnknownConstraint { index } => {
                write!(f, "constraint {index} is outside the vocabulary")
            }
            DeclarationError::FieldCountMismatch {
                declared,
                instance_size,
            } => write!(
                f,
                "{declared} fields declared for a class with {instance_size} named slots"
            ),
            DeclarationError::FieldsOnIndexedRepresentation(format) => {
                write!(f, "a {format:?} class declares fields")
            }
            DeclarationError::PrivilegedDomainNotAllowed(d) => {
                write!(f, "only the known class may join the #{} domain", d.name())
            }
            DeclarationError::PrivilegedClassRequiresDomain(d) => {
                write!(
                    f,
                    "a member class of the #{} domain must declare it",
                    d.name()
                )
            }
            DeclarationError::PrivilegedFormatMismatch { expected, found } => {
                write!(
                    f,
                    "privileged representation needs {expected:?}, class has {found:?}"
                )
            }
            DeclarationError::DomainsExhausted => DomainsExhausted.fmt(f),
            DeclarationError::Alloc(e) => write!(f, "descriptor allocation failed: {e}"),
        }
    }
}

impl std::error::Error for DeclarationError {}

/// Why completion was refused (§1.9.1); the object stays construction storage and nothing is
/// observable (§1.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CompletionError {
    /// An immediate, the null word or the deferred pattern: nothing to complete.
    NotAHeapObject,
    /// The object is in the identity branch.
    NotValueBranch,
    /// The value is already completed; its hash never changes afterwards (§1.7.5).
    AlreadyCompleted,
    /// The object is an ephemeron (format kind 5), which is never a value's (ADR-023 D.1; slice
    /// WS-W2.2): the heap's completion refuses it.
    Ephemeron,
    /// The class has no value descriptor.
    NoDescriptor(ClassIndex),
    /// The object's shape does not match its descriptor.
    RepresentationMismatch {
        /// Elements the descriptor requires.
        expected: usize,
        /// Elements the object has.
        found: usize,
    },
    /// A field still holds the null word.
    FieldNotInitialised {
        /// The slot index.
        field: usize,
    },
    /// A field holds a deferred reference (§25; never admissible in a value).
    DeferredReference {
        /// The slot index.
        field: usize,
    },
    /// A field refers to the object itself (a direct value-to-value cycle, §1.4).
    DirectCycle {
        /// The slot index.
        field: usize,
    },
    /// A field holds construction storage (an unfinished value, §1.7.3).
    UnfinishedComponent {
        /// The slot index.
        field: usize,
    },
    /// A declared constraint does not hold.
    ConstraintViolated {
        /// The slot index.
        field: usize,
        /// The constraint.
        constraint: Constraint,
    },
    /// A String or Symbol holds bytes that are not UTF-8.
    InvalidUtf8,
    /// A LargeInteger holds a non-minimal encoding or a value that fits a SmallInteger.
    InvalidLargeInteger,
    /// A Float is not exactly one word.
    InvalidFloat,
    /// A Fraction is not a ratio of Integers in lowest terms with a positive denominator.
    InvalidFraction,
    /// A ScaledDecimal is not such a ratio followed by a scale from 0 to `Number::MAX_SCALE`
    /// (D175).
    InvalidScaledDecimal,
    /// The system has no memory to check the parts of a Fraction or a ScaledDecimal with.
    NoMemory,
    /// An element of a LiteralArray is none of what an array literal may hold (§1.11): a number, a
    /// character, a symbol, a string, a byte sequence, `nil`, `true`, `false` or another array
    /// literal, each of exactly the class of its domain.
    NotALiteralElement {
        /// The element's index, from 0.
        field: usize,
    },
}

impl From<mt_heap::CompletionError> for CompletionError {
    fn from(e: mt_heap::CompletionError) -> CompletionError {
        match e {
            mt_heap::CompletionError::NotValueBranch => CompletionError::NotValueBranch,
            mt_heap::CompletionError::AlreadyCompleted => CompletionError::AlreadyCompleted,
            mt_heap::CompletionError::Ephemeron => CompletionError::Ephemeron,
        }
    }
}

impl fmt::Display for CompletionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CompletionError::NotAHeapObject => f.write_str("not a heap object"),
            CompletionError::NotValueBranch => f.write_str("not in the value branch"),
            CompletionError::Ephemeron => f.write_str("an ephemeron is never a value"),
            CompletionError::AlreadyCompleted => f.write_str("already completed"),
            CompletionError::NoDescriptor(c) => {
                write!(f, "class {} has no value descriptor", c.get())
            }
            CompletionError::RepresentationMismatch { expected, found } => {
                write!(
                    f,
                    "descriptor expects {expected} elements, object has {found}"
                )
            }
            CompletionError::FieldNotInitialised { field } => {
                write!(f, "field {field} is not initialised")
            }
            CompletionError::DeferredReference { field } => {
                write!(f, "field {field} holds a deferred reference")
            }
            CompletionError::DirectCycle { field } => {
                write!(f, "field {field} refers to the value itself")
            }
            CompletionError::UnfinishedComponent { field } => {
                write!(f, "field {field} holds construction storage")
            }
            CompletionError::ConstraintViolated { field, constraint } => {
                write!(f, "field {field} violates #{}", constraint.name())
            }
            CompletionError::InvalidUtf8 => f.write_str("text bytes are not UTF-8"),
            CompletionError::InvalidLargeInteger => {
                f.write_str("not a minimal LargeInteger encoding outside the SmallInteger range")
            }
            CompletionError::InvalidFloat => f.write_str("a Float is exactly one word"),
            CompletionError::InvalidFraction => f.write_str(
                "not a Fraction of Integers in lowest terms with a positive denominator",
            ),
            CompletionError::NotALiteralElement { field } => write!(
                f,
                "element {} is nothing an array literal may hold: a number, a character, a symbol, a string, a byte array, nil, true, false or another array literal (§1.11)",
                field + 1
            ),
            CompletionError::InvalidScaledDecimal => f.write_str(
                "not a ScaledDecimal of Integers in lowest terms with a positive denominator \
                 and a scale from 0 to 1000",
            ),
            CompletionError::NoMemory => {
                f.write_str("the system has no memory to check the parts of a long number with")
            }
        }
    }
}

impl std::error::Error for CompletionError {}

/// Why a privileged byte value could not be created.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ByteValueError {
    /// The class is not String, Symbol or ByteArray.
    NotAByteValueClass(ClassIndex),
    /// Text that is not UTF-8.
    InvalidUtf8,
    /// Allocation failed.
    Alloc(AllocError),
}

impl From<AllocError> for ByteValueError {
    fn from(e: AllocError) -> ByteValueError {
        ByteValueError::Alloc(e)
    }
}

impl fmt::Display for ByteValueError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ByteValueError::NotAByteValueClass(c) => {
                write!(f, "class {} is not String, Symbol or ByteArray", c.get())
            }
            ByteValueError::InvalidUtf8 => f.write_str("text bytes are not UTF-8"),
            ByteValueError::Alloc(e) => write!(f, "allocation failed: {e}"),
        }
    }
}

impl std::error::Error for ByteValueError {}

/// Why persisted [`crate::ValuesState`] bytes were rejected.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StateError {
    /// Not exactly [`crate::ValuesState::BYTES`] bytes.
    BadLength(usize),
    /// A state format version this crate does not read.
    UnsupportedVersion(u64),
    /// The next domain id is outside the nominal range.
    DomainOutOfRange(u64),
}

impl fmt::Display for StateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StateError::BadLength(n) => write!(f, "values state has {n} bytes"),
            StateError::UnsupportedVersion(v) => write!(f, "unsupported values state version {v}"),
            StateError::DomainOutOfRange(d) => write!(f, "next domain id {d} out of range"),
        }
    }
}

impl std::error::Error for StateError {}

/// Why a loaded class table has no single `ScaledDecimal`
/// ([`crate::KnownClasses::with_scaled_decimal_of`]; the administrator's decision D175).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NumericClassError {
    /// Two classes besides the four other numeric ones declare the numeric domain.
    Ambiguous(ClassIndex, ClassIndex),
    /// The class that does is not a pointer class of three fields.
    Shape(ClassIndex),
}

impl fmt::Display for NumericClassError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            NumericClassError::Ambiguous(a, b) => write!(
                f,
                "the classes {} and {} both declare the numeric domain; only ScaledDecimal may",
                a.get(),
                b.get()
            ),
            NumericClassError::Shape(c) => write!(
                f,
                "the class {} declares the numeric domain but is no ScaledDecimal of three fields",
                c.get()
            ),
        }
    }
}

impl std::error::Error for NumericClassError {}
