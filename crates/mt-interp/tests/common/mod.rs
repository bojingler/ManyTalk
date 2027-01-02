//! A hand-built mini image for interpreter tests: class records and class objects, method
//! dictionaries, symbol and globals tables, the special-objects array, and a lowering of
//! hand-assembled `mt_bytecode::CompiledMethod`s following `mt_bytecode::layout` and
//! `mt_core::layout`. Every method is verified before it is lowered.
#![allow(dead_code)]

use std::collections::BTreeMap;

use mt_bytecode::layout::{block as blk, method as mth};
use mt_bytecode::{
    CaptureEntry, CaptureManifest, CompiledBlock, CompiledMethod, HomeDescriptor, Instruction,
    Literal, PragmaDecl, PrimitiveDecl, SourceSpan, TempDecl, TempKind, VerifyOptions,
    verify_method_with,
};
use mt_core::layout::{
    IMAGE_SHARED_TAG, class_object, global_binding, globals_table, method_dictionary,
    special_objects, symbol_table, well_known_classes,
};
use mt_core::{Branch, ClassIndex, Format, Oop, Tag, WorkerId};
use mt_heap::method_dictionary::{Inserted, MethodDictionary};
use mt_heap::{AllocRequest, ClassRecord, Heap, HeapConfig, ImmediateClasses, RootSet};
use mt_interp::{CompileRequest, Host, HostError, Interpreter, Step, StubValues, ValueSemantics};
use mt_process::Process;
use std::sync::{Arc, Mutex};

/// A host whose transcript the test can read while the interpreter owns the host.
pub struct TestHost {
    pub transcript: Arc<Mutex<Vec<u8>>>,
}

impl Host for TestHost {
    fn transcript_write(&mut self, bytes: &[u8]) {
        self.transcript.lock().unwrap().extend_from_slice(bytes);
    }

    fn compile_and_install(
        &mut self,
        _heap: &mut Heap,
        _roots: &mut dyn mt_heap::Roots,
        _source: &str,
        _request: CompileRequest,
    ) -> Result<Oop, HostError> {
        Err(HostError::Unsupported)
    }

    fn net_operation(
        &mut self,
        _heap: &mut Heap,
        _roots: &mut dyn mt_heap::Roots,
        _op: &str,
        _args: &[Oop],
    ) -> Result<Oop, HostError> {
        Err(HostError::Unsupported)
    }
}

/// A root-set handle: stays valid across collections while the world is being built, and is
/// moved into the interpreter's pinned roots afterwards.
pub type Handle = usize;

/// The outcome of [`World::run`].
pub struct Run {
    pub step: Step,
    pub process: Process,
    pub receiver: Handle,
}

const DICT_ENTRIES: usize = 48;

/// A class of the mini image.
#[derive(Clone, Copy, Debug)]
pub struct ClassInfo {
    pub class: Handle,
    pub metaclass: Handle,
    pub index: ClassIndex,
    pub meta_index: ClassIndex,
    pub instance_size: u32,
}

/// Class definition: name, superclass, own named slots, format, branch, kind.
pub struct ClassDef {
    pub name: &'static str,
    pub superclass: Option<&'static str>,
    pub own_slots: &'static [&'static str],
    pub format: Format,
    pub branch: Branch,
    pub kind: i64,
    pub immediate: bool,
    /// Class-instance variables (slots of the class object from `class_object::SLOT_COUNT`).
    pub class_slots: &'static [&'static str],
}

const fn id(
    name: &'static str,
    superclass: &'static str,
    own_slots: &'static [&'static str],
) -> ClassDef {
    ClassDef {
        name,
        superclass: Some(superclass),
        own_slots,
        format: Format::Pointers,
        branch: Branch::Identity,
        kind: class_object::KIND_IDENTITY,
        immediate: false,
        class_slots: &[],
    }
}

const fn value(
    name: &'static str,
    superclass: &'static str,
    own_slots: &'static [&'static str],
    format: Format,
) -> ClassDef {
    ClassDef {
        name,
        superclass: Some(superclass),
        own_slots,
        format,
        branch: Branch::Value,
        kind: class_object::KIND_VALUE,
        immediate: false,
        class_slots: &[],
    }
}

const fn runtime(
    name: &'static str,
    superclass: &'static str,
    slots: usize,
    format: Format,
) -> ClassDef {
    const NAMES: [&str; 16] = [
        "r0", "r1", "r2", "r3", "r4", "r5", "r6", "r7", "r8", "r9", "r10", "r11", "r12", "r13",
        "r14", "r15",
    ];
    ClassDef {
        name,
        superclass: Some(superclass),
        own_slots: NAMES.split_at(slots).0,
        format,
        branch: Branch::Identity,
        kind: class_object::KIND_IDENTITY,
        immediate: false,
        class_slots: &[],
    }
}

/// The classes of the mini image, superclasses first.
pub const CLASSES: &[ClassDef] = &[
    ClassDef {
        name: "Object",
        superclass: None,
        own_slots: &[],
        format: Format::Pointers,
        branch: Branch::Identity,
        kind: class_object::KIND_ABSTRACT,
        immediate: false,
        class_slots: &[],
    },
    id("Behavior", "Object", &[]),
    id("ClassDescription", "Behavior", &[]),
    id("Class", "ClassDescription", &[]),
    runtime(
        "Metaclass",
        "ClassDescription",
        class_object::SLOT_COUNT,
        Format::Pointers,
    ),
    id("UndefinedObject", "Object", &[]),
    id("Boolean", "Object", &[]),
    id("True", "Boolean", &[]),
    id("False", "Boolean", &[]),
    id("Integer", "Object", &[]),
    ClassDef {
        name: "SmallInteger",
        superclass: Some("Integer"),
        own_slots: &[],
        format: Format::Pointers,
        branch: Branch::Value,
        kind: class_object::KIND_VALUE,
        immediate: true,
        class_slots: &[],
    },
    value("LargeInteger", "Integer", &[], Format::Bytes),
    value("Float", "Object", &[], Format::Words),
    value(
        "Fraction",
        "Object",
        &["numerator", "denominator"],
        Format::Pointers,
    ),
    ClassDef {
        name: "Character",
        superclass: Some("Object"),
        own_slots: &[],
        format: Format::Pointers,
        branch: Branch::Value,
        kind: class_object::KIND_VALUE,
        immediate: true,
        class_slots: &[],
    },
    value("String", "Object", &[], Format::Bytes),
    value("Symbol", "String", &[], Format::Bytes),
    value("ByteArray", "Object", &[], Format::Bytes),
    value("LiteralArray", "Object", &[], Format::Pointers),
    id("Array", "Object", &[]),
    runtime("BlockClosure", "Object", 3, Format::Pointers),
    runtime("Context", "Object", 5, Format::Pointers),
    runtime("VariableEnvironment", "Object", 8, Format::Pointers),
    runtime("CompiledMethod", "Object", 10, Format::CompiledCode),
    runtime("CompiledBlock", "Object", 10, Format::CompiledCode),
    runtime("Process", "Object", 2, Format::Pointers),
    id("Message", "Object", &["selector", "arguments"]),
    runtime("SafeCallable", "Object", 4, Format::Pointers),
    id("CaptureManifest", "Object", &["a", "b", "c", "d", "e", "f"]),
    id("ValueDescriptor", "Object", &[]),
    id("OwnedRegion", "Object", &["descriptor", "control"]),
    id("RegionControl", "Object", &[]),
    id("RegionDescriptor", "Object", &["regionId"]),
    id(
        "FootprintDescriptor",
        "Object",
        &["kind", "region", "target", "first", "length", "parts"],
    ),
    id("AllocationDomain", "Object", &[]),
    ClassDef {
        name: "ByteBuffer",
        superclass: Some("Object"),
        own_slots: &[],
        format: Format::Bytes,
        branch: Branch::Identity,
        kind: class_object::KIND_IDENTITY,
        immediate: false,
        class_slots: &[],
    },
    id(
        "StringBuilder",
        "Object",
        &["buffer", "byteCount", "characterCount"],
    ),
    id("ValueClass", "Object", &[]),
    id("Exception", "Object", &["messageText", "signalContext"]),
    id("Error", "Exception", &[]),
    id("Notification", "Exception", &[]),
    id("MessageNotUnderstood", "Error", &["message", "receiver"]),
    id("CannotReturn", "Error", &[]),
    id("ZeroDivide", "Error", &["dividend"]),
    id("OwnershipError", "Error", &[]),
    id("BoundaryViolation", "Error", &[]),
    id("ImmutableError", "Error", &[]),
    id("SubscriptOutOfBounds", "Error", &["index"]),
    id("ProtectedSemanticsError", "Error", &[]),
    id("InvalidCapture", "Error", &[]),
    id("InvalidFootprint", "Error", &[]),
    id("RegionSealed", "Error", &[]),
    id("ValueConstructionError", "Error", &[]),
    id("InvalidDeclaration", "Error", &[]),
    id("ProcessorScheduler", "Object", &[]),
    id("TranscriptStream", "Object", &[]),
    id("DynamicBinding", "Object", &["default"]),
    id("IdentityDictionary", "Object", &["keys", "values", "size"]),
    value("Association", "Object", &["key", "value"], Format::Pointers),
    value("Pt", "Object", &["x", "y"], Format::Pointers),
    id("TestObject", "Object", &["x", "y"]),
    id("TestSub", "TestObject", &[]),
    ClassDef {
        name: "Script",
        superclass: Some("Object"),
        own_slots: &["log", "count"],
        format: Format::Pointers,
        branch: Branch::Identity,
        kind: class_object::KIND_IDENTITY,
        immediate: false,
        class_slots: &["Registry"],
    },
    // A second root, outside `Object`'s tree: a class whose lookup is its own dictionary alone,
    // the test analogue of a remote stand-in's (slice WS-K93, the administrator's decision D190;
    // `tests/interp.rs`' identity tests).
    ClassDef {
        name: "Confined",
        superclass: None,
        own_slots: &[],
        format: Format::Pointers,
        branch: Branch::Identity,
        kind: class_object::KIND_IDENTITY,
        immediate: false,
        class_slots: &[],
    },
];

/// The mini image under construction, then the running world.
pub struct World {
    pub heap: Heap,
    roots: RootSet,
    pub classes: BTreeMap<&'static str, ClassInfo>,
    symbols: BTreeMap<String, Handle>,
    globals: BTreeMap<String, Handle>,
    nil: Handle,
    true_: Handle,
    false_: Handle,
    symbol_table: Handle,
    globals_table: Handle,
    special: Handle,
    pub interp: Option<Interpreter>,
    pub transcript: Arc<Mutex<Vec<u8>>>,
}

fn small(v: i64) -> Oop {
    Oop::small_integer(v).expect("fits")
}

/// The OREC of a fresh binding: `Unlocked(0)` (layout version 7; ADR-019 A.2).
fn unlocked_orec() -> Oop {
    small(global_binding::OREC_UNLOCKED_ZERO)
}

/// The SmallIntegers of a log.
pub fn ints(log: &[Oop]) -> Vec<i64> {
    log.iter()
        .map(|o| {
            o.small_integer_value()
                .unwrap_or_else(|| panic!("not an integer: {o:?}"))
        })
        .collect()
}

impl World {
    /// Builds the mini image with every class of [`CLASSES`] and the kernel methods.
    pub fn new() -> World {
        let heap = Heap::new(HeapConfig {
            initial_words: 1 << 16,
            max_words: 1 << 24,
            ..HeapConfig::default()
        });
        let mut w = World {
            heap,
            roots: RootSet::new(),
            classes: BTreeMap::new(),
            symbols: BTreeMap::new(),
            globals: BTreeMap::new(),
            nil: 0,
            true_: 0,
            false_: 0,
            symbol_table: 0,
            globals_table: 0,
            special: 0,
            interp: None,
            transcript: Arc::new(Mutex::new(Vec::new())),
        };
        w.build_classes();
        w.build_tables();
        crate::common::kernel::install_kernel(&mut w);
        w
    }

    /// The oop behind a handle (re-read at every use: collections move objects).
    pub fn oop(&self, h: Handle) -> Oop {
        match &self.interp {
            None => self.roots[h],
            Some(i) => i.pinned_roots()[h],
        }
    }

    /// The oop behind a handle, before or after `finish`.
    fn roots_oop(&self, h: Handle) -> Oop {
        self.oop(h)
    }

    /// Registers an oop as a handle.
    pub fn hold_oop(&mut self, oop: Oop) -> Handle {
        self.hold(oop)
    }

    fn hold(&mut self, oop: Oop) -> Handle {
        match self.interp.as_mut() {
            None => {
                self.roots.push(oop);
                self.roots.len() - 1
            }
            Some(i) => {
                i.pinned().push(oop);
                i.pinned().len() - 1
            }
        }
    }

    fn alloc(&mut self, request: AllocRequest) -> Handle {
        let oop = match self.interp.as_mut() {
            None => self.heap.alloc(WorkerId(0), &mut self.roots, request),
            Some(i) => self.heap.alloc(WorkerId(0), i, request),
        }
        .expect("allocation");
        self.hold(oop)
    }

    fn set(&mut self, object: Handle, slot: usize, value: Oop) {
        let o = self.oop(object);
        self.heap.set_slot(o, slot, value);
    }

    fn set_h(&mut self, object: Handle, slot: usize, value: Handle) {
        let v = self.oop(value);
        self.set(object, slot, v);
    }

    fn array_class(&self) -> ClassIndex {
        self.classes["Array"].index
    }

    /// A runtime-protected pointer object of the Array class.
    fn table(&mut self, len: usize) -> Handle {
        let class = self.array_class();
        self.alloc(AllocRequest::pointers(class, len).with_tag(Tag::RUNTIME))
    }

    fn build_classes(&mut self) {
        // Reserve class records in order, class then metaclass, so indices are known before
        // any object exists.
        let mut records: Vec<(usize, ClassIndex, ClassIndex)> = Vec::new();
        for (i, def) in CLASSES.iter().enumerate() {
            let instance_size = Self::total_slots(def);
            let superclass = def
                .superclass
                .map(|s| records[CLASSES.iter().position(|d| d.name == s).unwrap()].1);
            let record = ClassRecord {
                name_symbol: Oop::NULL,
                class_object: Oop::NULL,
                format: def.format,
                branch: def.branch,
                instance_size,
                superclass,
                descriptor: None,
            };
            let index = self.heap.classes_mut().define(record).unwrap();
            let meta = ClassRecord {
                name_symbol: Oop::NULL,
                class_object: Oop::NULL,
                format: Format::Pointers,
                branch: Branch::Identity,
                instance_size: (class_object::SLOT_COUNT + def.class_slots.len()) as u32,
                superclass: None,
                descriptor: None,
            };
            let meta_index = self.heap.classes_mut().define(meta).unwrap();
            records.push((i, index, meta_index));
        }
        let find = |name: &str| records[CLASSES.iter().position(|d| d.name == name).unwrap()];
        self.heap.classes_mut().set_immediates(ImmediateClasses {
            small_integer: Some(find("SmallInteger").1),
            character: Some(find("Character").1),
            small_float: Some(find("Float").1),
        });
        // nil, true, false first: nil is the fill word of every later pointer object.
        let nil =
            self.alloc(AllocRequest::pointers(find("UndefinedObject").1, 0).with_tag(Tag::VALUE));
        self.heap.set_nil(self.oop(nil));
        self.nil = nil;
        self.true_ = self.alloc(AllocRequest::pointers(find("True").1, 0).with_tag(Tag::VALUE));
        self.false_ = self.alloc(AllocRequest::pointers(find("False").1, 0).with_tag(Tag::VALUE));
        let metaclass_index = find("Metaclass").1;
        for (i, def) in CLASSES.iter().enumerate() {
            let (_, index, meta_index) = records[i];
            let class = self.alloc(
                AllocRequest::pointers(
                    meta_index,
                    class_object::SLOT_COUNT + def.class_slots.len(),
                )
                .with_tag(Tag::RUNTIME),
            );
            let metaclass = self.alloc(
                AllocRequest::pointers(metaclass_index, class_object::SLOT_COUNT)
                    .with_tag(Tag::RUNTIME),
            );
            self.classes.insert(
                def.name,
                ClassInfo {
                    class,
                    metaclass,
                    index,
                    meta_index,
                    instance_size: Self::total_slots(def),
                },
            );
        }
        // Fill class objects.
        for def in CLASSES {
            let info = self.classes[def.name];
            let name = self.intern(def.name);
            self.set_h(info.class, class_object::NAME, name);
            self.set(
                info.class,
                class_object::FORMAT,
                small(class_object::encode(def.format, Self::total_slots(def))),
            );
            self.set(
                info.class,
                class_object::CLASS_INDEX,
                small(i64::from(info.index.get())),
            );
            self.set(info.class, class_object::KIND, small(def.kind));
            let ivars = self.table(def.own_slots.len());
            for (k, slot) in def.own_slots.iter().enumerate() {
                let s = self.intern(slot);
                self.set_h(ivars, k, s);
            }
            self.set_h(info.class, class_object::INSTANCE_VARIABLE_NAMES, ivars);
            let md = self.new_method_dictionary();
            self.set_h(info.class, class_object::METHOD_DICTIONARY, md);
            let meta_md = self.new_method_dictionary();
            self.set_h(info.metaclass, class_object::METHOD_DICTIONARY, meta_md);
            self.set(
                info.metaclass,
                class_object::CLASS_INDEX,
                small(i64::from(info.meta_index.get())),
            );
            self.set(
                info.metaclass,
                class_object::KIND,
                small(class_object::KIND_IDENTITY),
            );
            self.set(
                info.metaclass,
                class_object::FORMAT,
                small(class_object::encode(
                    Format::Pointers,
                    (class_object::SLOT_COUNT + def.class_slots.len()) as u32,
                )),
            );
            self.set_h(info.metaclass, class_object::THIS_CLASS, info.class);
            match def.superclass {
                Some(s) => {
                    let sup = self.classes[s];
                    self.set_h(info.class, class_object::SUPERCLASS, sup.class);
                    self.set_h(info.metaclass, class_object::SUPERCLASS, sup.metaclass);
                }
                None => {
                    let class_class = self.classes["Class"].class;
                    self.set_h(info.metaclass, class_object::SUPERCLASS, class_class);
                }
            }
            let class_oop = self.oop(info.class);
            let name_oop = self.oop(name);
            let meta_oop = self.oop(info.metaclass);
            let mut record = self.heap.classes().get(info.index).unwrap();
            record.class_object = class_oop;
            record.name_symbol = name_oop;
            self.heap.classes_mut().set(info.index, record).unwrap();
            let mut meta_record = self.heap.classes().get(info.meta_index).unwrap();
            meta_record.class_object = meta_oop;
            meta_record.name_symbol = name_oop;
            self.heap
                .classes_mut()
                .set(info.meta_index, meta_record)
                .unwrap();
        }
    }

    fn total_slots(def: &ClassDef) -> u32 {
        let mut n = def.own_slots.len() as u32;
        let mut sup = def.superclass;
        while let Some(s) = sup {
            let d = CLASSES.iter().find(|d| d.name == s).unwrap();
            n += d.own_slots.len() as u32;
            sup = d.superclass;
        }
        n
    }

    fn new_method_dictionary(&mut self) -> Handle {
        let md = self.table(method_dictionary::SLOT_COUNT);
        let capacity = mt_heap::method_dictionary::capacity_for(DICT_ENTRIES);
        let selectors = self.table(capacity);
        let methods = self.table(capacity);
        self.set_h(md, method_dictionary::SELECTORS, selectors);
        self.set_h(md, method_dictionary::METHODS, methods);
        self.set(md, method_dictionary::SIZE, small(0));
        md
    }

    fn build_tables(&mut self) {
        // Symbol table: the Symbols interned so far register below, once the image root names it.
        // 4096 slots: at most half of them ever hold a Symbol (ADR-038 B).
        let table = self.table(symbol_table::SLOT_COUNT);
        let symbols = self.table(4096);
        self.set_h(table, symbol_table::SYMBOLS, symbols);
        self.set(table, symbol_table::SIZE, small(0));
        self.set(table, symbol_table::TOMBSTONES, small(0));
        let existing: Vec<Handle> = self.symbols.values().copied().collect();
        let globals = self.table(globals_table::SLOT_COUNT);
        let keys = self.table(256);
        let bindings = self.table(256);
        self.set_h(globals, globals_table::KEYS, keys);
        self.set_h(globals, globals_table::BINDINGS, bindings);
        self.set(globals, globals_table::SIZE, small(0));
        self.globals_table = globals;
        let special = self.table(special_objects::COUNT);
        self.special = special;
        self.set_h(special, special_objects::NIL, self.nil);
        self.set_h(special, special_objects::TRUE, self.true_);
        self.set_h(special, special_objects::FALSE, self.false_);
        self.set_h(special, special_objects::SYMBOL_TABLE, table);
        let root = self.oop(special);
        self.heap.set_image_root(root);
        self.symbol_table = table;
        for h in existing {
            self.register_symbol(h);
        }
        self.set_h(special, special_objects::GLOBALS, self.globals_table);
        let count = self.heap.classes().len();
        let class_table = self.table(count);
        for info in self.classes.values().copied().collect::<Vec<_>>() {
            self.set_h(class_table, info.index.get() as usize, info.class);
            self.set_h(class_table, info.meta_index.get() as usize, info.metaclass);
        }
        self.set_h(special, special_objects::CLASS_TABLE, class_table);
        let specials = self.table(14);
        for (i, s) in mt_bytecode::SpecialSelector::ALL.iter().enumerate() {
            let sym = self.intern(s.selector());
            self.set_h(specials, i, sym);
        }
        self.set_h(special, special_objects::SPECIAL_SELECTORS, specials);
        let known = self.table(well_known_classes::COUNT);
        for (i, name) in well_known_classes::NAMES.iter().enumerate() {
            if let Some(info) = self.classes.get(name).copied() {
                self.set_h(known, i, info.class);
            }
        }
        self.set_h(special, special_objects::WELL_KNOWN_CLASSES, known);
        for def in CLASSES {
            let class = self.classes[def.name].class;
            self.define_global(def.name, class);
        }
        for s in [
            "doesNotUnderstand:",
            "handles:",
            "mustBeBoolean",
            "signal",
            "value",
            "value:",
            "new:",
            "at:put:",
        ] {
            self.intern(s);
        }
    }

    /// Inserts the Symbol `h` into the symbol table, as the runtime inserts one
    /// (`mt_heap::symbols`; ADR-038 B).
    fn register_symbol(&mut self, h: Handle) {
        let symbol = self.oop(h);
        assert_eq!(
            self.heap.insert_symbol(symbol, None),
            Ok(mt_heap::symbols::Insertion::Interned(symbol)),
            "the symbol table is full or holds the spelling"
        );
    }

    /// Interns a Symbol.
    pub fn intern(&mut self, name: &str) -> Handle {
        if let Some(&h) = self.symbols.get(name) {
            return h;
        }
        let h = self.byte_value("Symbol", name.as_bytes());
        self.symbols.insert(name.to_string(), h);
        if self.symbol_table != 0 {
            self.register_symbol(h);
        }
        h
    }

    /// A completed byte value of `class` (String, Symbol, ByteArray).
    pub fn byte_value(&mut self, class: &str, bytes: &[u8]) -> Handle {
        let index = self.classes[class].index;
        let h = self.alloc(
            AllocRequest::bytes(index, bytes.len())
                .in_branch(Branch::Value)
                .with_tag(Tag(IMAGE_SHARED_TAG)),
        );
        let oop = self.oop(h);
        self.heap.set_bytes(oop, bytes);
        StubValues.complete_bytes(&mut self.heap, oop).unwrap();
        h
    }

    /// A String value.
    pub fn string(&mut self, text: &str) -> Handle {
        self.byte_value("String", text.as_bytes())
    }

    /// Binds (or rebinds) the global `name`.
    pub fn define_global(&mut self, name: &str, value: Handle) -> Handle {
        let binding = self.global_binding(name);
        self.set_h(binding, global_binding::VALUE, value);
        binding
    }

    /// The binding object of global `name`, created (with `nil`) when missing.
    pub fn global_binding(&mut self, name: &str) -> Handle {
        if let Some(&b) = self.globals.get(name) {
            return b;
        }
        let class = self.array_class();
        let binding = self.alloc(
            AllocRequest::pointers(class, global_binding::SLOT_COUNT)
                .with_tag(Tag(IMAGE_SHARED_TAG)),
        );
        let key = self.intern(name);
        self.set_h(binding, global_binding::KEY, key);
        // The inline orec starts Unlocked(0) (layout version 7; ADR-019 A.2).
        self.set(binding, global_binding::OREC, unlocked_orec());
        let table = self.globals_table;
        let keys = self.heap.slot(self.oop(table), globals_table::KEYS);
        let bindings = self.heap.slot(self.oop(table), globals_table::BINDINGS);
        let size = self
            .heap
            .slot(self.oop(table), globals_table::SIZE)
            .small_integer_value()
            .unwrap() as usize;
        assert!(size < self.heap.len(keys), "globals table full");
        // At its sorted place, by name in byte order, as the image builder and the runtime's
        // insertion keep the table (the lookups search it; slice WS-K76).
        let at = (0..size)
            .find(|&i| self.heap.bytes(self.heap.slot(keys, i)) > name.as_bytes())
            .unwrap_or(size);
        for i in (at..size).rev() {
            let (k, b) = (self.heap.slot(keys, i), self.heap.slot(bindings, i));
            self.heap.set_slot(keys, i + 1, k);
            self.heap.set_slot(bindings, i + 1, b);
        }
        self.heap.set_slot(keys, at, self.oop(key));
        self.heap.set_slot(bindings, at, self.oop(binding));
        self.set(table, globals_table::SIZE, small(size as i64 + 1));
        self.globals.insert(name.to_string(), binding);
        binding
    }

    /// A fresh identity instance of `class` tagged with the image-shared tag (so every process
    /// may use it), with `indexed` extra slots.
    pub fn instance(&mut self, class: &str, indexed: usize) -> Handle {
        let info = self.classes[class];
        let def = CLASSES.iter().find(|d| d.name == class).unwrap();
        self.alloc(
            AllocRequest::new(
                info.index,
                def.format,
                info.instance_size as usize + indexed,
            )
            .in_branch(def.branch)
            .with_tag(Tag(IMAGE_SHARED_TAG)),
        )
    }

    /// Binds a global to a fresh instance of `class`.
    pub fn global_instance(&mut self, name: &str, class: &str) -> Handle {
        let h = self.instance(class, 0);
        self.define_global(name, h);
        h
    }

    /// Verifies and lowers `method` into `class` (or its metaclass when `meta`).
    pub fn install(&mut self, class: &str, meta: bool, method: &CompiledMethod) -> Handle {
        let info = self.classes[class];
        let def = CLASSES.iter().find(|d| d.name == class).unwrap();
        let instance_variables = if meta {
            (class_object::SLOT_COUNT + def.class_slots.len()) as u16
        } else {
            info.instance_size as u16
        };
        if let Err(e) = verify_method_with(
            method,
            VerifyOptions {
                instance_variables: Some(instance_variables),
            },
        ) {
            panic!(
                "{}>>{} does not verify: {e}\n{}",
                class,
                method.selector,
                mt_bytecode::disassemble_method(method)
            );
        }
        let target = if meta { info.metaclass } else { info.class };
        let h = self.lower_method(method, target);
        self.add_method(target, &method.selector, h);
        h
    }

    fn add_method(&mut self, class: Handle, selector: &str, method: Handle) {
        let md = self
            .heap
            .slot(self.oop(class), class_object::METHOD_DICTIONARY);
        let sym = self.intern(selector);
        let (sym, method) = (self.oop(sym), self.oop(method));
        let inserted = MethodDictionary::read(&self.heap, md)
            .and_then(|mut dictionary| dictionary.insert(&self.heap, sym, method))
            .expect("a method dictionary");
        assert_ne!(inserted, Inserted::Full, "method dictionary full");
    }

    fn lower_method(&mut self, method: &CompiledMethod, class: Handle) -> Handle {
        let index = self.classes["CompiledMethod"].index;
        let h = self.alloc(
            AllocRequest::new(
                index,
                Format::CompiledCode,
                mth::LITERALS_START + method.literals.len(),
            )
            .with_tag(Tag::RUNTIME),
        );
        self.set(h, mth::NUM_ARGS, small(i64::from(method.num_args)));
        self.set(h, mth::NUM_TEMPS, small(i64::from(method.num_temps)));
        self.set(h, mth::MAX_STACK, small(i64::from(method.max_stack)));
        let selector = self.intern(&method.selector);
        self.set_h(h, mth::SELECTOR, selector);
        self.set_h(h, mth::CLASS, class);
        if let Some(p) = &method.primitive {
            let decl = self.table(4);
            let name = self.intern(&p.name);
            self.set_h(decl, 0, name);
            let effect = self.intern(p.effect.symbol());
            self.set_h(decl, 2, effect);
            self.set_h(h, mth::PRIMITIVE, decl);
        }
        let bytecodes = self.bytes(&method.bytecodes);
        self.set_h(h, mth::BYTECODES, bytecodes);
        if !method.pragmas.is_empty() {
            let pragmas = self.table(method.pragmas.len());
            for (i, p) in method.pragmas.iter().enumerate() {
                let pragma = self.table(2);
                let sel = self.intern(&p.selector);
                self.set_h(pragma, 0, sel);
                let class = self.array_class();
                let args = self
                    .alloc(AllocRequest::pointers(class, p.arguments.len()).with_tag(Tag::VALUE));
                for (j, argument) in p.arguments.iter().enumerate() {
                    let l = self.lower_literal(argument, h);
                    self.set_h(args, j, l);
                }
                self.set_h(pragma, 1, args);
                self.set_h(pragmas, i, pragma);
            }
            self.set_h(h, mth::PRAGMAS, pragmas);
        }
        for (i, lit) in method.literals.iter().enumerate() {
            let l = self.lower_literal(lit, h);
            self.set_h(h, mth::LITERALS_START + i, l);
        }
        h
    }

    fn lower_block(&mut self, block: &CompiledBlock, home: Handle) -> Handle {
        let index = self.classes["CompiledBlock"].index;
        let h = self.alloc(
            AllocRequest::new(
                index,
                Format::CompiledCode,
                blk::LITERALS_START + block.literals.len(),
            )
            .with_tag(Tag::RUNTIME),
        );
        self.set(h, blk::NUM_ARGS, small(i64::from(block.num_args)));
        self.set(h, blk::NUM_TEMPS, small(i64::from(block.num_temps)));
        self.set(h, blk::MAX_STACK, small(i64::from(block.max_stack)));
        self.set_h(h, blk::HOME_METHOD, home);
        self.set(h, blk::HOME_DEPTH, small(i64::from(block.home_depth)));
        let nlr = if block.contains_lexical_nlr {
            self.true_
        } else {
            self.false_
        };
        self.set_h(h, blk::CONTAINS_NLR, nlr);
        let bytecodes = self.bytes(&block.bytecodes);
        self.set_h(h, blk::BYTECODES, bytecodes);
        let manifest = self.lower_manifest(&block.manifest, block.contains_lexical_nlr);
        self.set_h(h, blk::MANIFEST, manifest);
        for (i, lit) in block.literals.iter().enumerate() {
            let l = self.lower_literal(lit, home);
            self.set_h(h, blk::LITERALS_START + i, l);
        }
        h
    }

    /// A read-only `CaptureManifest` object as the image builder lowers it: Arrays of
    /// `[name, level, index]` triples for the immutable bindings and the mutable cells,
    /// `referencesSelf`, a `nil` home descriptor, no nested manifests, `hasNonLocalReturn`.
    fn lower_manifest(&mut self, manifest: &CaptureManifest, has_nlr: bool) -> Handle {
        let index = self.classes["CaptureManifest"].index;
        let h = self.alloc(AllocRequest::pointers(index, 6).with_tag(Tag::RUNTIME));
        for (slot, kind) in [
            (0usize, mt_bytecode::CaptureKind::ImmutableBinding),
            (1, mt_bytecode::CaptureKind::MutableCell),
        ] {
            let entries: Vec<&CaptureEntry> =
                manifest.entries.iter().filter(|e| e.kind == kind).collect();
            let array = self.table(entries.len());
            for (i, e) in entries.iter().enumerate() {
                let triple = self.table(3);
                let name = self.intern(&e.name);
                self.set_h(triple, 0, name);
                self.set(triple, 1, small(i64::from(e.scope_level)));
                self.set(triple, 2, small(i64::from(e.index)));
                self.set_h(array, i, triple);
            }
            self.set_h(h, slot, array);
        }
        let refs = if manifest.references_self() {
            self.true_
        } else {
            self.false_
        };
        self.set_h(h, 2, refs);
        let nlr = if has_nlr { self.true_ } else { self.false_ };
        self.set_h(h, 5, nlr);
        let oop = self.roots_oop(h);
        self.heap.set_tag(oop, Tag::VALUE);
        h
    }

    fn bytes(&mut self, data: &[u8]) -> Handle {
        let index = self.classes["ByteArray"].index;
        let h = self.alloc(AllocRequest::bytes(index, data.len()).with_tag(Tag::RUNTIME));
        let oop = self.oop(h);
        self.heap.set_bytes(oop, data);
        h
    }

    fn lower_literal(&mut self, literal: &Literal, home: Handle) -> Handle {
        match literal {
            Literal::Integer { value: Some(v), .. } => {
                let oop = Oop::small_integer(*v).expect("test literals fit a SmallInteger");
                self.hold(oop)
            }
            Literal::Float { value, .. } => {
                let index = self.classes["Float"].index;
                let h = self.alloc(
                    AllocRequest::words(index, 1)
                        .in_branch(Branch::Value)
                        .with_tag(Tag(IMAGE_SHARED_TAG)),
                );
                let oop = self.roots_oop(h);
                self.heap.set_word(oop, 0, value.to_bits());
                StubValues.complete_bytes(&mut self.heap, oop).unwrap();
                h
            }
            Literal::Integer { value: None, .. } | Literal::ScaledDecimal { .. } => {
                panic!("unsupported numeric literal in tests")
            }
            // A literal `under:` plan (ADR-022 J row 3) needs the corpus's CapturePlan, which the
            // hand-built kernels do not define; their sources pass plans in variables.
            Literal::CapturePlan(_) => panic!("capture-plan literals need the kernel image"),
            Literal::String(s) => self.string(s),
            Literal::Symbol(s) => self.intern(s),
            Literal::Character(c) => self.hold(Oop::character(u32::from(*c)).unwrap()),
            Literal::ByteArray(b) => self.byte_value("ByteArray", b),
            Literal::Nil => self.nil,
            Literal::True => self.true_,
            Literal::False => self.false_,
            Literal::Array(items) => {
                let elements: Vec<Handle> = items
                    .iter()
                    .map(|item| self.lower_literal(item, home))
                    .collect();
                let class = self.classes["LiteralArray"].index;
                let h = self.alloc(
                    AllocRequest::pointers(class, items.len())
                        .in_branch(Branch::Value)
                        .with_tag(Tag(IMAGE_SHARED_TAG)),
                );
                for (i, l) in elements.into_iter().enumerate() {
                    self.set_h(h, i, l);
                }
                let oop = self.roots_oop(h);
                StubValues.complete(&mut self.heap, oop).unwrap();
                h
            }
            Literal::Block(b) => self.lower_block(b, home),
            Literal::Global(name) => self.global_binding(name),
            Literal::ClassVariable { class_name, name } => {
                let class = self.classes[class_name.as_str()].class;
                let vars = self
                    .heap
                    .slot(self.oop(class), class_object::CLASS_VARIABLES);
                let nil = self.oop(self.nil);
                let existing = if vars == nil {
                    None
                } else {
                    (0..self.heap.len(vars)).find(|&i| {
                        let b = self.heap.slot(vars, i);
                        let key = self.heap.slot(b, global_binding::KEY);
                        self.heap.bytes(key) == name.as_bytes()
                    })
                };
                if let Some(i) = existing {
                    let b = self.heap.slot(vars, i);
                    return self.hold(b);
                }
                let arr = self.array_class();
                let binding = self.alloc(
                    AllocRequest::pointers(arr, global_binding::SLOT_COUNT)
                        .with_tag(Tag(IMAGE_SHARED_TAG)),
                );
                let key = self.intern(name);
                self.set_h(binding, global_binding::KEY, key);
                self.set(binding, global_binding::OREC, unlocked_orec());
                let old_len = if vars == nil { 0 } else { self.heap.len(vars) };
                let grown = self.table(old_len + 1);
                for i in 0..old_len {
                    let vars = self
                        .heap
                        .slot(self.oop(class), class_object::CLASS_VARIABLES);
                    let b = self.heap.slot(vars, i);
                    self.set(grown, i, b);
                }
                self.set_h(grown, old_len, binding);
                self.set_h(class, class_object::CLASS_VARIABLES, grown);
                binding
            }
        }
    }

    /// Creates the interpreter; every handle moves into its pinned roots. Switches GC stress on.
    pub fn finish(&mut self) {
        self.finish_with_stress(true);
    }

    /// Creates the interpreter with the given GC-stress setting.
    pub fn finish_with_stress(&mut self, stress: bool) {
        let mut interp = Interpreter::new(&self.heap);
        interp.set_host(Box::new(TestHost {
            transcript: self.transcript.clone(),
        }));
        *interp.pinned() = std::mem::take(&mut self.roots).oops;
        self.interp = Some(interp);
        self.heap.set_gc_stress(stress);
    }

    /// The interpreter (after `finish`).
    pub fn interp(&mut self) -> &mut Interpreter {
        self.interp.as_mut().expect("finish first")
    }

    /// Spawns a process running `class>>selector` on `receiver` (after `finish`).
    pub fn spawn(&mut self, receiver: Oop, class: &str, selector: &str, args: &[Oop]) -> Process {
        let class_oop = self.oop(self.classes[class].class);
        let selector_h = self.symbols[selector];
        let selector_oop = self.oop(selector_h);
        let interp = self.interp.as_mut().unwrap();
        let method = interp
            .lookup_method(&self.heap, class_oop, selector_oop)
            .unwrap()
            .unwrap_or_else(|| panic!("{class}>>{selector} not found"));
        interp
            .spawn(&mut self.heap, receiver, method, args)
            .unwrap()
    }

    /// Runs `class>>selector` on a fresh instance of `class` to completion.
    pub fn run(&mut self, class: &str, selector: &str) -> Run {
        if self.interp.is_none() {
            self.finish();
        }
        let receiver = self.instance(class, 0);
        let receiver_oop = self.oop(receiver);
        let mut process = self.spawn(receiver_oop, class, selector, &[]);
        // The receiver belongs to the process that runs the script (§4.3): a shared receiver
        // would refuse process-owned values in its slots (ADR-011 E.3), which the scripts log.
        let receiver_oop = self.oop(receiver);
        self.heap
            .set_tag(receiver_oop, process.authority.home_tag());
        let step = self
            .interp
            .as_mut()
            .unwrap()
            .run(&mut self.heap, &mut process);
        Run {
            step,
            process,
            receiver,
        }
    }

    /// Runs and expects a `Done` result.
    pub fn eval(&mut self, class: &str, selector: &str) -> Oop {
        let run = self.run(class, selector);
        match run.step {
            Step::Done(v) => v,
            other => panic!(
                "{class}>>{selector}: expected Done, got {other:?}\n{}",
                self.describe(&run.process)
            ),
        }
    }

    /// Runs a `Script` method and answers its result together with the receiver's log.
    pub fn script(&mut self, selector: &str) -> (Oop, Vec<Oop>) {
        let run = self.run("Script", selector);
        let Step::Done(v) = run.step else {
            panic!(
                "Script>>{selector}: expected Done, got {:?}\n{}",
                run.step,
                self.describe(&run.process)
            );
        };
        let log = self.log_of(run.receiver);
        (v, log)
    }

    /// The entries a `Script` receiver logged with `log:`.
    pub fn log_of(&mut self, receiver: Handle) -> Vec<Oop> {
        let r = self.oop(receiver);
        let log = self.heap.slot(r, 0);
        let count = self.heap.slot(r, 1).small_integer_value().unwrap_or(0) as usize;
        if log == self.heap.nil() {
            return Vec::new();
        }
        (0..count).map(|i| self.heap.slot(log, i)).collect()
    }

    /// The transcript the host recorded.
    pub fn transcript(&self) -> String {
        String::from_utf8_lossy(&self.transcript.lock().unwrap()).into_owned()
    }

    /// A description of the process's frames for failure messages.
    pub fn describe(&self, process: &Process) -> String {
        let interp = self.interp.as_ref().unwrap();
        let mut out = String::new();
        for f in process.frames.iter().rev() {
            out.push_str(&format!(
                "  {:?} {}>>{} pc {}\n",
                f.kind,
                interp.class_name_of(&self.heap, f.receiver),
                interp.code_name(&self.heap, f.code),
                f.pc
            ));
        }
        out
    }

    /// The bytes of a byte object.
    pub fn bytes_of(&self, oop: Oop) -> Vec<u8> {
        self.heap.bytes(oop).to_vec()
    }

    /// The text of a String/Symbol oop.
    pub fn text_of(&self, oop: Oop) -> String {
        String::from_utf8_lossy(self.heap.bytes(oop)).into_owned()
    }

    /// Whether `oop` is the Symbol `name`.
    pub fn is_symbol(&self, oop: Oop, name: &str) -> bool {
        oop.is_reference()
            && self.heap.class_index(oop) == self.classes["Symbol"].index
            && self.heap.bytes(oop) == name.as_bytes()
    }

    /// The class name of `oop`.
    pub fn class_name(&self, oop: Oop) -> String {
        self.interp.as_ref().unwrap().class_name_of(&self.heap, oop)
    }

    /// The `nil` oop.
    pub fn nil(&self) -> Oop {
        self.heap.nil()
    }

    /// `true`.
    pub fn true_oop(&self) -> Oop {
        self.interp.as_ref().unwrap().true_object()
    }

    /// `false`.
    pub fn false_oop(&self) -> Oop {
        self.interp.as_ref().unwrap().false_object()
    }
}

// ---------------------------------------------------------------------------------------------
// Assembler
// ---------------------------------------------------------------------------------------------

/// An assembler operation: an instruction, a label, or a jump to a label.
#[derive(Clone, Debug)]
pub enum Op {
    I(Instruction),
    Label(&'static str),
    Jump(&'static str),
    JumpIfTrue(&'static str),
    JumpIfFalse(&'static str),
    JumpBackward(&'static str),
}

/// Assembles `ops` into bytecodes, resolving labels (jumps are always 3 bytes).
pub fn assemble(ops: &[Op]) -> Vec<u8> {
    let mut labels: BTreeMap<&str, usize> = BTreeMap::new();
    let mut pos = 0;
    for op in ops {
        match op {
            Op::I(i) => pos += i.encoded().len(),
            Op::Label(l) => {
                labels.insert(l, pos);
            }
            _ => pos += 3,
        }
    }
    let mut out = Vec::new();
    for op in ops {
        let end = out.len() + 3;
        match op {
            Op::I(i) => i.encode(&mut out),
            Op::Label(_) => {}
            Op::Jump(l) => Instruction::Jump((labels[l] - end) as u16).encode(&mut out),
            Op::JumpIfTrue(l) => Instruction::JumpIfTrue((labels[l] - end) as u16).encode(&mut out),
            Op::JumpIfFalse(l) => {
                Instruction::JumpIfFalse((labels[l] - end) as u16).encode(&mut out)
            }
            Op::JumpBackward(l) => {
                Instruction::JumpBackward((end - labels[l]) as u16).encode(&mut out)
            }
        }
    }
    out
}

use Instruction as I;

pub fn prv(n: u16) -> Op {
    Op::I(I::PushReceiverVariable(n))
}
pub fn pt(n: u16) -> Op {
    Op::I(I::PushTemporary(n))
}
pub fn pot(level: u16, index: u16) -> Op {
    Op::I(I::PushOuterTemporary { level, index })
}
pub fn pl(n: u16) -> Op {
    Op::I(I::PushLiteral(n))
}
pub fn pg(n: u16) -> Op {
    Op::I(I::PushGlobal(n))
}
pub fn ps() -> Op {
    Op::I(I::PushSelf)
}
pub fn pnil() -> Op {
    Op::I(I::PushNil)
}
pub fn ptrue() -> Op {
    Op::I(I::PushTrue)
}
pub fn pfalse() -> Op {
    Op::I(I::PushFalse)
}
pub fn tc() -> Op {
    Op::I(I::PushThisContext)
}
pub fn strv(n: u16) -> Op {
    Op::I(I::StoreReceiverVariable(n))
}
pub fn st(n: u16) -> Op {
    Op::I(I::StoreTemporary(n))
}
pub fn sot(level: u16, index: u16) -> Op {
    Op::I(I::StoreOuterTemporary { level, index })
}
pub fn sg(n: u16) -> Op {
    Op::I(I::StoreGlobal(n))
}
pub fn psrv(n: u16) -> Op {
    Op::I(I::PopStoreReceiverVariable(n))
}
pub fn pst(n: u16) -> Op {
    Op::I(I::PopStoreTemporary(n))
}
pub fn psot(level: u16, index: u16) -> Op {
    Op::I(I::PopStoreOuterTemporary { level, index })
}
pub fn psg(n: u16) -> Op {
    Op::I(I::PopStoreGlobal(n))
}
pub fn pbt(n: u16) -> Op {
    Op::I(I::PopBindTemporary(n))
}
pub fn send(selector: u16, arity: u16) -> Op {
    Op::I(I::Send { selector, arity })
}
pub fn ssend(selector: u16, arity: u16) -> Op {
    Op::I(I::SuperSend { selector, arity })
}
pub fn sp(s: mt_bytecode::SpecialSelector) -> Op {
    Op::I(I::SendSpecial(s))
}
pub fn jmp(l: &'static str) -> Op {
    Op::Jump(l)
}
pub fn jt(l: &'static str) -> Op {
    Op::JumpIfTrue(l)
}
pub fn jf(l: &'static str) -> Op {
    Op::JumpIfFalse(l)
}
pub fn jb(l: &'static str) -> Op {
    Op::JumpBackward(l)
}
pub fn label(l: &'static str) -> Op {
    Op::Label(l)
}
pub fn ret() -> Op {
    Op::I(I::ReturnMethod)
}
pub fn retb() -> Op {
    Op::I(I::ReturnBlock)
}
pub fn nlr() -> Op {
    Op::I(I::ReturnNonLocal)
}
pub fn blk(n: u16) -> Op {
    Op::I(I::CreateBlock {
        block: n,
        copied: 0,
    })
}
pub fn pop() -> Op {
    Op::I(I::Pop)
}
pub fn dup() -> Op {
    Op::I(I::Dup)
}

pub fn int(v: i64) -> Literal {
    Literal::Integer {
        text: v.to_string(),
        value: Some(v),
    }
}
pub fn sym(s: &str) -> Literal {
    Literal::Symbol(s.to_string())
}
pub fn strlit(s: &str) -> Literal {
    Literal::String(s.to_string())
}
pub fn glob(s: &str) -> Literal {
    Literal::Global(s.to_string())
}
pub fn arr(items: Vec<Literal>) -> Literal {
    Literal::Array(items)
}
pub fn chr(c: char) -> Literal {
    Literal::Character(c)
}

/// A block literal before finalisation (depth, manifest and NLR flag are inferred).
pub fn block(args: &[&str], temps: &[&str], literals: Vec<Literal>, code: &[Op]) -> Literal {
    let mut decls: Vec<TempDecl> = args
        .iter()
        .map(|a| TempDecl::new(*a, TempKind::Argument))
        .collect();
    decls.extend(temps.iter().map(|t| TempDecl::new(*t, TempKind::Temporary)));
    Literal::Block(Box::new(CompiledBlock {
        num_args: args.len() as u16,
        num_temps: decls.len() as u16,
        max_stack: 16,
        temps: decls,
        literals,
        bytecodes: assemble(code),
        manifest: CaptureManifest::default(),
        contains_lexical_nlr: false,
        home_depth: 0,
        source_span: SourceSpan::default(),
    }))
}

/// A method with `args`, `temps` (mutable) and `bindings` (`popBindTemporary` targets).
#[allow(clippy::too_many_arguments)]
pub fn method_full(
    class: &str,
    selector: &str,
    args: &[&str],
    temps: &[&str],
    bindings: &[&str],
    literals: Vec<Literal>,
    code: &[Op],
    primitive: Option<&str>,
) -> CompiledMethod {
    let mut decls: Vec<TempDecl> = args
        .iter()
        .map(|a| TempDecl::new(*a, TempKind::Argument))
        .collect();
    decls.extend(temps.iter().map(|t| TempDecl::new(*t, TempKind::Temporary)));
    decls.extend(
        bindings
            .iter()
            .map(|b| TempDecl::new(*b, TempKind::Binding)),
    );
    let mut method = CompiledMethod {
        selector: selector.to_string(),
        class_name: class.to_string(),
        num_args: args.len() as u16,
        num_temps: decls.len() as u16,
        max_stack: 16,
        temps: decls,
        literals,
        bytecodes: assemble(code),
        primitive: primitive.map(|p| PrimitiveDecl {
            name: p.to_string(),
            module: None,
            effect: mt_bytecode::EffectCategory::Unclassified,
            error_variable: None,
        }),
        pragmas: vec![],
        source_span: SourceSpan::default(),
    };
    finalize(&mut method);
    method
}

/// A method without bindings or primitive.
pub fn method(
    class: &str,
    selector: &str,
    args: &[&str],
    temps: &[&str],
    literals: Vec<Literal>,
    code: &[Op],
) -> CompiledMethod {
    method_full(class, selector, args, temps, &[], literals, code, None)
}

/// A primitive method.
pub fn prim_method(
    class: &str,
    selector: &str,
    args: &[&str],
    temps: &[&str],
    literals: Vec<Literal>,
    code: &[Op],
    primitive: &str,
) -> CompiledMethod {
    method_full(
        class,
        selector,
        args,
        temps,
        &[],
        literals,
        code,
        Some(primitive),
    )
}

/// Adds a pragma to a method.
pub fn with_pragma(
    mut method: CompiledMethod,
    selector: &str,
    arguments: Vec<Literal>,
) -> CompiledMethod {
    method.pragmas.push(PragmaDecl {
        selector: selector.to_string(),
        arguments,
    });
    method
}

/// Fills block depths, manifests and NLR flags from the code.
fn finalize(method: &mut CompiledMethod) {
    let home = (method.class_name.clone(), method.selector.clone());
    let scopes = vec![method.temps.clone()];
    for lit in method.literals.iter_mut() {
        if let Literal::Block(b) = lit {
            finalize_block(b, &scopes, 1, &home);
        }
    }
}

struct Uses {
    outer: Vec<(u16, u16)>,
    self_ref: bool,
    nlr: bool,
}

fn finalize_block(
    block: &mut CompiledBlock,
    scopes: &[Vec<TempDecl>],
    depth: u16,
    home: &(String, String),
) -> Uses {
    let mut scopes = scopes.to_vec();
    scopes.push(block.temps.clone());
    let mut uses = Uses {
        outer: Vec::new(),
        self_ref: false,
        nlr: false,
    };
    for lit in block.literals.iter_mut() {
        if let Literal::Block(inner) = lit {
            let inner_uses = finalize_block(inner, &scopes, depth + 1, home);
            uses.self_ref |= inner_uses.self_ref;
            uses.nlr |= inner_uses.nlr;
            for (level, index) in inner_uses.outer {
                if level > 1 {
                    uses.outer.push((level - 1, index));
                }
            }
        }
    }
    for (_, instruction) in Instruction::decode_all(&block.bytecodes).unwrap() {
        match instruction {
            I::PushOuterTemporary { level, index }
            | I::StoreOuterTemporary { level, index }
            | I::PopStoreOuterTemporary { level, index } => uses.outer.push((level, index)),
            I::PushSelf
            | I::PushReceiverVariable(_)
            | I::StoreReceiverVariable(_)
            | I::PopStoreReceiverVariable(_)
            | I::SuperSend { .. } => uses.self_ref = true,
            I::ReturnNonLocal => uses.nlr = true,
            _ => {}
        }
    }
    uses.outer.sort_unstable();
    uses.outer.dedup();
    let mut entries: Vec<CaptureEntry> = uses
        .outer
        .iter()
        .map(|&(level, index)| {
            let scope = &scopes[scopes.len() - 1 - level as usize];
            let decl = scope.get(index as usize).unwrap_or_else(|| {
                panic!(
                    "outer temporary level {level} index {index}: scope has {} slots",
                    scope.len()
                )
            });
            CaptureEntry {
                name: decl.name.clone(),
                kind: decl.kind.capture_kind(),
                scope_level: level,
                index,
            }
        })
        .collect();
    entries.sort_by_key(|e| (e.scope_level, e.index, e.kind));
    if uses.self_ref {
        entries.push(CaptureEntry::self_reference());
    }
    block.manifest = CaptureManifest {
        entries,
        home_descriptor: HomeDescriptor {
            class_name: home.0.clone(),
            selector: home.1.clone(),
            depth,
            has_non_local_return: uses.nlr,
        },
    };
    block.contains_lexical_nlr = uses.nlr;
    block.home_depth = depth;
    uses
}

pub mod kernel;
