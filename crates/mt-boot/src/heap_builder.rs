//! [`HeapImageBuilder`]: the [`ImageBuilder`] over `mt_heap::Heap`, and [`build_image`], the
//! one-call entry point `manytalk build` uses.
//!
//! The builder owns the heap, a [`ValueCompleter`] and its root set: a stack of oops behind
//! [`Handle`]s plus the symbol map. Every allocation goes through `Heap::alloc` with that
//! root set, so a collection inside any allocation relocates every oop a handle refers to;
//! the driver never sees an `Oop`. All allocations are made by worker 0 in the
//! `Application` allocation class; identity hashes come from the worker's stream, which
//! `BootOptions::hash_salt` and `BootOptions::id_key` seed, so the same plan and options
//! produce a byte-identical image.
//!
//! [`HeapImageBuilder::image_bytes`] drops the root set, allocates the completer's state
//! bytes (`mt_values::ValuesState::to_bytes`, 16 bytes) as a completed `ByteArray` value —
//! the image's only persisted root — and calls `Heap::save`, which collects first so the
//! image holds exactly the objects reachable from `nil`, the special-objects array, the class
//! table and that root.

use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use mt_bytecode::entries_used;
use mt_bytecode::layout::method;
use mt_core::layout::{class_object, special_objects};
use mt_core::{AllocationClass, Branch, ClassIndex, Format, Oop, Tag, WorkerId};
use mt_heap::method_dictionary::{Inserted, MethodDictionary};
use mt_heap::{
    AllocError, AllocRequest, ClassRecord, ClassTableError, Heap, HeapConfig, ImageError,
    ImageMeta, ImmediateClasses, RootSet, Roots, Visit,
};

use crate::image::{ClassSpec, CoreClasses, ImageBuilder, WellKnownObjects, image_meta};
use crate::lower::{LowerError, LowerStats, lower_plan};
use crate::plan::{BootOptions, BootPlan};
use crate::values::{CompleterError, ValueClassDecl, ValueCompleter};

/// The worker every boot allocation is made by.
const WORKER: WorkerId = WorkerId(0);

/// An index into the builder's handle stack.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Handle(u32);

impl Handle {
    /// The stack index.
    pub fn index(self) -> usize {
        self.0 as usize
    }

    pub(crate) fn from_index(index: usize) -> Handle {
        Handle(u32::try_from(index).expect("fewer than 2^32 handles"))
    }
}

/// Why the heap side of a build failed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HeapBuildError {
    /// An allocation failed.
    Alloc(AllocError),
    /// The class table refused a record.
    ClassTable(ClassTableError),
    /// The completer refused a value or a declaration.
    Completer(CompleterError),
    /// `Heap::save` failed.
    Image(ImageError),
    /// Writing the image file failed.
    Io {
        /// The file.
        path: PathBuf,
        /// The operating system's message.
        message: String,
    },
    /// A SmallInteger was requested for a value outside ±2⁶².
    SmallIntegerRange(i64),
    /// A symbol or value was requested before `install_well_known_objects` named the core
    /// classes.
    CoreClassesUnknown,
    /// A handle released by `release_to` (or never issued) was used.
    StaleHandle(Handle),
    /// A slot operation on an immediate.
    NotAnObject(Handle),
    /// A builder operation that only the boot performs (`crate::live` refuses it).
    NotAtRunTime(&'static str),
    /// A loaded image does not follow the boot layouts; the text names the expectation.
    Layout(&'static str),
    /// The save of a heap in which this method, `class >> selector`, goes to a variable by name: it
    /// means something only in the session that changed the class's layout (§28.3).
    SessionCode(String),
}

impl fmt::Display for HeapBuildError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            HeapBuildError::Alloc(e) => write!(f, "{e}"),
            HeapBuildError::ClassTable(e) => write!(f, "{e}"),
            HeapBuildError::Completer(e) => write!(f, "{e}"),
            HeapBuildError::Image(e) => write!(f, "{e}"),
            HeapBuildError::Io { path, message } => {
                write!(f, "cannot write {}: {message}", path.display())
            }
            HeapBuildError::SmallIntegerRange(v) => write!(f, "{v} is not a SmallInteger"),
            HeapBuildError::CoreClassesUnknown => {
                f.write_str("the core classes are not installed yet")
            }
            HeapBuildError::StaleHandle(h) => write!(f, "handle {} was released", h.0),
            HeapBuildError::NotAnObject(h) => write!(f, "handle {} is not a heap object", h.0),
            HeapBuildError::NotAtRunTime(what) => {
                write!(
                    f,
                    "{what} is a boot operation, not available on a loaded image"
                )
            }
            HeapBuildError::Layout(what) => write!(f, "unexpected image layout: {what}"),
            HeapBuildError::SessionCode(method) => write!(
                f,
                "{method} is from before a variable of its class was removed; no image is saved with \
                 it: save the method again first"
            ),
        }
    }
}

impl std::error::Error for HeapBuildError {}

impl From<AllocError> for HeapBuildError {
    fn from(e: AllocError) -> Self {
        HeapBuildError::Alloc(e)
    }
}

impl From<ClassTableError> for HeapBuildError {
    fn from(e: ClassTableError) -> Self {
        HeapBuildError::ClassTable(e)
    }
}

impl From<CompleterError> for HeapBuildError {
    fn from(e: CompleterError) -> Self {
        HeapBuildError::Completer(e)
    }
}

impl From<ImageError> for HeapBuildError {
    fn from(e: ImageError) -> Self {
        HeapBuildError::Image(e)
    }
}

/// The builder's roots: the handle stack and the interned symbols.
#[derive(Default)]
struct BuilderRoots {
    handles: Vec<Oop>,
    symbols: BTreeMap<String, Oop>,
}

impl Roots for BuilderRoots {
    fn trace(&mut self, _visit: Visit, visitor: &mut dyn FnMut(&mut Oop)) {
        self.handles.iter_mut().for_each(&mut *visitor);
        self.symbols.values_mut().for_each(visitor);
    }
}

/// The image builder over a real heap.
pub struct HeapImageBuilder {
    heap: Heap,
    roots: BuilderRoots,
    completer: Box<dyn ValueCompleter>,
    core: Option<CoreClasses>,
}

impl HeapImageBuilder {
    /// A builder over a fresh single-worker heap seeded with `hash_salt` and `id_key`.
    pub fn new(completer: Box<dyn ValueCompleter>, hash_salt: u64, id_key: u64) -> Self {
        Self::with_config(
            completer,
            HeapConfig {
                hash_salt,
                id_key,
                workers: 1,
                ..HeapConfig::default()
            },
        )
    }

    /// A builder over a heap with an explicit configuration (tests use `gc_stress`).
    pub fn with_config(completer: Box<dyn ValueCompleter>, config: HeapConfig) -> Self {
        Self {
            heap: Heap::new(config),
            roots: BuilderRoots::default(),
            completer,
            core: None,
        }
    }

    /// The heap being built.
    pub fn heap(&self) -> &Heap {
        &self.heap
    }

    /// The completer.
    pub fn completer(&self) -> &dyn ValueCompleter {
        self.completer.as_ref()
    }

    /// The heap and the completer, giving up the builder (tests inspect an unsaved heap).
    pub fn into_parts(self) -> (Heap, Box<dyn ValueCompleter>) {
        (self.heap, self.completer)
    }

    /// The oop behind a handle, re-read at use time.
    pub fn oop(&self, handle: Handle) -> Result<Oop, HeapBuildError> {
        self.roots
            .handles
            .get(handle.index())
            .copied()
            .ok_or(HeapBuildError::StaleHandle(handle))
    }

    /// Drops the root set, persists the completer's state and answers the image bytes
    /// (`Heap::save`). The builder's handles are invalid afterwards.
    pub fn image_bytes(&mut self, meta: &ImageMeta) -> Result<Vec<u8>, HeapBuildError> {
        let core = self.core.ok_or(HeapBuildError::CoreClassesUnknown)?;
        let state = self.completer.state_bytes();
        self.roots.handles.clear();
        self.roots.symbols.clear();
        let completer = &mut *self.completer;
        save_heap(
            &mut self.heap,
            core.byte_array,
            &state,
            &mut |heap, oop| completer.complete_bytes_value(heap, oop),
            meta,
            &[],
        )
    }

    fn push(&mut self, oop: Oop) -> Handle {
        self.roots.handles.push(oop);
        Handle::from_index(self.roots.handles.len() - 1)
    }

    fn alloc(&mut self, request: AllocRequest) -> Result<Oop, HeapBuildError> {
        Ok(self.heap.alloc(WORKER, &mut self.roots, request)?)
    }

    fn object(&self, handle: Handle) -> Result<Oop, HeapBuildError> {
        let oop = self.oop(handle)?;
        if oop.is_reference() {
            Ok(oop)
        } else {
            Err(HeapBuildError::NotAnObject(handle))
        }
    }

    fn core(&self) -> Result<CoreClasses, HeapBuildError> {
        self.core.ok_or(HeapBuildError::CoreClassesUnknown)
    }
}

impl ImageBuilder for HeapImageBuilder {
    type Handle = Handle;
    type Error = HeapBuildError;

    fn define_class(&mut self, spec: ClassSpec) -> Result<ClassIndex, HeapBuildError> {
        Ok(self.heap.classes_mut().define(ClassRecord {
            name_symbol: Oop::NULL,
            class_object: Oop::NULL,
            format: spec.format,
            branch: spec.branch,
            instance_size: spec.instance_size,
            superclass: spec.superclass,
            descriptor: None,
        })?)
    }

    fn set_immediate_classes(
        &mut self,
        small_integer: Option<ClassIndex>,
        character: Option<ClassIndex>,
        float: Option<ClassIndex>,
    ) -> Result<(), HeapBuildError> {
        self.heap.classes_mut().set_immediates(ImmediateClasses {
            small_integer,
            character,
            small_float: float,
        });
        Ok(())
    }

    fn install_well_known_objects(
        &mut self,
        classes: &CoreClasses,
    ) -> Result<WellKnownObjects<Handle>, HeapBuildError> {
        self.completer.install(&self.heap, classes)?;
        self.core = Some(*classes);
        let mut handles = [Handle(0); 3];
        for (slot, class) in handles.iter_mut().zip([
            classes.undefined_object,
            classes.true_class,
            classes.false_class,
        ]) {
            let oop = self.alloc(AllocRequest::pointers(class, 0).in_branch(Branch::Value))?;
            *slot = self.push(oop);
            if class == classes.undefined_object {
                self.heap.set_nil(oop);
            }
        }
        Ok(WellKnownObjects {
            nil: handles[0],
            true_object: handles[1],
            false_object: handles[2],
        })
    }

    fn complete_class_record(
        &mut self,
        index: ClassIndex,
        name: Handle,
        class_object: Handle,
    ) -> Result<(), HeapBuildError> {
        let name_symbol = self.object(name)?;
        let class_object = self.object(class_object)?;
        let mut record = self
            .heap
            .classes()
            .get(index)
            .ok_or(ClassTableError::NoSuchClass(index))?;
        record.name_symbol = name_symbol;
        record.class_object = class_object;
        self.heap.classes_mut().set(index, record)?;
        Ok(())
    }

    fn small_integer(&mut self, value: i64) -> Result<Handle, HeapBuildError> {
        let oop = Oop::small_integer(value).ok_or(HeapBuildError::SmallIntegerRange(value))?;
        Ok(self.push(oop))
    }

    fn character(&mut self, value: char) -> Result<Handle, HeapBuildError> {
        let oop = Oop::character(u32::from(value)).expect("every char is a scalar value");
        Ok(self.push(oop))
    }

    fn float(&mut self, class: ClassIndex, value: f64) -> Result<Handle, HeapBuildError> {
        match Oop::small_float(value) {
            Some(oop) => Ok(self.push(oop)),
            None => self.value_words(class, &[mt_values::canonical_float_bits(value)]),
        }
    }

    fn intern_symbol(&mut self, name: &str) -> Result<Handle, HeapBuildError> {
        if let Some(oop) = self.roots.symbols.get(name) {
            return Ok(self.push(*oop));
        }
        let class = self.core()?.symbol;
        let oop = self.alloc(AllocRequest::bytes(class, name.len()).in_branch(Branch::Value))?;
        self.heap.set_bytes(oop, name.as_bytes());
        self.completer.complete_bytes_value(&mut self.heap, oop)?;
        self.roots.symbols.insert(name.to_string(), oop);
        Ok(self.push(oop))
    }

    fn interned_symbols(&mut self) -> Result<Vec<Handle>, HeapBuildError> {
        let oops: Vec<Oop> = self.roots.symbols.values().copied().collect();
        Ok(oops.into_iter().map(|o| self.push(o)).collect())
    }

    fn symbol_hashes(&self, symbols: &[Handle]) -> Result<Vec<u32>, HeapBuildError> {
        symbols
            .iter()
            .map(|symbol| Ok(self.heap.ident_hash(self.oop(*symbol)?)))
            .collect()
    }

    fn value_bytes(&mut self, class: ClassIndex, bytes: &[u8]) -> Result<Handle, HeapBuildError> {
        let oop = self.alloc(AllocRequest::bytes(class, bytes.len()).in_branch(Branch::Value))?;
        self.heap.set_bytes(oop, bytes);
        self.completer.complete_bytes_value(&mut self.heap, oop)?;
        Ok(self.push(oop))
    }

    fn value_words(&mut self, class: ClassIndex, words: &[u64]) -> Result<Handle, HeapBuildError> {
        let oop = self.alloc(AllocRequest::words(class, words.len()).in_branch(Branch::Value))?;
        for (i, word) in words.iter().enumerate() {
            self.heap.set_word(oop, i, *word);
        }
        self.completer.complete_words_value(&mut self.heap, oop)?;
        Ok(self.push(oop))
    }

    fn declare_value_class(
        &mut self,
        decl: &ValueClassDecl<'_, Handle>,
    ) -> Result<Handle, HeapBuildError> {
        let resolve = |builder: &Self, handles: &[Handle]| -> Result<Vec<Oop>, HeapBuildError> {
            handles.iter().map(|h| builder.object(*h)).collect()
        };
        let field_symbols = resolve(self, decl.field_symbols)?;
        let key_symbols = resolve(self, decl.key_symbols)?;
        let constraint_symbols = decl
            .constraint_symbols
            .iter()
            .map(|(field, constraint)| Ok((self.object(*field)?, self.object(*constraint)?)))
            .collect::<Result<Vec<(Oop, Oop)>, HeapBuildError>>()?;
        let resolved = ValueClassDecl {
            class_index: decl.class_index,
            name: decl.name,
            kind: decl.kind,
            fields: decl.fields,
            own_fields: decl.own_fields,
            equality_key: decl.equality_key,
            constraints: decl.constraints,
            domain: decl.domain,
            format: decl.format,
            immediate: decl.immediate,
            superclass: decl.superclass,
            descriptor_class: decl.descriptor_class,
            field_symbols: &field_symbols,
            key_symbols: &key_symbols,
            constraint_symbols: &constraint_symbols,
        };
        let descriptor =
            self.completer
                .declare_value_class(&mut self.heap, &mut self.roots, &resolved)?;
        let mut record = self
            .heap
            .classes()
            .get(decl.class_index)
            .ok_or(ClassTableError::NoSuchClass(decl.class_index))?;
        if record.descriptor.is_none() {
            record.descriptor = Some(descriptor);
            self.heap.classes_mut().set(decl.class_index, record)?;
        }
        Ok(self.push(descriptor))
    }

    fn complete_pointer_value(&mut self, object: Handle) -> Result<(), HeapBuildError> {
        let oop = self.object(object)?;
        self.completer.complete_pointer_value(&mut self.heap, oop)?;
        Ok(())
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
        Ok(self.push(oop))
    }

    fn allocate_value(&mut self, class: ClassIndex, len: usize) -> Result<Handle, HeapBuildError> {
        let oop = self.alloc(
            AllocRequest::pointers(class, len)
                .in_branch(Branch::Value)
                .in_class(AllocationClass::Application),
        )?;
        Ok(self.push(oop))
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
        Ok(self.push(value))
    }

    fn add_method(
        &mut self,
        dictionary: Handle,
        selector: Handle,
        method: Handle,
    ) -> Result<(), HeapBuildError> {
        let dictionary = self.object(dictionary)?;
        let (selector, method) = (self.object(selector)?, self.object(method)?);
        add_method_to(&self.heap, dictionary, selector, method)
    }

    fn mark(&self) -> usize {
        self.roots.handles.len()
    }

    fn release_to(&mut self, mark: usize) {
        self.roots.handles.truncate(mark);
    }

    fn set_image_root(&mut self, special_objects: Handle) -> Result<(), HeapBuildError> {
        let root = self.object(special_objects)?;
        self.heap.set_image_root(root);
        Ok(())
    }

    fn write_image(&mut self, meta: &ImageMeta, path: &Path) -> Result<usize, HeapBuildError> {
        let bytes = self.image_bytes(meta)?;
        std::fs::write(path, &bytes).map_err(|e| HeapBuildError::Io {
            path: path.to_path_buf(),
            message: e.to_string(),
        })?;
        Ok(bytes.len())
    }
}

/// Adds `method` under `selector` to a method dictionary made with room for it, which has no
/// `selector` yet: both builders' [`ImageBuilder::add_method`] (ADR-039 D; slice WS-M1).
pub(crate) fn add_method_to(
    heap: &Heap,
    dictionary: Oop,
    selector: Oop,
    method: Oop,
) -> Result<(), HeapBuildError> {
    let layout = |_| HeapBuildError::Layout("method dictionary");
    let mut dictionary = MethodDictionary::read(heap, dictionary).map_err(layout)?;
    match dictionary.insert(heap, selector, method).map_err(layout)? {
        Inserted::Added => Ok(()),
        Inserted::Replaced(_) => Err(HeapBuildError::Layout(
            "a method dictionary with one entry a selector",
        )),
        Inserted::Full => Err(HeapBuildError::Layout("a method dictionary with room")),
    }
}

/// Saves a heap whose image root is installed: `state` (the value-domain state,
/// `mt_values::ValuesState::to_bytes`) is allocated as a completed `ByteArray` value of
/// class `byte_array` — completed by `complete` — and persisted as root 0, `extra` as the roots
/// after it (the actor table and the authority marks of ADR-017 H, roots 1 and 2, when the
/// session has actors), then `Heap::save` collects and writes. Every other external root the
/// caller still needs must already be reachable from the image root: this is the last step of
/// a build, after the in-image boot phase (`manytalk build`, ADR-009) when there is one. First
/// every class's `SUBCLASSES` Array with spare room is trimmed to its subclasses
/// ([`trim_subclasses`]), so the saved image holds exact Arrays, as the lowering writes them.
pub fn save_heap(
    heap: &mut Heap,
    byte_array: ClassIndex,
    state: &[u8],
    complete: &mut dyn FnMut(&mut Heap, Oop) -> Result<(), CompleterError>,
    meta: &ImageMeta,
    extra: &[Oop],
) -> Result<Vec<u8>, HeapBuildError> {
    refuse_session_code(heap)?;
    let mut kept = RootSet::new();
    extra.iter().for_each(|oop| kept.push(*oop));
    trim_subclasses(heap, &mut kept)?;
    let oop = heap.alloc(
        WORKER,
        &mut kept,
        AllocRequest::bytes(byte_array, state.len()).in_branch(Branch::Value),
    )?;
    heap.set_bytes(oop, state);
    complete(heap, oop)?;
    let mut persisted = RootSet::new();
    persisted.push(oop);
    persisted.extend(kept.iter().copied());
    Ok(heap.save(&mut [&mut persisted], meta)?)
}

/// Refuses a heap in which an installed method, or a block at any depth of one, has an instruction
/// that goes to a variable by name (`mt_bytecode::renumber`; §28.3, slice WS-LY2): its operand is an
/// entry in a list that this session keeps and no image does. A load reads no bytecodes, so the save
/// is where the promise of `BYTECODE_VERSION` 2 is kept. Code that no class has installed is not
/// looked at; the interpreter refuses such an instruction before any effect where the session never
/// gave its entry.
fn refuse_session_code(heap: &Heap) -> Result<(), HeapBuildError> {
    for (_, record) in heap.classes().iter() {
        // A dictionary of another shape is the loader's to refuse.
        let Ok(Some(dictionary)) = MethodDictionary::of_class(heap, record.class_object) else {
            continue;
        };
        for (selector, method) in dictionary.entries(heap) {
            let mut waiting = vec![method];
            while let Some(code) = waiting.pop() {
                let bytecodes = heap.slot(code, method::BYTECODES);
                let mut by_name = false;
                entries_used(heap.bytes(bytecodes), &mut |_| by_name = true);
                if by_name {
                    return Err(HeapBuildError::SessionCode(format!(
                        "{} >> {}",
                        class_text(heap, record.class_object),
                        String::from_utf8_lossy(heap.bytes(selector)),
                    )));
                }
                waiting.extend(
                    (method::LITERALS_START..heap.len(code))
                        .map(|k| heap.slot(code, k))
                        .filter(|literal| {
                            literal.is_reference() && heap.format(*literal) == Format::CompiledCode
                        }),
                );
            }
        }
    }
    Ok(())
}

/// A class's name, and a metaclass's as `Name class`.
fn class_text(heap: &Heap, class: Oop) -> String {
    let name = |class: Oop| {
        let name = heap.slot_checked(class, class_object::NAME)?;
        (name.is_reference() && heap.format(name) == Format::Bytes)
            .then(|| String::from_utf8_lossy(heap.bytes(name)).into_owned())
    };
    name(class)
        .or_else(|| {
            let instance = heap.slot_checked(class, class_object::THIS_CLASS)?;
            name(instance).map(|name| format!("{name} class"))
        })
        .unwrap_or_else(|| "a class without a name".into())
}

/// The direct subclasses a `SUBCLASSES` Array holds: `class_object::subclass_count`, the count
/// `mt_interp::subclasses` appends by (slice WS-K81: the subclasses in link order, then `nil`).
fn subclass_count(heap: &Heap, array: Oop) -> usize {
    let nil = heap.nil();
    class_object::subclass_count(heap.len(array), |i| heap.slot(array, i) == nil)
}

/// **The `SUBCLASSES` Arrays trimmed for a save** (slice WS-K81; the size audit's F20; ADR-021's
/// notes of the slice). At run time a class's `SUBCLASSES` Array grows by doubling, its direct
/// subclasses followed by spare room of `nil` (`mt_interp::subclasses`); a saved image holds
/// exact Arrays, as [`crate::lower`] writes them, so that the image format of runtime layout 10
/// is unchanged and a binary that reads an Array as the subclasses themselves finds no `nil`
/// among them. Every class and metaclass the class table records whose Array has room gets a
/// fresh exact Array of the same class and tag, its counted entries copied in order; the old one
/// is left to the save's collection. Each allocation may collect: the class is read from the
/// class table again after it. An image the lowering built has nothing to trim.
pub fn trim_subclasses(heap: &mut Heap, roots: &mut dyn Roots) -> Result<usize, HeapBuildError> {
    let padded = |heap: &Heap, index: usize| -> Option<(Oop, Oop, usize)> {
        let nil = heap.nil();
        let table = heap.slot(heap.image_root(), special_objects::CLASS_TABLE);
        if !table.is_reference() || table == nil || index >= heap.len(table) {
            return None;
        }
        let class = heap.slot(table, index);
        let pointers =
            |oop: Oop| oop.is_reference() && oop != nil && heap.format(oop) == Format::Pointers;
        if !pointers(class) || heap.len(class) <= class_object::SUBCLASSES {
            return None;
        }
        let array = heap.slot(class, class_object::SUBCLASSES);
        if !pointers(array) {
            return None;
        }
        let count = subclass_count(heap, array);
        (count < heap.len(array)).then_some((class, array, count))
    };
    let root = heap.image_root();
    if !root.is_reference() {
        return Ok(0);
    }
    let table = heap.slot(root, special_objects::CLASS_TABLE);
    let length = if table.is_reference() && table != heap.nil() {
        heap.len(table)
    } else {
        0
    };
    let mut trimmed = 0;
    for index in 0..length {
        let Some((_, array, count)) = padded(heap, index) else {
            continue;
        };
        let request =
            AllocRequest::pointers(heap.class_index(array), count).with_tag(heap.tag(array));
        let exact = heap.alloc(WORKER, roots, request)?;
        let (class, array, count) = padded(heap, index).ok_or(HeapBuildError::Layout(
            "a class's SUBCLASSES changed during its trim",
        ))?;
        for i in 0..count {
            let entry = heap.slot(array, i);
            heap.set_slot(exact, i, entry);
        }
        heap.set_slot(class, class_object::SUBCLASSES, exact);
        trimmed += 1;
    }
    Ok(trimmed)
}

/// What [`build_image`] reports about a build.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BuildReport {
    /// Counts of the lowering.
    pub stats: LowerStats,
    /// Size of the image in bytes.
    pub image_bytes: usize,
    /// Words of the heap in use before the save (headers included).
    pub heap_words: usize,
    /// Objects allocated during the build (the image holds those still reachable).
    pub objects_allocated: u64,
    /// Wall-clock time of lowering and saving.
    pub elapsed: Duration,
}

impl fmt::Display for BuildReport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}; image {} bytes, {} heap words, {} objects allocated, {:.3} s",
            self.stats,
            self.image_bytes,
            self.heap_words,
            self.objects_allocated,
            self.elapsed.as_secs_f64()
        )
    }
}

/// Errors of a build over the real heap.
pub type BuildError = LowerError<HeapBuildError>;

/// Lowers `plan` into a fresh heap and answers the image bytes with the report. The plan must
/// have no errors.
pub fn build_image_bytes(
    plan: &BootPlan,
    options: &BootOptions,
    completer: Box<dyn ValueCompleter>,
) -> Result<(Vec<u8>, BuildReport), BuildError> {
    let started = Instant::now();
    let mut builder = HeapImageBuilder::new(completer, options.hash_salt, options.id_key);
    let stats = lower_plan(plan, options, &mut builder)?;
    let heap_words = builder.heap().used_words();
    let objects_allocated = builder.heap().alloc_stats().count.iter().sum();
    let bytes = builder
        .image_bytes(&image_meta(plan, options.include_sources))
        .map_err(LowerError::Builder)?;
    let report = BuildReport {
        stats,
        image_bytes: bytes.len(),
        heap_words,
        objects_allocated,
        elapsed: started.elapsed(),
    };
    Ok((bytes, report))
}

/// Lowers `plan` into a fresh heap and writes the image to `path`.
pub fn build_image(
    plan: &BootPlan,
    options: &BootOptions,
    completer: Box<dyn ValueCompleter>,
    path: &Path,
) -> Result<BuildReport, BuildError> {
    let (bytes, mut report) = build_image_bytes(plan, options, completer)?;
    std::fs::write(path, &bytes).map_err(|e| {
        LowerError::Builder(HeapBuildError::Io {
            path: path.to_path_buf(),
            message: e.to_string(),
        })
    })?;
    report.elapsed = report.elapsed.max(Duration::ZERO);
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::values::TestCompleter;

    fn builder() -> HeapImageBuilder {
        HeapImageBuilder::with_config(
            Box::new(TestCompleter::new()),
            HeapConfig {
                initial_words: 1 << 12,
                ..HeapConfig::default()
            },
        )
    }

    fn spec(format: Format, branch: Branch, size: u32) -> ClassSpec {
        ClassSpec {
            format,
            branch,
            instance_size: size,
            superclass: None,
        }
    }

    #[test]
    fn primitives_follow_the_heap_rules() {
        let mut b = builder();
        assert_eq!(
            b.intern_symbol("x"),
            Err(HeapBuildError::CoreClassesUnknown)
        );
        let undefined = b
            .define_class(spec(Format::Pointers, Branch::Value, 0))
            .unwrap();
        let t = b
            .define_class(spec(Format::Pointers, Branch::Value, 0))
            .unwrap();
        let f = b
            .define_class(spec(Format::Pointers, Branch::Value, 0))
            .unwrap();
        let symbol = b
            .define_class(spec(Format::Bytes, Branch::Value, 0))
            .unwrap();
        let bytes = b
            .define_class(spec(Format::Bytes, Branch::Value, 0))
            .unwrap();
        let array = b
            .define_class(spec(Format::Pointers, Branch::Identity, 0))
            .unwrap();
        let float = b
            .define_class(spec(Format::Words, Branch::Value, 0))
            .unwrap();
        let descriptor_class = b
            .define_class(spec(Format::Pointers, Branch::Identity, 5))
            .unwrap();
        assert_eq!((undefined.get(), float.get()), (0, 6));
        b.set_immediate_classes(Some(array), None, None).unwrap();
        assert_eq!(b.heap().classes().immediates().small_integer, Some(array));
        let known = b
            .install_well_known_objects(&CoreClasses {
                undefined_object: undefined,
                true_class: t,
                false_class: f,
                symbol,
                byte_array: bytes,
                array,
                value_descriptor: Some(descriptor_class),
                string: None,
                small_integer: None,
                large_integer: None,
                float: Some(float),
                fraction: None,
                character: None,
                scaled_decimal: None,
                literal_array: None,
            })
            .unwrap();
        let nil = b.oop(known.nil).unwrap();
        assert_eq!(b.heap().nil(), nil);
        assert!(
            !b.heap().is_completed(nil),
            "construction storage until declared"
        );
        assert_eq!(b.heap().branch(nil), Branch::Value);
        assert_eq!(b.heap().class_index(b.oop(known.true_object).unwrap()), t);
        for object in [known.nil, known.true_object, known.false_object] {
            b.complete_pointer_value(object).unwrap();
            let oop = b.oop(object).unwrap();
            assert!(b.heap().is_completed(oop));
            assert_eq!(b.heap().tag(oop), Tag::VALUE);
        }
        assert!(matches!(
            b.complete_pointer_value(known.nil),
            Err(HeapBuildError::Completer(CompleterError::Completion(_)))
        ));

        // Symbols are interned: one object per name, any number of handles.
        let a1 = b.intern_symbol("alpha").unwrap();
        let a2 = b.intern_symbol("alpha").unwrap();
        let beta = b.intern_symbol("beta").unwrap();
        assert_ne!(a1, a2);
        assert_eq!(b.oop(a1).unwrap(), b.oop(a2).unwrap());
        assert_ne!(b.oop(a1).unwrap(), b.oop(beta).unwrap());
        assert_eq!(b.heap().bytes(b.oop(beta).unwrap()), b"beta");
        assert_eq!(b.heap().tag(b.oop(beta).unwrap()), Tag::VALUE);
        let all = b.interned_symbols().unwrap();
        assert_eq!(all.len(), 2);
        // ADR-038 A: every completer's Symbols hold the one hash of the name.
        assert_eq!(
            b.symbol_hashes(&all).unwrap(),
            [&b"alpha"[..], b"beta"].map(|name| b.heap().symbol_hash(name))
        );
        assert_eq!(b.heap().bytes(b.oop(all[0]).unwrap()), b"alpha");

        // Values and immediates.
        let n = b.small_integer(42).unwrap();
        assert_eq!(b.oop(n).unwrap().small_integer_value(), Some(42));
        assert_eq!(
            b.small_integer(1 << 62),
            Err(HeapBuildError::SmallIntegerRange(1 << 62))
        );
        let c = b.character('é').unwrap();
        assert_eq!(b.oop(c).unwrap().character_value(), Some(0xE9));
        let s = b.value_bytes(bytes, b"hi").unwrap();
        assert_eq!(b.heap().bytes(b.oop(s).unwrap()), b"hi");
        assert!(b.heap().is_completed(b.oop(s).unwrap()));
        let w = b.value_words(float, &[1.5f64.to_bits()]).unwrap();
        assert_eq!(b.heap().word(b.oop(w).unwrap(), 0), 1.5f64.to_bits());
        assert_eq!(b.heap().tag(b.oop(w).unwrap()), Tag::VALUE);

        // Identity objects, slots, freezing and the handle stack.
        let mark = b.mark();
        let arr = b.allocate(array, Format::Pointers, 2, Tag(2)).unwrap();
        assert_eq!(b.heap().tag(b.oop(arr).unwrap()), Tag(2));
        assert_eq!(b.heap().slot(b.oop(arr).unwrap(), 0), nil);
        b.set_slot(arr, 0, n).unwrap();
        b.set_slot(arr, 1, beta).unwrap();
        let read = b.slot(arr, 1).unwrap();
        assert_eq!(b.oop(read).unwrap(), b.oop(beta).unwrap());
        assert_eq!(b.set_slot(n, 0, arr), Err(HeapBuildError::NotAnObject(n)));
        b.freeze(arr).unwrap();
        assert_eq!(b.heap().tag(b.oop(arr).unwrap()), Tag::VALUE);
        assert_eq!(b.heap().branch(b.oop(arr).unwrap()), Branch::Identity);
        assert!(!b.heap().is_completed(b.oop(arr).unwrap()));
        assert_eq!(b.freeze(n), Err(HeapBuildError::NotAnObject(n)));
        b.release_to(mark);
        assert_eq!(b.oop(arr), Err(HeapBuildError::StaleHandle(arr)));
        assert_eq!(b.mark(), mark);
        assert!(b.oop(beta).is_ok(), "handles below the mark survive");

        // Class records are patched in place; a declaration records the descriptor.
        let class_object = b
            .allocate(array, Format::Pointers, 0, Tag::RUNTIME)
            .unwrap();
        b.complete_class_record(undefined, a1, class_object)
            .unwrap();
        let record = b.heap().classes().get(undefined).unwrap();
        assert_eq!(record.name_symbol, b.oop(a1).unwrap());
        assert_eq!(record.class_object, b.oop(class_object).unwrap());
        assert_eq!(record.descriptor, None);
        let decl = ValueClassDecl {
            class_index: undefined,
            name: "UndefinedObject",
            kind: mt_syntax::tonel::ClassKind::Value,
            fields: &[],
            own_fields: &[],
            equality_key: &[],
            constraints: &[],
            domain: None,
            format: Format::Pointers,
            immediate: false,
            superclass: None,
            descriptor_class: Some(descriptor_class),
            field_symbols: &[],
            key_symbols: &[],
            constraint_symbols: &[],
        };
        let descriptor = b.declare_value_class(&decl).unwrap();
        let record = b.heap().classes().get(undefined).unwrap();
        assert_eq!(record.descriptor, Some(b.oop(descriptor).unwrap()));
        assert_eq!(
            b.heap().class_index(b.oop(descriptor).unwrap()),
            descriptor_class
        );
        assert_eq!(
            b.complete_class_record(ClassIndex::new(99).unwrap(), a1, a1),
            Err(HeapBuildError::ClassTable(ClassTableError::NoSuchClass(
                ClassIndex::new(99).unwrap()
            )))
        );

        // Saving: the root set is dropped, the state root persisted. The image root is laid out as
        // the lowering lays it out as far as the loader looks: its symbol table, empty.
        use mt_core::layout::{special_objects, symbol_table};
        let mut runtime = |len| {
            b.allocate(array, Format::Pointers, len, Tag::RUNTIME)
                .unwrap()
        };
        let root = runtime(special_objects::COUNT);
        let table = runtime(symbol_table::SLOT_COUNT);
        let slots = runtime(mt_heap::symbols::MIN_SLOTS);
        let none = b.small_integer(0).unwrap();
        for (object, index, value) in [
            (table, symbol_table::SYMBOLS, slots),
            (table, symbol_table::SIZE, none),
            (table, symbol_table::TOMBSTONES, none),
            (root, special_objects::SYMBOL_TABLE, table),
            (root, 0, known.nil),
        ] {
            b.set_slot(object, index, value).unwrap();
        }
        b.set_image_root(root).unwrap();
        let meta = ImageMeta {
            bytecode_version: 1,
            corpus_content_hash: [7; 32],
            flags: 1,
        };
        let image = b.image_bytes(&meta).unwrap();
        assert_eq!(b.mark(), 0);
        let loaded = Heap::load(&image, 0x8000).unwrap();
        assert_eq!(loaded.meta, meta);
        assert_eq!(loaded.roots.len(), 1);
        assert_eq!(loaded.heap.len(loaded.roots[0]), 0);
        assert_eq!(loaded.heap.class_index(loaded.roots[0]), bytes);
        assert!(loaded.heap.is_completed(loaded.roots[0]));
        assert_eq!(
            loaded.heap.len(loaded.heap.image_root()),
            special_objects::COUNT
        );
    }

    #[test]
    fn errors_display() {
        assert_eq!(
            HeapBuildError::Io {
                path: PathBuf::from("x.mtimage"),
                message: "denied".into(),
            }
            .to_string(),
            "cannot write x.mtimage: denied"
        );
        assert_eq!(
            HeapBuildError::StaleHandle(Handle(3)).to_string(),
            "handle 3 was released"
        );
        assert_eq!(Handle(5).index(), 5);
        assert_eq!(
            HeapBuildError::from(ImageError::BadMagic).to_string(),
            "not a ManyTalk image"
        );
        assert_eq!(
            HeapBuildError::from(AllocError::LengthTooLarge(3)).to_string(),
            "element count 3 exceeds the allocation limit"
        );
        assert_eq!(
            HeapBuildError::from(CompleterError::Rejected("why".into())).to_string(),
            "value declaration rejected: why"
        );
        assert_eq!(
            HeapBuildError::CoreClassesUnknown.to_string(),
            "the core classes are not installed yet"
        );
        assert_eq!(
            HeapBuildError::NotAnObject(Handle(1)).to_string(),
            "handle 1 is not a heap object"
        );
        assert_eq!(
            HeapBuildError::SmallIntegerRange(-5).to_string(),
            "-5 is not a SmallInteger"
        );
    }
}
