//! Restricted Level 0 at the interpreter's level (ADR-022 B–E, H.1–H.2, I, K.3; slice WS-L1.1),
//! over the kernel image built from `corpus/`: the `Level0` mode's candidacy and issue, the
//! `Speculative` mode's run on the reference executor's one worker (helped at observation, F.4,
//! H.1), acceptance with the result substituted where the deferred reference stands (C.5, D.4),
//! the drop and the rewind for every cause (C.7) — a guard, a signal —, the resolution points
//! (D.3: a send's operands, a special send's slow path, a return, a block's creation,
//! `thisContext`), the full table (C.2), the counters (N.3), the flag off (A.4), the seeded replay
//! (F.4) and collections with attempts live (D.7, I); since slice WS-L1.2 `withoutLevelZeroDo:`'s
//! extent (N.1, F.2) and a method the predictor suppresses until the epoch moves (H.2's
//! suppression bit); since slice WS-L1.5 a refusal of the operands teaching the method's record,
//! a slot freed at its acceptance and, in the measuring build `level0-stats`, the per-method
//! attribution summing to the session's counters. An error the continuation meets while attempts
//! live (C.8 as amended, §21.4), under both forms: the program's own stands where the inline
//! execution meets it, one met once costs a replay. An attempt nothing observes is resolved within
//! a bound of its owner's steps (H.3 as amended, §26.3). Every answer is the inline execution's:
//! each doit runs with the flag and without it, and the two answers' `printString`s are equal. The
//! image is built once per test binary.

use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock};

use mt_boot::{
    BootOptions, OpenedImage, ValuesCompleter, build_image_bytes, compile_doit_into_image,
    compile_method_into_image, open_image_bytes, open_image_bytes_with, plan_corpus,
};
use mt_core::{AllocationClass, Oop, Pid};
use mt_heap::{Heap, HeapConfig, Roots};
use mt_interp::Level0Form;
use mt_interp::level0::LEVEL0_DROP_BACKOFF_MAX;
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

/// The kernel image as `manytalk build` makes it (ADR-009): the corpus lowered, then the boot phase
/// — `Smalltalk bootstrap` in a shared process, which seals the global bindings (tag 1, read
/// plainly inside an attempt, B.2), and the actors' turns drained — and the heap saved booted.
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
        let mut s = Session::over(&lowered, 1, false);
        let smalltalk = s.heap.slot(
            s.heap.image_root(),
            mt_core::layout::special_objects::SMALLTALK,
        );
        let bootstrap = mt_interp::runtime::find_symbol(&s.heap, &s.interp, "bootstrap")
            .expect("SystemDictionary>>bootstrap is in the image");
        let mut boot = s
            .interp
            .new_shared_process(&mut s.heap)
            .expect("a boot process");
        let smalltalk = if smalltalk.is_reference() {
            s.heap.slot(
                s.heap.image_root(),
                mt_core::layout::special_objects::SMALLTALK,
            )
        } else {
            smalltalk
        };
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

/// The counters of `RuntimeDiagnostics levelZero` after the mode, by name (ADR-022 N.1).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Counts {
    candidates: u64,
    attempts: u64,
    accepted: u64,
    dropped: u64,
    by_guard: u64,
    by_exception: u64,
    by_epoch: u64,
    by_cancellation: u64,
    by_pressure: u64,
    helped: u64,
    waited: u64,
    rewinds: u64,
    suppressed: u64,
    live: u64,
}

impl Counts {
    /// N.1's fourteen counts of a snapshot; since slice M9.0 the chain counters follow them
    /// (ADR-028 R.1), zero here.
    fn of(counts: [u64; mt_interp::level0::Level0Counters::COUNTS]) -> Counts {
        Counts {
            candidates: counts[0],
            attempts: counts[1],
            accepted: counts[2],
            dropped: counts[3],
            by_guard: counts[4],
            by_exception: counts[5],
            by_epoch: counts[6],
            by_cancellation: counts[7],
            by_pressure: counts[8],
            helped: counts[9],
            waited: counts[10],
            rewinds: counts[11],
            suppressed: counts[12],
            live: counts[13],
        }
    }
}

/// What [`Session::ending`] answers for a process that an unhandled exception ended.
const UNHANDLED: &str = "unhandled exception";

struct Session {
    heap: Heap,
    interp: Interpreter,
    values: Arc<Values>,
    transcript: Arc<Mutex<String>>,
}

impl Session {
    /// A session over the image under the reference executor with `seed`, restricted Level 0 on
    /// when `level0` holds (`--level0`, ADR-022 A.1).
    fn open(seed: u64, level0: bool) -> Session {
        Session::over(image_bytes(), seed, level0)
    }

    /// A session over the image under the reference executor with `seed` in Level 0's `form`
    /// (ADR-028 A.2: `--level0=broad` for [`Level0Form::Broad`]).
    fn in_form(seed: u64, form: Level0Form) -> Session {
        let session = Session::over(image_bytes(), seed, false);
        session.interp.world.set_level0_form(form);
        session
    }

    /// [`in_form`](Self::in_form) in a heap held at `words` (`--heap-fixed`, ADR-032 E.8).
    fn in_words(seed: u64, form: Level0Form, words: usize) -> Session {
        let opened = open_image_bytes_with(image_bytes(), HeapConfig::fixed(words))
            .expect("the image opens");
        let session = Session::of(opened, seed, false);
        session.interp.world.set_level0_form(form);
        session
    }

    /// [`open`](Self::open) over the image `bytes`.
    fn over(bytes: &[u8], seed: u64, level0: bool) -> Session {
        let opened = open_image_bytes(bytes, HeapConfig::default().base).expect("the image opens");
        Session::of(opened, seed, level0)
    }

    /// [`open`](Self::open) over an image opened already.
    fn of(opened: OpenedImage, seed: u64, level0: bool) -> Session {
        let persisted = opened.roots.clone();
        let heap = opened.heap;
        let values = Arc::new(opened.values);
        let sched = Arc::new(Scheduler::new(Mode::Reference { seed }).with_quantum(64));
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
        interp.world.set_level0(level0);
        Session {
            heap,
            interp,
            values,
            transcript,
        }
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
        match Executor::new(&mut self.interp, &mut self.heap).run_until(
            pid,
            Some(200_000_000),
            None,
        ) {
            Run::Done(v) if v.is_reference() => String::from_utf8_lossy(self.heap.bytes(v)).into(),
            other => panic!("{source}: {other:?}\n{}", self.transcript.lock().unwrap()),
        }
    }

    /// Runs `source` in a process of its own and answers its value, a SmallInteger — no
    /// `printString` after it, whose own candidate sends would count beside `source`'s.
    fn eval_integer(&mut self, source: &str) -> i64 {
        self.ending(source, None)
            .unwrap_or_else(|error| panic!("{source}: {error}"))
    }

    /// How a process that runs `source` ends: its value, a SmallInteger, or the words of the fatal
    /// error that ended it, [`UNHANDLED`] for an exception. `failing` makes one application
    /// allocation of the run fail, the one after that many others.
    fn ending(&mut self, source: &str, failing: Option<u64>) -> Result<i64, String> {
        let method = self.compile(&format!("[ {source} ] value"));
        let nil = self.interp.nil();
        let process = self
            .interp
            .spawn(&mut self.heap, nil, method, &[])
            .expect("spawn");
        let pid: Pid = Executor::new(&mut self.interp, &mut self.heap)
            .admit(process)
            .expect("admitted");
        if let Some(after) = failing {
            self.heap
                .inject_allocation_failure(AllocationClass::Application, after);
        }
        let run =
            Executor::new(&mut self.interp, &mut self.heap).run_until(pid, Some(200_000_000), None);
        if failing.is_some() {
            // Disarms what the run did not reach.
            self.heap
                .inject_allocation_failure(AllocationClass::Settlement, u64::MAX);
        }
        match run {
            Run::Done(v) if v.is_small_integer() => {
                Ok(v.small_integer_value().expect("an integer"))
            }
            Run::Error(error) => Err(error.to_string()),
            Run::Terminated(_) => Err(UNHANDLED.to_string()),
            other => panic!("{source}: {other:?}\n{}", self.transcript.lock().unwrap()),
        }
    }

    /// Runs `method` over `receiver` and `args` in a process of its own to its end, and answers
    /// the value.
    fn run_method(&mut self, method: Oop, receiver: Oop, args: &[Oop]) -> Oop {
        let process = self
            .interp
            .spawn(&mut self.heap, receiver, method, args)
            .expect("spawn");
        let pid = Executor::new(&mut self.interp, &mut self.heap)
            .admit(process)
            .expect("admitted");
        match Executor::new(&mut self.interp, &mut self.heap).run_until(
            pid,
            Some(200_000_000),
            None,
        ) {
            Run::Done(v) => v,
            other => panic!("{other:?}\n{}", self.transcript.lock().unwrap()),
        }
    }

    /// Recompiles `Level0Fixture class >> slowPure:` from its own source and installs the new
    /// method — a method changed: another object of the same class and selector — through
    /// `Behavior >> addSelector:withMethod:` (§28.3: the code epoch moves). The class objects and
    /// the new method are held in the interpreter's pinned handles across the allocations.
    fn recompile_slow_pure(&mut self) {
        let nil = self.interp.nil();
        let fixture = self.compile("Level0Fixture");
        let fixture = self.run_method(fixture, nil, &[]);
        self.interp.pinned().push(fixture);
        let meta = self.compile("Level0Fixture class");
        let meta = self.run_method(meta, nil, &[]);
        self.interp.pinned().push(meta);
        let effects: std::collections::BTreeMap<String, mt_bytecode::EffectCategory> = registry()
            .table()
            .into_iter()
            .map(|(name, effect)| (name.to_string(), effect))
            .collect();
        // The metaclass's place among the pinned handles: each compiled method is pushed after it
        // (slice WS-K40: the second method was compiled in the scope of the first, the last
        // handle then, until the install primitive took a method only for its own class, D141).
        let meta_at = self.interp.pinned().len() - 1;
        let method = |s: &mut Session, source: &str| {
            let meta = s.interp.pinned()[meta_at];
            let oop = compile_method_into_image(
                &mut s.heap,
                &mut s.interp,
                &s.values,
                source,
                meta,
                Some("fixtures"),
                &effects,
                false,
            )
            .unwrap_or_else(|e| panic!("{source}: {e}"));
            s.interp.pinned().push(oop);
        };
        method(
            self,
            "level0Install: aMethod self class addSelector: #slowPure: withMethod: aMethod. \
             ^ #installed",
        );
        method(
            self,
            "slowPure: anInteger | var sum | sum := 0. 1 to: 2000 do: [ :i | sum := sum + i ]. \
             ^ sum - 2001000 + anInteger",
        );
        let pinned = self.interp.pinned();
        let n = pinned.len();
        let (fixture, installer, fresh) = (pinned[n - 4], pinned[n - 2], pinned[n - 1]);
        pinned.truncate(n - 4);
        let answer = self.run_method(installer, fixture, &[fresh]);
        assert!(answer.is_reference(), "installed");
    }

    fn counts(&self) -> Counts {
        Counts::of(self.interp.world.level0_counters().snapshot())
    }

    /// The session's count `field` of `RuntimeDiagnostics levelZero` (ADR-022 N.1, ADR-028 R.1),
    /// by its name.
    fn count(&self, field: &str) -> u64 {
        let at = mt_interp::level0::Level0Counters::FIELDS
            .iter()
            .position(|f| *f == field)
            .unwrap_or_else(|| panic!("no field {field}"));
        self.interp.world.level0_counters().snapshot()[at - 1]
    }
}

/// `source`'s answer with restricted Level 0 under `seed`, checked against the inline
/// execution's answer (the flag off), with the counters of the flagged run.
fn both(seed: u64, source: &str) -> (String, Counts) {
    let inline = Session::open(seed, false).eval(source);
    let mut flagged = Session::open(seed, true);
    let answer = flagged.eval(source);
    assert_eq!(
        answer, inline,
        "{source}: the flagged answer is the inline one (§21.4)"
    );
    (answer, flagged.counts())
}

#[test]
fn independent_pure_sends_are_issued_helped_and_accepted() {
    // ADR-022 C.1, C.3, C.5, D.4, H.1: two sends of methods with a loop (`factorial`, `gcd:`) on
    // immediate receivers are candidates; under the reference executor the one worker runs each
    // attempt when the seed picks its entry or helps it at the observation, and the results are
    // substituted where the deferred references stand. The answer's `printString` (the harness's)
    // is a candidate too, whose `printOn:base:` writes the continuation's builder: a guard, and
    // the predictor suppresses it (H.2) — the only drops.
    for seed in 1..=4 {
        let (answer, counts) = both(seed, "| a b | a := 30 factorial. b := 1071 gcd: 462. a + b");
        assert_eq!(answer, "265252859812191058636308480000021");
        assert!(counts.attempts >= 2, "seed {seed}: {counts:?}");
        assert!(counts.accepted >= 2, "seed {seed}: {counts:?}");
        assert_eq!(counts.dropped, counts.by_guard, "seed {seed}: {counts:?}");
        assert_eq!(counts.dropped, counts.rewinds, "seed {seed}: {counts:?}");
        assert!(counts.suppressed >= 1, "seed {seed}: {counts:?}");
        assert_eq!(counts.live, 0, "nothing live after the run");
    }
}

#[test]
fn a_guard_drops_the_attempt_and_the_send_reexecutes_inline_at_its_position() {
    // ADR-022 B.2, C.7: `printOn:base:` is a candidate — its own code stores nothing but its
    // temporaries — whose argument is the continuation's builder, admitted (C.1), and whose write
    // into it is a guard: the attempt drops, the frame is rewound to the send, which re-executes
    // inline and writes the builder exactly once.
    let (answer, counts) = both(
        1,
        "| s | s := StringBuilder new. 12345 printOn: s base: 10. s contents",
    );
    assert_eq!(answer, "'12345'");
    assert!(counts.by_guard >= 1, "{counts:?}");
    assert!(counts.rewinds >= 1, "{counts:?}");
    assert_eq!(counts.live, 0);
}

#[test]
fn a_rewind_restores_the_operands_pending_under_the_send() {
    // ADR-022 C.7 (slice WS-L1.1): a cascade's middle part is a candidate whose attempt drops
    // (its callee writes the continuation's writer, a guard) after the cascade's last part has
    // consumed the receiver the earlier parts duplicated; the rewind rebuilds the frame's region
    // from its snapshot — temporaries and pending operands — so the parts re-execute inline on
    // the right stack.
    let source = "| writer | writer := ByteWriter new. writer nextPutUint16: 16r0102; \
                  nextPutUint32: 16r03040506; nextPutUint64: 16r0708090A0B0C0D0E. \
                  writer contents";
    for seed in 1..=3 {
        let (answer, counts) = both(seed, source);
        assert_eq!(answer, "#[1 2 3 4 5 6 7 8 9 10 11 12 13 14]");
        assert!(counts.rewinds >= 1, "seed {seed}: {counts:?}");
        assert_eq!(counts.live, 0);
    }
}

#[test]
fn a_signal_inside_the_attempt_drops_it_and_the_inline_send_signals_into_the_handler() {
    // ADR-022 B.2, §25.4: no handler runs inside an attempt; `-3 factorial` signals, the attempt
    // drops (cause `Exception`), and the inline re-execution signals into the continuation's
    // handler at the send's position.
    let (answer, counts) = both(
        1,
        "[ | a b | a := -3 factorial. b := 20 factorial. a + b ] on: Error do: [ :e | 42 ]",
    );
    assert_eq!(answer, "42");
    assert!(counts.by_exception >= 1, "{counts:?}");
    assert_eq!(counts.live, 0);
}

#[test]
fn a_negated_equality_is_decided_once_whatever_becomes_of_its_attempt() {
    // §1.7.4 (F-34.3-352, F-34.3-353): `a ~= b` between two identity objects keeps its negation
    // below the send of `=` (`FaultCompletion::Negate`). An attempt that runs it to its end is
    // accepted; one that meets a guard inside `=` — the wrapper counts its activations, a store
    // into the continuation's object — drops with the frame, and the inline run negates each answer
    // once and counts each activation once; one whose `=` answers no Boolean drops, and the inline
    // run signals.
    for seed in 1..=3 {
        let (answer, counts) = both(
            seed,
            "| n | n := ConformanceWrapper differencesOfFreshArrays: 40. n + 1",
        );
        assert_eq!(answer, "41");
        assert!(counts.accepted >= 1, "seed {seed}: {counts:?}");
        let (answer, counts) = both(
            seed,
            "| a b n m | a := ConformanceWrapper answering: false. b := ConformanceWrapper new. \
             n := ConformanceWrapper differencesFrom: a to: b repeated: 30. \
             m := ConformanceWrapper differencesFrom: b to: a repeated: 30. \
             { n + 0. m + 0. a activations. b activations }",
        );
        assert_eq!(answer, "#(30 0 30 30)");
        assert!(counts.by_guard >= 1, "seed {seed}: {counts:?}");
        let (answer, counts) = both(
            seed,
            "| a n | a := ConformanceWrapper answering: #maybe. \
             n := [ (ConformanceWrapper differencesFrom: a to: Object repeated: 30) + 0 ] \
             on: Error do: [ :e | e return: e class name ]. { n. a activations }",
        );
        assert_eq!(answer, "#(#Error 1)");
        assert!(counts.dropped >= 1, "seed {seed}: {counts:?}");
        assert_eq!(counts.live, 0);
    }
}

#[test]
fn every_resolution_point_resolves_before_its_effect() {
    // ADR-022 D.3, E.1: a special send's slow path, a send's argument, a block's creation (row 11),
    // `thisContext` (row 8), a conditional jump and the frame's return each resolve the deferred
    // reference before they act.
    for source in [
        "| a | a := 25 factorial. a + 1",
        "| a | a := 25 factorial. a printString size",
        "| a b | a := 25 factorial. b := [ a + 1 ]. b value",
        "| a c | a := 25 factorial. c := thisContext. a",
        "| a | a := 1071 gcd: 462. a = 21 ifTrue: [ #yes ] ifFalse: [ #no ]",
        "| a | a := 1071 gcd: 462. (a > 0) ifTrue: [ a ] ifFalse: [ 0 ]",
        "25 factorial",
    ] {
        let (_, counts) = both(1, source);
        assert!(counts.attempts >= 1, "{source}: {counts:?}");
        assert_eq!(counts.live, 0, "{source}");
    }
}

#[test]
fn a_full_table_runs_the_next_send_inline() {
    // ADR-022 C.2: eight slots; the ninth independent candidate send of one frame finds none and
    // runs inline — never a failure, never a wait. The answer is a short number, so that printing it
    // issues no attempts that count.
    let source = "| a b c d e f g h i | a := 20 factorial. b := 21 factorial. \
                  c := 22 factorial. d := 23 factorial. e := 24 factorial. f := 25 factorial. \
                  g := 26 factorial. h := 27 factorial. i := 28 factorial. \
                  (a + b + c + d + e + f + g + h + i) \\\\ 1000003";
    let (_, counts) = both(1, source);
    // At most eight of the nine sends ran as attempts, all accepted at the sum. Their slots are
    // freed at their acceptance (slice WS-L1.5, lever 2).
    assert!(counts.accepted <= 8, "{counts:?}");
    assert!(counts.candidates > counts.attempts, "{counts:?}");
}

#[test]
fn without_level_zero_do_turns_candidacy_off_for_its_extent_on_every_exit() {
    // ADR-022 N.1, F.2 (slice WS-L1.2): no candidate inside the extent — nested extents
    // included —, and the extent ends however the block ends: after a normal return and after an
    // exception's unwinding through it the process's sends are candidates again (counted under the
    // flag; nothing is counted without it, so the answers agree).
    let source = "| inside before after again | \
                  before := RuntimeDiagnostics levelZero. \
                  RuntimeDiagnostics withoutLevelZeroDo: [ \
                      RuntimeDiagnostics withoutLevelZeroDo: [ 30 factorial ]. 31 factorial ]. \
                  [ RuntimeDiagnostics withoutLevelZeroDo: [ 32 factorial. Error signal: 'out' ] ] \
                      on: Error do: [ :e | e return: nil ]. \
                  after := RuntimeDiagnostics levelZero. \
                  inside := (after at: 2) - (before at: 2). \
                  33 factorial. \
                  again := (RuntimeDiagnostics levelZero at: 2) - (after at: 2). \
                  { inside. again > 0 or: [ RuntimeDiagnostics levelZeroMode == #disabled ] }";
    for seed in 1..=3 {
        let (answer, counts) = both(seed, source);
        assert_eq!(answer, "#(0 true)", "seed {seed}: {counts:?}");
        assert_eq!(counts.live, 0);
    }
    // A block that takes an argument is refused before effect.
    let (answer, _) = both(
        1,
        "[ RuntimeDiagnostics withoutLevelZeroDo: [ :x | x ] ] on: InvalidArgument \
         do: [ :e | e return: #refused ]",
    );
    assert_eq!(answer, "#refused");
}

#[test]
fn a_method_suppressed_until_the_epoch_moves_is_no_candidate_any_more() {
    // ADR-022 H.2 (slice WS-L1.2): a method whose every attempt a guard drops is suppressed after
    // each drop for 2, 4, … 2^cap candidacies — counted down on its cache entry's suppression
    // bit, each a candidacy the predictor suppressed —, then until the epoch moves, when its byte
    // has neither bit and its sends count nothing: about cap + 1 guard drops teach the lessons
    // (the attempts issued before a lesson arrives are abandoned by its rewind), the suppressed
    // candidacies are about the back-off's 2 + 4 + … + 2^cap, and fewer than 3000 sends were
    // candidates. The cap of a drop's lesson is 2 since slice WS-L1.5 (lever 3), 10 before.
    let cap = LEVEL0_DROP_BACKOFF_MAX;
    let lessons = u64::from(cap) + 1;
    let backoff: u64 = (1..=cap).map(|k| 1u64 << k).sum();
    let source = "| s | s := StringBuilder new. \
                  1 to: 3000 do: [ :i | 7 printOn: s base: 10 ]. s size";
    let (answer, counts) = both(1, source);
    assert_eq!(answer, "3000");
    assert!(
        (lessons - 1..=lessons + 3).contains(&counts.by_guard),
        "{counts:?}"
    );
    assert_eq!(
        counts.dropped,
        counts.by_guard + counts.by_cancellation,
        "{counts:?}"
    );
    assert!(counts.suppressed >= backoff * 9 / 10, "{counts:?}");
    assert!(
        counts.candidates < 3000,
        "the suppressed method stops counting: {counts:?}"
    );
    assert_eq!(counts.live, 0);
}

/// The busy writer's phase of the site tests (ADR-028 J.4 item 2): `Level0ProgressTest class >>
/// invalidated:reading:writing:`'s 100 candidate sends of `Level0Fixture slowPure:`, each
/// segment buffering a write and reading a cell a busy writer keeps changing.
const INVALIDATED: &str = "| cell sink stop writer total | \
    cell := SharedStorage size: 1 initial: 0. sink := SharedStorage size: 2 initial: 0. \
    stop := SharedStorage size: 1 initial: 0. \
    writer := Task execute: [ Level0ProgressTest busyWriterOf: cell until: stop ]. \
    total := Level0ProgressTest invalidated: 100 reading: cell writing: sink. \
    stop at: 1 put: 1. writer observation value. total";

/// The same site without a writer: 50 sends at `invalidated:reading:writing:`'s send.
const QUIET: &str = "| cell sink | cell := SharedStorage size: 1 initial: 0. \
    sink := SharedStorage size: 2 initial: 0. \
    Level0ProgressTest invalidated: 50 reading: cell writing: sink";

/// The callee at another site — the doit's own loop —, 30 sends.
const ELSEWHERE: &str = "| var sum | sum := 0. \
    1 to: 30 do: [ :i | sum := sum + (Level0Fixture slowPure: 1) ]. sum";

#[test]
fn a_recovery_teaches_its_site_which_stays_suppressed_apart_from_the_methods_other_sites() {
    // ADR-028 J.4 items 1–3, R.1 (slice WS-L2.3), under `--level0=broad` and the reference
    // executor. (1) A busy writer invalidates the segments of one site: each recovery by
    // interference teaches the site as a drop does — suppressed for 2, then 4 candidacies, then
    // until the callee changes —, so the site stops opening segments after its third lesson
    // (without the lesson every segment the method's own back-off lets through recovers). (2)
    // The site stays suppressed without the writer, and (J.4 item 3) after the code epoch moved:
    // the lesson is the callee's, not the epoch's. (3) The callee at another site still opens
    // segments: a site's lesson leaves the method's byte alone. (4) The reset forgets the lesson:
    // the site opens segments again. (5) Learnt again, the lesson goes once the callee changes:
    // `Level0Fixture class >> slowPure:` recompiled is a method without a lesson.
    for seed in 1..=3 {
        let mut s = Session::in_form(seed, Level0Form::Broad);
        let recovered = s.count("recoveredByInterference");
        assert_eq!(s.eval_integer(INVALIDATED), 100, "seed {seed}");
        let lessons = s.count("recoveredByInterference") - recovered;
        assert!(
            (1..=4).contains(&lessons),
            "seed {seed}: the site learnt after its recoveries, {lessons} of them"
        );
        // The segments the doit `source` opened, its answer checked: the site's alone, as the
        // doit's own sends are no candidates and nothing prints its answer.
        let at_site = |s: &mut Session, source: &str, answer: i64| {
            let segments = s.count("segments");
            assert_eq!(s.eval_integer(source), answer, "seed {seed}");
            s.count("segments") - segments
        };
        // With fewer than three lessons the site's countdown may still let one segment open.
        let quiet = at_site(&mut s, QUIET, 50);
        assert!(
            quiet <= u64::from(lessons < 3),
            "seed {seed}: the suppressed site opened {quiet} segments"
        );
        s.interp.bump_code_epoch();
        let after_epoch = at_site(&mut s, QUIET, 50);
        assert!(
            after_epoch <= u64::from(lessons < 3),
            "seed {seed}: the lesson outlives the epoch ({after_epoch} segments)"
        );
        let elsewhere = at_site(&mut s, ELSEWHERE, 30);
        assert!(
            elsewhere >= 1,
            "seed {seed}: the method's other site still speculates"
        );
        assert_eq!(s.eval("RuntimeDiagnostics resetLevelZeroPredictor"), "nil");
        let reset = at_site(&mut s, QUIET, 50);
        assert!(
            reset >= 1,
            "seed {seed}: the reset forgot the site's lesson"
        );
        // Taught again, then the callee recompiled: a new method, afresh.
        assert_eq!(s.eval_integer(INVALIDATED), 100, "seed {seed}");
        let taught = at_site(&mut s, QUIET, 50);
        assert!(taught <= 1, "seed {seed}: taught again ({taught} segments)");
        s.recompile_slow_pure();
        let changed = at_site(&mut s, QUIET, 50);
        assert!(
            changed >= 1,
            "seed {seed}: the changed callee starts without the lesson"
        );
        assert_eq!(s.counts().live, 0, "seed {seed}");
    }
}

#[test]
fn a_methods_lesson_outlives_the_epoch_until_the_reset() {
    // ADR-028 J.4 item 3, R.1 (slice WS-L2.3), under `--level0`: a method a guard drops at every
    // attempt is suppressed until it changes — the code epoch moving keeps its lesson, so the
    // sends after it are no candidates (C9.1's `prd1`; until slice WS-L2.3 the epoch started its
    // record afresh) —, and `RuntimeDiagnostics resetLevelZeroPredictor` forgets it, the method a
    // candidate again on the worker that ran it at once.
    let source = "| s | s := StringBuilder new. \
                  1 to: 300 do: [ :i | 7 printOn: s base: 10 ]. s size";
    let mut s = Session::open(1, true);
    assert_eq!(s.eval_integer(source), 300);
    let taught = s.counts();
    assert!(taught.by_guard >= 1, "{taught:?}");
    s.interp.bump_code_epoch();
    assert_eq!(s.eval_integer(source), 300);
    let after_epoch = s.counts();
    assert_eq!(
        after_epoch.attempts, taught.attempts,
        "no attempt after the epoch moved: {after_epoch:?}"
    );
    assert_eq!(s.eval("RuntimeDiagnostics resetLevelZeroPredictor"), "nil");
    assert_eq!(s.eval_integer(source), 300);
    let after_reset = s.counts();
    assert!(
        after_reset.attempts > after_epoch.attempts,
        "a candidate again after the reset: {after_reset:?}"
    );
    assert_eq!(after_reset.live, 0);
}

#[test]
fn a_receiver_never_admissible_teaches_its_methods_record() {
    // ADR-022 C.1 item 2, H.2 as slice WS-L1.5 amends them (lever 1): `OrderedCollection >> at:`
    // reads its receiver's slots, and a collection of the process's own is no receiver an
    // attempt may read, so every candidacy of the send is refused. The refusal teaches the
    // method's record as a drop does — suppressed for 2, then 4 candidacies, then (with lever 3's
    // cap of 2) until the epoch moves —, so that a few refusals stand for the 300 sends; before,
    // each send paid the whole candidacy test and was refused.
    let source = "| oc var sum | oc := OrderedCollection new. \
                  1 to: 300 do: [ :i | oc addLast: i ]. \
                  sum := 0. 1 to: 300 do: [ :i | sum := sum + (oc at: i) ]. sum";
    for seed in 1..=2 {
        let (answer, counts) = both(seed, source);
        assert_eq!(answer, "45150", "seed {seed}");
        let refused = counts.candidates - counts.suppressed - counts.attempts;
        assert!(refused < 40, "seed {seed}: {counts:?}");
        assert!(counts.suppressed >= 6, "seed {seed}: {counts:?}");
        assert_eq!(counts.live, 0);
    }
}

#[test]
fn an_accepted_slot_is_freed_at_its_acceptance() {
    // ADR-022 D.5 as slice WS-L1.5 amends it (lever 2): an accepted slot is freed at its
    // acceptance — its result substituted everywhere the deferred reference can stand —, so a
    // loop whose candidate sends are each observed before the next issues more attempts than the
    // table has slots from one frame; before, a resolved slot stayed until its frame returned,
    // and the ninth send of the loop found the table full until the loop's frame returned.
    let source = "| var sum | sum := 0. 1 to: 40 do: [ :i | sum := sum + (i + 20) factorial ]. sum";
    for seed in 1..=3 {
        let (_, counts) = both(seed, source);
        assert!(counts.attempts > 9, "seed {seed}: {counts:?}");
        assert_eq!(
            counts.attempts,
            counts.accepted + counts.dropped,
            "{counts:?}"
        );
        assert_eq!(counts.live, 0);
    }
}

#[test]
fn the_sessions_predictor_tables_follow_the_images_methods() {
    // Slice WS-K82 (the size audit's F3 to F5): an interpreter over an image sizes Level 0's
    // predictor tables from the image's methods at its start — counted as `ImageView` counts
    // them —, a record per four methods and a shared word per method, rounded up; today's image
    // is above the floor. The same image gives the same sizes, so a seed's trace does not move
    // from one session to the next.
    use mt_interp::level0_predictor::{Level0Sizes, image_methods};
    let s = Session::open(1, true);
    let methods = mt_boot::ImageView::new(&s.heap)
        .expect("the image's view")
        .method_count();
    assert_eq!(image_methods(&s.heap), methods);
    let sizes = s.interp.world.level0_sizes();
    assert_eq!(sizes, Level0Sizes::for_methods(methods));
    assert!(
        sizes.records > Level0Sizes::FLOOR.records && sizes.lessons > Level0Sizes::FLOOR.lessons,
        "{methods} methods: {sizes:?}"
    );
    assert_eq!(s.interp.world.level0_lessons().entries(), sizes.lessons);
    let t = Session::in_form(2, Level0Form::Broad);
    assert_eq!(
        t.interp.world.level0_sizes(),
        sizes,
        "the same image, the same sizes"
    );
}

#[test]
fn a_method_whose_predictor_set_other_methods_lessons_fill_is_still_a_candidate() {
    // ADR-022 H.2 as slice WS-K69 amends it (ADR-029 K row 6's replacement rule), under both
    // forms. The predictor's two-way sets are chosen by a hash of the class index and the
    // selector, so a method shares its set with methods it has nothing to do with; with 654
    // classes `Level0Fixture class` (index 654 + its class's) put `slowPure:` in the set that two
    // lessons of `Conformance-LevelZero`'s harness held (`SequenceableCollection >> do:` refused,
    // `ArrayedCollection class >> with:with:with:with:` four times zero overlap), the method got
    // no record, was never a candidate, and seven of the suite's scripted tests waited for ever
    // for a checkpoint of its chain. The same condition forced, whatever the class count: both
    // ways of the set hold other methods' countdowns before the method's first send; the method
    // is placed all the same — the way with the shorter countdown given —, and its sends issue
    // attempts (restricted) and open segments (broad). The answer is the inline one either way.
    for form in [Level0Form::Restricted, Level0Form::Broad] {
        let mut s = Session::in_form(1, form);
        let nil = s.interp.nil();
        let meta = s.compile("Level0Fixture class");
        let meta = s.run_method(meta, nil, &[]);
        let selector = mt_interp::runtime::find_symbol(&s.heap, &s.interp, "slowPure:")
            .expect("Level0Fixture class >> slowPure: is in the image");
        s.interp
            .level0_crowd_predictor_set(&s.heap, meta, selector)
            .expect("the set crowded");
        let (attempts, segments) = (s.counts().attempts, s.count("segments"));
        assert_eq!(s.eval_integer(ELSEWHERE), 30, "{form:?}");
        let counts = s.counts();
        assert!(
            counts.attempts > attempts,
            "{form:?}: slowPure: issued no attempt: {counts:?}"
        );
        if form == Level0Form::Broad {
            assert!(
                s.count("segments") > segments,
                "{form:?}: slowPure: opened no segment"
            );
        }
        assert_eq!(counts.live, 0, "{form:?}");
    }
}

#[cfg(feature = "level0-stats")]
#[test]
fn the_per_method_attribution_sums_to_the_session_counters() {
    // Slice WS-L1.5's measuring build (`level0-stats`): the per-method counts of the reference
    // executor's one worker sum to `RuntimeDiagnostics levelZero`'s, cause by cause, every
    // candidacy ends suppressed, refused or issued, and the rows name their methods.
    use mt_interp::level0_stats::MethodStats;
    for (seed, source) in [
        (1, "| a b | a := 30 factorial. b := 1071 gcd: 462. a + b"),
        (
            2,
            "| s | s := StringBuilder new. 1 to: 40 do: [ :i | i printOn: s base: 10 ]. s size",
        ),
        (
            1,
            "[ | a b | a := -3 factorial. b := 20 factorial. a + b ] on: Error do: [ :e | 42 ]",
        ),
        (
            3,
            "| oc var sum | oc := OrderedCollection new. 1 to: 30 do: [ :i | oc addLast: i ]. \
             sum := 0. 1 to: 30 do: [ :i | sum := sum + (oc at: i) ]. sum",
        ),
        (
            1,
            "| a b c d e f g h i | a := 20 factorial. b := 21 factorial. c := 22 factorial. \
             d := 23 factorial. e := 24 factorial. f := 25 factorial. g := 26 factorial. \
             h := 27 factorial. i := 28 factorial. a + b + c + d + e + f + g + h + i",
        ),
    ] {
        let mut session = Session::open(seed, true);
        session.eval(source);
        let counts = session.counts();
        let rows = session.interp.level0_stats().rows();
        let mut sum = MethodStats::default();
        for (_, row) in &rows {
            sum.add(row);
            assert_eq!(
                row.candidates,
                row.suppressed + row.refused_total() + row.attempts,
                "{source}: {row:?}"
            );
        }
        assert_eq!(sum.candidates, counts.candidates, "{source}");
        assert_eq!(sum.suppressed, counts.suppressed, "{source}");
        assert_eq!(sum.attempts, counts.attempts, "{source}");
        assert_eq!(sum.accepted, counts.accepted, "{source}");
        assert_eq!(
            sum.dropped,
            [
                counts.by_guard,
                counts.by_exception,
                counts.by_epoch,
                counts.by_cancellation,
                counts.by_pressure
            ],
            "{source}"
        );
        assert_eq!(sum.rewinds, counts.rewinds, "{source}");
        assert!(sum.accepted >= sum.zero_overlap, "{source}");
        assert!(
            rows.iter().all(|(name, _)| name.contains(">>")),
            "{source}: {rows:?}"
        );
        assert!(
            rows.iter()
                .any(|(name, row)| name.ends_with(">>factorial") && row.attempts > 0)
                || !source.contains("factorial"),
            "{source}: {rows:?}"
        );
    }
}

#[test]
fn the_flag_off_considers_no_candidate() {
    // ADR-022 A.4, F.6: without the flag the `Level0` mode never runs.
    let mut s = Session::open(1, false);
    s.eval("| a b | a := 30 factorial. b := 1071 gcd: 462. a + b");
    assert_eq!(s.counts(), Counts::default());
}

#[test]
fn a_seed_replays_the_same_interleaving() {
    // ADR-022 F.4, A.2: under `--reference --level0` the attempt's entry is one more decision the
    // seed draws; two runs of one seed agree on every count.
    let source = "| a b c | a := 30 factorial. b := 1071 gcd: 462. c := 40 factorial. a + b + c";
    for seed in [1, 7, 23] {
        let (_, first) = both(seed, source);
        let (_, second) = both(seed, source);
        assert_eq!(first, second, "seed {seed}");
    }
}

#[test]
fn collections_with_attempts_live_trace_the_table_and_the_shells() {
    // ADR-022 D.7, I: a collection at every allocation (the heap's stress mode) while attempts
    // are issued, preempted (a quantum of 64), run, done and accepted: the table's snapshots,
    // results and shells are traced with their owner, a running shell with its worker.
    let source = "| a b c | a := 18 factorial. b := 1071 gcd: 462. c := 15 factorial. \
                  (a + b + c) printString";
    let inline = Session::open(3, false).eval(source);
    let mut flagged = Session::open(3, true);
    flagged.heap.set_gc_stress(true);
    let answer = flagged.eval(source);
    flagged.heap.set_gc_stress(false);
    assert_eq!(answer, inline);
    let counts = flagged.counts();
    assert!(counts.accepted >= 1, "{counts:?}");
    assert_eq!(counts.live, 0);
}

/// The two forms of the flag.
const FORMS: [Level0Form; 2] = [Level0Form::Restricted, Level0Form::Broad];

#[test]
fn an_error_after_a_send_that_signals_is_never_met() {
    // ADR-022 C.8 as amended, §21.4, §25.4: the inline execution signals at `copyFrom:to:` and
    // never comes to the allocation, whose element count is beyond the limit, a fatal error. The
    // continuation comes to it while the attempt lives: it goes back to the send, which signals
    // into the handler, whichever state the attempt is in.
    let source = "[ Array new: 1. 'abc' copyFrom: 5 to: 9. (Array new: SmallInteger maxVal) size ] \
                  on: SubscriptOutOfBounds do: [ :e | e return: e index ]";
    assert_eq!(Session::open(1, false).ending(source, None), Ok(5));
    for form in FORMS {
        for seed in 1..=6 {
            let mut s = Session::in_form(seed, form);
            assert_eq!(s.ending(source, None), Ok(5), "{form:?}, seed {seed}");
            assert!(s.count("rewinds") >= 1, "{form:?}, seed {seed}");
            assert_eq!(s.count("liveAttempts"), 0, "{form:?}, seed {seed}");
        }
    }
}

#[test]
fn an_error_of_the_program_is_met_again_after_one_replay_and_stands() {
    // ADR-022 C.8 as amended: the error the inline execution ends with ends the flagged one, in
    // the same words. The frame of the three sends speculates no more after the first replay, so
    // that there is no second: with attempts issued again each would be rewound to in turn.
    let source = "| a b c | Array new: 1. a := Level0Fixture slowPure: 1. \
                  b := Level0Fixture slowPure: 2. c := Level0Fixture slowPure: 3. \
                  (Array new: SmallInteger maxVal) size + a + b + c";
    let inline = Session::open(1, false).ending(source, None);
    assert!(
        inline.as_ref().is_err_and(|e| e.contains("element count")),
        "{inline:?}"
    );
    for form in FORMS {
        for seed in 1..=6 {
            let mut s = Session::in_form(seed, form);
            assert_eq!(s.ending(source, None), inline, "{form:?}, seed {seed}");
            assert_eq!(s.count("attempts"), 3, "{form:?}, seed {seed}");
            assert_eq!(s.count("liveAttempts"), 0, "{form:?}, seed {seed}");
            match form {
                Level0Form::Broad => assert_eq!(s.count("recovered"), 1, "seed {seed}"),
                _ => assert_eq!(s.count("rewinds"), 1, "seed {seed}"),
            }
        }
    }
}

#[test]
fn an_allocation_that_fails_once_costs_a_replay_where_an_attempt_lives() {
    // ADR-022 C.8 as amended, with the heap's injected failure: each application allocation of the
    // run fails once, in turn. Without the flag every one ends the process. With it, one met while
    // an attempt lives is not met again: the frame stands as at the send — the receiver pending
    // under it, which the cascade's last part has consumed since, too — and the answer is the
    // inline execution's, its stores made once. One met before the send, or behind a barrier — for
    // restricted Level 0 the stores of the second program —, ends the process as without the flag:
    // by the error, or by the exception that the creation of the SharedStorage signals for it.
    // Each program: its answer, and how many of its allocations an attempt lives beside at least,
    // under restricted and under broader Level 0.
    let programs = [
        (
            "| f a b | Array new: 1. f := Level0Fixture slowPure: 1. a := Array new: 3. \
             b := Array with: a size with: 5. f + (b at: 2) + a size",
            9,
            [2, 2],
        ),
        (
            "| cell log f a | cell := SharedStorage size: 1 initial: 0. log := Array with: 0. \
             f := Level0Fixture slowPure: 1. log at: 1 put: (log at: 1) + 1. \
             cell at: 1 put: (cell at: 1) + 1. a := Array new: 3. \
             (cell at: 1) * 100 + ((log at: 1) * 10) + f",
            111,
            [0, 1],
        ),
        (
            "| f a | Array new: 1. f := Level0Fixture slowPure: 1; slowPure: 2. \
             a := Array new: 3. f + a size",
            5,
            [1, 1],
        ),
    ];
    for (source, answer, beside) in programs {
        for (form, beside) in FORMS.into_iter().zip(beside) {
            let mut replays = 0;
            for after in 0.. {
                let inline = Session::open(1, false).ending(source, Some(after));
                let Err(error) = inline else {
                    assert_eq!(inline, Ok(answer), "{source}");
                    break;
                };
                let expected = error.contains("injected") || error == UNHANDLED;
                assert!(expected, "{source}: {error}");
                let mut s = Session::in_form(1, form);
                let ending = s.ending(source, Some(after));
                let what = format!("{form:?}, allocation {after}: {source}");
                if ending.is_ok() {
                    assert_eq!(ending, Ok(answer), "{what}");
                    assert!(s.count("rewinds") + s.count("recovered") >= 1, "{what}");
                    replays += 1;
                } else {
                    assert_eq!(ending, Err(error), "{what}");
                }
                assert_eq!(s.count("liveAttempts"), 0, "{what}");
            }
            assert!(replays >= beside, "{form:?}, {replays} replays: {source}");
        }
    }
}

#[test]
fn the_replay_after_an_error_starts_from_what_the_send_found() {
    // ADR-022 C.7, C.8 as amended: one program for each thing the rewind restores or takes back.
    // As above each allocation of a run fails once, in turn; where the program goes on, its answer
    // is the inline execution's. Each: what is at stake, the program, its answer, whether an
    // attempt lives beside the allocation under restricted Level 0, whose barriers are stores into
    // the heap; one does under broader Level 0 in each. A literal block sent `value:` has no frame
    // of its own, and creating a block is a barrier: so `beside` makes the blocks `b` and `c` in
    // another frame than the body's.
    let slow = "Level0Fixture slowPure:";
    let beside = |b: &str, c: &str, body: &str| {
        format!("| p q k | p := {b}. q := {c}. k := [ :b :c | | f r | {body} ]. ")
    };
    let programs = [
        (
            "a temporary assigned after the send",
            format!("| var t f | t := 1. f := {slow} 1. t := t + 10. Array new: 3. t * 100 + f"),
            1101,
            true,
        ),
        (
            "the operands pending under the send",
            format!(
                "| a | a := Array with: 7 with: ({slow} 1) with: (Array new: 3) size. \
                 (a at: 1) * 100 + ((a at: 2) * 10) + (a at: 3)"
            ),
            713,
            true,
        ),
        (
            "the frames above the send's",
            beside(
                "[ :x | x value + 2 ]",
                "[ (Array new: 3) size ]",
                &format!("f := {slow} 1. r := b value: c. r * 10 + f"),
            ) + "k value: p value: q",
            51,
            true,
        ),
        (
            "the handlers of those frames",
            beside(
                "[ (Array new: 3) size ]",
                "[ :e | e return: 50 ]",
                &format!("f := {slow} 1. r := b on: ZeroDivide do: c. f + (r // 0)"),
            ) + "[ k value: p value: q ] on: ZeroDivide do: [ :e | e return: 9 ]",
            9,
            true,
        ),
        (
            // A masked process issues nothing: the second pass has its attempt.
            "the mask of a cleanup",
            beside(
                "[ 4 ]",
                "[ Array new: 3 ]",
                &format!("f := {slow} 1. r := b ensure: c. r * 10 + f"),
            ) + "(k value: p value: q) + (k value: p value: q)",
            82,
            true,
        ),
        (
            "the later sends, in the same frame",
            format!(
                "| a b c | a := {slow} 1. b := {slow} 2. c := {slow} 3. Array new: 3. \
                 a * 100 + (b * 10) + c"
            ),
            123,
            true,
        ),
        (
            "a later send in a frame above",
            beside(
                &format!("[ :x | | g | g := {slow} x. (Array new: 3) size + g ]"),
                "2",
                &format!("f := {slow} 1. r := b value: c. r * 10 + f"),
            ) + "k value: p value: q",
            51,
            true,
        ),
        (
            "a variable that a block assigns",
            format!(
                "| var n p k | n := 0. p := [ n := n + 1 ]. \
                 k := [ :b | | f | f := {slow} 1. b value. Array new: 3. f ]. \
                 (k value: p) + (n * 10)"
            ),
            11,
            false,
        ),
        (
            "an element of an Array",
            format!(
                "| log f | log := Array with: 0. f := {slow} 1. log at: 1 put: (log at: 1) + 1. \
                 Array new: 3. (log at: 1) * 10 + f"
            ),
            11,
            false,
        ),
    ];
    for (what, body, answer, restricted) in programs {
        let source = format!("Array new: 1. [ {body} ] value");
        for (form, lives) in FORMS.into_iter().zip([restricted, true]) {
            let mut replays = 0;
            for after in 0.. {
                let mut s = Session::in_form(1, form);
                let ending = s.ending(&source, Some(after));
                assert_eq!(s.count("liveAttempts"), 0, "{form:?}, {what}, {after}");
                let taken_back = s.count("rewinds") + s.count("recovered") > 0;
                match Session::open(1, false).ending(&source, Some(after)) {
                    Ok(inline) => {
                        // The run has no such allocation any more.
                        assert_eq!((inline, ending), (answer, Ok(answer)), "{form:?}, {what}");
                        break;
                    }
                    Err(_) if ending.is_ok() => {
                        assert_eq!(ending, Ok(answer), "{form:?}, {what}, allocation {after}");
                        assert!(taken_back, "{form:?}, {what}, allocation {after}");
                        if what == "the mask of a cleanup" {
                            assert_eq!(s.count("attempts"), 2, "{form:?}, allocation {after}");
                        }
                        replays += 1;
                    }
                    Err(error) => {
                        assert_eq!(ending, Err(error), "{form:?}, {what}, allocation {after}");
                    }
                }
            }
            assert!(
                replays >= u32::from(lives),
                "{form:?}, {what}: {replays} replays"
            );
        }
    }
}

#[test]
fn what_only_a_rewind_point_keeps_is_no_lack_of_memory() {
    // ADR-022 C.8 as amended, C.7: the program lets its first array go before it makes the second,
    // and the heap holds either, not both. The attempt's rewind point keeps the first, so that the
    // second allocation runs out of memory while the slot lives; the inline execution has room, and
    // so has the replay. In the second case the loop between them lets the attempt end first: its
    // slot, and with it the rewind point, lives until the result is observed.
    for rounds in [0, 20_000] {
        let source = format!(
            "| var big var n f | n := 0. big := Array new: 6000000. \
             f := Level0Fixture slowPure: 1. big := nil. \
             1 to: {rounds} do: [ :i | n := n + 1 ]. big := Array new: 6000001. big size + f"
        );
        for form in [Level0Form::Off, FORMS[0], FORMS[1]] {
            // Room for the kernel (4.5 million words on 2027-01-02) and one array, not for two.
            let mut s = Session::in_words(1, form, 12 << 20);
            assert_eq!(
                s.ending(&source, None),
                Ok(6_000_002),
                "{form:?}, {rounds} rounds"
            );
            assert_eq!(s.count("liveAttempts"), 0, "{form:?}, {rounds} rounds");
        }
    }
}

#[test]
fn a_large_integer_that_only_a_rewind_point_keeps_is_no_lack_of_memory() {
    // As above with an Integer of 45 MB in a heap of 96, whose arithmetic answers no room by a
    // failure that its method signals: the signal would resolve the attempt and stand.
    let source = "| var big f | Array new: 1. big := 1 bitShift: 360000000. \
                  f := Level0Fixture slowPure: 1. big := nil. big := 1 bitShift: 360000008. \
                  big > 0 ifTrue: [ f ] ifFalse: [ 0 ]";
    for form in [Level0Form::Off, FORMS[0], FORMS[1]] {
        let mut s = Session::in_words(1, form, 12 << 20);
        assert_eq!(s.ending(source, None), Ok(1), "{form:?}");
        assert_eq!(s.count("liveAttempts"), 0, "{form:?}");
    }
    // A failure of the program itself is signalled as before, after one replay.
    let zero = "| big f | big := 1 bitShift: 100. f := Level0Fixture slowPure: 1. \
                [ big // 0 ] on: ZeroDivide do: [ :e | e return: f + 6 ]";
    for form in [Level0Form::Off, FORMS[0], FORMS[1]] {
        assert_eq!(
            Session::in_form(1, form).ending(zero, None),
            Ok(7),
            "{form:?}"
        );
    }
}

#[test]
fn a_loop_that_observes_nothing_does_not_keep_the_send_before_it_from_signalling() {
    // ADR-022 H.3 as amended, §26.3: the inline execution signals at `copyFrom:to:` and never comes
    // to the loop, which ends in no execution. Nothing in the first two is a barrier or observes;
    // the third reads an Array, which is no barrier either (E.3).
    for body in [
        "[ true ] whileTrue. 1",
        "[ i = 5 ] whileFalse: [ i := i + 0 ]. i",
        "[ (a at: 1) isNil ] whileTrue. 1",
    ] {
        let source = format!(
            "| a | a := Array new: 1. [ | var i | i := 0. 'abc' copyFrom: 5 to: 9. {body} ] \
             on: SubscriptOutOfBounds do: [ :e | e return: e index ]"
        );
        assert_eq!(Session::open(1, false).ending(&source, None), Ok(5));
        for form in FORMS {
            for seed in 1..=3 {
                let mut s = Session::in_form(seed, form);
                assert_eq!(s.ending(&source, None), Ok(5), "{form:?}, {seed}: {body}");
                assert_eq!(s.count("liveAttempts"), 0, "{form:?}, {seed}: {body}");
            }
        }
    }
}

#[test]
fn the_bound_accepts_an_attempt_where_the_continuation_stands() {
    // ADR-022 H.3 as amended, D.4: the loop runs past the bound with the send's result an operand
    // of an expression begun before it. The attempt is accepted there, its result put in the
    // operand's place, and the loop goes on from where it was: every round is counted once, and
    // nothing is replayed.
    let source = "| var n f | Array new: 1. n := 0. f := Level0Fixture slowPure: 1. \
                  f + (n = 0 ifTrue: [ 1 to: 200000 do: [ :i | n := n + 1 ]. n ] ifFalse: [ 0 ])";
    for form in FORMS {
        for seed in 1..=3 {
            let mut s = Session::in_form(seed, form);
            assert_eq!(s.ending(source, None), Ok(200_001), "{form:?}, seed {seed}");
            assert_eq!(s.count("accepted"), 1, "{form:?}, seed {seed}");
            assert_eq!(s.count("rewinds"), 0, "{form:?}, seed {seed}");
        }
    }
}

#[test]
fn an_owner_resolves_its_attempts_before_it_waits_for_a_transactions_grant() {
    // ADR-022 H.3 as amended, §26.3, §4.16.6: a transaction lends a cell, or a region, and holds it
    // until the reader's handler sets the flag. The reader's copy signals into that handler, and
    // the read after it, which waits for the grant, is never made. What ends a park is the end of
    // the run, so the three reads show the rule whoever parks: a shared cell's queue, a bytecode's
    // `ReExecute` frame, a primitive's `Resend` frame. In the last program the reader sets the flag
    // itself, beside an attempt: a chain has the write buffered until it is resolved.
    let cell = "control := SharedStorage managedSize: 1 initial: 40. lent := control readWrite. \
                request := BorrowRequest exclusive: control footprint.";
    let field = "control := SharedRegion create. \
                 lent := control allocateDuring: [ Level0Fixture datum: 1 ]. \
                 request := BorrowRequest exclusive: control control wholeRegionFootprint.";
    let programs = [
        (
            cell,
            "refusedBeforeTheCellOf: lent telling: flag",
            "#refused",
        ),
        (
            field,
            "refusedBeforeTheFieldOf: lent telling: flag",
            "#refused",
        ),
        (
            field,
            "refusedBeforeTheSlotOf: lent telling: flag",
            "#refused",
        ),
        (cell, "tellBeforeTheCellOf: lent telling: flag", "43"),
    ];
    for (setup, body, answer) in programs {
        let source = format!(
            "| control lent request flag reader answers | {setup} \
             flag := SharedStorage size: 1 initial: 0. \
             reader := Task execute: [ Level0WaitTest {body} ]. \
             answers := Transaction atomic: [ \
                 #(1) parallelCollect: [ :i | Level0WaitTest holdUntil: flag ] under: request ]. \
             {{ answers at: 1. reader observation value }}"
        );
        let inline = Session::open(1, false).eval(&source);
        assert!(
            inline.contains("held") && inline.contains(answer),
            "{inline}"
        );
        for form in FORMS {
            for seed in 1..=8 {
                let mut s = Session::in_form(seed, form);
                assert_eq!(s.eval(&source), inline, "{form:?}, {seed}: {body}");
                assert_eq!(s.count("liveAttempts"), 0, "{form:?}, {seed}: {body}");
            }
        }
    }
}

#[test]
fn a_method_cache_resized_while_attempts_are_live_teaches_no_other_methods_entry() {
    // ADR-039 D, F's Level 0 and resize rows, under both forms: a cache sized as for an image of
    // 1 000 methods, two clears before the clears' full one, is resized to the image's size at the
    // first collection, and collected every 60 allocations while the loop's attempts are issued,
    // done and observed — a lesson that comes after the collection names a set of the cache
    // before it. The answer is the inline one, every attempt is accepted or dropped once, a seed
    // repeats, and the counts are those of a cache that had the size all along, as the byte an
    // entry loses at a clear is read again from the predictor's record.
    let source = "| oc var sum | oc := OrderedCollection new. sum := 0. 1 to: 40 do: [ :i | \
                  oc addLast: (i + 20) factorial printString size. \
                  sum := sum + (i * 1071 gcd: 462) + (i + 20) factorial ]. { sum. oc asArray }";
    for form in [Level0Form::Restricted, Level0Form::Broad] {
        for seed in 1..=2 {
            let inline = Session::open(seed, false).eval(source);
            let run = |size: Option<usize>| {
                let mut s = Session::in_form(seed, form);
                let own = s.interp.method_cache().sets();
                if let Some(methods) = size {
                    s.interp.size_method_cache_for(methods);
                    assert_eq!(s.interp.method_cache().sets(), 1024);
                }
                s.interp.method_cache_mut().clear_until_full(2);
                s.heap.set_gc_stress_every(60);
                let answer = s.eval(source);
                s.heap.set_gc_stress_every(0);
                assert_eq!(answer, inline, "{form:?}, seed {seed}, {size:?}");
                assert_eq!(s.interp.method_cache().sets(), own, "resized");
                let counts = s.counts();
                assert!(counts.attempts > 40, "{form:?}, seed {seed}: {counts:?}");
                assert_eq!(counts.live, 0);
                counts
            };
            let resized = run(Some(1000));
            assert_eq!(resized, run(Some(1000)), "{form:?}: seed {seed} repeats");
            assert_eq!(resized, run(None), "{form:?}, seed {seed}");
        }
    }
}

#[test]
fn the_counts_are_the_same_at_every_size_of_the_method_cache() {
    // ADR-039 D, F: the set an issue carries is the whole index at every size `--method-cache-sets`
    // takes, so a lesson finds the method's entry, and suppresses it, in a large cache as in a
    // small one: attempts, acceptances, drops and suppressions are the same (the review of slice
    // WS-M2: an issue that kept 8 bits of the set failed no test).
    let source = "| oc var sum | oc := OrderedCollection new. sum := 0. 1 to: 200 do: [ :i | \
                  oc addLast: (i + 20) factorial printString size. \
                  sum := sum + (i * 1071 gcd: 462) + (i + 20) factorial ]. { sum. oc asArray }";
    for form in [Level0Form::Restricted, Level0Form::Broad] {
        for seed in 1..=3 {
            let run = |sets: usize| {
                let mut s = Session::in_form(seed, form);
                s.interp.set_method_cache_sets(sets);
                let answer = s.eval(source);
                assert_eq!(s.interp.method_cache().sets(), sets);
                (answer, s.counts())
            };
            let small = run(64);
            assert!(small.1.attempts > 40, "{form:?}, seed {seed}: {small:?}");
            for sets in [2048, 1 << 16] {
                assert_eq!(run(sets), small, "{form:?}, seed {seed}, {sets} sets");
            }
        }
    }
}

#[test]
fn an_owner_cancelled_with_live_attempts_gives_each_back_to_the_live_gauge_once() {
    // ADR-022 C.8, N.3 (slice WS-L1.4, WS-P2.2's question): a structured child with private
    // allocation issues an attempt it never observes and loops; a sibling's failure cancels it
    // (§10.5), and its delivery abandons the live slot — counted once as a drop by cancellation,
    // the live gauge lowered once — whatever state the attempt is in (issued, done, or held and
    // dropped by its owner since slice WS-L1.2), and the child's end finds nothing more to count.
    // After the run every attempt is accepted or dropped and nothing is live.
    let source = "TaskScope run: [ :scope | \
                  scope fork: [ | a | a := 30 factorial. [ true ] whileTrue. a ] \
                  under: AllocationRequest private. \
                  scope fork: [ Error signal: 'the sibling fails' ]. \
                  [ scope join. #joined ] on: ScopeFailure do: [ :e | e return: #failed ] ]";
    for seed in 1..=3 {
        let (answer, counts) = both(seed, source);
        assert_eq!(answer, "#failed", "seed {seed}");
        assert!(counts.attempts >= 1, "seed {seed}: {counts:?}");
        assert!(counts.by_cancellation >= 1, "seed {seed}: {counts:?}");
        assert_eq!(
            counts.attempts,
            counts.accepted + counts.dropped,
            "seed {seed}: every attempt accepted or dropped once: {counts:?}"
        );
        assert_eq!(counts.live, 0, "seed {seed}: {counts:?}");
    }
}

#[test]
fn the_contract_states_every_rows_third_column() {
    // ADR-022 C.4, N.1 (slice WS-L1.1): `corpus/PRIMITIVES.md` lists the rows whose third
    // function is the row's own (`shared`), the rows with a function of their own (`built`) and
    // the rows of the three admitted categories without one (`none`, guards) — exactly the
    // registry's, over the kernel's, the facilities' and the transactions' tables.
    use mt_bytecode::EffectCategory as E;
    use std::collections::BTreeSet;
    let contract = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus/PRIMITIVES.md"),
    )
    .expect("the contract");
    let registry = registry();
    let rows: Vec<&mt_interp::PrimitiveEntry> = [
        mt_interp::primitives::PRIMITIVES,
        mt_facilities::PRIMITIVES,
        mt_tx::PRIMITIVES,
    ]
    .into_iter()
    .flatten()
    .collect();
    let named = |bullet: &str| -> BTreeSet<String> {
        let start = contract
            .find(bullet)
            .unwrap_or_else(|| panic!("no {bullet} bullet"));
        let rest = &contract[start + bullet.len()..];
        let end = [rest.find("\n- "), rest.find("\n\n")]
            .into_iter()
            .flatten()
            .min()
            .expect("the bullet ends");
        rest[..end]
            .split('`')
            .skip(1)
            .step_by(2)
            .filter(|name| registry.lookup(name.as_bytes()).is_some())
            .map(str::to_owned)
            .collect()
    };
    let of = |keep: &dyn Fn(&mt_interp::PrimitiveEntry) -> bool| -> BTreeSet<String> {
        rows.iter()
            .filter(|e| keep(e))
            .map(|e| e.name.to_owned())
            .collect()
    };
    // Slice WS-K61's audit: a linker that folds identical functions joins only functions of the
    // same machine code, and a built row's function differs from its row's own by construction
    // (the guarded barrier, or a receiver check first), so the addresses cannot take a built row
    // for a shared one; a fold that did would show a "built" function doing what the row's own
    // does, which the lists should then call shared.
    let shared = of(&|e| {
        e.fun_speculative
            .is_some_and(|f| std::ptr::fn_addr_eq(f, e.fun))
    });
    let built = of(&|e| {
        e.fun_speculative
            .is_some_and(|f| !std::ptr::fn_addr_eq(f, e.fun))
    });
    let none = of(&|e| {
        e.fun_speculative.is_none()
            && matches!(e.effect, E::Pure | E::ImmutableRead | E::ManagedReadWrite)
    });
    assert_eq!(named("- **shared**"), shared, "the shared rows");
    assert_eq!(named("- **built**"), built, "the built rows");
    assert_eq!(
        named("- **none**"),
        none,
        "the guards of the three categories"
    );
    // 70 since WS-L1.1; slice WS-K76's `globalBoundClasses` (built), `linkedClassesByName` and
    // `linkedClassNamed` (shared); without `identityEqual` and `identityHash`, operations of the
    // runtime (§1.7.4); `numberAsFloat` (shared); slice tessera-hood-tx-float's
    // `floatIeeeBytes` and `floatFromIeeeBytes` (ADR-T01 F row H9) and slice
    // tessera-hood-sha384's `sha384Digest` (F row H6) are shared, and of slice
    // tessera-hood-bytes' (F row H11) `byteArrayCopyFrom` is shared and `byteBufferReplaceFrom`
    // built; slice tessera-hood-trust's `trustVerify` (F row H8) is shared; slice WS-LY5's
    // `instVarNamed` and `instVarNamedPut` are built; `characterProperty`, `characterCase` and
    // `stringCase` (§1.11) are shared; `elementAt` and `elementAtPut` (WS-SP1) are built.
    assert_eq!(shared.len() + built.len(), 85);
}
