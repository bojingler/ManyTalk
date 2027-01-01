//! The JIT (ADR-036; slice WS-J1a): doits answered under the parallel executor's one worker with
//! the JIT on, and under B.1's exit stress, equal the answers with it off — the `interp` rows'
//! loops, sends (each an exit in J1a), blocks, non-local returns, exceptions, `ensure:`,
//! `thisContext`, collections under allocation —; compiled code counts the interpreter's steps
//! (B.3); a compiled loop without sends is cancelled while unmasked and not while masked (B.3);
//! the reference executor runs no compiled code (B.8), nor does a session under either Level 0
//! form (D.4 (b), slice WS-J4). Since slice WS-J3b1 the doits include programs inside attempts
//! (ADR-036 D.3), which run `InAttempt` code where the templates compile the mode: their answers,
//! steps and collections are the interpreter's, a mode switch from compiled code goes back to
//! `run_for`, a code change retries the attempt, a worker without its JIT runs the attempt's own
//! interpreter, and debug builds stop `Plain` code entered inside an attempt. The image is built
//! once per test binary.

use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use mt_boot::{
    BootOptions, ValuesCompleter, build_image_bytes, compile_doit_into_image, open_image_bytes,
    plan_corpus,
};
use mt_core::{AllocationClass, Oop};
use mt_heap::{Heap, HeapConfig};
use mt_interp::primitives::{PrimCall, PrimFn, PrimResult, PrimitiveEntry};
use mt_interp::{
    CompletionFailure, Executor, Interpreter, JIT_OFF, JIT_ON, JIT_STRESS, Level0Form,
    PrimitiveRegistry, Run, Step, ValueSemantics, VmError,
};
use mt_process::{Process, Termination};
use mt_sched::{Mode, Scheduler};
use mt_values::Values;

static IMAGE: OnceLock<Vec<u8>> = OnceLock::new();
/// The tests share the process-wide counts ([`mt_interp::jit::take_totals`]): one at a time.
static SERIAL: Mutex<()> = Mutex::new(());
/// The longest a doit under collections forced may run, where it takes a second or two, and a minute on a
/// busy machine: a stale cache can send a program round for ever, and the test then fails instead of hanging.
const STRESSED_LIMIT: Duration = Duration::from_secs(600);

fn registry() -> PrimitiveRegistry {
    // The transactions' primitives (`Transaction atomic:`) for the doits inside attempts.
    PrimitiveRegistry::with(&[
        mt_interp::primitives::PRIMITIVES,
        mt_facilities::PRIMITIVES,
        mt_tx::PRIMITIVES,
    ])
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

struct Session {
    heap: Heap,
    interp: Interpreter,
    values: Arc<Values>,
    /// The session's scheduler (its picks, slice WS-J6's test).
    sched: Arc<Scheduler>,
}

/// A session under `mode` with the JIT `setting` (`JIT_OFF`, `JIT_ON`, `JIT_STRESS`).
fn open(mode: Mode, setting: u8) -> Session {
    open_with_budget(mode, setting, mt_jit::REGION_BYTES)
}

/// [`open`] with the region's code budget (A.4), a size it keeps.
fn open_with_budget(mode: Mode, setting: u8, budget: usize) -> Session {
    open_with_registry(mode, setting, (budget, budget), registry())
}

/// [`open`] with a region that starts at `size` bytes of code and grows up to `limit` (slice
/// WS-K80, D185).
fn open_growing(mode: Mode, setting: u8, size: usize, limit: usize) -> Session {
    open_with_registry(mode, setting, (size, limit), registry())
}

/// [`open_with_budget`] with the primitive registry `registry`, whose rows are [`registry`]'s by
/// name, effect and order (the image's primitives are bound by them).
fn open_with_registry(
    mode: Mode,
    setting: u8,
    (size, limit): (usize, usize),
    registry: PrimitiveRegistry,
) -> Session {
    let opened =
        open_image_bytes(image_bytes(), HeapConfig::default().base).expect("the image opens");
    let persisted = opened.roots.clone();
    let heap = opened.heap;
    let values = Arc::new(opened.values);
    let sched = Arc::new(Scheduler::new(mode));
    let mut interp = Interpreter::new(&heap);
    interp.set_registry(registry);
    mt_facilities::install(&mut interp);
    mt_tx::install(&mut interp);
    interp.set_scheduler(Arc::clone(&sched));
    interp.set_value_semantics(Box::new(Semantics(Arc::clone(&values))));
    interp
        .restore_actors(&heap, &persisted)
        .expect("the image's actors restore");
    if setting != JIT_OFF {
        interp
            .world
            .enable_jit(setting == JIT_STRESS, size, limit)
            .expect("a code region on this machine");
    }
    Session {
        heap,
        interp,
        values,
        sched,
    }
}

/// The pool threads of a parallel session (ADR-011 A.2), as `tests/executor.rs` has them: the test
/// thread is worker 0; dropping the pool sets the other workers' stop bits, wakes and joins them.
struct WorkerPool {
    heap: Arc<mt_heap::SharedHeap>,
    sched: Arc<Scheduler>,
    threads: Vec<std::thread::JoinHandle<()>>,
}

impl Drop for WorkerPool {
    fn drop(&mut self) {
        for i in 1..=self.threads.len() {
            if let Some(slot) = self.heap.worker_slot_of(mt_core::WorkerId(i as u32)) {
                slot.request_stop();
            }
        }
        self.sched.wake_workers();
        // A panic of the test thread may have left the world stopped: the test fails instead of
        // joining the workers for ever.
        if std::thread::panicking() {
            return;
        }
        for thread in self.threads.drain(..) {
            let _ = thread.join();
        }
    }
}

/// [`open_with_registry`] under the parallel executor with `workers` workers and the JIT's
/// `setting`, the test thread worker 0 and the others pool threads (`Executor::run_worker`), wired
/// as `manytalk`'s parallel session is.
fn open_pool(workers: u32, setting: u8, registry: PrimitiveRegistry) -> (Session, WorkerPool) {
    let session = open_with_registry(
        Mode::Parallel { workers },
        setting,
        (mt_jit::REGION_BYTES, mt_jit::REGION_BYTES),
        registry,
    );
    pool_over(session, workers)
}

/// `session` with `workers` workers ([`open_pool`]).
fn pool_over(session: Session, workers: u32) -> (Session, WorkerPool) {
    let shared = Arc::clone(session.heap.shared());
    shared.ensure_workers(workers);
    // Every handle is attached before the first worker runs: `attach` waits for a round in progress,
    // and a round a running worker leads waits for this thread's own handle.
    let others: Vec<_> = (1..workers)
        .map(|i| {
            let worker_heap = shared.attach(mt_core::WorkerId(i));
            let worker_interp = session.interp.sibling(
                &worker_heap,
                Box::new(Semantics(Arc::clone(&session.values))),
                Box::new(mt_interp::StubBigIntegers),
                Box::new(mt_interp::NullHost::default()),
            );
            (worker_interp, worker_heap)
        })
        .collect();
    let threads = others
        .into_iter()
        .map(|(worker_interp, worker_heap)| {
            std::thread::spawn(move || {
                let (mut interp, mut heap) = (worker_interp, worker_heap);
                Executor::pool_worker(&mut interp, &mut heap).run_worker();
            })
        })
        .collect();
    let pool = WorkerPool {
        heap: shared,
        sched: Arc::clone(&session.sched),
        threads,
    };
    (session, pool)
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
        // Read again: the compiler allocates in the heap, and a collection there moves `nil`.
        let nil = self.interp.nil();
        self.interp
            .spawn(&mut self.heap, nil, method, &[])
            .expect("spawn")
    }

    /// The answer's `printString`, or the run's outcome when it does not end with one — an
    /// unhandled exception by its class's name ([`unhandled`](Self::unhandled)), since its address
    /// depends on what was allocated (the JIT's table allocates too).
    fn answer(&self, run: &Run) -> String {
        match run {
            Run::Done(v) if v.is_reference() => String::from_utf8_lossy(self.heap.bytes(*v)).into(),
            Run::Terminated(Termination::Unhandled(mt_process::Failed {
                exception: e, ..
            })) => self.unhandled(*e),
            other => format!("{other:?}"),
        }
    }

    /// A step's outcome as [`answer`](Self::answer) gives a run's, an unhandled exception through
    /// [`unhandled`](Self::unhandled).
    fn outcome(&self, step: Step) -> String {
        match step {
            Step::Done(v) if v.is_reference() => String::from_utf8_lossy(self.heap.bytes(v)).into(),
            Step::Terminated(Termination::Unhandled(mt_process::Failed {
                exception: e, ..
            })) => self.unhandled(e),
            other => format!("{other:?}"),
        }
    }

    /// An unhandled exception by its class, never its address: where the exception lands differs
    /// between settings (the chunks a worker's allocation takes) while the evaluation does not.
    fn unhandled(&self, exception: Oop) -> String {
        format!(
            "Unhandled {}",
            self.interp.class_name_of(&self.heap, exception)
        )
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
        let deadline = Instant::now() + STRESSED_LIMIT;
        let run = executor.run_until(pid, Some(500_000_000), Some(deadline));
        self.heap.set_gc_stress_every(0);
        assert!(!matches!(run, Run::Timeout), "{STRESSED_LIMIT:?} passed");
        self.answer(&run)
    }

    /// `source` stepped by `run_for` alone, in quanta of `quantum`: its last step and the steps
    /// its process counted.
    fn steps(&mut self, source: &str, quantum: u32) -> (String, u64) {
        let mut process = self.process(source);
        loop {
            match self.interp.run_for(&mut self.heap, &mut process, quantum) {
                Step::Continue | Step::Yield => {}
                other => return (self.outcome(other), process.steps),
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
    // The administrator's decision D190 (slice WS-K93): `==` and `~~` answered before any lookup
    // — the template's helper, `perform:` in its forms, separately built values — and nil's fast
    // path against every kind of operand on either side, in loops long enough to compile.
    "| o p var n | o := OrderedCollection new. p := OrderedCollection new. n := 0. 1 to: 3000 \
     do: [ :i | (o == p) | (o perform: #== with: p) | (nil == o) | (o == nil) | (i == nil) | (nil \
     == i) | (nil == $a) | (2.5 == nil) | (nil == (i / 7)) | (true == nil) ifFalse: [ n := n + 1 \
     ]. (o ~~ nil) & (nil ~~ o) & (o perform: #~~ with: p) & ((i / 2) == (i * 2 / 4)) & (nil == \
     nil) & ((i / 3) perform: #== withArguments: { 2 * i / 6 }) ifTrue: [ n := n + 1 ] ]. n",
    "| var n | n := 0. 1 to: 3000 do: [ :i | (i \\\\ 3 = 0 ifTrue: [ nil ] ifFalse: [ i ]) \
     ifNil: [ n := n + 1 ] ifNotNil: [ :x | n := n + x ] ]. n",
    "{ 3 perform: #== with: 3. 3 perform: #~~ with: 3. nil perform: #== withArguments: { nil }. \
     (1 / 2) perform: #== with: 2 / 4. Object perform: #~~ with: Object class }",
    // `=` and `~=` (§1.7.4): no `=` of an identity class runs with a value on either side, at a
    // compiled `super` site too, whose key is one for every receiver, warm with an identity
    // argument before a value comes; `~=` negates the receiver's own `=`; the activations counted.
    "| t b var n | t := ConformanceTaggedWrapper tag: true answering: true. b := ConformanceWrapper \
     new. n := 0. 1 to: 3000 do: [ :i | | x | x := i \\\\ 3 = 0 ifTrue: [ i ] ifFalse: [ b ]. (t \
     superEquals: x) ifTrue: [ n := n + 1 ]. (t superDiffers: x) ifTrue: [ n := n + 10 ]. t = x \
     ifTrue: [ n := n + 100 ]. t ~= x ifTrue: [ n := n + 1000 ]. x = t ifTrue: [ n := n + 10000 ]. \
     (t perform: #= with: x) ifTrue: [ n := n + 100000 ] ]. { n. t activations. t ownActivations. \
     b activations }",
    "| w var n | w := ConformanceWrapper answering: false. n := 0. 1 to: 3000 do: [ :i | (w ~= \
     w class) & (w ~= i) & (i ~= w) & (w ~= nil) & (w hash = 42 hash) & (i hash = i identityHash) \
     & (w identityHash = w identityHash) ifTrue: [ n := n + 1 ] ]. { n. w activations }",
    // ScaledDecimal in the numeric domain (D175, slice WS-L1a2): compiled code's special sends
    // with a scaled-decimal operand leave the SmallInteger fast path for the helper's send and
    // the method's `numberCompare`, `semanticEqual` and `semanticHash` primitives, and answer as
    // the interpreter: the order, equality and hashing by exact value across the four kinds.
    "| var n | n := 0. 1 to: 3000 do: [ :i | (i / 1000 asScaledDecimal: 2) < 1.5s1 ifTrue: [ n \
     := n + 1 ] ]. n",
    "| var n | n := 0. 1 to: 3000 do: [ :i | ((i \\\\ 7) asScaledDecimal: 2) = (i \\\\ 7) & \
     (1.5s1 <= (i / 1000)) ifTrue: [ n := n + 1 ] ]. n",
    "| s | s := Set new. 1 to: 3000 do: [ :i | s add: i \\\\ 5; add: (i \\\\ 5 \
     asScaledDecimal: 2); add: (i \\\\ 5) asFloat ]. s size",
    "| var x | x := 0s2. 1 to: 3000 do: [ :i | x := x + 0.01s2 ]. { x printString. x = 30. x \
     == 30.00s2 }",
    "{ 1.5s1 < 2. 2 > 1.5s1. 1.5 <= 1.5s1. (1 / 3) > 0.33s2. 1.5s1 < Float nan. 1.5s1 = (3 / \
     2). 1.5s1 == (3 / 2). 1.5s1 printString }",
    // Inside attempts (ADR-036 D.3; slice WS-J3b1): the paths above in `InAttempt` code; the
    // attempt begun (`atomic:`, a mode switch) from compiled `Plain` code and committed; stores
    // into outer temporaries and older objects, undone by a rollback; `atomicNested:` layers; a
    // non-local return out of the attempt; errors inside it.
    "Transaction atomic: [ | var x | x := 0. 1 to: 3000 do: [ :i | x := x + i ]. x ]",
    "| var x | x := 0. Transaction atomic: [ 1 to: 3000 do: [ :i | x := x + i ] ]. x",
    "Transaction atomic: [ | oc | oc := OrderedCollection new. 1 to: 500 do: [ :i | oc addLast: \
     i \\\\ 7 ]. oc size + oc last ]",
    "Transaction atomic: [ | var f | f := nil. f := [ :n | n < 2 ifTrue: [ n ] ifFalse: [ (f \
     value: n - 1) + (f value: n - 2) ] ]. f value: 15 ]",
    "Transaction atomic: [ (((1 to: 300) asArray collect: [ :i | i * 7 \\\\ 101 ]) \
     asSortedCollection: [ :a :b | a >= b ]) asArray ]",
    "Transaction atomic: [ (2 raisedTo: 200) printString size + (100 factorial printString size) ]",
    "Transaction atomic: [ [ 1 / 0 ] on: ZeroDivide do: [ :e | e return: 7 ] ]",
    "Transaction atomic: [ | var r | r := 0. [ r := 1 ] ensure: [ r := r + 10 ]. r ]",
    "Transaction atomic: [ #(1 2 3 4) detect: [ :e | e > 2 ] ]",
    "Transaction atomic: [ | d | d := Dictionary new. 1 to: 200 do: [ :i | d at: i printString \
     put: i ]. (d at: '77') + d size ]",
    "| var x | x := 0. 1 to: 50 do: [ :i | x := x + (Transaction atomic: [ i * 2 ]) ]. x",
    "| oc | oc := OrderedCollection new. oc addLast: 1. [ Transaction atomic: [ oc addLast: 2. oc \
     addLast: 3. 1 / 0 ] ] on: ZeroDivide do: [ :e | e return: nil ]. oc size",
    "| var x | x := 0. [ Transaction atomic: [ 1 to: 100 do: [ :i | x := x + i ]. 1 / 0 ] ] on: \
     ZeroDivide do: [ :e | e return: nil ]. x",
    "| a | a := Array new: 3. [ Transaction atomic: [ a at: 1 put: 5. Transaction atomicNested: [ \
     a at: 2 put: 6 ]. 1 / 0 ] ] on: ZeroDivide do: [ :e | e return: nil ]. a",
    "Transaction atomic: [ | a | a := Array new: 3. Transaction atomicNested: [ a at: 1 put: 5. 1 \
     to: 100 do: [ :i | a at: 2 put: i ] ]. a ]",
    // Stores inside an `atomicNested:` layer into an object or a context the enclosing label
    // allocated, the layer then discarded (the review of slice WS-J3b1): compiled code's window is
    // the innermost label's ranges (`Attempt::innermost_chunks`), so the store goes through the
    // helper and the layer's undo restores it; after a merge the merged objects are the enclosing
    // label's and their stores go inline. Each answers as with the JIT off: 1, 1, 100, 2000.
    "Transaction atomic: [ | oc | oc := OrderedCollection new. oc addLast: 1. [ Transaction \
     atomicNested: [ oc addLast: 2. 1 / 0 ] ] on: ZeroDivide do: [ :e | e return: nil ]. oc size ]",
    "Transaction atomic: [ | var x | x := 1. [ Transaction atomicNested: [ x := 2. 1 / 0 ] ] on: \
     ZeroDivide do: [ :e | e return: nil ]. x ]",
    "Transaction atomic: [ | var x | x := 100. [ Transaction atomicNested: [ 1 to: 3000 do: [ :i | \
     x := i ]. 1 / 0 ] ] on: ZeroDivide do: [ :e | e return: nil ]. x ]",
    "Transaction atomic: [ | var oc | Transaction atomicNested: [ oc := OrderedCollection new ]. 1 \
     to: 2000 do: [ :i | oc addLast: i ]. oc size ]",
    // The same three with a read of a shared region's Array first inside the layer (§4.14.5): its
    // ownership test (ADR-019 J.7) refreshes the record's own ranges under the layer's stamp, so a
    // window taken from them would hold the enclosing label's objects. Only these fail with the
    // window seeded to the record's ranges; without the read those are never current in a layer.
    "| r a | r := SharedRegion create. a := r allocateDuring: [ Array with: 0 ]. Transaction \
     atomic: [ | oc | oc := OrderedCollection new. oc addLast: 1. [ Transaction atomicNested: [ a \
     at: 1. oc addLast: 2. 1 / 0 ] ] on: ZeroDivide do: [ :e | e return: nil ]. oc size ]",
    "| r a | r := SharedRegion create. a := r allocateDuring: [ Array with: 0 ]. Transaction \
     atomic: [ | var x | x := 1. [ Transaction atomicNested: [ a at: 1. x := 2. 1 / 0 ] ] on: \
     ZeroDivide do: [ :e | e return: nil ]. x ]",
    "| r a | r := SharedRegion create. a := r allocateDuring: [ Array with: 0 ]. Transaction \
     atomic: [ | var x | x := 100. [ Transaction atomicNested: [ a at: 1. 1 to: 3000 do: [ :i | x \
     := i ]. 1 / 0 ] ] on: ZeroDivide do: [ :e | e return: nil ]. x ]",
    "#(1 2 3 4) do: [ :e | Transaction atomic: [ e > 2 ifTrue: [ ^ e ] ] ]. 0",
    "Transaction atomic: [ nil foo ]",
    "Transaction atomic: [ 3 + nil ]",
];

fn answers(setting: u8) -> Vec<String> {
    let mut session = open(Mode::Parallel { workers: 1 }, setting);
    DOITS.iter().map(|d| session.eval(d)).collect()
}

/// Skips a test where the system gives no executable region (elsewhere than macOS on arm64, Windows and
/// Linux on x86-64, where the JIT compiles); there the region must be given (ADR-036 C.2, and
/// C.3 since slice WS-J2a).
fn region_available() -> bool {
    let given = mt_jit::Region::new(mt_jit::REGION_BYTES, false).is_ok();
    assert!(
        given
            || !cfg!(any(
                all(target_os = "macos", target_arch = "aarch64"),
                all(any(windows, target_os = "linux"), target_arch = "x86_64")
            )),
        "macOS on arm64, Windows and Linux on x86-64 give the JIT its region (ADR-036 C.2, C.3, C.6)"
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
    // Slices WS-J3b1 and WS-J3b2: the attempts ran compiled `InAttempt` code, on both
    // architectures.
    assert!(
        t.attempt_compiled > 20 && t.attempt_entries > 100,
        "the attempts compiled and entered InAttempt code: {t:?}"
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

/// The two operands of a comparison, `a` and `b`, built separately, a value on 200 shared levels or
/// one nested 100 000 deep, which overflowed the native stack of any thread to 0.9.1; and the sends
/// of the relations between them, in a loop that runs `passes` times, long enough to compile where
/// it is 3000.
fn comparison(build: &str, passes: usize) -> String {
    format!(
        "| build a b var n | build := {build}. a := build value. b := build value. n := 0. \
         1 to: {passes} do: [ :i | (a = b) & (a == b) & (a perform: #== with: b) & (a ~= b) not & \
         (a ~~ b) not ifTrue: [ n := n + 1 ] ]. n"
    )
}

const SHARED: &str = "[ | var v | v := 1 -> 2. 1 to: 200 do: [ :i | v := v -> v ]. v ]";
const NESTED: &str = "[ | var v | v := 0. 1 to: 100000 do: [ :i | v := i -> v ]. v ]";

/// §1.1, §1.7.4 (slice WS-EQ): values whose parts are shared or nest deeply compare, in
/// interpreted and in compiled code, on the caller's thread and on a pool worker's.
#[test]
fn shared_and_deeply_nested_values_compare_in_compiled_code_and_on_workers() {
    let _serial = SERIAL.lock().unwrap_or_else(PoisonError::into_inner);
    let settings: &[u8] = if region_available() {
        &[JIT_OFF, JIT_ON]
    } else {
        &[JIT_OFF]
    };
    let shared = comparison(SHARED, 3000);
    let nested = comparison(NESTED, 3);
    for mode in [Mode::Reference { seed: 1 }, Mode::Parallel { workers: 1 }] {
        for &setting in settings {
            let mut session = open(mode, setting);
            assert_eq!(session.eval(&shared), "3000", "{mode:?}, JIT {setting}");
            assert_eq!(session.eval(&nested), "3", "{mode:?}, JIT {setting}");
        }
    }
    for &setting in settings {
        let (mut session, _pool) = open_pool(4, setting, registry());
        let spread = format!(
            "| fs | fs := (1 to: 8) collect: [ :k | [ {} ] future ]. \
             (fs collect: [ :f | f value ]) asSet",
            comparison(NESTED, 1)
        );
        assert_eq!(session.eval(&spread), "a Set(1)", "JIT {setting}");
    }
}

/// Working storage of a comparison that cannot be had is the existing out-of-memory (slice
/// WS-EQ): it ends the process — an error of the run for the first one, `ResourceExhausted` at the
/// future's observer for a child —, whichever send asks and whatever runs it, and never the
/// program. An injected failure falls on each of the run's last allocations and growths in turn;
/// an ordinary allocation it falls on is an `InjectedFault`, the comparison's growth
/// `OutOfMemory`. Where it falls on the process of a future that was accepted, the future fails
/// (§27.6.7): an `IndependentFailure` at its observer.
#[test]
fn a_comparisons_working_storage_that_cannot_be_had_is_the_existing_out_of_memory() {
    let _serial = SERIAL.lock().unwrap_or_else(PoisonError::into_inner);
    let settings: &[u8] = if region_available() {
        &[JIT_OFF, JIT_ON]
    } else {
        &[JIT_OFF]
    };
    let compare = [
        "a = b",
        "a == b",
        "a perform: #== with: b",
        "(a ~~ b) not",
        "Transaction atomic: [ a == b ]",
        "[ a = b ] future value",
        "[ [ a == b ] future value ] on: ResourceExhausted do: [ :e | e class name ]",
    ];
    for &setting in settings {
        let mut session = open(Mode::Parallel { workers: 1 }, setting);
        for asked in compare {
            let source = format!(
                "| build a b | build := [ | var v | v := 0. 1 to: 2000 do: [ :i | v := i -> v ]. v \
                 ]. a := build value. b := build value. {asked}"
            );
            let application = AllocationClass::Application.index();
            let count = |s: &Session| s.heap.alloc_stats().count[application];
            assert_eq!(session.eval(&source), "true", "{asked}");
            let before = count(&session);
            assert_eq!(session.eval(&source), "true", "{asked}");
            let made = count(&session) - before;
            let mut met = 0;
            for after in made.saturating_sub(60)..made + 60 {
                let process = session.process(&source);
                session
                    .heap
                    .inject_allocation_failure(AllocationClass::Application, after);
                let mut executor = Executor::new(&mut session.interp, &mut session.heap);
                let pid = executor.admit(process).expect("admitted");
                let run = executor.run_until(pid, Some(500_000_000), None);
                // Disarms what the run did not reach: a run's end allocates none of this class.
                session
                    .heap
                    .inject_allocation_failure(AllocationClass::Settlement, u64::MAX);
                let what = format!("JIT {setting}, {asked}, failing request {after}");
                match session.answer(&run) {
                    answer if answer == "true" => {}
                    answer if answer.contains("InjectedFault") => {}
                    answer if answer.contains("IndependentFailure") => {
                        assert!(asked.contains("future"), "{what}: {answer}");
                    }
                    answer if answer.contains("OutOfMemory") => {
                        assert!(!asked.contains("future"), "{what}: {answer}");
                        met += 1;
                    }
                    answer if answer.contains("ResourceExhausted") => {
                        assert!(asked.contains("future"), "{what}: {answer}");
                        met += 1;
                    }
                    answer => panic!("{what}: {answer}"),
                }
            }
            assert!(met > 0, "JIT {setting}, {asked}: no growth failed");
            // The session goes on.
            assert_eq!(session.eval(&source), "true", "{asked}");
        }
    }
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
        // Inside attempts (slice WS-J3b1).
        "Transaction atomic: [ | var x | x := 0. 1 to: 3000 do: [ :i | x := x + i ]. x ]",
        "| var x | x := 0. 1 to: 50 do: [ :i | x := x + (Transaction atomic: [ i * 2 ]) ]. x",
        "Transaction atomic: [ | var f | f := nil. f := [ :n | n < 2 ifTrue: [ n ] ifFalse: [ (f \
         value: n - 1) + (f value: n - 2) ] ]. f value: 12 ]",
        "| oc | oc := OrderedCollection new. oc addLast: 1. [ Transaction atomic: [ oc addLast: 2. \
         oc addLast: 3. 1 / 0 ] ] on: ZeroDivide do: [ :e | e return: nil ]. oc size",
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

/// Slice WS-EN (§8.3, §8.5; ADR-003's notes): an `ensure:` whose protected block ended normally
/// holds the cancellation mask while its body runs the cleanup, and compiled code honours it. A
/// loop is stopped at many places: the mask is as deep as the stack holds such activations, and a
/// request made there ends the process only after a whole cleanup for every protected block that
/// completed.
#[test]
fn a_cleanup_after_a_normal_end_is_whole_in_compiled_code() {
    let _serial = SERIAL.lock().unwrap_or_else(PoisonError::into_inner);
    if !region_available() {
        return;
    }
    const LOOP: &str = "[ true ] whileTrue: [ \
         [ EnLog at: 1 put: (EnLog at: 1) + 1 ] ensure: [ \
           1 to: 9 do: [ :k | EnLog at: 3 put: k ]. EnLog at: 2 put: (EnLog at: 2) + 1 ] ]";
    for setting in [JIT_OFF, JIT_ON, JIT_STRESS] {
        let mut session = open(Mode::Parallel { workers: 1 }, setting);
        session.eval("Smalltalk at: #EnLog put: (SharedStorage size: 3 initial: 0). 0");
        let (mut masked, mut unmasked) = (0, 0);
        for place in 0..120 {
            session.eval("EnLog at: 1 put: 0. EnLog at: 2 put: 0. 0");
            let mut process = session.process(LOOP);
            let mut request = |session: &mut Session, quantum: u32| {
                let step = session
                    .interp
                    .run_for(&mut session.heap, &mut process, quantum);
                let holders = process
                    .frames
                    .iter()
                    .filter(|frame| frame.marker == mt_process::Marker::MaskedCleanup)
                    .count();
                assert_eq!(process.cancel.mask_depth as usize, holders, "place {place}");
                (step, holders, process.cancel.handle())
            };
            assert_eq!(request(&mut session, 3_000).0, Step::Yield);
            let (step, holders, word) = request(&mut session, 1 + place);
            assert_eq!(step, Step::Yield);
            if holders == 0 {
                unmasked += 1;
            } else {
                masked += 1;
            }
            word.store(true, std::sync::atomic::Ordering::Relaxed);
            assert_eq!(
                request(&mut session, 3_000).0,
                Step::Terminated(Termination::Cancelled),
                "setting {setting}, place {place}"
            );
            assert_eq!(
                session.eval("(EnLog at: 1) <= (EnLog at: 2)"),
                "true",
                "setting {setting}, place {place}: a cleanup was skipped or cut off"
            );
        }
        assert!(
            masked > 10 && unmasked > 10,
            "{masked} places in a cleanup, {unmasked} outside"
        );
    }
}

/// Slice NF1 (§8.3; ADR-003's amendment): no handler outside a cancellation's cleanup is asked for
/// the cleanup's error, wherever a loop is stopped, compiled code or not: the process ends as that
/// failure; it is a plain one here, no task. `CxLog` counts the cleanup's begins, the handler's runs
/// and the statements after it.
#[test]
fn a_handler_outside_a_cancellations_cleanup_is_not_asked_in_compiled_code() {
    let _serial = SERIAL.lock().unwrap_or_else(PoisonError::into_inner);
    if !region_available() {
        return;
    }
    for setting in [JIT_OFF, JIT_ON, JIT_STRESS] {
        let mut session = open(Mode::Parallel { workers: 1 }, setting);
        session.eval("Smalltalk at: #CxLog put: (SharedStorage size: 3 initial: 0). 0");
        for way in ["e return: 1", "e retry", "e retryUsing: [ 2 ]", "3"] {
            let source = format!(
                "[ [ [ true ] whileTrue: [ 1 to: 9 do: [ :k | k printString ] ] ] ensure: [ \
                 CxLog at: 1 put: (CxLog at: 1) + 1. Error signal ] ] on: Error do: [ :e | \
                 CxLog at: 2 put: (CxLog at: 2) + 1. {way} ]. CxLog at: 3 put: 1"
            );
            for place in 0..12 {
                session.eval("1 to: 3 do: [ :i | CxLog at: i put: 0 ]. 0");
                let mut process = session.process(&source);
                let mut run = |session: &mut Session, quantum: u32| {
                    let step = session
                        .interp
                        .run_for(&mut session.heap, &mut process, quantum);
                    (step, process.cancel.handle())
                };
                let (step, word) = run(&mut session, 3_000 + place);
                assert_eq!(step, Step::Yield);
                word.store(true, std::sync::atomic::Ordering::Relaxed);
                let (step, _) = run(&mut session, 30_000);
                assert!(
                    matches!(step, Step::Terminated(Termination::Unhandled(_))),
                    "setting {setting}, {way}, place {place}: {step:?}"
                );
                assert!(process.cancel.is_under_way(), "retained for the outcome");
                assert_eq!(
                    session.eval("(CxLog at: 1) * 100 + ((CxLog at: 2) * 10) + (CxLog at: 3)"),
                    "100",
                    "setting {setting}, {way}, place {place}"
                );
            }
        }
    }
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
        // Inside attempts (slice WS-J3b1): closures and objects allocated in the attempt's chunks.
        "Transaction atomic: [ | var s | s := 0. 1 to: 200 do: [ :i | s := s + ([ :k | k + 1 ] \
         value: i) ]. s ]",
        "| var s | s := 0. Transaction atomic: [ #(1 2 3 4 5) do: [ :e | s := s + ([ e * 2 ] \
         value) ] ]. s",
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

/// Attempts and their answers with the JIT off: a loop, a mode switch from a loop, a rollback.
const ATTEMPTS: [(&str, &str); 3] = [
    (
        "Transaction atomic: [ | var x | x := 0. 1 to: 3000 do: [ :i | x := x + i ]. x ]",
        "4501500",
    ),
    (
        "| var x | x := 0. 1 to: 50 do: [ :i | x := x + (Transaction atomic: [ i * 2 ]) ]. x",
        "2550",
    ),
    (
        "| oc | oc := OrderedCollection new. oc addLast: 1. [ Transaction atomic: [ oc addLast: 2. \
         oc addLast: 3. 1 / 0 ] ] on: ZeroDivide do: [ :e | e return: nil ]. oc size",
        "1",
    ),
];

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
    // Attempts too (the review's finding 1 of slice WS-J3b1): their own interpreter, an attempt's
    // stores undone by its rollback.
    for (doit, want) in ATTEMPTS {
        assert_eq!(session.eval(doit), want, "{doit}");
    }
    let t = mt_interp::jit::take_totals();
    assert_eq!((t.compiled, t.entries), (0, 0), "{t:?}");
    mt_interp::jit::collect_stats(false);
}

/// ADR-036 D.4 (b), the administrator's decision D164 (question 3; slice WS-J4): a session under
/// either Level 0 form runs no compiled code with its JIT on. `run_for` sends every quantum of a
/// `--level0` session's process to `run_level0` — or to a shell's or an attempt's mode — before it
/// tests the JIT, and `run_jit` is the only way into compiled code: a block's activation,
/// `perform:`, a structured child's callback entry and a process the program creates (a future,
/// `parallelCollect:`'s children) push frames the next quantum dispatches the same way. The
/// doits, which compile under the JIT alone, answer as with the JIT off, Level 0 issues its
/// attempts, and the JIT's own counts stay at zero — nothing compiled, no entry, no step of
/// `run_jit`, no exit, the code table empty and the region's bytes its trampolines' —, so that a
/// change that lets compiled code into a Level 0 session fails here. The same doits under the
/// JIT alone compile and enter code: the counts read are live.
#[test]
fn a_level0_session_runs_no_compiled_code() {
    let _serial = SERIAL.lock().unwrap_or_else(PoisonError::into_inner);
    if !region_available() {
        return;
    }
    let mut doits: Vec<&str> = DOITS.to_vec();
    doits.extend([
        // Restricted Level 0's candidates (ADR-022 C.1): sends of methods with a loop.
        "| a b | a := 30 factorial. b := 1071 gcd: 462. a + b",
        "| var sum | sum := 0. 1 to: 20 do: [ :i | sum := sum + (i + 20) factorial ]. sum",
        // `perform:`, a flat re-dispatch.
        "(3 perform: #factorial) + (#(1 2 3) perform: #inject:into: with: 0 with: [ :a :b | a + \
         b ])",
        // A process the doit creates, and a structured child's callback entry.
        "[ (1 to: 3000) inject: 0 into: [ :a :b | a + b ] ] future value",
        "((1 to: 8) parallelCollect: [ :i | (1 to: 500) inject: i into: [ :a :b | a + b ] ]) \
         asArray",
    ]);
    let run = |setting: u8, form: Level0Form| {
        let mut session = open(Mode::Parallel { workers: 1 }, setting);
        session.interp.world.set_level0_form(form);
        let answers: Vec<String> = doits.iter().map(|d| session.eval(d)).collect();
        (session, answers)
    };
    let (_, off) = run(JIT_OFF, Level0Form::Off);
    mt_interp::jit::collect_stats(true);
    let _ = mt_interp::jit::take_totals();
    for form in [Level0Form::Restricted, Level0Form::Broad] {
        let trampolines = mt_jit::Region::new(mt_jit::REGION_BYTES, false)
            .expect("a code region")
            .used();
        let (session, answers) = run(JIT_ON, form);
        let t = mt_interp::jit::take_totals();
        for ((doit, a), b) in doits.iter().zip(&off).zip(&answers) {
            assert_eq!(a, b, "{form:?}, the JIT on: {doit}");
        }
        assert_eq!(
            (
                t.compiled,
                t.entries,
                t.interpreted,
                t.helper_sends,
                t.total_exits()
            ),
            (0, 0, 0, 0, 0),
            "{form:?}: compiled code ran in a Level 0 session: {t:?}"
        );
        let region = session.interp.world.jit_region().expect("the region");
        assert_eq!(region.entries(), 0, "{form:?}: the code table");
        assert_eq!(region.used(), trampolines, "{form:?}: the region's bytes");
        let attempts = session.interp.world.level0_counters().snapshot()[1];
        assert!(attempts > 0, "{form:?}: Level 0 issued no attempt");
    }
    // The control: the same doits under the JIT alone compile and enter code.
    let (session, answers) = run(JIT_ON, Level0Form::Off);
    let t = mt_interp::jit::take_totals();
    assert_eq!(answers, off, "the JIT alone");
    let region = session.interp.world.jit_region().expect("the region");
    assert!(
        t.compiled > 50 && t.entries > 100 && region.entries() > 50,
        "the JIT alone compiled and entered code: {t:?}"
    );
    // Slice WS-J3b1: the attempts among the doits too, so that the zero counts under Level 0
    // cover the attempts' arm of `run_for` (`run_in_attempt` tests Level 0 itself).
    assert!(
        t.attempt_entries > 100,
        "the JIT alone entered InAttempt code: {t:?}"
    );
    mt_interp::jit::collect_stats(false);
}

/// A.4: the doits under the smallest code budget answer as the interpreter — under the exit
/// stress with the region flushed many times (in a world stop, at a turn of `run_jit`), at once
/// whenever it is full; with the JIT on alone (slice WS-K80) with the region full and waiting
/// for its payback, what it cannot compile run interpreted, its flushes fewer.
#[test]
fn the_doits_answer_as_the_interpreter_under_a_small_code_budget() {
    let _serial = SERIAL.lock().unwrap_or_else(PoisonError::into_inner);
    if !region_available() {
        return;
    }
    let doits: Vec<String> = DOITS.iter().map(|d| d.to_string()).collect();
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
    assert!(t.deferred > 0, "the region filled and waited: {t:?}");
    let stressed = run(JIT_STRESS, mt_jit::MIN_BUDGET);
    let s = mt_interp::jit::take_totals();
    assert_eq!(stressed, off, "a small budget under the exit stress");
    assert!(s.flushes > 5, "the region flushed: {s:?}");
    assert!(
        t.flushes < s.flushes && t.compiled < s.compiled,
        "the payback rule flushed and compiled less than the stress's immediate flush: {t:?} \
         against {s:?}"
    );
    mt_interp::jit::collect_stats(false);
}

/// A doit that calls each of `blocks` distinct blocks once a pass, `passes` passes (the size
/// audit's round robin in small: slice WS-K80), and its answer.
fn round_robin(blocks: usize, passes: usize) -> (String, String) {
    let mut doit = format!("| blocks var s | blocks := Array new: {blocks}. ");
    for k in 1..=blocks {
        doit.push_str(&format!("blocks at: {k} put: [ :x | x + {k} ]. "));
    }
    doit.push_str(&format!(
        "s := 0. 1 to: {passes} do: [ :pass | blocks do: [ :b | s := b value: s ] ]. s"
    ));
    let answer = passes * blocks * (blocks + 1) / 2;
    (doit, answer.to_string())
}

/// The payback rule's forcing test (ADR-036 A.4 as amended by slice WS-K80; the size audit's F9),
/// whatever the image's size: a working set past the smallest budget — 200 blocks of a few
/// hundred bytes of code each against 16K — called round robin is not recompiled at every pass.
/// Under the exit stress, whose region flushes at once, every pass compiles every block again;
/// with the JIT on the region fills once and waits for its payback, the blocks it holds running
/// compiled and the others interpreted; the answers are the interpreter's. (Many workers: the
/// suite under `MANYTALK_JIT_CODE_BUDGET=16K` and `--parallel`, ADR-036's notes of the slice.)
#[test]
fn a_working_set_past_the_budget_is_not_recompiled_at_every_pass() {
    let _serial = SERIAL.lock().unwrap_or_else(PoisonError::into_inner);
    if !region_available() {
        return;
    }
    let (doit, answer) = round_robin(200, 20);
    let run = |setting| {
        let mut session =
            open_with_budget(Mode::Parallel { workers: 1 }, setting, mt_jit::MIN_BUDGET);
        session.eval(&doit)
    };
    assert_eq!(run(JIT_OFF), answer, "the interpreter");
    mt_interp::jit::collect_stats(true);
    let _ = mt_interp::jit::take_totals();
    assert_eq!(run(JIT_STRESS), answer, "the exit stress");
    let s = mt_interp::jit::take_totals();
    assert!(
        s.compiled >= 200 * 20 / 2,
        "the stress's region recompiles the blocks at every pass: {s:?}"
    );
    assert_eq!(run(JIT_ON), answer, "the JIT on");
    let t = mt_interp::jit::take_totals();
    assert!(
        t.compiled < 200 && t.flushes <= 1 && t.deferred > 0 && t.entries > 0,
        "each block compiled once at most, the rest deferred: {t:?}"
    );
    mt_interp::jit::collect_stats(false);
}

/// Of the workers that found the array of the code table's methods full, the first one doubles it. The
/// others come with the length of the old one and find a longer one.
#[test]
fn the_code_tables_array_is_doubled_by_the_first_worker_that_finds_it_full() {
    let _serial = SERIAL.lock().unwrap_or_else(PoisonError::into_inner);
    if !region_available() {
        return;
    }
    let mut session = open(Mode::Parallel { workers: 1 }, JIT_ON);
    assert_eq!(session.eval("3 + 4"), "7");
    let mut process = session.process("nil");
    let full = session.interp.jit_method_slots(&session.heap);
    assert!(full > 0);
    for (seen, slots) in [
        (full, 2 * full),
        (full, 2 * full),
        (0, 2 * full),
        (2 * full, 4 * full),
        (2 * full, 4 * full),
        (full, 4 * full),
    ] {
        let Session { interp, heap, .. } = &mut session;
        assert!(interp.jit_grow_from(heap, &mut process, seen));
        assert_eq!(interp.jit_method_slots(heap), slots, "seen: {seen}");
    }
}

/// Eight workers run 500 new blocks each at once. The array is as long as their entries need, so it
/// has doubled as often as for one worker. It grew to millions of slots. (`yourself` keeps the compiler
/// from inlining the block.)
#[test]
fn the_code_tables_array_is_as_long_as_its_entries_need_on_eight_workers() {
    let _serial = SERIAL.lock().unwrap_or_else(PoisonError::into_inner);
    if !region_available() {
        return;
    }
    let child = |c: usize| {
        let sends: String = (1..=500)
            .map(|k| format!("s := [ :x | x + {} ] yourself value: s. ", c * 500 + k))
            .collect();
        format!("[ | var s | s := 0. {sends}s ] future")
    };
    let children: Vec<String> = (0..8).map(child).collect();
    let doit = format!(
        "({{ {} }} collect: [ :f | f value ]) inject: 0 into: [ :a :b | a + b ]",
        children.join(". ")
    );
    for round in 0..5 {
        let (mut session, _pool) = open_pool(8, JIT_ON, registry());
        assert_eq!(session.eval(&doit), "8002000");
        let entries = session
            .interp
            .world
            .jit_region()
            .expect("a region")
            .entries();
        let slots = session.interp.jit_method_slots(&session.heap);
        assert!(
            entries >= 4000 && slots >= 2 * entries && slots < 4 * entries,
            "round {round}: {slots} slots for {entries} entries"
        );
    }
}

/// A doit whose compiled frames and inline caches live across the region's growths (slice WS-K80):
/// the doit's method and `Array>>do:` are compiled and on the stack, the send site `f value:`
/// fills its inline cache with `f`'s code at the first pass, and `blocks` distinct blocks, called
/// round robin `passes` times, need more code than the region's first size. Its answer.
fn growing_doit(blocks: usize, passes: usize) -> (String, String) {
    let mut doit = format!("| blocks f var s | blocks := Array new: {blocks}. ");
    for k in 1..=blocks {
        doit.push_str(&format!("blocks at: {k} put: [ :x | x + {k} ]. "));
    }
    doit.push_str(&format!(
        "f := [ :n | n + 1 ]. s := 0. \
         1 to: {passes} do: [ :pass | blocks do: [ :b | s := f value: (b value: s) ] ]. s"
    ));
    let answer = passes * (blocks * (blocks + 1) / 2 + blocks);
    (doit, answer.to_string())
}

/// The growth rule's forcing test (slice WS-K80, D185; ADR-036 A.4 as amended), whatever the
/// image's size: a region that starts at the smallest size and may grow to 64 times it grows
/// while the doit's compiled frames are live and its inline caches filled — the frames return
/// into their code, the caches keep hitting the code they hold — instead of flushing; every block
/// is compiled once, the region never flushed, and the answers are the interpreter's, the doit
/// run twice. (Many workers: the suite under `--parallel`, ADR-036's notes of the slice.)
#[test]
fn the_region_grows_under_live_compiled_frames_and_inline_caches() {
    let _serial = SERIAL.lock().unwrap_or_else(PoisonError::into_inner);
    if !region_available() {
        return;
    }
    let (doit, answer) = growing_doit(200, 20);
    let mut off = open(Mode::Parallel { workers: 1 }, JIT_OFF);
    assert_eq!(off.eval(&doit), answer, "the interpreter");
    mt_interp::jit::collect_stats(true);
    let _ = mt_interp::jit::take_totals();
    let mut session = open_growing(
        Mode::Parallel { workers: 1 },
        JIT_ON,
        mt_jit::MIN_BUDGET,
        64 * mt_jit::MIN_BUDGET,
    );
    assert_eq!(session.eval(&doit), answer, "the JIT on");
    let region = Arc::clone(session.interp.world.jit_region().expect("the region"));
    let t = mt_interp::jit::take_totals();
    assert!(
        region.grows() >= 2 && region.budget() > 2 * mt_jit::MIN_BUDGET,
        "grown, {} bytes after {} growths: {t:?}",
        region.budget(),
        region.grows()
    );
    assert_eq!(region.flushes(), 0, "never flushed: {t:?}");
    assert!(
        t.compiled < 260 && t.ic_fills > 0 && t.entries > 0,
        "each block compiled once, the caches filled: {t:?}"
    );
    // Again: a new doit, its blocks new methods compiled beside the first run's code.
    assert_eq!(session.eval(&doit), answer, "again");
    mt_interp::jit::collect_stats(false);
}

/// The limit (slice WS-K80, D185; `--jit-code-limit`): the region grows up to it and no further,
/// then waits under the payback rule alone, the blocks it cannot hold run interpreted, the answer
/// the interpreter's.
#[test]
fn the_region_grows_up_to_its_limit_and_no_further() {
    let _serial = SERIAL.lock().unwrap_or_else(PoisonError::into_inner);
    if !region_available() {
        return;
    }
    let (doit, answer) = growing_doit(200, 20);
    mt_interp::jit::collect_stats(true);
    let _ = mt_interp::jit::take_totals();
    let mut session = open_growing(
        Mode::Parallel { workers: 1 },
        JIT_ON,
        mt_jit::MIN_BUDGET,
        4 * mt_jit::MIN_BUDGET,
    );
    assert_eq!(session.eval(&doit), answer);
    let region = Arc::clone(session.interp.world.jit_region().expect("the region"));
    let t = mt_interp::jit::take_totals();
    assert_eq!(
        (region.budget(), region.limit(), region.grows()),
        (4 * mt_jit::MIN_BUDGET, 4 * mt_jit::MIN_BUDGET, 2),
        "grown twice, to its limit: {t:?}"
    );
    assert!(
        region.full() && t.deferred > 0 && t.flushes <= 1 && t.compiled < 200,
        "at the limit the payback rule alone: {t:?}"
    );
    mt_interp::jit::collect_stats(false);
}

/// `RuntimeDiagnostics jit` (slice WS-E11; ADR-036 as amended, the System view's group D) reads
/// the region where its counts already are: the setting, the entries with code, the bytes used
/// within the size, the limit it grows up to and its growths — here the doit's two, to its limit —
/// and the exits by cause only while `MANYTALK_JIT_STATS`' collecting merges every quantum's counts
/// (`nil` otherwise: no count of its own on the exit path); full at its limit, and a small region
/// under the exit stress flushed. With the JIT off nothing compiles and the reading counts nothing.
#[test]
fn the_jit_reading_answers_the_regions_counts_and_the_exits_only_where_merged() {
    let _serial = SERIAL.lock().unwrap_or_else(PoisonError::into_inner);
    if !region_available() {
        return;
    }
    let (doit, answer) = growing_doit(200, 20);
    mt_interp::jit::collect_stats(false);
    let mut session = open_growing(
        Mode::Parallel { workers: 1 },
        JIT_ON,
        mt_jit::MIN_BUDGET,
        4 * mt_jit::MIN_BUDGET,
    );
    assert_eq!(session.eval(&doit), answer);
    let region = Arc::clone(session.interp.world.jit_region().expect("the region"));
    assert!(
        region.full(),
        "at its limit the region waits for its payback"
    );
    let read = |session: &mut Session, expression: &str| {
        session.eval(&format!("| r | r := RuntimeDiagnostics jit. {expression}"))
    };
    assert_eq!(
        read(&mut session, "r at: 10"),
        "true",
        "full, as the region is"
    );
    assert_eq!(read(&mut session, "r size"), "11");
    assert_eq!(read(&mut session, "(r at: 1) == #on"), "true");
    assert_eq!(
        read(
            &mut session,
            "(r at: 3) > 0 and: [ (r at: 3) <= (r at: 2) ]"
        ),
        "true"
    );
    assert_eq!(
        read(
            &mut session,
            "(r at: 4) > 0 and: [ (r at: 4) <= (r at: 5) ]"
        ),
        "true"
    );
    assert_eq!(read(&mut session, "(r at: 5) <= (r at: 6)"), "true");
    assert_eq!(
        read(&mut session, "r at: 7"),
        (4 * mt_jit::MIN_BUDGET).to_string(),
        "the limit (--jit-code-limit)"
    );
    assert_eq!(
        read(&mut session, "r at: 9"),
        "2",
        "grown twice, to its limit"
    );
    assert_eq!(
        read(
            &mut session,
            "(r at: 8) >= 0 and: [ (r at: 10) == true or: [ (r at: 10) == false ] ]"
        ),
        "true"
    );
    assert_eq!(read(&mut session, "(r at: 11) isNil"), "true", "not merged");
    mt_interp::jit::collect_stats(true);
    let _ = mt_interp::jit::take_totals();
    assert_eq!(session.eval(&doit), answer);
    assert_eq!(
        read(&mut session, "(r at: 11) size"),
        "15",
        "every cause but none"
    );
    assert_eq!(
        read(
            &mut session,
            "(r at: 11) inject: 0 into: [ :sum :each | sum + (each at: 2) ]"
        )
        .parse::<u64>()
        .map(|n| n > 0),
        Ok(true),
        "the doit's exits, merged at its quanta's ends"
    );
    assert_eq!(
        read(
            &mut session,
            "((r at: 11) first at: 1) asString = 'step_instr'"
        ),
        "true",
        "the causes by their names, a Symbol each"
    );
    mt_interp::jit::collect_stats(false);
    // A forced flush (RV-E11's nit): under the exit stress a small region is flushed whenever it
    // fills, and the reading counts the region's flushes.
    let mut stressed = open_with_budget(
        Mode::Parallel { workers: 1 },
        JIT_STRESS,
        mt_jit::MIN_BUDGET,
    );
    assert_eq!(stressed.eval(&doit), answer);
    let flushes = Arc::clone(stressed.interp.world.jit_region().expect("the region")).flushes();
    assert!(flushes > 0, "the stressed region flushed");
    assert_eq!(
        read(
            &mut stressed,
            "(r at: 1) == #stress and: [ (r at: 8) >= 1 ]"
        ),
        "true",
        "the setting and the flushes"
    );
    let mut off = open(Mode::Parallel { workers: 1 }, JIT_OFF);
    assert_eq!(off.eval(&doit), answer);
    assert_eq!(
        off.eval(
            "| r | r := RuntimeDiagnostics jit. \
             (r at: 1) == #off and: [ (r at: 2) = 0 and: [ (r at: 3) = 0 \
               and: [ (r at: 9) = 0 and: [ (r at: 10) == false ] ] ] ]"
        ),
        "true",
        "nothing compiled with the JIT off"
    );
}

/// The dead-code rule (slice WS-K80; D185 as the integrator widened it), the residual case of a
/// doit stream, whatever the image's size: a region of 256K, which may grow to 16 times it (the
/// hot set below needs about 60K of code, a doit about 6K), fills with doits run once — each a new method, collected once it answered —; then a
/// small working set called hot finds it full, and its refusals are misses past the growth rule's
/// share, but the census finds the region's code mostly dead: the region is flushed instead of
/// grown, and the working set then runs compiled. The answers are the interpreter's.
#[test]
fn a_region_full_of_dead_doits_is_flushed_for_a_hot_working_set_instead_of_grown() {
    let _serial = SERIAL.lock().unwrap_or_else(PoisonError::into_inner);
    if !region_available() {
        return;
    }
    let size = 16 * mt_jit::MIN_BUDGET;
    let mut session = open_growing(Mode::Parallel { workers: 1 }, JIT_ON, size, 16 * size);
    mt_interp::jit::collect_stats(true);
    let _ = mt_interp::jit::take_totals();
    let region = Arc::clone(session.interp.world.jit_region().expect("the region"));
    let mut k = 0;
    while !region.full() && k < 2_000 {
        k += 1;
        let doit = format!("| var t | t := 0. 1 to: 3 do: [ :i | t := t + (i * {k}) ]. t");
        assert_eq!(session.eval(&doit), (6 * k).to_string(), "doit {k}");
    }
    assert!(region.full(), "the region filled with {k} doits");
    assert_eq!(
        session.eval("RuntimeDiagnostics collectGarbage. nil"),
        "nil"
    );
    let filled = mt_interp::jit::take_totals();
    let (hot, answer) = round_robin(8, 400);
    assert_eq!(session.eval(&hot), answer, "the hot working set");
    let t = mt_interp::jit::take_totals();
    assert_eq!(
        (region.grows(), region.budget()),
        (0, size),
        "flushed, not grown, after {k} doits: {filled:?} then {t:?}"
    );
    assert!(
        region.flushes() >= 1 && t.deferred > 0,
        "the hot set refused, then the flush: {t:?}"
    );
    assert!(
        t.compiled >= 8 && t.entries > 0,
        "the hot set compiled after the flush and entered: {t:?}"
    );
    mt_interp::jit::collect_stats(false);
}

/// The way back after the payback's flush (slice WS-K80): a method left uncompiled while the
/// region waited — its frames stamped "no entry" under the old flush count — is looked up afresh
/// once the flush moved the count, and runs compiled. The region filled by one doit, a second
/// doit's loop runs interpreted (its method and block deferred) until its steps pay for the
/// region's code, then compiled after the flush.
#[test]
fn a_method_deferred_while_the_region_waits_runs_compiled_after_the_flush() {
    let _serial = SERIAL.lock().unwrap_or_else(PoisonError::into_inner);
    if !region_available() {
        return;
    }
    let mut session = open_with_budget(Mode::Parallel { workers: 1 }, JIT_ON, mt_jit::MIN_BUDGET);
    mt_interp::jit::collect_stats(true);
    let _ = mt_interp::jit::take_totals();
    let (fill, answer) = round_robin(200, 1);
    assert_eq!(session.eval(&fill), answer);
    let region = Arc::clone(session.interp.world.jit_region().expect("the region"));
    assert!(region.full(), "the region filled");
    let filled = mt_interp::jit::take_totals();
    assert_eq!(filled.flushes, 0, "not paid for yet: {filled:?}");
    // Long enough to pay for 16K: sixteen steps a byte, about 262 000 steps.
    let doit =
        "| b var x | x := 0. b := [ :k | k + 1 ]. 1 to: 200000 do: [ :i | x := b value: x ]. x";
    assert_eq!(session.eval(doit), "200000");
    let t = mt_interp::jit::take_totals();
    assert!(
        t.deferred > 0 && t.flushes >= 1,
        "deferred, then flushed once paid for: {t:?}"
    );
    assert!(
        t.compiled >= 1 && t.entries >= 1 && t.ic_fills + t.entered >= 1,
        "the deferred loop and block compiled and ran after the flush: {t:?}"
    );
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
    // Chains of compiled frames: a block's recursion, and the kernel's sort and printing.
    let doits = [
        "| var f | f := nil. f := [ :n | n < 2 ifTrue: [ n ] ifFalse: [ (f value: n - 1) + (f \
         value: n - 2) ] ]. f value: 14",
        "(((1 to: 300) asArray collect: [ :i | i * 7 \\\\ 101 ]) asSortedCollection: [ :a :b | a \
         >= b ]) asArray",
        "(2 raisedTo: 200) printString size + (100 factorial printString size)",
    ];
    let mut session = open(Mode::Parallel { workers: 1 }, JIT_OFF);
    let want: Vec<(String, u64)> = doits.iter().map(|d| session.steps(d, 997)).collect();
    for setting in [JIT_ON, JIT_STRESS] {
        let mut session = open(Mode::Parallel { workers: 1 }, setting);
        for quantum in [13, 997] {
            for (doit, want) in doits.iter().zip(&want) {
                let mut process = session.process(doit);
                let got = loop {
                    session.interp.jit_forget();
                    match session
                        .interp
                        .run_for(&mut session.heap, &mut process, quantum)
                    {
                        Step::Continue | Step::Yield => {}
                        other => break (session.outcome(other), process.steps),
                    }
                };
                assert_eq!(&got, want, "setting {setting}, quantum {quantum}: {doit}");
            }
        }
    }
}

/// Every frame compiled code pushes — a compiled send's callee at an inline cache's hit, a callee
/// the send helper activates — is stamped from the process's generation counter beside the frame
/// stack's header as `Process::push_frame` stamps it: advanced once a push, never reset, so that
/// a `FrameRef` of a frame gone never names a live one (ADR-036 B.10; the integrator's note of
/// 2026-12-03 for TESSERA's meters keyed on `FrameRef`). The counter ends where the interpreter's
/// ends — the same pushes, each advancing it once —, and at every quantum's end the frames'
/// stamps rise strictly from the bottom to the top, the top's at most the counter.
#[test]
fn a_compiled_push_advances_the_generation_as_an_interpreted_one() {
    let _serial = SERIAL.lock().unwrap_or_else(PoisonError::into_inner);
    if !region_available() {
        return;
    }
    let doits = [
        "(((1 to: 300) asArray collect: [ :i | i * 7 \\\\ 101 ]) asSortedCollection: [ :a :b | a \
         >= b ]) asArray",
        "(2 raisedTo: 200) printString size + (100 factorial printString size)",
        "| var f | f := nil. f := [ :n | n < 2 ifTrue: [ n ] ifFalse: [ (f value: n - 1) + (f \
         value: n - 2) ] ]. f value: 12",
    ];
    // The answer, the steps and the generation counter at the end, the stamps checked at every
    // quantum's end.
    let run = |session: &mut Session, doit: &str, quantum: u32| -> (String, u64, u64) {
        let mut process = session.process(doit);
        loop {
            let step = session
                .interp
                .run_for(&mut session.heap, &mut process, quantum);
            let counter = process.frames.generation();
            let stamps: Vec<u64> = process.frames.iter().map(|f| f.generation).collect();
            assert!(
                stamps.windows(2).all(|w| w[0] < w[1])
                    && stamps.last().is_none_or(|&top| top <= counter),
                "stamps {stamps:?} under the counter {counter}: {doit}"
            );
            match step {
                Step::Continue | Step::Yield => {}
                other => return (session.outcome(other), process.steps, counter),
            }
        }
    };
    let mut session = open(Mode::Parallel { workers: 1 }, JIT_OFF);
    let want: Vec<(String, u64, u64)> = doits.iter().map(|d| run(&mut session, d, 997)).collect();
    mt_interp::jit::collect_stats(true);
    let _ = mt_interp::jit::take_totals();
    for setting in [JIT_ON, JIT_STRESS] {
        let mut session = open(Mode::Parallel { workers: 1 }, setting);
        for quantum in [13, 997] {
            for (doit, want) in doits.iter().zip(&want) {
                assert_eq!(
                    &run(&mut session, doit, quantum),
                    want,
                    "setting {setting}, quantum {quantum}: {doit}"
                );
            }
        }
    }
    let t = mt_interp::jit::take_totals();
    assert!(
        t.ic_fills > 10 && t.entered > 10,
        "compiled code pushed frames (the caches filled, callees entered): {t:?}"
    );
    mt_interp::jit::collect_stats(false);
}

/// ADR-T01 D.2 with ADR-036's send prelude (`Header0::SEND_PRELUDE_MASK`, on `TESSERA` the
/// stand-in's `REMOTE`): a stand-in carries its remote object's class in its header, so a compiled
/// site whose inline cache a resident of that class filled would run the resident's method on it.
/// It never does: every compiled hit tests the receiver's header against the mask and sends a
/// stand-in through the send helper, whose prelude looks it up in the stand-ins' protocol and
/// forwards a miss; and a stand-in that passes first fills no cache that a resident then hits.
/// The answers are the interpreter's, with the JIT on and under its exit stress. A super send tests
/// no receiver: its lookup class is its site's, and only the protocol's own methods run with a
/// stand-in as receiver.
#[test]
fn a_stand_in_never_takes_a_compiled_inline_cache_hit() {
    let _serial = SERIAL.lock().unwrap_or_else(PoisonError::into_inner);
    if !region_available() {
        return;
    }
    let setup = "| r s get print var out | \
                 r := RemoteStandInFixture basicNew balance: 3; yourself. \
                 s := RemoteStandIn for: RemoteStandInFixture \
                 oid: #[0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15] timeline: 7. \
                 get := [ :x | x balance ]. print := [ :x | x printString ]. out := nil. ";
    let doits = [
        // A resident fills the site; the stand-in then forwards, and the resident still hits.
        format!(
            "{setup}1 to: 500 do: [ :i | get value: r ]. out := get value: s. \
             {{ out first. get value: r }}"
        ),
        // The stand-in passes 500 times first, each a forward; the resident then runs its method.
        format!("{setup}1 to: 500 do: [ :i | out := get value: s ]. {{ out first. get value: r }}"),
        // One site, the stand-ins' protocol (a hit in `RemoteStandIn`) and the resident's
        // printing, in each order.
        format!(
            "{setup}1 to: 500 do: [ :i | print value: s ]. {{ print value: r. print value: s }}"
        ),
        format!(
            "{setup}1 to: 500 do: [ :i | print value: r ]. {{ print value: s. print value: r }}"
        ),
    ];
    let mut session = open(Mode::Parallel { workers: 1 }, JIT_OFF);
    let off: Vec<String> = doits.iter().map(|d| session.eval(d)).collect();
    assert_eq!(off[0], "#(#balance 3)", "the stand-in forwarded");
    assert_eq!(off[1], "#(#balance 3)", "the resident ran its own method");
    for answer in &off[2..] {
        assert_eq!(
            answer
                .matches("(remote 000102030405060708090a0b0c0d0e0f)")
                .count(),
            1,
            "one stand-in's printing, one resident's: {answer}"
        );
    }
    mt_interp::jit::collect_stats(true);
    let _ = mt_interp::jit::take_totals();
    for setting in [JIT_ON, JIT_STRESS] {
        let mut session = open(Mode::Parallel { workers: 1 }, setting);
        for (doit, want) in doits.iter().zip(&off) {
            assert_eq!(&session.eval(doit), want, "setting {setting}: {doit}");
        }
        let t = mt_interp::jit::take_totals();
        assert!(
            t.entries > 0 && t.ic_fills > 0 && t.helper_sends >= 1000,
            "setting {setting}: compiled code ran, a resident filled caches, and each of the \
             1,000 sends to the stand-in in the loops went through the send helper: {t:?}"
        );
    }
    mt_interp::jit::collect_stats(false);
}

/// §1.12, §1.7.4: at one compiled site `=` and `~=` ask a resident's class, whose `=` agrees with every
/// object here, and with a stand-in on either side answer its identity without asking that class or a
/// home; so does `super =`, in a method and in a class's own `=`, and `hash` answers the identity hash.
/// Whichever comes first and however often, no cache lets the resident's method answer where a stand-in
/// is, with the JIT on and under its exit stress, in ordinary code and in an attempt's. The class has no
/// route, so that a forward would signal `RemoteRouteMissing`.
#[test]
fn equality_with_a_stand_in_is_identity_at_a_compiled_site() {
    let _serial = SERIAL.lock().unwrap_or_else(PoisonError::into_inner);
    if !region_available() {
        return;
    }
    let stand_in = |timeline: u32| {
        format!(
            "(RemoteStandIn for: RemoteAgreeingFixture \
             oid: #[0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15] timeline: {timeline})"
        )
    };
    let setup = format!(
        "| r q s same other wrapper target equal differs hash all | \
         r := RemoteAgreeingFixture basicNew. q := IdentityObject new. \
         s := {}. same := {}. other := {}. \
         wrapper := ConformanceTaggedWrapper tag: true answering: true. \
         target := ConformanceTargetWrapper on: s. \
         equal := [ :x :y | x = y ]. differs := [ :x :y | x ~= y ]. hash := [ :x | x hash ]. \
         all := [ :n | | var count | count := 0. 1 to: n do: [ :i | \
           (equal value: r value: q) ifTrue: [ count := count + 1 ]. \
           (equal value: s value: same) ifTrue: [ count := count + 1 ]. \
           (equal value: s value: other) ifTrue: [ count := count + 1000000 ]. \
           (equal value: s value: q) ifTrue: [ count := count + 1000000 ]. \
           (equal value: s value: r) ifTrue: [ count := count + 1000000 ]. \
           (equal value: r value: s) ifTrue: [ count := count + 1000000 ]. \
           (differs value: r value: s) ifTrue: [ count := count + 1 ]. \
           (differs value: r value: q) ifTrue: [ count := count + 1000000 ]. \
           (differs value: s value: same) ifTrue: [ count := count + 1000000 ]. \
           (wrapper superEquals: q) ifTrue: [ count := count + 1 ]. \
           (wrapper superEquals: s) ifTrue: [ count := count + 1000000 ]. \
           (equal value: target value: q) ifTrue: [ count := count + 1000000 ]. \
           (hash value: r) = 0 ifTrue: [ count := count + 1 ]. \
           (hash value: s) = 202182159 ifTrue: [ count := count + 1 ]. \
           (differs value: s value: q) ifTrue: [ count := count + 1 ] ]. count ]. ",
        stand_in(7),
        stand_in(7),
        stand_in(8)
    );
    let doits = [
        format!("{setup}all value: 500"),
        format!("{setup}Transaction atomic: [ all value: 500 ]"),
        // The resident fills whatever a cache holds before the stand-in comes, and the reverse.
        format!(
            "{setup}1 to: 500 do: [ :i | equal value: r value: q ]. \
             {{ equal value: s value: q. equal value: s value: same. equal value: r value: s. \
             equal value: r value: q }}"
        ),
        format!(
            "{setup}1 to: 500 do: [ :i | equal value: s value: q ]. \
             {{ equal value: r value: q. equal value: s value: q }}"
        ),
    ];
    let wanted = ["3500", "3500", "#(false true false true)", "#(true false)"];
    mt_interp::jit::collect_stats(true);
    for setting in [JIT_OFF, JIT_ON, JIT_STRESS] {
        let _ = mt_interp::jit::take_totals();
        let mut session = open(Mode::Parallel { workers: 1 }, setting);
        for (doit, want) in doits.iter().zip(wanted) {
            assert_eq!(session.eval(doit), want, "setting {setting}: {doit}");
        }
        let t = mt_interp::jit::take_totals();
        assert!(
            setting == JIT_OFF || t.entries > 0 && t.attempt_entries > 0,
            "setting {setting}: compiled code ran, an attempt's too: {t:?}"
        );
    }
    mt_interp::jit::collect_stats(false);
}

/// ADR-T01 H3 (`Transaction stepLimit:during:`, ADR-019 B.12 as amended) beside slice WS-J3b1:
/// `run_metered` gives `run_in_attempt` the steps left under the limit, so an attempt's compiled
/// `InAttempt` code is metered as the interpreter is. Compiled code may pass those steps by one
/// straight-line run, to its first poll (ADR-036 B.3); the attempt then ends at the next dispatch
/// with `#stepLimit`, rolled back. The answers are the interpreter's, with the JIT on and under
/// its exit stress, for a limit reached in a hot loop and for one not reached.
#[test]
fn a_step_limit_ends_an_attempt_that_runs_compiled_code() {
    let _serial = SERIAL.lock().unwrap_or_else(PoisonError::into_inner);
    if !region_available() {
        return;
    }
    let doits = [
        "| owned var n result | owned := Array with: #entry. n := 0. \
         result := [ Transaction atomic: [ owned at: 1 put: #tentative. \
             Transaction stepLimit: 200000 during: [ \
               [ true ] whileTrue: [ n := n + 1. owned at: 1 put: n ] ] ] ] \
           on: TransactionFailure do: [ :e | e return: e reason ]. \
         { result. owned at: 1. n }",
        "Transaction atomic: [ Transaction stepLimit: 1000000 during: [ | var x | x := 0. \
         1 to: 3000 do: [ :i | x := x + i ]. x ] ]",
    ];
    let mut session = open(Mode::Parallel { workers: 1 }, JIT_OFF);
    let off: Vec<String> = doits.iter().map(|d| session.eval(d)).collect();
    assert_eq!(
        off[0], "#(#stepLimit #entry 0)",
        "the limit ended the attempt, rolled back"
    );
    assert_eq!(off[1], "4501500", "a limit not reached changes nothing");
    mt_interp::jit::collect_stats(true);
    let _ = mt_interp::jit::take_totals();
    for setting in [JIT_ON, JIT_STRESS] {
        let mut session = open(Mode::Parallel { workers: 1 }, setting);
        for (doit, want) in doits.iter().zip(&off) {
            assert_eq!(&session.eval(doit), want, "setting {setting}: {doit}");
        }
        assert_eq!(session.heap.open_attempt(), None, "setting {setting}");
        let t = mt_interp::jit::take_totals();
        assert!(t.entries > 0, "setting {setting}: compiled code ran: {t:?}");
    }
    mt_interp::jit::collect_stats(false);
}

/// `Transaction allocationLimit:during:` (ADR-019 B.12's amendment "a limit on what a run allocates") beside compiled
/// code, which allocates through the runtime: a request that the heap refuses there ends the attempt as one
/// from the interpreter does.
#[test]
fn an_allocation_limit_ends_an_attempt_that_runs_compiled_code() {
    let _serial = SERIAL.lock().unwrap_or_else(PoisonError::into_inner);
    if !region_available() {
        return;
    }
    let run = |body: &str| {
        format!(
            "| owned var n result | owned := Array with: #entry. n := 0. \
             result := [ Transaction atomic: [ owned at: 1 put: #tentative. \
                 Transaction allocationLimit: 9000000 during: [ {body} ] ] ] \
               on: TransactionFailure do: [ :e | e return: e reason ]. \
             {{ result. owned at: 1. n }}"
        )
    };
    let doits = [
        run("[ true ] whileTrue: [ n := n + 1. owned at: 1 put: [ :x | x + n ] ]"),
        // A Float that no reference holds itself.
        run("| var sum | sum := 1.0e300. [ true ] whileTrue: [ sum := sum + 1.0e290 ]"),
        run("1 to: 3000 do: [ :i | n := n + (Array new: 4) size ]. Array new: 2000000"),
        run("1 to: 3000 do: [ :i | n := n + (Array new: 4) size ]. 5"),
        // The stacks grow under compiled frames too, and may move meanwhile.
        run("| var deep | deep := nil. deep := [ :a | 1 + (deep value: a) ]. deep value: 2"),
        run("| var deep | deep := nil. \
             deep := [ :a | a = 0 ifTrue: [ 0 ] ifFalse: [ 1 + (deep value: a - 1) ] ]. \
             (deep value: 30000) + (deep value: 30000)"),
    ];
    let mut session = open(Mode::Parallel { workers: 1 }, JIT_OFF);
    let off: Vec<String> = doits.iter().map(|d| session.eval(d)).collect();
    for ended in &off[..3] {
        assert_eq!(ended, "#(#allocationLimit #entry 0)");
    }
    assert_eq!(off[3], "#(5 #tentative 12000)");
    assert_eq!(off[4], "#(#allocationLimit #entry 0)");
    assert_eq!(off[5], "#(60000 #tentative 0)");
    mt_interp::jit::collect_stats(true);
    let _ = mt_interp::jit::take_totals();
    for setting in [JIT_ON, JIT_STRESS] {
        let mut session = open(Mode::Parallel { workers: 1 }, setting);
        for (doit, want) in doits.iter().zip(&off) {
            assert_eq!(&session.eval(doit), want, "setting {setting}: {doit}");
        }
        assert_eq!(session.heap.open_attempt(), None, "setting {setting}");
        let t = mt_interp::jit::take_totals();
        assert!(t.attempt_entries > 0, "setting {setting}: {t:?}");
    }
    mt_interp::jit::collect_stats(false);
}

/// ADR-T01 F row H14 (ADR-019 C.12 as amended; TESSERA's slice tessera-hood-readset): compiled
/// `InAttempt` code loads an owned slot inline, past the mode's `read_owned` hook, so an attempt
/// that records its owned reads runs interpreted from `Transaction recordReads` on — the row
/// answers `Step::ModeSwitch`, which ends the compiled run that sent it, and
/// `Interpreter::run_in_attempt` enters no compiled code while the record is on. Attempts read
/// forty objects' instance variables through an accessor: one that never records (the control: its
/// loop runs compiled, on both backends since WS-J3b2); two that ask first and then
/// loop 300 and 3 000 times, whose `InAttempt` entries are the same few — those before the send (2,
/// and 4 under the exit stress), whatever the loop's length —; and one that runs the loop compiled,
/// then asks and runs it twice more. Every recording answer is complete, in order, as with the JIT
/// off: compiled code's inline loads would have left the forty out. Main's review of the slice
/// asked for the entry count, so that a later change that lets compiled code in cannot silently
/// drop reads.
#[test]
fn a_recording_attempt_runs_interpreted_and_records_every_owned_read() {
    let _serial = SERIAL.lock().unwrap_or_else(PoisonError::into_inner);
    if !region_available() {
        return;
    }
    let attempt = |before: &str, rounds: u32| {
        format!(
            "| holders var sum read | holders := Array new: 40. \
             1 to: 40 do: [ :i | \
               holders at: i put: (TransactionReadObjectsFixture new state: i; yourself) ]. \
             sum := 0. \
             read := Transaction atomic: [ \
                {before} \
                1 to: {rounds} do: [ :k | holders do: [ :h | sum := sum + h state ] ]. \
                Transaction readObjects ]. \
             {{ sum. read size. read isEmpty or: [ (read at: 1) == holders ]. \
               (1 to: read size - 1) inject: true into: [ :ok :i | \
                 ok and: [ (read at: i + 1) == (holders at: i) ] ] }}"
        )
    };
    let loop_first = "1 to: 300 do: [ :k | holders do: [ :h | sum := sum + h state ] ]. \
                      Transaction recordReads. \
                      1 to: 300 do: [ :k | holders do: [ :h | sum := sum + h state ] ].";
    let cases = [
        (attempt("", 300), "#(246000 0 true true)"),
        (
            attempt("Transaction recordReads.", 300),
            "#(246000 41 true true)",
        ),
        (
            attempt("Transaction recordReads.", 3000),
            "#(2460000 41 true true)",
        ),
        (attempt(loop_first, 300), "#(738000 41 true true)"),
    ];
    let mut session = open(Mode::Parallel { workers: 1 }, JIT_OFF);
    for (doit, want) in &cases {
        assert_eq!(
            &session.eval(doit),
            want,
            "the interpreter's answer: {doit}"
        );
    }
    mt_interp::jit::collect_stats(true);
    for setting in [JIT_ON, JIT_STRESS] {
        let mut session = open(Mode::Parallel { workers: 1 }, setting);
        let mut entries = Vec::new();
        for (doit, want) in &cases {
            let _ = mt_interp::jit::take_totals();
            assert_eq!(&session.eval(doit), want, "setting {setting}: {doit}");
            assert_eq!(session.heap.open_attempt(), None, "setting {setting}");
            entries.push(mt_interp::jit::take_totals().attempt_entries);
        }
        assert!(
            entries[0] > 100 && entries[3] > 100,
            "setting {setting}: the loops before recordReads ran compiled: {entries:?}"
        );
        assert!(
            entries[1] == entries[2] && entries[1] < 8,
            "setting {setting}: no InAttempt entry after recordReads, whatever the loop's length: \
             {entries:?}"
        );
    }
    mt_interp::jit::collect_stats(false);
}

/// The review's finding 1 of slice WS-J3b1: a worker that runs without its JIT although the
/// session's is on — here withheld, as while a run is nested in a helper call — runs a quantum of
/// `run_jit::<M>` with `M`'s own interpreter, so an attempt is never stepped as `Plain` (whose
/// stores no rollback would undo). Stepped by `run_for` on the session's interpreter, the attempts
/// answer and count as with the JIT off, and no code is entered.
#[test]
fn a_worker_without_its_jit_runs_an_attempt_in_its_own_mode() {
    let _serial = SERIAL.lock().unwrap_or_else(PoisonError::into_inner);
    if !region_available() {
        return;
    }
    let mut session = open(Mode::Parallel { workers: 1 }, JIT_OFF);
    let want: Vec<(String, u64)> = ATTEMPTS
        .iter()
        .map(|(d, _)| session.steps(d, 997))
        .collect();
    mt_interp::jit::collect_stats(true);
    let _ = mt_interp::jit::take_totals();
    let mut session = open(Mode::Parallel { workers: 1 }, JIT_ON);
    session.interp.jit_withhold();
    for ((doit, answer), want) in ATTEMPTS.iter().zip(&want) {
        let got = session.steps(doit, 997);
        assert_eq!(&got, want, "{doit}");
        assert_eq!(&got.0, answer, "{doit}");
    }
    let t = mt_interp::jit::take_totals();
    assert_eq!((t.compiled, t.entries), (0, 0), "{t:?}");
    mt_interp::jit::collect_stats(false);
}

/// A primitive that answers `Step::ModeSwitch` from compiled code (the integrator's Q5/Q6 of
/// slice WS-J3b1): `atomic:` sent from compiled `Plain` code begins the attempt and answers
/// `ModeSwitch`, which the send helper hands back to `run_jit` (`EXIT_RESULT`) and `run_jit` to
/// `run_for`, which dispatches the quantum again — to `InAttempt` code —, never continuing in the
/// `Plain` code that sent it. Fifty attempts in one quantum: the answer and the steps are the
/// interpreter's, every `atomic:` ended a run, and `InAttempt` code ran in the same quantum.
#[test]
fn a_mode_switch_from_compiled_code_goes_back_to_run_for() {
    let _serial = SERIAL.lock().unwrap_or_else(PoisonError::into_inner);
    if !region_available() {
        return;
    }
    let doit = ATTEMPTS[1].0;
    let mut session = open(Mode::Parallel { workers: 1 }, JIT_OFF);
    let want = session.steps(doit, u32::MAX);
    assert_eq!(want.0, ATTEMPTS[1].1);
    mt_interp::jit::collect_stats(true);
    let _ = mt_interp::jit::take_totals();
    let mut session = open(Mode::Parallel { workers: 1 }, JIT_ON);
    let mut process = session.process(doit);
    let step = session
        .interp
        .run_for(&mut session.heap, &mut process, u32::MAX);
    assert_eq!(
        (session.outcome(step), process.steps),
        want,
        "one quantum: {doit}"
    );
    let t = mt_interp::jit::take_totals();
    assert!(
        t.exits[mt_jit::EXIT_RESULT as usize] >= 50,
        "every atomic: ended its run: {t:?}"
    );
    assert!(t.attempt_entries >= 50, "InAttempt code ran: {t:?}");
    mt_interp::jit::collect_stats(false);
}

/// ADR-019 B.10 in compiled code (slice WS-J3b1): a code change while an attempt runs — the
/// session's code epoch bumped between quanta, as a world stop's code installation does — retries
/// the attempt at its next send or backward jump, whether `InAttempt` code or the interpreter runs
/// it. The loop has no send, so only the backward jump's comparison finds the change before the
/// commit: an attempt that ran on to its commit would count about twice the steps. The answers
/// equal; the steps, whose quanta end at different polls with the JIT on (B.3), stay within 5 %.
#[test]
fn a_code_change_retries_an_attempt_running_compiled_code() {
    let _serial = SERIAL.lock().unwrap_or_else(PoisonError::into_inner);
    if !region_available() {
        return;
    }
    let doit = "Transaction atomic: [ | var x | x := 0. 1 to: 40000 do: [ :i | x := x + i ]. x ]";
    let run = |setting: u8, bumps: u32| -> (String, u64) {
        let mut session = open(Mode::Parallel { workers: 1 }, setting);
        let mut process = session.process(doit);
        let mut quanta = 0;
        loop {
            match session.interp.run_for(&mut session.heap, &mut process, 997) {
                Step::Continue | Step::Yield => {}
                other => return (session.outcome(other), process.steps),
            }
            quanta += 1;
            if quanta % 20 == 0 && quanta / 20 <= bumps {
                session.interp.bump_code_epoch();
            }
        }
    };
    let (answer, plain) = run(JIT_OFF, 0);
    assert_eq!(answer, "800020000");
    let (off_answer, off) = run(JIT_OFF, 3);
    assert_eq!(off_answer, answer);
    assert!(
        off > plain + 3 * 15_000,
        "the interpreter retried: {off} after {plain}"
    );
    for setting in [JIT_ON, JIT_STRESS] {
        let (on_answer, on) = run(setting, 3);
        assert_eq!(on_answer, answer, "setting {setting}");
        assert!(
            on.abs_diff(off) * 20 < off,
            "setting {setting}: {on} steps against the interpreter's {off}"
        );
    }
}

/// `InAttempt` code's stores (slice WS-J3b1; ADR-019 C.2, C.3; ADR-036 D.3): into an object
/// the attempt allocated — an `OrderedCollection` made inside it, the attempt block's own context
/// — inline, the window's hit, almost never through the store helper; into one older than the
/// attempt — the same made before it, the doit's context — through the helper, once per store,
/// each undo-logged by the runtime. The answers are the interpreter's.
#[test]
fn an_attempts_stores_into_its_own_objects_go_inline_and_into_older_ones_through_the_helper() {
    let _serial = SERIAL.lock().unwrap_or_else(PoisonError::into_inner);
    if !region_available() {
        return;
    }
    // (own, older, the stores each makes into its object)
    let pairs = [
        (
            "Transaction atomic: [ | oc | oc := OrderedCollection new. 1 to: 3000 do: [ :i | oc \
             addLast: i ]. oc size ]",
            "| oc | oc := OrderedCollection new. Transaction atomic: [ 1 to: 3000 do: [ :i | oc \
             addLast: i ] ]. oc size",
            3000,
        ),
        (
            "Transaction atomic: [ | var x | x := 0. (1 to: 3000) do: [ :i | x := x + i ]. x ]",
            "| var x | x := 0. Transaction atomic: [ (1 to: 3000) do: [ :i | x := x + i ] ]. x",
            3000,
        ),
    ];
    mt_interp::jit::collect_stats(true);
    for (own, older, stores) in pairs {
        let mut off = open(Mode::Parallel { workers: 1 }, JIT_OFF);
        let mut on = open(Mode::Parallel { workers: 1 }, JIT_ON);
        let _ = mt_interp::jit::take_totals();
        let own_answer = on.eval(own);
        let own_stats = mt_interp::jit::take_totals();
        let older_answer = on.eval(older);
        let older_stats = mt_interp::jit::take_totals();
        assert_eq!(own_answer, off.eval(own), "{own}");
        assert_eq!(older_answer, off.eval(older), "{older}");
        assert!(
            own_stats.attempt_entries > 0 && older_stats.attempt_entries > 0,
            "InAttempt code ran: {own_stats:?} {older_stats:?}"
        );
        assert!(
            own_stats.helper_stores * 20 < stores,
            "{own}: {} stores through the helper",
            own_stats.helper_stores
        );
        assert!(
            older_stats.helper_stores >= stores,
            "{older}: {} stores through the helper",
            older_stats.helper_stores
        );
    }
    mt_interp::jit::collect_stats(false);
}

/// The seeded failure (c2) of slice WS-J3b1 (debug builds): with the look of
/// `run_jit::<InAttempt>` made in `Plain`'s table, `Plain` code would run inside an attempt —
/// the entry's assertion of the code's mode (`Jit::run`) stops it.
#[cfg(debug_assertions)]
#[test]
fn plain_code_entered_inside_an_attempt_is_caught() {
    let _serial = SERIAL.lock().unwrap_or_else(PoisonError::into_inner);
    if !region_available() {
        return;
    }
    let mut session = open(Mode::Parallel { workers: 1 }, JIT_ON);
    session.interp.jit_seed_plain_in_attempt();
    let mut process = session.process(ATTEMPTS[0].0);
    let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        session
            .interp
            .run_for(&mut session.heap, &mut process, u32::MAX)
    }));
    let message = caught
        .err()
        .and_then(|e| e.downcast::<String>().ok())
        .expect("the entry's assertion fired");
    assert!(
        message.contains("compiled code of the Plain mode entered for a process inside an attempt"),
        "{message}"
    );
}

/// `source` through the parallel executor on one worker with the JIT `setting`: its answer, the
/// scheduler's picks the run took and the JIT's counts (slice WS-J6's tests; the caller holds
/// `SERIAL` and turns `collect_stats` on).
fn counted(setting: u8, source: &str) -> (String, u64, mt_jit::Stats) {
    let mut session = open(Mode::Parallel { workers: 1 }, setting);
    let _ = mt_interp::jit::take_totals();
    let before = session.sched.picks();
    let answer = session.eval(source);
    let picks = session.sched.picks() - before;
    (answer, picks, mt_interp::jit::take_totals())
}

/// The quantum ends compiled code took (B.3's budget exits).
fn budget_exits(t: &mt_jit::Stats) -> u64 {
    t.exits[mt_jit::EXIT_BUDGET as usize]
}

/// ADR-036 B.3 as amended by slices WS-J6 and WS-J6b (ADR-018 G.4; ADR-011 A.2): under the
/// parallel executor with the session's JIT on — and under its exit stress — a quantum is
/// `JIT_QUANTUM_SCALE`, 8, times the scheduler's steps; the reference executor (with a region made
/// too: it never compiles, B.8), the JIT off and either Level 0 form (D.4 (b)) keep the
/// scheduler's. Through `run_quanta`: a compiled loop's `run_for` ends every 8 192 steps outside an
/// attempt, and every 1 024 inside one, where the scaled quantum runs as sub-quanta whose entries
/// poll a family member's doom and turn (ADR-020 E.3's note).
#[test]
fn the_quantum_is_scaled_under_the_jit_in_sub_quanta_inside_an_attempt() {
    let _serial = SERIAL.lock().unwrap_or_else(PoisonError::into_inner);
    if !region_available() {
        return;
    }
    assert_eq!(mt_interp::jit::JIT_QUANTUM_SCALE, 8);
    // The scheduler's quantum (no process runnable: no draw) and the executor's factor.
    let quantum = |mode: Mode, setting: u8, form: Level0Form| {
        let mut session = open(mode, setting);
        session.interp.world.set_level0_form(form);
        let base = session.sched.next_quantum();
        let executor = Executor::new(&mut session.interp, &mut session.heap);
        base * executor.quantum_scale()
    };
    let parallel = Mode::Parallel { workers: 1 };
    let reference = Mode::Reference { seed: 1 };
    let base = mt_sched::DEFAULT_QUANTUM;
    assert_eq!(quantum(parallel, JIT_ON, Level0Form::Off), base * 8);
    assert_eq!(quantum(parallel, JIT_STRESS, Level0Form::Off), base * 8);
    assert_eq!(quantum(parallel, JIT_OFF, Level0Form::Off), base);
    assert_eq!(quantum(reference, JIT_ON, Level0Form::Off), base);
    assert_eq!(quantum(reference, JIT_OFF, Level0Form::Off), base);
    for form in [Level0Form::Restricted, Level0Form::Broad] {
        assert_eq!(quantum(parallel, JIT_ON, form), base, "{form:?}");
    }
    // The executor's quanta: the budget exits of a compiled loop of `steps` steps.
    mt_interp::jit::collect_stats(true);
    let looped = "| var x | x := 0. 1 to: 100000 do: [ :i | x := x + i ]. x";
    for (doit, quantum) in [
        (looped.to_string(), u64::from(base) * 8),
        (format!("Transaction atomic: [ {looped} ]"), u64::from(base)),
    ] {
        let (want, steps) = open(parallel, JIT_OFF).steps(&doit, base);
        let (answer, _, t) = counted(JIT_ON, &doit);
        assert_eq!(answer, want, "{doit}");
        let exits = budget_exits(&t);
        let quanta = steps / quantum;
        assert!(
            quanta >= 40 && (quanta * 3 / 4..=quanta * 5 / 4 + 2).contains(&exits),
            "{steps} steps in quanta of {quantum}: {exits} budget exits, {t:?}: {doit}"
        );
    }
    mt_interp::jit::collect_stats(false);
}

/// Slice WS-J6b (ADR-020 E.3's note; ADR-018 G.4): a family member polls its doom and turn every
/// 1 024 steps and passes the scheduler every 8 192 under the JIT — a member begins in its
/// attempt, and its scaled quantum, the family driver's inline one (`Executor::run_family_driver`)
/// as every later one, runs as sub-quanta of 1 024 steps, each a `run_for` whose entry polls,
/// only the scaled quantum's end requeueing it. G.5's operation inside a transaction on one
/// worker (L 800, about 11 700 compiled steps a body): the budget exits, one a sub-quantum, at
/// least twice the picks (442 for 123 picks), and the picks at most one an eighth of the exits —
/// a scaled quantum — and 2.5 a member besides (its start, hand-in and settling, the driver's):
/// 123 against 155 — bounds in the bodies' sub-quanta, whatever their steps. With the scheduler
/// asked at every sub-quantum's end, as before slice WS-J6b, 522 picks; with one `run_for` of
/// 8 192 steps inside the attempt, as WS-J6's first form had it, 40 budget exits.
#[test]
fn a_family_member_polls_every_1024_steps_and_meets_the_scheduler_every_8192() {
    let _serial = SERIAL.lock().unwrap_or_else(PoisonError::into_inner);
    if !region_available() {
        return;
    }
    const K: u64 = 40;
    let doit = |l: u64| {
        format!(
            "Transaction atomic: [ ((1 to: {K}) asArray parallelCollect: [ :j | | var acc | acc := \
             0. 1 to: {l} do: [ :i | acc := acc + (i * 2) ]. acc ]) inject: 0 into: [ :a :b | a + \
             b ] ]"
        )
    };
    mt_interp::jit::collect_stats(true);
    let (answer, on, t) = counted(JIT_ON, &doit(800));
    mt_interp::jit::collect_stats(false);
    assert_eq!(answer, (K * 800 * 801).to_string());
    assert!(
        t.attempt_entries > K,
        "the members ran compiled InAttempt code: {t:?}"
    );
    let exits = budget_exits(&t);
    assert!(
        exits >= 2 * on && on <= exits / 8 + 5 * K / 2,
        "a member's run_for every 1 024 steps, the scheduler every 8 192: {exits} budget exits and \
         {on} picks for {K} members, {t:?}"
    );
}

/// Slice WS-J6b (ADR-011 A.2; ADR-030A D.3): inside an attempt too the run-on bound counts the
/// scheduler's quanta, each sub-quantum as 1, so a transaction alone on its worker returns to the
/// executor's loop every 64 × 1 024 steps with the JIT as without it: as many picks in both arms
/// (60; 8 with the JIT when a scaled quantum counts as 1).
#[test]
fn the_run_on_bound_inside_an_attempt_is_the_same_in_steps_under_the_jit() {
    let _serial = SERIAL.lock().unwrap_or_else(PoisonError::into_inner);
    if !region_available() {
        return;
    }
    let doit = "Transaction atomic: [ | var x | x := 0. 1 to: 300000 do: [ :i | x := x + 1 ]. x ]";
    mt_interp::jit::collect_stats(true);
    let (off_answer, off, _) = counted(JIT_OFF, doit);
    let (on_answer, on, t) = counted(JIT_ON, doit);
    mt_interp::jit::collect_stats(false);
    assert_eq!(on_answer, off_answer);
    assert!(
        t.attempt_entries > 10,
        "compiled InAttempt code ran the loop: {t:?}"
    );
    assert!(
        off >= 16 && on.abs_diff(off) <= 2,
        "picks with the JIT {on} against {off} without: the bound in steps is the same"
    );
}

/// Slice WS-J6b: an explicit `Processor yield` inside an attempt spends fewer steps than its
/// sub-quantum's budget, so it ends the scaled quantum and goes to the scheduler as without the
/// JIT — a sub-quantum goes on without it only where it spent its budget. A transaction yields 200
/// times beside a future whose loop keeps it runnable (`Scheduler::may_run_on` false): each yield
/// is a pick of the other process, 451 picks in all (123 when a sub-quantum goes on after a yield
/// too).
#[test]
fn an_explicit_yield_inside_an_attempt_goes_to_the_scheduler() {
    let _serial = SERIAL.lock().unwrap_or_else(PoisonError::into_inner);
    if !region_available() {
        return;
    }
    let doit = "| b var n | n := 0. b := [ | var x | x := 0. 1 to: 400000 do: [ :i | x := x + 1 ]. \
                x ] future. Transaction atomic: [ 1 to: 200 do: [ :i | n := n + 1. Processor \
                yield ] ]. n + b value";
    mt_interp::jit::collect_stats(true);
    let (answer, picks, t) = counted(JIT_ON, doit);
    mt_interp::jit::collect_stats(false);
    assert_eq!(answer, "400200");
    assert!(t.attempt_entries > 0, "compiled InAttempt code ran: {t:?}");
    assert!(
        picks >= 300,
        "{picks} picks: each of the attempt's 200 yields goes to the scheduler"
    );
}

/// The doom probe's record (slice WS-J6b's tests): when it dooms ([`DoomAt`]), the steps of the
/// member whose probe doomed its transaction, at the doom and at its last probe since, and its
/// attempt's epoch; before the doom, each position's first attempt seen, its epoch and steps.
static DOOMED_AT: AtomicU64 = AtomicU64::new(u64::MAX);
static DOOMED_EPOCH: AtomicU64 = AtomicU64::new(u64::MAX);
static LAST_PROBE: AtomicU64 = AtomicU64::new(0);
static DOOM_AT: Mutex<DoomAt> = Mutex::new(DoomAt::First);
static SEEN: Mutex<Vec<(u32, u64, u64)>> = Mutex::new(Vec::new());

/// Where [`doom_probe`] dooms the transaction of the member that sends it.
#[derive(Clone, Copy, Debug, PartialEq)]
enum DoomAt {
    /// At the first send of any member.
    First,
    /// At the first send `n` or more steps after its attempt's first: in a later run.
    After(u64),
    /// At the first send of a position's second attempt: a re-execution or a restart.
    NewAttempt,
}

/// `Transaction class >> isActive` with a probe: a family member's send dooms its transaction
/// where [`DOOM_AT`] says, as a conflict on another worker would (ADR-020 E.3), without noticing —
/// its steps recorded —, and every later send of that member's attempt records its steps.
fn doom_probe(
    interp: &mut Interpreter,
    _: &mut Heap,
    process: &mut Process,
    _: &PrimCall,
) -> Result<PrimResult, VmError> {
    if let Some(link) = process.attempt.as_deref().and_then(|a| a.member.as_ref()) {
        // Under the lock, so that on several workers one member dooms.
        let mut seen = SEEN.lock().unwrap_or_else(PoisonError::into_inner);
        if DOOMED_AT.load(Ordering::Relaxed) == u64::MAX {
            let first = seen.iter().find(|(p, _, _)| *p == link.position).copied();
            let doom = match (
                *DOOM_AT.lock().unwrap_or_else(PoisonError::into_inner),
                first,
            ) {
                (DoomAt::First, _) => true,
                (DoomAt::After(n), Some((_, epoch, at))) => {
                    epoch == process.epoch && process.steps - at >= n
                }
                (DoomAt::NewAttempt, Some((_, epoch, _))) => epoch != process.epoch,
                _ => false,
            };
            if first.is_none() {
                seen.push((link.position, process.epoch, process.steps));
            }
            if doom && link.family.root.doom(None) {
                DOOMED_AT.store(process.steps, Ordering::Relaxed);
                DOOMED_EPOCH.store(process.epoch, Ordering::Relaxed);
                LAST_PROBE.store(process.steps, Ordering::Relaxed);
            }
        } else if process.epoch == DOOMED_EPOCH.load(Ordering::Relaxed) {
            LAST_PROBE.store(process.steps, Ordering::Relaxed);
        }
    }
    Ok(PrimResult::Return(interp.boolean(process.txn.is_some())))
}

/// `doit` under the probe dooming at `at` ([`doom_probe`]), on `workers` workers with the JIT on
/// ([`open_pool`]: the others pool threads): its answer, the doom's step and the steps the doomed
/// member ran after it (`None` when no member was doomed). The members ran compiled `InAttempt`
/// code.
fn doomed_run(doit: &str, at: DoomAt, workers: u32) -> (String, Option<(u64, u64)>) {
    DOOMED_AT.store(u64::MAX, Ordering::Relaxed);
    DOOMED_EPOCH.store(u64::MAX, Ordering::Relaxed);
    LAST_PROBE.store(0, Ordering::Relaxed);
    *DOOM_AT.lock().unwrap_or_else(PoisonError::into_inner) = at;
    SEEN.lock().unwrap_or_else(PoisonError::into_inner).clear();
    let (mut session, pool) = open_pool(workers, JIT_ON, probed_registry(doom_probe));
    mt_interp::jit::collect_stats(true);
    let _ = mt_interp::jit::take_totals();
    let answer = session.eval(doit);
    drop(pool);
    let t = mt_interp::jit::take_totals();
    mt_interp::jit::collect_stats(false);
    assert!(
        t.attempt_entries > 0,
        "the members ran compiled InAttempt code: {t:?}"
    );
    let doomed = DOOMED_AT.load(Ordering::Relaxed);
    let after = LAST_PROBE.load(Ordering::Relaxed).saturating_sub(doomed);
    (answer, (doomed != u64::MAX).then_some((doomed, after)))
}

/// The stop probe's record (slice WS-J6b's test): the pool worker it stopped (`u64::MAX`: none
/// yet), and the steps of the process that stopped it, at the stop and at its last probe on that
/// worker since.
static STOPPED: AtomicU64 = AtomicU64::new(u64::MAX);
static STOP_AT: AtomicU64 = AtomicU64::new(0);
static STOP_LAST: AtomicU64 = AtomicU64::new(0);

/// `Transaction class >> isActive` with a stop: the first send inside an attempt on a pool worker
/// (not the test thread's worker 0) sets that worker's stop bit (`ATTN_STOP`, the executor's
/// shutdown, ADR-011 A.2) — the process's steps recorded —, and every later send on that worker
/// records its steps.
fn stop_probe(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    _: &PrimCall,
) -> Result<PrimResult, VmError> {
    let worker = u64::from(heap.worker().0);
    if process.txn.is_some() && worker != 0 {
        if STOPPED.load(Ordering::Relaxed) == u64::MAX {
            STOPPED.store(worker, Ordering::Relaxed);
            STOP_AT.store(process.steps, Ordering::Relaxed);
            STOP_LAST.store(process.steps, Ordering::Relaxed);
            heap.worker_slot().request_stop();
        } else if STOPPED.load(Ordering::Relaxed) == worker {
            STOP_LAST.store(process.steps, Ordering::Relaxed);
        }
    }
    Ok(PrimResult::Return(interp.boolean(process.txn.is_some())))
}

/// [`registry`] with `transactionIsActive` probed ([`doom_probe`], [`stop_probe`]), its rows in the
/// same order.
fn probed_registry(probe: PrimFn) -> PrimitiveRegistry {
    let tx: Vec<PrimitiveEntry> = mt_tx::PRIMITIVES
        .iter()
        .map(|e| PrimitiveEntry {
            name: e.name,
            effect: e.effect,
            tx: e.tx,
            fun: if e.name == "transactionIsActive" {
                probe
            } else {
                e.fun
            },
            fun_in_attempt: e.fun_in_attempt,
            fun_speculative: e.fun_speculative,
            implemented: e.implemented,
            escape: e.escape,
        })
        .collect();
    let tx: &'static [PrimitiveEntry] = Box::leak(tx.into_boxed_slice());
    PrimitiveRegistry::with(&[
        mt_interp::primitives::PRIMITIVES,
        mt_facilities::PRIMITIVES,
        tx,
    ])
}

/// The sets of each worker's method cache at the size probe's first and last call there.
static CACHE_SETS_SEEN: Mutex<[Option<(usize, usize)>; 4]> = Mutex::new([None; 4]);

/// `Transaction class >> isActive` that notes its worker's sets ([`CACHE_SETS_SEEN`]), which never
/// go back.
fn sets_probe(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    _: &PrimCall,
) -> Result<PrimResult, VmError> {
    let sets = interp.method_cache().sets();
    let mut seen = CACHE_SETS_SEEN
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    let of_worker = &mut seen[heap.worker().0 as usize];
    let (first, last) = of_worker.unwrap_or((sets, sets));
    assert!(sets >= last, "{last} sets, then {sets}");
    *of_worker = Some((first, sets));
    Ok(PrimResult::Return(interp.boolean(process.txn.is_some())))
}

/// ADR-039 C.2, F's resize and stamp rows under the executors: every worker's cache sized as for
/// an image of 1 000 methods, its count of clears two before the full one, so that the first
/// collections, one every 97 allocations, empty the arrays and resize them, each worker its own,
/// while four workers' futures send, allocate and run compiled code. The answers are those of a
/// cache of 64 sets and of one of the image's size, under the reference executor, one worker and
/// four, the JIT off and on; a pool worker's cache took the image's size too.
#[test]
fn a_cache_resized_by_a_collection_answers_under_every_executor() {
    let _serial = SERIAL.lock().unwrap_or_else(PoisonError::into_inner);
    let doit = "| fs | fs := (1 to: 8) collect: [ :j | [ | var acc | acc := 0. 1 to: 100 do: [ :i | \
                Transaction isActive ifFalse: [ acc := acc + i printString size + (i * j \\\\ 7) ]. \
                acc := acc + (OrderedCollection new addLast: i; yourself) size ]. acc ] future ]. \
                fs inject: 0 into: [ :a :f | a * 3 + f value ]";
    let mut answers = Vec::new();
    for (mode, setting) in [
        (Mode::Reference { seed: 7 }, JIT_OFF),
        (Mode::Parallel { workers: 1 }, JIT_OFF),
        (Mode::Parallel { workers: 4 }, JIT_OFF),
        (Mode::Parallel { workers: 1 }, JIT_ON),
        (Mode::Parallel { workers: 4 }, JIT_ON),
    ] {
        if setting != JIT_OFF && !region_available() {
            continue;
        }
        for size in [Some(1000), None, Some(64)] {
            let region = (mt_jit::REGION_BYTES, mt_jit::REGION_BYTES);
            let registry = probed_registry(sets_probe);
            let mut session = open_with_registry(mode, setting, region, registry);
            let own = session.interp.method_cache().sets();
            match size {
                Some(64) => session.interp.set_method_cache_sets(64),
                Some(methods) => session.interp.size_method_cache_for(methods),
                None => {}
            }
            let (first, last) = match size {
                Some(64) => (64, 64),
                Some(_) => (1024, own),
                None => (own, own),
            };
            assert_eq!(session.interp.method_cache().sets(), first);
            session.interp.method_cache_mut().clear_until_full(2);
            *CACHE_SETS_SEEN
                .lock()
                .unwrap_or_else(PoisonError::into_inner) = [None; 4];
            let workers = match mode {
                Mode::Parallel { workers } => workers,
                _ => 1,
            };
            let (mut session, pool) = pool_over(session, workers);
            answers.push(session.eval_stressed(doit, 97));
            drop(pool);
            let what = format!("{mode:?}, JIT {setting}, {size:?}: {first} to {last} sets");
            let seen = *CACHE_SETS_SEEN
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            let sizes: Vec<_> = seen.iter().flatten().collect();
            assert!(!sizes.is_empty(), "{what}");
            for (at_first, at_last) in sizes {
                assert!(
                    [first, last].contains(at_first) && [first, last].contains(at_last),
                    "{what}: {seen:?}"
                );
            }
            if setting == JIT_OFF {
                // An interpreted send fills the cache after every collection.
                let resized = |worker: &Option<(usize, usize)>| worker.is_some_and(|w| w.1 == last);
                assert!(seen.iter().any(resized), "{what}: {seen:?}");
                assert!(
                    workers == 1 || seen[1..].iter().any(resized),
                    "{what}: {seen:?}"
                );
            }
        }
    }
    assert!(
        answers[0].parse::<u64>().is_ok_and(|n| n > 1_000_000),
        "{}",
        answers[0]
    );
    for answer in &answers {
        assert_eq!(answer, &answers[0]);
    }
}

/// Slice WS-J6b (ADR-020 E.3 and its note): a family member whose transaction is doomed while it
/// runs abandons within 1 024 steps of the doom — at the next sub-quantum's entry, its poll —,
/// although the scaled quantum it runs in is 8 192 steps. The doom comes from the member's own
/// send of a probed primitive ([`doom_probe`]), at a step the test knows, near the start of the
/// family driver's inline quantum (step 21); the member runs on, its sends and loops never looking
/// at the doom, until its poll (1 000 steps later; 8 160 with one `run_for` of 8 192 steps inside
/// the attempt, as WS-J6's first form had it). The transaction then retries, undoomed, and
/// answers.
#[test]
fn a_doomed_member_is_abandoned_within_1024_steps() {
    let _serial = SERIAL.lock().unwrap_or_else(PoisonError::into_inner);
    if !region_available() {
        return;
    }
    const K: u64 = 4;
    const L: u64 = 3000;
    let doit = format!(
        "Transaction atomic: [ ((1 to: {K}) asArray parallelCollect: [ :j | | var acc | acc := 0. \
         1 to: {L} do: [ :i | Transaction isActive ifTrue: [ acc := acc + (i * 2) ] ]. acc ]) \
         inject: 0 into: [ :a :b | a + b ] ]"
    );
    let (answer, doomed) = doomed_run(&doit, DoomAt::First, 1);
    assert_eq!(answer, (K * L * (L + 1)).to_string());
    let (doomed, after) = doomed.expect("a member sent the probe");
    assert!(
        (512..=1024 + 64).contains(&after),
        "the doomed member ran {after} steps after its doom (at step {doomed}): its poll comes at \
         most 1 024 steps after it, and nothing before it noticed"
    );
}

/// Slice WS-J6b (ADR-020 E.3 and its note): a member doomed 9 000 steps into its attempt — past
/// its first scaled quantum, in a later `run_for` and, on one worker, a later run (the other
/// members wait in its deque: the scaled quantum's end requeues it) — abandons within 1 024 steps
/// of the doom, on one worker and on four (three pool threads beside the test thread). With one
/// `run_for` of 8 192 steps inside the attempt (WS-J6's first form) it ran 7 360 steps on.
#[test]
fn a_member_doomed_in_a_later_run_is_abandoned_within_1024_steps() {
    let _serial = SERIAL.lock().unwrap_or_else(PoisonError::into_inner);
    if !region_available() {
        return;
    }
    const K: u64 = 4;
    const L: u64 = 3000;
    let doit = format!(
        "Transaction atomic: [ ((1 to: {K}) asArray parallelCollect: [ :j | | var acc | acc := 0. \
         1 to: {L} do: [ :i | Transaction isActive ifTrue: [ acc := acc + (i * 2) ] ]. acc ]) \
         inject: 0 into: [ :a :b | a + b ] ]"
    );
    for workers in [1, 4] {
        let (answer, doomed) = doomed_run(&doit, DoomAt::After(9000), workers);
        assert_eq!(answer, (K * L * (L + 1)).to_string(), "{workers} workers");
        let (doomed, after) = doomed.expect("a member ran 9 000 steps");
        assert!(
            after <= 1024 + 64,
            "{workers} workers: the member doomed in a later run (at step {doomed}) ran {after} \
             steps after its doom"
        );
    }
}

/// The review of slice WS-J6b, finding 1 (ADR-020 E.3's note, E.2): a member re-executes outside
/// its attempt — its hand-in cleared `Process.txn`, and the wake that re-executes it begins the
/// new attempt inside a `run_for`, which absorbs the mode switch —, so `run_quanta` runs a family
/// member outside its attempt in sub-quanta too: doomed early in its new attempt, it abandons
/// within 1 024 steps. Every member reads a shared counter and increments it; the first runs a
/// long loop, the others a short one while the counter reads 0 (window 16, one worker): they hand
/// in and park ahead of the head, whose increment invalidates their read, and the second wakes
/// to re-execute — reading 1, the long loop. The probe dooms at the first send of a position's
/// second attempt: 972 steps on. Without the sub-quanta outside the attempt, 8 136 steps on, the
/// re-execution's first poll at its scaled quantum's end.
#[test]
fn a_re_executed_member_doomed_in_its_new_attempt_is_abandoned_within_1024_steps() {
    let _serial = SERIAL.lock().unwrap_or_else(PoisonError::into_inner);
    if !region_available() {
        return;
    }
    const K: u64 = 4;
    const L: u64 = 3000;
    let doit = format!(
        "| c | c := SharedStorage size: 1 initial: 0. Transaction atomic: [ (1 to: {K}) asArray \
         parallelCollect: [ :j | | var acc n | acc := 0. n := (j = 1 or: [ (c at: 1) > 0 ]) \
         ifTrue: [ {L} ] ifFalse: [ 10 ]. 1 to: n do: [ :i | Transaction isActive ifTrue: [ \
         acc := acc + 1 ] ]. c at: 1 put: (c at: 1) + 1. acc ] ]. c at: 1"
    );
    let (answer, doomed) = doomed_run(&doit, DoomAt::NewAttempt, 1);
    assert_eq!(answer, K.to_string());
    let (doomed, after) = doomed.expect("a member re-executed");
    assert!(
        after <= 1024 + 64,
        "the re-executed member doomed at step {doomed} ran {after} steps after its doom"
    );
}

/// The review of slice WS-J6b, finding 3 (ADR-011 A.2): the attention word ends a run between
/// sub-quanta — the next sub-quantum, and the run-on, only while the word is clear —, as it ends a
/// run between quanta. Two futures, each a transaction's loop of 200 000 iterations (long enough
/// that the pool thread claims one under check.sh's load too), on two workers (a pool thread
/// beside the test thread); the probe sets the stop bit of the pool worker it first runs on (the
/// executor's shutdown; a world stop's bit parks inside the sub-quantum and resumes it, and a
/// cancellation is no attention bit: `run_for` delivers it at a safepoint, §8.2–8.3). The
/// transaction runs no further send on that worker, and compiled code takes one poll exit
/// (`EXIT_STEP_POLL`) there: `run_for` returns at its next poll, and the run ends, its process
/// requeued for worker 0. With the run going on whatever the attention word, the stopped worker,
/// alone with its process, steps it on sub-quantum after sub-quantum to its run-on bound, each
/// `run_for` returning at its first poll: 57 poll exits.
#[test]
fn the_attention_word_ends_a_run_between_sub_quanta() {
    let _serial = SERIAL.lock().unwrap_or_else(PoisonError::into_inner);
    if !region_available() {
        return;
    }
    STOPPED.store(u64::MAX, Ordering::Relaxed);
    STOP_AT.store(0, Ordering::Relaxed);
    STOP_LAST.store(0, Ordering::Relaxed);
    let doit = "| fs | fs := (1 to: 2) collect: [ :j | [ Transaction atomic: [ | var acc | acc := \
                0. 1 to: 200000 do: [ :i | Transaction isActive ifTrue: [ acc := acc + 1 ] ]. \
                acc ] ] future ]. fs inject: 0 into: [ :a :f | a + f value ]";
    let (mut session, pool) = open_pool(2, JIT_ON, probed_registry(stop_probe));
    mt_interp::jit::collect_stats(true);
    let _ = mt_interp::jit::take_totals();
    let answer = session.eval(doit);
    drop(pool);
    let t = mt_interp::jit::take_totals();
    mt_interp::jit::collect_stats(false);
    assert_eq!(answer, "400000");
    assert!(
        STOPPED.load(Ordering::Relaxed) != u64::MAX,
        "a transaction ran on the pool worker"
    );
    let after = STOP_LAST.load(Ordering::Relaxed) - STOP_AT.load(Ordering::Relaxed);
    let polls = t.exits[mt_jit::EXIT_STEP_POLL as usize];
    assert!(
        after == 0 && polls < 16,
        "the stopped worker ran its transaction {after} steps on to a later send, with {polls} \
         poll exits"
    );
}

/// The review of slice WS-J6, finding 2 (ADR-011 A.2; ADR-030A D.3): the run-on bound counts the
/// scheduler's quanta, a scaled quantum as 8, so a process alone on its worker returns to the
/// executor's loop — timers, retirement, a host's deadline — every 64 × 1 024 steps with the JIT
/// as without it: the run of a long loop takes as many picks in both arms (8 times fewer with 64
/// scaled quanta).
#[test]
fn the_run_on_bound_is_the_same_in_steps_under_the_jit() {
    let _serial = SERIAL.lock().unwrap_or_else(PoisonError::into_inner);
    if !region_available() {
        return;
    }
    let doit = "| var x | x := 0. 1 to: 300000 do: [ :i | x := x + i ]. x";
    mt_interp::jit::collect_stats(true);
    let (off_answer, off, _) = counted(JIT_OFF, doit);
    let (on_answer, on, t) = counted(JIT_ON, doit);
    mt_interp::jit::collect_stats(false);
    assert_eq!(on_answer, off_answer);
    assert!(t.entries > 10, "compiled code ran the loop: {t:?}");
    assert!(
        off >= 16 && on.abs_diff(off) <= 2,
        "picks with the JIT {on} against {off} without: the bound in steps is the same"
    );
}

/// The scale's effect (slice WS-J6; ADR-018 G.4): G.5's operation, its bodies of about the same
/// time in both arms — L 800 compiled, L 80 interpreted, the ratio of about 10 at which WS-J5b's
/// calibration sizes them —, passes as many quantum ends per element through the scheduler with
/// the JIT as without it: each body spans two quanta (about 11 700 steps against 8 192, 1 170
/// against 1 024), so after the claim's first invocation yields, each element is picked twice. At
/// the scheduler's 1 024 the compiled body spanned 12 quanta, each end a requeue and a pick (0.8.0:
/// 13 round trips an element of G.5's operation with the JIT, 1 without). The answers are the
/// interpreter's.
#[test]
fn a_compiled_body_passes_as_many_quantum_ends_as_an_interpreted_one_of_its_time() {
    let _serial = SERIAL.lock().unwrap_or_else(PoisonError::into_inner);
    if !region_available() {
        return;
    }
    const K: u64 = 160;
    let op = |l: u64| {
        format!(
            "((1 to: {K}) asArray parallelCollect: [ :j | | var acc | acc := 0. 1 to: {l} do: [ :i \
             | acc := acc + (i * 2) ]. acc ]) inject: 0 into: [ :a :b | a + b ]"
        )
    };
    mt_interp::jit::collect_stats(true);
    let run = |setting: u8, l: u64| {
        let mut session = open(Mode::Parallel { workers: 1 }, setting);
        let _ = mt_interp::jit::take_totals();
        let before = session.sched.picks();
        let answer = session.eval(&op(l));
        let picks = (session.sched.picks() - before) as f64 / K as f64;
        assert_eq!(
            answer,
            (K * l * (l + 1)).to_string(),
            "the JIT setting {setting}, L {l}"
        );
        (picks, mt_interp::jit::take_totals())
    };
    let (off, _) = run(JIT_OFF, 80);
    let (on, t) = run(JIT_ON, 800);
    mt_interp::jit::collect_stats(false);
    assert!(
        off >= 1.5,
        "the interpreted bodies span quanta, so the claims' invocations are picked: {off}"
    );
    assert!(
        on <= off + 0.25,
        "picks an element with the JIT {on:.2} against {off:.2} without (the quantum unscaled: \
         about 12)"
    );
    let budget = t.exits[mt_jit::EXIT_BUDGET as usize];
    assert!(
        (K..=K + K / 4).contains(&budget),
        "one quantum end an element with the JIT: {t:?}"
    );
}

/// Slice WS-J6: the quantum's scale is the executor's `run_quanta` alone — every budget below it
/// counts steps. So a step limit that clamps what it gives `run_for` or `run_in_attempt` (TESSERA's
/// `Transaction stepLimit:during:`, its `run_metered`) is unaffected: under the
/// JIT a quantum of `run_for` that yields has spent its budget in steps, plus at most one
/// straight-line run to the next poll (B.3), outside an attempt and inside one, and the process
/// counts the interpreter's steps in all.
#[test]
fn a_budget_below_the_executor_counts_steps_under_the_jit() {
    let _serial = SERIAL.lock().unwrap_or_else(PoisonError::into_inner);
    if !region_available() {
        return;
    }
    const BUDGET: u32 = 1000;
    let doits = [
        "| var x | x := 0. 1 to: 20000 do: [ :i | x := x + i ]. x",
        "Transaction atomic: [ | var x | x := 0. 1 to: 20000 do: [ :i | x := x + i ]. x ]",
    ];
    mt_interp::jit::collect_stats(true);
    for doit in doits {
        let mut off = open(Mode::Parallel { workers: 1 }, JIT_OFF);
        let want = off.steps(doit, BUDGET);
        let _ = mt_interp::jit::take_totals();
        let mut session = open(Mode::Parallel { workers: 1 }, JIT_ON);
        let mut process = session.process(doit);
        let mut yields = 0u32;
        let outcome = loop {
            let before = process.steps;
            let step = session
                .interp
                .run_for(&mut session.heap, &mut process, BUDGET);
            let used = process.steps - before;
            match step {
                Step::Yield => {
                    assert!(
                        (u64::from(BUDGET)..u64::from(BUDGET) + 64).contains(&used),
                        "a quantum of {BUDGET} spent {used} steps: {doit}"
                    );
                    yields += 1;
                }
                Step::Continue | Step::ModeSwitch => {}
                other => break session.outcome(other),
            }
        };
        let t = mt_interp::jit::take_totals();
        assert!(
            t.entries > 100 && yields > 100,
            "compiled code ran the loop: {yields} yields, {t:?}: {doit}"
        );
        assert_eq!((outcome, process.steps), want, "{doit}");
    }
    mt_interp::jit::collect_stats(false);
}
