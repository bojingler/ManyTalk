//! Lowering compiled code into a *loaded* image at run time: the `compilerEvaluate` path of
//! the interpreter's host (`manytalk run --eval`, `Compiler evaluate:`) and, since slice M7.0,
//! its method twin `compilerCompile` (`Compiler compile:in:classified:`, ADR-021 B.1;
//! [`compile_method_into_image`]).
//!
//! [`LiveHeap`] is the [`ImageBuilder`] over a heap restored from an image. It uses the same
//! [`CodeLowerer`] as the boot, so a method compiled at run time has exactly the layout of a
//! method of the image: the `CompiledMethod`/`CompiledBlock` slots of `mt_bytecode::layout`,
//! read-only literal arrays and manifests, binding literals that are the image's own binding
//! objects. What differs from the boot:
//!
//! - **Symbols** are interned into the image's symbol table, which stays **sorted by UTF-8
//!   bytes**: the builder writes it sorted, the interpreter inserts in order
//!   (`Interpreter::intern`), and so does [`LiveHeap`]; a lookup may therefore binary-search.
//!   The SYMBOLS array grows by doubling (a fresh runtime-protected `Array`, the old one is
//!   garbage).
//! - **Bindings** are looked up in the image: a `Global` literal resolves to the globals
//!   table's binding, a `ClassVariable` literal to the declaring class's `CLASS_VARIABLES`
//!   entry. An unknown name is a compile error ("undeclared"); no binding is ever created.
//! - **Values** complete through `mt_values::Values` directly (shared with the host by
//!   reference; a declaration draws a domain id from its atomic generator).
//! - **Classes** are not defined through the builder trait (those operations answer
//!   [`HeapBuildError::NotAtRunTime`]); [`define_value_class`] creates a value class and its
//!   metaclass at run time for `valueClassDeclare`, and the image cannot be written.
//!
//! Every oop the lowering holds lives in the builder's handle stack, which is traced together
//! with the caller's roots by every allocation; a collection may run inside any allocation.

use std::collections::BTreeMap;
use std::fmt;

use mt_bytecode::{EffectCategory, VerifyError};
use mt_compiler::boundaries::{
    BoundaryContext, BoundaryKind, BoundarySpec, BoundaryTable, ReceiverKind, doit_warnings,
};
use mt_compiler::{
    ClassContext, ClassVariable, CompileOptions, GlobalNames, compile_doit, compile_method_with,
};
use mt_core::layout::{
    class_object, global_binding, method_dictionary, special_objects, symbol_table,
};
use mt_core::{AllocationClass, Branch, ClassIndex, Format, Oop, Tag};
use mt_heap::{AllocRequest, ClassRecord, Heap, ImageMeta, Roots};
use mt_syntax::ClassSideForm;
use mt_values::{Declaration, DeclarationError, DeclaredDomain, Values};

use crate::heap_builder::{Handle, HeapBuildError};
use crate::image::{ClassSpec, CoreClasses, ImageBuilder, WellKnownObjects};
use crate::inspect::{ImageView, class_index_of};
use crate::lower::{Bindings, CodeClasses, CodeLowerer, LowerError, ManifestSlots};
use crate::plan::CLASS_OBJECT_SLOT_NAMES;
use crate::values::{CompleterError, ValueClassDecl};

/// The caller's roots and the builder's handle stack, presented as one.
struct LiveRoots<'r> {
    caller: &'r mut dyn Roots,
    handles: &'r mut Vec<Oop>,
}

impl Roots for LiveRoots<'_> {
    fn trace(&mut self, visitor: &mut dyn FnMut(&mut Oop)) {
        self.caller.trace(visitor);
        self.handles.iter_mut().for_each(visitor);
    }
}

/// An [`ImageBuilder`] over a loaded heap (see the module documentation).
pub struct LiveHeap<'h> {
    heap: &'h mut Heap,
    roots: &'h mut dyn Roots,
    values: &'h Values,
    handles: Vec<Oop>,
    symbol_class: ClassIndex,
    array_class: ClassIndex,
}

impl<'h> LiveHeap<'h> {
    /// A builder over `heap`, whose image must define `Symbol` and `Array`; `roots` are the
    /// caller's (the interpreter and its process), traced by every allocation.
    pub fn new(
        heap: &'h mut Heap,
        roots: &'h mut dyn Roots,
        values: &'h Values,
    ) -> Result<Self, HeapBuildError> {
        let (symbol_class, array_class) = {
            let view = ImageView::new(heap).map_err(|_| HeapBuildError::Layout("image root"))?;
            let class = |name: &str, what: &'static str| {
                view.class_named(name)
                    .and_then(|c| class_index_of(&view, c))
                    .ok_or(HeapBuildError::Layout(what))
            };
            (
                class("Symbol", "no Symbol class")?,
                class("Array", "no Array class")?,
            )
        };
        Ok(Self {
            heap,
            roots,
            values,
            handles: Vec::new(),
            symbol_class,
            array_class,
        })
    }

    /// The heap.
    pub fn heap(&self) -> &Heap {
        self.heap
    }

    /// Roots `oop` in the handle stack and answers its handle.
    pub fn handle(&mut self, oop: Oop) -> Handle {
        self.handles.push(oop);
        Handle::from_index(self.handles.len() - 1)
    }

    /// The oop behind a handle, re-read at use time.
    pub fn oop(&self, handle: Handle) -> Result<Oop, HeapBuildError> {
        self.handles
            .get(handle.index())
            .copied()
            .ok_or(HeapBuildError::StaleHandle(handle))
    }

    fn object(&self, handle: Handle) -> Result<Oop, HeapBuildError> {
        let oop = self.oop(handle)?;
        if oop.is_reference() {
            Ok(oop)
        } else {
            Err(HeapBuildError::NotAnObject(handle))
        }
    }

    fn alloc(&mut self, request: AllocRequest) -> Result<Oop, HeapBuildError> {
        let mut roots = LiveRoots {
            caller: &mut *self.roots,
            handles: &mut self.handles,
        };
        let worker = self.heap.worker();
        Ok(self.heap.alloc(worker, &mut roots, request)?)
    }

    fn complete_bytes(&mut self, oop: Oop) -> Result<(), HeapBuildError> {
        self.values
            .complete_bytes(self.heap, oop)
            .map_err(|e| HeapBuildError::Completer(CompleterError::Values(e)))
    }

    /// Element count of the object behind a handle.
    fn len_of(&self, handle: Handle) -> Result<usize, HeapBuildError> {
        Ok(self.heap.len(self.object(handle)?))
    }

    /// Appends a class record (no objects yet).
    fn define_record(&mut self, record: ClassRecord) -> Result<ClassIndex, HeapBuildError> {
        Ok(self.heap.classes_mut().define(record)?)
    }

    /// Patches the name symbol and class object of a record.
    fn set_record_objects(
        &mut self,
        index: ClassIndex,
        name: Handle,
        class_object: Handle,
    ) -> Result<(), HeapBuildError> {
        let (name, class_object) = (self.object(name)?, self.object(class_object)?);
        let mut record = self
            .heap
            .classes()
            .get(index)
            .ok_or(HeapBuildError::Layout("class record"))?;
        record.name_symbol = name;
        record.class_object = class_object;
        self.heap.classes_mut().set(index, record)?;
        Ok(())
    }

    /// An empty method dictionary (`mt_core::layout::method_dictionary`).
    fn empty_method_dictionary(&mut self) -> Result<Handle, HeapBuildError> {
        let dictionary = self.allocate(
            self.array_class,
            Format::Pointers,
            method_dictionary::SLOT_COUNT,
            Tag::RUNTIME,
        )?;
        let selectors = self.allocate(self.array_class, Format::Pointers, 1, Tag::RUNTIME)?;
        let methods = self.allocate(self.array_class, Format::Pointers, 1, Tag::RUNTIME)?;
        let zero = self.small_integer(0)?;
        self.set_slot(dictionary, method_dictionary::SELECTORS, selectors)?;
        self.set_slot(dictionary, method_dictionary::METHODS, methods)?;
        self.set_slot(dictionary, method_dictionary::SIZE, zero)?;
        Ok(dictionary)
    }

    /// Declares the value class `index` through `mt-values`; the Symbols are read from their
    /// handles at the call, and `mt-values` roots them while it allocates.
    fn declare(
        &mut self,
        index: ClassIndex,
        fields: &[Handle],
        equality_key: Option<&[Handle]>,
        constraints: &[(Handle, Handle)],
    ) -> Result<Handle, LiveError> {
        let resolve = |live: &Self, handles: &[Handle]| -> Result<Vec<Oop>, HeapBuildError> {
            handles.iter().map(|h| live.object(*h)).collect()
        };
        let fields = resolve(self, fields).map_err(|e| LiveError::Lower(e.into()))?;
        let key = equality_key
            .map(|k| resolve(self, k))
            .transpose()
            .map_err(|e| LiveError::Lower(e.into()))?;
        let constraints = constraints
            .iter()
            .map(|(f, c)| Ok((self.object(*f)?, self.object(*c)?)))
            .collect::<Result<Vec<(Oop, Oop)>, HeapBuildError>>()
            .map_err(|e| LiveError::Lower(e.into()))?;
        let declaration = Declaration {
            fields: &fields,
            equality_key: key.as_deref(),
            constraints: &constraints,
            domain: DeclaredDomain::Nominal,
        };
        let descriptor = {
            let mut roots = LiveRoots {
                caller: &mut *self.roots,
                handles: &mut self.handles,
            };
            self.values.declare_value_class(
                self.heap,
                self.heap.worker(),
                &mut roots,
                index,
                &declaration,
            )?
        };
        Ok(self.handle(descriptor))
    }

    fn special(&self, index: usize) -> Oop {
        self.heap.slot(self.heap.image_root(), index)
    }

    /// The symbol table, its array and its size, read afresh (the table may have moved).
    fn symbol_table(&self) -> Result<(Oop, Oop, usize), HeapBuildError> {
        let table = self.special(special_objects::SYMBOL_TABLE);
        if !table.is_reference() {
            return Err(HeapBuildError::Layout("symbol table"));
        }
        let symbols = self.heap.slot(table, symbol_table::SYMBOLS);
        let size = self
            .heap
            .slot(table, symbol_table::SIZE)
            .small_integer_value()
            .and_then(|n| usize::try_from(n).ok())
            .ok_or(HeapBuildError::Layout("symbol table size"))?;
        if !symbols.is_reference() || size > self.heap.len(symbols) {
            return Err(HeapBuildError::Layout("symbol table array"));
        }
        Ok((table, symbols, size))
    }

    /// Binary search over the sorted symbol table: `Ok(position)` of the symbol spelled
    /// `name`, or `Err(insertion point)`.
    fn search_symbol(&self, name: &[u8]) -> Result<Result<usize, usize>, HeapBuildError> {
        let (_, symbols, size) = self.symbol_table()?;
        let (mut low, mut high) = (0usize, size);
        while low < high {
            let mid = (low + high) / 2;
            let entry = self.heap.slot(symbols, mid);
            if !entry.is_reference() || self.heap.format(entry) != Format::Bytes {
                return Err(HeapBuildError::Layout("symbol table entry"));
            }
            match self.heap.bytes(entry).cmp(name) {
                std::cmp::Ordering::Less => low = mid + 1,
                std::cmp::Ordering::Greater => high = mid,
                std::cmp::Ordering::Equal => return Ok(Ok(mid)),
            }
        }
        Ok(Err(low))
    }

    /// The binding of the global `name`, if the image has one.
    pub fn find_global_binding(&mut self, name: &str) -> Result<Option<Handle>, HeapBuildError> {
        let binding = ImageView::new(self.heap)
            .map_err(|_| HeapBuildError::Layout("image root"))?
            .global_binding(name);
        Ok(binding.map(|b| self.handle(b)))
    }

    /// The binding of the class variable `name` declared by the class `class_name`, if any.
    pub fn find_class_variable_binding(
        &mut self,
        class_name: &str,
        name: &str,
    ) -> Result<Option<Handle>, HeapBuildError> {
        let binding = {
            let view =
                ImageView::new(self.heap).map_err(|_| HeapBuildError::Layout("image root"))?;
            view.class_named(class_name).and_then(|class| {
                view.class_variable_bindings(class).into_iter().find(|b| {
                    view.slot(*b, global_binding::KEY)
                        .and_then(|k| view.text(k))
                        .is_some_and(|k| k == name)
                })
            })
        };
        Ok(binding.map(|b| self.handle(b)))
    }

    fn not_at_run_time<T>(what: &'static str) -> Result<T, HeapBuildError> {
        Err(HeapBuildError::NotAtRunTime(what))
    }
}

impl ImageBuilder for LiveHeap<'_> {
    type Handle = Handle;
    type Error = HeapBuildError;

    fn define_class(&mut self, _spec: ClassSpec) -> Result<ClassIndex, HeapBuildError> {
        Self::not_at_run_time("define_class")
    }

    fn set_immediate_classes(
        &mut self,
        _small_integer: Option<ClassIndex>,
        _character: Option<ClassIndex>,
        _small_float: Option<ClassIndex>,
    ) -> Result<(), HeapBuildError> {
        Self::not_at_run_time("set_immediate_classes")
    }

    fn install_well_known_objects(
        &mut self,
        _classes: &CoreClasses,
    ) -> Result<WellKnownObjects<Handle>, HeapBuildError> {
        Self::not_at_run_time("install_well_known_objects")
    }

    fn complete_class_record(
        &mut self,
        _index: ClassIndex,
        _name: Handle,
        _class_object: Handle,
    ) -> Result<(), HeapBuildError> {
        Self::not_at_run_time("complete_class_record")
    }

    fn small_integer(&mut self, value: i64) -> Result<Handle, HeapBuildError> {
        let oop = Oop::small_integer(value).ok_or(HeapBuildError::SmallIntegerRange(value))?;
        Ok(self.handle(oop))
    }

    fn character(&mut self, value: char) -> Result<Handle, HeapBuildError> {
        let oop = Oop::character(u32::from(value)).expect("every char is a scalar value");
        Ok(self.handle(oop))
    }

    fn intern_symbol(&mut self, name: &str) -> Result<Handle, HeapBuildError> {
        // The symbol table is shared with every worker's interpreter (`Interpreter::intern`):
        // lookups and insertions run under the heap's symbol lock, which is never held across
        // an allocation (ADR-011 A.2, ADR-015: an allocation is a GC point). The Symbol and a
        // larger table are allocated first; under the lock the table is searched again — a
        // Symbol another worker interned meanwhile wins — and changed in place.
        let bytes = name.as_bytes();
        let shared = std::sync::Arc::clone(self.heap.shared());
        {
            let _symbols = shared.symbols_lock();
            if let Ok(position) = self.search_symbol(bytes)? {
                let (_, symbols, _) = self.symbol_table()?;
                let existing = self.heap.slot(symbols, position);
                drop(_symbols);
                return Ok(self.handle(existing));
            }
        }
        // A fresh Symbol, rooted before anything else is allocated.
        let symbol = self
            .alloc(AllocRequest::bytes(self.symbol_class, bytes.len()).in_branch(Branch::Value))?;
        self.heap.set_bytes(symbol, bytes);
        self.complete_bytes(symbol)?;
        let handle = self.handle(symbol);
        let mut larger: Option<Handle> = None;
        loop {
            let full = {
                let _symbols = shared.symbols_lock();
                let at = match self.search_symbol(bytes)? {
                    Ok(position) => {
                        let (_, symbols, _) = self.symbol_table()?;
                        let existing = self.heap.slot(symbols, position);
                        drop(_symbols);
                        return Ok(self.handle(existing));
                    }
                    Err(at) => at,
                };
                let (table, mut symbols, size) = self.symbol_table()?;
                if size == self.heap.len(symbols) {
                    // Full: move the entries into the prepared larger array, if it fits.
                    let prepared = larger
                        .map(|h| self.object(h))
                        .transpose()?
                        .filter(|grown| self.heap.len(*grown) > size);
                    if let Some(grown) = prepared {
                        for i in 0..size {
                            let entry = self.heap.slot(symbols, i);
                            self.heap.set_slot(grown, i, entry);
                        }
                        self.heap.set_slot(table, symbol_table::SYMBOLS, grown);
                        symbols = grown;
                    }
                }
                if self.heap.len(symbols) > size {
                    for i in (at..size).rev() {
                        let entry = self.heap.slot(symbols, i);
                        self.heap.set_slot(symbols, i + 1, entry);
                    }
                    let symbol = self.oop(handle)?;
                    self.heap.set_slot(symbols, at, symbol);
                    let new_size = Oop::small_integer(size as i64 + 1).expect("a table size");
                    self.heap.set_slot(table, symbol_table::SIZE, new_size);
                    return Ok(handle);
                }
                size
            };
            // Outside the lock: a larger array for the next round.
            let grown = self.allocate(
                self.array_class,
                Format::Pointers,
                (full * 2).max(8),
                Tag::RUNTIME,
            )?;
            larger = Some(grown);
        }
    }

    fn interned_symbols(&mut self) -> Result<Vec<Handle>, HeapBuildError> {
        Self::not_at_run_time("interned_symbols")
    }

    fn value_bytes(&mut self, class: ClassIndex, bytes: &[u8]) -> Result<Handle, HeapBuildError> {
        let oop = self.alloc(AllocRequest::bytes(class, bytes.len()).in_branch(Branch::Value))?;
        self.heap.set_bytes(oop, bytes);
        self.complete_bytes(oop)?;
        Ok(self.handle(oop))
    }

    fn value_words(&mut self, class: ClassIndex, words: &[u64]) -> Result<Handle, HeapBuildError> {
        let oop = self.alloc(AllocRequest::words(class, words.len()).in_branch(Branch::Value))?;
        for (i, word) in words.iter().enumerate() {
            self.heap.set_word(oop, i, *word);
        }
        self.complete_bytes(oop)?;
        Ok(self.handle(oop))
    }

    fn declare_value_class(
        &mut self,
        _decl: &ValueClassDecl<'_, Handle>,
    ) -> Result<Handle, HeapBuildError> {
        Self::not_at_run_time("declare_value_class")
    }

    fn complete_pointer_value(&mut self, object: Handle) -> Result<(), HeapBuildError> {
        let oop = self.object(object)?;
        self.values
            .complete(self.heap, oop)
            .map_err(|e| HeapBuildError::Completer(CompleterError::Values(e)))
    }

    fn freeze(&mut self, object: Handle) -> Result<(), HeapBuildError> {
        let oop = self.object(object)?;
        self.heap.set_tag(oop, Tag::VALUE);
        Ok(())
    }

    fn allocate(
        &mut self,
        class: ClassIndex,
        format: Format,
        len: usize,
        tag: Tag,
    ) -> Result<Handle, HeapBuildError> {
        let oop = self.alloc(
            AllocRequest::new(class, format, len)
                .with_tag(tag)
                .in_class(AllocationClass::Application),
        )?;
        Ok(self.handle(oop))
    }

    fn allocate_value(&mut self, class: ClassIndex, len: usize) -> Result<Handle, HeapBuildError> {
        let oop = self.alloc(
            AllocRequest::pointers(class, len)
                .in_branch(mt_core::Branch::Value)
                .in_class(AllocationClass::Application),
        )?;
        Ok(self.handle(oop))
    }

    fn set_slot(
        &mut self,
        object: Handle,
        index: usize,
        value: Handle,
    ) -> Result<(), HeapBuildError> {
        let target = self.object(object)?;
        let value = self.oop(value)?;
        self.heap.set_slot(target, index, value);
        Ok(())
    }

    fn slot(&mut self, object: Handle, index: usize) -> Result<Handle, HeapBuildError> {
        let target = self.object(object)?;
        let value = self.heap.slot(target, index);
        Ok(self.handle(value))
    }

    fn mark(&self) -> usize {
        self.handles.len()
    }

    fn release_to(&mut self, mark: usize) {
        self.handles.truncate(mark);
    }

    fn set_image_root(&mut self, _special_objects: Handle) -> Result<(), HeapBuildError> {
        Self::not_at_run_time("set_image_root")
    }

    fn write_image(
        &mut self,
        _meta: &ImageMeta,
        _path: &std::path::Path,
    ) -> Result<usize, HeapBuildError> {
        Self::not_at_run_time("write_image")
    }
}

/// Binding literals resolved against the image behind a [`LiveHeap`].
#[derive(Clone, Copy, Debug, Default)]
pub struct LiveBindings;

impl<'h> Bindings<LiveHeap<'h>> for LiveBindings {
    fn global_binding(
        &mut self,
        b: &mut LiveHeap<'h>,
        name: &str,
    ) -> Result<Option<Handle>, HeapBuildError> {
        b.find_global_binding(name)
    }

    fn class_variable_binding(
        &mut self,
        b: &mut LiveHeap<'h>,
        class_name: &str,
        name: &str,
    ) -> Result<Option<Handle>, HeapBuildError> {
        b.find_class_variable_binding(class_name, name)
    }
}

/// Why a run-time compilation failed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LiveError {
    /// The source does not parse or compile; `line`/`column` are positions in the source.
    Compile {
        /// What went wrong.
        message: String,
        /// One-based line.
        line: usize,
        /// One-based column.
        column: usize,
    },
    /// A model handed to [`assemble_method_into_image`] failed the verifier of record (ADR-021
    /// B.2, slice WS-B6.2).
    Verifier(VerifyError),
    /// A model handed to [`assemble_method_into_image`] names a global or class variable the
    /// image binds nowhere (ADR-021 B.2: "undeclared").
    Undeclared(String),
    /// A model handed to [`assemble_method_into_image`] was compiled for another class than the
    /// one it is assembled in.
    WrongClass {
        /// The class the model names (`Foo` or `Foo class`).
        model: String,
        /// The class or metaclass it is assembled in.
        class: String,
    },
    /// The image does not follow the boot layouts; the text names the expectation.
    Layout(String),
    /// Lowering into the heap failed.
    Lower(LowerError<HeapBuildError>),
    /// `mt-values` rejected a run-time value declaration (§1.7.1).
    Declaration(DeclarationError),
    /// The export projection declared with a run-time value class is not complete and sound
    /// (ADR-016 §3); the problems, joined.
    Projection(String),
}

/// An export projection declared with a run-time value class (ADR-016 §3): `(field Symbol,
/// representation-kind Symbol)` pairs, `(limit Symbol, value)` pairs, and the names of any other
/// keys the declaration had (a complete validation refuses them).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LiveProjection {
    /// The described fields with their kinds, in declaration order.
    pub fields: Vec<(Oop, Oop)>,
    /// The declared limits.
    pub limits: Vec<(Oop, i64)>,
    /// Keys other than `#fields` and `#limits`.
    pub unknown: Vec<String>,
}

impl fmt::Display for LiveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LiveError::Compile {
                message,
                line,
                column,
            } => write!(f, "{line}:{column}: {message}"),
            LiveError::Verifier(error) => {
                write!(f, "generated code failed verification: {error}")
            }
            LiveError::Undeclared(name) => write!(f, "undeclared variable {name}"),
            LiveError::WrongClass { model, class } => {
                write!(f, "the model is compiled for {model}, not {class}")
            }
            LiveError::Layout(what) => write!(f, "unexpected image layout: {what}"),
            LiveError::Lower(e) => write!(f, "{e}"),
            LiveError::Declaration(e) => write!(f, "invalid value declaration: {e}"),
            LiveError::Projection(problems) => write!(f, "invalid export projection: {problems}"),
        }
    }
}

impl std::error::Error for LiveError {}

impl From<LowerError<HeapBuildError>> for LiveError {
    fn from(e: LowerError<HeapBuildError>) -> Self {
        LiveError::Lower(e)
    }
}

impl From<DeclarationError> for LiveError {
    fn from(e: DeclarationError) -> Self {
        LiveError::Declaration(e)
    }
}

/// The compiler's view of a class of the image: its name, the instance variables of the whole
/// chain (with the runtime slots first for class-like receivers, as the boot lays them out),
/// the class variables of the chain with their declaring classes and their forms, and on the
/// class side the forms of the class-side instance variables — read from the metaclasses'
/// declarations records (ADR-021 F.1), so that code compiled in the class's scope at run time
/// (`Compiler evaluate:for:`, `classVarNamed:` and `classVarNamed:put:`, `compilerCompile`)
/// desugars a `local`, `dynamic` or `once` name exactly as the boot did: reflection respects
/// the forms.
pub fn class_context(view: &ImageView<'_>, class: Oop) -> Result<ClassContext, LiveError> {
    let nil = view.nil();
    let this_class = view
        .slot(class, class_object::THIS_CLASS)
        .ok_or_else(|| LiveError::Layout("the compile scope is not a class object".into()))?;
    let is_meta = this_class != nil;
    let instance_side = if is_meta { this_class } else { class };
    let class_name = view
        .class_name(instance_side)
        .ok_or_else(|| LiveError::Layout("the class has no name".into()))?;
    let chain = view.superclass_chain(class);
    let class_like = is_meta
        || chain.iter().any(|c| {
            matches!(
                view.class_name(*c).as_deref(),
                Some("Behavior" | "Class" | "Metaclass")
            )
        });
    let mut instance_variables: Vec<String> = if class_like {
        CLASS_OBJECT_SLOT_NAMES
            .iter()
            .map(|s| s.to_string())
            .collect()
    } else {
        Vec::new()
    };
    for c in &chain {
        instance_variables.extend(view.instance_variable_names(*c));
    }
    let mut class_variables = Vec::new();
    let mut slot_forms = BTreeMap::new();
    for c in view.superclass_chain(instance_side) {
        let declaring_class = view.class_name(c).unwrap_or_default();
        let declarations = view.declarations(c);
        let form_of = |name: &str| {
            declarations
                .iter()
                .find(|(declared, _)| declared == name)
                .and_then(|(_, form)| ClassSideForm::from_marker(form))
                .unwrap_or_default()
        };
        for binding in view.class_variable_bindings(c) {
            if let Some(name) = view
                .slot(binding, global_binding::KEY)
                .and_then(|k| view.text(k))
            {
                let form = form_of(&name);
                class_variables.push(ClassVariable {
                    name,
                    declaring_class: declaring_class.clone(),
                    form,
                });
            }
        }
        if is_meta && let Some(metaclass) = view.class_of(c) {
            for name in view.instance_variable_names(metaclass) {
                let form = form_of(&name);
                if form.has_facility() {
                    slot_forms.insert(name, form);
                }
            }
        }
    }
    Ok(ClassContext {
        class_name,
        instance_variables,
        class_variables,
        is_meta,
        slot_forms,
    })
}

/// The [`CodeClasses`] of a loaded image, by class name.
pub fn code_classes(view: &ImageView<'_>) -> Result<CodeClasses, LiveError> {
    let index = |name: &str| {
        view.class_named(name)
            .and_then(|class| class_index_of(view, class))
    };
    let required = |name: &str| {
        index(name).ok_or_else(|| LiveError::Layout(format!("the image has no class {name}")))
    };
    let manifest_slots = match view.class_named("CaptureManifest") {
        Some(class) => {
            let layout: Vec<String> = view
                .superclass_chain(class)
                .into_iter()
                .flat_map(|c| view.instance_variable_names(c))
                .collect();
            Some(ManifestSlots::from_layout(&layout).map_err(|slot| {
                LiveError::Layout(format!("CaptureManifest has no instance variable {slot}"))
            })?)
        }
        None => None,
    };
    Ok(CodeClasses {
        array: required("Array")?,
        byte_array: required("ByteArray")?,
        string: index("String"),
        large_integer: index("LargeInteger"),
        float: index("Float"),
        compiled_method: index("CompiledMethod"),
        compiled_block: index("CompiledBlock"),
        capture_manifest: index("CaptureManifest"),
        manifest_slots,
    })
}

/// Compiles `source` as a doit and lowers it into the image: the `CompiledMethod` object
/// (selector `DoIt`, no arguments) is answered, rooted nowhere but reachable from nothing —
/// the caller activates or roots it at once.
///
/// `receiver` is the object the doit will run on; `class` the class object whose scope the
/// doit is compiled in, or `None` for the receiver's class. Globals are the image's globals
/// table; `primitive_effects` is the runtime's primitive table (for pragmas). The source is
/// kept in `SOURCE` when `keep_source` is set.
#[allow(clippy::too_many_arguments)]
pub fn compile_doit_into_image(
    heap: &mut Heap,
    roots: &mut dyn Roots,
    values: &Values,
    source: &str,
    receiver: Oop,
    class: Option<Oop>,
    primitive_effects: &BTreeMap<String, EffectCategory>,
    keep_source: bool,
) -> Result<Oop, LiveError> {
    let (owner, context, classes, known_oops, globals) = {
        let view = ImageView::new(heap).map_err(|e| LiveError::Layout(e.to_string()))?;
        let owner = match class {
            Some(c) if c.is_reference() => c,
            _ => view
                .class_of(receiver)
                .ok_or_else(|| LiveError::Layout("the receiver has no class object".into()))?,
        };
        let context = class_context(&view, owner)?;
        let classes = code_classes(&view)?;
        let known = (
            view.nil(),
            view.special(special_objects::TRUE),
            view.special(special_objects::FALSE),
        );
        (owner, context, classes, known, view.global_names())
    };
    let mut scope = GlobalNames::new(globals);
    for (name, effect) in primitive_effects {
        scope.declare_primitive(name.clone(), *effect);
    }
    let position = |span: mt_syntax::Span| span.line_column(source);
    let node = mt_syntax::parse_doit(source).map_err(|e| {
        let (line, column) = position(e.span);
        LiveError::Compile {
            message: e.message,
            line,
            column,
        }
    })?;
    let method = compile_doit(&node, &context, &scope).map_err(|e| {
        let (line, column) = position(e.span);
        LiveError::Compile {
            message: e.message,
            line,
            column,
        }
    })?;
    let mut live = LiveHeap::new(heap, roots, values).map_err(|e| LiveError::Lower(e.into()))?;
    let known = WellKnownObjects {
        nil: live.handle(known_oops.0),
        true_object: live.handle(known_oops.1),
        false_object: live.handle(known_oops.2),
    };
    let owner = live.handle(owner);
    let mut bindings = LiveBindings;
    let handle = {
        let mut code = CodeLowerer::new(&mut live, &mut bindings, classes, known);
        code.lower_method(&method, owner, keep_source.then_some(source), None)?
    };
    live.oop(handle).map_err(|e| LiveError::Lower(e.into()))
}

/// Compiles `source` as a method of the class or metaclass object `class` and lowers it into
/// the image, installing it nowhere: the `CompiledMethod` object is answered, rooted nowhere —
/// the caller roots it at once. The method twin of [`compile_doit_into_image`] (ADR-021 B.1,
/// slice M7.0: the `compilerCompile` primitive behind `Compiler compile:in:classified:`), so a
/// method compiled at run time has exactly the layout `manytalk build` gives one: the same
/// [`CodeLowerer`], the image's own binding objects as `Global` and `ClassVariable` literals (a
/// name bound nowhere is a compile error, "undeclared"), Symbols interned under the heap's
/// symbol lock, the Rust verifier's acceptance (`mt_compiler` verifies every method it
/// produces). Installation stays `Behavior >> addSelector:withMethod:` (§28.3).
///
/// The source is parsed as a method (`pattern body`) and compiled in the class's scope
/// ([`class_context`]: the instance variables of the chain, the class variables with their
/// declaring classes and forms, the class side for a metaclass) under the temporaries policy of
/// the class's package (ADR-012 §6), read from the `Package` record `Smalltalk packages` carries
/// for the class object's PACKAGE Symbol ([`ImageView::package_temporaries`]; ADR-021 C.1) —
/// `#immutable` when the image has no record for it, the policy of every corpus package today —
/// so the method compiles as `build` compiled the installed one. Globals are the image's globals
/// table; `primitive_effects` is the runtime's primitive table (for `<primitive:>` pragmas).
/// `category` is interned into `CATEGORY` (`None` stores `nil`, as a doit's); the source is
/// kept in `SOURCE` when `keep_source` is set. A parse or compile error is
/// [`LiveError::Compile`] with the compiler's own message and position; a `class` that is not
/// a class or metaclass object is [`LiveError::Layout`].
#[allow(clippy::too_many_arguments)]
pub fn compile_method_into_image(
    heap: &mut Heap,
    roots: &mut dyn Roots,
    values: &Values,
    source: &str,
    class: Oop,
    category: Option<&str>,
    primitive_effects: &BTreeMap<String, EffectCategory>,
    keep_source: bool,
) -> Result<Oop, LiveError> {
    let (context, classes, known_oops, globals, policy) = {
        let view = ImageView::new(heap).map_err(|e| LiveError::Layout(e.to_string()))?;
        // `class_context` refuses anything but a class or metaclass object (`LiveError::Layout`).
        let context = class_context(&view, class)?;
        let classes = code_classes(&view)?;
        let known = (
            view.nil(),
            view.special(special_objects::TRUE),
            view.special(special_objects::FALSE),
        );
        // The class's package policy (ADR-012 §6) from the package records (ADR-021 C.1).
        let this_class = view
            .slot(class, class_object::THIS_CLASS)
            .unwrap_or(view.nil());
        let instance_side = if this_class == view.nil() {
            class
        } else {
            this_class
        };
        let policy = view
            .slot(instance_side, class_object::PACKAGE)
            .and_then(|package| view.text(package))
            .and_then(|package| view.package_temporaries(&package))
            .unwrap_or_default();
        (context, classes, known, view.global_names(), policy)
    };
    let mut scope = GlobalNames::new(globals);
    for (name, effect) in primitive_effects {
        scope.declare_primitive(name.clone(), *effect);
    }
    let position = |span: mt_syntax::Span| span.line_column(source);
    let node = mt_syntax::parse_method(source).map_err(|e| {
        let (line, column) = position(e.span);
        LiveError::Compile {
            message: e.message,
            line,
            column,
        }
    })?;
    let options = CompileOptions::with_temporaries(policy);
    let method = compile_method_with(&node, &context, &scope, options).map_err(|e| {
        let (line, column) = position(e.span);
        LiveError::Compile {
            message: e.message,
            line,
            column,
        }
    })?;
    let mut live = LiveHeap::new(heap, roots, values).map_err(|e| LiveError::Lower(e.into()))?;
    let known = WellKnownObjects {
        nil: live.handle(known_oops.0),
        true_object: live.handle(known_oops.1),
        false_object: live.handle(known_oops.2),
    };
    let owner = live.handle(class);
    let mut bindings = LiveBindings;
    let handle = {
        let mut code = CodeLowerer::new(&mut live, &mut bindings, classes, known);
        code.lower_method(&method, owner, keep_source.then_some(source), category)?
    };
    live.oop(handle).map_err(|e| LiveError::Lower(e.into()))
}

/// Lowers `method` — the in-image compiler's model of a method, as `mt_bytecode` represents it —
/// into the image as a method of the class or metaclass object `class`, installing it nowhere:
/// the `compiledMethodAssemble` primitive's host half (ADR-021 B.2, slice WS-B6.2), the third
/// entry beside [`compile_doit_into_image`] and [`compile_method_into_image`] over the same
/// [`CodeLowerer`], so a method assembled from a model has exactly the layout `manytalk build`
/// gives one. Before anything is allocated the model is **re-verified with
/// `mt_bytecode::verify_method`** against the class's instance size ([`LiveError::Verifier`]
/// on a rejection: the image never holds code the Rust verifier has not accepted) and checked to
/// name the class it is assembled in ([`LiveError::WrongClass`]); then the lowering resolves the
/// model's `Global` and `ClassVariable` literals to the image's own binding objects — a name bound
/// nowhere is [`LiveError::Undeclared`] — and interns its Symbols under the heap's symbol lock.
/// `source` is kept in `SOURCE` (`None` stores `nil` and omits the blocks' source spans),
/// `category` is interned into `CATEGORY` (`None` stores `nil`).
pub fn assemble_method_into_image(
    heap: &mut Heap,
    roots: &mut dyn Roots,
    values: &Values,
    method: &mt_bytecode::CompiledMethod,
    class: Oop,
    source: Option<&str>,
    category: Option<&str>,
) -> Result<Oop, LiveError> {
    let (context, classes, known_oops) = {
        let view = ImageView::new(heap).map_err(|e| LiveError::Layout(e.to_string()))?;
        let context = class_context(&view, class)?;
        let classes = code_classes(&view)?;
        let known = (
            view.nil(),
            view.special(special_objects::TRUE),
            view.special(special_objects::FALSE),
        );
        (context, classes, known)
    };
    if method.class_name != context.method_class_name() {
        return Err(LiveError::WrongClass {
            model: method.class_name.clone(),
            class: context.method_class_name(),
        });
    }
    let options = mt_bytecode::VerifyOptions {
        instance_variables: Some(context.instance_variables.len() as u16),
    };
    mt_bytecode::verify_method_with(method, options).map_err(LiveError::Verifier)?;
    let mut live = LiveHeap::new(heap, roots, values).map_err(|e| LiveError::Lower(e.into()))?;
    let known = WellKnownObjects {
        nil: live.handle(known_oops.0),
        true_object: live.handle(known_oops.1),
        false_object: live.handle(known_oops.2),
    };
    let owner = live.handle(class);
    let mut bindings = LiveBindings;
    let lowered = {
        let mut code = CodeLowerer::new(&mut live, &mut bindings, classes, known);
        code.lower_method(method, owner, source, category)
    };
    let handle = match lowered {
        Ok(handle) => handle,
        Err(LowerError::UnknownGlobal { name, .. }) => return Err(LiveError::Undeclared(name)),
        Err(LowerError::UnknownClassVariable { name, .. }) => {
            return Err(LiveError::Undeclared(name));
        }
        Err(other) => return Err(LiveError::Lower(other)),
    };
    live.oop(handle).map_err(|e| LiveError::Lower(e.into()))
}

/// One boundary-capture warning of a doit (slice A13): its position in the source and the
/// text of [`mt_compiler::boundaries::BoundaryWarning::message`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LiveWarning {
    /// One-based line of the block literal.
    pub line: usize,
    /// One-based column of the block literal.
    pub column: usize,
    /// What is captured, why it fails and what to write instead.
    pub message: String,
}

impl fmt::Display for LiveWarning {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}:{}: {}", self.line, self.column, self.message)
    }
}

/// The boundary operations an image declares: every method, instance or class side, whose
/// pragmas include `<boundaryBlock:kind:>` (slice A13; the same table `manytalk build` takes
/// from the sources).
pub fn boundary_table(view: &ImageView<'_>) -> BoundaryTable {
    let mut table = BoundaryTable::new();
    let mut classes = view.class_table();
    let metaclasses: Vec<Oop> = classes.iter().filter_map(|&c| view.class_of(c)).collect();
    classes.extend(metaclasses);
    classes.sort_by_key(|c| c.raw());
    classes.dedup();
    for class in classes {
        for (selector, method) in view.methods(class) {
            let Some(pragmas) = view.slot(method, mt_bytecode::layout::method::PRAGMAS) else {
                continue;
            };
            for pragma in view.slots(pragmas) {
                let name = view
                    .slot(pragma, mt_core::layout::pragma_object::SELECTOR)
                    .and_then(|s| view.text(s));
                if name.as_deref() != Some(mt_compiler::boundaries::BOUNDARY_PRAGMA) {
                    continue;
                }
                let arguments = view
                    .slot(pragma, mt_core::layout::pragma_object::ARGUMENTS)
                    .map(|a| view.slots(a))
                    .unwrap_or_default();
                let position = arguments.first().and_then(|&a| view.integer(a));
                let kind = arguments
                    .get(1)
                    .and_then(|&k| view.text(k))
                    .and_then(|k| BoundaryKind::named(&k));
                if let (Some(position), Some(kind), Some(selector)) =
                    (position, kind, view.text(selector))
                    && let Ok(position) = usize::try_from(position)
                {
                    table.declare(selector, BoundarySpec { position, kind });
                }
            }
        }
    }
    table
}

/// The boundary-capture warnings of `source` compiled as a doit on `receiver` (in the scope of
/// `class`, or of the receiver's class for `None`), without lowering anything into the image:
/// what [`compile_doit_into_image`] would compile, checked against the image's
/// [`boundary_table`] (slice A13). A doit that does not compile has no warnings — its errors
/// are [`compile_doit_into_image`]'s to report.
pub fn doit_warnings_in_image(
    heap: &Heap,
    source: &str,
    receiver: Oop,
    class: Option<Oop>,
) -> Result<Vec<LiveWarning>, LiveError> {
    let view = ImageView::new(heap).map_err(|e| LiveError::Layout(e.to_string()))?;
    let owner = match class {
        Some(c) if c.is_reference() => c,
        _ => view
            .class_of(receiver)
            .ok_or_else(|| LiveError::Layout("the receiver has no class object".into()))?,
    };
    let context = class_context(&view, owner)?;
    let table = boundary_table(&view);
    if table.is_empty() {
        return Ok(Vec::new());
    }
    let chain: Vec<String> = view
        .superclass_chain(owner)
        .into_iter()
        .rev()
        .filter_map(|c| view.class_name(c))
        .collect();
    let receiver_kind = ReceiverKind::of_chain(context.is_meta, chain.iter().map(String::as_str));
    let scope = GlobalNames::new(view.global_names());
    let Ok(node) = mt_syntax::parse_doit(source) else {
        return Ok(Vec::new());
    };
    let Ok(method) = compile_doit(&node, &context, &scope) else {
        return Ok(Vec::new());
    };
    let found = doit_warnings(
        &node,
        &method,
        &BoundaryContext {
            table: &table,
            receiver: receiver_kind,
            class_name: &context.class_name,
            instance_variables: &context.instance_variables,
        },
    );
    Ok(found
        .into_iter()
        .map(|w| {
            let (line, column) = w.span.line_column(source);
            LiveWarning {
                line,
                column,
                message: w.message,
            }
        })
        .collect())
}

/// Creates a concrete value class and its metaclass in a loaded image (`valueClassDeclare`,
/// `ValueClass named:fields:equalityKey:constraints:`): class-table records for both, class
/// and metaclass objects with the `mt_core::layout::class_object` slots (empty method
/// dictionaries, `KIND_VALUE`, `PACKAGE` and `CATEGORY` `nil` — a run-time class belongs to
/// no package), and the value descriptor established through
/// `mt_values::Values::declare_value_class` (fields = the superclass chain's fields followed by
/// `own_fields`, a fresh nominal domain). The new classes are **not published**: the
/// superclass's and its metaclass's `SUBCLASSES` and the `CLASS_TABLE` special array, which
/// every worker reads, are extended by the caller as a code modification with the world stopped
/// (ADR-015 H7; the `valueClassDeclare` primitive of `mt-interp` does it, allocating the larger
/// arrays first). Until then nothing reachable refers to the new objects. The class side is
/// **sealed** when the
/// definition completes (ADR-014 §1): the metaclass's declarations record
/// (`class_object::CLASS_SIDE_DECLARATIONS`) is an empty read-only Array — a run-time value
/// class declares no class-side variables and has no class-side `initialize`, so the record has
/// no `{ name. form }` pair (runtime layout version 8, ADR-021 F.1). Answers the class
/// object; **the name is not bound** — the corpus façade decides about `Smalltalk` (§1.10).
/// Nothing is created when the declaration is rejected.
///
/// `name` is the class-name Symbol, `superclass` a value class object (`ValueObject` for the
/// façade), `own_fields`, `equality_key` and `constraints` interned Symbols of the image.
///
/// `projection` is the class's export projection (ADR-016 §3), declared with the definition: it
/// is validated completely before anything is created (`crate::projection::validate_projection_parts`
/// against the class's fields: a problem is [`LiveError::Projection`] and no class exists) and
/// established with the class as a fresh read-only `ExportProjection` in its
/// `class_object::EXPORT_PROJECTION` slot, exactly as the boot lowers a header's
/// `#exportProjection`.
#[allow(clippy::too_many_arguments)]
pub fn define_value_class(
    heap: &mut Heap,
    roots: &mut dyn Roots,
    values: &Values,
    name: Oop,
    superclass: Oop,
    own_fields: &[Oop],
    equality_key: Option<&[Oop]>,
    constraints: &[(Oop, Oop)],
    projection: Option<&LiveProjection>,
) -> Result<Oop, LiveError> {
    let (metaclass_class, super_index, super_meta, super_meta_index, chain_fields, name_text) = {
        let view = ImageView::new(heap).map_err(|e| LiveError::Layout(e.to_string()))?;
        let metaclass_class = view
            .class_named("Metaclass")
            .and_then(|c| class_index_of(&view, c))
            .ok_or_else(|| LiveError::Layout("the image has no class Metaclass".into()))?;
        let super_index = class_index_of(&view, superclass)
            .ok_or_else(|| LiveError::Layout("the superclass is not a class object".into()))?;
        let super_meta = view
            .class_of(superclass)
            .ok_or_else(|| LiveError::Layout("the superclass has no metaclass".into()))?;
        let super_meta_index = class_index_of(&view, super_meta)
            .ok_or_else(|| LiveError::Layout("the metaclass has no class index".into()))?;
        let chain_fields: Vec<Oop> = view
            .superclass_chain(superclass)
            .into_iter()
            .filter_map(|c| view.slot(c, class_object::INSTANCE_VARIABLE_NAMES))
            .flat_map(|names| view.slots(names))
            .collect();
        let name_text = view
            .text(name)
            .ok_or_else(|| LiveError::Layout("the class name is not a Symbol".into()))?;
        (
            metaclass_class,
            super_index,
            super_meta,
            super_meta_index,
            chain_fields,
            name_text,
        )
    };
    // ADR-016 §3: a projection declared with the class is validated completely before
    // anything is created, against the class's whole field list.
    let projection_class = match projection {
        None => None,
        Some(projection) => {
            let view = ImageView::new(heap).map_err(|e| LiveError::Layout(e.to_string()))?;
            let text = |oop: Oop| view.text(oop).unwrap_or_default();
            let layout: Vec<String> = chain_fields
                .iter()
                .chain(own_fields)
                .map(|&field| text(field))
                .collect();
            let fields: Vec<(String, String)> = projection
                .fields
                .iter()
                .map(|&(field, kind)| (text(field), text(kind)))
                .collect();
            let limits: Vec<(String, i64)> = projection
                .limits
                .iter()
                .map(|&(limit, value)| (text(limit), value))
                .collect();
            let unknown: Vec<&str> = projection.unknown.iter().map(String::as_str).collect();
            let problems = crate::projection::validate_projection_parts(
                &name_text, &layout, &fields, &limits, &unknown,
            );
            if !problems.is_empty() {
                return Err(LiveError::Projection(problems.join("; ")));
            }
            let class = view
                .class_named("ExportProjection")
                .and_then(|c| class_index_of(&view, c))
                .ok_or_else(|| {
                    LiveError::Layout("the image has no class ExportProjection".into())
                })?;
            // The limit slots by name, the values as declared (validated above).
            let limit_slots: Vec<(usize, i64)> = limits
                .iter()
                .filter_map(|(name, value)| {
                    use mt_core::layout::export_projection as ep;
                    let slot = match name.as_str() {
                        "depth" => ep::DEPTH_LIMIT,
                        "nodes" => ep::NODE_LIMIT,
                        "bytes" => ep::BYTE_LIMIT,
                        "sequenceLength" => ep::SEQUENCE_LIMIT,
                        _ => return None,
                    };
                    Some((slot, *value))
                })
                .collect();
            Some((class, limit_slots))
        }
    };
    // Validate the declaration before anything is created: a dry run of mt-values' checks
    // against a record that does not exist is impossible, so check the cheap structural
    // facts here and let `declare` reject the rest after the records exist (see below).
    let mut live = LiveHeap::new(heap, roots, values).map_err(|e| LiveError::Lower(e.into()))?;
    // The projection's Symbols, rooted before the first allocation.
    let projection_fields: Vec<(Handle, Handle)> = projection.map_or_else(Vec::new, |p| {
        p.fields
            .iter()
            .map(|&(field, kind)| (live.handle(field), live.handle(kind)))
            .collect()
    });
    let name_h = live.handle(name);
    let super_h = live.handle(superclass);
    let super_meta_h = live.handle(super_meta);
    let mut all_fields: Vec<Handle> = chain_fields.iter().map(|f| live.handle(*f)).collect();
    let own: Vec<Handle> = own_fields.iter().map(|f| live.handle(*f)).collect();
    all_fields.extend(own.iter().copied());
    let key: Option<Vec<Handle>> =
        equality_key.map(|k| k.iter().map(|f| live.handle(*f)).collect());
    let constraint_handles: Vec<(Handle, Handle)> = constraints
        .iter()
        .map(|(f, c)| (live.handle(*f), live.handle(*c)))
        .collect();
    let class_side_len = live
        .len_of(super_h)
        .map_err(|e| LiveError::Lower(e.into()))?;
    let metaclass_slots = live
        .len_of(super_meta_h)
        .map_err(|e| LiveError::Lower(e.into()))?;

    let lower = |e: HeapBuildError| LiveError::Lower(e.into());
    // Records.
    let class_index = live
        .define_record(ClassRecord {
            name_symbol: name,
            class_object: Oop::NULL,
            format: Format::Pointers,
            branch: Branch::Value,
            instance_size: all_fields.len() as u32,
            superclass: Some(super_index),
            descriptor: None,
        })
        .map_err(lower)?;
    let meta_name_h = live
        .intern_symbol(&format!("{name_text} class"))
        .map_err(lower)?;
    let meta_name = live.object(meta_name_h).map_err(lower)?;
    let meta_index = live
        .define_record(ClassRecord {
            name_symbol: meta_name,
            class_object: Oop::NULL,
            format: Format::Pointers,
            branch: Branch::Identity,
            instance_size: class_side_len as u32,
            superclass: Some(super_meta_index),
            descriptor: None,
        })
        .map_err(lower)?;
    // Objects.
    let metaclass = live
        .allocate(
            metaclass_class,
            Format::Pointers,
            metaclass_slots,
            Tag::RUNTIME,
        )
        .map_err(lower)?;
    let class = live
        .allocate(meta_index, Format::Pointers, class_side_len, Tag::RUNTIME)
        .map_err(lower)?;
    let nil_h = {
        let nil = live.heap().nil();
        live.handle(nil)
    };
    let fill = |live: &mut LiveHeap<'_>,
                object: Handle,
                superclass: Handle,
                dictionary: Handle,
                format: i64,
                name: Handle,
                names: Handle,
                class_variables: Handle,
                this_class: Handle,
                index: ClassIndex,
                kind: i64|
     -> Result<(), HeapBuildError> {
        live.set_slot(object, class_object::SUPERCLASS, superclass)?;
        live.set_slot(object, class_object::METHOD_DICTIONARY, dictionary)?;
        let value = live.small_integer(format)?;
        live.set_slot(object, class_object::FORMAT, value)?;
        live.set_slot(object, class_object::NAME, name)?;
        live.set_slot(object, class_object::INSTANCE_VARIABLE_NAMES, names)?;
        live.set_slot(object, class_object::CLASS_VARIABLES, class_variables)?;
        live.set_slot(object, class_object::THIS_CLASS, this_class)?;
        let value = live.small_integer(i64::from(index.get()))?;
        live.set_slot(object, class_object::CLASS_INDEX, value)?;
        let value = live.small_integer(kind)?;
        live.set_slot(object, class_object::KIND, value)?;
        let empty = live.allocate(live.array_class, Format::Pointers, 0, Tag::RUNTIME)?;
        live.set_slot(object, class_object::SUBCLASSES, empty)?;
        Ok(())
    };
    let dictionary = live.empty_method_dictionary().map_err(lower)?;
    let names = live
        .allocate(live.array_class, Format::Pointers, own.len(), Tag::RUNTIME)
        .map_err(lower)?;
    for (i, field) in own.iter().enumerate() {
        live.set_slot(names, i, *field).map_err(lower)?;
    }
    let class_variables = live
        .allocate(live.array_class, Format::Pointers, 0, Tag::RUNTIME)
        .map_err(lower)?;
    fill(
        &mut live,
        class,
        super_h,
        dictionary,
        class_object::encode(Format::Pointers, all_fields.len() as u32),
        name_h,
        names,
        class_variables,
        nil_h,
        class_index,
        class_object::KIND_VALUE,
    )
    .map_err(lower)?;
    let meta_dictionary = live.empty_method_dictionary().map_err(lower)?;
    let no_names = live
        .allocate(live.array_class, Format::Pointers, 0, Tag::RUNTIME)
        .map_err(lower)?;
    // The class side's declarations record (ADR-014): no `var` declarations; sealed below,
    // when the definition is complete.
    let declarations = live
        .allocate(live.array_class, Format::Pointers, 0, Tag::RUNTIME)
        .map_err(lower)?;
    fill(
        &mut live,
        metaclass,
        super_meta_h,
        meta_dictionary,
        class_object::encode(Format::Pointers, class_side_len as u32),
        nil_h,
        no_names,
        declarations,
        class,
        meta_index,
        class_object::KIND_IDENTITY,
    )
    .map_err(lower)?;
    live.set_record_objects(class_index, name_h, class)
        .map_err(lower)?;
    live.set_record_objects(meta_index, meta_name_h, metaclass)
        .map_err(lower)?;
    // The descriptor (mt-values validates the whole declaration first; on rejection the two
    // records and objects stay unreferenced — the class table keeps the records, nothing
    // points at them and `Smalltalk` never learns the name).
    let descriptor = live.declare(
        class_index,
        &all_fields,
        key.as_deref(),
        &constraint_handles,
    )?;
    live.set_slot(class, class_object::DESCRIPTOR, descriptor)
        .map_err(lower)?;
    // ADR-016 §3: the projection, established with the class as the boot lowers a header's.
    if let Some((projection_class, limit_slots)) = projection_class {
        use mt_core::layout::export_projection as ep;
        let object = live
            .allocate(
                projection_class,
                Format::Pointers,
                ep::SLOT_COUNT,
                Tag::RUNTIME,
            )
            .map_err(lower)?;
        live.set_slot(object, ep::PROJECTED_CLASS, class)
            .map_err(lower)?;
        let version = live
            .small_integer(crate::projection::EXPORT_PROJECTION_VERSION)
            .map_err(lower)?;
        live.set_slot(object, ep::VERSION, version).map_err(lower)?;
        let pairs = live
            .allocate(
                live.array_class,
                Format::Pointers,
                projection_fields.len(),
                Tag::RUNTIME,
            )
            .map_err(lower)?;
        for (i, &(field, kind)) in projection_fields.iter().enumerate() {
            let pair = live
                .allocate(live.array_class, Format::Pointers, 2, Tag::RUNTIME)
                .map_err(lower)?;
            live.set_slot(pair, 0, field).map_err(lower)?;
            live.set_slot(pair, 1, kind).map_err(lower)?;
            live.freeze(pair).map_err(lower)?;
            live.set_slot(pairs, i, pair).map_err(lower)?;
        }
        live.freeze(pairs).map_err(lower)?;
        live.set_slot(object, ep::FIELDS, pairs).map_err(lower)?;
        for (slot, value) in limit_slots {
            let value = live.small_integer(value).map_err(lower)?;
            live.set_slot(object, slot, value).map_err(lower)?;
        }
        live.freeze(object).map_err(lower)?;
        live.set_slot(class, class_object::EXPORT_PROJECTION, object)
            .map_err(lower)?;
    }
    // ADR-014 §1: a class defined at run time is sealed when its definition completes. A value
    // class has neither a class-side `initialize` nor class-side variables of its own, so the
    // definition is complete here: the inherited class-side instance variables (`nil`) become
    // constants, and only a superclass's `var` declaration stays writable.
    live.freeze(declarations).map_err(lower)?;
    live.oop(class).map_err(lower)
}
