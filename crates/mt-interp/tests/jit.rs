//! The JIT (ADR-036; slice WS-J1a): doits answered under the parallel executor's one worker with
//! the JIT on, and under B.1's exit stress, equal the answers with it off — the `interp` rows'
//! loops, sends (each an exit in J1a), blocks, non-local returns, exceptions, `ensure:`,
//! `thisContext`, collections under allocation —; compiled code counts the interpreter's steps
//! (B.3); a compiled loop without sends is cancelled while unmasked and not while masked (B.3);
//! the reference executor runs no compiled code (B.8). The image is built once per test binary.

use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use mt_boot::{
    BootOptions, ValuesCompleter, build_image_bytes, compile_doit_into_image, open_image_bytes,
    plan_corpus,
};
use mt_core::Oop;
use mt_heap::{Heap, HeapConfig};
use mt_interp::{
    CompletionFailure, Executor, Interpreter, JIT_OFF, JIT_ON, JIT_STRESS, PrimitiveRegistry, Run,
    Step, ValueSemantics,
};
use mt_process::{Process, Termination};
use mt_sched::{Mode, Scheduler};
use mt_values::Values;

static IMAGE: OnceLock<Vec<u8>> = OnceLock::new();
/// The tests share the process-wide counts ([`mt_interp::jit::take_totals`]): one at a time.
static SERIAL: Mutex<()> = Mutex::new(());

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
    fn semantic_equal(&self, heap: &Heap, a: Oop, b: Oop) -> bool {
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

struct Session {
    heap: Heap,
    interp: Interpreter,
    values: Arc<Values>,
}

/// A session under `mode` with the JIT `setting` (`JIT_OFF`, `JIT_ON`, `JIT_STRESS`).
fn open(mode: Mode, setting: u8) -> Session {
    open_with_budget(mode, setting, mt_jit::REGION_BYTES)
}

/// [`open`] with the region's code budget (A.4).
fn open_with_budget(mode: Mode, setting: u8, budget: usize) -> Session {
    let opened =
        open_image_bytes(image_bytes(), HeapConfig::default().base).expect("the image opens");
    let persisted = opened.roots.clone();
    let heap = opened.heap;
    let values = Arc::new(opened.values);
    let sched = Arc::new(Scheduler::new(mode));
    let mut interp = Interpreter::new(&heap);
    interp.set_registry(registry());
    mt_facilities::install(&mut interp);
    interp.set_scheduler(Arc::clone(&sched));
    interp.set_value_semantics(Box::new(Semantics(Arc::clone(&values))));
    interp
        .restore_actors(&heap, &persisted)
        .expect("the image's actors restore");
    if setting != JIT_OFF {
        interp
            .world
            .enable_jit(setting == JIT_STRESS, budget)
            .expect("a code region on this machine");
    }
    Session {
        heap,
        interp,
        values,
    }
}

impl Session {
    /// A process evaluating `[ source ] value printString`.
    fn process(&mut self, source: &str) -> Process {
        let nil = self.interp.nil();
        let effects = registry()
            .table()
            .into_iter()
            .map(|(name, effect)| (name.to_string(), effect))
            .collect();
        let wrapped = format!("[ {source} ] value printString");
        let method = compile_doit_into_image(
            &mut self.heap,
            &mut self.interp,
            &self.values,
            &wrapped,
            nil,
            None,
            &effects,
            true,
        )
        .unwrap_or_else(|e| panic!("{source}: {e}"));
        self.interp
            .spawn(&mut self.heap, nil, method, &[])
            .expect("spawn")
    }

    /// The answer's `printString`, or the run's outcome when it does not end with one.
    fn answer(&self, run: &Run) -> String {
        match run {
            Run::Done(v) if v.is_reference() => String::from_utf8_lossy(self.heap.bytes(*v)).into(),
            other => format!("{other:?}"),
        }
    }

    /// `source` run through the executor.
    fn eval(&mut self, source: &str) -> String {
        let process = self.process(source);
        let mut executor = Executor::new(&mut self.interp, &mut self.heap);
        let pid = executor.admit(process).expect("admitted");
        let run = executor.run_until(pid, Some(500_000_000), None);
        self.answer(&run)
    }

    /// `source` run through the executor while every `every`-th allocation collects (the doit
    /// compiled and its process made before the stress starts: the harness keeps their oops in
    /// Rust locals meanwhile).
    fn eval_stressed(&mut self, source: &str, every: u32) -> String {
        let process = self.process(source);
        let mut executor = Executor::new(&mut self.interp, &mut self.heap);
        let pid = executor.admit(process).expect("admitted");
        self.heap.set_gc_stress_every(every);
        let mut executor = Executor::new(&mut self.interp, &mut self.heap);
        let run = executor.run_until(pid, Some(500_000_000), None);
        self.heap.set_gc_stress_every(0);
        self.answer(&run)
    }

    /// `source` stepped by `run_for` alone, in quanta of `quantum`: its last step and the steps
    /// its process counted.
    fn steps(&mut self, source: &str, quantum: u32) -> (String, u64) {
        let mut process = self.process(source);
        loop {
            match self.interp.run_for(&mut self.heap, &mut process, quantum) {
                Step::Continue | Step::Yield => {}
                Step::Done(v) if v.is_reference() => {
                    return (
                        String::from_utf8_lossy(self.heap.bytes(v)).into(),
                        process.steps,
                    );
                }
                other => return (format!("{other:?}"), process.steps),
            }
        }
    }
}

/// The doits: the `interp` rows' loops (small counts) and the paths around them.
const DOITS: &[&str] = &[
    "| var x | x := 0. 1 to: 3000 do: [ :i | x := i ]. x",
    "| var x | x := 0. 1 to: 3000 do: [ :i | x := i yourself ]. x",
    "| var x | x := 0. 1 to: 3000 do: [ :i | x := x + i ]. x",
    "| var f | f := 0.0. 1 to: 3000 do: [ :i | f := f + 1.5 ]. f",
    "| var x | x := nil. 1 to: 3000 do: [ :i | x := Message basicNew ]. x class == Message",
    "| var x | x := nil. 1 to: 3000 do: [ :i | x := Array new: 16 ]. x size",
    "| var x | x := nil. 1 to: 3000 do: [ :i | x := Array new: 1000 ]. x size",
    "| a oc var m | a := Array new: 100. oc := OrderedCollection new. m := 0. \
     1 to: 20000 do: [ :i | a at: i \\\\ 100 + 1 put: i. m := m max: (a at: i \\\\ 100 + 1). \
     oc addLast: i. oc size > 10 ifTrue: [ oc removeFirst ] ]. { m. oc size. oc first. a at: 7 }",
    "| b var x | x := 0. b := [ :k | k ]. 1 to: 3000 do: [ :i | x := b value: i ]. x",
    "| var s | s := 0. #(1 2 3 4) do: [ :e | s := s + e ]. s",
    "#(1 2 3 4) detect: [ :e | e > 2 ]",
    "[ 1 / 0 ] on: ZeroDivide do: [ :e | e return: 7 ]",
    "| var r | r := 0. [ r := 1 ] ensure: [ r := r + 10 ]. r",
    "(1 to: 100) inject: 0 into: [ :a :b | a + b ]",
    "| var f | f := nil. f := [ :n | n < 2 ifTrue: [ n ] ifFalse: [ (f value: n - 1) + \
     (f value: n - 2) ] ]. f value: 18",
    "('abc' , 'def') reversed",
    "(3 / 4) + (1 / 4)",
    "thisContext printString size > 0",
    "(1 to: 30) collect: [ :i | i * i \\\\ 7 ]",
    "| d | d := Dictionary new. 1 to: 200 do: [ :i | d at: i printString put: i ]. \
     (d at: '77') + d size",
    "| var x | x := 0. [ x < 5000 ] whileTrue: [ x := x + 1 ]. x",
    "(1 to: 50) asOrderedCollection removeFirst: 3; yourself",
    "nil foo",
    "3 + nil",
    "(1 to: 10) inject: 1 into: [ :a :b | a * b ]",
    "1073741823 * 1073741823 * 4",
    "-7 \\\\ 3 + (7 \\\\ -3) + (-7 // 2) + (12 / 4) + (-12 / -4) + (7 / 2) denominator",
    "#(3 1 2) asSortedCollection asArray",
    "| p | p := 3 @ 4. p x + p y",
    "(1 to: 20) inject: 0 into: [ :a :b | (a == b) | (a ~~ nil) ifTrue: [ a + b ] \
     ifFalse: [ a ] ]",
    "$a < $b and: [ ($a == $a) and: [ $a ~~ $b ] ]",
];

fn answers(setting: u8) -> Vec<String> {
    let mut session = open(Mode::Parallel { workers: 1 }, setting);
    DOITS.iter().map(|d| session.eval(d)).collect()
}

/// Skips a test where the system gives no executable region (off macOS on arm64: slice J2); on
/// macOS on arm64 the region must be given.
fn region_available() -> bool {
    let given = mt_jit::Region::new(mt_jit::REGION_BYTES, false).is_ok();
    assert!(
        given || !cfg!(all(target_os = "macos", target_arch = "aarch64")),
        "macOS on arm64 gives the JIT its region (ADR-036 C.2)"
    );
    given
}

#[test]
fn the_jit_answers_as_the_interpreter() {
    let _serial = SERIAL.lock().unwrap_or_else(PoisonError::into_inner);
    if !region_available() {
        return;
    }
    mt_interp::jit::collect_stats(true);
    let _ = mt_interp::jit::take_totals();
    let off = answers(JIT_OFF);
    assert_eq!(
        mt_interp::jit::take_totals().entries,
        0,
        "the JIT off enters no code"
    );
    let on = answers(JIT_ON);
    let t = mt_interp::jit::take_totals();
    assert!(
        t.compiled > 50 && t.entries > 100 && t.helper_sends > 100 && t.ic_fills > 20,
        "the JIT compiled, ran, sent through its helper and filled inline caches: {t:?}"
    );
    for ((doit, a), b) in DOITS.iter().zip(&off).zip(&on) {
        assert_eq!(a, b, "JIT on: {doit}");
    }
    let stress = answers(JIT_STRESS);
    let s = mt_interp::jit::take_totals();
    assert!(
        s.exits[mt_jit::EXIT_STRESS as usize] > 1000,
        "the stress exited: {s:?}"
    );
    for ((doit, a), b) in DOITS.iter().zip(&off).zip(&stress) {
        assert_eq!(a, b, "exit stress: {doit}");
    }
    mt_interp::jit::collect_stats(false);
}

/// B.3: compiled code charges what it executes, so a process counts the same steps with the JIT
/// on, under its stress and off, whatever the quanta.
#[test]
fn compiled_code_counts_the_interpreters_steps() {
    let _serial = SERIAL.lock().unwrap_or_else(PoisonError::into_inner);
    if !region_available() {
        return;
    }
    let doits = [
        "| var x | x := 0. 1 to: 3000 do: [ :i | x := x + i ]. x",
        "| var x | x := 0. [ x < 5000 ] whileTrue: [ x := x + 1 ]. x",
        "| var x | x := nil. 1 to: 300 do: [ :i | x := Array new: 16 ]. x size",
        "(1 to: 100) inject: 0 into: [ :a :b | a + b ]",
        "| var f | f := nil. f := [ :n | n < 2 ifTrue: [ n ] ifFalse: [ (f value: n - 1) + \
         (f value: n - 2) ] ]. f value: 12",
        "[ 1 / 0 ] on: ZeroDivide do: [ :e | e return: 7 ]",
    ];
    for setting in [JIT_OFF, JIT_ON, JIT_STRESS] {
        let mut session = open(Mode::Parallel { workers: 1 }, JIT_OFF);
        let reference: Vec<(String, u64)> = doits.iter().map(|d| session.steps(d, 997)).collect();
        let mut session = open(Mode::Parallel { workers: 1 }, setting);
        for (doit, want) in doits.iter().zip(&reference) {
            for quantum in [7, 997, 100_000] {
                assert_eq!(
                    &session.steps(doit, quantum),
                    want,
                    "setting {setting}, quantum {quantum}: {doit}"
                );
            }
        }
    }
}

/// B.3: a compiled loop without sends reaches its polls: cancelled while unmasked, not while
/// masked.
#[test]
fn a_compiled_loop_without_sends_is_cancelled_unless_masked() {
    let _serial = SERIAL.lock().unwrap_or_else(PoisonError::into_inner);
    if !region_available() {
        return;
    }
    mt_interp::jit::collect_stats(true);
    let _ = mt_interp::jit::take_totals();
    let mut session = open(Mode::Parallel { workers: 1 }, JIT_ON);
    let mut process = session.process("[ true ] whileTrue");
    for _ in 0..20 {
        assert_eq!(
            session
                .interp
                .run_for(&mut session.heap, &mut process, 10_000),
            Step::Yield
        );
    }
    assert!(
        mt_interp::jit::take_totals().exits[mt_jit::EXIT_BUDGET as usize] > 0,
        "the loop ran compiled to its quanta's ends"
    );
    process.cancel.mask_depth = 1;
    process.cancel.request();
    for _ in 0..5 {
        assert_eq!(
            session
                .interp
                .run_for(&mut session.heap, &mut process, 10_000),
            Step::Yield,
            "masked: no delivery"
        );
    }
    process.cancel.mask_depth = 0;
    let mut outcome = Step::Yield;
    for _ in 0..5 {
        outcome = session
            .interp
            .run_for(&mut session.heap, &mut process, 10_000);
        if outcome != Step::Yield {
            break;
        }
    }
    assert_eq!(outcome, Step::Terminated(Termination::Cancelled));
    mt_interp::jit::collect_stats(false);
}

/// Closures created by compiled code (its helper call, a point at which a collection may run)
/// while every few allocations collect, the frozen code region off so that the methods move too:
/// the answers are the interpreter's (the re-check of 19c368c3: a check of the frame's method in
/// the helper aborted where a collection moved it).
#[test]
fn blocks_created_under_collection_stress_answer_as_the_interpreter() {
    let _serial = SERIAL.lock().unwrap_or_else(PoisonError::into_inner);
    if !region_available() {
        return;
    }
    let doits = [
        "| var s | s := 0. 1 to: 200 do: [ :i | s := s + ([ :k | k + 1 ] value: i) ]. s",
        "| var s | s := 0. #(1 2 3 4 5) do: [ :e | s := s + ([ e * 2 ] value) ]. s",
        "(1 to: 50) inject: 0 into: [ :a :b | a + ([ :x | x \\ 7 ] value: b) ]",
        "| var f | f := nil. f := [ :n | n < 2 ifTrue: [ n ] ifFalse: [ (f value: n - 1) + \
         (f value: n - 2) ] ]. f value: 10",
    ];
    for every in [1, 3] {
        let mut answers = Vec::new();
        for setting in [JIT_OFF, JIT_ON, JIT_STRESS] {
            let mut session = open(Mode::Parallel { workers: 1 }, setting);
            assert!(!session.heap.config().frozen, "the methods move");
            answers.push(
                doits
                    .iter()
                    .map(|d| session.eval_stressed(d, every))
                    .collect::<Vec<_>>(),
            );
        }
        assert_eq!(answers[0][0], "20300");
        assert_eq!(answers[1], answers[0], "JIT on, a collection every {every}");
        assert_eq!(
            answers[2], answers[0],
            "exit stress, a collection every {every}"
        );
    }
}

/// B.8: the reference executor stays the interpreter, the session's JIT on or not.
#[test]
fn the_reference_executor_runs_no_compiled_code() {
    let _serial = SERIAL.lock().unwrap_or_else(PoisonError::into_inner);
    if !region_available() {
        return;
    }
    mt_interp::jit::collect_stats(true);
    let _ = mt_interp::jit::take_totals();
    let mut session = open(Mode::Reference { seed: 1 }, JIT_ON);
    assert_eq!(
        session.eval("| var x | x := 0. 1 to: 3000 do: [ :i | x := x + i ]. x"),
        "4501500"
    );
    let t = mt_interp::jit::take_totals();
    assert_eq!((t.compiled, t.entries), (0, 0), "{t:?}");
    mt_interp::jit::collect_stats(false);
}

/// A doit that defines the identity class `name` with `methods` (selector and source, quotes as
/// in a Smalltalk string literal), bound to `c`, then evaluates `body`.
fn class_doit(name: &str, methods: &[(&str, &str)], body: &str) -> String {
    let mut s = format!(
        "| c | c := Behavior primDefine: {{ #name -> #{name}. #superclass -> #IdentityObject. \
         #instVars -> #(). #category -> #'Kernel-Tests'. #package -> #'Kernel-Tests'. \
         #comment -> 'a JIT probe' }}. "
    );
    for (selector, source) in methods {
        s.push_str(&format!(
            "c addSelector: #{selector} withMethod: (Compiler compile: '{source}' in: c \
             classified: #probe). "
        ));
    }
    s.push_str(body);
    s
}

/// The doits of compiled sends and returns (slice WS-J1b): sends linked through inline caches,
/// returns to compiled callers, non-local returns, `ensure:` and exceptions through compiled
/// frames, `thisContext` over compiled callers, a method replaced under a compiled loop.
fn send_doits() -> Vec<String> {
    let deep = (
        "deep:with:",
        "deep: k with: b k = 0 ifTrue: [ b value: 99 ]. ^ (self deep: k - 1 with: b) + 1",
    );
    vec![
        class_doit(
            "JitFib",
            &[(
                "fib:",
                "fib: n ^ n < 2 ifTrue: [ n ] ifFalse: [ (self fib: n - 1) + (self fib: n - 2) ]",
            )],
            "c new fib: 20",
        ),
        class_doit(
            "JitFind",
            &[(
                "find:in:",
                "find: n in: coll coll do: [ :e | e = n ifTrue: [ ^ e * 10 ] ]. ^ 0",
            )],
            "{ c new find: 3 in: #(1 2 3 4). c new find: 9 in: #(1 2 3) }",
        ),
        class_doit(
            "JitEscape",
            &[deep, ("run", "run ^ self deep: 50 with: [ :v | ^ v ]")],
            "c new run",
        ),
        class_doit(
            "JitEnsure",
            &[
                deep,
                (
                    "inner:",
                    "inner: log [ self deep: 10 with: [ :v | log add: v. ^ v ] ] ensure: [ log \
                     add: #done ]",
                ),
                (
                    "ensureLog",
                    "ensureLog | log | log := OrderedCollection new. self inner: log. ^ log \
                     asArray",
                ),
            ],
            "c new ensureLog",
        ),
        class_doit(
            "JitSignal",
            &[
                (
                    "zeroDeep:",
                    "zeroDeep: k k = 0 ifTrue: [ ^ 1 / 0 ]. ^ (self zeroDeep: k - 1) + 1",
                ),
                (
                    "warnDeep:",
                    "warnDeep: k k = 0 ifTrue: [ ^ Warning signal: ''w'' ]. ^ (self warnDeep: k \
                     - 1) + 1",
                ),
            ],
            "{ [ c new zeroDeep: 30 ] on: ZeroDivide do: [ :e | e return: -1 ]. [ c new \
             warnDeep: 30 ] on: Warning do: [ :e | e resume: 5 ] }",
        ),
        class_doit(
            "JitContext",
            &[
                ("peek", "peek ^ thisContext sender"),
                ("poke", "poke thisContext sender tempAt: 1 put: 40"),
                (
                    "outer",
                    "outer | var a | a := 3. self peek. a := a + 1. ^ a",
                ),
                ("peekTemp", "peekTemp | var a | a := 3. self poke. ^ a"),
            ],
            "{ c new outer. c new peekTemp }",
        ),
        class_doit(
            "JitReplaced",
            &[
                ("probe", "probe ^ 1"),
                (
                    "loop",
                    "loop | var s | s := 0. 1 to: 1000 do: [ :k | s := s + self probe. k = 500 \
                     ifTrue: [ self class addSelector: #probe withMethod: (Compiler compile: \
                     ''probe ^ 2'' in: self class classified: #probe) ] ]. ^ s",
                ),
            ],
            "c new loop",
        ),
        class_doit(
            "JitFinishing",
            &[(
                "run",
                "run | var s | s := 0. 1 to: 100 do: [ :k | s := s + 1. k = 50 ifTrue: [ self \
                 class addSelector: #run withMethod: (Compiler compile: ''run ^ 0'' in: self \
                 class classified: #probe) ] ]. ^ s",
            )],
            "| i | i := c new. { i run. i run }",
        ),
    ]
}

/// Compiled sends and returns (slice WS-J1b): the answers are the interpreter's with the JIT on and
/// under the exit stress, sends link through inline caches, and B.6's two single-worker cases hold
/// — a method replaced while a compiled loop sends to it runs from the next send (1500), and a
/// compiled frame of a replaced method finishes in its code (100, then 0).
#[test]
fn compiled_sends_and_returns_answer_as_the_interpreter() {
    let _serial = SERIAL.lock().unwrap_or_else(PoisonError::into_inner);
    if !region_available() {
        return;
    }
    let doits = send_doits();
    let run = |setting| {
        let mut session = open(Mode::Parallel { workers: 1 }, setting);
        doits.iter().map(|d| session.eval(d)).collect::<Vec<_>>()
    };
    mt_interp::jit::collect_stats(true);
    let _ = mt_interp::jit::take_totals();
    let off = run(JIT_OFF);
    assert_eq!(
        off,
        [
            "6765",
            "#(30 0)",
            "99",
            "#(99 #done)",
            "#(-1 35)",
            "#(4 40)",
            "1500",
            "#(100 0)"
        ]
    );
    let _ = mt_interp::jit::take_totals();
    let on = run(JIT_ON);
    let t = mt_interp::jit::take_totals();
    assert_eq!(on, off, "JIT on");
    assert!(
        t.ic_fills > 10 && t.entered > 10 && t.compiled > 10,
        "inline caches filled, callees entered: {t:?}"
    );
    let stress = run(JIT_STRESS);
    assert_eq!(stress, off, "exit stress");
    mt_interp::jit::collect_stats(false);
}

/// B.6's third case: an epoch advanced on one worker takes effect at another's compiled send — a
/// future loops on a compiled send until the method it resolves to answers 2, which the doit's
/// own process installs on another worker; without the epoch's compare at the inline cache's hit
/// the loop would never end.
#[test]
fn an_epoch_advanced_on_one_worker_takes_effect_at_anothers_compiled_send() {
    let _serial = SERIAL.lock().unwrap_or_else(PoisonError::into_inner);
    if !region_available() {
        return;
    }
    let doit = class_doit(
        "JitWorkers",
        &[],
        "c privateSealDefined. c primBind. c class addSelector: #probe withMethod: (Compiler \
         compile: 'probe ^ 1' in: c class classified: #probe). [ :f | 1 to: 300000 do: [ :k | k \
         ]. c class addSelector: #probe withMethod: (Compiler compile: 'probe ^ 2' in: c class \
         classified: #probe). f value >= 0 ] value: [ | var n | n := 0. [ (Smalltalk at: \
         #JitWorkers) probe = 1 ] whileTrue: [ n := n + 1 ]. n ] future",
    );
    for setting in [JIT_ON, JIT_STRESS] {
        let mut session = open(Mode::Parallel { workers: 4 }, setting);
        assert_eq!(session.eval(&doit), "true", "setting {setting}");
    }
}

/// A.4: the doits under the smallest code budget, the region flushed many times (in a world stop,
/// at a turn of `run_jit`), answer as the interpreter.
#[test]
fn the_doits_answer_as_the_interpreter_under_a_small_code_budget() {
    let _serial = SERIAL.lock().unwrap_or_else(PoisonError::into_inner);
    if !region_available() {
        return;
    }
    let mut doits: Vec<String> = DOITS.iter().map(|d| d.to_string()).collect();
    doits.extend(send_doits());
    let run = |setting, budget| {
        let mut session = open_with_budget(Mode::Parallel { workers: 1 }, setting, budget);
        doits.iter().map(|d| session.eval(d)).collect::<Vec<_>>()
    };
    let off = run(JIT_OFF, mt_jit::REGION_BYTES);
    mt_interp::jit::collect_stats(true);
    let _ = mt_interp::jit::take_totals();
    let small = run(JIT_ON, mt_jit::MIN_BUDGET);
    let t = mt_interp::jit::take_totals();
    assert_eq!(small, off, "a small budget");
    assert!(t.flushes > 5, "the region flushed: {t:?}");
    let stressed = run(JIT_STRESS, mt_jit::MIN_BUDGET);
    assert_eq!(stressed, off, "a small budget under the exit stress");
    mt_interp::jit::collect_stats(false);
}

/// A process whose compiled frames another worker takes over (its mirror, caches and
/// continuations its own, empty): stepped in quanta with the worker's JIT forgotten between them,
/// it answers and counts as the interpreter does.
#[test]
fn a_process_moving_workers_mid_chain_answers_as_the_interpreter() {
    let _serial = SERIAL.lock().unwrap_or_else(PoisonError::into_inner);
    if !region_available() {
        return;
    }
    // Each evaluation defines its class afresh, under a name of its own.
    let doits = |n: u32| {
        [
            class_doit(
                &format!("JitMoving{n:03}"),
                &[(
                    "fib:",
                    "fib: n ^ n < 2 ifTrue: [ n ] ifFalse: [ (self fib: n - 1) + (self fib: n - \
                     2) ]",
                )],
                "c new fib: 16",
            ),
            "| var f | f := nil. f := [ :n | n < 2 ifTrue: [ n ] ifFalse: [ (f value: n - 1) + \
             (f value: n - 2) ] ]. f value: 14"
                .to_string(),
        ]
    };
    let mut session = open(Mode::Parallel { workers: 1 }, JIT_OFF);
    let want: Vec<(String, u64)> = doits(0).iter().map(|d| session.steps(d, 997)).collect();
    for setting in [JIT_ON, JIT_STRESS] {
        let mut session = open(Mode::Parallel { workers: 1 }, setting);
        for quantum in [13, 997] {
            for (doit, want) in doits(quantum).iter().zip(&want) {
                let mut process = session.process(doit);
                let got = loop {
                    session.interp.jit_forget();
                    match session
                        .interp
                        .run_for(&mut session.heap, &mut process, quantum)
                    {
                        Step::Continue | Step::Yield => {}
                        Step::Done(v) if v.is_reference() => {
                            break (
                                String::from_utf8_lossy(session.heap.bytes(v)).into_owned(),
                                process.steps,
                            );
                        }
                        other => break (format!("{other:?}"), process.steps),
                    }
                };
                assert_eq!(&got, want, "setting {setting}, quantum {quantum}: {doit}");
            }
        }
    }
}
