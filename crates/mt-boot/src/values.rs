//! The boundary to `mt-values`: completing the values the image builder creates (§1.3) and
//! declaring the value classes of the corpus (§1.7.1).
//!
//! The builder never computes a semantic hash itself. Every value it allocates — `nil`,
//! `true`, `false`, every Symbol, String, ByteArray, LargeInteger and Float literal, the
//! bytecode byte arrays — is handed to a [`ValueCompleter`], which hashes it and calls
//! `Heap::complete_value` (sets COMPLETED, writes the hash into IDENT_HASH, tags the object
//! [`mt_core::Tag::VALUE`]). Every `#kind : #value` class of the plan is handed to
//! [`ValueCompleter::declare_value_class`], which answers the `ValueDescriptor` object that
//! the class record and the class object's `DESCRIPTOR` slot reference.
//!
//! [`ValuesCompleter`] is the real implementation over [`mt_values::Values`]; `manytalk
//! build` uses it. [`TestCompleter`] is a deterministic placeholder (an FNV-1a hash over the
//! class index and the payload, descriptors with every slot `nil`) for unit tests that need
//! a heap but not value semantics; its hashes are *not* the semantic hashes of §1.7.5.
//!
//! # Boot order (fixed by `mt-values`)
//!
//! 1. Class records exist ([`ValueCompleter::install`] builds `Values` from the
//!    [`CoreClasses`]: it needs the class indices of the privileged domains).
//! 2. `nil`, `true`, `false` are allocated as construction storage and `nil` installed.
//! 3. Symbols are interned: byte values of the privileged domains complete before any
//!    descriptor exists.
//! 4. Class objects are created and recorded, then every `#kind : #value` class is declared
//!    with its interned field, key and constraint Symbols; the descriptor's `FIELD_NAMES`
//!    are those very Symbol objects.
//! 5. `nil`, `true` and `false` complete (their classes now have descriptors), then
//!    everything else.

use std::fmt;

use mt_core::{AllocationClass, ClassIndex, Format, Oop, Tag};
use mt_heap::{AllocError, CompletionError as HeapCompletionError, Heap, Roots};
use mt_syntax::tonel::ClassKind;
use mt_values::{
    CompletionError as ValuesCompletionError, Declaration, DeclarationError, DeclaredDomain,
    PrivilegedDomain, Values,
};

use crate::image::CoreClasses;

/// Everything the planner knows about a value class, for
/// [`ValueCompleter::declare_value_class`]. `S` is how the interned Symbols of the fields,
/// the key and the constraints are referenced: builder handles while the lowering driver
/// assembles the declaration, oops when it reaches the completer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ValueClassDecl<'a, S = Oop> {
    /// The class-table index of the value class; its record carries the class object and
    /// no descriptor yet.
    pub class_index: ClassIndex,
    /// The class name.
    pub name: &'a str,
    /// Always [`ClassKind::Value`]: abstract value classes are not declared.
    pub kind: ClassKind,
    /// All fields along the superclass chain, in slot order.
    pub fields: &'a [String],
    /// The fields this class adds.
    pub own_fields: &'a [String],
    /// The equality key (every field unless the header narrows it).
    pub equality_key: &'a [String],
    /// Field constraints (`#number`, `#integer`, `#text`, `#value`, `#identity`).
    pub constraints: &'a [(String, String)],
    /// The privileged equality domain (`#numeric`, `#text`, `#symbol`, `#bytes`,
    /// `#character`), whose descriptor the runtime provides (§1.8); `None` for a nominal
    /// domain.
    pub domain: Option<&'a str>,
    /// The heap format of the instances (`Pointers` for field values, `Bytes` for text,
    /// bytes and large integers, `Words` for floats; immediates have none allocated).
    pub format: Format,
    /// Whether the instances are immediates (`#type : #immediate`).
    pub immediate: bool,
    /// The superclass's class index, if any.
    pub superclass: Option<ClassIndex>,
    /// The class index of the corpus class `ValueDescriptor`, when the corpus defines it:
    /// the class a completer gives its descriptor objects.
    pub descriptor_class: Option<ClassIndex>,
    /// The interned Symbols of [`ValueClassDecl::fields`], in the same order.
    pub field_symbols: &'a [S],
    /// The interned Symbols of [`ValueClassDecl::equality_key`], in the same order.
    pub key_symbols: &'a [S],
    /// The interned `(field, constraint)` Symbol pairs of [`ValueClassDecl::constraints`].
    pub constraint_symbols: &'a [(S, S)],
}

/// Why a completion or declaration failed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CompleterError {
    /// The heap refused the completion (not a value, or already completed).
    Completion(HeapCompletionError),
    /// Allocating a descriptor failed.
    Alloc(AllocError),
    /// The declaration violates §1.7.1 (or the completer cannot serve it); the text says why.
    Rejected(String),
    /// `mt-values` rejected the declaration.
    Declaration(DeclarationError),
    /// `mt-values` refused the completion.
    Values(ValuesCompletionError),
    /// A completion or declaration before [`ValueCompleter::install`].
    NotInstalled,
}

impl fmt::Display for CompleterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CompleterError::Completion(e) => write!(f, "value completion failed: {e}"),
            CompleterError::Alloc(e) => write!(f, "descriptor allocation failed: {e}"),
            CompleterError::Rejected(why) => write!(f, "value declaration rejected: {why}"),
            CompleterError::Declaration(e) => write!(f, "value declaration rejected: {e}"),
            CompleterError::Values(e) => write!(f, "value completion failed: {e}"),
            CompleterError::NotInstalled => f.write_str("the value completer is not installed yet"),
        }
    }
}

impl std::error::Error for CompleterError {}

impl From<HeapCompletionError> for CompleterError {
    fn from(e: HeapCompletionError) -> Self {
        CompleterError::Completion(e)
    }
}

impl From<AllocError> for CompleterError {
    fn from(e: AllocError) -> Self {
        CompleterError::Alloc(e)
    }
}

impl From<DeclarationError> for CompleterError {
    fn from(e: DeclarationError) -> Self {
        CompleterError::Declaration(e)
    }
}

impl From<ValuesCompletionError> for CompleterError {
    fn from(e: ValuesCompletionError) -> Self {
        CompleterError::Values(e)
    }
}

/// What the image builder needs from `mt-values`.
///
/// The three `complete_*` methods receive a freshly allocated object in the value branch
/// (`Branch::Value`, not yet completed) whose payload is final; they compute its semantic
/// hash and call `Heap::complete_value`. They must not allocate: the builder holds the oop
/// across the call. `declare_value_class` may allocate (the descriptor is a heap object) and
/// receives the builder's roots for the collections an allocation may trigger.
pub trait ValueCompleter {
    /// Called once, after every class record is defined and before the first allocation:
    /// the completer learns the class indices of the privileged domains and the descriptor
    /// class.
    fn install(&mut self, heap: &Heap, classes: &CoreClasses) -> Result<(), CompleterError>;

    /// Completes a pointer value whose slots are final (`nil`, `true`, `false` today: zero
    /// fields). The class must have been declared.
    fn complete_pointer_value(&mut self, heap: &mut Heap, oop: Oop) -> Result<(), CompleterError>;

    /// Completes a byte value (Symbol, String, ByteArray, LargeInteger).
    fn complete_bytes_value(&mut self, heap: &mut Heap, oop: Oop) -> Result<(), CompleterError>;

    /// Completes a word value (Float: one word holding the IEEE 754 binary64 bits).
    fn complete_words_value(&mut self, heap: &mut Heap, oop: Oop) -> Result<(), CompleterError>;

    /// Declares a value class and answers its descriptor object, a heap object the builder
    /// stores in the class object's `DESCRIPTOR` slot (the class record's `descriptor` is
    /// set by the completer or, failing that, by the builder). Allocations go through `heap`
    /// with `roots` as the external roots; the Symbols in `decl` are valid at the call.
    fn declare_value_class(
        &mut self,
        heap: &mut Heap,
        roots: &mut dyn Roots,
        decl: &ValueClassDecl<'_>,
    ) -> Result<Oop, CompleterError>;

    /// Opaque state the completer wants persisted with the image (for `mt-values` the next
    /// nominal domain id). The builder stores it as the image's first persisted root, a
    /// completed `ByteArray` value; `manytalk inspect` and [`crate::inspect::open_image`]
    /// restore it.
    fn state_bytes(&self) -> Vec<u8>;
}

/// The completer over [`mt_values::Values`]: real descriptors, nominal and privileged
/// domains, semantic hashes (§1.7–1.9).
#[derive(Debug, Default)]
pub struct ValuesCompleter {
    values: Option<Values>,
    declared: usize,
    completed: usize,
}

impl ValuesCompleter {
    /// A completer that installs itself when the builder names the core classes.
    pub fn new() -> Self {
        Self::default()
    }

    /// The value-semantics state, once installed.
    pub fn values(&self) -> Option<&Values> {
        self.values.as_ref()
    }

    /// Value classes declared so far.
    pub fn declared(&self) -> usize {
        self.declared
    }

    /// Values completed so far.
    pub fn completed(&self) -> usize {
        self.completed
    }

    fn installed(&self) -> Result<&Values, CompleterError> {
        self.values.as_ref().ok_or(CompleterError::NotInstalled)
    }
}

impl ValueCompleter for ValuesCompleter {
    fn install(&mut self, heap: &Heap, classes: &CoreClasses) -> Result<(), CompleterError> {
        let known = classes.known_classes().map_err(|name| {
            CompleterError::Rejected(format!(
                "the corpus defines no class {name}, which mt-values needs for its privileged domains"
            ))
        })?;
        self.values = Some(Values::new(heap, known));
        Ok(())
    }

    fn complete_pointer_value(&mut self, heap: &mut Heap, oop: Oop) -> Result<(), CompleterError> {
        self.installed()?.complete(heap, oop)?;
        self.completed += 1;
        Ok(())
    }

    fn complete_bytes_value(&mut self, heap: &mut Heap, oop: Oop) -> Result<(), CompleterError> {
        self.installed()?.complete_bytes(heap, oop)?;
        self.completed += 1;
        Ok(())
    }

    fn complete_words_value(&mut self, heap: &mut Heap, oop: Oop) -> Result<(), CompleterError> {
        self.installed()?.complete_bytes(heap, oop)?;
        self.completed += 1;
        Ok(())
    }

    fn declare_value_class(
        &mut self,
        heap: &mut Heap,
        roots: &mut dyn Roots,
        decl: &ValueClassDecl<'_>,
    ) -> Result<Oop, CompleterError> {
        let domain = match decl.domain {
            None => DeclaredDomain::Nominal,
            Some(name) => DeclaredDomain::Privileged(
                PrivilegedDomain::from_name(name.as_bytes()).ok_or_else(|| {
                    CompleterError::Rejected(format!(
                        "{}: #{name} is not a privileged equality domain",
                        decl.name
                    ))
                })?,
            ),
        };
        let declaration = Declaration {
            fields: decl.field_symbols,
            equality_key: Some(decl.key_symbols),
            constraints: decl.constraint_symbols,
            domain,
        };
        let values = self.values.as_mut().ok_or(CompleterError::NotInstalled)?;
        let descriptor = values.declare_value_class(
            heap,
            heap.worker(),
            roots,
            decl.class_index,
            &declaration,
        )?;
        self.declared += 1;
        Ok(descriptor)
    }

    fn state_bytes(&self) -> Vec<u8> {
        self.values
            .as_ref()
            .map(|v| v.state().to_bytes().to_vec())
            .unwrap_or_default()
    }
}

/// A deterministic placeholder completer for tests: FNV-1a over the heap's hash salt, the
/// class index and the payload (slot words, bytes or words), folded to 32 bits. Its
/// descriptors are `ValueDescriptor` instances with every slot `nil`, so it requires the
/// corpus to define `ValueDescriptor`. It keeps counts for tests. Not for images that are
/// run: its hashes are not semantic hashes — but the Symbols', which every completer hashes alike
/// (`mt_heap::symbol_hash`; ADR-038 A): the image's symbol table finds them by it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TestCompleter {
    /// The class `Symbol`, once installed.
    symbol: Option<ClassIndex>,
    /// Values completed so far.
    pub completed: usize,
    /// Value classes declared so far.
    pub declared: usize,
}

impl TestCompleter {
    /// A fresh completer.
    pub fn new() -> Self {
        Self::default()
    }

    /// The placeholder hash of a value: FNV-1a 64 over the salt, the class index and the
    /// payload bytes, folded to 32 bits.
    pub fn hash(salt: u64, class: ClassIndex, payload: impl IntoIterator<Item = u8>) -> u32 {
        const OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
        const PRIME: u64 = 0x0000_0100_0000_01b3;
        let mut h = OFFSET;
        let mut step = |b: u8| {
            h ^= u64::from(b);
            h = h.wrapping_mul(PRIME);
        };
        salt.to_le_bytes().into_iter().for_each(&mut step);
        class.get().to_le_bytes().into_iter().for_each(&mut step);
        payload.into_iter().for_each(&mut step);
        (h ^ (h >> 32)) as u32
    }

    fn complete(
        &mut self,
        heap: &mut Heap,
        oop: Oop,
        payload: Vec<u8>,
    ) -> Result<(), CompleterError> {
        let hash = Self::hash(heap.hash_salt(), heap.class_index(oop), payload);
        heap.complete_value(oop, hash)?;
        self.completed += 1;
        Ok(())
    }
}

impl ValueCompleter for TestCompleter {
    fn install(&mut self, _heap: &Heap, classes: &CoreClasses) -> Result<(), CompleterError> {
        self.symbol = Some(classes.symbol);
        Ok(())
    }

    fn complete_pointer_value(&mut self, heap: &mut Heap, oop: Oop) -> Result<(), CompleterError> {
        let payload: Vec<u8> = (0..heap.len(oop))
            .flat_map(|i| heap.slot(oop, i).raw().to_le_bytes())
            .collect();
        self.complete(heap, oop, payload)
    }

    fn complete_bytes_value(&mut self, heap: &mut Heap, oop: Oop) -> Result<(), CompleterError> {
        let payload = heap.bytes(oop).to_vec();
        if self.symbol == Some(heap.class_index(oop)) {
            heap.complete_value(oop, heap.symbol_hash(&payload))?;
            self.completed += 1;
            return Ok(());
        }
        self.complete(heap, oop, payload)
    }

    fn complete_words_value(&mut self, heap: &mut Heap, oop: Oop) -> Result<(), CompleterError> {
        let payload: Vec<u8> = (0..heap.len(oop))
            .flat_map(|i| heap.word(oop, i).to_le_bytes())
            .collect();
        self.complete(heap, oop, payload)
    }

    fn declare_value_class(
        &mut self,
        heap: &mut Heap,
        roots: &mut dyn Roots,
        decl: &ValueClassDecl<'_>,
    ) -> Result<Oop, CompleterError> {
        let class = decl.descriptor_class.ok_or_else(|| {
            CompleterError::Rejected(format!(
                "the corpus defines no ValueDescriptor class to describe {}",
                decl.name
            ))
        })?;
        let worker = heap.worker();
        let descriptor = heap.allocator(worker, &mut [roots]).instantiate(
            class,
            0,
            Tag::RUNTIME,
            AllocationClass::Application,
        )?;
        self.declared += 1;
        Ok(descriptor)
    }

    fn state_bytes(&self) -> Vec<u8> {
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mt_core::{Branch, WorkerId};
    use mt_heap::{AllocRequest, ClassRecord, HeapConfig, RootSet};

    /// The worker the test heaps allocate on.
    const WORKER: WorkerId = WorkerId(0);

    fn record(format: Format, branch: Branch, size: u32) -> ClassRecord {
        ClassRecord {
            name_symbol: Oop::NULL,
            class_object: Oop::NULL,
            format,
            branch,
            instance_size: size,
            superclass: None,
            descriptor: None,
        }
    }

    fn decl<'a>(class: ClassIndex, descriptor_class: Option<ClassIndex>) -> ValueClassDecl<'a> {
        ValueClassDecl {
            class_index: class,
            name: "Point",
            kind: ClassKind::Value,
            fields: &[],
            own_fields: &[],
            equality_key: &[],
            constraints: &[],
            domain: None,
            format: Format::Pointers,
            immediate: false,
            superclass: None,
            descriptor_class,
            field_symbols: &[],
            key_symbols: &[],
            constraint_symbols: &[],
        }
    }

    #[test]
    fn placeholder_hash_is_deterministic_and_sensitive() {
        let c0 = ClassIndex::new(0).unwrap();
        let c1 = ClassIndex::new(1).unwrap();
        assert_eq!(
            TestCompleter::hash(7, c0, *b"abc"),
            TestCompleter::hash(7, c0, *b"abc")
        );
        assert_ne!(
            TestCompleter::hash(7, c0, *b"abc"),
            TestCompleter::hash(7, c1, *b"abc")
        );
        assert_ne!(
            TestCompleter::hash(7, c0, *b"abc"),
            TestCompleter::hash(8, c0, *b"abc")
        );
        assert_ne!(
            TestCompleter::hash(7, c0, *b"abc"),
            TestCompleter::hash(7, c0, *b"abd")
        );
    }

    #[test]
    fn placeholder_completes_every_representation_and_declares_descriptors() {
        let mut heap = Heap::new(HeapConfig {
            initial_words: 1 << 12,
            ..HeapConfig::default()
        });
        let bytes = heap
            .classes_mut()
            .define(record(Format::Bytes, Branch::Value, 0))
            .unwrap();
        let words = heap
            .classes_mut()
            .define(record(Format::Words, Branch::Value, 0))
            .unwrap();
        let pointers = heap
            .classes_mut()
            .define(record(Format::Pointers, Branch::Value, 0))
            .unwrap();
        let descriptor = heap
            .classes_mut()
            .define(record(Format::Pointers, Branch::Identity, 5))
            .unwrap();
        let mut roots = RootSet::new();
        let mut completer = TestCompleter::new();
        let w = WorkerId(0);

        let s = heap
            .alloc(
                w,
                &mut roots,
                AllocRequest::bytes(bytes, 3).in_branch(Branch::Value),
            )
            .unwrap();
        heap.set_bytes(s, b"abc");
        roots.push(s);
        completer.complete_bytes_value(&mut heap, s).unwrap();
        assert!(heap.is_completed(s));
        assert_eq!(heap.tag(s), Tag::VALUE);
        assert_eq!(
            heap.ident_hash(s),
            TestCompleter::hash(heap.hash_salt(), bytes, *b"abc")
        );
        assert_eq!(
            completer.complete_bytes_value(&mut heap, s),
            Err(CompleterError::Completion(
                HeapCompletionError::AlreadyCompleted
            ))
        );

        let f = heap
            .alloc(
                w,
                &mut roots,
                AllocRequest::words(words, 1).in_branch(Branch::Value),
            )
            .unwrap();
        heap.set_word(f, 0, 1.5f64.to_bits());
        roots.push(f);
        completer.complete_words_value(&mut heap, f).unwrap();
        assert_eq!(heap.tag(f), Tag::VALUE);

        let n = heap
            .alloc(
                w,
                &mut roots,
                AllocRequest::pointers(pointers, 0).in_branch(Branch::Value),
            )
            .unwrap();
        roots.push(n);
        completer.complete_pointer_value(&mut heap, n).unwrap();
        assert_eq!(heap.tag(n), Tag::VALUE);

        let identity = heap
            .alloc(w, &mut roots, AllocRequest::pointers(descriptor, 0))
            .unwrap();
        assert_eq!(
            completer.complete_pointer_value(&mut heap, identity),
            Err(CompleterError::Completion(
                HeapCompletionError::NotValueBranch
            ))
        );
        assert_eq!(completer.completed, 3);

        let rejected = completer
            .declare_value_class(&mut heap, &mut roots, &decl(pointers, None))
            .unwrap_err();
        assert!(matches!(rejected, CompleterError::Rejected(ref why) if why.contains("Point")));
        assert!(rejected.to_string().contains("rejected"));
        let d = completer
            .declare_value_class(&mut heap, &mut roots, &decl(pointers, Some(descriptor)))
            .unwrap();
        assert_eq!(heap.class_index(d), descriptor);
        assert_eq!(heap.len(d), 5);
        assert_eq!(heap.tag(d), Tag::RUNTIME);
        assert_eq!(completer.declared, 1);
        assert!(completer.state_bytes().is_empty());
        assert_eq!(
            CompleterError::from(AllocError::LengthTooLarge(1)).to_string(),
            "descriptor allocation failed: element count 1 exceeds the allocation limit"
        );
        assert_eq!(
            CompleterError::NotInstalled.to_string(),
            "the value completer is not installed yet"
        );
    }

    #[test]
    fn values_completer_requires_installation_and_the_known_classes() {
        let mut heap = Heap::new(HeapConfig {
            initial_words: 1 << 12,
            ..HeapConfig::default()
        });
        let define = |format, branch, size| {
            heap.classes_mut()
                .define(record(format, branch, size))
                .unwrap()
        };
        let value_descriptor = define(Format::Pointers, Branch::Identity, 6);
        let array = define(Format::Pointers, Branch::Identity, 0);
        let symbol = define(Format::Bytes, Branch::Value, 0);
        let string = define(Format::Bytes, Branch::Value, 0);
        let byte_array = define(Format::Bytes, Branch::Value, 0);
        let small_integer = define(Format::Pointers, Branch::Value, 0);
        let large_integer = define(Format::Bytes, Branch::Value, 0);
        let float = define(Format::Words, Branch::Value, 0);
        let fraction = define(Format::Pointers, Branch::Value, 2);
        let character = define(Format::Pointers, Branch::Value, 0);
        let literal_array = define(Format::Pointers, Branch::Value, 0);
        let mut roots = RootSet::new();
        let mut completer = ValuesCompleter::new();
        assert!(completer.values().is_none());
        assert!(completer.state_bytes().is_empty());
        let oop = heap
            .alloc(
                WORKER,
                &mut roots,
                AllocRequest::bytes(symbol, 1).in_branch(Branch::Value),
            )
            .unwrap();
        roots.push(oop);
        assert_eq!(
            completer.complete_bytes_value(&mut heap, oop),
            Err(CompleterError::NotInstalled)
        );
        assert_eq!(
            completer.declare_value_class(&mut heap, &mut roots, &decl(symbol, None)),
            Err(CompleterError::NotInstalled)
        );
        let core = CoreClasses {
            undefined_object: array,
            true_class: array,
            false_class: array,
            symbol,
            byte_array,
            array,
            value_descriptor: Some(value_descriptor),
            string: Some(string),
            small_integer: Some(small_integer),
            large_integer: Some(large_integer),
            float: Some(float),
            fraction: None,
            character: Some(character),
            scaled_decimal: None,
            literal_array: None,
        };
        let error = completer.install(&heap, &core).unwrap_err();
        assert!(
            matches!(&error, CompleterError::Rejected(why) if why.contains("Fraction")),
            "{error}"
        );
        let core = CoreClasses {
            fraction: Some(fraction),
            ..core
        };
        let error = completer.install(&heap, &core).unwrap_err();
        assert!(
            matches!(&error, CompleterError::Rejected(why) if why.contains("LiteralArray")),
            "{error}"
        );
        let core = CoreClasses {
            literal_array: Some(literal_array),
            ..core
        };
        completer.install(&heap, &core).unwrap();
        assert!(completer.values().is_some());
        assert_eq!(completer.state_bytes().len(), mt_values::ValuesState::BYTES);
        // A Symbol completes before any descriptor exists (privileged domain).
        heap.set_bytes(oop, b"a");
        completer.complete_bytes_value(&mut heap, oop).unwrap();
        assert!(heap.is_completed(oop));
        assert_eq!(heap.tag(oop), Tag::VALUE);
        assert_eq!(completer.completed(), 1);
        // Declaring the Symbol class as a nominal domain is rejected by mt-values.
        let error = completer
            .declare_value_class(&mut heap, &mut roots, &decl(symbol, Some(value_descriptor)))
            .unwrap_err();
        assert!(matches!(error, CompleterError::Declaration(_)), "{error}");
        assert!(error.to_string().contains("rejected"), "{error}");
        assert_eq!(completer.declared(), 0);
    }
}
