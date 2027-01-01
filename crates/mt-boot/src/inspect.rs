//! Reading images back: the header without loading the heap ([`read_header`]), a view over a
//! loaded heap that resolves the layouts of [`crate::lower`] ([`ImageView`]), opening an image
//! with its value-semantics state restored for the interpreter's host ([`open_image`]), and
//! the report behind `manytalk inspect` ([`inspect_image`]).

use std::collections::BTreeSet;
use std::fmt;
use std::path::{Path, PathBuf};

use mt_bytecode::layout::{block, method};
use mt_bytecode::{EffectCategory, summary};
use mt_core::layout::{
    RUNTIME_LAYOUT_VERSION, actor_table_entry, class_object, global_binding, globals_table,
    method_dictionary, special_objects, well_known_classes,
};
use mt_core::{ClassIndex, Format, Oop, Tag};
use mt_heap::method_dictionary::{MethodDictionary, lookup};
use mt_heap::{Heap, HeapConfig, ImageError, ImageMeta, LoadedImage, MAGIC};
use mt_syntax::TemporariesPolicy;
use mt_values::{CompilerClasses, KnownClasses, StateError, Values, ValuesState};

use crate::image::{image_flags, meta_is_compatible};
use crate::sha256::hex;

/// The virtual base `inspect_image` loads at.
pub const INSPECT_BASE: u64 = 0x0000_2000_0000_0000;

/// One entry of the image's table of contents.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Segment {
    /// The segment kind as written (1 metadata, 2 heap, 3 symbols).
    pub kind: u64,
    /// Byte offset in the file.
    pub offset: u64,
    /// Length in bytes.
    pub length: u64,
}

impl Segment {
    /// The name of the kind, `unknown` for one this crate does not know.
    pub fn kind_name(&self) -> &'static str {
        match self.kind {
            1 => "protected metadata",
            2 => "heap",
            3 => "symbol table",
            _ => "unknown",
        }
    }
}

/// The header of an image file, read without loading the heap.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImageHeader {
    /// The image format version (`mt_heap::FORMAT_VERSION`).
    pub format_version: u64,
    /// The builder's metadata: bytecode version, corpus hash, flags.
    pub meta: ImageMeta,
    /// The hash salt (§1.7.5).
    pub hash_salt: u64,
    /// The table of contents.
    pub segments: Vec<Segment>,
}

impl ImageHeader {
    /// The runtime layout version recorded in the flags.
    pub fn layout_version(&self) -> u16 {
        image_flags::layout_version(self.meta.flags)
    }

    /// Whether the image carries method sources.
    pub fn has_sources(&self) -> bool {
        image_flags::has_sources(self.meta.flags)
    }

    /// Whether the in-image boot phase has run (ADR-009).
    pub fn booted(&self) -> bool {
        image_flags::booted(self.meta.flags)
    }

    /// The corpus hash in hexadecimal.
    pub fn corpus_hash_hex(&self) -> String {
        hex(&self.meta.corpus_content_hash)
    }
}

/// Why an image could not be inspected.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InspectError {
    /// The heap refused the image.
    Image(ImageError),
    /// The image is of this runtime layout version and not of this build's, and was to run
    /// (ADR-023 G.8 as amended; [`inspect_image`] reads it).
    RuntimeLayout(u16),
    /// The same for the bytecode version.
    BytecodeVersion(u64),
    /// The heap loaded but does not follow the boot layouts; the text names the first
    /// expectation that failed.
    Layout(String),
    /// The persisted value-domain state is malformed.
    State(StateError),
    /// Reading the file failed.
    Io {
        /// The file.
        path: PathBuf,
        /// The operating system's message.
        message: String,
    },
}

impl fmt::Display for InspectError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            InspectError::Image(e) => write!(f, "{e}"),
            InspectError::RuntimeLayout(version) => write!(
                f,
                "unsupported runtime layout version {version}: this ManyTalk has runtime layout \
                 {RUNTIME_LAYOUT_VERSION}; rebuild it with `manytalk build` (or `build --project`)"
            ),
            InspectError::BytecodeVersion(version) => write!(
                f,
                "unsupported bytecode version {version}: this ManyTalk has bytecode version {}; \
                 rebuild it with `manytalk build` (or `build --project`)",
                mt_bytecode::BYTECODE_VERSION
            ),
            InspectError::Layout(what) => write!(f, "unexpected image layout: {what}"),
            InspectError::State(e) => write!(f, "value-domain state: {e}"),
            InspectError::Io { path, message } => {
                write!(f, "cannot read {}: {message}", path.display())
            }
        }
    }
}

impl std::error::Error for InspectError {}

impl From<ImageError> for InspectError {
    fn from(e: ImageError) -> Self {
        InspectError::Image(e)
    }
}

impl From<StateError> for InspectError {
    fn from(e: StateError) -> Self {
        InspectError::State(e)
    }
}

fn u64_at(bytes: &[u8], at: usize) -> Result<u64, ImageError> {
    bytes
        .get(at..at + 8)
        .map(|b| u64::from_le_bytes(b.try_into().expect("eight bytes")))
        .ok_or(ImageError::Truncated)
}

/// How many bytes of an image [`check_runnable`] reads: the header up to its flags.
pub const VERSIONS_BYTES: usize = 72;

/// The builder's metadata in the first [`VERSIONS_BYTES`] of an image of this format.
fn read_meta(bytes: &[u8]) -> Result<ImageMeta, ImageError> {
    if bytes.get(..8).ok_or(ImageError::Truncated)? != MAGIC {
        return Err(ImageError::BadMagic);
    }
    let format_version = u64_at(bytes, 8)?;
    if format_version != mt_heap::FORMAT_VERSION {
        return Err(ImageError::UnsupportedVersion(format_version));
    }
    Ok(ImageMeta {
        bytecode_version: u64_at(bytes, 16)?,
        corpus_content_hash: bytes
            .get(32..64)
            .ok_or(ImageError::Truncated)?
            .try_into()
            .expect("32 bytes"),
        flags: u64_at(bytes, 64)?,
    })
}

/// Whether an image that begins with `bytes`, at least [`VERSIONS_BYTES`] of it, runs on this
/// build. One of another runtime layout or bytecode version is refused, as one of another format is
/// (ADR-023 G.8 as amended; ADR-005's note on runtime layout 16): its kernel reads slots that the
/// runtime of this build fills in another way, or its methods hold instructions of another
/// meaning, and it would answer wrongly without an error. The error names the first that differs.
pub fn check_runnable(bytes: &[u8]) -> Result<(), InspectError> {
    let meta = read_meta(bytes)?;
    if meta_is_compatible(&meta) {
        return Ok(());
    }
    Err(match image_flags::layout_version(meta.flags) {
        RUNTIME_LAYOUT_VERSION => InspectError::BytecodeVersion(meta.bytecode_version),
        layout => InspectError::RuntimeLayout(layout),
    })
}

/// Reads the header and table of contents of an image file.
pub fn read_header(bytes: &[u8]) -> Result<ImageHeader, ImageError> {
    let meta = read_meta(bytes)?;
    let hash_salt = u64_at(bytes, 24)?;
    let count = u64_at(bytes, 72)?;
    if count > 64 {
        return Err(ImageError::Corrupt("segment count"));
    }
    let mut segments = Vec::new();
    for i in 0..count as usize {
        let at = 80 + 24 * i;
        segments.push(Segment {
            kind: u64_at(bytes, at)?,
            offset: u64_at(bytes, at + 8)?,
            length: u64_at(bytes, at + 16)?,
        });
    }
    Ok(ImageHeader {
        format_version: mt_heap::FORMAT_VERSION,
        meta,
        hash_salt,
        segments,
    })
}

/// A read-only view over a loaded heap that knows the boot layouts.
pub struct ImageView<'h> {
    heap: &'h Heap,
    special: Oop,
}

impl<'h> ImageView<'h> {
    /// A view over `heap`, whose image root must be a special-objects array.
    pub fn new(heap: &'h Heap) -> Result<Self, InspectError> {
        let special = heap.image_root();
        if !special.is_reference() || !heap.contains(special) {
            return Err(InspectError::Layout(
                "the image root is not an object".into(),
            ));
        }
        if heap.format(special) != Format::Pointers || heap.len(special) < special_objects::COUNT {
            return Err(InspectError::Layout(format!(
                "the image root is not a special-objects array of {} slots",
                special_objects::COUNT
            )));
        }
        Ok(Self { heap, special })
    }

    /// The heap.
    pub fn heap(&self) -> &'h Heap {
        self.heap
    }

    /// The special-objects array.
    pub fn special_objects(&self) -> Oop {
        self.special
    }

    /// Slot `index` of the special-objects array.
    pub fn special(&self, index: usize) -> Oop {
        self.heap.slot(self.special, index)
    }

    /// `nil`.
    pub fn nil(&self) -> Oop {
        self.heap.nil()
    }

    /// Whether `oop` is an object with slots: a pointer, compiled-code, weak or ephemeron one.
    fn has_slots(&self, oop: Oop) -> bool {
        oop.is_reference() && self.heap.contains(oop) && self.heap.format(oop).holds_oops()
    }

    /// Slot `index` of `object`, or `None` when `object` has no such slot.
    pub fn slot(&self, object: Oop, index: usize) -> Option<Oop> {
        (self.has_slots(object) && index < self.heap.len(object))
            .then(|| self.heap.slot(object, index))
    }

    /// The slots of a pointer object, or an empty vector.
    pub fn slots(&self, object: Oop) -> Vec<Oop> {
        if !self.has_slots(object) {
            return Vec::new();
        }
        (0..self.heap.len(object))
            .map(|i| self.heap.slot(object, i))
            .collect()
    }

    /// The bytes of a byte object (`None` for anything else).
    pub fn bytes(&self, oop: Oop) -> Option<&'h [u8]> {
        (oop.is_reference() && self.heap.contains(oop) && self.heap.format(oop) == Format::Bytes)
            .then(|| self.heap.bytes(oop))
    }

    /// The text of a Symbol or String value.
    pub fn text(&self, oop: Oop) -> Option<String> {
        self.bytes(oop)
            .map(|b| String::from_utf8_lossy(b).into_owned())
    }

    /// The value of a SmallInteger slot.
    pub fn integer(&self, oop: Oop) -> Option<i64> {
        oop.small_integer_value()
    }

    /// The first SIZE entries of a table (`table[array_slot]` with `table[size_slot]`).
    fn table_entries(&self, table: Oop, array_slot: usize, size_slot: usize) -> Vec<Oop> {
        let Some(array) = self.slot(table, array_slot) else {
            return Vec::new();
        };
        let size = self
            .slot(table, size_slot)
            .and_then(|s| s.small_integer_value())
            .unwrap_or(0)
            .max(0) as usize;
        self.slots(array).into_iter().take(size).collect()
    }

    /// Every interned Symbol, in table order: the hash's (ADR-038 B), not the names'.
    pub fn symbols(&self) -> Vec<Oop> {
        self.heap.symbols()
    }

    /// The interned Symbol with this text, if any: a probe of the hashed symbol table, the one the
    /// runtime's and the live compiler's lookups make (`mt_heap::symbols`; ADR-038 B, slice
    /// WS-S1). `None` for a table that is not laid out as one, which no loaded image holds.
    pub fn find_symbol(&self, text: &str) -> Option<Oop> {
        let name = text.as_bytes();
        self.heap
            .find_symbol(self.heap.symbol_hash(name), name)
            .ok()?
    }

    /// The position of the first of the first `size` slots of the pointer object `array`, sorted
    /// by their bytes, whose bytes are `name` ([`sorted_position`]): the globals table's search.
    /// `size` is clamped to the array; a slot that is no byte object leaves the search to a scan in
    /// table order, nothing copied.
    fn position_in_sorted(&self, array: Oop, size: Oop, name: &[u8]) -> Option<usize> {
        if !self.has_slots(array) {
            return None;
        }
        let size = size
            .small_integer_value()
            .unwrap_or(0)
            .clamp(0, self.heap.len(array) as i64) as usize;
        let key_at = |i: usize| self.bytes(self.heap.slot(array, i));
        sorted_position(size, key_at, name)
            .unwrap_or_else(|| (0..size).find(|&i| key_at(i) == Some(name)))
    }

    /// The class objects by class index (metaclass objects included).
    pub fn class_table(&self) -> Vec<Oop> {
        self.slots(self.special(special_objects::CLASS_TABLE))
    }

    /// The printable name of a class or metaclass object.
    pub fn class_name(&self, class: Oop) -> Option<String> {
        let name = self.slot(class, class_object::NAME)?;
        if let Some(text) = self.text(name) {
            return Some(text);
        }
        let this = self.slot(class, class_object::THIS_CLASS)?;
        let text = self.text(self.slot(this, class_object::NAME)?)?;
        Some(format!("{text} class"))
    }

    /// The class object of the class `index`, through the class table.
    pub fn class_object(&self, index: ClassIndex) -> Option<Oop> {
        Some(self.heap.classes().get(index)?.class_object)
    }

    /// The class object of `oop`'s class (`object class`), through the class table.
    pub fn class_of(&self, oop: Oop) -> Option<Oop> {
        let record = self.heap.classes().get(self.heap.class_index_of(oop)?)?;
        let class = record.class_object;
        self.has_slots(class).then_some(class)
    }

    /// The class and its superclasses, root first.
    pub fn superclass_chain(&self, class: Oop) -> Vec<Oop> {
        let mut chain = Vec::new();
        let mut current = class;
        while self.has_slots(current) && !chain.contains(&current) {
            chain.push(current);
            match self.slot(current, class_object::SUPERCLASS) {
                Some(next) => current = next,
                None => break,
            }
        }
        chain.reverse();
        chain
    }

    /// The instance variables a class adds (its INSTANCE_VARIABLE_NAMES), as text.
    pub fn instance_variable_names(&self, class: Oop) -> Vec<String> {
        self.slot(class, class_object::INSTANCE_VARIABLE_NAMES)
            .map(|names| {
                self.slots(names)
                    .into_iter()
                    .filter_map(|n| self.text(n))
                    .collect()
            })
            .unwrap_or_default()
    }

    /// The class-variable binding objects a class declares (its CLASS_VARIABLES).
    pub fn class_variable_bindings(&self, class: Oop) -> Vec<Oop> {
        self.slot(class, class_object::CLASS_VARIABLES)
            .map(|bindings| self.slots(bindings))
            .unwrap_or_default()
    }

    /// The class side's declarations record of a class (ADR-014): its metaclass's
    /// `class_object::CLASS_SIDE_DECLARATIONS` Array, `None` when the metaclass has none.
    fn class_side_declarations(&self, class: Oop) -> Option<Oop> {
        let metaclass = self.class_of(class)?;
        let declarations = self.slot(metaclass, class_object::CLASS_SIDE_DECLARATIONS)?;
        (declarations != self.nil() && self.has_slots(declarations)).then_some(declarations)
    }

    /// The class-side variables a class declares `var` (ADR-014 §2), as text: the names of the
    /// record's `{ name. form }` pairs whose form is `#var` (runtime layout version 8, ADR-021
    /// F.1; an entry of another form, or one that is not a pair, is not a `var`).
    pub fn var_declarations(&self, class: Oop) -> Vec<String> {
        self.class_side_declarations(class)
            .map(|record| {
                self.slots(record)
                    .into_iter()
                    .filter_map(|pair| {
                        let pair = self.slots(pair);
                        let [name, form] = pair.as_slice() else {
                            return None;
                        };
                        (self.text(*form).as_deref() == Some(class_object::FORM_VAR))
                            .then(|| self.text(*name))
                            .flatten()
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Every class-side declaration of a class with its form, as text (ADR-014 §2; ADR-021 F.1,
    /// runtime layout version 8): `(name, form)` for every `{ name. form }` pair of the record —
    /// `var`, `local`, `dynamic` or `once`; a constant has no entry —, in record order. An entry
    /// that is not a pair of two Symbols is skipped.
    pub fn declarations(&self, class: Oop) -> Vec<(String, String)> {
        self.class_side_declarations(class)
            .map(|record| {
                self.slots(record)
                    .into_iter()
                    .filter_map(|pair| {
                        let pair = self.slots(pair);
                        let [name, form] = pair.as_slice() else {
                            return None;
                        };
                        Some((self.text(*name)?, self.text(*form)?))
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    /// The package records the image carries (ADR-021 C.1): `(name, temporaries,
    /// classVariables)` per `Package` value of `Smalltalk packages` — the VALUE of the class
    /// variable `Packages` of `SystemDictionary` —, in load order; empty when the image has no
    /// records (a corpus without the class `Package`, or an image of an earlier slice).
    pub fn packages(&self) -> Vec<(String, String, String)> {
        self.package_records(
            self.kernel_class("SystemDictionary"),
            self.kernel_class("Package"),
        )
    }

    /// [`packages`](Self::packages), the two classes given.
    fn package_records(
        &self,
        dictionary: Option<Oop>,
        package_class: Option<Oop>,
    ) -> Vec<(String, String, String)> {
        let (Some(dictionary), Some(package_class)) = (dictionary, package_class) else {
            return Vec::new();
        };
        let fields: Vec<String> = self
            .superclass_chain(package_class)
            .into_iter()
            .flat_map(|c| self.instance_variable_names(c))
            .collect();
        let field = |name: &str| fields.iter().position(|f| f == name);
        let (Some(name), Some(temporaries), Some(class_variables)) =
            (field("name"), field("temporaries"), field("classVariables"))
        else {
            return Vec::new();
        };
        let Some(binding) = self
            .class_variable_bindings(dictionary)
            .into_iter()
            .find(|b| {
                self.slot(*b, global_binding::KEY)
                    .and_then(|k| self.text(k))
                    .as_deref()
                    == Some("Packages")
            })
        else {
            return Vec::new();
        };
        let Some(records) = self.slot(binding, global_binding::VALUE) else {
            return Vec::new();
        };
        if records == self.nil() || !self.has_slots(records) {
            return Vec::new();
        }
        self.slots(records)
            .into_iter()
            .filter_map(|record| {
                Some((
                    self.text(self.slot(record, name)?)?,
                    self.text(self.slot(record, temporaries)?)?,
                    self.text(self.slot(record, class_variables)?)?,
                ))
            })
            .collect()
    }

    /// The temporaries policy of the package `name` (ADR-012 §6) from the image's package
    /// records (ADR-021 C.1), `None` when the image has no record for it. For a compilation at run
    /// time, which knows the `classes`.
    pub(crate) fn package_temporaries(
        &self,
        name: &str,
        classes: &CompilerClasses,
    ) -> Option<TemporariesPolicy> {
        let object = |class: Option<ClassIndex>| class.and_then(|class| self.class_object(class));
        self.package_records(object(classes.system_dictionary), object(classes.package))
            .into_iter()
            .find(|(package, _, _)| package == name)
            .and_then(|(_, temporaries, _)| TemporariesPolicy::from_symbol(&temporaries))
    }

    /// Whether the class side of a class is sealed (ADR-014 §1): its declarations record is
    /// read-only.
    pub fn class_side_sealed(&self, class: Oop) -> bool {
        self.class_side_declarations(class)
            .is_some_and(|declarations| self.heap.tag(declarations) == Tag::IMMUTABLE)
    }

    /// Whether a global or class-variable binding is sealed (ADR-014): read-only, tag 1.
    pub fn is_sealed_binding(&self, binding: Oop) -> bool {
        self.has_slots(binding) && self.heap.tag(binding) == Tag::IMMUTABLE
    }

    /// The distinct primitive names declared by the methods of the image, sorted.
    ///
    /// Each method dictionary is read once, its selectors paired with its methods
    /// ([`methods`](Self::methods)): looking each selector up again by its text
    /// ([`method_at`](Self::method_at), which searches the symbol table) cost a walk of the
    /// table a method — 12 s of `manytalk inspect` in a debug build (ADR-022 J row 7, slice
    /// WS-E9.1).
    pub fn primitive_names(&self) -> BTreeSet<String> {
        let mut names = BTreeSet::new();
        for class in self.class_table() {
            for (_, compiled) in self.methods(class) {
                let Some(declaration) = self.slot(compiled, method::PRIMITIVE) else {
                    continue;
                };
                if let Some(name) = self.slot(declaration, 0).and_then(|n| self.text(n)) {
                    names.insert(name);
                }
            }
        }
        names
    }

    /// The class object of this name: the value of its global binding.
    pub fn class_named(&self, name: &str) -> Option<Oop> {
        let class = self.global(name)?;
        self.has_slots(class).then_some(class)
    }

    /// The kernel's class of this name, whatever the global is bound to: the one at its place in the
    /// table of well-known classes, else the first of the name that the class table has. The build
    /// records the kernel's classes before a program can make one, and the class table keeps
    /// every class (ADR-014's amendment on the runtime's own names). The second search walks the
    /// class table: a compilation asks `crate::live::compiler_classes`, which does it once a session.
    pub fn kernel_class(&self, name: &str) -> Option<Oop> {
        let named = |class: &Oop| self.class_name(*class).as_deref() == Some(name);
        let well_known = well_known_classes::NAMES.iter().position(|&n| n == name);
        well_known
            .and_then(|at| self.slot(self.special(special_objects::WELL_KNOWN_CLASSES), at))
            .filter(named)
            .or_else(|| {
                let recorded = self.heap.classes().iter();
                recorded.map(|(_, record)| record.class_object).find(named)
            })
    }

    /// The global binding of this name: a binary search of the globals table, whose keys are
    /// sorted by name in byte order (`mt_core::layout::globals_table`; the lowering writes them so,
    /// the interpreter's insertion keeps them so and searches them so since slice WS-K76), for the
    /// first key of the name — the one a scan in table order finds —, without copying the table
    /// (slice WS-K81; the size audit's F21, where each lookup copied every key and compared them in
    /// turn, for each global a compilation names). A key that is no byte object, which no image
    /// holds, leaves the search to that scan.
    pub fn global_binding(&self, name: &str) -> Option<Oop> {
        let table = self.special(special_objects::GLOBALS);
        let keys = self.slot(table, globals_table::KEYS)?;
        let size = self.slot(table, globals_table::SIZE).unwrap_or(self.nil());
        let position = self.position_in_sorted(keys, size, name.as_bytes())?;
        let bindings = self.slot(table, globals_table::BINDINGS)?;
        self.slot(bindings, position)
    }

    /// Whether the globals table binds this name ([`global_binding`](Self::global_binding)'s
    /// search): what the live compiler's scope asks per name ([`crate::live::ImageGlobals`]).
    pub fn is_global(&self, name: &str) -> bool {
        self.global_binding(name).is_some()
    }

    /// The value of a global, if the name is bound.
    pub fn global(&self, name: &str) -> Option<Oop> {
        self.slot(self.global_binding(name)?, global_binding::VALUE)
    }

    /// Every global binding in table order, the globals table's first SIZE bindings (read once,
    /// not looked up by name: slice WS-K81).
    pub fn global_bindings(&self) -> Vec<Oop> {
        let table = self.special(special_objects::GLOBALS);
        self.table_entries(table, globals_table::BINDINGS, globals_table::SIZE)
    }

    /// Every global name in table order.
    pub fn global_names(&self) -> Vec<String> {
        let table = self.special(special_objects::GLOBALS);
        self.table_entries(table, globals_table::KEYS, globals_table::SIZE)
            .into_iter()
            .filter_map(|k| self.text(k))
            .collect()
    }

    /// The class's own method dictionary, its shape checked (`mt_heap::method_dictionary`, the
    /// module every reader goes through; ADR-039 C.1, slice WS-M1).
    fn dictionary(&self, class: Oop) -> Option<MethodDictionary> {
        MethodDictionary::of_class(self.heap, class).ok().flatten()
    }

    /// The selectors of a class's own method dictionary, in slot order: the order of their hashes'
    /// low bits, the same in every image built from one plan with one salt.
    pub fn selectors(&self, class: Oop) -> Vec<String> {
        self.methods(class)
            .into_iter()
            .filter_map(|(selector, _)| self.text(selector))
            .collect()
    }

    /// The class's own methods as `(selector Symbol, CompiledMethod)` pairs, in slot order.
    pub fn methods(&self, class: Oop) -> Vec<(Oop, Oop)> {
        self.dictionary(class)
            .map(|dictionary| dictionary.entries(self.heap).collect())
            .unwrap_or_default()
    }

    /// The class's own method for `selector`, by Symbol identity: the Symbol found by
    /// [`find_symbol`](Self::find_symbol)'s probe, then its entry in the class's method dictionary
    /// ([`own_method`](Self::own_method)).
    pub fn method_at(&self, class: Oop, selector: &str) -> Option<Oop> {
        self.own_method(class, self.find_symbol(selector)?)
    }

    /// The class's own method for the Symbol `symbol`, by identity: a probe of its method
    /// dictionary from the Symbol's home slot, the interpreter's own (`Interpreter::own_method`;
    /// ADR-039 C.1, slice WS-M1, which closed the size audit's F20).
    pub fn own_method(&self, class: Oop, symbol: Oop) -> Option<Oop> {
        if !symbol.is_reference() {
            return None;
        }
        let dictionary = self.slot(class, class_object::METHOD_DICTIONARY)?;
        lookup(self.heap, dictionary, symbol, self.heap.ident_hash(symbol))
            .ok()
            .flatten()
    }

    /// The method dispatch finds for `selector` starting at `class`, walking superclasses: the
    /// Symbol found once, each class's own dictionary probed for it.
    pub fn lookup(&self, class: Oop, selector: &str) -> Option<Oop> {
        let symbol = self.find_symbol(selector)?;
        let mut current = class;
        while self.has_slots(current) {
            if let Some(method) = self.own_method(current, symbol) {
                return Some(method);
            }
            current = self.slot(current, class_object::SUPERCLASS)?;
        }
        None
    }

    /// The bytecodes of a compiled method or block.
    pub fn bytecodes(&self, code: Oop) -> Option<&'h [u8]> {
        self.bytes(self.slot(code, method::BYTECODES)?)
    }

    /// The class object at a well-known position (`nil` when the corpus lacks it).
    pub fn well_known(&self, index: usize) -> Oop {
        self.heap
            .slot(self.special(special_objects::WELL_KNOWN_CLASSES), index)
    }

    /// Number of methods over every class and metaclass of the class table.
    pub fn method_count(&self) -> usize {
        self.class_table()
            .into_iter()
            .filter_map(|c| self.slot(c, class_object::METHOD_DICTIONARY))
            .filter_map(|d| self.slot(d, method_dictionary::SIZE))
            .filter_map(|s| s.small_integer_value())
            .map(|n| n.max(0) as usize)
            .sum()
    }

    /// ADR-022 B.4's census (slice WS-B8.1): `(speculable, methods)` — how many of the methods of
    /// every class and metaclass of the class table restricted Level 0's static candidacy summary
    /// lets speculate by their bytecode (`mt_bytecode::summary::candidacy`, B.3: no managed store,
    /// no `thisContext`, an admitted primitive or none), and how many it read. The summary is
    /// computed here as the runtime computes it, over the method's bytecodes and its blocks', and
    /// stored nowhere.
    pub fn speculable_census(&self) -> (usize, usize) {
        let (mut speculable, mut methods) = (0, 0);
        for class in self.class_table() {
            for (_, method) in self.methods(class) {
                methods += 1;
                if self
                    .candidacy(method)
                    .is_some_and(summary::Candidacy::may_speculate)
                {
                    speculable += 1;
                }
            }
        }
        (speculable, methods)
    }

    /// The static candidacy summary of an installed method, over its bytecodes and those of its
    /// blocks, nested ones included. `None` for an object that is not compiled code.
    fn candidacy(&self, method: Oop) -> Option<summary::Candidacy> {
        let block_class = self.well_known(well_known_classes::COMPILED_BLOCK);
        let mut codes = vec![self.bytecodes(method)?];
        let mut left = vec![(method, method::LITERALS_START)];
        while let Some((code, start)) = left.pop() {
            for literal in self.slots(code).into_iter().skip(start) {
                if literal.is_reference()
                    && literal != self.nil()
                    && self.class_of(literal) == Some(block_class)
                {
                    codes.push(self.bytecodes(literal).unwrap_or_default());
                    left.push((literal, block::LITERALS_START));
                }
            }
        }
        let primitive = self
            .slot(method, method::PRIMITIVE)
            .filter(|p| *p != self.nil())
            .map(|declaration| {
                let name = self.slot(declaration, 0).and_then(|n| self.text(n));
                let effect = self
                    .slot(declaration, 2)
                    .and_then(|e| self.text(e))
                    .and_then(|e| EffectCategory::from_symbol(&e));
                (
                    name.unwrap_or_default(),
                    effect.unwrap_or(EffectCategory::Unclassified),
                )
            });
        let primitive = primitive.as_ref().map(|(name, effect)| (&**name, *effect));
        Some(summary::candidacy_of(codes, primitive))
    }

    /// Number of objects in the heap (a walk over every chunk).
    pub fn object_count(&self) -> usize {
        let mut count = 0;
        self.each_object(|_| count += 1);
        count
    }

    /// The completed byte values of the heap (Strings, Symbols, ByteArrays, LargeIntegers and
    /// the rest) and how many of them have the ASCII kind (`variableByteAscii`, ADR-021 E.4 b):
    /// a walk over every chunk.
    pub fn byte_value_counts(&self) -> (usize, usize) {
        let (mut values, mut ascii) = (0, 0);
        self.each_object(|oop| {
            let h0 = self.heap.header0(oop);
            if h0.completed() && h0.format() == Some(Format::Bytes) {
                values += 1;
                ascii += usize::from(h0.ascii());
            }
        });
        (values, ascii)
    }

    /// The objects of the weak format (kind 4) and the ephemerons (kind 5) of the heap (ADR-023
    /// B.2, D.1, D.6; slice WS-W2.2): a walk over every chunk.
    pub fn weak_counts(&self) -> (usize, usize) {
        let (mut weak, mut ephemerons) = (0, 0);
        self.each_object(|oop| match self.heap.format(oop) {
            Format::Weak => weak += 1,
            Format::Ephemeron => ephemerons += 1,
            _ => {}
        });
        (weak, ephemerons)
    }

    /// Runs `f` over every object of the heap, chunk by chunk in address order.
    fn each_object(&self, mut f: impl FnMut(Oop)) {
        for chunk in self.heap.chunks() {
            let mut i = chunk.start;
            while i < chunk.top {
                let oop = Oop::from_address(self.heap.base() + 8 * i as u64);
                i += self.heap.object_words(oop);
                f(oop);
            }
        }
    }
}

/// The position of the first of `size` keys, sorted in byte order, that is `name`: a binary
/// search for the first key not below `name` (a lower bound), which reads at most ⌈log₂(size +
/// 1)⌉ keys, and one read more to compare that key with `name` — the globals table's lookup
/// ([`ImageView::global_binding`]; slice WS-K94, the size audit's F23; the symbol table is hashed
/// since slice WS-S1, ADR-038 B). `key_at(i)` answers the bytes of key `i`, `None`
/// for a key that is no byte object: then the search answers `None` and its caller scans. `Some(None)` when no key is
/// `name`.
pub(crate) fn sorted_position<'k>(
    size: usize,
    key_at: impl Fn(usize) -> Option<&'k [u8]>,
    name: &[u8],
) -> Option<Option<usize>> {
    let (mut low, mut high) = (0, size);
    while low < high {
        let middle = low + (high - low) / 2;
        if key_at(middle)? < name {
            low = middle + 1;
        } else {
            high = middle;
        }
    }
    if low == size {
        return Some(None);
    }
    Some((key_at(low)? == name).then_some(low))
}

/// The class-table index of a class object (its CLASS_INDEX slot).
pub fn class_index_of(view: &ImageView<'_>, class: Oop) -> Option<ClassIndex> {
    let index = view
        .slot(class, class_object::CLASS_INDEX)?
        .small_integer_value()?;
    ClassIndex::new(u32::try_from(index).ok()?)
}

/// The known classes of `mt-values` in the image's table of well-known classes;
/// `ScaledDecimal`, which has no well-known position, by class: the one class besides the four
/// other numeric ones whose descriptor declares the numeric domain
/// (`KnownClasses::with_scaled_decimal_of`; the administrator's decision D175), whatever global
/// names it. An image with two such classes, or one of another shape, is refused.
pub fn known_classes(view: &ImageView<'_>) -> Result<KnownClasses, InspectError> {
    let index = |name: &str| {
        view.kernel_class(name)
            .and_then(|class| class_index_of(view, class))
            .ok_or_else(|| InspectError::Layout(format!("the image has no class {name}")))
    };
    KnownClasses {
        value_descriptor: index("ValueDescriptor")?,
        array: index("Array")?,
        symbol: index("Symbol")?,
        string: index("String")?,
        byte_array: index("ByteArray")?,
        small_integer: index("SmallInteger")?,
        large_integer: index("LargeInteger")?,
        float: index("Float")?,
        fraction: index("Fraction")?,
        character: index("Character")?,
        scaled_decimal: None,
        literal_array: index("LiteralArray")?,
        undefined_object: index("UndefinedObject")?,
        true_class: index("True")?,
        false_class: index("False")?,
    }
    .with_scaled_decimal_of(view.heap)
    .map_err(|e| InspectError::Layout(e.to_string()))
}

/// The class index of the image's `ScaledDecimal` as [`known_classes`] finds it, if any.
pub fn scaled_decimal_class(view: &ImageView<'_>) -> Option<ClassIndex> {
    known_classes(view).ok()?.scaled_decimal
}

/// The value-domain state persisted as root 0 of a loaded image.
pub fn persisted_values_state(
    view: &ImageView<'_>,
    roots: &[Oop],
) -> Result<ValuesState, InspectError> {
    let root = roots
        .first()
        .ok_or_else(|| InspectError::Layout("the image has no persisted roots".into()))?;
    let bytes = view
        .bytes(*root)
        .ok_or_else(|| InspectError::Layout("persisted root 0 is not a byte object".into()))?;
    Ok(ValuesState::from_bytes(bytes)?)
}

/// Restores the `Values` of a loaded image from its class table and persisted root 0.
pub fn restore_values(heap: &Heap, roots: &[Oop]) -> Result<Values, InspectError> {
    let view = ImageView::new(heap)?;
    let known = known_classes(&view)?;
    let state = persisted_values_state(&view, roots)?;
    Ok(Values::restore(heap, known, state)?)
}

/// A loaded image with its value-semantics state: what the interpreter's host starts from.
pub struct OpenedImage {
    /// The heap at the requested base.
    pub heap: Heap,
    /// The value-semantics state (`mt_values::Values`) restored from persisted root 0.
    pub values: Values,
    /// The builder's header fields.
    pub meta: ImageMeta,
    /// The file header and table of contents.
    pub header: ImageHeader,
    /// The persisted roots, relocated (root 0 is the value-domain state).
    pub roots: Vec<Oop>,
}

impl OpenedImage {
    /// A layout-aware view over the heap.
    pub fn view(&self) -> Result<ImageView<'_>, InspectError> {
        ImageView::new(&self.heap)
    }
}

/// Loads an image from bytes at `base` and restores its values state. An image that does not run on
/// this build is refused ([`check_runnable`]).
pub fn open_image_bytes(bytes: &[u8], base: u64) -> Result<OpenedImage, InspectError> {
    check_runnable(bytes)?;
    let header = read_header(bytes)?;
    let LoadedImage { heap, roots, meta } = Heap::load(bytes, base)?;
    let values = restore_values(&heap, &roots)?;
    Ok(OpenedImage {
        heap,
        values,
        meta,
        header,
        roots,
    })
}

/// Reads an image file and opens it at the heap's default base.
pub fn open_image(path: &Path) -> Result<OpenedImage, InspectError> {
    let bytes = std::fs::read(path).map_err(|e| InspectError::Io {
        path: path.to_path_buf(),
        message: e.to_string(),
    })?;
    open_image_bytes(&bytes, HeapConfig::default().base)
}

/// Loads an image from bytes into a heap made as `config` says — its base, reservation and heap
/// limit (ADR-031 J.2) and on Windows its semispaces' kind (`HeapConfig::zeroed_semispaces`;
/// ADR-027 B.2, the owner's decision D62), `Heap::load_configured` — and restores its values
/// state, as [`open_image_bytes`] does at a base. Every session of `manytalk` opens its image here,
/// so that `run`, `test`, `serve` and `mcp` refuse what [`check_runnable`] refuses in one place.
pub fn open_image_bytes_with(
    bytes: &[u8],
    config: HeapConfig,
) -> Result<OpenedImage, InspectError> {
    check_runnable(bytes)?;
    let header = read_header(bytes)?;
    let LoadedImage { heap, roots, meta } = Heap::load_configured(bytes, config)?;
    let values = restore_values(&heap, &roots)?;
    Ok(OpenedImage {
        heap,
        values,
        meta,
        header,
        roots,
    })
}

/// Reads an image file and opens it into a heap made as `config` says
/// ([`open_image_bytes_with`]): `manytalk`'s sessions pass the runtime options' heap (ADR-027
/// B.2, ADR-031 J.2).
pub fn open_image_with(path: &Path, config: HeapConfig) -> Result<OpenedImage, InspectError> {
    let bytes = std::fs::read(path).map_err(|e| InspectError::Io {
        path: path.to_path_buf(),
        message: e.to_string(),
    })?;
    open_image_bytes_with(&bytes, config)
}

/// One actor of an image's persisted actor table (ADR-017 H; persisted root 1), as `manytalk
/// inspect` prints it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActorSummary {
    /// The actor's name, if it has one.
    pub name: Option<String>,
    /// `accepting` or `terminated`.
    pub state: &'static str,
    /// The mailbox capacity; `None` for an unbounded mailbox.
    pub capacity: Option<i64>,
    /// `reject` or `wait`.
    pub admission: &'static str,
    /// The actor's regions the image carries.
    pub regions: usize,
}

impl fmt::Display for ActorSummary {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.name {
            Some(name) => write!(f, "'{name}'")?,
            None => write!(f, "(unnamed)")?,
        }
        write!(f, " {}, mailbox ", self.state)?;
        match self.capacity {
            Some(capacity) => write!(f, "{capacity} ({})", self.admission)?,
            None => write!(f, "unbounded")?,
        }
        let plural = if self.regions == 1 { "" } else { "s" };
        write!(f, ", {} region{plural}", self.regions)
    }
}

/// The actors of persisted root 1 (empty for an image without one).
pub fn persisted_actors(view: &ImageView<'_>, roots: &[Oop]) -> Vec<ActorSummary> {
    let Some(table) = roots.get(1) else {
        return Vec::new();
    };
    view.slots(*table)
        .into_iter()
        .map(|entry| {
            let int = |index| {
                view.slot(entry, index)
                    .and_then(|v| v.small_integer_value())
            };
            ActorSummary {
                name: view
                    .slot(entry, actor_table_entry::NAME)
                    .and_then(|n| view.text(n)),
                state: match int(actor_table_entry::STATE) {
                    Some(0) => "accepting",
                    Some(2) => "terminated",
                    _ => "unknown",
                },
                capacity: int(actor_table_entry::CAPACITY),
                admission: if int(actor_table_entry::ADMISSION) == Some(1) {
                    "wait"
                } else {
                    "reject"
                },
                regions: view
                    .slot(entry, actor_table_entry::REGION_TAGS)
                    .map_or(0, |tags| view.slots(tags).len()),
            }
        })
        .collect()
}

/// What `manytalk inspect` prints.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImageReport {
    /// What the image runs without an expression.
    pub entry_point: EntryPoint,
    /// The file header.
    pub header: ImageHeader,
    /// Size of the file.
    pub file_bytes: usize,
    /// Class-table records (classes and metaclasses).
    pub class_records: usize,
    /// Class objects in the class table (half of the records in a boot image).
    pub classes: usize,
    /// Methods over every method dictionary.
    pub methods: usize,
    /// Interned symbols.
    pub symbols: usize,
    /// Global bindings.
    pub globals: usize,
    /// Objects in the heap.
    pub objects: usize,
    /// Words of the heap segment's objects.
    pub heap_words: usize,
    /// Completed byte values (Strings, Symbols, ByteArrays, LargeIntegers, …).
    pub byte_values: usize,
    /// Those of them with the ASCII kind (`variableByteAscii`, ADR-021 E.4 b): their bytes all
    /// ASCII, recorded at completion.
    pub ascii_byte_values: usize,
    /// Objects of the weak format, kind 4 (ADR-023 B.2; [`ImageView::weak_counts`]).
    pub weak_objects: usize,
    /// Ephemerons, kind 5 (ADR-023 D.1, D.6; slice WS-W2.2).
    pub ephemerons: usize,
    /// Persisted roots (the value-domain state is the first; the actor table and the authority
    /// marks follow when the image carries actors, ADR-017 H).
    pub persisted_roots: usize,
    /// The idle actors the image carries (persisted root 1).
    pub actors: Vec<ActorSummary>,
    /// Size of the value-domain state root.
    pub value_state_bytes: usize,
    /// The restored value-domain state (`None` when the image carries none or the known
    /// classes are missing).
    pub value_state: Option<ValuesState>,
    /// Class records with a value descriptor.
    pub descriptors: usize,
    /// Classes whose class side is sealed (ADR-014).
    pub sealed_class_sides: usize,
    /// Class-variable bindings over every class.
    pub class_variables: usize,
    /// Class-variable bindings that are sealed; the others are `var` (or the image is pre-boot).
    pub sealed_class_variables: usize,
    /// Global bindings that are sealed.
    pub sealed_globals: usize,
    /// The well-known classes: name and whether the image has it.
    pub well_known: Vec<(&'static str, bool)>,
    /// Whether `Smalltalk` is bound in the special objects.
    pub has_smalltalk: bool,
    /// The distinct primitive names the image's methods declare, sorted.
    pub primitive_names: Vec<String>,
    /// The package records `Smalltalk packages` carries (ADR-021 C.1): name, temporaries policy
    /// and class-variables policy, in load order.
    pub packages: Vec<(String, String, String)>,
    /// ADR-022 B.4's census (slice WS-B8.1; [`ImageView::speculable_census`]): the methods
    /// restricted Level 0's static candidacy summary lets speculate by their bytecode.
    pub speculable_methods: usize,
    /// The methods the census read: every method of every class and metaclass.
    pub census_methods: usize,
}

/// The entry point of an image: what `manytalk run <image>` runs without an expression, `#run` of the
/// project that it was built from (the slot `ENTRY_POINT` of the image's root).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EntryPoint {
    /// The image runs nothing by itself.
    Missing,
    /// The expression it was compiled from.
    Expression(String),
    /// It has one, and was built without sources.
    WithoutSource,
}

impl fmt::Display for EntryPoint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            EntryPoint::Missing => f.write_str("none"),
            EntryPoint::Expression(source) => f.write_str(source),
            EntryPoint::WithoutSource => f.write_str("one without its source"),
        }
    }
}

impl ImageView<'_> {
    /// The image's [`EntryPoint`].
    pub fn entry_point(&self) -> EntryPoint {
        let method = self.special(special_objects::ENTRY_POINT);
        if !method.is_reference() || method == self.nil() {
            return EntryPoint::Missing;
        }
        self.slot(method, mt_bytecode::layout::method::SOURCE)
            .and_then(|source| self.bytes(source))
            .map_or(EntryPoint::WithoutSource, |source| {
                EntryPoint::Expression(String::from_utf8_lossy(source).into_owned())
            })
    }
}

/// The [`EntryPoint`] of the image `bytes`.
pub fn entry_point_of(bytes: &[u8]) -> Result<EntryPoint, InspectError> {
    let LoadedImage { heap, .. } = Heap::load(bytes, INSPECT_BASE)?;
    Ok(ImageView::new(&heap)?.entry_point())
}

impl fmt::Display for ImageReport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let h = &self.header;
        writeln!(f, "format version:   {}", h.format_version)?;
        writeln!(f, "bytecode version: {}", h.meta.bytecode_version)?;
        writeln!(f, "layout version:   {}", h.layout_version())?;
        writeln!(f, "hash salt:        {:#018x}", h.hash_salt)?;
        writeln!(f, "corpus hash:      {}", h.corpus_hash_hex())?;
        writeln!(
            f,
            "flags:            {:#x} ({}sources)",
            h.meta.flags,
            if h.has_sources() { "with " } else { "no " }
        )?;
        writeln!(
            f,
            "boot:             {}",
            if h.booted() { "done" } else { "not run" }
        )?;
        let entry = self.entry_point.to_string();
        let mut lines = entry.trim().lines();
        writeln!(
            f,
            "entry point:      {}{}",
            lines.next().unwrap_or_default(),
            if lines.next().is_some() { " …" } else { "" }
        )?;
        writeln!(f, "file size:        {} bytes", self.file_bytes)?;
        for s in &h.segments {
            writeln!(
                f,
                "segment {} ({}): offset {}, {} bytes",
                s.kind,
                s.kind_name(),
                s.offset,
                s.length
            )?;
        }
        writeln!(
            f,
            "classes:          {} ({} class-table records)",
            self.classes, self.class_records
        )?;
        writeln!(f, "methods:          {}", self.methods)?;
        writeln!(f, "symbols:          {}", self.symbols)?;
        writeln!(f, "globals:          {}", self.globals)?;
        writeln!(
            f,
            "objects:          {} in {} heap words",
            self.objects, self.heap_words
        )?;
        writeln!(
            f,
            "byte values:      {} completed, {} of the ASCII kind",
            self.byte_values, self.ascii_byte_values
        )?;
        writeln!(
            f,
            // ADR-023 B.2.
            "weak objects:     {} of kind 4 (weak), {} of kind 5 (ephemerons)",
            self.weak_objects, self.ephemerons
        )?;
        writeln!(
            f,
            "persisted roots:  {} (value-domain state {} bytes)",
            self.persisted_roots, self.value_state_bytes
        )?;
        match &self.value_state {
            Some(state) => writeln!(f, "value domains:    next nominal id {}", state.next_domain)?,
            None => writeln!(f, "value domains:    state absent or not restorable")?,
        }
        writeln!(f, "actors:           {}", self.actors.len())?;
        for actor in &self.actors {
            writeln!(f, "  {actor}")?;
        }
        writeln!(f, "descriptors:      {}", self.descriptors)?;
        writeln!(
            f,
            // ADR-014.
            "sealed:           {} of {} class sides, {} of {} class variables, {} of {} globals",
            self.sealed_class_sides,
            self.classes,
            self.sealed_class_variables,
            self.class_variables,
            self.sealed_globals,
            self.globals
        )?;
        writeln!(f, "primitives used:  {}", self.primitive_names.len())?;
        let classic: Vec<&str> = self
            .packages
            .iter()
            .filter(|(_, temporaries, class_variables)| {
                temporaries != "immutable" || class_variables != "immutable"
            })
            .map(|(name, _, _)| name.as_str())
            .collect();
        writeln!(
            f,
            // ADR-021 C.1.
            "packages:         {} ({} under a #classic policy{}{})",
            self.packages.len(),
            classic.len(),
            if classic.is_empty() { "" } else { ": " },
            classic.join(", ")
        )?;
        writeln!(
            f,
            "Smalltalk:        {}",
            if self.has_smalltalk { "bound" } else { "nil" }
        )?;
        let found: Vec<&str> = self
            .well_known
            .iter()
            .filter(|(_, present)| *present)
            .map(|(name, _)| *name)
            .collect();
        let missing: Vec<&str> = self
            .well_known
            .iter()
            .filter(|(_, present)| !*present)
            .map(|(name, _)| *name)
            .collect();
        writeln!(
            f,
            "well-known classes: {} of {} present",
            found.len(),
            self.well_known.len()
        )?;
        writeln!(f, "  present: {}", found.join(" "))?;
        if !missing.is_empty() {
            writeln!(f, "  missing: {}", missing.join(" "))?;
        }
        Ok(())
    }
}

/// Loads an image (at [`INSPECT_BASE`]) and describes it.
pub fn inspect_image(bytes: &[u8]) -> Result<ImageReport, InspectError> {
    let header = read_header(bytes)?;
    let LoadedImage { heap, roots, .. } = Heap::load(bytes, INSPECT_BASE)?;
    let view = ImageView::new(&heap)?;
    let class_table = view.class_table();
    let well_known = well_known_classes::NAMES
        .iter()
        .enumerate()
        .map(|(i, name)| (*name, view.well_known(i) != view.nil()))
        .collect();
    let value_state_bytes = roots
        .first()
        .and_then(|r| view.bytes(*r))
        .map_or(0, <[u8]>::len);
    let value_state = restore_values(&heap, &roots).ok().map(|v| v.state());
    let descriptors = heap
        .classes()
        .iter()
        .filter(|(_, r)| r.descriptor.is_some())
        .count();
    let classes: Vec<Oop> = class_table
        .iter()
        .copied()
        .filter(|c| {
            view.slot(*c, class_object::THIS_CLASS)
                .is_some_and(|t| t == view.nil())
        })
        .collect();
    let class_variables: Vec<Oop> = classes
        .iter()
        .flat_map(|c| view.class_variable_bindings(*c))
        .collect();
    let globals = view.global_names();
    let (byte_values, ascii_byte_values) = view.byte_value_counts();
    let (weak_objects, ephemerons) = view.weak_counts();
    let (speculable_methods, census_methods) = view.speculable_census();
    Ok(ImageReport {
        file_bytes: bytes.len(),
        class_records: heap.classes().len(),
        classes: classes.len(),
        sealed_class_sides: classes
            .iter()
            .filter(|c| view.class_side_sealed(**c))
            .count(),
        class_variables: class_variables.len(),
        sealed_class_variables: class_variables
            .iter()
            .filter(|b| view.is_sealed_binding(**b))
            .count(),
        sealed_globals: view
            .global_bindings()
            .into_iter()
            .filter(|b| view.is_sealed_binding(*b))
            .count(),
        methods: view.method_count(),
        symbols: view.symbols().len(),
        globals: globals.len(),
        objects: view.object_count(),
        heap_words: heap.used_words(),
        byte_values,
        ascii_byte_values,
        weak_objects,
        ephemerons,
        persisted_roots: roots.len(),
        actors: persisted_actors(&view, &roots),
        value_state_bytes,
        value_state,
        descriptors,
        well_known,
        has_smalltalk: view.special(special_objects::SMALLTALK) != view.nil(),
        primitive_names: view.primitive_names().into_iter().collect(),
        packages: view.packages(),
        speculable_methods,
        census_methods,
        entry_point: view.entry_point(),
        header,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The size audit's F23 (slice WS-K94): the globals table's lookup
    /// reads at most ⌈log₂(S + 1)⌉ + 1 keys of a table of S, for every key, for a name between
    /// two keys and for one before or after them all — so a table twice as large costs one read
    /// more, where the scan it replaced read twice as many (S for an absent name). Two tables of
    /// S and 2S keys compared, counted through the key reads themselves.
    #[test]
    fn a_sorted_tables_lookup_reads_logarithmically_many_keys() {
        let reads_at = |size: usize| {
            let keys: Vec<Vec<u8>> = (0..size)
                .map(|i| format!("key{:07}", i * 2 + 1).into_bytes())
                .collect();
            let reads = std::cell::Cell::new(0usize);
            let key_at = |i: usize| {
                reads.set(reads.get() + 1);
                Some(keys[i].as_slice())
            };
            let mut most = 0;
            let mut lookup = |name: &[u8], expected: Option<usize>| {
                reads.set(0);
                assert_eq!(sorted_position(size, key_at, name), Some(expected));
                most = most.max(reads.get());
            };
            for (i, key) in keys.iter().enumerate() {
                lookup(key, Some(i));
                lookup(format!("key{:07}", i * 2).as_bytes(), None);
            }
            lookup(b"a", None);
            lookup(b"zzz", None);
            lookup(b"", None);
            most
        };
        for size in [1usize, 2, 3, 1_000, 2_000, 4_096, 8_192] {
            let bound = (usize::BITS - size.leading_zeros()) as usize + 1;
            assert!(
                reads_at(size) <= bound,
                "{size} keys: {} reads, at most {bound}",
                reads_at(size)
            );
        }
        assert!(reads_at(2_000) <= reads_at(1_000) + 1);
        assert!(reads_at(8_192) <= reads_at(4_096) + 1);
        // An empty table reads nothing; a key that is no byte object leaves the search to the
        // caller's scan.
        assert_eq!(sorted_position(0, |_| None, b"x"), Some(None));
        assert_eq!(sorted_position(3, |_| None, b"x"), None);
    }

    #[test]
    fn header_reader_rejects_garbage() {
        assert_eq!(read_header(b"short"), Err(ImageError::Truncated));
        let mut bytes = vec![0u8; 80];
        bytes[..8].copy_from_slice(b"NOTIMAGE");
        assert_eq!(read_header(&bytes), Err(ImageError::BadMagic));
        bytes[..8].copy_from_slice(&MAGIC);
        bytes[8..16].copy_from_slice(&99u64.to_le_bytes());
        assert_eq!(read_header(&bytes), Err(ImageError::UnsupportedVersion(99)));
        bytes[8..16].copy_from_slice(&mt_heap::FORMAT_VERSION.to_le_bytes());
        bytes[72..80].copy_from_slice(&1000u64.to_le_bytes());
        assert_eq!(
            read_header(&bytes),
            Err(ImageError::Corrupt("segment count"))
        );
        bytes[72..80].copy_from_slice(&1u64.to_le_bytes());
        assert_eq!(read_header(&bytes), Err(ImageError::Truncated));
        bytes.extend_from_slice(&2u64.to_le_bytes());
        bytes.extend_from_slice(&104u64.to_le_bytes());
        bytes.extend_from_slice(&0u64.to_le_bytes());
        let header = read_header(&bytes).unwrap();
        assert_eq!(header.segments.len(), 1);
        assert_eq!(header.segments[0].kind_name(), "heap");
        assert_eq!(
            Segment {
                kind: 9,
                offset: 0,
                length: 0
            }
            .kind_name(),
            "unknown"
        );
        assert_eq!(header.layout_version(), 0);
        // Read, and not opened to run.
        let refused = open_image_bytes(&bytes, INSPECT_BASE).err();
        assert_eq!(refused, Some(InspectError::RuntimeLayout(0)));
        assert_eq!(
            refused.unwrap().to_string(),
            format!(
                "unsupported runtime layout version 0: this ManyTalk has runtime layout \
                 {RUNTIME_LAYOUT_VERSION}; rebuild it with `manytalk build` (or `build --project`)"
            )
        );
        assert!(!header.has_sources());
        assert_eq!(header.corpus_hash_hex(), "0".repeat(64));
        assert_eq!(
            InspectError::from(ImageError::BadMagic).to_string(),
            "not a ManyTalk image"
        );
        assert_eq!(
            InspectError::Layout("x".into()).to_string(),
            "unexpected image layout: x"
        );
        assert_eq!(
            InspectError::from(StateError::BadLength(3)).to_string(),
            "value-domain state: values state has 3 bytes"
        );
        assert_eq!(
            InspectError::Io {
                path: PathBuf::from("x"),
                message: "gone".into()
            }
            .to_string(),
            "cannot read x: gone"
        );
        assert!(matches!(
            open_image(Path::new("/nonexistent/x.mtimage")),
            Err(InspectError::Io { .. })
        ));
    }
}
