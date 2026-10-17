//! The boundary to `mt-values`: completing the values the image builder creates (§1.3) and
//! declaring the value classes of the corpus (§1.7.1).
//!
//! The builder never computes a semantic hash itself. Every value it allocates — `nil`,
//! `true`, `false`, every Symbol, String, ByteArray, LargeInteger and Float literal, the
//! bytecode byte arrays — is handed to a [`ValueCompleter`], which hashes it and calls
//! `Heap::complete_value` (sets COMPLETED, writes the hash into IDENT_HASH, tags the object
//! [`mt_core::Tag::VALUE`]). Every concrete value class of the plan is handed to
//! [`ValueCompleter::declare_value_class`], which answers the `ValueDescriptor` object that
//! the class record and the class object's `DESCRIPTOR` slot reference.
//!
//! `mt-values` implements the trait over its real descriptors and domains; the integrator
//! wires that implementation into `manytalk build`. [`TestCompleter`] is a deterministic
//! placeholder (an FNV-1a hash over the class index and the payload) for tests and for the
//! CLI until then. Its hashes are *not* the semantic hashes of §1.7.5; an image built with it
//! must be rebuilt with the real completer before values are compared across images.

use std::fmt;

use mt_core::{AllocationClass, ClassIndex, Format, Oop, Tag, WorkerId};
use mt_heap::{AllocError, CompletionError, Heap, Roots};
use mt_syntax::tonel::ClassKind;

/// Everything the planner knows about a value class, for [`ValueCompleter::declare_value_class`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ValueClassDecl<'a> {
    /// The class-table index of the value class (its record is already defined; the class
    /// object exists but its slots may still be unfilled).
    pub class_index: ClassIndex,
    /// The class name.
    pub name: &'a str,
    /// `#value` or `#abstract` (abstract classes are declared so that the completer knows the
    /// hierarchy; they have no instances).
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
}

/// Why a completion or declaration failed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CompleterError {
    /// The heap refused the completion (not a value, or already completed).
    Completion(CompletionError),
    /// Allocating a descriptor failed.
    Alloc(AllocError),
    /// The declaration violates §1.7.1 (or the completer cannot serve it); the text says why.
    Rejected(String),
}

impl fmt::Display for CompleterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CompleterError::Completion(e) => write!(f, "value completion failed: {e}"),
            CompleterError::Alloc(e) => write!(f, "descriptor allocation failed: {e}"),
            CompleterError::Rejected(why) => write!(f, "value declaration rejected: {why}"),
        }
    }
}

impl std::error::Error for CompleterError {}

impl From<CompletionError> for CompleterError {
    fn from(e: CompletionError) -> Self {
        CompleterError::Completion(e)
    }
}

impl From<AllocError> for CompleterError {
    fn from(e: AllocError) -> Self {
        CompleterError::Alloc(e)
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
    /// Completes a pointer value whose slots are final (`nil`, `true`, `false` today: zero
    /// fields).
    fn complete_pointer_value(&mut self, heap: &mut Heap, oop: Oop) -> Result<(), CompleterError>;

    /// Completes a byte value (Symbol, String, ByteArray, LargeInteger).
    fn complete_bytes_value(&mut self, heap: &mut Heap, oop: Oop) -> Result<(), CompleterError>;

    /// Completes a word value (Float: one word holding the IEEE 754 binary64 bits).
    fn complete_words_value(&mut self, heap: &mut Heap, oop: Oop) -> Result<(), CompleterError>;

    /// Declares a value class and answers its descriptor object, a runtime-protected heap
    /// object the builder stores in the class record and the class object. Allocations go
    /// through `heap` with `roots` as the external roots.
    fn declare_value_class(
        &mut self,
        heap: &mut Heap,
        roots: &mut dyn Roots,
        decl: &ValueClassDecl<'_>,
    ) -> Result<Oop, CompleterError>;

    /// Opaque state the completer wants persisted with the image (domain versions, the
    /// numeric-domain descriptor version, ...). The builder stores it as the image's first
    /// persisted root, a completed `ByteArray` value, and `manytalk inspect` reports its size.
    fn state_bytes(&self) -> Vec<u8>;
}

/// A deterministic placeholder completer: FNV-1a over the heap's hash salt, the class index
/// and the payload (slot words, bytes or words), folded to 32 bits. Its descriptors are
/// `ValueDescriptor` instances with every slot `nil`, so it requires the corpus to define
/// `ValueDescriptor`. It keeps counts for tests.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TestCompleter {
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
    fn complete_pointer_value(&mut self, heap: &mut Heap, oop: Oop) -> Result<(), CompleterError> {
        let payload: Vec<u8> = (0..heap.len(oop))
            .flat_map(|i| heap.slot(oop, i).raw().to_le_bytes())
            .collect();
        self.complete(heap, oop, payload)
    }

    fn complete_bytes_value(&mut self, heap: &mut Heap, oop: Oop) -> Result<(), CompleterError> {
        let payload = heap.bytes(oop).to_vec();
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
        let descriptor = heap.allocator(WorkerId(0), &mut [roots]).instantiate(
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
    use mt_core::Branch;
    use mt_heap::{AllocRequest, ClassRecord, HeapConfig, RootSet};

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
    fn completes_every_representation_and_declares_descriptors() {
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
                CompletionError::AlreadyCompleted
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
            Err(CompleterError::Completion(CompletionError::NotValueBranch))
        );
        assert_eq!(completer.completed, 3);

        let decl = ValueClassDecl {
            class_index: pointers,
            name: "Point",
            kind: ClassKind::Value,
            fields: &["x".to_string()],
            own_fields: &["x".to_string()],
            equality_key: &["x".to_string()],
            constraints: &[],
            domain: None,
            format: Format::Pointers,
            immediate: false,
            superclass: None,
            descriptor_class: None,
        };
        let rejected = completer
            .declare_value_class(&mut heap, &mut roots, &decl)
            .unwrap_err();
        assert!(matches!(rejected, CompleterError::Rejected(ref why) if why.contains("Point")));
        assert!(rejected.to_string().contains("rejected"));
        let decl = ValueClassDecl {
            descriptor_class: Some(descriptor),
            ..decl
        };
        let d = completer
            .declare_value_class(&mut heap, &mut roots, &decl)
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
    }
}
