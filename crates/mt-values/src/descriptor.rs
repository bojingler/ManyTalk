//! Value declarations (§1.7.1) and descriptor reflection (§1.10, corpus `ValueDescriptor`).

use mt_core::{AllocationClass, Branch, ClassIndex, Format, Oop, Tag, WorkerId};
use mt_heap::{AllocRequest, Heap, Roots, Visit};

use crate::domain::{Constraint, DomainId, PrivilegedDomain};
use crate::error::{DeclarationError, DeclarationPart};
use crate::layout::{DESCRIPTOR_LAYOUT_VERSION, DESCRIPTOR_TAG, value_descriptor as vd};
use crate::{Ctx, KnownClasses, Values};

/// The ownership tag a value under construction carries before completion.
pub(crate) const CONSTRUCTION_TAG: Tag = Tag::RUNTIME;

/// The domain a declaration asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeclaredDomain {
    /// An ordinary declaration: a fresh nominal domain (§1.7.2).
    Nominal,
    /// A privileged domain, admissible only for its known class (§1.8.1).
    Privileged(PrivilegedDomain),
}

/// A complete value declaration (`ValueClass named:fields:equalityKey:constraints:` or the
/// Tonel class header). Every oop is a completed Symbol.
#[derive(Clone, Copy, Debug)]
pub struct Declaration<'a> {
    /// The representation fields in declaration order.
    pub fields: &'a [Oop],
    /// The equality-key fields in key order; `None` means every field (§1.7.1).
    pub equality_key: Option<&'a [Oop]>,
    /// `(field, constraint)` pairs; the constraint is one of `#number #integer #text #value
    /// #identity`.
    pub constraints: &'a [(Oop, Oop)],
    /// The domain.
    pub domain: DeclaredDomain,
}

/// A decoded descriptor (read-only reflection, corpus `ValueDescriptor` / `EqualityDomain`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Descriptor {
    /// The class object (`valueClass`), or `nil` when the class object did not exist at
    /// declaration time.
    pub class_object: Oop,
    /// The field-name Symbols in declaration order (`fieldNames`).
    pub field_names: Vec<Oop>,
    /// The 0-based slot indices of the key fields in key order (`equalityKey`).
    pub equality_key: Vec<usize>,
    /// The equality domain (`domain`).
    pub domain: DomainId,
    /// The constraint of each field, parallel to `field_names` (`constraints`).
    pub constraints: Vec<Option<Constraint>>,
    /// The descriptor version (§1.8.2).
    pub version: i64,
}

/// The bytes of a completed Symbol of the known Symbol class; `None` for anything else.
pub(crate) fn symbol_bytes<'h>(heap: &'h Heap, known: &KnownClasses, oop: Oop) -> Option<&'h [u8]> {
    (oop.is_reference()
        && heap.class_index(oop) == known.symbol
        && heap.format(oop) == Format::Bytes
        && heap.is_completed(oop))
    .then(|| heap.bytes(oop))
}

/// Whether a slot holds "nothing": the null word or the `nil` object.
pub(crate) fn is_nil(heap: &Heap, oop: Oop) -> bool {
    oop.is_null() || oop == heap.nil()
}

/// Validated, heap-independent form of a declaration.
struct Validated {
    key: Vec<usize>,
    constraint_symbols: Vec<Oop>,
}

fn validate(
    heap: &Heap,
    known: &KnownClasses,
    class: ClassIndex,
    decl: &Declaration<'_>,
) -> Result<Validated, DeclarationError> {
    let record = heap
        .classes()
        .get(class)
        .ok_or(DeclarationError::NoSuchClass(class))?;
    if record.branch != Branch::Value {
        return Err(DeclarationError::NotAValueClass(class));
    }
    if record.descriptor.is_some() {
        return Err(DeclarationError::AlreadyDeclared(class));
    }
    let mut names: Vec<&[u8]> = Vec::with_capacity(decl.fields.len());
    for (index, &field) in decl.fields.iter().enumerate() {
        let name = symbol_bytes(heap, known, field).ok_or(DeclarationError::NotASymbol {
            part: DeclarationPart::Fields,
            index,
        })?;
        if names.contains(&name) {
            return Err(DeclarationError::DuplicateField { index });
        }
        names.push(name);
    }
    let position = |part: DeclarationPart, index: usize, oop: Oop| {
        let name =
            symbol_bytes(heap, known, oop).ok_or(DeclarationError::NotASymbol { part, index })?;
        names.iter().position(|n| *n == name).ok_or(match part {
            DeclarationPart::EqualityKey => DeclarationError::UnknownKeyField { index },
            _ => DeclarationError::UnknownConstraintField { index },
        })
    };
    let key = match decl.equality_key {
        None => (0..decl.fields.len()).collect(),
        Some(entries) => {
            let mut key = Vec::with_capacity(entries.len());
            for (index, &entry) in entries.iter().enumerate() {
                let p = position(DeclarationPart::EqualityKey, index, entry)?;
                if key.contains(&p) {
                    return Err(DeclarationError::RepeatedKeyField { index });
                }
                key.push(p);
            }
            key
        }
    };
    let mut constraint_symbols = vec![Oop::NULL; decl.fields.len()];
    for (index, &(field, constraint)) in decl.constraints.iter().enumerate() {
        let p = position(DeclarationPart::ConstraintField, index, field)?;
        if !constraint_symbols[p].is_null() {
            return Err(DeclarationError::RepeatedConstraintField { index });
        }
        let name = symbol_bytes(heap, known, constraint).ok_or(DeclarationError::NotASymbol {
            part: DeclarationPart::ConstraintName,
            index,
        })?;
        Constraint::from_name(name).ok_or(DeclarationError::UnknownConstraint { index })?;
        constraint_symbols[p] = constraint;
    }
    match (decl.domain, known.privileged_domain_of(class)) {
        (DeclaredDomain::Nominal, Some(d)) => {
            return Err(DeclarationError::PrivilegedClassRequiresDomain(d));
        }
        (DeclaredDomain::Privileged(d), member) if member != Some(d) => {
            return Err(DeclarationError::PrivilegedDomainNotAllowed(d));
        }
        (DeclaredDomain::Privileged(_), _) => {
            let expected = known.privileged_format(class).expect("a known class");
            if record.format != expected {
                return Err(DeclarationError::PrivilegedFormatMismatch {
                    expected,
                    found: record.format,
                });
            }
        }
        (DeclaredDomain::Nominal, None) => {}
    }
    match record.format {
        Format::Bytes | Format::Words => {
            if !decl.fields.is_empty() {
                return Err(DeclarationError::FieldsOnIndexedRepresentation(
                    record.format,
                ));
            }
        }
        _ => {
            if decl.fields.len() != record.instance_size as usize {
                return Err(DeclarationError::FieldCountMismatch {
                    declared: decl.fields.len(),
                    instance_size: record.instance_size,
                });
            }
        }
    }
    Ok(Validated {
        key,
        constraint_symbols,
    })
}

/// The root holders of a declaration: the caller's and the oops the declaration itself needs.
struct DeclarationRoots<'a> {
    caller: &'a mut dyn Roots,
    locals: Vec<Oop>,
}

impl Roots for DeclarationRoots<'_> {
    fn trace(&mut self, visit: Visit, visitor: &mut dyn FnMut(&mut Oop)) {
        self.caller.trace(visit, visitor);
        self.locals.trace(visit, visitor);
    }
}

impl DeclarationRoots<'_> {
    fn alloc(
        &mut self,
        heap: &mut Heap,
        worker: WorkerId,
        request: AllocRequest,
    ) -> Result<usize, DeclarationError> {
        let oop = heap.alloc(worker, self, request)?;
        self.locals.push(oop);
        Ok(self.locals.len() - 1)
    }
}

impl Values {
    /// Validates and establishes the value descriptor of `class` (§1.7.1, `valueClassDeclare`
    /// and the Tonel header of a `#kind : #value` class).
    ///
    /// Validation covers the whole declaration before anything is allocated: the class exists,
    /// is in the value branch and has no descriptor yet; fields are distinct completed Symbols
    /// and match the class's named slots (none for byte and word representations); key entries
    /// name declared fields without repetition; constraints name declared fields once each and
    /// come from the vocabulary `#number #integer #text #value #identity`; a privileged domain is
    /// claimed only by its known class, and a known class claims its domain, with the matching
    /// heap format. Rejection establishes nothing.
    ///
    /// On success a fresh nominal domain id is drawn (or, for a privileged domain, a Symbol
    /// naming it is created), the descriptor object and its arrays are allocated with
    /// [`DESCRIPTOR_TAG`] and the descriptor is recorded in `ClassRecord::descriptor` last; the
    /// descriptor oop is answered. `roots` must hold every oop the caller still needs across the
    /// allocations; the declaration's symbols are kept alive by this function.
    pub fn declare_value_class(
        &self,
        heap: &mut Heap,
        worker: WorkerId,
        roots: &mut dyn Roots,
        class: ClassIndex,
        declaration: &Declaration<'_>,
    ) -> Result<Oop, DeclarationError> {
        let ctx = self.ctx();
        let validated = validate(heap, &ctx.known, class, declaration)?;
        let n = declaration.fields.len();
        let (domain_word, privileged) = match declaration.domain {
            DeclaredDomain::Nominal => {
                let id = self.generator().next_domain()?;
                (
                    Oop::small_integer(id.raw() as i64).expect("48-bit id"),
                    None,
                )
            }
            DeclaredDomain::Privileged(d) => (Oop::NULL, Some(d)),
        };
        let version = privileged.map_or(DESCRIPTOR_LAYOUT_VERSION, PrivilegedDomain::version);
        let mut r = DeclarationRoots {
            caller: roots,
            locals: declaration.fields.to_vec(),
        };
        r.locals.extend_from_slice(&validated.constraint_symbols);
        let domain_at = r.locals.len();
        r.locals.push(domain_word);
        if let Some(d) = privileged {
            let name = d.name().as_bytes();
            let at = r.alloc(
                heap,
                worker,
                AllocRequest::bytes(ctx.known.symbol, name.len())
                    .in_branch(Branch::Value)
                    .with_tag(CONSTRUCTION_TAG),
            )?;
            let symbol = r.locals[at];
            heap.set_bytes(symbol, name);
            ctx.complete_indexed(heap, symbol)
                .expect("a UTF-8 Symbol completes");
            r.locals[domain_at] = symbol;
        }
        let array = |len: usize| {
            AllocRequest::pointers(ctx.known.array, len)
                .with_tag(DESCRIPTOR_TAG)
                .in_class(AllocationClass::Application)
        };
        let names_at = r.alloc(heap, worker, array(n))?;
        let key_at = r.alloc(heap, worker, array(validated.key.len()))?;
        let constraints_at = r.alloc(heap, worker, array(n))?;
        let descriptor_at = r.alloc(
            heap,
            worker,
            AllocRequest::pointers(ctx.known.value_descriptor, vd::SLOT_COUNT)
                .with_tag(DESCRIPTOR_TAG)
                .in_class(AllocationClass::Application),
        )?;
        // No allocation from here on: every local is current.
        let locals = std::mem::take(&mut r.locals);
        drop(r);
        let nil = heap.nil();
        let (names, key, constraints, descriptor) = (
            locals[names_at],
            locals[key_at],
            locals[constraints_at],
            locals[descriptor_at],
        );
        for i in 0..n {
            heap.set_slot(names, i, locals[i]);
            let c = locals[n + i];
            heap.set_slot(constraints, i, if c.is_null() { nil } else { c });
        }
        for (j, &field) in validated.key.iter().enumerate() {
            heap.set_slot(
                key,
                j,
                Oop::small_integer(field as i64).expect("a slot index"),
            );
        }
        let mut record = heap.classes().get(class).expect("validated");
        let class_object = if record.class_object.is_null() {
            nil
        } else {
            record.class_object
        };
        heap.set_slot(descriptor, vd::VALUE_CLASS, class_object);
        heap.set_slot(descriptor, vd::FIELD_NAMES, names);
        heap.set_slot(descriptor, vd::EQUALITY_KEY, key);
        heap.set_slot(descriptor, vd::DOMAIN, locals[domain_at]);
        heap.set_slot(descriptor, vd::CONSTRAINTS, constraints);
        heap.set_slot(
            descriptor,
            vd::VERSION,
            Oop::small_integer(version).expect("a small version"),
        );
        record.descriptor = Some(descriptor);
        heap.classes_mut()
            .set(class, record)
            .expect("the class exists");
        Ok(descriptor)
    }

    /// Decodes a descriptor object; `None` when it is not a well-formed descriptor.
    pub fn read_descriptor(&self, heap: &Heap, descriptor: Oop) -> Option<Descriptor> {
        self.ctx().read_descriptor(heap, descriptor)
    }

    /// The decoded descriptor of `class`, if established.
    pub fn describe_class(&self, heap: &Heap, class: ClassIndex) -> Option<Descriptor> {
        self.read_descriptor(heap, self.descriptor_of(heap, class)?)
    }
}

impl Ctx {
    pub(crate) fn read_descriptor(&self, heap: &Heap, descriptor: Oop) -> Option<Descriptor> {
        if !descriptor.is_reference()
            || heap.class_index(descriptor) != self.known.value_descriptor
            || heap.format(descriptor) != Format::Pointers
            || heap.len(descriptor) != vd::SLOT_COUNT
        {
            return None;
        }
        let array = |slot: usize| -> Option<Vec<Oop>> {
            let a = heap.slot(descriptor, slot);
            (a.is_reference() && heap.format(a) == Format::Pointers)
                .then(|| (0..heap.len(a)).map(|i| heap.slot(a, i)).collect())
        };
        let field_names = array(vd::FIELD_NAMES)?;
        let equality_key = array(vd::EQUALITY_KEY)?
            .into_iter()
            .map(|o| {
                o.small_integer_value()
                    .and_then(|v| usize::try_from(v).ok())
            })
            .collect::<Option<Vec<_>>>()?;
        if equality_key.iter().any(|&i| i >= field_names.len()) {
            return None;
        }
        let constraints = array(vd::CONSTRAINTS)?
            .into_iter()
            .map(|o| {
                if is_nil(heap, o) {
                    Some(None)
                } else {
                    symbol_bytes(heap, &self.known, o)
                        .and_then(Constraint::from_name)
                        .map(Some)
                }
            })
            .collect::<Option<Vec<_>>>()?;
        if constraints.len() != field_names.len() {
            return None;
        }
        Some(Descriptor {
            class_object: heap.slot(descriptor, vd::VALUE_CLASS),
            field_names,
            equality_key,
            domain: self.descriptor_domain(heap, descriptor)?,
            constraints,
            version: heap.slot(descriptor, vd::VERSION).small_integer_value()?,
        })
    }

    /// The domain id in a descriptor's DOMAIN slot.
    pub(crate) fn descriptor_domain(&self, heap: &Heap, descriptor: Oop) -> Option<DomainId> {
        let d = heap.slot(descriptor, vd::DOMAIN);
        match d.small_integer_value() {
            Some(v) => DomainId::new(u64::try_from(v).ok()?),
            None => symbol_bytes(heap, &self.known, d)
                .and_then(PrivilegedDomain::from_name)
                .map(PrivilegedDomain::id),
        }
    }

    /// The field count of a descriptor.
    pub(crate) fn descriptor_field_count(&self, heap: &Heap, descriptor: Oop) -> usize {
        heap.len(heap.slot(descriptor, vd::FIELD_NAMES))
    }

    /// The key slot indices of a descriptor, in key order.
    pub(crate) fn descriptor_key(&self, heap: &Heap, descriptor: Oop) -> Vec<usize> {
        let key = heap.slot(descriptor, vd::EQUALITY_KEY);
        (0..heap.len(key))
            .map(|j| heap.slot(key, j).small_integer_value().unwrap_or(0) as usize)
            .collect()
    }

    /// The constraint declared for field `index`.
    pub(crate) fn descriptor_constraint(
        &self,
        heap: &Heap,
        descriptor: Oop,
        index: usize,
    ) -> Option<Constraint> {
        let c = heap.slot(heap.slot(descriptor, vd::CONSTRAINTS), index);
        if is_nil(heap, c) {
            None
        } else {
            symbol_bytes(heap, &self.known, c).and_then(Constraint::from_name)
        }
    }
}
