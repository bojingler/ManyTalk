//! Slice WS-K91 (ADR-011 D.1's amendment): a safe callable over immutable bindings only carries
//! one read-only environment, built with its template, which every invocation runs in; any other
//! callable builds a fresh one per invocation (§6.9.4). Over the kernel image built from
//! `corpus/` under the reference executor: the environment's shape, which callables carry one,
//! and that an invocation in it allocates nothing. The corpus's `SafeCallableTest` and
//! `ConformanceTransactionalCallableTest` hold the behaviour (frames, handlers, returns,
//! processes, workers, attempts); `interp.rs` the five-slot callable and the seeded store.

use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock};

use mt_boot::{
    BootOptions, ValuesCompleter, build_image_bytes, compile_doit_into_image, open_image_bytes,
    plan_corpus,
};
use mt_core::layout::{environment, safe_callable, well_known_classes};
use mt_core::{Oop, Tag};
use mt_heap::{Heap, HeapConfig, Roots};
use mt_interp::{
    CompileRequest, CompletionFailure, Executor, Host, HostError, Interpreter, PrimitiveRegistry,
    Run, ValueSemantics,
};
use mt_sched::{Mode, Scheduler};
use mt_values::Values;

static IMAGE: OnceLock<Vec<u8>> = OnceLock::new();
fn registry() -> PrimitiveRegistry {
    PrimitiveRegistry::with(&[mt_interp::primitives::PRIMITIVES, mt_facilities::PRIMITIVES])
}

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
        let (bytes, _) = build_image_bytes(&plan, &options, Box::new(ValuesCompleter::new()))
            .expect("the corpus lowers into an image");
        bytes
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

/// A host that keeps the transcript and the unhandled-exception reports.
struct TestHost {
    transcript: Arc<Mutex<String>>,
}

impl Host for TestHost {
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
}

struct Session {
    heap: Heap,
    interp: Interpreter,
    values: Arc<Values>,
    transcript: Arc<Mutex<String>>,
}

impl Session {
    fn open(seed: u64) -> Session {
        let opened =
            open_image_bytes(image_bytes(), HeapConfig::default().base).expect("the image opens");
        let persisted = opened.roots.clone();
        let heap = opened.heap;
        let values = Arc::new(opened.values);
        let sched = Arc::new(Scheduler::new(Mode::Reference { seed }).with_quantum(64));
        let mut interp = Interpreter::new(&heap);
        interp.set_registry(registry());
        mt_facilities::install(&mut interp);
        interp.set_scheduler(Arc::clone(&sched));
        interp.set_value_semantics(Box::new(Semantics(Arc::clone(&values))));
        let transcript = Arc::new(Mutex::new(String::new()));
        interp.set_host(Box::new(TestHost {
            transcript: Arc::clone(&transcript),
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

    /// Compiles `source` as a doit on `nil`, runs it to its end and answers its value, pinned.
    fn eval(&mut self, source: &str) -> Oop {
        let nil = self.interp.nil();
        let effects = registry()
            .table()
            .into_iter()
            .map(|(name, effect)| (name.to_string(), effect))
            .collect();
        let method = compile_doit_into_image(
            &mut self.heap,
            &mut self.interp,
            &self.values,
            source,
            nil,
            None,
            &effects,
            true,
        )
        .unwrap_or_else(|e| panic!("{source}: {e}"));
        // Read again: the compiler allocates in the heap, and a collection there moves `nil`.
        let nil = self.interp.nil();
        let process = self
            .interp
            .spawn(&mut self.heap, nil, method, &[])
            .expect("spawn");
        let mut executor = Executor::new(&mut self.interp, &mut self.heap);
        let pid = executor.admit(process).expect("admitted");
        match executor.run_until(pid, Some(50_000_000), None) {
            Run::Done(v) => {
                self.interp.pinned().push(v);
                v
            }
            other => panic!("{source}: {other:?}\n{}", self.transcript.lock().unwrap()),
        }
    }

    fn int(&mut self, source: &str) -> i64 {
        let v = self.eval(source);
        v.small_integer_value()
            .unwrap_or_else(|| panic!("{source}: not a SmallInteger: {v:?}"))
    }

    /// The shared environment of the callable `source` answers, or `None` for `nil`.
    fn environment_of(&mut self, source: &str) -> Option<Oop> {
        let callable = self.eval(source);
        assert_eq!(
            self.heap.len(callable),
            safe_callable::SLOT_COUNT,
            "{source}: a callable the runtime made has every slot"
        );
        let environment = self.heap.slot(callable, safe_callable::ENVIRONMENT);
        (environment != self.interp.nil()).then_some(environment)
    }

    /// The in-image boot phase (ADR-009), as `manytalk build` runs it before it saves: `Smalltalk
    /// bootstrap` in a shared process, which runs the class sides' `initializeDeclaredBindings`.
    fn boot(&mut self) {
        let smalltalk = self.heap.slot(
            self.heap.image_root(),
            mt_core::layout::special_objects::SMALLTALK,
        );
        let bootstrap = mt_interp::runtime::find_symbol(&self.heap, &self.interp, "bootstrap")
            .expect("SystemDictionary>>bootstrap is in the image");
        let mut boot = self.interp.new_shared_process(&mut self.heap).unwrap();
        self.interp
            .start_send(&mut self.heap, &mut boot, smalltalk, bootstrap, &[])
            .unwrap();
        loop {
            match self.interp.step(&mut self.heap, &mut boot) {
                mt_interp::Step::Continue | mt_interp::Step::Yield => {}
                mt_interp::Step::Done(_) => break,
                other => panic!("Smalltalk bootstrap: {other:?}"),
            }
        }
    }

    fn small(&self, oop: Oop) -> Option<i64> {
        oop.small_integer_value()
    }
}

/// Asserts that `environment` is one of the shared form's contexts: a `Context`, read-only,
/// of no process, outside every frame; answers the small integers its indexed part holds.
fn shared_context(s: &Session, environment: Oop) -> Vec<i64> {
    let class = s
        .interp
        .well_known_class(well_known_classes::VARIABLE_ENVIRONMENT)
        .unwrap();
    assert_eq!(s.heap.class_index(environment), class);
    assert_eq!(s.heap.tag(environment), Tag::VALUE, "read-only");
    let nil = s.interp.nil();
    for slot in [
        environment::PROCESS,
        environment::HOME,
        environment::CODE,
        environment::VIEW,
    ] {
        assert_eq!(s.heap.slot(environment, slot), nil, "slot {slot}");
    }
    assert_eq!(
        s.small(s.heap.slot(environment, environment::FRAME_ID)),
        Some(-1)
    );
    (environment::NAMED_SLOTS..s.heap.len(environment))
        .filter_map(|i| s.small(s.heap.slot(environment, i)))
        .collect()
}

#[test]
fn a_callable_over_immutable_bindings_carries_one_read_only_environment() {
    let mut s = Session::open(1);
    // One scope level: `l`, an assign-once temporary of the doit, an immutable binding.
    let environment = s
        .environment_of("| l | l := 7. [ :x | x + l ] asSafeCallable")
        .expect("an environment");
    assert_eq!(shared_context(&s, environment), vec![7]);
    assert_eq!(s.heap.slot(environment, environment::OUTER), s.interp.nil());
    // Two: `e` an argument of the enclosing block, `l` the doit's; the inner context's OUTER is
    // the outer one, each read-only and of no process.
    let inner = s
        .environment_of(
            "| l | l := 7. #(5) inject: nil into: [ :unused :e | [ :x | x + l + e ] asSafeCallable ]",
        )
        .expect("an environment");
    assert_eq!(shared_context(&s, inner), vec![5]);
    let outer = s.heap.slot(inner, environment::OUTER);
    assert_eq!(shared_context(&s, outer), vec![7]);
    // A snapshotted cell: each invocation builds its own (§6.9.4); no capture: none to build.
    assert_eq!(
        s.environment_of("| var c | c := 1. [ c := c + 1 ] asSafeCallableUnder: #(c)"),
        None
    );
    assert_eq!(s.environment_of("[ :x | x ] asSafeCallable"), None);
    assert_eq!(
        s.environment_of("| l var c | l := 2. c := 1. [ l + c ] asSafeCallableUnder: #(c)"),
        None,
        "one snapshotted cell beside an immutable binding: a private environment"
    );
    // And the callables answer as before.
    assert_eq!(
        s.int("| l | l := 7. #(5) inject: nil into: [ :unused :e | ([ :x | x + l + e ] asSafeCallable value: 30) ]"),
        42
    );
}

#[test]
fn an_invocation_in_a_shared_environment_allocates_nothing() {
    // 20 000 invocations of a callable over two immutable bindings two scopes deep, and of its
    // twin over a snapshotted cell, after a collection: the words the active semispace carved
    // meanwhile (`RuntimeDiagnostics heap`'s fourth element), no collection in between. The
    // shared environment's invocations carve nothing beyond the diagnostics' own record; the
    // private ones at least the two environments each builds (10 words and more apiece).
    let mut s = Session::open(1);
    let measure = |callable: &str| {
        format!(
            "| l c var r c0 h0 | l := 7. c := #(5) inject: nil into: [ :unused :e | {callable} ]. \
             RuntimeDiagnostics collectGarbage. c0 := RuntimeDiagnostics collections first. \
             h0 := RuntimeDiagnostics heap at: 4. r := 0. \
             1 to: 20000 do: [ :i | r := r + (c value: i) ]. \
             (r = (20000 * 20001 / 2 + (20000 * 12))) ifFalse: [ Error signal: 'answers' ]. \
             (RuntimeDiagnostics collections first = c0) ifFalse: [ Error signal: 'a collection' ]. \
             (RuntimeDiagnostics heap at: 4) - h0"
        )
    };
    let shared = s.int(&measure("[ :x | x + l + e ] asSafeCallable"));
    let private = s.int(&measure(
        "| var z | z := 0. [ :x | x + l + e + z ] asSafeCallableUnder: #(z)",
    ));
    assert!(
        private >= 20_000 * 2 * 10,
        "the private environments: {private} words"
    );
    assert!(
        shared * 100 < private,
        "the shared environment: {shared} words against {private}"
    );
}

#[test]
fn the_images_callables_have_the_slot_and_no_environment() {
    // ADR-005's amendment of slice WS-K91: the boot phase makes a callable for each class-side
    // `local` or `once` rule (`mt_boot::declared`; `Exception`'s `local Tags := [ … ]`, the
    // fixtures'), over a block that captures nothing, and keeps it in the facility's
    // `initializer`, which `manytalk build` saves into the image: each has the six slots and `nil`
    // in the environment's, and its rule answers (`run.rs`'s
    // `the_images_safe_callables_answer_after_the_round_trip` takes it through the image file).
    let mut s = Session::open(1);
    s.boot();
    let callable_class = s
        .interp
        .well_known_class(well_known_classes::SAFE_CALLABLE)
        .unwrap();
    let nil = s.interp.nil();
    // `Exception`'s class variable `Tags`: its binding's value is the facility, whose
    // `#instVars : [ 'rule', 'initializer' ]` hold the callable second.
    let exception = s.interp.global(&s.heap, "Exception").unwrap();
    let bindings = s
        .heap
        .slot(exception, mt_core::layout::class_object::CLASS_VARIABLES);
    let facility = (0..s.heap.len(bindings))
        .map(|i| s.heap.slot(bindings, i))
        .find(|&binding| {
            let name = s.heap.slot(binding, mt_core::layout::global_binding::KEY);
            s.heap.bytes(name) == b"Tags"
        })
        .map(|binding| s.heap.slot(binding, mt_core::layout::global_binding::VALUE))
        .expect("Exception's Tags");
    let initializer = s.heap.slot(facility, 1);
    assert_eq!(s.heap.class_index(initializer), callable_class);
    assert_eq!(s.heap.len(initializer), safe_callable::SLOT_COUNT);
    assert_eq!(s.heap.slot(initializer, safe_callable::ENVIRONMENT), nil);
    assert_eq!(
        s.heap
            .len(s.heap.slot(initializer, safe_callable::TEMPLATE)),
        0
    );
    // `Exception`'s rule, through the facility: the table its first access makes keeps a tag.
    assert_eq!(s.int("| e | e := Error new. e tag: 42. e tag"), 42);
}
