//! A clean block described and rebuilt at the interpreter's level (ADR-T01 F row
//! H10; TESSERA's decision T18; slice tessera-hood-blocks), over the kernel image
//! built from `corpus/` and booted: `BlockClosure >> cleanParts` (`blockCleanParts`) answers a
//! clean closure's home method, its block's index and its captured values as read-only Arrays,
//! and `CompiledMethod >> cleanBlockAt:copying:` (`methodCleanBlockAtCopying`) makes a closure of
//! the block over a fresh environment of runtime-protected contexts holding the values, its
//! receiver `nil`; `blockCleanRefusal` names why a block is not clean. Every mode a doit reaches
//! answers the same — ordinary execution, a transaction's attempt, restricted and broader
//! Level 0, whose speculative attempts drop at the three rows (guards) and re-execute them
//! inline —, and the rows root what they allocate across collections, which stress forces at
//! every allocation. The image is built once per test binary.

use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock};

use mt_boot::{
    BootOptions, ValuesCompleter, build_image_bytes, compile_doit_into_image, open_image_bytes,
    plan_corpus,
};
use mt_core::layout::{block_closure, environment};
use mt_core::{Oop, Tag};
use mt_heap::{Heap, HeapConfig, Roots};
use mt_interp::Level0Form;
use mt_interp::{
    AllocContext, BigIntegerOps, CompareOp, CompileRequest, CompletionFailure, Executor, Host,
    HostError, IntegerOp, Interpreter, PrimitiveRegistry, Run, ValueSemantics,
};
use mt_sched::{Mode, Scheduler};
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

/// The kernel image as `manytalk build` makes it (ADR-009): lowered, booted, its actors drained,
/// saved — `RemoteStandInFixture`'s class side holding the stand-in its `initialize` made, whose
/// class the doits' stand-ins name.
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
        let mut s = Session::over(&lowered, None);
        let bootstrap = mt_interp::runtime::find_symbol(&s.heap, &s.interp, "bootstrap")
            .expect("SystemDictionary>>bootstrap is in the image");
        let mut boot = s
            .interp
            .new_shared_process(&mut s.heap)
            .expect("a boot process");
        // Read after the process's creation, which may collect.
        let smalltalk = s.heap.slot(
            s.heap.image_root(),
            mt_core::layout::special_objects::SMALLTALK,
        );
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
        let nil = s.interp.nil();
        assert_eq!(
            Executor::new(&mut s.interp, &mut s.heap).run_all(Some(2_000_000_000)),
            Run::Done(nil),
            "the boot's actors drain"
        );
        let roots = s
            .interp
            .persist_actors(&mut s.heap)
            .expect("every actor is idle");
        let mut meta = mt_boot::read_header(&lowered).expect("a header").meta;
        meta.flags |= mt_boot::image_flags::IMAGE_FLAG_BOOTED;
        let byte_array = s
            .interp
            .well_known_class(mt_core::layout::well_known_classes::BYTE_ARRAY)
            .expect("ByteArray");
        let state = s.values.state().to_bytes();
        let values = Arc::clone(&s.values);
        let Session { mut heap, .. } = s;
        mt_boot::save_heap(
            &mut heap,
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

/// A stand-in of the fixture's class, which a clean block may capture as any value.
const STAND_IN: &str = concat!(
    "(RemoteStandIn for: RemoteStandInFixture ",
    "oid: #[0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15] timeline: 7)"
);

impl Session {
    /// A session over the booted image under the reference executor, Level 0 in `form` when one
    /// is given (`--level0`, `--level0=broad`; ADR-022 A.1, ADR-028 A.2).
    fn open(form: Option<Level0Form>) -> Session {
        Session::over(image_bytes(), form)
    }

    fn over(bytes: &[u8], form: Option<Level0Form>) -> Session {
        let opened = open_image_bytes(bytes, HeapConfig::default().base).expect("the image opens");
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
        interp.set_host(Box::new(TestHost {
            transcript: Arc::clone(&transcript),
        }));
        interp
            .restore_actors(&heap, &persisted)
            .expect("the image's actors restore");
        if let Some(form) = form {
            interp.world.set_level0_form(form);
        }
        Session {
            heap,
            interp,
            values,
            transcript,
        }
    }

    /// Runs `source` in a process of its own and answers its value, pinned. `nil` is read again
    /// after the compilation, which may collect (under stress it does, and moves `nil`).
    fn run(&mut self, source: &str) -> Oop {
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
            &format!("[ {source} ] value"),
            nil,
            None,
            &effects,
            true,
        )
        .unwrap_or_else(|e| panic!("{source}: {e}"));
        let nil = self.interp.nil();
        let process = self
            .interp
            .spawn(&mut self.heap, nil, method, &[])
            .expect("spawn");
        let pid = Executor::new(&mut self.interp, &mut self.heap)
            .admit(process)
            .expect("admitted");
        match Executor::new(&mut self.interp, &mut self.heap).run_until(
            pid,
            Some(200_000_000),
            None,
        ) {
            Run::Done(v) => {
                self.interp.pinned().push(v);
                v
            }
            other => panic!("{source}: {other:?}\n{}", self.transcript.lock().unwrap()),
        }
    }

    /// The `printString` of `source`'s value.
    fn eval(&mut self, source: &str) -> String {
        let v = self.run(&format!("[ {source} ] value printString"));
        String::from_utf8_lossy(self.heap.bytes(v)).into()
    }
}

/// A doit's clean closure over an Integer, a String, a Symbol and a stand-in, its first block: the
/// block around it, sent `value`, is a binding block and inlined (ADR-004), as the wrappers of
/// `Session::run` and `Session::eval` are, so its temporaries are the doit's.
fn four() -> String {
    format!(
        "([ | n s y r | n := 40. s := 'clean'. y := #shipped. r := {STAND_IN}. \
         [ :x | {{ n + x. s , '!'. y. r }} ] ] value)"
    )
}

/// The parts of `four()` rebuilt and evaluated with 2.
fn rebuilt_four() -> String {
    format!(
        "([ | p | p := {} cleanParts. \
         ((p at: 1) cleanBlockAt: (p at: 2) copying: (p at: 3)) value: 2 ] value)",
        four()
    )
}

#[test]
fn a_clean_closure_is_described_and_rebuilt_in_every_mode() {
    let modes = [None, Some(Level0Form::Restricted), Some(Level0Form::Broad)];
    let four = four();
    let rebuilt = rebuilt_four();
    let cases: Vec<(String, &str)> = vec![
        // The description: read-only, the doit's first block, the four values in slot order.
        (format!("{four} cleanParts isReadOnly"), "true"),
        (format!("({four} cleanParts at: 2)"), "1"),
        (format!("({four} cleanParts at: 3) isReadOnly"), "true"),
        (format!("({four} cleanParts at: 3) size"), "4"),
        (format!("({four} cleanParts at: 3) first"), "40"),
        (
            format!("(({four} cleanParts at: 3) at: 4) == {STAND_IN}"),
            "true",
        ),
        (
            format!("({four} cleanParts at: 1) == thisContext homeMethod"),
            "true",
        ),
        // The rebuilt closure answers what the original does.
        (format!("{rebuilt} first"), "42"),
        (format!("{rebuilt} at: 2"), "'clean!'"),
        (format!("{rebuilt} at: 3"), "#shipped"),
        (format!("({rebuilt} at: 4) == {STAND_IN}"), "true"),
        (format!("({four} value: 2) first"), "42"),
        // Inside a transaction's attempt.
        (format!("(Transaction atomic: [ {rebuilt} ]) first"), "42"),
        // The refusals.
        ("[ 1 ] cleanRefusal".to_string(), "nil"),
        ("[ :x | self ] cleanRefusal".to_string(), "#receiver"),
        (
            "| var c | c := 0. [ c := c + 1 ] cleanRefusal".to_string(),
            "#mutableCell",
        ),
        ("[ thisContext ] cleanRefusal".to_string(), "#thisContext"),
        (
            "[ :x | x > 0 ifTrue: [ ^ x ]. x ] cleanRefusal".to_string(),
            "#nonLocalReturn",
        ),
        (
            "[ [ :x | self ] cleanParts ] on: CleanBlockError do: [ :e | e return: e reason ]"
                .to_string(),
            "#receiver",
        ),
        (
            format!(
                "[ ({four} cleanParts at: 1) cleanBlockAt: 2 copying: #() ] \
                 on: CleanBlockError do: [ :e | e return: e reason ]"
            ),
            // Block 1 is the receiver of on:do:, block 2 the four-value block in it.
            "#valueCount",
        ),
        (
            format!(
                "[ ({four} cleanParts at: 1) cleanBlockAt: 4 copying: #() ] \
                 on: CleanBlockError do: [ :e | e return: e reason ]"
            ),
            "#noSuchBlock",
        ),
        // A resized Array is read at its logical size (D205), its dropped tail no value.
        (
            "| k p values | k := 5. p := [ :x | x + k ] cleanParts. \
             values := Array new: 3. values at: 1 put: 37. values basicResize: 1. \
             ((p at: 1) cleanBlockAt: (p at: 2) copying: values) value: 5"
                .to_string(),
            "42",
        ),
        (
            "| k p values | k := 5. p := [ :x | x + k ] cleanParts. \
             values := Array new: 1. values at: 1 put: 37. values basicResize: 0. \
             [ (p at: 1) cleanBlockAt: (p at: 2) copying: values ] \
             on: CleanBlockError do: [ :e | e return: e reason ]"
                .to_string(),
            "#valueCount",
        ),
        // Repeated, so that Level 0 considers the loops' sends: their attempts meet the rows'
        // guards and re-execute them inline, with the same answers.
        (
            format!(
                "| p | p := {four} cleanParts. (1 to: 200) inject: 0 into: [ :sum :i | \
                 sum + (((p at: 1) cleanBlockAt: 1 copying: (p at: 3)) value: i) first ]"
            ),
            "28100",
        ),
        (
            "(1 to: 200) inject: 0 into: [ :sum :i | \
             sum + ([ :x | x + i ] cleanParts at: 3) first ]"
                .to_string(),
            "20100",
        ),
    ];
    for form in modes {
        let mut s = Session::open(form);
        for (source, expected) in &cases {
            assert_eq!(s.eval(source), *expected, "{form:?}: {source}");
        }
        let counts = s.interp.world.level0_counters().snapshot();
        let (attempts, by_guard) = (counts[1], counts[4]);
        if form.is_some() {
            assert!(attempts > 0 && by_guard > 0, "{form:?}: {counts:?}");
        } else {
            assert_eq!(attempts, 0);
        }
    }
}

#[test]
fn a_rebuilt_closures_environment_is_the_runtimes_own() {
    // Block 2 sits in block 1 of the doit and captures block 1's argument (scope level 1) and
    // the doit's temporary (level 2): its rebuilt closure's outer context is the first of two
    // fresh runtime-protected contexts chained through OUTER, each holding its level's value at
    // its last slot (the binding's index), HOME `nil`, FRAME_ID -1; the receiver is `nil`.
    let mut s = Session::open(None);
    let inner =
        "([ | a outer | a := 7. outer := [ :x | [ :y | x + y + a ] ]. outer value: 5 ] value)";
    assert_eq!(
        s.eval(&format!("({inner} cleanParts at: 3) asArray")),
        "#(5 7)"
    );
    assert_eq!(s.eval(&format!("({inner} cleanParts at: 2)")), "2");
    assert_eq!(
        s.eval(
            "| a outer | a := 7. outer := [ :x | [ :y | x + y + a ] ]. \
             (outer compiledBlock method cleanBlockAt: 2 copying: #(1 2)) value: 3"
        ),
        "6",
        "a doit's method is the doit's own: its block 2 is the nested one"
    );
    let closure = s.run(&format!(
        "| p | p := {inner} cleanParts. (p at: 1) cleanBlockAt: 2 copying: #(1 2)"
    ));
    let nil = s.interp.nil();
    let class_of = |s: &Session, oop: Oop| s.heap.class_index_of(oop);
    let context_class = s
        .interp
        .well_known_class(mt_core::layout::well_known_classes::VARIABLE_ENVIRONMENT);
    let closure_class = s
        .interp
        .well_known_class(mt_core::layout::well_known_classes::BLOCK_CLOSURE);
    assert_eq!(class_of(&s, closure), closure_class);
    assert_eq!(s.heap.slot(closure, block_closure::RECEIVER), nil);
    let level1 = s.heap.slot(closure, block_closure::OUTER_CONTEXT);
    let level2 = s.heap.slot(level1, environment::OUTER);
    for (ctx, value) in [(level1, 1), (level2, 2)] {
        assert_eq!(class_of(&s, ctx), context_class);
        assert_eq!(s.heap.tag(ctx), Tag::RUNTIME);
        assert_eq!(s.heap.slot(ctx, environment::HOME), nil);
        assert_eq!(
            s.heap.slot(ctx, environment::FRAME_ID),
            Oop::small_integer(-1).unwrap()
        );
        assert_ne!(s.heap.slot(ctx, environment::PROCESS), nil);
        let len = s.heap.len(ctx);
        assert!(len > environment::NAMED_SLOTS);
        assert_eq!(
            s.heap.slot(ctx, len - 1),
            Oop::small_integer(value).unwrap()
        );
    }
    assert_eq!(s.heap.slot(level2, environment::OUTER), nil);
    // A block that captures nothing is rebuilt without an environment.
    let bare =
        s.run("| p | p := [ :x :y | x * y ] cleanParts. (p at: 1) cleanBlockAt: 1 copying: #()");
    assert_eq!(s.heap.slot(bare, block_closure::OUTER_CONTEXT), nil);
    assert_eq!(s.heap.slot(bare, block_closure::RECEIVER), nil);
}

#[test]
fn describing_and_rebuilding_survive_collector_stress() {
    // Every allocation collects: the description's two Arrays and the rebuilt closure's contexts
    // and closure are made with the block, the values and the contexts made so far rooted.
    let mut s = Session::open(None);
    s.heap.set_gc_stress(true);
    let four = four();
    assert_eq!(
        s.eval(&format!(
            "| p | p := {four} cleanParts. (1 to: 20) inject: 0 into: [ :sum :i | | r | \
             r := ((p at: 1) cleanBlockAt: (p at: 2) copying: (p at: 3)) value: i. \
             sum + r first + (r at: 2) size + ((r at: 4) == {STAND_IN} ifTrue: [ 1 ] \
             ifFalse: [ 0 ]) ]"
        )),
        // (40 + i) + 6 + 1 for i from 1 to 20.
        "1150"
    );
    assert_eq!(
        s.eval(
            "| a | a := 7. (1 to: 20) inject: 0 into: [ :sum :i | | outer inner p | \
             outer := [ :x | [ :y | x + y + a ] ]. inner := outer value: i. \
             p := inner cleanParts. \
             sum + (((p at: 1) cleanBlockAt: (p at: 2) copying: (p at: 3)) value: 1) ]"
        ),
        // (i + 1 + 7) for i from 1 to 20.
        "370"
    );
    s.heap.set_gc_stress(false);
}
