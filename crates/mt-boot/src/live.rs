//! Lowering compiled code into a *loaded* image at run time: the `compilerEvaluate` path of
//! the interpreter's host (`manytalk run --eval`, `Compiler evaluate:`) and, since slice M7.0,
//! its method twin `compilerCompile` (`Compiler compile:in:classified:`, ADR-021 B.1;
//! [`compile_method_into_image`]).
//!
//! [`LiveHeap`] is the [`ImageBuilder`] over a heap restored from an image. It uses the same
//! [`CodeLowerer`] as the boot, so a method compiled at run time has exactly the layout of a
//! method of the image: the `CompiledMethod`/`CompiledBlock` slots of `mt_bytecode::layout`,
//! array literals, read-only manifests, binding literals that are the image's own binding
//! objects. What differs from the boot:
//!
//! - **Symbols** are interned into the image's symbol table, which is **hashed** by the Symbols'
//!   semantic hash (ADR-038 B; slice WS-S1): the builder lays it out so, and the interpreter
//!   (`Interpreter::intern`) and [`LiveHeap`] look names up in it and insert them by the same
//!   functions, `mt_heap::symbols`. A rehash takes a fresh runtime-protected `Array`; the old one
//!   is garbage.
//! - **Bindings** are looked up in the image: a `Global` literal resolves to the globals
//!   table's binding, a `ClassVariable` literal to the declaring class's `CLASS_VARIABLES`
//!   entry. An unknown name is a compile error ("undeclared"); no binding is ever created.
//! - **Values** complete through `mt_values::Values` directly (shared with the host by
//!   reference; a declaration draws a domain id from its atomic generator).
//! - **Classes** are not defined through the builder trait (those operations answer
//!   [`HeapBuildError::NotAtRunTime`]); [`define_class`] creates a class of any kind and its
//!   metaclass at run time — `classDefine`'s (ADR-021 C.3, slice A11.1) and, through
//!   [`define_value_class`], `valueClassDeclare`'s —, and the image cannot be written.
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
    ClassContext, ClassVariable, CompileOptions, GlobalScope, compile_doit, compile_method_with,
};
use mt_core::layout::{IMAGE_SHARED_TAG, class_object, global_binding, special_objects};
use mt_core::reshape::ClassAfter;
use mt_core::{AllocationClass, Branch, ClassIndex, Format, Oop, Tag};
use mt_heap::symbols::{Insertion, SymbolTableFault};
use mt_heap::{AllocRequest, ClassRecord, Heap, ImageMeta, Roots, Visit};
use mt_syntax::tonel::{ClassKind, EscapeSchema, ExportProjectionDecl, InstanceShape, StonValue};
use mt_syntax::{ClassSideForm, DeclaredRule, TemporariesPolicy};
use mt_values::{CompilerClasses, Declaration, DeclarationError, DeclaredDomain, Values};

use crate::declared::{
    FacilityBinding, FacilityLayouts, FacilityTarget, RuntimeDeclaration, generate, generated_rules,
};
use crate::heap_builder::{Handle, HeapBuildError, add_method_to};
use crate::image::{ClassSpec, CoreClasses, ImageBuilder, WellKnownObjects};
use crate::inspect::{ImageView, class_index_of};
use crate::lower::{
    Bindings, CapturePlanSlots, CodeClasses, CodeLowerer, EscapeSchemaSlots, LowerError,
    ManifestSlots, PlanLayoutError, method_dictionary_for,
};
use crate::plan::CLASS_OBJECT_SLOT_NAMES;
use crate::values::{CompleterError, ValueClassDecl};

/// The caller's roots and the builder's handle stack, presented as one.
struct LiveRoots<'r> {
    caller: &'r mut dyn Roots,
    handles: &'r mut Vec<Oop>,
}

impl Roots for LiveRoots<'_> {
    fn trace(&mut self, visit: Visit, visitor: &mut dyn FnMut(&mut Oop)) {
        self.caller.trace(visit, visitor);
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
                view.kernel_class(name)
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

    /// The session's value state, given to [`new`](Self::new).
    pub(crate) fn values(&self) -> &'h Values {
        self.values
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

    /// The method dictionary of a class under definition: empty, of the smallest size.
    fn empty_method_dictionary(&mut self) -> Result<Handle, HeapBuildError> {
        let array = self.array_class;
        method_dictionary_for(self, array, 0)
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

    /// The binding of the class variable `name` declared by the class named `class_name` along
    /// the superclass chain of the compile scope `scope` (a class or metaclass object), found by
    /// object rather than by the declaring class's global name (ADR-021 C.3, C.5; WS-A11.1): a
    /// class under definition is unbound, and a new version shares its name with the class it
    /// replaces. `None` when no class of the chain is so named or declares the variable.
    pub fn find_class_variable_binding_in_chain(
        &mut self,
        scope: Handle,
        class_name: &str,
        name: &str,
    ) -> Result<Option<Handle>, HeapBuildError> {
        let scope = self.object(scope)?;
        let binding = {
            let view =
                ImageView::new(self.heap).map_err(|_| HeapBuildError::Layout("image root"))?;
            let this_class = view.slot(scope, class_object::THIS_CLASS);
            let instance_side = match this_class {
                Some(c) if c != view.nil() && c.is_reference() => c,
                _ => scope,
            };
            view.superclass_chain(instance_side)
                .into_iter()
                .filter(|&c| view.class_name(c).as_deref() == Some(class_name))
                .flat_map(|c| view.class_variable_bindings(c))
                .find(|&b| {
                    view.slot(b, global_binding::KEY)
                        .and_then(|k| view.text(k))
                        .is_some_and(|k| k == name)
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
        _float: Option<ClassIndex>,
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

    fn float(&mut self, class: ClassIndex, value: f64) -> Result<Handle, HeapBuildError> {
        match Oop::small_float(value) {
            Some(oop) => Ok(self.handle(oop)),
            None => self.value_words(class, &[mt_values::canonical_float_bits(value)]),
        }
    }

    fn intern_symbol(&mut self, name: &str) -> Result<Handle, HeapBuildError> {
        // The symbol table is shared with every worker's interpreter (`Interpreter::intern`) and
        // read and changed by the same functions (`mt_heap::symbols`; ADR-038 B, slice WS-S1),
        // which hold the heap's symbol lock for their reads and stores, never across an allocation
        // (ADR-011 A.2, ADR-015: an allocation is a GC point). The Symbol and a larger table are
        // allocated here first; the insertion then searches the table again — a Symbol another
        // worker interned meanwhile wins.
        let fault = |f: SymbolTableFault| HeapBuildError::Layout(f.0);
        let bytes = name.as_bytes();
        let hash = self.heap.symbol_hash(bytes);
        if let Some(existing) = self.heap.find_symbol(hash, bytes).map_err(fault)? {
            return Ok(self.handle(existing));
        }
        // A fresh Symbol, completed with the hash its probe took (ADR-038 A) and rooted before
        // anything else is allocated.
        let symbol = self
            .alloc(AllocRequest::bytes(self.symbol_class, bytes.len()).in_branch(Branch::Value))?;
        self.heap.set_bytes(symbol, bytes);
        self.heap
            .complete_value(symbol, hash)
            .map_err(|e| HeapBuildError::Completer(CompleterError::Completion(e)))?;
        let handle = self.handle(symbol);
        let mut larger: Option<Handle> = None;
        loop {
            let prepared = larger.map(|h| self.object(h)).transpose()?;
            let slots = match self.heap.insert_symbol(self.oop(handle)?, prepared) {
                Ok(Insertion::Interned(interned)) if interned == self.oop(handle)? => {
                    return Ok(handle);
                }
                Ok(Insertion::Interned(existing)) => return Ok(self.handle(existing)),
                Ok(Insertion::Rehash { slots }) => slots,
                Err(f) => return Err(fault(f)),
            };
            // Outside the lock: a table of the rehash rule's length for the next round.
            larger =
                Some(self.allocate(self.array_class, Format::Pointers, slots, Tag::RUNTIME)?);
        }
    }

    fn interned_symbols(&mut self) -> Result<Vec<Handle>, HeapBuildError> {
        Self::not_at_run_time("interned_symbols")
    }

    fn symbol_hashes(&self, _symbols: &[Handle]) -> Result<Vec<u32>, HeapBuildError> {
        Self::not_at_run_time("symbol_hashes")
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

    fn add_method(
        &mut self,
        dictionary: Handle,
        selector: Handle,
        method: Handle,
    ) -> Result<(), HeapBuildError> {
        let dictionary = self.object(dictionary)?;
        let (selector, method) = (self.object(selector)?, self.object(method)?);
        add_method_to(self.heap, dictionary, selector, method)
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

/// Binding literals resolved against the image behind a [`LiveHeap`]: a global by its name in
/// the globals table; a class variable by its declaring class **along the compile scope's
/// superclass chain, by object**, when the scope is given — a class under definition is not bound
/// yet, and a new version's name still names the class it replaces (ADR-021 C.3, C.5; slice
/// WS-A11.1) — and by the declaring class's global name otherwise.
#[derive(Clone, Copy, Debug, Default)]
pub struct LiveBindings {
    /// The compile scope: the class or metaclass object the code is compiled in, if any.
    pub scope: Option<Handle>,
}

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
        if let Some(scope) = self.scope
            && let Some(binding) =
                b.find_class_variable_binding_in_chain(scope, class_name, name)?
        {
            return Ok(Some(binding));
        }
        b.find_class_variable_binding(class_name, name)
    }
}

/// Class variables that a change of classes creates and has not installed yet, found before the
/// class's chain is searched: each by the name of its class and its own.
pub(crate) struct PendingBindings<'a> {
    pub(crate) pending: &'a [(String, String, Handle)],
    pub(crate) inner: LiveBindings,
}

impl<'h> Bindings<LiveHeap<'h>> for PendingBindings<'_> {
    fn global_binding(
        &mut self,
        b: &mut LiveHeap<'h>,
        name: &str,
    ) -> Result<Option<Handle>, HeapBuildError> {
        self.inner.global_binding(b, name)
    }

    fn class_variable_binding(
        &mut self,
        b: &mut LiveHeap<'h>,
        class_name: &str,
        name: &str,
    ) -> Result<Option<Handle>, HeapBuildError> {
        let mut pending = self.pending.iter();
        if let Some((_, _, handle)) = pending.find(|(c, n, _)| c == class_name && n == name) {
            return Ok(Some(*handle));
        }
        self.inner.class_variable_binding(b, class_name, name)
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
    /// A class definition at run time is invalid before anything is created (ADR-021 C.3,
    /// [`define_class`]): the text names the problem.
    Invalid(String),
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
            LiveError::Invalid(problem) => write!(f, "invalid class definition: {problem}"),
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

/// The classes of [`CompilerClasses`] as the image has them, found at the session's first compilation
/// ([`ImageView::kernel_class`]).
pub(crate) fn compiler_classes(view: &ImageView<'_>, values: &Values) -> CompilerClasses {
    values.compiler_classes(|| {
        let index = |name: &str| {
            view.kernel_class(name)
                .and_then(|class| class_index_of(view, class))
        };
        CompilerClasses {
            capture_plan: index("CapturePlan"),
            escape_schema: index("ExceptionEscapeSchema"),
            process_local: index("ProcessLocal"),
            dynamic_binding: index("DynamicBinding"),
            write_once: index("WriteOnce"),
            package: index("Package"),
            system_dictionary: index("SystemDictionary"),
        }
    })
}

/// The instance variables of the class `index` and of its superclasses, outermost first.
pub(crate) fn layout_of(view: &ImageView<'_>, index: ClassIndex) -> Vec<String> {
    let class = view.class_object(index);
    (class.into_iter())
        .flat_map(|class| view.superclass_chain(class))
        .flat_map(|c| view.instance_variable_names(c))
        .collect()
}

/// The [`CodeClasses`] of a loaded image: the kernel's classes, whatever their globals are bound to
/// ([`ImageView::kernel_class`]); `ScaledDecimal`'s, which no name finds
/// (D175), from `values`' known classes: the session found it by class when it opened the image
/// (`KnownClasses::with_scaled_decimal_of`), and no class declared later may take the numeric
/// domain (§1.8.1), so the answer holds for the session's life. Slice WS-K94: that walk of the
/// class table for each compiled or assembled method made `build --project`'s load step
/// O(M × C), a third of its time at 30 000 classes (the size audit's F23 row).
pub fn code_classes(view: &ImageView<'_>, values: &Values) -> Result<CodeClasses, LiveError> {
    let index = |name: &str| {
        view.kernel_class(name)
            .and_then(|class| class_index_of(view, class))
    };
    let required = |name: &str| {
        index(name).ok_or_else(|| LiveError::Layout(format!("the image has no class {name}")))
    };
    let manifest_slots = match index("CaptureManifest") {
        Some(manifest) => Some(
            ManifestSlots::from_layout(&layout_of(view, manifest)).map_err(|slot| {
                LiveError::Layout(format!("CaptureManifest has no instance variable {slot}"))
            })?,
        ),
        None => None,
    };
    // The class of a capture-plan literal (ADR-022 J row 3): the image's CapturePlan, its slots
    // by its fields, as the boot found them in the plan.
    let capture_plan = match compiler_classes(view, values).capture_plan {
        Some(plan) => {
            let slots =
                CapturePlanSlots::from_layout(&layout_of(view, plan)).map_err(|problem| {
                    LiveError::Layout(match problem {
                        PlanLayoutError::Missing(slot) => {
                            format!("CapturePlan has no instance variable {slot}")
                        }
                        PlanLayoutError::Unexpected(slot) => format!(
                            "CapturePlan has the instance variable {slot}, which a capture-plan literal cannot fill"
                        ),
                    })
                })?;
            Some((plan, slots))
        }
        None => None,
    };
    Ok(CodeClasses {
        array: required("Array")?,
        literal_array: index("LiteralArray"),
        byte_array: required("ByteArray")?,
        string: index("String"),
        large_integer: index("LargeInteger"),
        float: index("Float"),
        scaled_decimal: values.known().scaled_decimal,
        compiled_method: index("CompiledMethod"),
        compiled_block: index("CompiledBlock"),
        capture_manifest: index("CaptureManifest"),
        manifest_slots,
        capture_plan,
    })
}

/// **The live compiler's global scope** (slice WS-K81; the size audit's F21): a name is a global
/// when the image's globals table binds it — [`ImageView::is_global`], a binary search of the
/// sorted table, for each name the compiler asks about —, and a named primitive's effect category
/// is the runtime's table's, borrowed. Every compilation, doit and warning check at run time
/// copied every global's name into a `GlobalNames` before (30 659 names at application size) and
/// the primitives' names with them; this copies nothing. The view lives as long as the compiler
/// runs, so the scope answers for the image as the compilation sees it; the lowering that follows
/// resolves each global to its binding by the same search (`LiveHeap::find_global_binding`).
pub struct ImageGlobals<'v, 'h> {
    view: &'v ImageView<'h>,
    primitives: Option<&'v BTreeMap<String, EffectCategory>>,
}

impl<'v, 'h> ImageGlobals<'v, 'h> {
    /// The scope of the globals `view` binds, with the primitive table `primitives` when the
    /// compilation reads pragmas' effects from it.
    pub fn new(
        view: &'v ImageView<'h>,
        primitives: Option<&'v BTreeMap<String, EffectCategory>>,
    ) -> Self {
        ImageGlobals { view, primitives }
    }
}

impl GlobalScope for ImageGlobals<'_, '_> {
    fn is_global(&self, name: &str) -> bool {
        self.view.is_global(name)
    }

    fn primitive_effect(&self, name: &str) -> Option<EffectCategory> {
        self.primitives?.get(name).copied()
    }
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
    // The compilation runs while the view is open: its scope asks the image's globals table for
    // each name (`ImageGlobals`; slice WS-K81). The lowering after it needs the heap mutably.
    let (owner, classes, known_oops, method) = {
        let view = ImageView::new(heap).map_err(|e| LiveError::Layout(e.to_string()))?;
        let owner = match class {
            Some(c) if c.is_reference() => c,
            _ => view
                .class_of(receiver)
                .ok_or_else(|| LiveError::Layout("the receiver has no class object".into()))?,
        };
        let context = class_context(&view, owner)?;
        let classes = code_classes(&view, values)?;
        let known = (
            view.nil(),
            view.special(special_objects::TRUE),
            view.special(special_objects::FALSE),
        );
        let scope = ImageGlobals::new(&view, Some(primitive_effects));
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
        (owner, classes, known, method)
    };
    let mut live = LiveHeap::new(heap, roots, values).map_err(|e| LiveError::Lower(e.into()))?;
    let known = WellKnownObjects {
        nil: live.handle(known_oops.0),
        true_object: live.handle(known_oops.1),
        false_object: live.handle(known_oops.2),
    };
    let owner = live.handle(owner);
    let mut bindings = LiveBindings { scope: Some(owner) };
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
/// for the class object's PACKAGE Symbol (`ImageView::package_temporaries`; ADR-021 C.1) —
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
    // The compilation runs while the view is open: its scope asks the image's globals table for
    // each name (`ImageGlobals`; slice WS-K81). The lowering after it needs the heap mutably.
    let (classes, known_oops, method) = {
        let view = ImageView::new(heap).map_err(|e| LiveError::Layout(e.to_string()))?;
        // `class_context` refuses anything but a class or metaclass object (`LiveError::Layout`).
        let context = class_context(&view, class)?;
        let classes = code_classes(&view, values)?;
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
            .and_then(|package| {
                view.package_temporaries(&package, &compiler_classes(&view, values))
            })
            .unwrap_or_default();
        let scope = ImageGlobals::new(&view, Some(primitive_effects));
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
        (classes, known, method)
    };
    let mut live = LiveHeap::new(heap, roots, values).map_err(|e| LiveError::Lower(e.into()))?;
    let known = WellKnownObjects {
        nil: live.handle(known_oops.0),
        true_object: live.handle(known_oops.1),
        false_object: live.handle(known_oops.2),
    };
    let owner = live.handle(class);
    let mut bindings = LiveBindings { scope: Some(owner) };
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
#[allow(clippy::too_many_arguments)]
pub fn assemble_method_into_image(
    heap: &mut Heap,
    roots: &mut dyn Roots,
    values: &Values,
    method: &mt_bytecode::CompiledMethod,
    class: Oop,
    source: Option<&str>,
    category: Option<&str>,
    after: ClassAfter<'_>,
) -> Result<Oop, LiveError> {
    let (context, classes, known_oops) = {
        let view = ImageView::new(heap).map_err(|e| LiveError::Layout(e.to_string()))?;
        let context = class_context(&view, class)?;
        let classes = code_classes(&view, values)?;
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
        instance_variables: Some(match after.variables {
            Some(variables) => u16::try_from(variables).unwrap_or(u16::MAX),
            None => context.instance_variables.len() as u16,
        }),
    };
    mt_bytecode::verify_method_with(method, options).map_err(LiveError::Verifier)?;
    let mut live = LiveHeap::new(heap, roots, values).map_err(|e| LiveError::Lower(e.into()))?;
    let known = WellKnownObjects {
        nil: live.handle(known_oops.0),
        true_object: live.handle(known_oops.1),
        false_object: live.handle(known_oops.2),
    };
    let owner = live.handle(class);
    // A class variable resolves along the class's chain by object first: the class may be under
    // definition and unbound, or a new version sharing its name with the class it replaces
    // (ADR-021 C.3, C.5; slice WS-A11.1).
    let inner = LiveBindings { scope: Some(owner) };
    let pending = after.class_variables.iter();
    let pending: Vec<(String, String, Handle)> = pending
        .map(|(class, name, binding)| (class.clone(), name.clone(), live.handle(*binding)))
        .collect();
    let mut bindings = PendingBindings {
        pending: &pending,
        inner,
    };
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
    let scope = ImageGlobals::new(&view, None);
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
    let found = match found {
        Ok(found) => found,
        Err(no_stack) => {
            return Ok(vec![LiveWarning {
                line: 1,
                column: 1,
                message: format!("not checked for captures: {no_stack}"),
            }]);
        }
    };
    // The positions in one pass over the source, not one each (slice WS-K78).
    let starts: Vec<usize> = found.iter().map(|w| w.span.start).collect();
    let positions = mt_syntax::line_columns(source, &starts);
    Ok(found
        .into_iter()
        .zip(positions)
        .map(|(w, (line, column))| LiveWarning {
            line,
            column,
            message: w.message,
        })
        .collect())
}

/// A class definition at run time (ADR-021 C.3; slice A11.1): what [`define_class`] lowers into
/// a class and its metaclass — every name as text, the superclass as its class object. Built by
/// `manytalk`'s host from the `classDefine` primitive's validated argument, and by
/// [`define_value_class`] for `valueClassDeclare`.
#[derive(Clone, Debug, PartialEq)]
pub struct RuntimeClassSpec {
    /// The class name.
    pub name: String,
    /// The superclass object.
    pub superclass: Oop,
    /// Identity, value or abstract value.
    pub kind: ClassKind,
    /// The instance shape (`#type`).
    pub shape: InstanceShape,
    /// The instance variables the class adds (`#instVars`), or a value class's own fields
    /// (`#fields`), in layout order.
    pub instance_variables: Vec<String>,
    /// A value class's `#equalityKey`, which may name inherited fields; `None` means every field,
    /// the inherited ones first (§1.7.1).
    pub equality_key: Option<Vec<String>>,
    /// A value class's `#constraints` of the fields it declares: field → constraint. An inherited
    /// field keeps the constraint it has in the superclass.
    pub constraints: Vec<(String, String)>,
    /// `#classVars`: each name with its form and its rule (ADR-021 F.1), read by the Tonel
    /// reader's grammar ([`crate::declared::runtime_declaration`]).
    pub class_variables: Vec<RuntimeDeclaration>,
    /// `#classInstVars`, likewise.
    pub class_instance_variables: Vec<RuntimeDeclaration>,
    /// `#category`.
    pub category: Option<String>,
    /// `#package`.
    pub package: Option<String>,
    /// `#comment`.
    pub comment: Option<String>,
    /// `#escapeSchema` (an `Exception` subclass only, §19.11.1).
    pub escape_schema: Option<EscapeSchema>,
    /// `#exportProjection` (ADR-016 §3).
    pub export_projection: Option<ExportProjectionDecl>,
    /// Whether the class side is sealed when the definition completes (ADR-014 §1:
    /// `valueClassDeclare`, whose class has no class-side `initialize`), or left unsealed for the
    /// class-side `initialize` and `classSeal` of ADR-021 C.3's sequence (`classDefine`).
    pub seal: bool,
}

/// Whether `text` is a variable or class name: a letter or underscore, then letters, digits and
/// underscores, and none of the reserved words (what the Tonel reader accepts in a header).
fn is_name(text: &str) -> bool {
    let mut chars = text.chars();
    let first_ok = chars.next().is_some_and(|c| c == '_' || c.is_alphabetic());
    first_ok
        && chars.all(|c| c == '_' || c.is_ascii_digit() || c.is_alphabetic())
        && !matches!(
            text,
            "self" | "super" | "thisContext" | "nil" | "true" | "false"
        )
}

/// Creates a concrete value class and its metaclass in a loaded image (`valueClassDeclare`,
/// `ValueClass named:fields:equalityKey:constraints:`): [`define_class`] with the kind `Value`,
/// the superclass given (`ValueObject` for the façade), the fields, key and constraints as
/// Symbols of the image, no class-side variables, no package or category (a run-time class of
/// the façade belongs to no package), and the class side **sealed** when the definition
/// completes (ADR-014 §1): a value class declared through the façade has neither a class-side
/// `initialize` nor class-side variables, so its definition is complete here. The new class is
/// **not published** and **its name is not bound** — the `valueClassDeclare` primitive publishes
/// the class table and `SUBCLASSES` as a code modification (ADR-015 H7), the corpus façade
/// decides about `Smalltalk` (§1.10). Nothing is created when the declaration is rejected.
///
/// `projection` is the class's export projection (ADR-016 §3), validated completely before
/// anything is created ([`LiveError::Projection`]) and established with the class.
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
    let spec = {
        let view = ImageView::new(heap).map_err(|e| LiveError::Layout(e.to_string()))?;
        let symbol = |oop: Oop, what: &str| -> Result<String, LiveError> {
            let is_symbol = view
                .class_of(oop)
                .and_then(|c| view.class_name(c))
                .is_some_and(|c| c == "Symbol");
            match view.text(oop) {
                Some(text) if is_symbol => Ok(text),
                _ => Err(LiveError::Invalid(format!("{what} is not a Symbol"))),
            }
        };
        let name_text = view
            .text(name)
            .ok_or_else(|| LiveError::Layout("the class name is not a Symbol".into()))?;
        let fields = own_fields
            .iter()
            .enumerate()
            .map(|(i, f)| symbol(*f, &format!("field {}", i + 1)))
            .collect::<Result<Vec<_>, _>>()?;
        let key = equality_key
            .map(|key| {
                key.iter()
                    .enumerate()
                    .map(|(i, f)| symbol(*f, &format!("equality key entry {}", i + 1)))
                    .collect::<Result<Vec<_>, _>>()
            })
            .transpose()?;
        let constraints = constraints
            .iter()
            .map(|(f, c)| {
                Ok((
                    symbol(*f, "a constrained field")?,
                    symbol(*c, "a constraint")?,
                ))
            })
            .collect::<Result<Vec<_>, LiveError>>()?;
        let text = |oop: Oop| view.text(oop).unwrap_or_default();
        let export_projection = projection.map(|p| ExportProjectionDecl {
            fields: p.fields.iter().map(|&(f, k)| (text(f), text(k))).collect(),
            limits: p.limits.iter().map(|&(l, v)| (text(l), v)).collect(),
            extra: p
                .unknown
                .iter()
                .map(|k| (k.clone(), StonValue::Nil))
                .collect(),
        });
        RuntimeClassSpec {
            name: name_text,
            superclass,
            kind: ClassKind::Value,
            shape: InstanceShape::Normal,
            instance_variables: fields,
            equality_key: key,
            constraints,
            class_variables: Vec::new(),
            class_instance_variables: Vec::new(),
            category: None,
            package: None,
            comment: None,
            escape_schema: None,
            export_projection,
            seal: true,
        }
    };
    define_class(heap, roots, values, &spec)
}

/// The constraints a value class records of its representation fields, one entry for each in layout
/// order, `None` for an unconstrained one: a concrete class's descriptor has them, an abstract
/// class's `DESCRIPTOR` slot holds them alone. `None` for a class that records nothing: an abstract
/// one without a constrained field, own or inherited, and every identity class.
fn field_constraints(view: &ImageView<'_>, class: Oop) -> Option<Vec<Option<String>>> {
    let kind = view.integer(view.slot(class, class_object::KIND)?)?;
    let record = view.slot(class, class_object::DESCRIPTOR)?;
    if record == view.nil() {
        return None;
    }
    let constraints = match kind {
        class_object::KIND_VALUE => {
            view.slot(record, mt_values::layout::value_descriptor::CONSTRAINTS)?
        }
        class_object::KIND_ABSTRACT => record,
        _ => return None,
    };
    let names = view.slots(constraints);
    Some(names.into_iter().map(|name| view.text(name)).collect())
}

/// What [`define_class`] reads of the image before it validates and allocates.
struct DefinitionContext {
    metaclass_class: ClassIndex,
    string_class: ClassIndex,
    super_index: ClassIndex,
    super_meta: Oop,
    super_meta_index: ClassIndex,
    super_kind: i64,
    super_has_domain: bool,
    /// The instance variables of the superclass chain, root first.
    chain_fields: Vec<String>,
    /// The constraints of the inherited fields of a value class, field → constraint, as the
    /// nearest superclass that records any has them ([`field_constraints`]).
    chain_constraints: Vec<(String, String)>,
    /// The class-side instance variables of the chain.
    chain_class_instance_variables: Vec<String>,
    is_exception: bool,
    class_side_len: usize,
    metaclass_slots: usize,
    schema: Option<(ClassIndex, EscapeSchemaSlots)>,
    projection_class: Option<ClassIndex>,
    /// The superclass's class-side compile scope, which the class side's extends (ADR-021 F.1).
    super_class_side: ClassContext,
    /// The class-side instance variables with a facility form along the superclass chain, root
    /// first: the new class side binds a facility of its own for each.
    inherited_slots: Vec<(String, ClassSideForm)>,
    /// Their rules, read back from the superclass's generated method (only when there are any).
    inherited_rules: Result<BTreeMap<String, (ClassSideForm, Option<DeclaredRule>)>, String>,
    /// The class's package policy, the code classes, `nil`, `true`, `false` and the facilities'
    /// layouts: what the generated method needs, with the image's globals (`ImageGlobals` over the
    /// view, which stays open until it is compiled).
    policy: TemporariesPolicy,
    classes: CodeClasses,
    known: (Oop, Oop, Oop),
    layouts: FacilityLayouts,
}

/// Creates a class of any kind and its metaclass in a loaded image (ADR-021 C.3, slice A11.1;
/// `classDefine` through `manytalk`'s host, `valueClassDeclare` through
/// [`define_value_class`]), validating the whole definition before anything is created:
///
/// - the superclass is a class object of the kind the definition needs — an identity class for
///   `#kind : #identity`, a value or abstract value class for `#kind : #value` and `#abstract`
///   — and belongs to no privileged equality domain (§1.8); the primitive has refused `Object`
///   itself (§1, F.7) and a bound name before the call;
/// - the shape is `#normal`/`#variable`/`#bytes`/`#words` for an identity class, `#normal` for
///   a value class; a byte or word class declares no instance variables;
/// - instance variables (or fields) are names, distinct and not shadowing the chain's; an
///   abstract value class declares none (C.3);
/// - an equality key names fields of the class, its own or inherited (§1.7.1); a constraint names a
///   field the definition declares, as in a header, and is one of the vocabulary (§1.9.2);
/// - class variables and class-side instance variables are names, distinct across both lists
///   and not shadowing the chain's, each read with its form and rule by the Tonel reader's
///   grammar ([`crate::declared::runtime_declaration`], F.1), a rule only on a form that binds
///   a facility;
/// - the generated class-side `initializeDeclaredBindings` ([`crate::plan::declared_bindings_source`],
///   the boot's text) compiles in the class side's scope, its rules literals or blocks without a
///   non-local return (a `once` rule a block of no argument), an inherited class-side slot's
///   rule readable from the superclass's generated method ([`crate::declared`]);
/// - an escape schema belongs to an `Exception` subclass and follows the boot plan's rules
///   ([`crate::plan::escape_schema_problems`], §19.11.1, §19.11.4); an export projection
///   follows ADR-016 §3's ([`crate::projection::validate_projection_parts`]).
///
/// Then it allocates: the two class-table records; the metaclass and the class object with the
/// sixteen slots of `mt_core::layout::class_object` — METHOD_DICTIONARY empty, FORMAT from the
/// shape and the whole layout, NAME, INSTANCE_VARIABLE_NAMES the own names, CLASS_VARIABLES one
/// fresh **unsealed** binding (`IMAGE_SHARED_TAG`, `nil`, `Unlocked(0)`) per class variable,
/// CATEGORY, COMMENT, CLASS_INDEX, KIND, PACKAGE, DOMAIN `nil`, SUBCLASSES an empty Array (the
/// link is the publisher's), the metaclass's INSTANCE_VARIABLE_NAMES the class-side instance
/// variables and its declarations record one `{ name. form }` pair per declaration with a form
/// (F.1; runtime layout version 8) —; for a value class the `ValueDescriptor` through
/// `mt_values::Values::declare_value_class` (the chain's fields followed by the own ones, a fresh
/// nominal domain, §1.7.1–1.7.2), for an exception class with a schema the
/// `ExceptionEscapeSchema` instance exactly as the boot lowers a header's, and the declared
/// `ExportProjection`; the generated `initializeDeclaredBindings` installed in the metaclass's
/// dictionary (source kept, category `class initialization`) and the facilities it would bind —
/// one `ProcessLocal`, `DynamicBinding` or `WriteOnce` per binding, a subclass's inherited slots
/// included —
/// built into region 0 and stored into the bindings and slots (C.8 (a′)): the method itself is
/// never run at run time. Every other class-side binding holds `nil`. The class side is sealed
/// when `spec.seal` says so, left unsealed otherwise. The class is **unpublished** — no
/// `SUBCLASSES` link, no class-table entry, no global —
/// and the class objects are runtime-protected (`Tag::RUNTIME`, §28.2). Answers the class
/// object. A rejection by `mt-values` after the records exist leaves them unreferenced, as
/// `valueClassDeclare` always has (the class table keeps the records, nothing points at them).
pub fn define_class(
    heap: &mut Heap,
    roots: &mut dyn Roots,
    values: &Values,
    spec: &RuntimeClassSpec,
) -> Result<Oop, LiveError> {
    let invalid = |message: String| LiveError::Invalid(message);
    // The view stays open until the generated method is compiled: the compiler's scope asks the
    // image's globals table for each name it meets (`ImageGlobals`; slice WS-K81, the size audit's
    // F21, where the context copied every global's name). The allocation after it needs the heap
    // mutably.
    let view = ImageView::new(heap).map_err(|e| LiveError::Layout(e.to_string()))?;
    let context = {
        let class_index = |name: &str, what: &str| -> Result<ClassIndex, LiveError> {
            view.kernel_class(name)
                .and_then(|c| class_index_of(&view, c))
                .ok_or_else(|| LiveError::Layout(format!("the image has no class {what}")))
        };
        let superclass = spec.superclass;
        let super_index = class_index_of(&view, superclass)
            .ok_or_else(|| LiveError::Layout("the superclass is not a class object".into()))?;
        let super_meta = view
            .class_of(superclass)
            .ok_or_else(|| LiveError::Layout("the superclass has no metaclass".into()))?;
        let super_meta_index = class_index_of(&view, super_meta)
            .ok_or_else(|| LiveError::Layout("the metaclass has no class index".into()))?;
        let chain = view.superclass_chain(superclass);
        let chain_fields: Vec<String> = chain
            .iter()
            .flat_map(|&c| view.instance_variable_names(c))
            .collect();
        let chain_class_instance_variables: Vec<String> = view
            .superclass_chain(super_meta)
            .iter()
            .flat_map(|&m| view.instance_variable_names(m))
            .collect();
        let chain_constraints: Vec<(String, String)> = chain
            .iter()
            .rev()
            .find_map(|&c| field_constraints(&view, c))
            .unwrap_or_default()
            .into_iter()
            .zip(&chain_fields)
            .filter_map(|(constraint, field)| Some((field.clone(), constraint?)))
            .collect();
        let is_exception = chain
            .iter()
            .any(|&c| view.class_name(c).as_deref() == Some("Exception"));
        let integer_slot = |slot: usize| view.slot(superclass, slot).and_then(|v| view.integer(v));
        let super_kind = integer_slot(class_object::KIND).unwrap_or(class_object::KIND_IDENTITY);
        let super_has_domain = view
            .slot(superclass, class_object::DOMAIN)
            .is_some_and(|d| d != view.nil());
        let schema = match &spec.escape_schema {
            None => None,
            Some(_) => {
                let class = compiler_classes(&view, values)
                    .escape_schema
                    .ok_or_else(|| {
                        LiveError::Layout("the image has no class ExceptionEscapeSchema".into())
                    })?;
                let slots =
                    EscapeSchemaSlots::from_layout(&layout_of(&view, class)).map_err(|slot| {
                        LiveError::Layout(format!("ExceptionEscapeSchema lacks the slot {slot}"))
                    })?;
                Some((class, slots))
            }
        };
        let projection_class = match &spec.export_projection {
            None => None,
            Some(_) => Some(class_index("ExportProjection", "ExportProjection")?),
        };
        let super_class_side = class_context(&view, super_meta)?;
        let inherited_slots = crate::declared::chain_slot_facilities(&view, superclass);
        let inherited_rules = if inherited_slots.is_empty() {
            Ok(BTreeMap::new())
        } else {
            generated_rules(&view, superclass)
        };
        let policy = spec
            .package
            .as_deref()
            .and_then(|package| view.package_temporaries(package, &compiler_classes(&view, values)))
            .unwrap_or_default();
        DefinitionContext {
            super_class_side,
            inherited_slots,
            inherited_rules,
            policy,
            classes: code_classes(&view, values)?,
            known: (
                view.nil(),
                view.special(special_objects::TRUE),
                view.special(special_objects::FALSE),
            ),
            layouts: FacilityLayouts::read(&view, values),
            metaclass_class: class_index("Metaclass", "Metaclass")?,
            string_class: class_index("String", "String")?,
            super_index,
            super_meta,
            super_meta_index,
            super_kind,
            super_has_domain,
            chain_fields,
            chain_constraints,
            chain_class_instance_variables,
            is_exception,
            class_side_len: heap.len(superclass),
            metaclass_slots: heap.len(super_meta),
            schema,
            projection_class,
        }
    };

    // ---- Validation, before anything is created (C.3: "validates it completely"). ----
    let name = spec.name.as_str();
    if !is_name(name) {
        return Err(invalid(format!("{name:?} is not a class name")));
    }
    if context.super_has_domain {
        return Err(invalid(format!(
            "the superclass of {name} belongs to a privileged equality domain, which a class defined at run time cannot join"
        )));
    }
    let super_is_value = context.super_kind != class_object::KIND_IDENTITY;
    match spec.kind {
        ClassKind::Identity if super_is_value => {
            return Err(invalid(format!(
                "{name} is an identity class, but its superclass is a value class"
            )));
        }
        ClassKind::Value | ClassKind::Abstract if !super_is_value => {
            return Err(invalid(format!(
                "{name} is a value class, but its superclass is an identity class (a value class has a value superclass)"
            )));
        }
        _ => {}
    }
    let format = match (spec.kind, spec.shape) {
        (ClassKind::Value | ClassKind::Abstract, InstanceShape::Normal) => Format::Pointers,
        (ClassKind::Value | ClassKind::Abstract, shape) => {
            return Err(invalid(format!(
                "{name}: a value class defined at run time has the pointers shape, not {shape:?}"
            )));
        }
        (ClassKind::Identity, InstanceShape::Normal | InstanceShape::Variable) => Format::Pointers,
        (ClassKind::Identity, InstanceShape::Bytes) => Format::Bytes,
        (ClassKind::Identity, InstanceShape::Words) => Format::Words,
        // ADR-023 A.6, B.2 (slice WS-W2.1): admitted with the collector's weak policy.
        (ClassKind::Identity, InstanceShape::Weak) => Format::Weak,
        // ADR-023 A.6, D.1 (slice WS-W2.2): admitted with the heap's ephemeron format, named
        // instance variables only, the first the key.
        (ClassKind::Identity, InstanceShape::Ephemeron) => Format::Ephemeron,
        (ClassKind::Identity, shape) => {
            return Err(invalid(format!(
                "{name}: the shape {shape:?} cannot be defined at run time"
            )));
        }
    };
    // ADR-023 A.6: every slot of a weak object is weak, so a weak class names none, its own or an
    // inherited one (the primitive refuses both first; the host's check keeps the rule whole).
    if format == Format::Weak
        && (!spec.instance_variables.is_empty() || !context.chain_fields.is_empty())
    {
        return Err(invalid(format!(
            "{name}: {}",
            mt_syntax::tonel::WEAK_INSTANCE_VARIABLES_REFUSED
        )));
    }
    if !matches!(format, Format::Pointers | Format::Ephemeron)
        && (!spec.instance_variables.is_empty() || !context.chain_fields.is_empty())
    {
        return Err(invalid(format!(
            "{name}: an indexed byte or word class has no named instance variables"
        )));
    }
    if spec.kind == ClassKind::Abstract && !spec.instance_variables.is_empty() {
        return Err(invalid(format!(
            // ADR-021 C.3.
            "{name}: an abstract value class defined at run time declares no fields"
        )));
    }
    let what = if spec.kind == ClassKind::Identity {
        "instance variable"
    } else {
        "field"
    };
    for (i, variable) in spec.instance_variables.iter().enumerate() {
        if !is_name(variable) {
            return Err(invalid(format!(
                "{name}: {variable:?} is not a {what} name"
            )));
        }
        if spec.instance_variables[..i].contains(variable) {
            return Err(invalid(format!(
                "{name}: the {what} {variable} is declared twice"
            )));
        }
        if context.chain_fields.contains(variable) {
            return Err(invalid(format!(
                "{name}: the {what} {variable} shadows one of a superclass"
            )));
        }
    }
    let mut class_side_names: Vec<&str> = Vec::new();
    for (list, declarations) in [
        ("class variable", &spec.class_variables),
        (
            "class-side instance variable",
            &spec.class_instance_variables,
        ),
    ] {
        for declaration in declarations {
            let variable = &declaration.name;
            if !is_name(variable) {
                return Err(invalid(format!(
                    "{name}: {variable:?} is not a {list} name"
                )));
            }
            if class_side_names.contains(&variable.as_str()) {
                return Err(invalid(format!(
                    "{name}: the class-side variable {variable} is declared twice"
                )));
            }
            let own = declaration.form.has_facility();
            let variable_above = context
                .super_class_side
                .class_variables
                .iter()
                .find(|above| above.name == *variable)
                .map(|above| above.form.has_facility());
            let slot_above = context
                .chain_class_instance_variables
                .contains(variable)
                .then(|| context.super_class_side.slot_forms.contains_key(variable));
            let (same, other, what) = if list == "class variable" {
                let agree = |slot| class_object::class_side_names_agree(own, slot, false);
                (
                    variable_above.is_some(),
                    slot_above.is_some_and(|slot| !agree(slot)),
                    "class-side instance variable",
                )
            } else {
                let agree = |above| class_object::class_side_names_agree(above, own, true);
                (
                    slot_above.is_some(),
                    variable_above.is_some_and(|above| !agree(above)),
                    "class variable",
                )
            };
            if same {
                return Err(invalid(format!(
                    "{name}: the {list} {variable} shadows one of a superclass"
                )));
            }
            if other {
                return Err(invalid(format!(
                    "{name}: the {list} {variable} has the name of a {what} of a superclass, and the two \
                     do not go together where one is local, dynamic or once"
                )));
            }
            if declaration.rule.is_some() && !declaration.form.has_facility() {
                return Err(invalid(format!(
                    // ADR-021 F.1.
                    "{name}: the {list} {variable} has a rule but no local, dynamic or once form"
                )));
            }
            class_side_names.push(variable);
        }
    }
    let layout: Vec<String> = context
        .chain_fields
        .iter()
        .chain(&spec.instance_variables)
        .cloned()
        .collect();
    let key = spec.equality_key.as_deref().unwrap_or_default();
    if let Some(entry) = key.iter().find(|entry| !layout.contains(entry)) {
        return Err(invalid(crate::plan::unknown_key_field(name, entry)));
    }
    for (field, constraint) in &spec.constraints {
        // The headers' rule and text: an inherited field keeps the constraint it has.
        if !spec.instance_variables.contains(field) {
            return Err(invalid(format!(
                "{name}: #constraints entry #{field} is not a declared field"
            )));
        }
        if let Some(problem) = crate::plan::unsupported_constraint(name, field, constraint) {
            return Err(invalid(problem));
        }
    }
    if let Some(schema) = &spec.escape_schema {
        if !context.is_exception {
            return Err(invalid(format!(
                "{name}: an escape schema belongs to an Exception subclass"
            )));
        }
        let problems = crate::plan::escape_schema_problems(name, &layout, schema);
        if !problems.is_empty() {
            return Err(invalid(problems.join("; ")));
        }
    }
    if let Some(projection) = &spec.export_projection {
        let extra: Vec<&str> = projection.extra.iter().map(|(k, _)| k.as_str()).collect();
        let problems = crate::projection::validate_projection_parts(
            name,
            &layout,
            &projection.fields,
            &projection.limits,
            &extra,
        );
        if !problems.is_empty() {
            return Err(LiveError::Projection(problems.join("; ")));
        }
    }
    for (what, text) in [("category", &spec.category), ("package", &spec.package)] {
        if text.as_ref().is_some_and(|t| t.is_empty()) {
            return Err(invalid(format!("{name}: the {what} is empty")));
        }
    }
    // The generated class-side `initializeDeclaredBindings` and its facilities (ADR-021 F.1,
    // C.8 (a′)): planned, compiled and checked here, before anything exists — the class's own
    // class variables with a facility form, then the class-side instance variables with one
    // along the chain, root first, inherited ones with the rules the superclass's generated
    // method binds.
    if context.super_class_side.instance_variables.len() != context.class_side_len {
        return Err(LiveError::Layout(format!(
            "the class side of {name}'s superclass has {} slots for {} names",
            context.class_side_len,
            context.super_class_side.instance_variables.len()
        )));
    }
    let mut class_side = context.super_class_side.clone();
    class_side.class_name = name.to_string();
    for declaration in &spec.class_instance_variables {
        class_side.instance_variables.push(declaration.name.clone());
        if declaration.form.has_facility() {
            class_side
                .slot_forms
                .insert(declaration.name.clone(), declaration.form);
        }
    }
    for declaration in &spec.class_variables {
        class_side.class_variables.push(ClassVariable {
            name: declaration.name.clone(),
            declaring_class: name.to_string(),
            form: declaration.form,
        });
    }
    let slot_of = |variable: &str| {
        class_side
            .instance_variables
            .iter()
            .position(|n| n == variable)
            .ok_or_else(|| LiveError::Layout(format!("no class-side slot {variable}")))
    };
    let mut facilities = Vec::new();
    for declaration in spec
        .class_variables
        .iter()
        .filter(|d| d.form.has_facility())
    {
        facilities.push(FacilityBinding {
            name: declaration.name.clone(),
            form: declaration.form,
            rule: declaration.rule.clone(),
            target: FacilityTarget::ClassVariable(declaration.name.clone()),
            build: true,
        });
    }
    if !context.inherited_slots.is_empty() {
        let rules = context
            .inherited_rules
            .as_ref()
            .map_err(|e| invalid(format!("{name}: {e}")))?;
        for (variable, form) in &context.inherited_slots {
            let rule = rules.get(variable).map(|(_, rule)| rule.clone()).ok_or_else(|| {
                invalid(format!(
                    "{name}: the facility of the inherited class-side instance variable {variable} is not bound by its superclass's generated {}",
                    mt_compiler::DECLARED_BINDINGS_SELECTOR
                ))
            })?;
            facilities.push(FacilityBinding {
                name: variable.clone(),
                form: *form,
                rule,
                target: FacilityTarget::ClassSideSlot(slot_of(variable)?),
                build: true,
            });
        }
    }
    for declaration in spec
        .class_instance_variables
        .iter()
        .filter(|d| d.form.has_facility())
    {
        facilities.push(FacilityBinding {
            name: declaration.name.clone(),
            form: declaration.form,
            rule: declaration.rule.clone(),
            target: FacilityTarget::ClassSideSlot(slot_of(&declaration.name)?),
            build: true,
        });
    }
    let generated = generate(
        name,
        facilities,
        &class_side,
        &ImageGlobals::new(&view, None),
        context.policy,
    )?;

    // ---- Allocation. ----
    let mut live = LiveHeap::new(heap, roots, values).map_err(|e| LiveError::Lower(e.into()))?;
    let lower = |e: HeapBuildError| LiveError::Lower(e.into());
    // An ephemeron's named slots are its key and its value part (ADR-023 A.6, D.1; slice WS-W2.2).
    let named_slots = if matches!(format, Format::Pointers | Format::Ephemeron) {
        layout.len()
    } else {
        0
    };
    let class_slots = context.class_side_len + spec.class_instance_variables.len();
    let super_h = live.handle(spec.superclass);
    let super_meta_h = live.handle(context.super_meta);
    let nil_h = {
        let nil = live.heap().nil();
        live.handle(nil)
    };
    // Rooted before the first allocation (the collector moves objects): the generated method's
    // lowering needs `true` and `false`.
    let true_h = live.handle(context.known.1);
    let false_h = live.handle(context.known.2);
    let name_h = live.intern_symbol(name).map_err(lower)?;
    let meta_name_h = live
        .intern_symbol(&format!("{name} class"))
        .map_err(lower)?;
    // Records.
    let class_index = live
        .define_record(ClassRecord {
            name_symbol: Oop::NULL,
            class_object: Oop::NULL,
            format,
            branch: match spec.kind {
                ClassKind::Identity => Branch::Identity,
                ClassKind::Value | ClassKind::Abstract => Branch::Value,
            },
            instance_size: named_slots as u32,
            superclass: Some(context.super_index),
            descriptor: None,
        })
        .map_err(lower)?;
    let meta_index = live
        .define_record(ClassRecord {
            name_symbol: Oop::NULL,
            class_object: Oop::NULL,
            format: Format::Pointers,
            branch: Branch::Identity,
            instance_size: class_slots as u32,
            superclass: Some(context.super_meta_index),
            descriptor: None,
        })
        .map_err(lower)?;
    // Objects.
    let metaclass = live
        .allocate(
            context.metaclass_class,
            Format::Pointers,
            context.metaclass_slots,
            Tag::RUNTIME,
        )
        .map_err(lower)?;
    let class = live
        .allocate(meta_index, Format::Pointers, class_slots, Tag::RUNTIME)
        .map_err(lower)?;
    let symbols_array = |live: &mut LiveHeap<'_>, names: &[String]| -> Result<Handle, LiveError> {
        let array = live
            .allocate(
                live.array_class,
                Format::Pointers,
                names.len(),
                Tag::RUNTIME,
            )
            .map_err(lower)?;
        for (i, text) in names.iter().enumerate() {
            let symbol = live.intern_symbol(text).map_err(lower)?;
            live.set_slot(array, i, symbol).map_err(lower)?;
        }
        Ok(array)
    };
    let optional_symbol =
        |live: &mut LiveHeap<'_>, text: &Option<String>| -> Result<Handle, LiveError> {
            match text {
                Some(text) => live.intern_symbol(text).map_err(lower),
                None => Ok(nil_h),
            }
        };
    // The class object.
    let dictionary = live.empty_method_dictionary().map_err(lower)?;
    live.set_slot(class, class_object::SUPERCLASS, super_h)
        .map_err(lower)?;
    live.set_slot(class, class_object::METHOD_DICTIONARY, dictionary)
        .map_err(lower)?;
    let value = live
        .small_integer(class_object::encode(format, named_slots as u32))
        .map_err(lower)?;
    live.set_slot(class, class_object::FORMAT, value)
        .map_err(lower)?;
    live.set_slot(class, class_object::NAME, name_h)
        .map_err(lower)?;
    let names = symbols_array(&mut live, &spec.instance_variables)?;
    live.set_slot(class, class_object::INSTANCE_VARIABLE_NAMES, names)
        .map_err(lower)?;
    // One fresh binding per class variable: `[KEY, nil, Unlocked(0)]` in the image-shared region,
    // unsealed until `classSeal` (or sealed below for `valueClassDeclare`).
    let bindings = live
        .allocate(
            live.array_class,
            Format::Pointers,
            spec.class_variables.len(),
            Tag::RUNTIME,
        )
        .map_err(lower)?;
    for (i, declaration) in spec.class_variables.iter().enumerate() {
        let variable = &declaration.name;
        let binding = live
            .allocate(
                live.array_class,
                Format::Pointers,
                global_binding::SLOT_COUNT,
                Tag(IMAGE_SHARED_TAG),
            )
            .map_err(lower)?;
        let key = live.intern_symbol(variable).map_err(lower)?;
        live.set_slot(binding, global_binding::KEY, key)
            .map_err(lower)?;
        live.set_slot(binding, global_binding::VALUE, nil_h)
            .map_err(lower)?;
        let orec = live
            .small_integer(global_binding::OREC_UNLOCKED_ZERO)
            .map_err(lower)?;
        live.set_slot(binding, global_binding::OREC, orec)
            .map_err(lower)?;
        live.set_slot(bindings, i, binding).map_err(lower)?;
    }
    live.set_slot(class, class_object::CLASS_VARIABLES, bindings)
        .map_err(lower)?;
    let category = optional_symbol(&mut live, &spec.category)?;
    live.set_slot(class, class_object::CATEGORY, category)
        .map_err(lower)?;
    let comment = match &spec.comment {
        Some(text) => live
            .value_bytes(context.string_class, text.as_bytes())
            .map_err(lower)?,
        None => nil_h,
    };
    live.set_slot(class, class_object::COMMENT, comment)
        .map_err(lower)?;
    live.set_slot(class, class_object::THIS_CLASS, nil_h)
        .map_err(lower)?;
    let value = live
        .small_integer(i64::from(class_index.get()))
        .map_err(lower)?;
    live.set_slot(class, class_object::CLASS_INDEX, value)
        .map_err(lower)?;
    let kind = match spec.kind {
        ClassKind::Identity => class_object::KIND_IDENTITY,
        ClassKind::Value => class_object::KIND_VALUE,
        ClassKind::Abstract => class_object::KIND_ABSTRACT,
    };
    let value = live.small_integer(kind).map_err(lower)?;
    live.set_slot(class, class_object::KIND, value)
        .map_err(lower)?;
    let empty = live
        .allocate(live.array_class, Format::Pointers, 0, Tag::RUNTIME)
        .map_err(lower)?;
    live.set_slot(class, class_object::SUBCLASSES, empty)
        .map_err(lower)?;
    let package = optional_symbol(&mut live, &spec.package)?;
    live.set_slot(class, class_object::PACKAGE, package)
        .map_err(lower)?;
    live.set_slot(class, class_object::DOMAIN, nil_h)
        .map_err(lower)?;
    live.set_slot(class, class_object::EXPORT_PROJECTION, nil_h)
        .map_err(lower)?;
    // The metaclass object.
    let meta_dictionary = live.empty_method_dictionary().map_err(lower)?;
    live.set_slot(metaclass, class_object::SUPERCLASS, super_meta_h)
        .map_err(lower)?;
    live.set_slot(metaclass, class_object::METHOD_DICTIONARY, meta_dictionary)
        .map_err(lower)?;
    let value = live
        .small_integer(class_object::encode(Format::Pointers, class_slots as u32))
        .map_err(lower)?;
    live.set_slot(metaclass, class_object::FORMAT, value)
        .map_err(lower)?;
    live.set_slot(metaclass, class_object::NAME, nil_h)
        .map_err(lower)?;
    let class_instance_variables: Vec<String> = spec
        .class_instance_variables
        .iter()
        .map(|declaration| declaration.name.clone())
        .collect();
    let names = symbols_array(&mut live, &class_instance_variables)?;
    live.set_slot(metaclass, class_object::INSTANCE_VARIABLE_NAMES, names)
        .map_err(lower)?;
    // The declarations record (ADR-014; ADR-021 F.1, runtime layout version 8): one read-only
    // `{ name. form }` pair per declaration with a form; the record itself runtime-protected
    // until the class side is sealed.
    let declared: Vec<(&String, &str)> = spec
        .class_variables
        .iter()
        .chain(&spec.class_instance_variables)
        .filter(|declaration| declaration.form != ClassSideForm::Constant)
        .map(|declaration| (&declaration.name, declaration.form.symbol()))
        .collect();
    let declarations = live
        .allocate(
            live.array_class,
            Format::Pointers,
            declared.len(),
            Tag::RUNTIME,
        )
        .map_err(lower)?;
    for (i, (variable, form)) in declared.iter().enumerate() {
        let pair = live
            .allocate(live.array_class, Format::Pointers, 2, Tag::RUNTIME)
            .map_err(lower)?;
        let variable = live.intern_symbol(variable).map_err(lower)?;
        let form = live.intern_symbol(form).map_err(lower)?;
        live.set_slot(pair, 0, variable).map_err(lower)?;
        live.set_slot(pair, 1, form).map_err(lower)?;
        live.freeze(pair).map_err(lower)?;
        live.set_slot(declarations, i, pair).map_err(lower)?;
    }
    live.set_slot(
        metaclass,
        class_object::CLASS_SIDE_DECLARATIONS,
        declarations,
    )
    .map_err(lower)?;
    live.set_slot(metaclass, class_object::CATEGORY, nil_h)
        .map_err(lower)?;
    live.set_slot(metaclass, class_object::COMMENT, nil_h)
        .map_err(lower)?;
    live.set_slot(metaclass, class_object::THIS_CLASS, class)
        .map_err(lower)?;
    let value = live
        .small_integer(i64::from(meta_index.get()))
        .map_err(lower)?;
    live.set_slot(metaclass, class_object::CLASS_INDEX, value)
        .map_err(lower)?;
    let value = live
        .small_integer(class_object::KIND_IDENTITY)
        .map_err(lower)?;
    live.set_slot(metaclass, class_object::KIND, value)
        .map_err(lower)?;
    live.set_slot(metaclass, class_object::DESCRIPTOR, nil_h)
        .map_err(lower)?;
    let empty = live
        .allocate(live.array_class, Format::Pointers, 0, Tag::RUNTIME)
        .map_err(lower)?;
    live.set_slot(metaclass, class_object::SUBCLASSES, empty)
        .map_err(lower)?;
    live.set_slot(metaclass, class_object::PACKAGE, package)
        .map_err(lower)?;
    live.set_slot(metaclass, class_object::DOMAIN, nil_h)
        .map_err(lower)?;
    live.set_slot(metaclass, class_object::EXPORT_PROJECTION, nil_h)
        .map_err(lower)?;
    live.set_record_objects(class_index, name_h, class)
        .map_err(lower)?;
    live.set_record_objects(meta_index, meta_name_h, metaclass)
        .map_err(lower)?;
    // The descriptor: a value class's `ValueDescriptor` (mt-values validates the whole
    // declaration first; on rejection the two records and objects stay unreferenced), an
    // exception class's escape schema, or `nil`.
    let descriptor = match spec.kind {
        ClassKind::Value => {
            let mut all_fields = Vec::with_capacity(layout.len());
            for field in &layout {
                all_fields.push(live.intern_symbol(field).map_err(lower)?);
            }
            let key = match &spec.equality_key {
                Some(key) => {
                    let mut handles = Vec::with_capacity(key.len());
                    for field in key {
                        handles.push(live.intern_symbol(field).map_err(lower)?);
                    }
                    Some(handles)
                }
                None => None,
            };
            let mut constraints = Vec::new();
            for (field, constraint) in context.chain_constraints.iter().chain(&spec.constraints) {
                let field = live.intern_symbol(field).map_err(lower)?;
                let constraint = live.intern_symbol(constraint).map_err(lower)?;
                constraints.push((field, constraint));
            }
            live.declare(class_index, &all_fields, key.as_deref(), &constraints)?
        }
        // An abstract value class records the constraints of its fields, which are all inherited
        // ones here, as the lowering does (`Lowering::field_constraints`).
        ClassKind::Abstract if !context.chain_constraints.is_empty() => {
            let array = live
                .allocate(
                    live.array_class,
                    Format::Pointers,
                    layout.len(),
                    Tag::RUNTIME,
                )
                .map_err(lower)?;
            for (i, field) in layout.iter().enumerate() {
                let constraint = context.chain_constraints.iter().find(|(f, _)| f == field);
                let value = match constraint {
                    Some((_, constraint)) => live.intern_symbol(constraint).map_err(lower)?,
                    None => nil_h,
                };
                live.set_slot(array, i, value).map_err(lower)?;
            }
            live.freeze(array).map_err(lower)?;
            array
        }
        ClassKind::Identity | ClassKind::Abstract => match (&spec.escape_schema, context.schema) {
            (Some(schema), Some((schema_class, slots))) => {
                lower_escape_schema(&mut live, schema_class, slots, class, schema, &context)?
            }
            _ => nil_h,
        },
    };
    live.set_slot(class, class_object::DESCRIPTOR, descriptor)
        .map_err(lower)?;
    // ADR-016 §3: the projection, established with the class as the boot lowers a header's.
    if let (Some(projection), Some(projection_class)) =
        (&spec.export_projection, context.projection_class)
    {
        let object = lower_export_projection(&mut live, projection_class, class, projection)?;
        live.set_slot(class, class_object::EXPORT_PROJECTION, object)
            .map_err(lower)?;
    }
    // The generated `initializeDeclaredBindings` in the metaclass's fresh dictionary, and the
    // facilities it would have bound built into region 0 and stored into the class variables'
    // bindings and the class side's slots (ADR-021 F.1, C.8 (a′); `crate::declared`).
    if let Some(generated) = &generated {
        let known = WellKnownObjects {
            nil: nil_h,
            true_object: true_h,
            false_object: false_h,
        };
        let mut scope = LiveBindings {
            scope: Some(metaclass),
        };
        let (method, built) = crate::declared::lower(
            &mut live,
            &mut scope,
            generated,
            class,
            metaclass,
            context.classes,
            known,
            &context.layouts,
        )?;
        let selector = live
            .intern_symbol(mt_compiler::DECLARED_BINDINGS_SELECTOR)
            .map_err(lower)?;
        live.add_method(meta_dictionary, selector, method)
            .map_err(lower)?;
        for (binding, facility) in generated.bindings().iter().zip(built) {
            let Some(facility) = facility else {
                continue;
            };
            match &binding.target {
                FacilityTarget::ClassVariable(variable) => {
                    let i = spec
                        .class_variables
                        .iter()
                        .position(|d| d.name == *variable)
                        .ok_or_else(|| {
                            LiveError::Layout(format!("no class variable {variable}"))
                        })?;
                    let holder = live.slot(bindings, i).map_err(lower)?;
                    live.set_slot(holder, global_binding::VALUE, facility)
                        .map_err(lower)?;
                }
                FacilityTarget::ClassSideSlot(slot) => {
                    live.set_slot(class, *slot, facility).map_err(lower)?;
                }
            }
        }
    }
    // ADR-014 §1: `valueClassDeclare`'s class is sealed when its definition completes — the
    // bindings not declared `var`, then the record; `classDefine`'s stays unsealed for the
    // class-side `initialize` and `classSeal` (ADR-021 C.3).
    if spec.seal {
        for (i, declaration) in spec.class_variables.iter().enumerate() {
            if declaration.form != ClassSideForm::Var {
                let binding = live.slot(bindings, i).map_err(lower)?;
                live.freeze(binding).map_err(lower)?;
            }
        }
        live.freeze(declarations).map_err(lower)?;
    }
    live.oop(class).map_err(lower)
}

/// The `ExceptionEscapeSchema` instance of a class defined at run time (§19.11; ADR-011 F.2):
/// exactly what the boot's `Lowerer::escape_schema` builds for a header's `#escapeSchema` —
/// the exception class, the tag, the schema version, the delivery, the fields and the omissions
/// as read-only pairs, the causal limit, the resumption kind and the summary's alternatives —,
/// frozen.
fn lower_escape_schema(
    live: &mut LiveHeap<'_>,
    schema_class: ClassIndex,
    slots: EscapeSchemaSlots,
    class: Handle,
    schema: &EscapeSchema,
    context: &DefinitionContext,
) -> Result<Handle, LiveError> {
    let lower = |e: HeapBuildError| LiveError::Lower(e.into());
    let nil = {
        let nil = live.heap().nil();
        live.handle(nil)
    };
    let object = live
        .allocate(schema_class, Format::Pointers, slots.len, Tag::RUNTIME)
        .map_err(lower)?;
    live.set_slot(object, slots.exception_class, class)
        .map_err(lower)?;
    let value = live.intern_symbol(&schema.tag).map_err(lower)?;
    live.set_slot(object, slots.tag_name, value)
        .map_err(lower)?;
    let value = live
        .small_integer(crate::lower::ESCAPE_SCHEMA_VERSION)
        .map_err(lower)?;
    live.set_slot(object, slots.version, value).map_err(lower)?;
    let value = match &schema.delivery {
        Some(delivery) => live.intern_symbol(delivery).map_err(lower)?,
        None => nil,
    };
    live.set_slot(object, slots.delivery, value)
        .map_err(lower)?;
    let frozen_pair =
        |live: &mut LiveHeap<'_>, a: Handle, b: Handle| -> Result<Handle, LiveError> {
            let pair = live
                .allocate(live.array_class, Format::Pointers, 2, Tag::RUNTIME)
                .map_err(lower)?;
            live.set_slot(pair, 0, a).map_err(lower)?;
            live.set_slot(pair, 1, b).map_err(lower)?;
            live.freeze(pair).map_err(lower)?;
            Ok(pair)
        };
    let symbol_pairs =
        |live: &mut LiveHeap<'_>, pairs: &[(String, String)]| -> Result<Handle, LiveError> {
            let lowered = live
                .allocate(
                    live.array_class,
                    Format::Pointers,
                    pairs.len(),
                    Tag::RUNTIME,
                )
                .map_err(lower)?;
            for (i, (name, value)) in pairs.iter().enumerate() {
                let name = live.intern_symbol(name).map_err(lower)?;
                let value = live.intern_symbol(value).map_err(lower)?;
                let pair = frozen_pair(live, name, value)?;
                live.set_slot(lowered, i, pair).map_err(lower)?;
            }
            live.freeze(lowered).map_err(lower)?;
            Ok(lowered)
        };
    let fields = symbol_pairs(live, &schema.fields)?;
    live.set_slot(object, slots.fields, fields).map_err(lower)?;
    let omissions = live
        .allocate(
            live.array_class,
            Format::Pointers,
            schema.omitting.len(),
            Tag::RUNTIME,
        )
        .map_err(lower)?;
    for (i, (field, default)) in schema.omitting.iter().enumerate() {
        let field = live.intern_symbol(field).map_err(lower)?;
        let default = match default {
            StonValue::Nil => nil,
            StonValue::True | StonValue::False => {
                let root = live.heap().image_root();
                let index = if matches!(default, StonValue::True) {
                    special_objects::TRUE
                } else {
                    special_objects::FALSE
                };
                let boolean = live.heap().slot(root, index);
                live.handle(boolean)
            }
            StonValue::Integer(value) => live.small_integer(*value).map_err(lower)?,
            StonValue::String(text) => live
                .value_bytes(context.string_class, text.as_bytes())
                .map_err(lower)?,
            StonValue::Symbol(text) => live.intern_symbol(text).map_err(lower)?,
            StonValue::Array(_) | StonValue::Dictionary(_) => {
                return Err(LiveError::Invalid(format!(
                    "the reconstruction default of the omitted field {field:?} is not a literal"
                )));
            }
        };
        let pair = frozen_pair(live, field, default)?;
        live.set_slot(omissions, i, pair).map_err(lower)?;
    }
    live.freeze(omissions).map_err(lower)?;
    live.set_slot(object, slots.omissions, omissions)
        .map_err(lower)?;
    let value = match schema.causal_limit {
        Some(limit) => live.small_integer(i64::from(limit)).map_err(lower)?,
        None => nil,
    };
    live.set_slot(object, slots.causal_limit, value)
        .map_err(lower)?;
    let value = match &schema.resumption {
        Some(kind) => live.intern_symbol(kind).map_err(lower)?,
        None => nil,
    };
    live.set_slot(object, slots.resumption, value)
        .map_err(lower)?;
    let summary = symbol_pairs(live, &schema.summary)?;
    live.set_slot(object, slots.summary, summary)
        .map_err(lower)?;
    live.freeze(object).map_err(lower)?;
    Ok(object)
}

/// The `ExportProjection` of a class defined at run time (ADR-016 §3), validated by the caller:
/// a fresh read-only descriptor exactly as the boot lowers a header's `#exportProjection`.
fn lower_export_projection(
    live: &mut LiveHeap<'_>,
    projection_class: ClassIndex,
    class: Handle,
    projection: &ExportProjectionDecl,
) -> Result<Handle, LiveError> {
    use mt_core::layout::export_projection as ep;
    let lower = |e: HeapBuildError| LiveError::Lower(e.into());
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
            projection.fields.len(),
            Tag::RUNTIME,
        )
        .map_err(lower)?;
    for (i, (field, kind)) in projection.fields.iter().enumerate() {
        let field = live.intern_symbol(field).map_err(lower)?;
        let kind = live.intern_symbol(kind).map_err(lower)?;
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
    // The limit slots by name, the values as declared (validated by the caller).
    for (limit, value) in &projection.limits {
        let slot = match limit.as_str() {
            "depth" => ep::DEPTH_LIMIT,
            "nodes" => ep::NODE_LIMIT,
            "bytes" => ep::BYTE_LIMIT,
            "sequenceLength" => ep::SEQUENCE_LIMIT,
            _ => continue,
        };
        let value = live.small_integer(*value).map_err(lower)?;
        live.set_slot(object, slot, value).map_err(lower)?;
    }
    live.freeze(object).map_err(lower)?;
    Ok(object)
}
