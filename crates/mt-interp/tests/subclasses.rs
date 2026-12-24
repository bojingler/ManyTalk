//! A superclass's `SUBCLASSES` at run time (slice WS-K81, the size audit's F20; ADR-021 L.12 as
//! the notes of slice WS-K81 amend it), over the kernel image built from `corpus/` and booted as
//! `manytalk build` boots it: the direct subclasses are the leading entries of an Array whose
//! spare room is nil, appended in place under the world stop while there is room and moved into
//! an Array of twice the count when it is full. A collection between two appends, a removal, a
//! new version and a rename (a class under the new name, the old one removed: nothing unlinks)
//! keep the link order and `subclasses`' answers; a saved image holds exact Arrays, and a session
//! over it grows them again. The classes are bound at the first, a middle and the last place of
//! the globals table, and the live compiler finds each there (F21). The image is built once per
//! test binary.

use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock};

use mt_boot::{
    BootOptions, ImageView, RuntimeClassSpec, ValuesCompleter, build_image_bytes,
    compile_doit_into_image, open_image_bytes_with, plan_corpus,
};
use mt_core::Oop;
use mt_core::layout::{class_object, special_objects};
use mt_heap::{Heap, HeapConfig, Roots};
use mt_interp::{
    AllocContext, BigIntegerOps, ClassDefinitionSpec, CompareOp, CompileRequest, CompletionFailure,
    DefinedKind, DefinedShape, Executor, Host, HostError, IntegerOp, Interpreter,
    PrimitiveRegistry, Run, ValueSemantics,
};
use mt_sched::{Mode, Scheduler};
use mt_syntax::tonel::{ClassKind, InstanceShape};
use mt_values::Values;

static IMAGE: OnceLock<Vec<u8>> = OnceLock::new();

/// The registry `manytalk` assembles: the kernel table, the facilities, the transactions'.
fn registry() -> PrimitiveRegistry {
    PrimitiveRegistry::with(&[
        mt_interp::primitives::PRIMITIVES,
        mt_facilities::PRIMITIVES,
        mt_tx::PRIMITIVES,
    ])
}

/// The kernel image as `manytalk build` makes it (ADR-009): the corpus lowered, `Smalltalk
/// bootstrap` in a shared process, the actors' turns drained, the heap saved booted.
fn image_bytes() -> &'static [u8] {
    IMAGE.get_or_init(|| {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus");
        let options = BootOptions {
            primitive_effects: registry()
                .table()
                .into_iter()
                .map(|(name, effect)| (name.to_string(), effect))
                .collect(),
            ..BootOptions::default()
        };
        let plan = plan_corpus(&root, &options).expect("the corpus plans");
        let (lowered, _) = build_image_bytes(&plan, &options, Box::new(ValuesCompleter::new()))
            .expect("the corpus lowers into an image");
        let mut s = Session::over(&lowered);
        let smalltalk = s.heap.slot(s.heap.image_root(), special_objects::SMALLTALK);
        let bootstrap = mt_interp::runtime::find_symbol(&s.heap, &s.interp, "bootstrap")
            .expect("SystemDictionary>>bootstrap is in the image");
        let mut boot = s
            .interp
            .new_shared_process(&mut s.heap)
            .expect("a boot process");
        s.interp
            .start_send(&mut s.heap, &mut boot, smalltalk, bootstrap, &[])
            .expect("the boot starts");
        let pid = Executor::new(&mut s.interp, &mut s.heap)
            .admit(boot)
            .expect("admitted");
        match Executor::new(&mut s.interp, &mut s.heap).run_until(pid, Some(2_000_000_000), None) {
            Run::Done(_) => {}
            other => panic!(
                "Smalltalk bootstrap: {other:?}\n{}",
                s.transcript.lock().unwrap()
            ),
        }
        s.save(&lowered)
    })
}

struct Semantics(Arc<Values>);

impl ValueSemantics for Semantics {
    fn semantic_equal(
        &self,
        heap: &Heap,
        a: Oop,
        b: Oop,
    ) -> Result<bool, mt_values::ComparisonExhausted> {
        self.0.semantic_equal(heap, a, b)
    }

    fn semantic_hash(&self, heap: &Heap, value: Oop) -> u32 {
        self.0.semantic_hash(heap, value)
    }

    fn complete(&self, heap: &mut Heap, value: Oop) -> Result<(), CompletionFailure> {
        self.0
            .complete(heap, value)
            .map_err(|_| CompletionFailure::Invalid)
    }

    fn complete_bytes(&self, heap: &mut Heap, value: Oop) -> Result<(), CompletionFailure> {
        self.0
            .complete_bytes(heap, value)
            .map_err(|_| CompletionFailure::Invalid)
    }
}

/// `BigIntegerOps` over `mt_values`, as `manytalk` installs it.
struct BigInts(Values);

fn map_op(op: IntegerOp) -> mt_values::IntegerOp {
    use mt_values::IntegerOp as V;
    match op {
        IntegerOp::Add => V::Add,
        IntegerOp::Sub => V::Sub,
        IntegerOp::Mul => V::Mul,
        IntegerOp::FloorDiv => V::FloorDiv,
        IntegerOp::FloorMod => V::FloorMod,
        IntegerOp::Quo => V::Quo,
        IntegerOp::Rem => V::Rem,
        IntegerOp::BitAnd => V::BitAnd,
        IntegerOp::BitOr => V::BitOr,
        IntegerOp::BitXor => V::BitXor,
        IntegerOp::BitShift => V::BitShift,
    }
}

impl BigIntegerOps for BigInts {
    fn arithmetic(
        &self,
        heap: &mut Heap,
        roots: &mut dyn Roots,
        alloc: AllocContext,
        op: IntegerOp,
        a: Oop,
        b: Oop,
    ) -> Option<Oop> {
        let (x, y) = (self.0.integer_of(heap, a)?, self.0.integer_of(heap, b)?);
        let r = mt_values::integer_arithmetic(map_op(op), &x, &y).ok()?;
        self.0.alloc_integer(heap, alloc.worker, roots, &r).ok()
    }

    fn compare(&self, heap: &Heap, op: CompareOp, a: Oop, b: Oop) -> Option<bool> {
        let (x, y) = (self.0.integer_of(heap, a)?, self.0.integer_of(heap, b)?);
        let ordering = mt_values::integer_compare(&x, &y);
        Some(match op {
            CompareOp::Less => ordering.is_lt(),
            CompareOp::Greater => ordering.is_gt(),
            CompareOp::LessOrEqual => ordering.is_le(),
            CompareOp::GreaterOrEqual => ordering.is_ge(),
        })
    }
}

/// A host that keeps the transcript and defines the plain identity classes these tests declare,
/// as `manytalk`'s host does (`mt_boot::define_class`, ADR-021 C.3).
struct DefiningHost {
    transcript: Arc<Mutex<String>>,
    values: Arc<Values>,
}

impl Host for DefiningHost {
    fn transcript_write(&mut self, bytes: &[u8]) {
        self.transcript
            .lock()
            .unwrap()
            .push_str(&String::from_utf8_lossy(bytes));
    }

    fn compile_and_install(
        &mut self,
        _heap: &mut Heap,
        _roots: &mut dyn Roots,
        _source: &str,
        _request: CompileRequest,
    ) -> Result<Oop, HostError> {
        Err(HostError::Unsupported)
    }

    fn net_operation(
        &mut self,
        _heap: &mut Heap,
        _roots: &mut dyn Roots,
        _op: &str,
        _args: &[Oop],
    ) -> Result<Oop, HostError> {
        Err(HostError::Unsupported)
    }

    fn define_class(
        &mut self,
        heap: &mut Heap,
        roots: &mut dyn Roots,
        spec: &ClassDefinitionSpec,
    ) -> Result<Oop, HostError> {
        let plain = matches!(spec.kind, DefinedKind::Identity)
            && matches!(spec.shape, DefinedShape::Pointers)
            && spec.class_variables.is_empty()
            && spec.class_instance_variables.is_empty()
            && spec.escape_schema.is_none()
            && spec.export_projection.is_none();
        if !plain {
            return Err(HostError::Unsupported);
        }
        let spec = RuntimeClassSpec {
            name: spec.name.clone(),
            superclass: spec.superclass,
            kind: ClassKind::Identity,
            shape: InstanceShape::Normal,
            instance_variables: spec.instance_variables.clone(),
            equality_key: None,
            constraints: Vec::new(),
            class_variables: Vec::new(),
            class_instance_variables: Vec::new(),
            category: spec.category.clone(),
            package: spec.package.clone(),
            comment: spec.comment.clone(),
            escape_schema: None,
            export_projection: None,
            seal: false,
        };
        mt_boot::define_class(heap, roots, &self.values, &spec)
            .map_err(|e| HostError::Compilation(e.to_string()))
    }
}

struct Session {
    heap: Heap,
    interp: Interpreter,
    values: Arc<Values>,
    transcript: Arc<Mutex<String>>,
}

impl Session {
    /// A session over the booted kernel image.
    fn open() -> Session {
        Session::over(image_bytes())
    }

    /// A session over the image `bytes` under the reference executor, its actors restored.
    fn over(bytes: &[u8]) -> Session {
        Session::over_with(bytes, HeapConfig::default())
    }

    /// [`over`](Self::over) with the frozen code region formed at the load, as every session of
    /// `manytalk` forms it by default (`--gc-frozen-code on`; ADR-033 G.1): in the test build
    /// `frozen-verify` the region's write guard sees every store and its verifier runs after every
    /// collection (G.8).
    fn frozen(bytes: &[u8]) -> Session {
        Session::over_with(
            bytes,
            HeapConfig {
                frozen: true,
                ..HeapConfig::default()
            },
        )
    }

    fn over_with(bytes: &[u8], config: HeapConfig) -> Session {
        let opened = open_image_bytes_with(bytes, config).expect("the image opens");
        let persisted = opened.roots.clone();
        let heap = opened.heap;
        let values = Arc::new(opened.values);
        let sched = Arc::new(Scheduler::new(Mode::Reference { seed: 1 }).with_quantum(64));
        let mut interp = Interpreter::new(&heap);
        interp.set_registry(registry());
        mt_facilities::install(&mut interp);
        mt_tx::install(&mut interp);
        interp.set_scheduler(Arc::clone(&sched));
        interp.set_value_semantics(Box::new(Semantics(Arc::clone(&values))));
        interp.set_big_integers(Box::new(BigInts(Values::new(&heap, *values.known()))));
        let transcript = Arc::new(Mutex::new(String::new()));
        interp.set_host(Box::new(DefiningHost {
            transcript: Arc::clone(&transcript),
            values: Arc::clone(&values),
        }));
        interp
            .restore_actors(&heap, &persisted)
            .expect("the image's actors restore");
        Session {
            heap,
            interp,
            values,
            transcript,
        }
    }

    /// Drains the actors' turns and saves the heap as `manytalk build` does, booted, with the
    /// header of `image` (the bytes the session's image came from).
    fn save(&mut self, image: &[u8]) -> Vec<u8> {
        let nil = self.interp.nil();
        assert_eq!(
            Executor::new(&mut self.interp, &mut self.heap).run_all(Some(2_000_000_000)),
            Run::Done(nil),
            "the actors drain"
        );
        let roots = self
            .interp
            .persist_actors(&mut self.heap)
            .expect("every actor is idle");
        let mut meta = mt_boot::read_header(image).expect("a header").meta;
        meta.flags |= mt_boot::image_flags::IMAGE_FLAG_BOOTED;
        let byte_array = self
            .interp
            .well_known_class(mt_core::layout::well_known_classes::BYTE_ARRAY)
            .expect("ByteArray");
        let state = self.values.state().to_bytes();
        let values = Arc::clone(&self.values);
        mt_boot::save_heap(
            &mut self.heap,
            byte_array,
            &state,
            &mut |heap, oop| {
                values
                    .complete_bytes(heap, oop)
                    .map_err(mt_boot::CompleterError::Values)
            },
            &meta,
            roots.as_ref().map_or(&[], |roots| roots.as_slice()),
        )
        .expect("the heap saves")
    }

    fn compile(&mut self, source: &str) -> Oop {
        let nil = self.interp.nil();
        let effects = registry()
            .table()
            .into_iter()
            .map(|(name, effect)| (name.to_string(), effect))
            .collect();
        compile_doit_into_image(
            &mut self.heap,
            &mut self.interp,
            &self.values,
            source,
            nil,
            None,
            &effects,
            true,
        )
        .unwrap_or_else(|e| panic!("{source}: {e}"))
    }

    /// Runs `source` in a process of its own and answers the `printString` of its value.
    fn eval(&mut self, source: &str) -> String {
        self.eval_under_stress(source, 0)
    }

    /// [`eval`](Self::eval) with a collection at every `period`-th allocation of the worker while
    /// the doit runs (`MANYTALK_GC_STRESS`'s mechanism; 0: none), its compilation and admission
    /// before that unstressed.
    fn eval_under_stress(&mut self, source: &str, period: u32) -> String {
        let wrapped = format!("[ {source} ] value printString");
        let method = self.compile(&wrapped);
        let nil = self.interp.nil();
        let process = self
            .interp
            .spawn(&mut self.heap, nil, method, &[])
            .expect("spawn");
        let pid = Executor::new(&mut self.interp, &mut self.heap)
            .admit(process)
            .expect("admitted");
        self.heap.shared().set_gc_stress_every(period);
        let run =
            Executor::new(&mut self.interp, &mut self.heap).run_until(pid, Some(200_000_000), None);
        self.heap.shared().set_gc_stress_every(0);
        match run {
            Run::Done(v) if v.is_reference() => String::from_utf8_lossy(self.heap.bytes(v)).into(),
            other => panic!("{source}: {other:?}\n{}", self.transcript.lock().unwrap()),
        }
    }

    /// Defines, seals and binds the plain identity class `name` under `superclass`, as the size
    /// sweep's load does (`Behavior primDefine:`, `privateSealDefined`, `primBind`), then runs a
    /// collection: every append below is followed by one, which moves the Arrays and the classes.
    fn define(&mut self, name: &str, superclass: &str) {
        self.define_under_stress(name, superclass, 0);
    }

    /// [`define`](Self::define) under [`eval_under_stress`](Self::eval_under_stress)'s
    /// collections.
    fn define_under_stress(&mut self, name: &str, superclass: &str, period: u32) {
        let answer = self.eval_under_stress(
            &format!(
                "| class | class := Behavior primDefine: {{ #name -> #{name}. #superclass -> \
                 #{superclass}. #instVars -> #(). #classVars -> #(). #category -> \
                 #'Kernel-Tests'. #package -> #'Kernel-Tests'. #comment -> '' }}. \
                 class privateSealDefined. class primBind. RuntimeDiagnostics collectGarbage. \
                 Behavior nameOf: class"
            ),
            period,
        );
        assert_eq!(answer, format!("#{name}"));
    }

    fn global(&self, name: &str) -> Oop {
        self.interp
            .global(&self.heap, name)
            .unwrap_or_else(|| panic!("global {name} is not bound"))
    }

    fn name_of(&self, class: Oop) -> String {
        let name = self.heap.slot(class, class_object::NAME);
        String::from_utf8_lossy(self.heap.bytes(name)).into()
    }

    /// The `SUBCLASSES` Array of `class` (a class or a metaclass): its length and its leading
    /// entries, every slot after them nil.
    fn subclasses_array(&self, class: Oop) -> (usize, Vec<Oop>) {
        let nil = self.heap.nil();
        let array = self.heap.slot(class, class_object::SUBCLASSES);
        assert!(array.is_reference() && array != nil, "an Array");
        let length = self.heap.len(array);
        let entries: Vec<Oop> = (0..length)
            .map(|i| self.heap.slot(array, i))
            .take_while(|&entry| entry != nil)
            .collect();
        assert!(
            (entries.len()..length).all(|i| self.heap.slot(array, i) == nil),
            "the spare room is nil"
        );
        (length, entries)
    }

    /// [`subclasses_array`](Self::subclasses_array) of a class, with its entries' names; the
    /// metaclass's Array has the same length, its entries the entries' metaclasses in order.
    fn subclasses_slot(&self, class: Oop) -> (usize, Vec<String>) {
        let (length, entries) = self.subclasses_array(class);
        let (meta_length, meta_entries) = self.subclasses_array(self.metaclass_of(class));
        assert_eq!(meta_length, length, "the metaclass's Array");
        let metaclasses: Vec<Oop> = entries.iter().map(|&c| self.metaclass_of(c)).collect();
        assert_eq!(meta_entries, metaclasses, "the metaclass side's link order");
        let names = entries.iter().map(|&class| self.name_of(class)).collect();
        (length, names)
    }

    /// The metaclass of `class`: the class-table entry of its class index.
    fn metaclass_of(&self, class: Oop) -> Oop {
        let table = self
            .heap
            .slot(self.heap.image_root(), special_objects::CLASS_TABLE);
        self.heap
            .slot(table, self.heap.class_index(class).get() as usize)
    }

    /// Whether every class of the class table holds an exact `SUBCLASSES` Array (or nil): what a
    /// saved image holds (ADR-005's notes of slice WS-K81).
    fn every_subclasses_array_is_exact(&self) -> bool {
        let nil = self.heap.nil();
        let table = self
            .heap
            .slot(self.heap.image_root(), special_objects::CLASS_TABLE);
        (0..self.heap.len(table)).all(|index| {
            let class = self.heap.slot(table, index);
            if !class.is_reference()
                || class == nil
                || self.heap.len(class) <= class_object::SUBCLASSES
            {
                return true;
            }
            let array = self.heap.slot(class, class_object::SUBCLASSES);
            !array.is_reference()
                || array == nil
                || (0..self.heap.len(array)).all(|i| self.heap.slot(array, i) != nil)
        })
    }
}

/// The capacity after `count` appends to an empty Array: four, then twice the count when full.
fn capacity_after(count: usize) -> usize {
    let mut capacity = 0;
    for n in 0..count {
        if n == capacity {
            capacity = (2 * n).max(4);
        }
    }
    capacity
}

fn names(prefix: &str, range: std::ops::RangeInclusive<usize>) -> Vec<String> {
    range.map(|i| format!("{prefix}{i:02}")).collect()
}

#[test]
fn subclasses_grow_by_doubling_across_collections_a_removal_a_new_version_and_a_save() {
    let mut s = Session::open();
    s.define("K81Root", "IdentityObject");
    let root = s.global("K81Root");
    assert_eq!(
        s.subclasses_slot(root),
        (0, Vec::new()),
        "a new class's empty Array"
    );
    // 0 → 4 → 8 → 16 → 32 slots over twenty appends, a collection after each.
    let mut expected = Vec::new();
    for (i, name) in names("K81Sub", 1..=20).into_iter().enumerate() {
        s.define(&name, "K81Root");
        expected.push(name);
        let root = s.global("K81Root");
        let (capacity, entries) = s.subclasses_slot(root);
        assert_eq!(capacity, capacity_after(i + 1), "after {} appends", i + 1);
        assert_eq!(entries, expected, "the link order");
    }
    assert_eq!(capacity_after(20), 32);
    let listed = format!(
        "#({})",
        expected
            .iter()
            .map(|n| format!("#{n}"))
            .collect::<Vec<_>>()
            .join(" ")
    );
    // What Smalltalk sees: an exact Array of the direct subclasses in link order, the metaclass
    // side alike; the spare room never shows.
    let subclasses = "K81Root subclasses collect: [ :c | Behavior nameOf: c ]";
    assert_eq!(s.eval(subclasses), listed);
    assert_eq!(s.eval("K81Root subclasses size"), "20");
    assert_eq!(s.eval("K81Root allSubclasses size"), "20");
    assert_eq!(s.eval("K81Root class subclasses size"), "20");
    assert_eq!(
        s.eval("K81Root class subclasses = (K81Root subclasses collect: [ :c | c class ])"),
        "true"
    );
    assert_eq!(
        s.eval(
            "(IdentityObject subclasses includes: K81Root) & (K81Root superclass == IdentityObject)"
        ),
        "true"
    );
    // A removal unlinks nothing (ADR-021 C.6, as before): the name is gone, the class listed.
    assert_eq!(
        s.eval("Smalltalk removeKey: #K81Sub03. Smalltalk includesKey: #K81Sub03"),
        "false"
    );
    assert_eq!(s.eval(subclasses), listed);
    // A rename in place is refused, before any effect (`classUpdate` takes no `#name`; ADR-021's
    // notes of slice WS-K76): nothing is linked or bound.
    assert_eq!(
        s.eval("[ K81Root privateUpdate: { #name -> #K81Other } ] on: Error do: [ :e | #refused ]"),
        "#refused"
    );
    assert_eq!(s.eval("Smalltalk includesKey: #K81Other"), "false");
    let root = s.global("K81Root");
    assert_eq!(s.subclasses_slot(root), (32, expected.clone()));
    // A new version leaves the old class linked, retired (§28.6.6): both are listed, the new one
    // last. A rename is a class under the new name and a removal of the old one (Classification's
    // #refused row): the old class stays listed too.
    s.define("K81Sub05", "K81Root");
    expected.push("K81Sub05".into());
    s.define("K81Renamed", "K81Root");
    expected.push("K81Renamed".into());
    assert_eq!(
        s.eval("Smalltalk removeKey: #K81Sub07. Smalltalk includesKey: #K81Sub07"),
        "false"
    );
    let root = s.global("K81Root");
    assert_eq!(s.subclasses_slot(root), (32, expected.clone()));
    assert_eq!(s.eval("K81Root subclasses size"), "22");
    assert_eq!(
        s.eval(
            "(K81Root subclasses at: 5) ~~ K81Sub05 \
             and: [ (K81Root subclasses at: 21) == K81Sub05 ]"
        ),
        "true"
    );

    // A saved image holds exact Arrays; a session over it lists the same classes and grows the
    // full Array into twice its count at the next append, a collection after it, then saves
    // exact again.
    let saved = s.save(image_bytes());
    drop(s);
    let mut s = Session::over(&saved);
    assert!(s.every_subclasses_array_is_exact());
    let root = s.global("K81Root");
    assert_eq!(s.subclasses_slot(root), (22, expected.clone()));
    let listed: Vec<String> = expected.iter().map(|n| format!("#{n}")).collect();
    assert_eq!(s.eval(subclasses), format!("#({})", listed.join(" ")));
    assert_eq!(s.eval("K81Root class subclasses size"), "22");
    s.define("K81Later", "K81Root");
    expected.push("K81Later".into());
    let root = s.global("K81Root");
    assert_eq!(s.subclasses_slot(root), (44, expected.clone()));
    assert_eq!(s.eval("K81Root subclasses size"), "23");
    assert_eq!(s.eval("K81Root class subclasses size"), "23");
    let saved = s.save(image_bytes());
    drop(s);
    let s = Session::over(&saved);
    assert!(s.every_subclasses_array_is_exact());
    let root = s.global("K81Root");
    assert_eq!(s.subclasses_slot(root), (23, expected));
}

#[test]
fn classes_bound_first_in_the_middle_and_last_are_found_by_the_live_compiler() {
    // The globals table's insertion (slice WS-K76, one shift under the stop since WS-K81) at its
    // first, a middle and its last place, and the live compiler's scope asking for each name by
    // a binary search (F21): every name compiles to its class; an absent one is refused, named,
    // as before.
    let mut s = Session::open();
    let names = ImageView::new(&s.heap).unwrap().global_names();
    let (first, last) = (names[0].clone(), names[names.len() - 1].clone());
    let placed = [
        "A".to_string(),
        "K81Middle".to_string(),
        format!("{last}K81"),
    ];
    assert!(placed[0].as_bytes() < first.as_bytes(), "{first}");
    assert!(placed[2].as_bytes() > last.as_bytes(), "{last}");
    for name in &placed {
        assert!(!ImageView::new(&s.heap).unwrap().is_global(name), "{name}");
        s.define(name, "IdentityObject");
    }
    let view = ImageView::new(&s.heap).unwrap();
    let names = view.global_names();
    assert_eq!(names[0], placed[0]);
    assert_eq!(names[names.len() - 1], placed[2]);
    assert!(names.windows(2).all(|w| w[0].as_bytes() < w[1].as_bytes()));
    assert!(placed.iter().all(|name| view.is_global(name)));
    assert!(!view.is_global("K81Absent"));
    for name in &placed {
        assert_eq!(
            s.eval(&format!("Behavior nameOf: {name}")),
            format!("#{name}")
        );
        assert_eq!(
            s.eval(&format!("{name} superclass == IdentityObject")),
            "true"
        );
    }
    let nil = s.interp.nil();
    let effects = registry()
        .table()
        .into_iter()
        .map(|(name, effect)| (name.to_string(), effect))
        .collect();
    let refused = compile_doit_into_image(
        &mut s.heap,
        &mut s.interp,
        &s.values,
        "^ K81Absent",
        nil,
        None,
        &effects,
        true,
    );
    let message = refused.err().map(|e| e.to_string()).unwrap_or_default();
    assert!(message.contains("K81Absent"), "{message}");
}

#[test]
fn subclasses_grow_under_collections_at_every_few_allocations() {
    // `MANYTALK_GC_STRESS`'s collections, a collection at every fourth allocation of the worker
    // while each definition runs: they fall inside the definition's own allocations and between
    // an Array prepared outside the world stop and the append under it, which moves the prepared
    // Array (held in the interpreter's scratch roots), the current one and the classes before the
    // plan reads them. (A preparation another writer outgrew is BehaviorSnapshotTest's, under the
    // parallel executor.) Under IdentityObject, a build-time class whose exact
    // Array the first append moves into one of twice the count (the second goes into its room),
    // and under a class defined here, past its first two growths. The session forms the frozen
    // code region, as `manytalk`'s do by default: in the test build `frozen-verify` its guard
    // sees every append's store and its verifier runs after each collection. (A heap with a
    // region is never saved, ADR-033 G; the first test saves and reopens.)
    const PERIOD: u32 = 4;
    let mut s = Session::frozen(image_bytes());
    let formed = s.heap.frozen_code().formed;
    assert!(
        formed || cfg!(windows),
        "the load formed the frozen code region"
    );
    let identity_object = s.global("IdentityObject");
    let array = s.heap.slot(identity_object, class_object::SUBCLASSES);
    assert!(
        !s.heap.in_frozen_region(array),
        "G.1 never takes a SUBCLASSES Array"
    );
    let (before, mut under_identity) = s.subclasses_slot(identity_object);
    assert_eq!(
        before,
        under_identity.len(),
        "a build-time class's Array is exact"
    );
    s.define_under_stress("K81Stress", "IdentityObject", PERIOD);
    let mut expected = Vec::new();
    for name in names("K81StressSub", 1..=5) {
        s.define_under_stress(&name, "K81Stress", PERIOD);
        expected.push(name);
    }
    s.define("K81Unstressed", "IdentityObject");
    under_identity.extend(["K81Stress".to_string(), "K81Unstressed".to_string()]);
    let class = s.global("K81Stress");
    assert_eq!(s.subclasses_slot(class), (capacity_after(5), expected));
    assert_eq!(s.eval("K81Stress subclasses size"), "5");
    let identity_object = s.global("IdentityObject");
    assert_eq!(
        s.subclasses_slot(identity_object),
        (2 * before, under_identity)
    );
    assert!(
        !s.heap
            .in_frozen_region(s.heap.slot(identity_object, class_object::SUBCLASSES))
    );
}
