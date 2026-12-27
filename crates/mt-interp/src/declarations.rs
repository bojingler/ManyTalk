//! What an offerable restart declares of its parameters, and whether an argument fits it
//! (§19.12.2; ADR-041 D).
//!
//! A program declares the parameters as an Array of Associations from a name to a kind,
//! `{ #replacement -> #completedValue }`. [`declare`] copies it into the array literal of its
//! pairs, `#(#(replacement completedValue))`: a completed value, which nothing changes afterwards
//! and which passes every boundary as itself. The activation that establishes the restart holds it
//! where that of a local one holds `nil`; descriptions and offers carry it.
//!
//! | Kind | Its instances |
//! |---|---|
//! | `scalar` | A number, a character, `nil`, `true`, `false` |
//! | `immutableText`, `immutableBytes` | A String or Symbol; a ByteArray |
//! | `completedValue` | Any completed value, those above among them |
//! | `admissibleReference` | An object with identity |
//! | `#(optional kind)` | `nil`, and the instances of the kind |
//! | `#(boundedSequence kind n)` | An array literal or read-only Array of at most `n` of the kind |
//!
//! `optional` and `boundedSequence` alone are of any completed value, the sequence of at most
//! [`SEQUENCE_LIMIT`].
//!
//! [`satisfies`] and [`arguments_satisfy`] compare representations: they send nothing, allocate
//! nothing in the heap and ask no authority. Whether an argument, or a reference within one, may be
//! passed to the offering process is another question (§7), for the boundary engine; an answer
//! needs both (§19.12.5).

use std::collections::BTreeSet;

use mt_authority::AccessFault;
use mt_core::layout::{association_object, well_known_classes};
use mt_core::{AllocationClass, Branch, FaultOperation, Format, InjectionPoint, Oop, Tag};
use mt_heap::Heap;
use mt_process::Process;

use crate::placeholders::global_names;
use crate::primitives::objects::descends_from;
use crate::primitives::read_arguments;
use crate::runtime::{AllocFault, rt_set_slot};
use crate::{Interpreter, VmError};

/// The most elements of a sequence whose kind names no bound; also the encoder's limit
/// (`mt_facilities::failure::Limits::sequence_len`).
pub const SEQUENCE_LIMIT: usize = 1024;

/// How deep `optional` and `boundedSequence` may be nested in one kind. It ends the reading of an
/// Array that contains itself.
const KIND_DEPTH: usize = 8;

/// A kind, read from its declaration.
enum Kind {
    Scalar,
    ImmutableText,
    ImmutableBytes,
    CompletedValue,
    AdmissibleReference,
    Optional(Box<Kind>),
    BoundedSequence(Box<Kind>, usize),
}

impl Kind {
    /// The kind that `declared` names, a completed value; `None` for one that is not supported:
    /// the names are [`ANSWER_KINDS`](mt_core::layout::exception_escape_schema::ANSWER_KINDS).
    fn of(interp: &Interpreter, heap: &Heap, declared: Oop, depth: usize) -> Option<Kind> {
        let symbol = |oop| {
            interp
                .is_instance_of_well_known(heap, oop, well_known_classes::SYMBOL)
                .then(|| heap.bytes(oop))
        };
        if let Some(name) = symbol(declared) {
            return Some(match name {
                b"scalar" => Kind::Scalar,
                b"immutableText" => Kind::ImmutableText,
                b"immutableBytes" => Kind::ImmutableBytes,
                b"completedValue" => Kind::CompletedValue,
                b"admissibleReference" => Kind::AdmissibleReference,
                b"optional" => Kind::Optional(Box::new(Kind::CompletedValue)),
                b"boundedSequence" => {
                    Kind::BoundedSequence(Box::new(Kind::CompletedValue), SEQUENCE_LIMIT)
                }
                _ => return None,
            });
        }
        if depth == 0
            || !interp.is_instance_of_well_known(heap, declared, well_known_classes::LITERAL_ARRAY)
        {
            return None;
        }
        let len = heap.len(declared);
        if !(2..=3).contains(&len) {
            return None;
        }
        let of = Box::new(Kind::of(interp, heap, heap.slot(declared, 1), depth - 1)?);
        match (symbol(heap.slot(declared, 0))?, len) {
            (b"optional", 2) => Some(Kind::Optional(of)),
            (b"boundedSequence", 3) => {
                let bound = heap.slot(declared, 2).small_integer_value()?;
                Some(Kind::BoundedSequence(of, usize::try_from(bound).ok()?))
            }
            _ => None,
        }
    }

    /// Whether `argument` is an instance.
    fn accepts(&self, interp: &Interpreter, heap: &Heap, argument: Oop) -> bool {
        match self {
            Kind::Scalar => is_scalar(interp, heap, argument),
            Kind::ImmutableText => is_text(interp, heap, argument),
            Kind::ImmutableBytes => is_bytes(interp, heap, argument),
            Kind::CompletedValue => is_completed_value(heap, argument),
            Kind::AdmissibleReference => {
                argument.is_reference() && heap.branch(argument) == Branch::Identity
            }
            Kind::Optional(kind) => argument == interp.nil || kind.accepts(interp, heap, argument),
            Kind::BoundedSequence(kind, bound) => {
                is_sequence(interp, heap, argument)
                    && heap.len(argument) <= *bound
                    && (0..heap.len(argument))
                        .all(|index| kind.accepts(interp, heap, heap.slot(argument, index)))
            }
        }
    }
}

// The three below and `is_sequence` are the encoder's too (`mt_facilities::failure`): a kind means the
// same in an escape schema and in a declaration.

/// Whether `value` is a scalar (§19.11.4): an immediate, `nil`, `true`, `false`, or a number of any
/// representation (§1.8.4).
pub fn is_scalar(interp: &Interpreter, heap: &Heap, value: Oop) -> bool {
    if !value.is_reference()
        || [interp.nil, interp.true_object, interp.false_object].contains(&value)
    {
        return true;
    }
    let class = heap.class_index(value);
    heap.is_completed(value)
        && interp.known_classes().is_some_and(|known| {
            [known.float, known.large_integer, known.fraction].contains(&class)
                || known.scaled_decimal == Some(class)
        })
}

/// Whether `value` is a completed String or Symbol.
pub fn is_text(interp: &Interpreter, heap: &Heap, value: Oop) -> bool {
    let instance = |class| interp.is_instance_of_well_known(heap, value, class);
    value.is_reference()
        && heap.is_completed(value)
        && (instance(well_known_classes::STRING) || instance(well_known_classes::SYMBOL))
}

/// Whether `value` may be the report of a restart, immutable text for people (§5.5.2, §19.12.2): a
/// completed instance of String or of a class below it, Symbol among them. What such a class of an
/// application completes need not be UTF-8, as a String is (§1.8), so its bytes are looked at: a
/// description cuts a long report into a String. Asks the object nothing.
pub(crate) fn is_report(interp: &Interpreter, heap: &Heap, value: Oop) -> bool {
    is_text(interp, heap, value)
        || (value.is_reference()
            && heap.is_completed(value)
            && heap.format(value) == Format::Bytes
            && std::str::from_utf8(heap.bytes(value)).is_ok()
            && interp
                .well_known_class(well_known_classes::STRING)
                .and_then(|string| interp.class_object(heap, string).ok())
                .zip(interp.class_of(heap, value).ok())
                .is_some_and(|(string, class)| descends_from(interp, heap, class, string)))
}

/// Whether `value` is a completed ByteArray.
pub fn is_bytes(interp: &Interpreter, heap: &Heap, value: Oop) -> bool {
    value.is_reference()
        && heap.is_completed(value)
        && interp.is_instance_of_well_known(heap, value, well_known_classes::BYTE_ARRAY)
}

/// Whether `value` is a completed value (§1.3), whatever references it embeds.
fn is_completed_value(heap: &Heap, value: Oop) -> bool {
    !value.is_reference() || (heap.branch(value) == Branch::Value && heap.is_completed(value))
}

/// Whether `value` is a sequence nobody can change: an array literal, or a read-only Array
/// (`asReadOnlyCopy`), which may hold references. Completion and the read-only copy give the tag.
pub fn is_sequence(interp: &Interpreter, heap: &Heap, value: Oop) -> bool {
    interp.is_array(heap, value) && heap.tag(value) == Tag::VALUE
}

/// Whether `argument` is an instance of `kind`: the kind of a parameter in a checked declaration,
/// or the Symbol by which an escape schema names that of a resumption value (§19.11.2). Of a kind
/// that is not supported nothing is an instance. The module says what else an answer needs.
pub fn satisfies(interp: &Interpreter, heap: &Heap, kind: Oop, argument: Oop) -> bool {
    Kind::of(interp, heap, kind, KIND_DEPTH).is_some_and(|k| k.accepts(interp, heap, argument))
}

/// Whether `arguments` fit `declaration`, which [`declare`] answered: as many as it has parameters,
/// and each an instance of its parameter's kind ([`satisfies`]).
pub fn arguments_satisfy(
    interp: &Interpreter,
    heap: &Heap,
    declaration: Oop,
    arguments: &[Oop],
) -> bool {
    heap.len(declaration) == arguments.len()
        && arguments.iter().enumerate().all(|(index, &argument)| {
            let kind = heap.slot(heap.slot(declaration, index), 1);
            satisfies(interp, heap, kind, argument)
        })
}

/// The checked copy of `declaration` for a restart whose block takes `parameters` arguments, or
/// `None` when it is no declaration of so many parameters: an Array of Associations from a name, a
/// Symbol that no other parameter has, to a kind of the module's table, whose compound kinds are
/// Arrays too. An Array is read with the authority of `process`; a refusal of that is the
/// [`AccessFault`].
pub fn declare(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    declaration: Oop,
    parameters: usize,
) -> Result<Result<Option<Oop>, AccessFault>, VmError> {
    let draft = match Draft::read(interp, heap, process, declaration, parameters) {
        Ok(Some(draft)) => draft,
        Ok(None) => return Ok(Ok(None)),
        Err(fault) => return Ok(Err(fault)),
    };
    let copy = draft.build(interp, heap, process)?;
    Ok(Ok(copy.filter(|&copy| is_supported(interp, heap, copy))))
}

/// The declaration of a restart that resumes a signal, as an offer lists it: one parameter `value` of
/// `kind`, the Symbol by which an escape schema names it (§19.12.2).
pub fn of_resumption(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    kind: Oop,
) -> Result<Oop, VmError> {
    let mark = interp.scratch.len();
    interp.scratch.push(kind);
    let built = interp.intern(heap, process, b"value").and_then(|name| {
        let kind = std::mem::replace(&mut interp.scratch[mark], name);
        interp.scratch.push(kind);
        literal_of_the_last(interp, heap, process, 2)?;
        literal_of_the_last(interp, heap, process, 1)
    });
    let declaration = interp.scratch[mark];
    interp.scratch.truncate(mark);
    match built? {
        true => Ok(declaration),
        false => Err(VmError::Layout("the kind of a resumption value")),
    }
}

/// Whether `value` is a declaration of `parameters` parameters as [`declare`] answers it: an array
/// literal of so many pairs, each a name of its own and a supported kind. Whoever holds a
/// declaration may read it by its places then.
pub fn is_checked(interp: &Interpreter, heap: &Heap, value: Oop, parameters: usize) -> bool {
    let literal = |oop, len| {
        interp.is_instance_of_well_known(heap, oop, well_known_classes::LITERAL_ARRAY)
            && heap.is_completed(oop)
            && heap.len(oop) == len
    };
    literal(value, parameters)
        && (0..parameters).all(|index| literal(heap.slot(value, index), 2))
        && is_supported(interp, heap, value)
}

/// Whether the pairs of `declaration`, a completed value, have Symbols of their own as names and
/// supported kinds.
fn is_supported(interp: &Interpreter, heap: &Heap, declaration: Oop) -> bool {
    let mut names = BTreeSet::new();
    (0..heap.len(declaration)).all(|index| {
        let pair = heap.slot(declaration, index);
        let (name, kind) = (heap.slot(pair, 0), heap.slot(pair, 1));
        interp.is_instance_of_well_known(heap, name, well_known_classes::SYMBOL)
            && names.insert(heap.bytes(name))
            && Kind::of(interp, heap, kind, KIND_DEPTH).is_some()
    })
}

/// What a declaration's Arrays hold, read before anything is allocated: the array literals to make,
/// innermost first.
#[derive(Default)]
struct Draft {
    /// The elements that are taken as they are, in order.
    leaves: Vec<Oop>,
    steps: Vec<Step>,
}

/// One step of [`Draft::build`], on a stack of oops.
enum Step {
    /// Push the next leaf.
    Leaf,
    /// Replace the last so many by the array literal of them.
    Literal(usize),
}

impl Draft {
    fn read(
        interp: &Interpreter,
        heap: &Heap,
        process: &mut Process,
        declaration: Oop,
        parameters: usize,
    ) -> Result<Option<Draft>, AccessFault> {
        if !interp.is_array(heap, declaration)
            || interp.logical_len(heap, declaration) != parameters
        {
            return Ok(None);
        }
        let association = interp.global_class(heap, global_names::ASSOCIATION);
        let mut draft = Draft::default();
        for pair in read_arguments(interp, heap, process, declaration, parameters)? {
            if association.is_none()
                || heap.class_index_of(pair) != association
                || !heap.is_completed(pair)
            {
                return Ok(None);
            }
            draft.leaf(heap.slot(pair, association_object::KEY));
            let kind = heap.slot(pair, association_object::VALUE);
            if !draft.kind(interp, heap, process, kind, KIND_DEPTH)? {
                return Ok(None);
            }
            draft.steps.push(Step::Literal(2));
        }
        draft.steps.push(Step::Literal(parameters));
        Ok(Some(draft))
    }

    fn leaf(&mut self, oop: Oop) {
        self.leaves.push(oop);
        self.steps.push(Step::Leaf);
    }

    /// Reads one kind; `false` for an Array that is none by its size or depth. Every other object
    /// is a leaf, which an array literal refuses or [`Kind::of`] judges.
    fn kind(
        &mut self,
        interp: &Interpreter,
        heap: &Heap,
        process: &mut Process,
        kind: Oop,
        depth: usize,
    ) -> Result<bool, AccessFault> {
        if !interp.is_instance_of_well_known(heap, kind, well_known_classes::ARRAY) {
            self.leaf(kind);
            return Ok(true);
        }
        let len = interp.logical_len(heap, kind);
        if depth == 0 || !(2..=3).contains(&len) {
            return Ok(false);
        }
        let elements = read_arguments(interp, heap, process, kind, len)?;
        self.leaf(elements[0]);
        if !self.kind(interp, heap, process, elements[1], depth - 1)? {
            return Ok(false);
        }
        if let Some(&bound) = elements.get(2) {
            self.leaf(bound);
        }
        self.steps.push(Step::Literal(len));
        Ok(true)
    }

    /// Makes the array literals; `None` when one cannot hold an element (§1.11). Each allocation is
    /// a point at which a collection may move what is held, so all of it lies in the interpreter's
    /// `scratch`.
    fn build(
        self,
        interp: &mut Interpreter,
        heap: &mut Heap,
        process: &mut Process,
    ) -> Result<Option<Oop>, VmError> {
        let mark = interp.scratch.len();
        interp.scratch.extend_from_slice(&self.leaves);
        let mut leaves = mark..interp.scratch.len();
        let mut built = Ok(true);
        for step in self.steps {
            match step {
                Step::Leaf => {
                    let leaf = interp.scratch[leaves.next().expect("a step for each leaf")];
                    interp.scratch.push(leaf);
                }
                Step::Literal(len) => {
                    built = literal_of_the_last(interp, heap, process, len);
                    if !matches!(built, Ok(true)) {
                        break;
                    }
                }
            }
        }
        let copy = interp.scratch.last().copied();
        interp.scratch.truncate(mark);
        Ok(if built? { copy } else { None })
    }
}

/// Replaces the last `len` oops of the interpreter's `scratch` by the array literal of them;
/// `false` when its completion refuses one. A shortage, or one that the fault hook injects
/// ([`FaultOperation::RestartDeclare`]), is the failure of the send, with nothing established.
fn literal_of_the_last(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    len: usize,
) -> Result<bool, VmError> {
    interp
        .ledger
        .check(
            InjectionPoint::BeforeCompoundAcceptance,
            AllocationClass::Application,
            FaultOperation::RestartDeclare,
        )
        .map_err(|_| AllocFault::HeapExhausted)?;
    let class = interp.require_class(well_known_classes::LITERAL_ARRAY)?;
    let literal = interp.alloc_runtime_instance(heap, process, class, len)?;
    let first = interp.scratch.len() - len;
    for index in 0..len {
        rt_set_slot(heap, literal, index, interp.scratch[first + index])?;
    }
    interp.scratch.truncate(first);
    interp.scratch.push(literal);
    Ok(interp.values.complete(heap, literal).is_ok())
}
