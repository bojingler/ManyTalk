//! The boundary between the heap-independent [`BootPlan`] and the heap: the
//! [`ImageBuilder`] trait that the next slice implements over `mt-heap`.
//!
//! The trait is shaped by what `mt-heap` and `mt-core` provide (M1a):
//!
//! - **Collections can happen inside any allocation** (`Allocator::alloc` collects when the
//!   space is full, or always in `gc_stress` mode) and the collector moves objects, so a raw
//!   `Oop` held across an allocation goes stale. The builder therefore hands out
//!   [`ImageBuilder::Handle`]s — indices into a `RootSet` it owns and traces during every
//!   allocation — and re-reads the oop behind a handle at use time. Nothing in the lowering
//!   driver ever holds an `Oop`.
//! - **`nil` comes first.** `Heap::alloc` fills fresh pointer slots with `Heap::nil()`, so the
//!   `nil` object is allocated and installed with `Heap::set_nil` before any other pointer
//!   object ([`ImageBuilder::install_well_known_objects`]).
//! - **Formats** are `mt_core::Format` (`Pointers`, `Bytes`, `Words`, `CompiledCode`,
//!   `Weak`); an instance shape of the Tonel header maps to one with [`heap_format`]. Named
//!   slots come from the class record's `instance_size`; a `Variable` shape is `Pointers`
//!   with indexed slots after the named ones.
//! - **Classes** are `ClassTable::define(ClassRecord { name_symbol, class_object, format,
//!   branch, instance_size, superclass, descriptor })`; value classes are `Branch::Value`
//!   and get their descriptor from `mt-values` later. `ClassTable::set_immediates` is called
//!   for the classes with the `#immediate` shape named `SmallInteger` and `Character` (and
//!   `SmallFloat` once it exists) so that `class_index_of` answers for immediates.
//! - **Compiled code** is laid out per [`mt_bytecode::layout`]: a `Format::CompiledCode`
//!   object whose slots are the header fields and the literal frame, with the bytecodes in a
//!   `Format::Bytes` object.
//! - **Image root**: a special-objects array ([`SpecialObject`] gives its indices) installed
//!   with `Heap::set_image_root`; `Heap::save` is called with an empty persisted-roots slice
//!   and an `ImageMeta` whose `bytecode_version` is [`mt_bytecode::BYTECODE_VERSION`] and
//!   whose `corpus_content_hash` is [`BootPlan::corpus_hash`].
//!
//! # Lowering (next slice)
//!
//! 1. `install_well_known_objects`: `nil`, `true`, `false` (instances of `UndefinedObject`,
//!    `True`, `False`, whose class records are defined first with a placeholder for the class
//!    object) and `Heap::set_nil`.
//! 2. `intern_symbol` for every name in [`BootPlan::symbols`].
//! 3. `register_class` for every [`PlannedClass`] in plan order (superclasses first).
//! 4. For every [`PlannedMethod`]: lower the literals (`small_integer`, `character`,
//!    `allocate_bytes` for strings, symbols, byte arrays and large integers, `allocate` plus
//!    `set_slot` for literal arrays, nested blocks and manifests; `global_binding` for
//!    globals and class variables), `allocate` the `CompiledCode` object, fill its slots and
//!    `install_method`.
//! 5. `define_global` for every class and every entry of [`BootPlan::globals`]; the entries
//!    of [`BootPlan::global_instances`] are bound to fresh instances of their class.
//! 6. Build the special-objects array, `set_image_root`, `write_image`.
//!
//! Nothing here implements the trait; `trait_is_object_safe` below only proves that it can
//! be implemented without a heap.

use std::fmt::Debug;
use std::path::Path;

use mt_core::{ClassIndex, Format};
use mt_heap::ImageMeta;
use mt_syntax::tonel::InstanceShape;

use crate::plan::{BootPlan, PlannedClass, PlannedMethod};

/// The heap format of instances of a class with a given Tonel `#type`, or `None` when
/// `mt-heap` has no such format (`#ephemeron`; a lowering error, not a panic).
pub fn heap_format(shape: InstanceShape) -> Option<Format> {
    match shape {
        InstanceShape::Normal | InstanceShape::Variable | InstanceShape::Immediate => {
            Some(Format::Pointers)
        }
        InstanceShape::Bytes => Some(Format::Bytes),
        InstanceShape::Words => Some(Format::Words),
        InstanceShape::Weak => Some(Format::Weak),
        InstanceShape::CompiledMethod => Some(Format::CompiledCode),
        InstanceShape::Ephemeron => None,
    }
}

/// Indices into the special-objects array that is the image root.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(usize)]
pub enum SpecialObject {
    /// `nil`
    Nil = 0,
    /// `true`
    True = 1,
    /// `false`
    False = 2,
    /// The `Smalltalk` system dictionary of globals.
    Smalltalk = 3,
    /// An Array of the class objects in class-table order (index = `ClassIndex`).
    ClassTable = 4,
    /// The symbol table (an Array of all interned symbols until `mt-heap` fills its own).
    SymbolTable = 5,
    /// The entry point: the compiled `DoIt` the VM runs after loading, or `nil`.
    EntryPoint = 6,
}

impl SpecialObject {
    /// Number of entries of the special-objects array.
    pub const COUNT: usize = 7;

    /// The array index.
    pub const fn index(self) -> usize {
        self as usize
    }
}

/// The class and metaclass created for one planned class.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClassHandles<Handle> {
    /// The class object.
    pub class: Handle,
    /// The class's index in the class table (instances are allocated with it).
    pub index: ClassIndex,
    /// The metaclass object.
    pub metaclass: Handle,
    /// The metaclass's index in the class table.
    pub meta_index: ClassIndex,
}

/// `nil`, `true` and `false`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WellKnownObjects<Handle> {
    /// `nil`
    pub nil: Handle,
    /// `true`
    pub true_object: Handle,
    /// `false`
    pub false_object: Handle,
}

/// What the lowering driver needs from the heap; see the module documentation for the facts
/// of `mt-heap` that shape it. Every method is fallible so that the heap reports exhaustion
/// and format errors without panicking.
pub trait ImageBuilder {
    /// A reference to a heap object or immediate that stays valid across collections: an index
    /// into the builder's root set, never an `Oop`.
    type Handle: Copy + Debug + Eq;
    /// The heap's error type.
    type Error: Debug;

    /// Allocates `nil`, `true` and `false` as instances of the given (already registered)
    /// classes and installs `nil` as the heap's `nil` (`Heap::set_nil`). Must be the first
    /// allocation of pointer objects.
    fn install_well_known_objects(
        &mut self,
        undefined_object: ClassIndex,
        true_class: ClassIndex,
        false_class: ClassIndex,
    ) -> Result<WellKnownObjects<Self::Handle>, Self::Error>;

    /// A SmallInteger immediate when the value fits (`Oop::fits_small_integer`), otherwise a
    /// large-integer byte object.
    fn small_integer(&mut self, value: i64) -> Result<Self::Handle, Self::Error>;

    /// A Character immediate.
    fn character(&mut self, value: char) -> Result<Self::Handle, Self::Error>;

    /// The unique Symbol with this name (interned; the same handle for the same name).
    fn intern_symbol(&mut self, name: &str) -> Result<Self::Handle, Self::Error>;

    /// Defines the class table records of a planned class and its metaclass
    /// (`ClassTable::define` with the heap format of [`heap_format`], the layouts' lengths as
    /// `instance_size`, the superclass indices, `Branch::Value` for value classes), creates
    /// the class and metaclass objects, and registers immediate classes
    /// (`ClassTable::set_immediates`) for the `#immediate` shape.
    fn register_class(
        &mut self,
        class: &PlannedClass,
        superclass: Option<ClassHandles<Self::Handle>>,
    ) -> Result<ClassHandles<Self::Handle>, Self::Error>;

    /// Allocates an object of `class` with `format` and `len` elements in the unit of the
    /// format (`AllocRequest::new`); pointer slots start as `nil`.
    fn allocate(
        &mut self,
        class: ClassIndex,
        format: Format,
        len: usize,
    ) -> Result<Self::Handle, Self::Error>;

    /// Allocates a `Bytes` object of `class` holding `bytes` (`Allocator::alloc_bytes`).
    fn allocate_bytes(
        &mut self,
        class: ClassIndex,
        bytes: &[u8],
    ) -> Result<Self::Handle, Self::Error>;

    /// Stores `value` into slot `index` of `object` (`Heap::set_slot`, the physical store;
    /// nothing is owned yet during boot).
    fn set_slot(
        &mut self,
        object: Self::Handle,
        index: usize,
        value: Self::Handle,
    ) -> Result<(), Self::Error>;

    /// The binding object (an Association) of a global or class variable, created on first
    /// use with value `nil`.
    fn global_binding(&mut self, name: Self::Handle) -> Result<Self::Handle, Self::Error>;

    /// Installs a lowered compiled method under `selector` in the method dictionary of the
    /// class or metaclass object `class`.
    fn install_method(
        &mut self,
        class: Self::Handle,
        selector: Self::Handle,
        method: Self::Handle,
        planned: &PlannedMethod,
    ) -> Result<(), Self::Error>;

    /// Sets the value of a global binding in the `Smalltalk` dictionary.
    fn define_global(&mut self, name: Self::Handle, value: Self::Handle)
    -> Result<(), Self::Error>;

    /// Installs the special-objects array as the image root (`Heap::set_image_root`).
    fn set_image_root(&mut self, special_objects: Self::Handle) -> Result<(), Self::Error>;

    /// Releases a handle the driver no longer needs, so that the root set stays small.
    fn release(&mut self, handle: Self::Handle);

    /// Writes the image (`Heap::save` with an empty persisted-roots slice and `meta`).
    fn write_image(&mut self, meta: &ImageMeta, path: &Path) -> Result<(), Self::Error>;
}

/// The image metadata for a plan: the bytecode version of this build and the plan's corpus
/// hash.
pub fn image_meta(plan: &BootPlan) -> ImageMeta {
    ImageMeta {
        bytecode_version: mt_bytecode::BYTECODE_VERSION,
        corpus_content_hash: plan.corpus_hash,
        flags: 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn instance_shapes_map_to_heap_formats() {
        assert_eq!(heap_format(InstanceShape::Normal), Some(Format::Pointers));
        assert_eq!(heap_format(InstanceShape::Variable), Some(Format::Pointers));
        assert_eq!(
            heap_format(InstanceShape::Immediate),
            Some(Format::Pointers)
        );
        assert_eq!(heap_format(InstanceShape::Bytes), Some(Format::Bytes));
        assert_eq!(heap_format(InstanceShape::Words), Some(Format::Words));
        assert_eq!(heap_format(InstanceShape::Weak), Some(Format::Weak));
        assert_eq!(
            heap_format(InstanceShape::CompiledMethod),
            Some(Format::CompiledCode)
        );
        assert_eq!(heap_format(InstanceShape::Ephemeron), None);
        assert_eq!(SpecialObject::EntryPoint.index() + 1, SpecialObject::COUNT);
        assert_eq!(SpecialObject::Nil.index(), 0);
    }

    #[test]
    fn image_meta_carries_version_and_hash() {
        let plan = BootPlan::default();
        let meta = image_meta(&plan);
        assert_eq!(meta.bytecode_version, mt_bytecode::BYTECODE_VERSION);
        assert_eq!(meta.corpus_content_hash, plan.corpus_hash);
        assert_eq!(meta.flags, 0);
    }

    /// The trait is object-safe and implementable without a heap.
    #[test]
    fn trait_is_object_safe() {
        struct Counting(usize);
        impl Counting {
            fn next(&mut self) -> usize {
                self.0 += 1;
                self.0
            }
        }
        impl ImageBuilder for Counting {
            type Handle = usize;
            type Error = String;
            fn install_well_known_objects(
                &mut self,
                _undefined_object: ClassIndex,
                _true_class: ClassIndex,
                _false_class: ClassIndex,
            ) -> Result<WellKnownObjects<usize>, String> {
                Ok(WellKnownObjects {
                    nil: self.next(),
                    true_object: self.next(),
                    false_object: self.next(),
                })
            }
            fn small_integer(&mut self, value: i64) -> Result<usize, String> {
                usize::try_from(value).map_err(|e| e.to_string())
            }
            fn character(&mut self, _value: char) -> Result<usize, String> {
                Ok(self.next())
            }
            fn intern_symbol(&mut self, _name: &str) -> Result<usize, String> {
                Ok(self.next())
            }
            fn register_class(
                &mut self,
                _class: &PlannedClass,
                _superclass: Option<ClassHandles<usize>>,
            ) -> Result<ClassHandles<usize>, String> {
                Ok(ClassHandles {
                    class: self.next(),
                    index: ClassIndex::new(0).unwrap(),
                    metaclass: self.next(),
                    meta_index: ClassIndex::new(1).unwrap(),
                })
            }
            fn allocate(
                &mut self,
                _class: ClassIndex,
                _format: Format,
                _len: usize,
            ) -> Result<usize, String> {
                Ok(self.next())
            }
            fn allocate_bytes(
                &mut self,
                _class: ClassIndex,
                _bytes: &[u8],
            ) -> Result<usize, String> {
                Ok(self.next())
            }
            fn set_slot(
                &mut self,
                _object: usize,
                _index: usize,
                _value: usize,
            ) -> Result<(), String> {
                Ok(())
            }
            fn global_binding(&mut self, _name: usize) -> Result<usize, String> {
                Ok(self.next())
            }
            fn install_method(
                &mut self,
                _class: usize,
                _selector: usize,
                _method: usize,
                _planned: &PlannedMethod,
            ) -> Result<(), String> {
                Ok(())
            }
            fn define_global(&mut self, _name: usize, _value: usize) -> Result<(), String> {
                Ok(())
            }
            fn set_image_root(&mut self, _special_objects: usize) -> Result<(), String> {
                Ok(())
            }
            fn release(&mut self, _handle: usize) {}
            fn write_image(&mut self, _meta: &ImageMeta, _path: &Path) -> Result<(), String> {
                Err("no heap in this slice".to_string())
            }
        }
        let mut builder: Box<dyn ImageBuilder<Handle = usize, Error = String>> =
            Box::new(Counting(0));
        let class = ClassIndex::new(3).unwrap();
        let known = builder
            .install_well_known_objects(class, class, class)
            .unwrap();
        assert_eq!(
            (known.nil, known.true_object, known.false_object),
            (1, 2, 3)
        );
        assert_eq!(builder.intern_symbol("foo").unwrap(), 4);
        assert!(builder.small_integer(-1).is_err());
        assert_eq!(builder.character('a').unwrap(), 5);
        assert_eq!(builder.allocate(class, Format::Pointers, 0).unwrap(), 6);
        assert_eq!(builder.allocate_bytes(class, b"x").unwrap(), 7);
        builder.set_slot(6, 0, 7).unwrap();
        assert_eq!(builder.global_binding(4).unwrap(), 8);
        builder.define_global(4, 6).unwrap();
        builder.set_image_root(6).unwrap();
        builder.release(7);
        let meta = image_meta(&BootPlan::default());
        assert!(builder.write_image(&meta, Path::new("x.mtimage")).is_err());
    }
}
