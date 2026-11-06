//! Corpus to image builder, verify and pack.
//!
//! Specification: ADR-005 (image format, verifier before installation, the lowering
//! decisions recorded in its implementation notes), ADR-004 (Tonel packages, declarations as
//! header data), ADR-001 and ADR-002 (header words, value completion, ownership tags),
//! §1.3 (completion), §1.7.1 (value declarations are validated as a whole), §19.11.1 (escape
//! schemas), decision D2 (the image is a build artefact of the sources).
//!
//! # Pipeline
//!
//! 1. [`plan_corpus`] reads the dependency-ordered [`mt_syntax::tonel::TonelPackage`]s of a
//!    corpus and [`BootPlan::build`] produces everything an image needs except the heap
//!    objects: the class hierarchy in superclass-first order with every class's instance
//!    layout and class-side layout (which begin with the runtime slots of a class object,
//!    [`CLASS_OBJECT_SLOT_NAMES`]), every method compiled with [`mt_compiler`] in the right
//!    class context, the symbol and global tables, the SHA-256 corpus hash, a
//!    [`BootSummary`] and the [`BootError`]s with file positions. Planning never stops at the
//!    first error.
//! 2. [`lower_plan`] lowers a plan without errors through an [`ImageBuilder`] — a trait of
//!    primitive heap operations whose [`HeapImageBuilder`] implementation owns an
//!    `mt_heap::Heap`, a root set of handles (collection may run inside any allocation) and
//!    a [`ValueCompleter`] — [`ValuesCompleter`] over `mt_values::Values` — that completes
//!    every value and declares every `#kind : #value` class (the boot order it imposes is
//!    documented in [`values`]). The layouts are those of `mt_core::layout`,
//!    `mt_bytecode::layout` and `mt_values::layout`; everything they leave open is fixed and
//!    documented in [`lower`].
//! 3. [`build_image`] writes the result with [`image_meta`]: bytecode version, corpus hash,
//!    runtime layout version and the sources flag ([`image_flags`]), and persists the value
//!    state as root 0. This is the **pre-boot** image; `manytalk build` runs the in-image boot
//!    phase (`Smalltalk bootstrap`, ADR-009) on the lowered heap and saves through
//!    [`save_heap`] with `image_flags::IMAGE_FLAG_BOOTED` set. [`inspect`] reads images back: [`open_image`] restores the heap and
//!    its `Values` for the interpreter's host, [`inspect_image`] reports for `manytalk
//!    inspect`.
//! 4. [`live`] compiles and lowers code into a loaded image at run time
//!    ([`compile_doit_into_image`]) through the same [`CodeLowerer`] as the boot, so
//!    `Compiler evaluate:` and `manytalk run --eval` produce methods of the image's layouts;
//!    [`doit_warnings_in_image`] gives the boundary-capture warnings of such a doit against the
//!    image's own `<boundaryBlock:kind:>` declarations ([`boundary_table`]; slice A13), as the
//!    planner records them for the corpus in [`BootPlan::warnings`]; [`define_class`] creates a
//!    class at run time (`classDefine`, ADR-021 C.3; slice WS-A11.1) and [`declared`] gives it,
//!    and `classUpdate`'s added class variables ([`update_declared_bindings`]), the boot's
//!    generated `initializeDeclaredBindings` and the region-0 facilities it would bind (F.1,
//!    C.8 (a′)).
//!
//! # Invariants
//!
//! - Every method in a plan has passed the bytecode verifier (the compiler runs it).
//! - A class appears in [`BootPlan::classes`] only if its whole superclass chain is defined
//!   and acyclic; its methods are compiled only then.
//! - The plan is deterministic: package order, then file order, then source order; the
//!   corpus hash depends on sources only, never on paths.
//! - A build is deterministic: the same plan and [`BootOptions`] (salt, ID key, sources
//!   flag) produce byte-identical images, because every allocation, every identity hash
//!   (seeded by the options) and every table order is fixed by the plan.
//! - The lowering driver never holds a raw oop; the heap builder re-reads the oop behind
//!   every handle at use time, so a collection inside any allocation is safe (tested with
//!   `gc_stress`).

pub mod bigint;
pub mod declared;
pub mod heap_builder;
pub mod image;
pub mod inspect;
pub mod live;
pub mod lower;
pub mod plan;
pub mod projection;
pub mod sha256;
pub mod values;

pub use declared::{
    DECLARED_BINDINGS_CATEGORY, RuntimeDeclaration, UpdatedBindings, runtime_declaration,
    update_declared_bindings,
};
pub use heap_builder::{
    BuildError, BuildReport, Handle, HeapBuildError, HeapImageBuilder, build_image,
    build_image_bytes, save_heap,
};
pub use image::{
    ClassHandles, ClassSpec, CoreClasses, ImageBuilder, WellKnownObjects, heap_format, image_flags,
    image_meta, meta_is_compatible,
};
pub use inspect::{
    ActorSummary, ImageHeader, ImageReport, ImageView, InspectError, OpenedImage, class_index_of,
    inspect_image, known_classes, open_image, open_image_bytes, persisted_actors,
    persisted_values_state, read_header, restore_values,
};
// ADR-027 B.2 (the owner's decision D62): an image opened into a configured heap, Windows' alone.
#[cfg(windows)]
pub use inspect::{open_image_bytes_with, open_image_with};
pub use live::{
    LiveBindings, LiveError, LiveHeap, LiveProjection, LiveWarning, RuntimeClassSpec,
    assemble_method_into_image, boundary_table, compile_doit_into_image, compile_method_into_image,
    define_class, define_value_class, doit_warnings_in_image,
};
pub use lower::{
    Bindings, CodeClasses, CodeLowerer, ESCAPE_SCHEMA_SLOTS, ESCAPE_SCHEMA_VERSION,
    EscapeSchemaSlots, LowerError, LowerStats, ManifestSlots, MapBindings, lower_plan,
};
pub use plan::{
    BootError, BootErrorKind, BootOptions, BootPlan, BootSummary, CLASS_OBJECT_SLOT_NAMES,
    ClassLayout, PlannedClass, PlannedMethod, escape_schema_problems, plan_corpus,
};
pub use projection::{
    EXPORT_PROJECTION_SLOTS, EXPORT_PROJECTION_VERSION, KERNEL_PROJECTIONS, PROJECTION_LIMITS,
    REPRESENTATION_KINDS, kernel_projection_of, validate_projection, validate_projection_parts,
};
pub use values::{CompleterError, TestCompleter, ValueClassDecl, ValueCompleter, ValuesCompleter};
