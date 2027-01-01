//! The boundary between the heap-independent [`BootPlan`] and the heap: the
//! [`ImageBuilder`] trait of primitive heap operations that the lowering driver
//! ([`crate::lower`]) drives, and the image metadata.
//!
//! The trait is shaped by what `mt-heap` and `mt-core` provide (M1a):
//!
//! - **Collections can happen inside any allocation** (`Allocator::alloc` collects when the
//!   space is full, or always in `gc_stress` mode) and the collector moves objects, so a raw
//!   `Oop` held across an allocation goes stale. The builder therefore hands out
//!   [`ImageBuilder::Handle`]s — indices into a root set it owns and traces during every
//!   allocation — and re-reads the oop behind a handle at use time. Nothing in the lowering
//!   driver ever holds an `Oop`. Handles form a stack: [`ImageBuilder::mark`] and
//!   [`ImageBuilder::release_to`] free every handle created since the mark, which the driver
//!   does after each method. Symbols live in the builder's own map and may be re-requested
//!   with [`ImageBuilder::intern_symbol`] at any time.
//! - **Class records come before any object.** `Heap::alloc` writes a class index into every
//!   header, and `nil` must exist before the first pointer object is allocated (fresh slots
//!   are filled with `Heap::nil()`), so the order is: [`ImageBuilder::define_class`] for every
//!   class and metaclass, [`ImageBuilder::install_well_known_objects`] (which also installs
//!   the completer and allocates `nil`, `true` and `false` as construction storage), then
//!   everything else; [`ImageBuilder::complete_class_record`] patches the name symbol and
//!   class object into the records once they exist, and the value classes are declared
//!   before `nil`, `true` and `false` are completed
//!   ([`ImageBuilder::complete_pointer_value`]), because a nominal value completes only
//!   against its descriptor (see [`crate::values`] for the whole order).
//! - **Formats** are `mt_core::Format`; an instance shape of the Tonel header maps to one
//!   with [`heap_format`]. Named slots come from the class record's `instance_size`; a
//!   `Variable` shape is `Pointers` with indexed slots after the named ones.
//! - **Values** are completed by the [`crate::ValueCompleter`] behind the builder:
//!   [`ImageBuilder::value_bytes`] and [`ImageBuilder::value_words`] allocate in the value
//!   branch and complete at once, [`ImageBuilder::declare_value_class`] answers a descriptor.
//!   Read-only identity objects (a pragma's arguments, capture manifests) are tagged
//!   `Tag::VALUE` with [`ImageBuilder::freeze`] once their slots are filled.
//! - **Image root**: the special-objects array (`mt_core::layout::special_objects`) installed
//!   with [`ImageBuilder::set_image_root`]; [`ImageBuilder::write_image`] drops the root set
//!   and calls `Heap::save` with [`image_meta`].

use std::fmt::{Debug, Display};
use std::path::Path;

use mt_core::layout::RUNTIME_LAYOUT_VERSION;
use mt_core::{Branch, ClassIndex, Format, Tag};
use mt_heap::ImageMeta;
use mt_syntax::tonel::InstanceShape;
use mt_values::KnownClasses;

use crate::plan::BootPlan;
use crate::values::ValueClassDecl;

/// The heap format of instances of a class with a given Tonel `#type`. Every shape has one since
/// slice WS-W2.2 gave `#ephemeron` the heap's format kind 5 (ADR-023 D.1, D.6; ADR-005's note of
/// M1b — "rejected until a non-moving space exists" — superseded: the fixpoint runs inside the
/// copy).
pub fn heap_format(shape: InstanceShape) -> Format {
    match shape {
        InstanceShape::Normal | InstanceShape::Variable | InstanceShape::Immediate => {
            Format::Pointers
        }
        InstanceShape::Bytes => Format::Bytes,
        InstanceShape::Words => Format::Words,
        InstanceShape::Weak => Format::Weak,
        InstanceShape::Ephemeron => Format::Ephemeron,
        InstanceShape::CompiledMethod => Format::CompiledCode,
    }
}

/// Bits of `ImageMeta::flags` as the builder writes them.
pub mod image_flags {
    use mt_core::layout::RUNTIME_LAYOUT_VERSION;

    /// The low 16 bits hold `mt_core::layout::RUNTIME_LAYOUT_VERSION`.
    pub const LAYOUT_VERSION_MASK: u64 = 0xFFFF;
    /// Set when the `CompiledMethod` objects carry their source text.
    pub const HAS_SOURCES: u64 = 1 << 16;
    /// Set once the in-image boot phase (`Smalltalk bootstrap`, ADR-009) has run on the heap
    /// before it was saved: the image is post-boot. `manytalk build` sets it; `mt-boot`'s own
    /// [`crate::build_image`] produces pre-boot images.
    pub const IMAGE_FLAG_BOOTED: u64 = 1 << 17;

    /// The runtime layout version recorded in `flags`.
    pub fn layout_version(flags: u64) -> u16 {
        (flags & LAYOUT_VERSION_MASK) as u16
    }

    /// Whether `flags` says the image carries sources.
    pub fn has_sources(flags: u64) -> bool {
        flags & HAS_SOURCES != 0
    }

    /// Whether `flags` says the in-image boot phase has run (ADR-009).
    pub fn booted(flags: u64) -> bool {
        flags & IMAGE_FLAG_BOOTED != 0
    }

    /// The flags of an image built by this crate.
    pub fn encode(include_sources: bool) -> u64 {
        u64::from(RUNTIME_LAYOUT_VERSION) | if include_sources { HAS_SOURCES } else { 0 }
    }
}

/// The image metadata for a plan: the bytecode version of this build, the plan's corpus hash
/// and the flags (runtime layout version, sources).
pub fn image_meta(plan: &BootPlan, include_sources: bool) -> ImageMeta {
    ImageMeta {
        bytecode_version: mt_bytecode::BYTECODE_VERSION,
        corpus_content_hash: plan.corpus_hash,
        flags: image_flags::encode(include_sources),
    }
}

/// Whether image metadata was written by a compatible builder: same bytecode version and
/// the same runtime layout version.
pub fn meta_is_compatible(meta: &ImageMeta) -> bool {
    meta.bytecode_version == mt_bytecode::BYTECODE_VERSION
        && image_flags::layout_version(meta.flags) == RUNTIME_LAYOUT_VERSION
}

/// A class-table record as the driver defines it before any object exists.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClassSpec {
    /// Format of the instances.
    pub format: Format,
    /// Branch of the instances.
    pub branch: Branch,
    /// Number of named slots of an instance.
    pub instance_size: u32,
    /// The superclass record, if any.
    pub superclass: Option<ClassIndex>,
}

/// The class indices the builder and the completer need for the objects they create on
/// their own. The first six are required by the lowering; the rest are the value classes of
/// the privileged domains and the descriptor class, which `mt-values` needs
/// ([`CoreClasses::known_classes`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CoreClasses {
    /// `UndefinedObject`, the class of `nil`.
    pub undefined_object: ClassIndex,
    /// `True`.
    pub true_class: ClassIndex,
    /// `False`.
    pub false_class: ClassIndex,
    /// `Symbol`, the class of every interned symbol.
    pub symbol: ClassIndex,
    /// `ByteArray`, the class of the bytecodes and of the persisted value-domain state.
    pub byte_array: ClassIndex,
    /// `Array`, the class of the runtime tables and descriptor arrays.
    pub array: ClassIndex,
    /// `ValueDescriptor`, the class of descriptor objects.
    pub value_descriptor: Option<ClassIndex>,
    /// `String` (`#text`).
    pub string: Option<ClassIndex>,
    /// `SmallInteger` (`#numeric`, immediate).
    pub small_integer: Option<ClassIndex>,
    /// `LargeInteger` (`#numeric`).
    pub large_integer: Option<ClassIndex>,
    /// `Float` (`#numeric`).
    pub float: Option<ClassIndex>,
    /// `Fraction` (`#numeric`).
    pub fraction: Option<ClassIndex>,
    /// `Character` (`#character`, immediate).
    pub character: Option<ClassIndex>,
    /// `ScaledDecimal` (`#numeric`; the administrator's decision D175), named by the corpus; no
    /// well-known position.
    pub scaled_decimal: Option<ClassIndex>,
    /// `LiteralArray` (`#literalArray`; ADR-042), the class of array literals.
    pub literal_array: Option<ClassIndex>,
}

impl CoreClasses {
    /// The known classes of `mt-values`, or the name of the first class the corpus lacks.
    pub fn known_classes(&self) -> Result<KnownClasses, &'static str> {
        Ok(KnownClasses {
            value_descriptor: self.value_descriptor.ok_or("ValueDescriptor")?,
            array: self.array,
            symbol: self.symbol,
            string: self.string.ok_or("String")?,
            byte_array: self.byte_array,
            small_integer: self.small_integer.ok_or("SmallInteger")?,
            large_integer: self.large_integer.ok_or("LargeInteger")?,
            float: self.float.ok_or("Float")?,
            fraction: self.fraction.ok_or("Fraction")?,
            character: self.character.ok_or("Character")?,
            scaled_decimal: self.scaled_decimal,
            literal_array: self.literal_array.ok_or("LiteralArray")?,
            undefined_object: self.undefined_object,
            true_class: self.true_class,
            false_class: self.false_class,
        })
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
    /// The metaclass's index in the class table (the class object is allocated with it).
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
    /// A reference to a heap object or immediate that stays valid across collections until
    /// released: an index into the builder's root set, never an `Oop`.
    type Handle: Copy + Debug + Eq;
    /// The heap's error type.
    type Error: Debug + Display;

    /// Appends a class-table record (`ClassTable::define`) with no name symbol, class object
    /// or descriptor yet; answers its index. Indices are dense in definition order.
    fn define_class(&mut self, spec: ClassSpec) -> Result<ClassIndex, Self::Error>;

    /// Registers the classes of the immediate kinds (`ClassTable::set_immediates`).
    fn set_immediate_classes(
        &mut self,
        small_integer: Option<ClassIndex>,
        character: Option<ClassIndex>,
        float: Option<ClassIndex>,
    ) -> Result<(), Self::Error>;

    /// Installs the completer with the core classes ([`crate::ValueCompleter::install`]),
    /// allocates `nil`, `true` and `false` as construction storage (value branch, not yet
    /// completed: their classes have no descriptors yet) and installs `nil` as the heap's
    /// `nil` (`Heap::set_nil`). Must be the first allocation of pointer objects; the three
    /// are completed with [`ImageBuilder::complete_pointer_value`] once their classes are
    /// declared.
    fn install_well_known_objects(
        &mut self,
        classes: &CoreClasses,
    ) -> Result<WellKnownObjects<Self::Handle>, Self::Error>;

    /// Patches the name symbol and the class object into a class record (the descriptor is
    /// recorded by [`ImageBuilder::declare_value_class`]).
    fn complete_class_record(
        &mut self,
        index: ClassIndex,
        name: Self::Handle,
        class_object: Self::Handle,
    ) -> Result<(), Self::Error>;

    /// A SmallInteger immediate; an error when the value does not fit
    /// (`Oop::fits_small_integer`).
    fn small_integer(&mut self, value: i64) -> Result<Self::Handle, Self::Error>;

    /// A Character immediate.
    fn character(&mut self, value: char) -> Result<Self::Handle, Self::Error>;

    /// The Float `value` of the class `class`: an immediate, or an object where none fits it.
    fn float(&mut self, class: ClassIndex, value: f64) -> Result<Self::Handle, Self::Error>;

    /// The unique Symbol value with this name: the same object for the same name, created
    /// and completed on first use.
    fn intern_symbol(&mut self, name: &str) -> Result<Self::Handle, Self::Error>;

    /// Handles to every symbol interned so far, sorted by name (UTF-8 byte order).
    fn interned_symbols(&mut self) -> Result<Vec<Self::Handle>, Self::Error>;

    /// The semantic hashes the headers of these completed Symbols hold: what places them in the
    /// image's symbol table (`mt_heap::symbols`; ADR-038 B).
    fn symbol_hashes(&self, symbols: &[Self::Handle]) -> Result<Vec<u32>, Self::Error>;

    /// A completed byte value of `class` holding `bytes` (String, ByteArray, LargeInteger).
    fn value_bytes(&mut self, class: ClassIndex, bytes: &[u8])
    -> Result<Self::Handle, Self::Error>;

    /// A completed word value of `class` holding `words` (Float).
    fn value_words(
        &mut self,
        class: ClassIndex,
        words: &[u64],
    ) -> Result<Self::Handle, Self::Error>;

    /// Declares a value class through the completer and answers its descriptor object; the
    /// class record's `descriptor` is set afterwards. The class record must already carry its
    /// class object ([`ImageBuilder::complete_class_record`]) so that the descriptor can
    /// name it.
    fn declare_value_class(
        &mut self,
        decl: &ValueClassDecl<'_, Self::Handle>,
    ) -> Result<Self::Handle, Self::Error>;

    /// Completes a pointer value whose slots are final (`nil`, `true`, `false`) through the
    /// completer: sets COMPLETED, the semantic hash and the `VALUE` tag.
    fn complete_pointer_value(&mut self, object: Self::Handle) -> Result<(), Self::Error>;

    /// Marks a filled identity object read-only: its H1 tag becomes `Tag::VALUE`
    /// (`Heap::set_tag`; the BRANCH bit stays identity).
    fn freeze(&mut self, object: Self::Handle) -> Result<(), Self::Error>;

    /// Allocates an identity object of `class` with `format`, `len` elements in the unit of
    /// the format and the ownership tag `tag`; pointer slots start as `nil`, bytes and words
    /// as zero.
    fn allocate(
        &mut self,
        class: ClassIndex,
        format: Format,
        len: usize,
        tag: Tag,
    ) -> Result<Self::Handle, Self::Error>;

    /// Allocates the construction storage of a pointer value of `class` with `len` field slots
    /// (value branch, not yet completed; the slots start as `nil`): the caller fills every field
    /// and completes it with [`ImageBuilder::complete_pointer_value`] — the `Package` values of
    /// ADR-021 C.1.
    fn allocate_value(
        &mut self,
        class: ClassIndex,
        len: usize,
    ) -> Result<Self::Handle, Self::Error>;

    /// Stores `value` into slot `index` of `object` (`Heap::set_slot`, the physical store;
    /// nothing is owned yet during boot).
    fn set_slot(
        &mut self,
        object: Self::Handle,
        index: usize,
        value: Self::Handle,
    ) -> Result<(), Self::Error>;

    /// Reads slot `index` of `object` into a fresh handle.
    fn slot(&mut self, object: Self::Handle, index: usize) -> Result<Self::Handle, Self::Error>;

    /// Adds `method` under the interned Symbol `selector` to the method dictionary `dictionary`,
    /// made for as many entries as it gets (`method_dictionary_for`), through the
    /// one module that knows where an entry lies (`mt_heap::method_dictionary`; ADR-039 C.1).
    fn add_method(
        &mut self,
        dictionary: Self::Handle,
        selector: Self::Handle,
        method: Self::Handle,
    ) -> Result<(), Self::Error>;

    /// The current depth of the handle stack.
    fn mark(&self) -> usize;

    /// Releases every handle created since `mark` was answered by [`ImageBuilder::mark`].
    fn release_to(&mut self, mark: usize);

    /// Installs the special-objects array as the image root (`Heap::set_image_root`).
    fn set_image_root(&mut self, special_objects: Self::Handle) -> Result<(), Self::Error>;

    /// Drops the root set, persists the completer's state and writes the image
    /// (`Heap::save`); answers the number of bytes written. The builder's handles are invalid
    /// afterwards.
    fn write_image(&mut self, meta: &ImageMeta, path: &Path) -> Result<usize, Self::Error>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn instance_shapes_map_to_heap_formats() {
        assert_eq!(heap_format(InstanceShape::Normal), Format::Pointers);
        assert_eq!(heap_format(InstanceShape::Variable), Format::Pointers);
        assert_eq!(heap_format(InstanceShape::Immediate), Format::Pointers);
        assert_eq!(heap_format(InstanceShape::Bytes), Format::Bytes);
        assert_eq!(heap_format(InstanceShape::Words), Format::Words);
        assert_eq!(heap_format(InstanceShape::Weak), Format::Weak);
        // ADR-023 D.1 (slice WS-W2.2): `#ephemeron` lowers to kind 5.
        assert_eq!(heap_format(InstanceShape::Ephemeron), Format::Ephemeron);
        assert_eq!(
            heap_format(InstanceShape::CompiledMethod),
            Format::CompiledCode
        );
    }

    #[test]
    fn image_meta_carries_version_hash_and_flags() {
        let plan = BootPlan::default();
        let meta = image_meta(&plan, true);
        assert_eq!(meta.bytecode_version, mt_bytecode::BYTECODE_VERSION);
        assert_eq!(meta.corpus_content_hash, plan.corpus_hash);
        assert_eq!(
            image_flags::layout_version(meta.flags),
            RUNTIME_LAYOUT_VERSION
        );
        assert!(image_flags::has_sources(meta.flags));
        assert!(meta_is_compatible(&meta));
        assert!(
            !image_flags::booted(meta.flags),
            "mt-boot builds pre-boot images"
        );
        assert!(image_flags::booted(
            meta.flags | image_flags::IMAGE_FLAG_BOOTED
        ));
        assert!(meta_is_compatible(&ImageMeta {
            flags: meta.flags | image_flags::IMAGE_FLAG_BOOTED,
            ..meta
        }));
        let without = image_meta(&plan, false);
        assert!(!image_flags::has_sources(without.flags));
        assert_eq!(
            image_flags::layout_version(without.flags),
            RUNTIME_LAYOUT_VERSION
        );
        assert!(!meta_is_compatible(&ImageMeta {
            bytecode_version: mt_bytecode::BYTECODE_VERSION + 1,
            ..meta
        }));
        assert!(!meta_is_compatible(&ImageMeta {
            flags: meta.flags + 1,
            ..meta
        }));
    }
}
