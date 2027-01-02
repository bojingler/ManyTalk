//! Transactions over owner-only state under the executors, over the kernel image built from
//! `corpus/` (ADR-019 B, C; slice WS-T1.1): an attempt's chunks attached to the worker only while
//! its process runs, so another process never allocates into them, and resumed wherever the
//! process runs next (B.8) — under the reference executor and across the parallel one's workers;
//! a rollback that allocates nothing (the debug guard of `mt_heap::guard` is armed in these tests)
//! and leaves no reference into the discarded chunks for the next collection to clear (B.7); a
//! process that ends fatally inside an attempt, rolled back by its settlement (B.7); and
//! F-34.3-010's leg that the image cannot reach — a non-local return through an activation the
//! abort discarded signals `CannotReturn` (C.5, §17.4). The image is built once per test binary.
//!
//! Slice WS-T1.2's internal retry (B.6, B.9, D.3–D.6): a retry drops the attempt's frames above
//! the boundary without their `ensure:` and `ifCurtailed:` blocks and leaves the boundary at its
//! retry point outside any attempt; consecutive retries keep the transaction's age, count their
//! retries and back off min(2ᵏ, 64) yields each; a retry's rollback over a large undo log, read
//! set and redo buffer allocates nothing (the guard is armed); and processes that conflict
//! through `sharedAt` and `sharedAtPut`, preempted inside their attempts by the reference
//! executor, never meet a held orec (D.6: `wait_for_hold` asserts it in debug builds) and lose no
//! update.
//!
//! Slice WS-T3.1's `atomicNested:` layers (ADR-020 B.2, G, F.5): a layer's label attached above
//! the attempt's only while the process runs, reattached in order and merged into it; a layer's
//! discard allocation-free under the guard, with nothing left for the collector to clear; an
//! internal retry and a fatal end that drop open layers with the attempt, the outer boundary's
//! reservation kept; a layer's unspent reservation reused by the next layer; and layers migrating
//! between the parallel executor's workers with their chunks, under collector stress too.
//!
//! The wait of a transaction that is to run alone for another worker's long step (§16.8.2;
//! ADR-019's amendment "A bound on the discards of a transaction"): the attempt after it has its
//! whole pause, and a pause that ends in the wait doubles the next one.
//!
//! TESSERA's slice tessera-hood-tx-float (ADR-T01 F row H2, decision T11): `Transaction
//! writtenObjects` answers the attempt's undo and redo targets each once, in order, without the
//! runtime-protected objects of its logs, rooted across its allocation under collector stress.

use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock};

use mt_authority::precedence::FIRST_PAUSE;
use mt_boot::{
    BootOptions, ValuesCompleter, build_image_bytes, compile_doit_into_image, open_image_bytes,
    plan_corpus,
};
use mt_bytecode::Instruction;
use mt_core::{AttemptId, Oop, Pid, WorkerId};
use mt_heap::{Heap, HeapConfig, Roots};
use mt_interp::transactions::backoff_yields;
use mt_interp::{
    AllocContext, BigIntegerOps, CompareOp, CompileRequest, CompletionFailure, Executor, Host,
    HostError, IntegerOp, Interpreter, Level0Form, PrimitiveRegistry, Run, Step, ValueSemantics,
    VmError,
};
use mt_process::{
    AtomicPhase, ExitTransfer, FrameKind, Marker, NativeKind, Pending, Process, RetryWait,
    Termination,
};
use mt_sched::{Mode, Scheduler, SlotState};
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
    sched: Arc<Scheduler>,
    transcript: Arc<Mutex<String>>,
}

/// The interpreter of a session over the image, wired as `manytalk` wires it: the registry, the
/// facilities and the transaction hooks (`mt_tx::install`), the scheduler.
fn interpreter(heap: &Heap, values: &Arc<Values>, sched: &Arc<Scheduler>) -> Interpreter {
    let mut interp = Interpreter::new(heap);
    interp.set_registry(registry());
    mt_facilities::install(&mut interp);
    mt_tx::install(&mut interp);
    interp.set_scheduler(Arc::clone(sched));
    interp.set_value_semantics(Box::new(Semantics(Arc::clone(values))));
    interp
}

impl Session {
    fn open(seed: u64) -> Session {
        Session::over(Scheduler::new(Mode::Reference { seed }).with_quantum(64))
    }

    /// A session over `sched` whose one thread is worker 0.
    fn over(sched: Scheduler) -> Session {
        let opened =
            open_image_bytes(image_bytes(), HeapConfig::default().base).expect("the image opens");
        let persisted = opened.roots.clone();
        let heap = opened.heap;
        let values = Arc::new(opened.values);
        let sched = Arc::new(sched);
        let mut interp = interpreter(&heap, &values, &sched);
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
            sched,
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

    /// Compiles `source` and admits a process running it on `nil`, without running it.
    fn admit(&mut self, source: &str) -> Pid {
        let process = self.spawn(source);
        self.admit_process(process)
    }

    /// Compiles `source` and creates a process running it on `nil`, outside the scheduler: the
    /// test steps it itself (`step_until`) and admits it afterwards (`admit_process`). Nothing
    /// else may run meanwhile, since only its own steps root it.
    fn spawn(&mut self, source: &str) -> Process {
        let method = self.compile(source);
        let nil = self.interp.nil();
        self.interp
            .spawn(&mut self.heap, nil, method, &[])
            .expect("spawn")
    }

    /// Admits a process the test created with `spawn` and may have stepped.
    fn admit_process(&mut self, process: Process) -> Pid {
        Executor::new(&mut self.interp, &mut self.heap)
            .admit(process)
            .expect("admitted")
    }

    /// Runs the executor until `pid` settles, the budget is spent or nothing can run.
    fn run(&mut self, pid: Pid) -> Run {
        Executor::new(&mut self.interp, &mut self.heap).run_until(pid, Some(50_000_000), None)
    }

    /// Runs the executor for `steps`; `pid` has not settled then.
    fn run_for(&mut self, pid: Pid, steps: u64) {
        let run = Executor::new(&mut self.interp, &mut self.heap).run_until(pid, Some(steps), None);
        assert!(matches!(run, Run::Looped), "{run:?}");
    }

    fn int(&mut self, source: &str) -> i64 {
        let pid = self.admit(source);
        match self.run(pid) {
            Run::Done(v) => v
                .small_integer_value()
                .unwrap_or_else(|| panic!("{source}: not a SmallInteger: {v:?}")),
            other => panic!("{source}: {other:?}\n{}", self.transcript.lock().unwrap()),
        }
    }

    /// The id of the attempt `pid` runs in, if it is parked or runnable inside one.
    fn attempt_of(&self, pid: Pid) -> Option<AttemptId> {
        self.sched
            .with_process(pid, |p| p.attempt.as_ref().map(|a| a.id))
            .flatten()
    }

    /// `(undecided, discarded)` chunks labelled with `attempt` in the chunk table.
    fn chunks_of(&self, attempt: AttemptId) -> (usize, usize) {
        let chunks = self.heap.chunks();
        let labelled = chunks.iter().filter(|c| c.attempt == Some(attempt));
        labelled.fold((0, 0), |(undecided, discarded), c| {
            if c.discarded {
                (undecided, discarded + 1)
            } else {
                (undecided + 1, discarded)
            }
        })
    }

    /// Collects with the interpreter's roots, and answers the references into discarded chunks
    /// the session's collections have cleared so far (ADR-019 B.7: zero when the undo logs did
    /// their job).
    fn collect(&mut self) -> u64 {
        let mut roots: [&mut dyn Roots; 1] = [&mut self.interp];
        self.heap.collect(&mut roots);
        self.heap.stats().discarded_refs_cleared
    }
}

#[test]
fn an_attempt_is_attached_to_the_worker_only_while_its_process_runs() {
    // ADR-019 B.4 step 4, B.8: the entry attaches the attempt; every end of a run detaches it, so
    // the worker allocates for nobody's attempt while the process is parked inside it; the
    // attempt's chunks keep their label (a save would refuse: A7) until the commit relabels them.
    let mut s = Session::open(1);
    let holder = s.admit(
        "Transaction atomic: [ | a | a := (1 to: 400) collect: [ :i | Array new: 4 ]. \
         Checkpoint await: #go. a size ]",
    );
    assert!(matches!(s.run(holder), Run::Deadlock(_)));
    let id = s.attempt_of(holder).expect("parked inside its attempt");
    assert_eq!(s.heap.current_attempt(WorkerId(0)), None, "detached");
    let (undecided, discarded) = s.chunks_of(id);
    assert!(undecided > 0 && discarded == 0, "{undecided} {discarded}");
    assert_eq!(
        s.heap.open_attempt(),
        Some(id),
        "an image save would refuse"
    );
    // Another process allocates while the attempt is parked: none of it lands in the attempt's
    // chunks, whose count stays the same.
    assert_eq!(
        s.int("((1 to: 500) collect: [ :i | Array new: 4 ]) size"),
        500
    );
    assert_eq!(s.chunks_of(id), (undecided, 0));
    // Released, the attempt is attached again, commits, and its chunks are committed state.
    let go = s.admit("Checkpoint reach: #go. 0");
    assert_eq!(s.run(go), Run::Done(Oop::small_integer(0).unwrap()));
    assert_eq!(s.run(holder), Run::Done(Oop::small_integer(400).unwrap()));
    assert_eq!(s.chunks_of(id), (0, 0), "relabelled as committed state");
    assert_eq!(s.heap.open_attempt(), None);
    assert_eq!(s.heap.current_attempt(WorkerId(0)), None);
    assert_eq!(s.collect(), 0);
}

#[test]
fn preempted_attempts_side_by_side_keep_to_their_own_chunks() {
    // ADR-019 B.8 under the reference executor: two processes inside attempts are preempted
    // (a quantum of 64 steps) and yield to each other on the one worker; one commits, the other
    // aborts. The committed objects are whole after the discard and a collection, which clears no
    // reference into the discarded chunks (B.7).
    for seed in 1..=8 {
        let mut s = Session::open(seed);
        let aborter = s.admit(
            "[ Transaction atomic: [ | junk | junk := OrderedCollection new. \
               1 to: 30 do: [ :i | junk add: ((1 to: 8) collect: [ :j | i ]). Processor yield ]. 1 / 0 ] ] \
             on: ZeroDivide do: [ :e | 0 ]",
        );
        let committer = s.admit(
            "| kept | kept := Transaction atomic: [ | k | k := OrderedCollection new. \
               1 to: 30 do: [ :i | k add: ((1 to: 8) collect: [ :j | i ]). Processor yield ]. k ]. \
             RuntimeDiagnostics collectGarbage. \
             (kept inject: 0 into: [ :sum :each | sum + (each inject: 0 into: [ :a :b | a + b ]) ])",
        );
        assert_eq!(s.run(aborter), Run::Done(Oop::small_integer(0).unwrap()));
        assert_eq!(
            s.run(committer),
            Run::Done(Oop::small_integer(8 * 465).unwrap()),
            "seed {seed}\n{}",
            s.transcript.lock().unwrap()
        );
        assert_eq!(s.heap.open_attempt(), None);
        assert_eq!(s.collect(), 0, "seed {seed}");
    }
}

#[test]
fn a_rollback_allocates_nothing_and_leaves_nothing_for_the_collector_to_clear() {
    // ADR-019 B.7, C.2–C.6: an abort with a large undo log — two thousand slots of an older Array
    // set to fresh objects, a process-local value, a dynamic binding, a selection — runs its
    // rollback inside a `NoAllocZone` (a debug build panics on an allocation there) and restores
    // everything but the name that the process gave itself, a label (§4.9); the next collection clears no reference into the discarded
    // chunks. The same under collector stress.
    for stress in [false, true] {
        let mut s = Session::open(3);
        s.heap.set_gc_stress(stress);
        assert_eq!(
            s.int(
                "| arr local binding region | \
                 arr := Array new: 2000. local := ProcessLocal default: 0. \
                 binding := DynamicBinding default: 0. \
                 region := OwnedRegion create. \
                 [ Transaction atomic: [ \
                    1 to: 2000 do: [ :i | arr at: i put: (Array with: i) ]. \
                    local value: 1. binding privateBind: 1. \
                    Processor activeProcess name: 'inside'. \
                    region allocateDuring: [ (Array new: 3) at: 1 put: 1 / 0 ] ] ] \
                   on: ZeroDivide do: [ :e | nil ]. \
                 ((arr allSatisfy: [ :x | x isNil ]) and: [ local value = 0 and: [ binding isBound not \
                   and: [ Processor activeProcess name = 'inside' ] ] ]) ifTrue: [ 1 ] ifFalse: [ 0 ]"
            ),
            1,
            "stress {stress}"
        );
        s.heap.set_gc_stress(false);
        assert_eq!(s.collect(), 0, "stress {stress}");
        assert_eq!(s.heap.open_attempt(), None);
    }
}

#[test]
fn a_failure_that_moves_while_its_origin_is_interned_is_told_of_by_its_class() {
    // ADR-019 L.6, §19.11.5: the export reads the failure anew after an allocation.
    for stress in [false, true] {
        let mut s = Session::open(3);
        s.heap.set_gc_stress(stress);
        assert_eq!(
            s.int(
                "| failure | \
                 failure := [ Transaction atomic: [ | origin | \
                    origin := Symbol basicNew: 3. \
                    #[113 55 122] doWithIndex: [ :byte :i | origin basicAt: i put: byte ]. \
                    origin complete. \
                    (TransactionFailure basicNew \
                        instVarNamed: 'tag' put: 42; instVarNamed: 'origin' put: origin; yourself) \
                        signal ] ] \
                   on: TransactionFailure do: [ :e | e return: e ]. \
                 (failure tag == #TransactionFailure and: [ failure origin == #error ]) \
                    ifTrue: [ 1 ] ifFalse: [ 0 ]"
            ),
            1,
            "stress {stress}"
        );
    }
}

#[test]
fn a_fatal_end_inside_an_attempt_is_rolled_back_by_the_settlement() {
    // ADR-019 B.7: a process parked inside an attempt ends fatally (the settlement of D.6's test,
    // with an injected error); the settlement drops its frames at and above the boundary, rolls
    // the attempt back and discards its chunks before the outcome is published: no attempt
    // outlives its process, no chunk stays undecided, and the next collection clears nothing.
    let mut s = Session::open(1);
    let pid = s.admit(
        "Transaction atomic: [ | a | a := (1 to: 200) collect: [ :i | Array new: 2 ]. \
         Checkpoint await: #never. a size ]",
    );
    assert!(matches!(s.run(pid), Run::Deadlock(_)));
    let id = s.attempt_of(pid).expect("parked inside its attempt");
    assert!(s.chunks_of(id).0 > 0);
    let mut executor = Executor::new(&mut s.interp, &mut s.heap);
    let process = executor.sched().take(pid).expect("parked in its slot");
    executor.settle(pid, process, Step::Error(VmError::Layout("injected")));
    assert_eq!(
        executor.run_until(pid, Some(1_000_000), None),
        Run::Error(VmError::Layout("injected"))
    );
    let (undecided, _) = s.chunks_of(id);
    assert_eq!(undecided, 0, "discarded, not undecided");
    assert_eq!(s.heap.open_attempt(), None);
    assert_eq!(s.collect(), 0);
    assert_eq!(
        s.chunks_of(id),
        (0, 0),
        "the collection dropped the discarded chunks"
    );
}

#[test]
fn a_return_through_an_activation_the_abort_discarded_is_cannot_return() {
    // F-34.3-010's leg that the image cannot build (ADR-019 C.5; §17.4: reified contexts must not
    // preserve access to discarded activations). Inside an attempt, `detect:ifNone:` runs a block
    // that waits; meanwhile the host takes the block `detect:ifNone:` passed to `do:` — its home is
    // `detect:ifNone:`'s activation, a frame of the attempt. The attempt aborts, which discards
    // that activation (its frame gone, its context in the discarded chunks). Evaluated afterwards in
    // the same process, before any collection, the block's `^` finds its home dead: CannotReturn.
    let mut s = Session::open(1);
    let pid = s.admit(
        "| var armed answer | armed := true. \
         answer := [ Transaction atomic: [ (Array with: 1 with: 2) \
             detect: [ :x | Checkpoint await: #go. armed ifTrue: [ 1 / 0 ]. true ] \
             ifNone: [ nil ] ] ] on: ZeroDivide do: [ :e | #aborted ]. \
         armed := false. answer",
    );
    assert!(matches!(s.run(pid), Run::Deadlock(_)));
    // The `do:` activation's first temporary is the block `detect:ifNone:` created inside the
    // attempt: `[ :each | (aBlock value: each) ifTrue: [ ^ each ] ]`.
    let escaper = s
        .sched
        .with_process(pid, |p: &mut Process| {
            let index = (0..p.frames.len()).rev().find(|&i| {
                p.frames[i].kind == FrameKind::Method
                    && s.interp.code_name(&s.heap, p.frames[i].code) == "do:"
            })?;
            s.interp.read_temp(&s.heap, p, index, 0).ok()
        })
        .flatten()
        .expect("the do: activation and its block");
    let id = s.attempt_of(pid).expect("inside its attempt");
    assert!(
        s.heap.attempt_of(escaper) == Some(id),
        "the block was allocated by the attempt"
    );
    let pin = s.interp.pinned().len();
    s.interp.pinned().push(escaper);
    let go = s.admit("Checkpoint reach: #go. 0");
    assert_eq!(s.run(go), Run::Done(Oop::small_integer(0).unwrap()));
    let aborted = mt_interp::runtime::find_symbol(&s.heap, &s.interp, "aborted").unwrap();
    assert_eq!(s.run(pid), Run::Done(aborted));
    assert_eq!(s.chunks_of(id).0, 0, "the attempt's chunks are discarded");
    // The same process, re-armed with `escaper value: 2`: the detect block answers true now that
    // `armed` is false, and the block's `^ each` meets its discarded home.
    let escaper = s.interp.pinned()[pin];
    let value1 = mt_interp::runtime::find_symbol(&s.heap, &s.interp, "value:").unwrap();
    let outcome = {
        let mut executor = Executor::new(&mut s.interp, &mut s.heap);
        let mut process = executor.take_terminal(pid).expect("a settled host process");
        executor
            .interp
            .start_send(
                executor.heap,
                &mut process,
                escaper,
                value1,
                &[Oop::small_integer(2).unwrap()],
            )
            .unwrap();
        executor.readmit(process).expect("readmitted");
        executor.run_until(pid, Some(1_000_000), None)
    };
    s.interp.pinned().truncate(pin);
    match outcome {
        Run::Terminated(Termination::Unhandled(mt_process::Failed { exception: e, .. })) => {
            assert_eq!(s.interp.class_name_of(&s.heap, e), "CannotReturn")
        }
        other => panic!("{other:?}\n{}", s.transcript.lock().unwrap()),
    }
    // The CannotReturn's signal context refers to the discarded activation the test smuggled
    // out; once the settled process is forgotten nothing does, and the collection clears nothing.
    Executor::new(&mut s.interp, &mut s.heap).forget(pid);
    assert_eq!(s.collect(), 0);
}

fn int(v: i64) -> Oop {
    Oop::small_integer(v).expect("a SmallInteger")
}

/// Steps `process`, which the test created outside the scheduler (`Session::spawn`), until `done`
/// holds; a step that parks, settles or fails ends the test.
fn step_until(s: &mut Session, process: &mut Process, done: impl Fn(&Process) -> bool) {
    for _ in 0..1_000_000 {
        if done(process) {
            return;
        }
        match s.interp.step(&mut s.heap, process) {
            Step::Continue | Step::Yield => {}
            other => panic!("the stepped process ended: {other:?}"),
        }
    }
    panic!("the stepped process never reached the state")
}

/// The frames above the boundary of `process`'s attempt whose cleanup has not run.
fn pending_cleanups(process: &Process) -> usize {
    let attempt = process.attempt.as_ref().expect("inside an attempt");
    let boundary = process.live_index(attempt.boundary).expect("the boundary");
    process.frames[boundary + 1..]
        .iter()
        .filter(|f| matches!(f.marker, Marker::Unwind { done: false }))
        .count()
}

#[test]
fn a_retry_drops_the_frames_above_the_boundary_without_their_cleanups() {
    // ADR-019 B.6 steps 1–3 (§16.5: internal recovery "does not itself run application ensure:
    // blocks"): a process inside an attempt, inside an `ensure:` and an `ifCurtailed:`
    // activation, is retried. Every frame above the boundary goes and neither cleanup runs; the
    // record goes with the rollback and its chunks are discarded; the process runs in no attempt,
    // its boundary frame — no abort boundary now — at the retry point with the transaction's age
    // and the first retry counted, the operand stack at the frame's base. Requeued, the process
    // arrives at #atomicRetrying, backs off, runs the block again from its start and commits; the
    // second attempt's own completion runs `ensure:` once and `ifCurtailed:` never.
    let mut s = Session::open(1);
    let mut process = s.spawn(
        "Transaction atomic: [ Checkpoint reach: #begun. [ [ Checkpoint reach: #inside. 7 ] \
             ensure: [ Checkpoint reach: #ensureRan ] ] \
             ifCurtailed: [ Checkpoint reach: #curtailedRan ] ]",
    );
    step_until(&mut s, &mut process, |p| {
        p.attempt.is_some() && pending_cleanups(p) == 2
    });
    let attempt = process.attempt.as_ref().expect("inside its attempt");
    let (id, age) = (attempt.id, attempt.age);
    let boundary = process.live_index(attempt.boundary).expect("the boundary");
    assert!(process.frames.len() > boundary + 3);
    assert_eq!(
        s.interp
            .retry_attempt(&mut s.heap, &mut process, RetryWait::None),
        Step::ModeSwitch
    );
    assert_eq!(
        process.frames.len(),
        boundary + 1,
        "nothing above the boundary"
    );
    assert_eq!((process.txn, process.attempt.is_none()), (None, true));
    assert_eq!(process.epoch, 0);
    assert_eq!(process.frames[boundary].marker, Marker::None);
    assert_eq!(
        process.frames[boundary].kind,
        FrameKind::Native(NativeKind::AtomicBoundary {
            phase: AtomicPhase::Retry {
                wait: RetryWait::None,
                age,
                retries: 1,
                discards: 1,
                yields: None,
            },
        })
    );
    assert_eq!(process.stack.len(), process.frames[boundary].operand_base());
    assert_eq!(s.chunks_of(id).0, 0, "no undecided chunk of the attempt");
    let pid = s.admit_process(process);
    assert_eq!(s.run(pid), Run::Done(int(7)));
    let count = |s: &mut Session, name: &str| {
        s.int(&format!(
            "RuntimeDiagnostics checkpointTrace count: [ :e | e == #{name} ]"
        ))
    };
    assert_eq!(count(&mut s, "begun"), 2, "the block ran twice");
    assert_eq!(
        count(&mut s, "inside"),
        1,
        "the first attempt was dropped before it"
    );
    assert_eq!(count(&mut s, "ensureRan"), 1, "once, by the second attempt");
    assert_eq!(count(&mut s, "curtailedRan"), 0);
    assert_eq!(count(&mut s, "atomicRetrying"), 1);
    assert_eq!(s.collect(), 0);
}

#[test]
fn consecutive_retries_keep_the_transactions_age_and_back_off() {
    // ADR-019 A.1, B.6 step 3, B.9: every retry begins the next attempt under a fresh id with the
    // transaction's age — the first attempt's id, which its commit would lock orecs with, older
    // winning — and one more retry; before it, the k-th consecutive retry yields its worker
    // min(2^k, 64) times, one step each, with no timer and no sleep. Eight retries in a row, then
    // the process runs on and commits.
    let mut s = Session::open(1);
    let mut process = s.spawn("Transaction atomic: [ 7 ]");
    step_until(&mut s, &mut process, |p| p.attempt.is_some());
    let (first, age) = process
        .attempt
        .as_ref()
        .map(|a| (a.id, a.age))
        .expect("inside its attempt");
    assert_eq!(first, age, "a first attempt is its own age");
    let mut previous = first;
    for k in 1..=8u32 {
        assert_eq!(
            s.interp
                .retry_attempt(&mut s.heap, &mut process, RetryWait::None),
            Step::ModeSwitch
        );
        let mut yields = 0u32;
        while process.txn.is_none() {
            match s.interp.step(&mut s.heap, &mut process) {
                Step::Yield => yields += 1,
                Step::Continue => {}
                other => panic!("retry {k}: {other:?}"),
            }
        }
        assert_eq!(yields, 2u32.pow(k).min(64), "the backoff of retry {k}");
        assert_eq!(yields, u32::from(backoff_yields(k)));
        let attempt = process.attempt.as_ref().expect("the next attempt");
        assert_eq!((attempt.age, attempt.retries), (age, k));
        assert!(attempt.id > previous, "a fresh id");
        assert_eq!(process.txn, Some(attempt.id));
        assert_eq!(process.epoch, attempt.id.0);
        previous = attempt.id;
    }
    let pid = s.admit_process(process);
    assert_eq!(s.run(pid), Run::Done(int(7)));
    assert_eq!(
        s.int("RuntimeDiagnostics checkpointTrace count: [ :e | e == #atomicRetrying ]"),
        8
    );
    assert_eq!(s.heap.open_attempt(), None);
    assert_eq!(s.collect(), 0);
}

#[test]
fn a_retrys_rollback_over_large_logs_allocates_nothing() {
    // ADR-019 B.6 step 2, B.7 (§27.6.8): an attempt writes an Array older than it and a
    // SharedStorage's cells — 4 200 of each, more than the 4 096 entries a log keeps the capacity
    // of — reading every cell first; once its logs are complete, the retry's rollback replays the
    // undo log and drops the read set and the redo buffer inside a `NoAllocZone` (the debug guard
    // panics on an allocation there), and puts nothing back in the cells, which the attempt only
    // buffered. Admitted, the next attempt writes everything again and commits; no reference into
    // the discarded chunks is left for the collector to clear. The same, smaller, under collector
    // stress.
    for (stress, n) in [(false, 4200usize), (true, 150)] {
        let mut s = Session::open(5);
        s.heap.set_gc_stress(stress);
        let mut process = s.spawn(&format!(
            "| arr cells | arr := Array new: {n}. cells := SharedStorage size: {n} initial: 0. \
             Transaction atomic: [ \
                 1 to: {n} do: [ :i | arr at: i put: (Array with: i). cells at: i put: (cells at: i) + 1 ] ]. \
             ((arr allSatisfy: [ :x | (x at: 1) isInteger ]) and: [ (1 to: {n}) allSatisfy: [ :i | (cells at: i) = 1 ] ]) \
                 ifTrue: [ 1 ] ifFalse: [ 0 ]"
        ));
        step_until(&mut s, &mut process, |p| {
            p.attempt
                .as_ref()
                .is_some_and(|a| a.census().redo.cells == n && a.undo.len() == n)
        });
        let census = process.attempt.as_ref().expect("inside").census();
        assert_eq!(
            (census.undo_slots, census.reads.cells, census.redo.cells),
            (n, n, n),
            "stress {stress}"
        );
        assert_eq!(
            s.interp
                .retry_attempt(&mut s.heap, &mut process, RetryWait::None),
            Step::ModeSwitch
        );
        let pid = s.admit_process(process);
        assert_eq!(s.run(pid), Run::Done(int(1)), "stress {stress}");
        s.heap.set_gc_stress(false);
        assert_eq!(s.collect(), 0, "stress {stress}");
        assert_eq!(s.heap.open_attempt(), None);
    }
}

#[test]
fn conflicting_attempts_never_meet_a_held_orec_under_the_reference_executor() {
    // ADR-019 D.6, B.8, B.9: four processes increment one SharedStorage cell 25 times each inside
    // transactions, yielding between the read and the write, so that the reference executor's
    // seeded preemption interleaves their attempts and their commits conflict through `sharedAt`
    // and `sharedAtPut`. Every commit is one step: the single worker never meets a held orec
    // (`wait_for_hold` panics in a debug build if it does), the retries are silent, and no update
    // is lost. Over twelve seeds, some attempts retried.
    let mut retried = 0;
    for seed in 1..=12 {
        let mut s = Session::open(seed);
        let total = s.int(
            "| counter workers | counter := SharedStorage size: 1 initial: 0. \
             workers := (1 to: 4) collect: [ :w | \
                 [ 1 to: 25 do: [ :i | Transaction atomic: [ | v | \
                     v := counter at: 1. Processor yield. counter at: 1 put: v + 1 ] ]. 0 ] future ]. \
             workers do: [ :each | each value ]. \
             counter at: 1",
        );
        assert_eq!(total, 100, "seed {seed}");
        retried += s.int("RuntimeDiagnostics checkpointTrace count: [ :e | e == #atomicRetrying ]");
        assert_eq!(s.heap.open_attempt(), None);
        assert_eq!(s.collect(), 0, "seed {seed}");
    }
    assert!(retried > 0, "the seeds made attempts conflict");
}

/// The pool threads of a parallel session (ADR-011 A.2): the test thread is worker 0; dropping
/// the pool sets the other workers' stop bits, wakes and joins them.
struct WorkerPool {
    heap: Arc<mt_heap::SharedHeap>,
    sched: Arc<Scheduler>,
    threads: Vec<std::thread::JoinHandle<()>>,
}

impl Drop for WorkerPool {
    fn drop(&mut self) {
        for i in 1..=self.threads.len() {
            if let Some(slot) = self.heap.worker_slot_of(WorkerId(i as u32)) {
                slot.request_stop();
            }
        }
        self.sched.wake_workers();
        // A panic of the test thread may have left the world stopped (a round it led, the
        // workers parked in it): the test fails instead of joining them for ever.
        if std::thread::panicking() {
            return;
        }
        for thread in self.threads.drain(..) {
            let _ = thread.join();
        }
    }
}

/// A session under the parallel executor with `workers` workers, the test thread among them.
fn open_parallel(workers: u32) -> (Session, WorkerPool) {
    open_parallel_with(workers, |_, transcript| {
        Box::new(TestHost {
            transcript: Arc::clone(transcript),
        })
    })
}

/// [`open_parallel`], every worker with a host that `host` makes.
fn open_parallel_with(
    workers: u32,
    host: impl Fn(&Arc<Scheduler>, &Arc<Mutex<String>>) -> Box<dyn Host + Send>,
) -> (Session, WorkerPool) {
    let opened =
        open_image_bytes(image_bytes(), HeapConfig::default().base).expect("the image opens");
    let persisted = opened.roots.clone();
    let heap = opened.heap;
    let values = Arc::new(opened.values);
    let sched = Arc::new(Scheduler::new(Mode::Parallel { workers }));
    let mut interp = interpreter(&heap, &values, &sched);
    let transcript = Arc::new(Mutex::new(String::new()));
    interp.set_host(host(&sched, &transcript));
    interp
        .restore_actors(&heap, &persisted)
        .expect("the image's actors restore");
    let shared = Arc::clone(heap.shared());
    shared.ensure_workers(workers);
    // Every handle is attached before the first worker runs: `attach` waits for a round in progress,
    // and a round a running worker leads waits for this thread's own handle.
    let others: Vec<_> = (1..workers)
        .map(|i| {
            let worker_heap = shared.attach(WorkerId(i));
            let worker_interp = interp.sibling(
                &worker_heap,
                Box::new(Semantics(Arc::clone(&values))),
                Box::new(mt_interp::StubBigIntegers),
                host(&sched, &transcript),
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
        sched: Arc::clone(&sched),
        threads,
    };
    let session = Session {
        heap,
        interp,
        values,
        sched,
        transcript,
    };
    (session, pool)
}

#[test]
fn attempts_migrate_between_workers_with_their_chunks() {
    attempts_across_workers(None);
}

#[test]
fn attempts_migrate_between_workers_under_collector_stress() {
    attempts_across_workers(Some(7));
}

/// ADR-019 B.8 under the parallel executor (H1 with chunks): eight processes run attempts that
/// allocate and yield round after round — any worker may take a yielding process — and every
/// other one aborts; each attaches its attempt wherever it runs, so the committed ones' objects
/// are whole, no chunk stays undecided and the final collection clears no reference into a
/// discarded chunk.
fn attempts_across_workers(stress: Option<u32>) {
    let (mut s, pool) = open_parallel(4);
    if let Some(every) = stress {
        s.heap.set_gc_stress_every(every);
    }
    let pids: Vec<(Pid, bool)> = (0..8)
        .map(|k| {
            let aborts = k % 2 == 1;
            let source = format!(
                "[ | kept | kept := Transaction atomic: [ | k | k := OrderedCollection new. \
                   1 to: 25 do: [ :i | k add: ((1 to: 16) collect: [ :j | i ]). Processor yield ]. \
                   {abort} k ]. \
                   kept inject: 0 into: [ :sum :each | sum + (each inject: 0 into: [ :a :b | a + b ]) ] ] \
                 on: ZeroDivide do: [ :e | -1 ]",
                abort = if aborts { "1 / 0." } else { "" }
            );
            (s.admit(&source), aborts)
        })
        .collect();
    for (pid, aborts) in pids {
        let expected = if aborts { -1 } else { 16 * 325 };
        let run = s.run(pid);
        assert_eq!(
            run,
            Run::Done(Oop::small_integer(expected).unwrap()),
            "{pid:?}\n{}",
            s.transcript.lock().unwrap()
        );
    }
    s.heap.set_gc_stress_every(0);
    drop(pool);
    assert_eq!(s.heap.open_attempt(), None);
    assert_eq!(s.collect(), 0);
}

/// As [`step_until`], the condition reading the session as well.
fn step_until_in(
    s: &mut Session,
    process: &mut Process,
    done: impl Fn(&Session, &Process) -> bool,
) {
    for _ in 0..1_000_000 {
        if done(s, process) {
            return;
        }
        match s.interp.step(&mut s.heap, process) {
            Step::Continue | Step::Yield => {}
            other => panic!("the stepped process ended: {other:?}"),
        }
    }
    panic!("the stepped process never reached the state")
}

/// What the top frame of `process` executes next, if it is a bytecode frame.
fn next_instruction(s: &Session, process: &Process) -> Option<Instruction> {
    let frame = process.frames.last()?;
    if frame.is_native() {
        return None;
    }
    Instruction::decode(s.heap.bytes(frame.bytecodes), frame.pc as usize)
        .ok()
        .map(|(instruction, _)| instruction)
}

/// Whether `process` waits at the retry point of its transaction's `retries`-th retry: no
/// attempt, its boundary frame on top in its `Retry` phase (ADR-019 B.6 step 3).
fn at_retry_point(process: &Process, retries: u32) -> bool {
    process.attempt.is_none()
        && process.txn.is_none()
        && matches!(
            process.frames.last().map(|frame| frame.kind),
            Some(FrameKind::Native(NativeKind::AtomicBoundary {
                phase: AtomicPhase::Retry { retries: r, .. },
            })) if r == retries
        )
}

/// The name of the method or block `process` runs in its top frame.
fn top_code_name(s: &Session, process: &Process) -> String {
    process
        .frames
        .last()
        .map(|frame| s.interp.code_name(&s.heap, frame.code))
        .unwrap_or_default()
}

/// One case of [`a_code_change_retries_the_attempt_at_each_comparison`]: its label, the source,
/// the instruction the epoch advances before, and the name of the code it executes in.
type ComparisonCase = (
    &'static str,
    &'static str,
    fn(&Instruction) -> bool,
    &'static str,
);

#[test]
fn a_code_change_retries_the_attempt_at_each_comparison() {
    // ADR-019 B.10 (§28.3, §16.3; WS-T1.3): a code change by another process — modelled by
    // advancing the session's code epoch between two steps, as a world stop would between two
    // instructions — dooms the running attempt at its next comparison, which retries it at once,
    // before the instruction acts: a send (before the lookup), a backward jump of an inlined loop
    // that never sends, a read of a sealed global binding or of a sealed class variable's, a read
    // of a class-side slot. Each case steps the process to the instruction inside its attempt,
    // advances the epoch, steps once and finds the process at its retry point; admitted, it runs
    // the block again from its start under the new epoch and commits. The image is the lowered
    // one, before its boot phase, whose bindings are not sealed yet (ADR-014): the sealed global
    // is bound at run time, which seals it.
    let cases: [ComparisonCase; 4] = [
        (
            "a send",
            "Transaction atomic: [ 3 printString size ]",
            |i| matches!(i, Instruction::Send { .. }),
            "[]",
        ),
        (
            "a backward jump",
            "Transaction atomic: [ | var n | n := 0. [ n < 1000 ] whileTrue: [ n := n + 1 ]. n ]",
            |i| matches!(i, Instruction::JumpBackward(_)),
            "[]",
        ),
        (
            "a sealed global",
            "Transaction atomic: [ TransactionsRustConstant + 1 ]",
            |i| matches!(i, Instruction::PushGlobal(_)),
            "[]",
        ),
        (
            "a class-side slot",
            "Transaction atomic: [ ClassSideStateFixture origin ]",
            |i| matches!(i, Instruction::PushReceiverVariable(_)),
            "origin",
        ),
    ];
    for (case, source, wanted, code) in cases {
        let mut s = Session::open(1);
        assert_eq!(
            s.int(
                "Smalltalk at: #TransactionsRustConstant put: 3. \
                 (RuntimeDiagnostics isSealed: #TransactionsRustConstant) ifTrue: [ 1 ] ifFalse: [ 0 ]"
            ),
            1,
            "a global bound at run time is sealed"
        );
        let mut process = s.spawn(source);
        step_until_in(&mut s, &mut process, |s, p| {
            p.attempt.is_some()
                && top_code_name(s, p) == code
                && next_instruction(s, p).as_ref().is_some_and(wanted)
        });
        let epoch = s.interp.code_epoch();
        s.interp.bump_code_epoch();
        assert_eq!(s.interp.code_epoch(), epoch + 1);
        let step = s.interp.step(&mut s.heap, &mut process);
        assert_eq!(
            step,
            Step::Continue,
            "{case}: the retry's mode switch is absorbed"
        );
        assert!(at_retry_point(&process, 1), "{case}: retried at once");
        let pid = s.admit_process(process);
        match s.run(pid) {
            Run::Done(_) => {}
            other => panic!("{case}: {other:?}\n{}", s.transcript.lock().unwrap()),
        }
        assert_eq!(
            s.int("RuntimeDiagnostics checkpointTrace count: [ :e | e == #atomicRetrying ]"),
            1,
            "{case}"
        );
        assert_eq!(s.heap.open_attempt(), None, "{case}");
        assert_eq!(s.collect(), 0, "{case}");
    }
}

#[test]
fn a_var_binding_read_does_not_compare_but_the_commit_and_the_export_do() {
    // ADR-019 B.10, D.5, L.3 (WS-T1.3): a read of a `var` class variable is ordinary shared state,
    // which no code change rebinds, so it compares nothing and the attempt goes on after a code
    // change; its commit compares and retries it instead of publishing. An attempt whose
    // exception crosses after a code change retries at its export instead of exporting what the
    // old code computed (§19.2), and the next attempt's crossing is exported.
    let mut s = Session::open(1);
    let mut process = s.spawn("Transaction atomic: [ ClassSideStateFixture hits ]");
    step_until_in(&mut s, &mut process, |s, p| {
        p.attempt.is_some()
            && top_code_name(s, p) == "hits"
            && matches!(next_instruction(s, p), Some(Instruction::PushGlobal(_)))
    });
    s.interp.bump_code_epoch();
    assert_eq!(s.interp.step(&mut s.heap, &mut process), Step::Continue);
    assert!(
        process.attempt.is_some(),
        "a var binding's read compares nothing"
    );
    step_until(&mut s, &mut process, |p| p.attempt.is_none());
    assert!(
        at_retry_point(&process, 1),
        "the commit compared and retried"
    );
    let pid = s.admit_process(process);
    assert!(matches!(s.run(pid), Run::Done(_)));
    assert_eq!(s.heap.open_attempt(), None);
    // The export (L.3): the crossing is handed to the boundary, the code changes, the boundary
    // retries instead of exporting.
    let mut process =
        s.spawn("[ Transaction atomic: [ 1 / 0 ] ] on: ZeroDivide do: [ :e | e return: 7 ]");
    step_until(&mut s, &mut process, |p| {
        matches!(
            p.frames.last().map(|frame| frame.kind),
            Some(FrameKind::Native(NativeKind::AtomicBoundary {
                phase: AtomicPhase::Exit {
                    transfer: ExitTransfer::Pending(Pending::Terminate(Termination::Unhandled(_))),
                },
            }))
        )
    });
    assert!(process.attempt.is_some());
    s.interp.bump_code_epoch();
    assert_eq!(s.interp.step(&mut s.heap, &mut process), Step::Continue);
    assert!(
        at_retry_point(&process, 1),
        "the export compared and retried"
    );
    let pid = s.admit_process(process);
    assert_eq!(s.run(pid), Run::Done(int(7)));
    assert_eq!(s.heap.open_attempt(), None);
    assert_eq!(s.collect(), 0);
}

#[test]
fn mode_switches_are_absorbed_by_run_and_step() {
    // ADR-019 C.1: the steps that begin and end attempts — entry, commit, abort, retry and the
    // next attempt — answer `Step::ModeSwitch` inside `run_for`, but the one-step API answers
    // `Continue` for it and `Interpreter::run` goes on: neither ever hands it to a caller. Stepped
    // one step at a time, the process enters and leaves attempts (`Process.txn` changes between
    // steps) with every step `Continue`; run whole — a code change retrying its attempt on the way
    // — it answers its value.
    let source = "| var n | n := 0. Transaction atomic: [ n := n + 1 ]. \
        [ Transaction atomic: [ n := n + 1000. 1 / 0 ] ] on: ZeroDivide do: [ :e | n := n + 10 ]. \
        Transaction atomic: [ n := n + 100 ]. n";
    let mut s = Session::open(1);
    let mut process = s.spawn(source);
    let mut switches = 0;
    let mut inside = false;
    let value = loop {
        match s.interp.step(&mut s.heap, &mut process) {
            Step::Continue => {}
            Step::Done(value) => break value,
            other => panic!("a step answered {other:?}"),
        }
        if process.txn.is_some() != inside {
            inside = !inside;
            switches += 1;
        }
    };
    assert_eq!(value, int(111));
    assert_eq!(switches, 6, "three attempts entered and left");
    // `run`, with a retry: the epoch advances inside the first attempt. `run` answers the
    // backoff's yields (B.9) as it answers every yield; it never answers a mode switch.
    let mut process = s.spawn(source);
    step_until(&mut s, &mut process, |p| p.attempt.is_some());
    s.interp.bump_code_epoch();
    let mut yields = 0;
    let value = loop {
        match s.interp.run(&mut s.heap, &mut process) {
            Step::Yield => yields += 1,
            Step::Done(value) => break value,
            other => panic!("run answered {other:?}"),
        }
    };
    assert_eq!(value, int(111));
    assert_eq!(
        yields,
        u32::from(backoff_yields(1)),
        "the first retry's backoff"
    );
    assert_eq!(s.heap.open_attempt(), None);
    assert_eq!(s.collect(), 0);
}

/// A process that ends fatally inside an attempt — an allocation the heap can never satisfy,
/// outside any lease — is rolled back by its settlement in `end_run` (ADR-019 B.7): no attempt
/// outlives it, no chunk of it stays undecided, and no collection clears a reference into them.
fn fatal_end_rolls_back(s: &mut Session) {
    let pid = s.admit(
        "| arr | arr := (1 to: 64) collect: [ :i | Array new: 2 ]. \
         Transaction atomic: [ arr at: 1 put: (Array new: 3). (1 to: 300) collect: [ :i | Array new: 2 ]. \
             Array new: (1 bitShift: 41) ]",
    );
    match s.run(pid) {
        Run::Error(_) => {}
        other => panic!("{other:?}\n{}", s.transcript.lock().unwrap()),
    }
    assert_eq!(
        s.heap.open_attempt(),
        None,
        "no attempt outlives its process"
    );
    let undecided = s
        .heap
        .chunks()
        .iter()
        .filter(|c| c.attempt.is_some() && !c.discarded)
        .count();
    assert_eq!(undecided, 0, "every chunk of the attempt was discarded");
    assert_eq!(s.collect(), 0);
}

#[test]
fn a_fatal_end_inside_an_attempt_is_rolled_back_under_both_executors() {
    // ADR-019 B.7, R's T1.3 entry: the fatal end on the executors' own path, a step answering
    // `Step::Error` inside the attempt, under the reference executor and a four-worker parallel
    // one.
    let mut s = Session::open(1);
    fatal_end_rolls_back(&mut s);
    let (mut s, pool) = open_parallel(4);
    fatal_end_rolls_back(&mut s);
    drop(pool);
}

/// Binds the globals `T14VarGlobal` (41) and `T14SealedGlobal` (42) and unseals the first: a
/// `var` binding, region 0's shared location, as the boot phase and a hand-built image have
/// them — every binding of a booted image is sealed (ADR-014 §3).
fn bind_var_and_sealed_globals(s: &mut Session) {
    assert_eq!(
        s.int("Smalltalk at: #T14VarGlobal put: 41. Smalltalk at: #T14SealedGlobal put: 42. 0"),
        0
    );
    let binding = s
        .interp
        .global_binding(&s.heap, "T14VarGlobal")
        .expect("bound");
    s.heap
        .set_tag(binding, mt_core::Tag(mt_core::layout::IMAGE_SHARED_TAG));
}

/// The census of the attempt in which `pid`, parked at a checkpoint, waits.
fn census_of(s: &Session, pid: Pid) -> mt_process::attempt::Census {
    s.sched
        .with_process(pid, |p| p.attempt.as_ref().map(|a| a.census()))
        .flatten()
        .expect("parked inside its attempt")
}

#[test]
fn global_at_reads_a_var_binding_through_the_attempts_mode() {
    // ADR-019 C.11, D.1, D.7 (WS-T1.4, WS-T2.2; §16.3, §3.4): `Smalltalk at:` (`globalAt`) reads
    // a `var` binding's VALUE through the mode — its attempt instantiation inside a transaction,
    // `Plain`'s versioned protocol outside — under the binding's own OREC, and a sealed binding
    // with a plain load (immutable, C.9). Inside the attempt the read of the var binding is a
    // read-set entry of the binding (`reads.bindings`); the same code over the sealed global
    // records one binding fewer: exactly the var binding's. (The doit's own global references
    // — `Transaction`, `Smalltalk`, `Checkpoint` — are unsealed bindings of this pre-boot image,
    // recorded alike in both runs.)
    let mut s = Session::open(1);
    bind_var_and_sealed_globals(&mut s);
    assert_eq!(s.int("Smalltalk at: #T14VarGlobal"), 41, "outside: Plain");
    let mut bindings = Vec::new();
    for (name, value) in [("T14VarGlobal", 41), ("T14SealedGlobal", 42)] {
        // A checkpoint name of its own: `Checkpoint await:` returns once a name was reached.
        let holder = s.admit(&format!(
            "Transaction atomic: [ | v | v := Smalltalk at: #{name}. Checkpoint await: #t14read{name}. v ]"
        ));
        let run = s.run(holder);
        assert!(
            matches!(run, Run::Deadlock(_)),
            "{name}: {run:?}\n{}",
            s.transcript.lock().unwrap()
        );
        let census = census_of(&s, holder);
        assert_eq!(census.reads.cells, 0, "{name}");
        bindings.push(census.reads.bindings);
        let go = s.admit(&format!("Checkpoint reach: #t14read{name}. 0"));
        assert_eq!(s.run(go), Run::Done(int(0)));
        assert_eq!(s.run(holder), Run::Done(int(value)), "{name}");
    }
    assert_eq!(
        bindings[0],
        bindings[1] + 1,
        "the var binding's read is a read-set entry of the binding: {bindings:?}"
    );
    // The attempt's own write of the var binding commits
    // (`global_at_sees_the_attempts_own_write_of_a_var_binding` holds it before the commit).
    assert_eq!(
        s.int("Transaction atomic: [ T14VarGlobal := 5 ]. Smalltalk at: #T14VarGlobal"),
        5
    );
    assert_eq!(s.int("T14VarGlobal := 6. Smalltalk at: #T14VarGlobal"), 6);
    assert_eq!(s.heap.open_attempt(), None);
    assert_eq!(s.collect(), 0);
}

#[test]
fn global_at_sees_the_attempts_own_write_of_a_var_binding() {
    // ADR-019 C.11, D.3–D.5 (§16.3): inside a transaction `Smalltalk at:` of a `var` binding sees
    // the attempt's own write — its redo first —; the write is a redo entry that touches no orec
    // before the commit, which publishes it under the binding's OREC at a new version; an abort
    // leaves the committed value.
    let mut s = Session::open(1);
    bind_var_and_sealed_globals(&mut s);
    let binding_of = |s: &Session| {
        s.interp
            .global_binding(&s.heap, "T14VarGlobal")
            .expect("bound")
    };
    let orec_before = s
        .heap
        .slot(binding_of(&s), mt_core::layout::global_binding::OREC);
    let holder = s.admit(
        "Transaction atomic: [ | v w | v := T14VarGlobal. T14VarGlobal := v - 36. \
         w := Smalltalk at: #T14VarGlobal. Checkpoint await: #t14own. w ]",
    );
    assert!(matches!(s.run(holder), Run::Deadlock(_)));
    let census = census_of(&s, holder);
    assert_eq!(census.redo.slots, 1, "{census:?}");
    assert_eq!(
        s.heap
            .slot(binding_of(&s), mt_core::layout::global_binding::VALUE),
        int(41),
        "nothing published before the commit"
    );
    assert_eq!(
        s.heap
            .slot(binding_of(&s), mt_core::layout::global_binding::OREC),
        orec_before,
        "no orec touched before the commit"
    );
    let go = s.admit("Checkpoint reach: #t14own. 0");
    assert_eq!(s.run(go), Run::Done(int(0)));
    assert_eq!(s.run(holder), Run::Done(int(5)), "its own write");
    assert_eq!(s.int("Smalltalk at: #T14VarGlobal"), 5, "committed");
    assert_ne!(
        s.heap
            .slot(binding_of(&s), mt_core::layout::global_binding::OREC),
        orec_before,
        "the commit released the binding's orec at a new version"
    );
    assert_eq!(
        s.int(
            "[ Transaction atomic: [ T14VarGlobal := 7. (Smalltalk at: #T14VarGlobal) = 7 \
               ifTrue: [ 1 / 0 ] ] ] on: ZeroDivide do: [ :e | nil ]. Smalltalk at: #T14VarGlobal"
        ),
        5,
        "an abort publishes nothing"
    );
    assert_eq!(s.heap.open_attempt(), None);
    assert_eq!(s.collect(), 0);
}

#[test]
fn an_older_exceptions_signal_context_is_restored_by_an_abort() {
    // ADR-019 C.11's rule for `begin_signal` (WS-T1.4; §17.4, §19.5): signalling an exception the
    // attempt did not allocate stores its signal context through the attempt's mode, undo-logged
    // first, so an abort restores the field — the exception never keeps a context of the
    // discarded activations, which the next collection would otherwise clear (B.7: the session's
    // discard assertion stays silent) — and an exception the attempt allocated takes no undo
    // entry. Held inside the attempt: the census shows one undo entry for the older exception's
    // signal and none for the fresh one's.
    let mut s = Session::open(1);
    let holder = s.admit(
        "| older before during | older := Error new. \
         [ older signal ] on: Error do: [ :e | e return: nil ]. \
         before := older signalContext. \
         during := [ Transaction atomic: [ \
             [ older signal ] on: Error do: [ :e | e return: nil ]. \
             [ Error new signal ] on: Error do: [ :e | e return: nil ]. \
             Checkpoint await: #t14signalled. \
             Error signal: ((older signalContext ~~ before) printString) ] ] \
           on: Error do: [ :e | e messageText ]. \
         (during = 'true' and: [ older signalContext == before ]) ifTrue: [ 1 ] ifFalse: [ 0 ]",
    );
    assert!(matches!(s.run(holder), Run::Deadlock(_)));
    let census = census_of(&s, holder);
    assert_eq!(
        census.undo_slots, 1,
        "the older exception's signalContext alone: {census:?}"
    );
    let go = s.admit("Checkpoint reach: #t14signalled. 0");
    assert_eq!(s.run(go), Run::Done(int(0)));
    assert_eq!(
        s.run(holder),
        Run::Done(int(1)),
        "{}",
        s.transcript.lock().unwrap()
    );
    assert_eq!(s.heap.open_attempt(), None);
    assert_eq!(s.collect(), 0);
}

#[test]
fn a_region_zero_exceptions_signal_context_is_buffered_for_the_commit() {
    // ADR-019 C.11, D.4, D.7 (WS-T2.2; §17.4, §19.5): a region-0 exception — one the boot process
    // left in the image — is shared storage, so signalling it inside a transaction writes its
    // `signalContext` into the attempt's redo buffer (round 1 refused the signal before effect):
    // held inside, the census shows the redo entry and the field unchanged in the heap; the
    // commit publishes the attempt's context, an abort publishes nothing, and no collection
    // clears a reference into a discarded chunk.
    let mut s = Session::open(1);
    assert_eq!(s.int("Smalltalk at: #T22SharedError put: nil. 0"), 0);
    let pid = s.admit("Error new");
    let error = match s.run(pid) {
        Run::Done(error) => error,
        other => panic!("{other:?}"),
    };
    // The test plays the boot process: the exception in region 0, bound to the global (nothing
    // allocates before the binding roots it).
    s.heap
        .set_tag(error, mt_core::Tag(mt_core::layout::IMAGE_SHARED_TAG));
    let binding = s
        .interp
        .global_binding(&s.heap, "T22SharedError")
        .expect("bound");
    s.heap
        .set_slot(binding, mt_core::layout::global_binding::VALUE, error);
    let context_of = |s: &Session| {
        let binding = s
            .interp
            .global_binding(&s.heap, "T22SharedError")
            .expect("bound");
        let error = s.heap.slot(binding, mt_core::layout::global_binding::VALUE);
        s.heap
            .slot(error, mt_core::layout::exception_object::SIGNAL_CONTEXT)
    };
    let before = context_of(&s);
    let holder = s.admit(
        "Transaction atomic: [ \
             [ T22SharedError signal ] on: Error do: [ :e | e return: nil ]. \
             Checkpoint await: #t22signalled. \
             T22SharedError signalContext isNil ifTrue: [ 0 ] ifFalse: [ 1 ] ]",
    );
    assert!(matches!(s.run(holder), Run::Deadlock(_)));
    let census = census_of(&s, holder);
    assert_eq!(
        census.redo.slots, 1,
        "the signalContext buffered: {census:?}"
    );
    assert_eq!(census.undo_slots, 0, "not undo-logged: {census:?}");
    assert_eq!(
        context_of(&s),
        before,
        "nothing published before the commit"
    );
    let go = s.admit("Checkpoint reach: #t22signalled. 0");
    assert_eq!(s.run(go), Run::Done(int(0)));
    assert_eq!(
        s.run(holder),
        Run::Done(int(1)),
        "the attempt reads its own write: {}",
        s.transcript.lock().unwrap()
    );
    let committed = context_of(&s);
    assert!(
        committed.is_reference() && committed != before,
        "the commit published the context"
    );
    assert_eq!(
        s.int(
            "[ Transaction atomic: [ [ T22SharedError signal ] on: Error do: [ :e | e return: nil ]. \
               1 / 0 ] ] on: ZeroDivide do: [ :e | e return: nil ]. 0"
        ),
        0
    );
    assert_eq!(context_of(&s), committed, "an abort publishes nothing");
    assert_eq!(s.heap.open_attempt(), None);
    assert_eq!(s.collect(), 0);
}

// -------------------------------------------------------------------------------------------------
// `atomicNested:` layers (ADR-020 B.2, G, F.5; slice WS-T3.1)
// -------------------------------------------------------------------------------------------------

/// The labels of the attempt in which `pid` waits — the attempt's id, then every open layer's,
/// innermost last — with the layers' reservations.
fn labels_of(s: &Session, pid: Pid) -> (Vec<AttemptId>, Vec<Oop>) {
    s.sched
        .with_process(pid, |p| {
            p.attempt.as_ref().map(|a| {
                let mut labels = vec![a.id];
                labels.extend(a.layers.iter().map(|l| l.label));
                (labels, a.layers.iter().map(|l| l.reserved).collect())
            })
        })
        .flatten()
        .expect("parked inside its attempt")
}

#[test]
fn a_layers_label_is_attached_above_the_attempts_only_while_its_process_runs() {
    // ADR-020 B.2, ADR-019 B.8 as amended: inside two layers that allocated, the process parks;
    // the worker allocates for none of its three labels, each keeping its undecided chunks, and
    // another process's allocations land in none of them. Released, the labels are attached
    // again in order — the innermost layer's allocations go on into its own chunks —, the inner
    // layer merges into the outer one, the outer into the attempt, the commit makes every chunk
    // committed state, and the next collection clears nothing.
    let mut s = Session::open(1);
    let holder = s.admit(
        "Transaction atomic: [ | a | a := (1 to: 100) collect: [ :i | Array new: 4 ]. \
           Transaction atomicNested: [ | b | b := (1 to: 100) collect: [ :i | Array new: 4 ]. \
             Transaction atomicNested: [ | c d | c := (1 to: 100) collect: [ :i | Array new: 4 ]. \
               Checkpoint await: #inside. \
               d := c , ((1 to: 100) collect: [ :i | Array new: 4 ]). \
               a size + b size + d size ] ] ]",
    );
    assert!(matches!(s.run(holder), Run::Deadlock(_)));
    let (labels, reserved) = labels_of(&s, holder);
    assert_eq!(labels.len(), 3, "the attempt and two layers");
    assert!(
        reserved.iter().all(|r| r.is_reference()),
        "each layer holds its reservation"
    );
    // ADR-020 F.5 (slice WS-X2.1): each layer's reservation lies in the chunks of the label
    // enclosing it — the attempt's for the outer layer, the outer layer's for the inner one.
    for (k, &reservation) in reserved.iter().enumerate() {
        assert_eq!(
            s.heap.attempt_of(reservation),
            Some(labels[k]),
            "layer {k}'s reservation in its enclosing label"
        );
    }
    assert_eq!(s.heap.current_attempt(WorkerId(0)), None, "all detached");
    let before: Vec<(usize, usize)> = labels.iter().map(|&l| s.chunks_of(l)).collect();
    assert!(
        before
            .iter()
            .all(|&(undecided, discarded)| undecided > 0 && discarded == 0),
        "{before:?}"
    );
    assert_eq!(
        s.int("((1 to: 500) collect: [ :i | Array new: 4 ]) size"),
        500
    );
    let after: Vec<(usize, usize)> = labels.iter().map(|&l| s.chunks_of(l)).collect();
    assert_eq!(after, before, "nothing allocated into the parked labels");
    let go = s.admit("Checkpoint reach: #inside. 0");
    assert_eq!(s.run(go), Run::Done(int(0)));
    assert_eq!(s.run(holder), Run::Done(int(400)));
    for &label in &labels {
        assert_eq!(s.chunks_of(label), (0, 0), "committed state");
    }
    assert_eq!(s.heap.open_attempt(), None);
    assert_eq!(s.heap.current_attempt(WorkerId(0)), None);
    assert_eq!(s.collect(), 0);
}

#[test]
fn an_abort_restores_nothing_into_a_value_the_attempt_completed_after_a_layer_wrote_it() {
    // ADR-020 B.2 as slice WS-K54 amends it: a layer writes the bytes of a String the attempt
    // allocated, which the attempt completes after the layer's merge, then fails. The layer's undo
    // entries for the String went with the merge — the attempt's discard takes the String away —,
    // so the rollback writes no byte of a completed value, which debug builds refuse (the panic's
    // message allocating inside the rollback's `NoAllocZone` made it an abort), with ASCII bytes
    // and with others alike; the handler answers.
    for (first, second) in [(195, 164), (97, 98)] {
        let mut s = Session::open(1);
        assert_eq!(
            s.int(&format!(
                "[ Transaction atomic: [ | t | t := String new: 2. \
                   Transaction atomicNested: [ t basicAt: 1 put: {first}. \
                     t basicAt: 2 put: {second} ]. \
                   t complete. Error signal: 'abort' ]. 0 ] \
                 on: Error do: [ :e | e return: 7 ]"
            )),
            7,
            "bytes {first} {second}"
        );
        assert_eq!(
            s.int(&format!(
                "Transaction atomic: [ | t | t := String new: 2. \
                   Transaction atomicNested: [ t basicAt: 1 put: {first}. \
                     t basicAt: 2 put: {second} ]. \
                   t complete. (t at: 1) codePoint ]"
            )),
            if first < 128 { first } else { 228 },
            "committed, bytes {first} {second}"
        );
        assert_eq!(s.collect(), 0, "nothing left for the collector to clear");
    }
}

#[test]
fn a_merge_keeps_the_undo_entries_of_older_objects_alone() {
    // ADR-020 B.2 as slice WS-K54 amends it: after a layer's merge the attempt's undo log holds
    // the layer's entry for an object older than the attempt and none for an object the attempt
    // allocated, which no store of the attempt itself would have logged either.
    let mut s = Session::open(1);
    let holder = s.admit(
        "| old | old := Array new: 2. \
         Transaction atomic: [ | mine | mine := Array new: 2. \
           Transaction atomicNested: [ mine at: 1 put: 3. old at: 1 put: 4 ]. \
           Checkpoint await: #merged. (mine at: 1) + (old at: 1) ]",
    );
    assert!(matches!(s.run(holder), Run::Deadlock(_)));
    let (id, entries) = s
        .sched
        .with_process(holder, |p| {
            p.attempt.as_ref().map(|a| {
                assert!(a.layers.is_empty(), "the layer merged");
                (a.id, a.undo.entries().to_vec())
            })
        })
        .flatten()
        .expect("parked inside its attempt");
    let labels: Vec<Option<AttemptId>> = entries
        .iter()
        .map(|entry| s.heap.attempt_of(entry.location.object()))
        .collect();
    assert!(!labels.contains(&Some(id)), "{labels:?}");
    assert!(
        labels.contains(&None),
        "the older Array's entry: {labels:?}"
    );
    let go = s.admit("Checkpoint reach: #merged. 0");
    assert_eq!(s.run(go), Run::Done(int(0)));
    assert_eq!(s.run(holder), Run::Done(int(7)));
}

#[test]
fn contexts_reified_inside_a_layer_for_its_enclosing_label_survive_a_collection_between() {
    // `Interpreter::alloc_in_enclosing_label` (ADR-020 B.2, ADR-019 C.3; slices WS-T3.1, WS-J3a):
    // a walk of the senders inside a layer reifies `atomicNested:`'s and `privateAtomicNested:`'s
    // activations, pushed under the attempt's label, into the attempt's chunks — the layer
    // detached for each allocation and attached again after it. Under collector stress every
    // allocation collects, so a collection falls between each detach and its re-attach: the kept
    // frames are emptied, and the layer, attached again, opens a fresh chunk for its next
    // allocation. With the layer merged, its allocations after each re-attach and the reified
    // contexts are whole after the commit, the transaction's own live and the layer's over (§28.1); with
    // the layer discarded, the activation that outlives
    // it reads its temporary again (`NestedTransactionTest`'s fixture); no collection clears a
    // reference into a discarded chunk.
    for stress in [false, true] {
        let mut s = Session::open(5);
        s.heap.set_gc_stress(stress);
        let before = s.heap.collections();
        let depth = s.int(
            "| r | r := Transaction atomic: [ | kept var depth var sum outer | \
               kept := OrderedCollection new. depth := 0. \
               Transaction atomicNested: [ | var context | context := thisContext. \
                 [ context isNil ] whileFalse: [ depth := depth + 1. \
                   kept add: (Array with: depth with: context). context := context sender ] ]. \
               RuntimeDiagnostics collectGarbage. \
               sum := 0. kept do: [ :a | sum := sum + (a at: 1) ]. \
               outer := kept detect: [ :a | (a at: 2) isLive and: [ (a at: 2) receiver == Transaction ] ] \
                 ifNone: [ nil ]. \
               (sum = (depth * (depth + 1) // 2) and: [ outer notNil ]) \
                 ifTrue: [ depth ] ifFalse: [ 0 ] ]. \
             r",
        );
        assert!(
            depth > 3,
            "stress {stress}: the walk passed the attempt's frames: {depth}"
        );
        assert_eq!(
            s.int(
                "| r | r := Transaction atomic: [ NestedTransactionTest new \
                   keepFrameAcrossALayerRunning: [ | var context var depth var junk | context := thisContext. \
                     depth := 0. [ context isNil ] whileFalse: [ depth := depth + 1. \
                       junk := Array with: depth with: context. context := context sender ]. \
                     depth ] ]. \
                 ((r at: 1) == #discarded and: [ (r at: 2) == #frame ]) ifTrue: [ 1 ] ifFalse: [ 0 ]"
            ),
            1,
            "stress {stress}"
        );
        if stress {
            assert!(
                s.heap.collections() > before + 100,
                "a collection at every allocation"
            );
        }
        s.heap.set_gc_stress(false);
        assert_eq!(s.collect(), 0, "stress {stress}");
        assert_eq!(s.heap.open_attempt(), None);
    }
}

#[test]
fn a_layers_discard_allocates_nothing_and_leaves_nothing_for_the_collector_to_clear() {
    // ADR-020 B.2 (§27.6.8, as ADR-019 B.7's rollback): a layer stores fresh objects into two
    // thousand slots of an Array the enclosing attempt allocated and of an older one, writes
    // shared cells, sets a process-local value, names the process and allocates, then fails; its
    // discard replays its undo segment and truncates its logs inside a `NoAllocZone` (the debug
    // guard panics on an allocation there), the enclosing attempt finds every slot at its value
    // at the layer's entry and the name as the layer gave it (§4.9), and commits, and no collection clears a reference into the layer's
    // discarded chunks. The same, smaller, under collector stress.
    for (stress, n) in [(false, 2000usize), (true, 120)] {
        let mut s = Session::open(3);
        s.heap.set_gc_stress(stress);
        assert_eq!(
            s.int(&format!(
                "| older cells local ok | older := Array new: {n}. \
                 cells := SharedStorage size: 16 initial: 0. local := ProcessLocal default: 0. \
                 ok := Transaction atomic: [ | fresh | fresh := Array new: {n}. \
                   1 to: 16 do: [ :i | cells at: i put: 1 ]. \
                   [ Transaction atomicNested: [ \
                       1 to: {n} do: [ :i | fresh at: i put: (Array with: i). older at: i put: (Array with: i) ]. \
                       1 to: 16 do: [ :i | cells at: i put: i + 100 ]. \
                       local value: 1. Processor activeProcess name: 'inside'. 1 / 0 ] ] \
                     on: ZeroDivide do: [ :e | nil ]. \
                   (fresh allSatisfy: [ :x | x isNil ]) and: [ (older allSatisfy: [ :x | x isNil ]) \
                     and: [ ((1 to: 16) allSatisfy: [ :i | (cells at: i) = 1 ]) \
                     and: [ local value = 0 and: [ Processor activeProcess name = 'inside' ] ] ] ] ]. \
                 (ok and: [ (1 to: 16) allSatisfy: [ :i | (cells at: i) = 1 ] ]) ifTrue: [ 1 ] ifFalse: [ 0 ]"
            )),
            1,
            "stress {stress}"
        );
        s.heap.set_gc_stress(false);
        assert_eq!(s.collect(), 0, "stress {stress}");
        assert_eq!(s.heap.open_attempt(), None);
    }
}

#[test]
fn a_retry_drops_the_open_layers_and_keeps_the_outer_reservation() {
    // ADR-020 F.5, B.2 (ADR-019 B.6): an internal retry with two layers open drops every frame
    // above the attempt's boundary, rolls the attempt back with its layers — their labels
    // detached and discarded, their reservations and spares gone with the record, nothing of the
    // process referring to them — and keeps `Process.reserved_failure`, the outer boundary's, which
    // the retry does not replace. Admitted, the next attempt enters the layers again and commits.
    let mut s = Session::open(1);
    let mut process = s.spawn(
        "Transaction atomic: [ Transaction atomicNested: [ Transaction atomicNested: [ \
           Checkpoint reach: #deep. (1 to: 50) collect: [ :i | Array new: 2 ]. 7 ] ] ]",
    );
    step_until(&mut s, &mut process, |p| {
        p.attempt.as_ref().is_some_and(|a| a.layers.len() == 2)
    });
    let outer = process.reserved_failure;
    assert!(outer.is_reference(), "the entry reserved");
    let attempt = process.attempt.as_ref().expect("inside its attempt");
    let labels: Vec<AttemptId> = std::iter::once(attempt.id)
        .chain(attempt.layers.iter().map(|l| l.label))
        .collect();
    let layer_reservations: Vec<Oop> = attempt.layers.iter().map(|l| l.reserved).collect();
    assert!(
        layer_reservations
            .iter()
            .all(|r| r.is_reference() && *r != outer)
    );
    // ADR-020 F.5 (slice WS-X2.1): the outer boundary's reservation lies outside any attempt, each
    // layer's in its enclosing label's chunks, which the retry's rollback discards with it.
    assert_eq!(s.heap.attempt_of(outer), None, "outside any attempt");
    for (k, &reservation) in layer_reservations.iter().enumerate() {
        assert_eq!(s.heap.attempt_of(reservation), Some(labels[k]));
    }
    let boundary = process.live_index(attempt.boundary).expect("the boundary");
    assert_eq!(
        s.interp
            .retry_attempt(&mut s.heap, &mut process, RetryWait::None),
        Step::ModeSwitch
    );
    assert_eq!(
        process.frames.len(),
        boundary + 1,
        "nothing above the boundary"
    );
    assert!(process.attempt.is_none() && process.txn.is_none());
    assert_eq!(process.epoch, 0);
    assert_eq!(process.reserved_failure, outer, "the outer boundary's own");
    for &label in &labels {
        assert_eq!(s.chunks_of(label).0, 0, "no undecided chunk of {label:?}");
    }
    let mut roots = Vec::new();
    Roots::trace(&mut process, mt_heap::Visit::Read, &mut |o| roots.push(*o));
    assert!(
        layer_reservations.iter().all(|r| !roots.contains(r)),
        "no root keeps a dropped layer's reservation"
    );
    let pid = s.admit_process(process);
    assert_eq!(s.run(pid), Run::Done(int(7)));
    assert_eq!(
        s.int("RuntimeDiagnostics checkpointTrace count: [ :e | e == #nestedEntered ]"),
        4,
        "the layers entered again"
    );
    assert_eq!(s.heap.open_attempt(), None);
    assert_eq!(s.collect(), 0);
}

#[test]
fn a_layers_unspent_reservation_is_the_next_layers() {
    // ADR-020 F.5: an outermost layer's unspent reservation becomes the attempt's spare at its
    // merge and the reservation of the next layer it enters, so the steady state allocates
    // nothing at a layer's entry; a layer whose failure is reconstructed without exhaustion
    // leaves its reservation unspent too.
    let mut s = Session::open(1);
    let holder = s.admit(
        "Transaction atomic: [ \
           Transaction atomicNested: [ Checkpoint await: #first. 1 ]. \
           [ Transaction atomicNested: [ Checkpoint await: #second. 1 / 0 ] ] \
             on: ZeroDivide do: [ :e | nil ]. \
           Transaction atomicNested: [ Checkpoint await: #third. 3 ] ]",
    );
    let mut reservations = Vec::new();
    for name in ["first", "second", "third"] {
        assert!(matches!(s.run(holder), Run::Deadlock(_)), "{name}");
        let (labels, reserved) = labels_of(&s, holder);
        assert_eq!((labels.len(), reserved.len()), (2, 1), "{name}");
        let spare = s
            .sched
            .with_process(holder, |p| p.attempt.as_ref().map(|a| a.nested_spare))
            .flatten()
            .expect("inside");
        assert!(spare.is_null(), "the spare is the layer's now ({name})");
        // Compared by identity hash, which a collection leaves as it was.
        reservations.push(s.heap.ident_hash(reserved[0]));
        let go = s.admit(&format!("Checkpoint reach: #{name}. 0"));
        assert_eq!(s.run(go), Run::Done(int(0)));
    }
    assert_eq!(s.run(holder), Run::Done(int(3)));
    assert!(
        reservations.windows(2).all(|w| w[0] == w[1]),
        "one reservation for the three layers: {reservations:?}"
    );
    assert_eq!(s.collect(), 0);
}

/// The fatal end of `fatal_end_rolls_back` inside layers, one merged and two open (ADR-020 B.2,
/// F.5; ADR-019 B.7).
fn fatal_end_inside_a_layer_rolls_back(s: &mut Session) {
    let pid = s.admit(
        "| arr | arr := (1 to: 64) collect: [ :i | Array new: 2 ]. \
         Transaction atomic: [ arr at: 1 put: (Array new: 3). \
           Transaction atomicNested: [ arr at: 2 put: (Array new: 3) ]. \
           Transaction atomicNested: [ arr at: 3 put: (Array new: 3). \
             Transaction atomicNested: [ (1 to: 300) collect: [ :i | Array new: 2 ]. \
               Array new: (1 bitShift: 41) ] ] ]",
    );
    match s.run(pid) {
        Run::Error(_) => {}
        other => panic!("{other:?}\n{}", s.transcript.lock().unwrap()),
    }
    assert_eq!(
        s.heap.open_attempt(),
        None,
        "no attempt and no layer outlives its process"
    );
    let undecided = s
        .heap
        .chunks()
        .iter()
        .filter(|c| c.attempt.is_some() && !c.discarded)
        .count();
    assert_eq!(
        undecided, 0,
        "every chunk of the attempt and its layers was discarded"
    );
    assert_eq!(s.collect(), 0);
}

#[test]
fn a_fatal_end_inside_a_layer_is_rolled_back_under_both_executors() {
    // ADR-020 B.2, F.5 (ADR-019 B.7): a process that ends fatally inside layers is rolled back
    // by its settlement with them — under the reference executor and a four-worker parallel one.
    let mut s = Session::open(1);
    fatal_end_inside_a_layer_rolls_back(&mut s);
    let (mut s, pool) = open_parallel(4);
    fatal_end_inside_a_layer_rolls_back(&mut s);
    drop(pool);
}

#[test]
fn layers_migrate_between_workers_with_their_chunks() {
    layers_across_workers(None);
}

#[test]
fn layers_migrate_between_workers_under_collector_stress() {
    layers_across_workers(Some(7));
}

/// ADR-020 B.2 and ADR-019 B.8 under the parallel executor: eight processes run transactions
/// whose layers allocate and yield round after round — any worker may take a yielding process —,
/// every third layer is discarded and every other transaction aborts; each process attaches its
/// attempt's label and its open layers' in order wherever it runs, so the committed objects are
/// whole, no chunk stays undecided and the final collection clears no reference into a discarded
/// chunk.
fn layers_across_workers(stress: Option<u32>) {
    let (mut s, pool) = open_parallel(4);
    if let Some(every) = stress {
        s.heap.set_gc_stress_every(every);
    }
    let pids: Vec<(Pid, bool)> = (0..8)
        .map(|k| {
            let aborts = k % 2 == 1;
            let source = format!(
                "[ | kept | kept := Transaction atomic: [ | k | k := OrderedCollection new. \
                   1 to: 12 do: [ :i | \
                     [ Transaction atomicNested: [ \
                         Transaction atomicNested: [ k add: ((1 to: 16) collect: [ :j | i ]). Processor yield ]. \
                         Processor yield. i \\\\ 3 = 0 ifTrue: [ 1 / 0 ] ] ] \
                       on: ZeroDivide do: [ :e | nil ]. \
                     Processor yield ]. \
                   {abort} k ]. \
                   kept inject: 0 into: [ :sum :each | sum + (each inject: 0 into: [ :a :b | a + b ]) ] ] \
                 on: Error do: [ :e | -1 ]",
                abort = if aborts { "Error signal: 'abort'." } else { "" }
            );
            (s.admit(&source), aborts)
        })
        .collect();
    for (pid, aborts) in pids {
        let expected = if aborts { -1 } else { 16 * 48 };
        let run = s.run(pid);
        assert_eq!(
            run,
            Run::Done(Oop::small_integer(expected).unwrap()),
            "{pid:?}\n{}",
            s.transcript.lock().unwrap()
        );
    }
    s.heap.set_gc_stress_every(0);
    drop(pool);
    assert_eq!(s.heap.open_attempt(), None);
    assert_eq!(s.collect(), 0);
}

// -------------------------------------------------------------------------------------------------
// Failure across child boundaries (ADR-020 F.2, F.5, G.4; slice WS-X2.1)
// -------------------------------------------------------------------------------------------------

/// The objects of class `class` the stack of `pid`, parked, refers to — its operand stack and the
/// slots of its frames' reified contexts, where a handler's signal moved the temporaries.
fn on_the_stack_of(s: &Session, pid: Pid, class: &str) -> Vec<Oop> {
    let (stack, contexts) = s
        .sched
        .with_process(pid, |p| {
            let contexts: Vec<Oop> = p
                .frames
                .iter()
                .filter(|f| f.is_materialised())
                .map(|f| f.context)
                .collect();
            (p.stack.clone(), contexts)
        })
        .expect("a parked process");
    let mut found: Vec<Oop> = stack
        .into_iter()
        .chain(
            contexts
                .into_iter()
                .flat_map(|c| (0..s.heap.len(c)).map(move |i| (c, i)))
                .map(|(c, i)| s.heap.slot(c, i)),
        )
        .filter(|o| o.is_reference() && s.interp.class_name_of(&s.heap, *o) == class)
        .collect();
    found.sort_unstable_by_key(|o| o.raw());
    found.dedup();
    found
}

/// The labels of the chunks that are neither committed state nor discarded.
fn undecided_labels(s: &Session) -> Vec<AttemptId> {
    let mut labels: Vec<AttemptId> = s
        .heap
        .chunks()
        .iter()
        .filter(|c| !c.discarded)
        .filter_map(|c| c.attempt)
        .collect();
    labels.sort_unstable_by_key(|l| l.0);
    labels.dedup();
    labels
}

#[test]
fn a_layers_failure_lands_in_the_enclosing_layers_chunks() {
    // ADR-020 F.2, F.5, G.4 (§19.9): inside two layers the inner one fails with an exception
    // without a schema; its description, encoded once the inner layer's label is detached, and the
    // descriptive TransactionFailure built after its discard both lie in the outer layer's chunks
    // — the enclosing attempt's, not committed state and not the discarded layer's —, so they live
    // and die with the outer layer. Released, the outer layer merges, the transaction commits, and
    // the next collection clears nothing.
    let mut s = Session::open(1);
    let holder = s.admit(
        "Transaction atomic: [ Transaction atomicNested: [ | delivered | \
           delivered := [ Transaction atomicNested: [ TransactionSchemalessErrorFixture new signal: 'inner' ] ] \
             on: TransactionFailure do: [ :e | e return: e ]. \
           Checkpoint await: #held. \
           delivered description isNil ifTrue: [ 0 ] ifFalse: [ 1 ] ] ]",
    );
    assert!(matches!(s.run(holder), Run::Deadlock(_)));
    let (labels, _) = labels_of(&s, holder);
    assert_eq!(labels.len(), 2, "the attempt and the outer layer");
    let delivered = on_the_stack_of(&s, holder, "TransactionFailure");
    assert_eq!(delivered.len(), 1, "the reconstruction on the stack");
    let description = s.heap.slot(
        delivered[0],
        mt_core::layout::transaction_failure::DESCRIPTION,
    );
    assert!(description.is_reference(), "a descriptive delivery");
    assert_eq!(s.heap.attempt_of(delivered[0]), Some(labels[1]));
    assert_eq!(s.heap.attempt_of(description), Some(labels[1]));
    let go = s.admit("Checkpoint reach: #held. 0");
    assert_eq!(s.run(go), Run::Done(int(0)));
    assert_eq!(s.run(holder), Run::Done(int(1)));
    assert_eq!(s.heap.open_attempt(), None);
    assert_eq!(s.collect(), 0);
}

#[test]
fn a_members_description_is_relabelled_into_the_parent_at_its_establishment() {
    // ADR-020 F.2 (§19.9; slice WS-X2.1): a member of a transaction-compatible collection fails;
    // its description, encoded under a report label of its own, is relabelled into the parent's
    // label when its failure is established, so once the parent holds the CollectionFailure's
    // description it lies in the parent attempt's chunks and no other label keeps an undecided
    // chunk: the member's own label went with its discard. The parent's commit makes it committed
    // state; an abort after the same failure discards it, leaving no undecided chunk either.
    let mut s = Session::open(1);
    let holder = s.admit(
        "Transaction atomic: [ | description | \
           description := [ #(1 2) parallelCollect: [ :i | i = 2 ifTrue: [ Error signal: 'two' ]. i ]. nil ] \
             on: CollectionFailure do: [ :f | f return: (f failures at: 1) ]. \
           Checkpoint await: #held. \
           description messageText size ]",
    );
    assert!(matches!(s.run(holder), Run::Deadlock(_)));
    let parent = s.attempt_of(holder).expect("parked inside its attempt");
    let descriptions = on_the_stack_of(&s, holder, "FailureDescription");
    assert_eq!(
        descriptions.len(),
        1,
        "the description on the parent's stack"
    );
    assert_eq!(s.heap.attempt_of(descriptions[0]), Some(parent));
    assert_eq!(undecided_labels(&s), vec![parent], "no report label left");
    let go = s.admit("Checkpoint reach: #held. 0");
    assert_eq!(s.run(go), Run::Done(int(0)));
    assert_eq!(s.run(holder), Run::Done(int(3)));
    assert_eq!(s.heap.open_attempt(), None);
    assert_eq!(s.collect(), 0);
    assert_eq!(
        s.int(
            "[ Transaction atomic: [ \
               [ #(1 2) parallelCollect: [ :i | i = 1 ifTrue: [ Error signal: 'one' ]. i ] ] \
                 on: CollectionFailure do: [ :f | f return: nil ]. \
               1 / 0 ] ] on: ZeroDivide do: [ :e | 7 ]"
        ),
        7
    );
    assert_eq!(
        s.heap.open_attempt(),
        None,
        "the abort left no report label"
    );
    assert_eq!(s.collect(), 0);
}

#[test]
fn an_outer_witness_exhaustion_delivers_the_reservation_armed_at_its_delivery() {
    // ADR-020 F.6, F.5 (slice WS-X2.1): an outer attempt whose read set cannot grow aborts without
    // retrying (`retry_attempt_for` with `Conflict::Exhausted`, as a read or a fold that meets it
    // answers), and its boundary delivers the transaction's reservation — the one its entry
    // allocated outside any attempt — armed only now: no exception crossed, so its tag and message
    // text are `#ResourceExhausted`, its origin `#error`, its reason `#applicationExhaustion`, and
    // it carries no description. The owned write is rolled back, the attempt never retried, and
    // the reservation is spent.
    let mut s = Session::open(1);
    let mut process = s.spawn(
        "| owned | owned := Array with: #entry. \
         { [ Transaction atomic: [ owned at: 1 put: #tentative. 7 ] ] \
             on: TransactionFailure \
             do: [ :e | e return: { e reason. e tag. e origin. e messageText. e description isNil } ]. \
           owned at: 1. \
           RuntimeDiagnostics checkpointTrace count: [ :x | x == #atomicRetrying ] }",
    );
    step_until(&mut s, &mut process, |p| {
        p.attempt.as_ref().is_some_and(|a| !a.undo.is_empty())
    });
    let reserved = process.reserved_failure;
    assert!(reserved.is_reference(), "the entry reserved");
    assert_eq!(s.heap.attempt_of(reserved), None, "outside any attempt");
    let nil = s.interp.nil();
    for slot in [
        mt_core::layout::transaction_failure::TAG,
        mt_core::layout::transaction_failure::ORIGIN,
    ] {
        assert_eq!(s.heap.slot(reserved, slot), nil, "unarmed before");
    }
    let _ = s.interp.retry_attempt_for(
        &mut s.heap,
        &mut process,
        RetryWait::None,
        Some(mt_authority::tm::Conflict::Exhausted),
    );
    assert!(process.attempt.is_none(), "aborted");
    assert!(process.reserved_failure.is_null(), "the reservation spent");
    // Slice WS-E11: the session's totals count one abort by a witness exhaustion, no retry.
    let totals = s.interp.world.tx_counters().snapshot();
    let field = |name: &str| {
        mt_interp::transactions::TxCounters::FIELDS
            .iter()
            .position(|f| *f == name)
            .unwrap()
    };
    assert_eq!(totals[field("abortsByExhaustion")], 1);
    assert_eq!(totals[field("aborts")], 1);
    assert_eq!(totals[field("retries")], 0);
    let pid = s.admit_process(process);
    let answer = match s.run(pid) {
        Run::Done(answer) => answer,
        other => panic!("{other:?}\n{}", s.transcript.lock().unwrap()),
    };
    let text = |s: &Session, oop: Oop| String::from_utf8_lossy(s.heap.bytes(oop)).into_owned();
    let delivered = s.heap.slot(answer, 0);
    assert_eq!(text(&s, s.heap.slot(delivered, 0)), "applicationExhaustion");
    assert_eq!(text(&s, s.heap.slot(delivered, 1)), "ResourceExhausted");
    assert_eq!(text(&s, s.heap.slot(delivered, 2)), "error");
    assert_eq!(text(&s, s.heap.slot(delivered, 3)), "ResourceExhausted");
    assert_eq!(s.heap.slot(delivered, 4), s.interp.true_object());
    assert_eq!(text(&s, s.heap.slot(answer, 1)), "entry", "rolled back");
    assert_eq!(s.heap.slot(answer, 2), int(0), "never retried");
    assert_eq!(s.heap.open_attempt(), None);
    assert_eq!(s.collect(), 0);
}

#[test]
fn a_witness_exhaustion_after_a_layers_failure_ends_no_cancellation() {
    // ADR-020 E.5 as amended, F.6 (slice NF1): a layer accepts a cancellation, its cleanup fails,
    // and a cleanup of the transaction runs for the layer's failure; there the read set cannot grow.
    // The exhaustion takes that failure's place and not the transfer's: no handler is asked, and the
    // process ends as the exhaustion's failure. Without the cancellation the handler outside is.
    for cancelled in [true, false] {
        let mut s = Session::open(1);
        let mut process = s.spawn(
            "| owned | owned := Array with: #entry. \
             [ Transaction atomic: [ \
                 [ [ Transaction atomicNested: [ \
                     [ (owned at: 1) == #entry ifTrue: [ Processor checkCancellation ] ] \
                         ensure: [ Error signal ] ] ] \
                     ensure: [ owned at: 1 put: #tentative. 7 ] ] \
                     on: Error do: [ :e | e return: nil ] ] ] \
                 on: TransactionFailure do: [ :e | e return: 5 ]",
        );
        step_until(&mut s, &mut process, |p| {
            p.attempt.as_ref().is_some_and(|a| !a.layers.is_empty()) && pending_cleanups(p) == 2
        });
        if cancelled {
            process.cancel.request();
        }
        step_until(&mut s, &mut process, |p| {
            p.attempt
                .as_ref()
                .is_some_and(|a| a.layers.is_empty() && !a.undo.is_empty())
        });
        assert!(!process.cancel.is_requested(), "accepted in the layer");
        assert_eq!(process.cancel.is_under_way(), cancelled);
        let _ = s.interp.retry_attempt_for(
            &mut s.heap,
            &mut process,
            RetryWait::None,
            Some(mt_authority::tm::Conflict::Exhausted),
        );
        assert!(process.attempt.is_none(), "aborted");
        assert!(!process.cancel.is_requested(), "never recorded again");
        assert_eq!(process.cancel.is_under_way(), cancelled);
        let pid = s.admit_process(process);
        let end = s.run(pid);
        if cancelled {
            assert!(
                matches!(end, Run::Terminated(Termination::Unhandled(_))),
                "{end:?}"
            );
        } else {
            assert_eq!(end, Run::Done(int(5)));
        }
    }
}

#[test]
fn an_invalidated_failures_report_label_is_discarded_with_its_contribution() {
    // ADR-020 F.2, E.1 (slice WS-X2.1): a member reads a cell and fails; before its establishment
    // an ordinary write changes the cell, so the owner finds the member's read stale and discards
    // its contribution — the report label its failure was encoded under with it — and the member
    // re-executes, reads the new value and fails again, now established. Whether the transaction
    // commits or aborts afterwards, no label keeps an undecided chunk: neither the first
    // execution's labels nor its report label leaked.
    for abort in [false, true] {
        let mut s = Session::open(1);
        assert_eq!(
            s.int("Smalltalk at: #X21Cell put: (SharedStorage size: 1 initial: 0). 0"),
            0
        );
        let holder = s.admit(&format!(
            "[ Transaction atomic: [ | seen | \
               seen := [ #(1) parallelCollect: [ :i | | v | v := X21Cell at: 1. \
                     (RuntimeDiagnostics checkpointTrace includes: #x21Read) \
                       ifFalse: [ Checkpoint await: #x21Read ]. \
                     Error signal: 'saw ' , v printString ]. 0 ] \
                 on: CollectionFailure \
                 do: [ :f | f return: ((f failures at: 1) messageText = 'saw 5' ifTrue: [ 1 ] ifFalse: [ 2 ]) ]. \
               {abort} seen ] ] on: ZeroDivide do: [ :e | -1 ]",
            abort = if abort { "1 / 0." } else { "" }
        ));
        assert!(matches!(s.run(holder), Run::Deadlock(_)), "abort {abort}");
        let go = s.admit("X21Cell at: 1 put: 5. Checkpoint reach: #x21Read. 0");
        assert_eq!(s.run(go), Run::Done(int(0)));
        assert_eq!(
            s.run(holder),
            Run::Done(int(if abort { -1 } else { 1 })),
            "abort {abort}\n{}",
            s.transcript.lock().unwrap()
        );
        assert!(
            s.int("RuntimeDiagnostics checkpointTrace count: [ :e | e == #childInvalidated ]") >= 1,
            "the first execution was invalidated (abort {abort})"
        );
        assert_eq!(s.heap.open_attempt(), None, "abort {abort}");
        assert!(undecided_labels(&s).is_empty(), "abort {abort}");
        assert_eq!(s.collect(), 0);
    }
}

/// Slice WS-K29 (the review's m1; ADR-011 A.1, B.4; ADR-020 D.1, E.5): the owner `k29f` of a
/// transactional operation holds at its second arrival at `#scopeJoinParked` (it has established
/// its member and waits for it to settle) behind `#k29Late`, its member settles, and it is
/// cancelled there. Its join step accepts the cancellation and, the operation settled, goes on
/// without arriving at the checkpoint again; its `ensure:` block then awaits `#k29After`. The hold
/// list no longer names it: before the fix the deadlock report read "parked at #scopeJoinParked
/// waiting for #k29Late". Seeds 1 to 4.
#[test]
fn a_family_join_hold_ended_by_the_owners_cancellation_leaves_the_hold_list() {
    for seed in 1..=4 {
        let mut s = Session::open(seed);
        assert_eq!(
            s.int("Smalltalk at: #K29Log put: (SharedStorage size: 4 initial: 0). 0"),
            0
        );
        assert_eq!(
            s.int(
                "| script | script := ScheduleScript named: #k29j. \
                 script checkpoint: #scopeJoinParked for: 'k29f' occurrence: 2. \
                 script checkpoint: #k29Late. \
                 script order: #k29Late before: #scopeJoinParked. script install. 0"
            ),
            0
        );
        let owner = s.int(
            "| t pid var n | t := Task execute: [ Processor activeProcess name: 'k29f'. \
                [ Transaction atomic: [ #(0) parallelCollect: [ :i | \
                    Processor activeProcess name: 'k29m'. i ] ] ] \
                  ensure: [ K29Log at: 1 put: 1. Checkpoint await: #k29After ] ]. \
             K29Log at: 3 put: t observation. K29Log at: 4 put: t cancellation. n := 0. \
             [ ((RuntimeDiagnostics processes anySatisfy: [ :row | (row at: 2) = 'k29f' \
                 and: [ (row at: 4) == #waiting and: [ (row at: 5) == #checkpoint ] ] ]) \
               and: [ (RuntimeDiagnostics processes anySatisfy: [ :row | \
                 (row at: 2) = 'k29m' ]) not ]) not and: [ (n := n + 1) < 1000 ] ] \
               whileTrue: [ Processor yield ]. \
             pid := (RuntimeDiagnostics processes detect: [ :row | (row at: 2) = 'k29f' ]) at: 1. \
             (K29Log at: 4) cancel. n := 0. \
             [ (K29Log at: 1) = 0 and: [ (n := n + 1) < 1000 ] ] whileTrue: [ Processor yield ]. \
             5 timesRepeat: [ Processor yield ]. pid",
        );
        let owner = Pid(u64::try_from(owner).expect("the owner's pid"));
        let report = s.sched.deadlock_report().expect("the owner waits for ever");
        assert!(
            report.starts_with(&format!(
                "deadlock: process {} awaiting #k29After; script #k29j remaining #k29Late",
                owner.0
            )),
            "seed {seed}: {report}"
        );
        assert!(!s.sched.holds_at_checkpoint(owner, mt_core::CheckpointId(0)));
        assert_eq!(
            s.int(
                "Checkpoint reach: #k29Late. Checkpoint reach: #k29After. \
                 [ (K29Log at: 3) isPending ] whileTrue: [ Processor yield ]. \
                 (ScheduleScript named: #k29j) uninstall ifTrue: [ 1 ] ifFalse: [ 0 ]"
            ),
            1
        );
    }
}

#[test]
fn written_objects_answers_the_logs_targets_each_once_and_no_runtime_storage() {
    // ADR-T01 F row H2 (TESSERA's decision T11; slice tessera-hood-tx-float): inside an
    // attempt `Transaction writtenObjects` answers the undo log's targets in the order of their
    // first write, then the redo buffer's — two owned Arrays, one written twice, then a shared
    // region's object written twice —, and leaves out the SharedStorage cell's storage object
    // (tag 0, §4.14.1), the defining Context of the outer temporary `t` (tag 0, ADR-019 C.3) and
    // the Array the attempt allocated (C.2); outside the attempt it answers an empty Array.
    // Under collector stress the objects move between the reading of the logs and the Array's
    // allocation, which the scratch holder roots.
    for stress in [false, true] {
        let mut s = Session::open(5);
        s.heap.set_gc_stress(stress);
        assert_eq!(
            s.int(
                "| a b var t storage region shared written outside | \
                 a := Array new: 2. b := Array new: 2. t := 0. \
                 storage := SharedStorage size: 1 initial: 0. \
                 region := SharedRegion create. \
                 shared := region allocateDuring: [ Array new: 2 ]. \
                 written := Transaction atomic: [ | fresh | \
                    shared at: 1 put: 1. b at: 1 put: 1. storage at: 1 put: 1. a at: 1 put: 1. \
                    b at: 2 put: 2. t := 5. fresh := Array new: 1. fresh at: 1 put: a. \
                    shared at: 2 put: 2. Transaction writtenObjects ]. \
                 outside := Transaction writtenObjects. \
                 ((written size = 3 and: [ (written at: 1) == b and: [ (written at: 2) == a \
                    and: [ (written at: 3) == shared ] ] ]) \
                  and: [ outside isEmpty and: [ (outside isKindOf: Array) \
                    and: [ t = 5 and: [ (storage at: 1) = 1 ] ] ] ]) \
                   ifTrue: [ 1 ] ifFalse: [ written size negated - 10 ]"
            ),
            1,
            "stress {stress}\n{}",
            s.transcript.lock().unwrap()
        );
        s.heap.set_gc_stress(false);
        assert_eq!(s.collect(), 0, "stress {stress}");
        assert_eq!(s.heap.open_attempt(), None);
    }
}

// -------------------------------------------------------------------------------------------------
// The owned reads of an attempt (ADR-019 B.3 and C.12 as amended for ADR-T01 H14; TESSERA's slice
// tessera-hood-readset)
// -------------------------------------------------------------------------------------------------

/// The doit of [`read_objects_answers_each_owned_object_read_once_and_nothing_else`]: answers 1
/// when the recording attempt's answer is exactly `{ b. a. words }` and the primitives do nothing
/// outside the attempt, a negative count otherwise.
const OWNED_READS: &str = "| a b c words t storage region shared literal read outside | \
     a := Array new: 2. b := ByteBuffer new: 2. c := Array new: 1. t := 3. \
     words := TransactionReadObjectsWords new: 2. \
     storage := SharedStorage size: 1 initial: 0. region := SharedRegion create. \
     shared := region allocateDuring: [ Array new: 2 ]. literal := #(1 2). \
     read := Transaction atomic: [ | fresh | \
        a at: 1. Transaction recordReads. \
        b at: 1. a at: 2. t + 1. storage at: 1. shared at: 1. literal at: 1. \
        fresh := Array new: 1. fresh at: 1. b at: 2. c at: 1 put: 0. a at: 1. \
        words basicAt: 2. a size. c class. \
        Transaction readObjects ]. \
     outside := Transaction recordReads. \
     ((read size = 3 and: [ (read at: 1) == b and: [ (read at: 2) == a \
        and: [ (read at: 3) == words ] ] ]) \
      and: [ outside isNil and: [ Transaction readObjects isEmpty ] ]) \
       ifTrue: [ 1 ] ifFalse: [ read size negated - 10 ]";

#[test]
fn read_objects_answers_each_owned_object_read_once_and_nothing_else() {
    // ADR-T01 F row H14 (ADR-019 C.12 as amended; slice tessera-hood-readset): from
    // `Transaction recordReads` on, the attempt records the owned objects its code reads — a
    // ByteBuffer's bytes, an Array's slots, a word object's words —, each once at its first read
    // (`a`, read before the recording, is answered at its read after it); not the outer
    // temporary's defining Context (tag 0, a runtime read), the SharedStorage cell, the shared
    // region's object (shared locations, the TL2 read set's), the read-only literal (tag 1), the
    // Array the attempt allocated, the Array only stored into (`c`), nor a size or a class (the
    // header). Outside the attempt `recordReads` answers nil and `readObjects` an empty Array.
    // Under collector stress every allocation moves the objects between the reads.
    for stress in [false, true] {
        let mut s = Session::open(5);
        s.heap.set_gc_stress(stress);
        assert_eq!(
            s.int(OWNED_READS),
            1,
            "stress {stress}\n{}",
            s.transcript.lock().unwrap()
        );
        s.heap.set_gc_stress(false);
        assert_eq!(s.collect(), 0, "stress {stress}");
        assert_eq!(s.heap.open_attempt(), None);
    }
}

#[test]
fn the_owned_reads_survive_moving_collections_and_hold_twenty_thousand_objects() {
    // ADR-T01 F row H14 (slice tessera-hood-readset): the record keys its index by identity
    // hashes, so the collections that collector stress forces every third allocation — each
    // read is followed by an allocation — move the recorded objects between reads without a
    // duplicate or a loss, and the answer names them where they are now; without stress, 20 000
    // distinct objects read twice — twice TESSERA's dependency bound — are all answered once,
    // in order.
    for (stress, n) in [(true, 100), (false, 20_000)] {
        let mut s = Session::open(7);
        if stress {
            s.heap.set_gc_stress_every(3);
        }
        let doit = format!(
            "| objects read var same | objects := Array new: {n}. \
             1 to: {n} do: [ :i | objects at: i put: (Array new: 1) ]. \
             read := Transaction atomic: [ Transaction recordReads. \
                1 to: 2 do: [ :round | objects do: [ :each | each at: 1. Array new: 1 ] ]. \
                Transaction readObjects ]. \
             same := read size = ({n} + 1) and: [ (read at: 1) == objects ]. \
             same ifTrue: [ 1 to: {n} do: [ :i | \
                (read at: i + 1) == (objects at: i) ifFalse: [ same := false ] ] ]. \
             same ifTrue: [ 1 ] ifFalse: [ read size negated - 10 ]"
        );
        assert_eq!(
            s.int(&doit),
            1,
            "stress {stress}, {n} objects\n{}",
            s.transcript.lock().unwrap()
        );
        s.heap.set_gc_stress(false);
        assert_eq!(s.collect(), 0, "stress {stress}");
        assert_eq!(s.heap.open_attempt(), None);
    }
}

#[test]
fn a_retry_starts_without_recording_and_an_abort_drops_the_record() {
    // ADR-T01 F row H14 (ADR-019 B.3, B.6 as amended; slice tessera-hood-readset): the owned
    // reads live in the attempt's record, so a retry's rollback drops them with it — the next
    // attempt begins neither recording nor holding an object — and the retried block records
    // again because it asks again; an abort drops them too, and the next transaction records
    // nothing unless it asks.
    let mut s = Session::open(1);
    let mut process = s.spawn(
        "| a b | a := Array new: 1. b := Array new: 1. \
         Transaction atomic: [ Transaction recordReads. a at: 1. \
            Checkpoint reach: #read. b at: 1. Transaction readObjects size ]",
    );
    step_until(&mut s, &mut process, |p| {
        p.attempt.as_ref().is_some_and(|a| a.owned_reads.len() == 1)
    });
    assert!(process.attempt.as_ref().unwrap().owned_reads.recording());
    assert_eq!(
        s.interp
            .retry_attempt(&mut s.heap, &mut process, RetryWait::None),
        Step::ModeSwitch
    );
    assert!(
        process.attempt.is_none(),
        "the record went with the rollback"
    );
    step_until(&mut s, &mut process, |p| p.txn.is_some());
    let next = process.attempt.as_ref().expect("the next attempt");
    assert!(
        !next.owned_reads.recording() && next.owned_reads.is_empty(),
        "a retry starts without recording"
    );
    let pid = s.admit_process(process);
    assert_eq!(s.run(pid), Run::Done(int(2)), "recorded again: a and b");
    assert_eq!(
        s.int(
            "| a b | a := Array new: 1. b := Array new: 1. \
             [ Transaction atomic: [ Transaction recordReads. a at: 1. 1 / 0 ] ] \
               on: ZeroDivide do: [ :e | e return: 0 ]. \
             Transaction atomic: [ b at: 1. Transaction readObjects size ]"
        ),
        0,
        "the abort dropped the record"
    );
    assert_eq!(s.heap.open_attempt(), None);
    assert_eq!(s.collect(), 0);
}

#[test]
fn recording_reads_refuses_the_families_and_answers_alike_under_the_parallel_executor() {
    // ADR-T01 F row H14 (ADR-019 C.12 as amended; slice tessera-hood-readset): under four
    // workers the doit of the first test answers the same; while recording, a
    // transaction-compatible collection and reduction are refused with `TransactionEffectError`
    // before effect — a member's reads would not reach the record —, before `recordReads` the
    // same transaction runs them, and `recordReads` inside a member is refused too.
    let (mut s, pool) = open_parallel(4);
    let families = "| cell answer | cell := SharedStorage size: 1 initial: 0. \
         answer := Transaction atomic: [ | before refused inside | \
            before := #(1 2 3) parallelReduce: [ :a :b | a + b ] initial: 0. \
            inside := #(1 2) parallelCollect: [ :x | \
              [ Transaction recordReads. x ] on: TransactionEffectError do: [ :e | e return: 0 ] ]. \
            Transaction recordReads. \
            refused := ([ #(1 2) parallelCollect: [ :x | cell at: 1 put: x. x ] ] \
                on: TransactionEffectError do: [ :e | e return: 100 ]) \
              + ([ #(1 2 3) parallelReduce: [ :a :b | cell at: 1 put: a. a + b ] initial: 0 ] \
                on: TransactionEffectError do: [ :e | e return: 1000 ]). \
            before + refused + (inside at: 1) + (inside at: 2) + (cell at: 1) ]. \
         answer";
    for (doit, want) in [(OWNED_READS, 1), (families, 6 + 1100)] {
        let pid = s.admit(doit);
        assert_eq!(
            s.run(pid),
            Run::Done(int(want)),
            "{doit}\n{}",
            s.transcript.lock().unwrap()
        );
    }
    assert_eq!(s.heap.open_attempt(), None);
    drop(pool);
}

// -------------------------------------------------------------------------------------------------
// A step limit inside an attempt (ADR-019 B.12 as amended for ADR-T01 H3; TESSERA's slice
// tessera-hood-steplimit)
// -------------------------------------------------------------------------------------------------

/// The text of a Symbol or String `oop`.
fn text_of(s: &Session, oop: Oop) -> String {
    String::from_utf8_lossy(s.heap.bytes(oop)).into_owned()
}

/// What a test sees of a process before one call of `Interpreter::run_for`.
#[derive(Clone, Copy, Debug)]
struct Before {
    /// `Process.steps`.
    steps: u64,
    /// The step limit in force (`Process::step_limit`), if any.
    limit: Option<u64>,
    /// Whether the process ran inside an attempt.
    attempt: bool,
}

/// Drives `process`, created by `Session::spawn` and outside the scheduler, through
/// `Interpreter::run_for` with the budgets `quantum` draws, until it finishes, and answers its
/// value; `each` sees the process before each call, the budget, the call's step and the process
/// after it. Nothing else runs meanwhile.
fn run_for_quanta(
    s: &mut Session,
    process: &mut Process,
    mut quantum: impl FnMut() -> u32,
    mut each: impl FnMut(Before, u32, &Step, &Process),
) -> Oop {
    for _ in 0..10_000_000 {
        let before = Before {
            steps: process.steps,
            limit: process.step_limit(),
            attempt: process.attempt.is_some(),
        };
        let budget = quantum();
        let step = s.interp.run_for(&mut s.heap, process, budget);
        each(before, budget, &step, process);
        match step {
            Step::Yield => {}
            Step::Done(value) => return value,
            other => panic!("the driven process ended: {other:?}"),
        }
    }
    panic!("the driven process never finished")
}

/// A looping block inside a step limit of 300 steps, whose outer temporary the abort restores.
const LOOPING_REGION: &str = "| var n failure | n := 0. \
     failure := [ Transaction atomic: [ \
         Transaction stepLimit: 300 during: [ [ true ] whileTrue: [ n := n + 1 ] ] ] ] \
       on: TransactionFailure do: [ :e | e return: e reason ]. \
     { failure. n }";

#[test]
fn a_step_limit_ends_the_attempt_exactly_at_the_limit_under_the_interpreter() {
    // ADR-019 B.12 as amended (main's answer 4 to the H3 draft): `run_for` clamps the steps it
    // gives the attempt's mode to the steps left under the limit, so the abort comes at the limit
    // whatever the quantum: with quanta of 1, 7 and 997 steps and one call for the whole run the
    // process ends after the same number of steps, and with a quantum of one step the call that
    // aborts begins exactly at the limit. `Interpreter::step`, the one-step API, makes the same
    // test per call. The loop's writes to the outer temporary are rolled back.
    let mut totals = Vec::new();
    for quantum in [1u32, 7, 997, u32::MAX] {
        let mut s = Session::open(1);
        let mut process = s.spawn(LOOPING_REGION);
        let mut aborted_at = None;
        let answer = run_for_quanta(
            &mut s,
            &mut process,
            || quantum,
            |before, _, _, after| {
                if let Some(limit) = before.limit {
                    assert!(before.steps <= limit, "never past the limit: {before:?}");
                }
                if before.attempt && after.attempt.is_none() {
                    aborted_at = Some(before);
                }
            },
        );
        assert_eq!(text_of(&s, s.heap.slot(answer, 0)), "stepLimit");
        assert_eq!(s.heap.slot(answer, 1), int(0), "rolled back");
        if quantum == 1 {
            let before = aborted_at.expect("the attempt ended in a call");
            assert_eq!(Some(before.steps), before.limit, "the abort at the limit");
        }
        totals.push(process.steps);
    }
    let mut s = Session::open(1);
    let mut process = s.spawn(LOOPING_REGION);
    let mut at_abort = None;
    for _ in 0..1_000_000 {
        let (steps, limit) = (process.steps, process.step_limit());
        let attempt = process.attempt.is_some();
        match s.interp.step(&mut s.heap, &mut process) {
            Step::Continue | Step::Yield => {}
            Step::Done(_) => break,
            other => panic!("the stepped process ended: {other:?}"),
        }
        if attempt && process.attempt.is_none() {
            at_abort = Some((steps, limit, process.steps));
        }
    }
    let (steps, limit, after) = at_abort.expect("the attempt ended at a step");
    assert_eq!(Some(steps), limit, "the one-step API aborts at the limit");
    assert_eq!(after, steps, "the abort spends no step");
    totals.push(process.steps);
    assert!(
        totals.windows(2).all(|w| w[0] == w[1]),
        "one total whatever the quantum: {totals:?}"
    );
}

#[test]
fn a_step_limit_never_moves_a_quantum_boundary() {
    // Main's answer 4 to the H3 draft: an unreached limit must not move a quantum boundary. Two
    // hundred limits of 40 steps around a short block inside one attempt — each clamps the
    // dispatch, none is reached — and then a limit that is reached: driven through `run_for`
    // with quanta drawn as the reference executor draws them (1 to 1024 steps), every call that
    // answers `Step::Yield` has spent exactly its budget, the call that aborts included (the rest
    // of the quantum runs after the abort). The last limit is once 500 steps, which can begin and be
    // reached within one quantum, and once 2000, longer than the longest quantum, so that a quantum
    // begins under it whatever the code before it costs. The same program under the reference
    // executor, over four seeds, answers the same.
    let source = |limit: u32| {
        format!(
            "| first second | \
         first := Transaction atomic: [ | var sum | sum := 0. \
             1 to: 200 do: [ :i | sum := sum + (Transaction stepLimit: 40 during: [ i * 2 ]) ]. \
             sum ]. \
         second := [ Transaction atomic: [ \
             Transaction stepLimit: {limit} during: [ [ true ] whileTrue: [ ] ] ] ] \
           on: TransactionFailure do: [ :e | e return: 7 ]. \
         first + second"
        )
    };
    let mut clamped = 0;
    for (limit, seed) in [500, 2000]
        .into_iter()
        .flat_map(|limit| (1..=4u64).map(move |seed| (limit, seed)))
    {
        let source = source(limit);
        let mut s = Session::open(seed);
        let mut process = s.spawn(&source);
        let mut state = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
        let mut quantum = move || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            1 + (state % 1024) as u32
        };
        let mut aborts = 0;
        let answer = run_for_quanta(
            &mut s,
            &mut process,
            &mut quantum,
            |before, budget, step, after| {
                if before.limit.is_some() {
                    clamped += 1;
                }
                if before.attempt && after.attempt.is_none() && before.limit.is_some() {
                    aborts += 1;
                }
                if *step == Step::Yield {
                    assert_eq!(
                        after.steps - before.steps,
                        u64::from(budget),
                        "seed {seed}: the quantum spent whole"
                    );
                }
            },
        );
        assert_eq!(answer, int(200 * 201 + 7), "limit {limit}, seed {seed}");
        assert!(aborts <= 1, "limit {limit}, seed {seed}: {aborts}");
        let mut s = Session::open(seed);
        assert_eq!(s.int(&source), 200 * 201 + 7, "limit {limit}, seed {seed}");
    }
    assert!(clamped > 0, "no quantum began under a limit");
}

#[test]
fn a_step_limit_delivers_the_reservation_armed_with_its_reason() {
    // ADR-019 B.12, L.6, L.7 as amended: the abort drops the frames above the boundary without
    // their cleanups — the inner `on: Error do:` and `ensure:` never run (their checkpoints are
    // never passed) —, rolls back, never retries, and delivers the transaction's reservation,
    // allocated at its entry outside any attempt and armed only now: reason `#stepLimit`, tag and
    // message text `#StepLimitExceeded`, origin `#error`, no description, the packed minimal
    // record of reason code 7. The reservation is spent.
    let mut s = Session::open(1);
    let mut process = s.spawn(
        "| owned failure | owned := Array with: #entry. \
         failure := [ Transaction atomic: [ owned at: 1 put: #tentative. \
             Transaction stepLimit: 400 during: [ \
               [ [ [ true ] whileTrue: [ owned at: 1 put: #looping ] ] \
                   on: Error do: [ :e | Checkpoint reach: #h3Handler. #handled ] ] \
                 ensure: [ Checkpoint reach: #h3Ensure ] ] ] ] \
           on: TransactionFailure do: [ :e | e return: e ]. \
         { failure reason. failure tag. failure origin. failure messageText. \
           failure description isNil. failure isStepLimit. failure minimal. owned at: 1. \
           RuntimeDiagnostics checkpointTrace count: [ :x | x == #h3Handler or: [ x == #h3Ensure ] ]. \
           RuntimeDiagnostics checkpointTrace count: [ :x | x == #atomicRetrying ] }",
    );
    step_until(&mut s, &mut process, |p| {
        p.attempt.as_ref().is_some_and(|a| !a.meters.is_empty())
    });
    let reserved = process.reserved_failure;
    assert!(reserved.is_reference(), "the entry reserved");
    assert_eq!(s.heap.attempt_of(reserved), None, "outside any attempt");
    while process.attempt.is_some() {
        match s.interp.run_for(&mut s.heap, &mut process, 1) {
            Step::Yield => {}
            other => panic!("{other:?}"),
        }
    }
    assert!(process.reserved_failure.is_null(), "the reservation spent");
    let answer = match s.interp.run_for(&mut s.heap, &mut process, u32::MAX) {
        Step::Done(answer) => answer,
        other => panic!("{other:?}\n{}", s.transcript.lock().unwrap()),
    };
    let slot = |i| s.heap.slot(answer, i);
    assert_eq!(text_of(&s, slot(0)), "stepLimit");
    assert_eq!(text_of(&s, slot(1)), "StepLimitExceeded");
    assert_eq!(text_of(&s, slot(2)), "error");
    assert_eq!(text_of(&s, slot(3)), "StepLimitExceeded");
    assert_eq!(slot(4), s.interp.true_object(), "no description");
    assert_eq!(slot(5), s.interp.true_object(), "isStepLimit");
    let minimal = slot(6)
        .small_integer_value()
        .expect("a packed minimal record");
    assert_eq!(
        mt_ledger::MinimalFailure::unpack(minimal).and_then(|m| m.reason()),
        Some(mt_ledger::Reason::StepLimit)
    );
    assert_eq!(text_of(&s, slot(7)), "entry", "rolled back");
    assert_eq!(slot(8), int(0), "no handler and no cleanup inside ran");
    assert_eq!(slot(9), int(0), "never retried");
    assert_eq!(s.heap.open_attempt(), None);
    assert_eq!(s.collect(), 0);
}

/// A step limit reached in a loop that yields, so that the parallel executor's workers take the
/// process in turn with its meter: the attempt ends, rolled back, with `#stepLimit`.
fn step_limit_rolls_back(s: &mut Session) {
    assert_eq!(
        s.int(
            "| owned var n result | owned := Array with: #entry. n := 0. \
             result := [ Transaction atomic: [ owned at: 1 put: #tentative. \
                 Transaction stepLimit: 3000 during: [ \
                   [ true ] whileTrue: [ n := n + 1. owned at: 1 put: n. Processor yield ] ] ] ] \
               on: TransactionFailure do: [ :e | e return: e reason ]. \
             (result == #stepLimit and: [ (owned at: 1) == #entry and: [ n = 0 ] ]) \
               ifTrue: [ 1 ] ifFalse: [ 0 ]"
        ),
        1,
        "{}",
        s.transcript.lock().unwrap()
    );
    assert_eq!(s.heap.open_attempt(), None);
}

#[test]
fn a_step_limit_ends_the_attempt_under_both_executors() {
    // ADR-019 B.12 as amended, B.8: the meters live in the attempt's record and move with the
    // process between workers; the abort is the same under the reference executor and a
    // four-worker parallel one.
    let mut s = Session::open(1);
    step_limit_rolls_back(&mut s);
    assert_eq!(s.collect(), 0);
    let (mut s, pool) = open_parallel(4);
    step_limit_rolls_back(&mut s);
    drop(pool);
    assert_eq!(s.collect(), 0);
}

#[test]
fn a_cancellation_already_unwinding_wins_over_a_step_limit() {
    // ADR-019 B.12 as amended (as B.6's `retry_attempt_for`; §17.3): a task parked inside a
    // limited region is cancelled; the cancellation unwinds into an `ensure:` block inside the
    // region that loops until the limit is reached. The cancellation wins: the attempt is rolled
    // back and the cancellation goes on below the boundary — no TransactionFailure is delivered,
    // the outer `ensure:` meets the entry state and the task ends cancelled.
    for seed in 1..=3 {
        let mut s = Session::open(seed);
        assert_eq!(
            s.int(
                "| report task | report := SharedStorage size: 1 initial: nil. \
                 task := Task execute: [ | owned | owned := Array with: #entry. \
                   [ [ Transaction atomic: [ owned at: 1 put: #tentative. \
                       Transaction stepLimit: 5000 during: [ \
                         [ Checkpoint reach: #h3Parked. Checkpoint await: #h3Never ] \
                           ensure: [ [ true ] whileTrue: [ owned at: 1 put: #cleaning ] ] ] ] ] \
                       on: TransactionFailure do: [ :e | report at: 1 put: e reason ] ] \
                     ensure: [ (report at: 1) isNil ifTrue: [ report at: 1 put: (owned at: 1) ] ] ]. \
                 Checkpoint await: #h3Parked. \
                 task cancel. \
                 (task observation awaitOutcome isCancelled and: [ (report at: 1) == #entry ]) \
                   ifTrue: [ 1 ] ifFalse: [ 0 ]"
            ),
            1,
            "seed {seed}\n{}",
            s.transcript.lock().unwrap()
        );
        assert_eq!(s.heap.open_attempt(), None);
        assert_eq!(s.collect(), 0);
    }
}

// -------------------------------------------------------------------------------------------------
// A limit on what a run allocates (ADR-019 B.12's amendment of that name)
// -------------------------------------------------------------------------------------------------

/// Every word that the session's worker has allocated.
fn words_allocated(s: &Session) -> u64 {
    s.heap.alloc_stats().words.iter().sum()
}

/// Whether an attempt with a limit of words runs.
fn limited(p: &Process) -> bool {
    p.attempt
        .as_ref()
        .is_some_and(|a| a.words_floor() != mt_process::StepMeter::NONE)
}

#[test]
fn a_run_ends_within_two_chunks_past_its_allocation_limit() {
    // How far a run may go: what was left of the attempt's chunk and of the committed one when its
    // last steps began. Before the limit the attempt allocates enough for chunks of the largest size, which have most
    // of themselves left; then the limit, of `limit` words, and objects that fit in there.
    let mut most = 0;
    for (before, limit, size) in [(0, 1_000, 3), (200_000, 1, 6_000), (200_000, 30_000, 300)] {
        for quantum in [1, 7, 997, 1_024] {
            let mut s = Session::open(1);
            let bytes = limit * 8;
            let mut process = s.spawn(&format!(
                "[ Transaction atomic: [ \
                     {before} // 100 timesRepeat: [ Array new: 98 ]. \
                     Transaction allocationLimit: {bytes} during: [ [ true ] whileTrue: [ Array new: {size} ] ] ] ] \
                   on: TransactionFailure do: [ :e | e return: e isAllocationLimit ]"
            ));
            step_until(&mut s, &mut process, limited);
            let (from, mut ended) = (words_allocated(&s), None);
            let answer = loop {
                let step = s.interp.run_for(&mut s.heap, &mut process, quantum);
                if ended.is_none() && process.attempt.is_none() {
                    ended = Some(words_allocated(&s));
                }
                match step {
                    Step::Yield => {}
                    Step::Done(answer) => break answer,
                    other => panic!("{other:?}"),
                }
            };
            assert_eq!(answer, s.interp.true_object());
            let past = (ended.expect("the attempt ended") - from).saturating_sub(limit);
            assert!(
                past <= mt_heap::RUN_LIMIT_OVERSHOOT_WORDS,
                "{past} words past {limit}"
            );
            most = most.max(past);
        }
    }
    assert!(
        most > 30_000,
        "the bound is not far from what happens: {most}"
    );
}

#[test]
fn whether_a_run_passes_its_allocation_limit_does_not_depend_on_chunks_or_quanta() {
    // The heap asks only where a chunk has no room left, but a block that has allocated more than its limit never
    // answers. So the least limit that lets it answer is one number, whatever room its chunk has at the
    // start and however its steps are divided; also where every allocation collects first.
    let least = |s: &mut Session, before: u32, quantum: u32, stress: u32| {
        let answers = |s: &mut Session, words: u64| {
            let bytes = words * 8;
            let mut process = s.spawn(&format!(
                "[ Transaction atomic: [ \
                     {before} timesRepeat: [ Array new: 98 ]. \
                     Transaction allocationLimit: {bytes} during: [ \
                       (1 to: 30) collect: [ :i | (Array new: i) size + 1.0e300 ] ]. \
                     1 ] ] \
                   on: TransactionFailure do: [ :e | e isAllocationLimit ifTrue: [ 0 ] ifFalse: [ 2 ] ]"
            ));
            s.heap.set_gc_stress_every(stress);
            let answer = loop {
                match s.interp.run_for(&mut s.heap, &mut process, quantum) {
                    Step::Yield => {}
                    Step::Done(answer) => break answer,
                    other => panic!("{other:?}"),
                }
            };
            s.heap.set_gc_stress_every(0);
            assert_eq!(s.heap.open_attempt(), None);
            answer.small_integer_value()
        };
        let (mut refused, mut answered) = (1, 1 << 14);
        assert_eq!(answers(s, refused), Some(0));
        assert_eq!(answers(s, answered), Some(1));
        while answered - refused > 1 {
            let words = refused.midpoint(answered);
            match answers(s, words) {
                Some(0) => refused = words,
                Some(1) => answered = words,
                other => panic!("{other:?}"),
            }
        }
        answered
    };
    let mut s = Session::open(1);
    let want = least(&mut s, 0, 1_024, 0);
    assert!((30 * 31 / 2 + 60 + 90..2_000).contains(&want), "{want}");
    for (before, quantum, stress) in [(0, 1, 0), (9, 13, 0), (700, 1_024, 0), (0, 1_024, 1)] {
        let got = least(&mut s, before, quantum, stress);
        assert_eq!(
            got, want,
            "{before} before, quanta of {quantum}, stress {stress}"
        );
    }
}

/// `BigIntegerOps` over `mt_values`.
struct BigInts(Arc<Values>);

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

#[test]
fn a_run_refused_at_any_of_its_allocations_ends_and_leaves_nothing_behind() {
    // A refusal comes in the middle of a step, unlike a step limit, and the process goes on after it. Each of these runs
    // is refused in each of its steps that allocate, at the step's first allocation and at its last: a collection
    // takes the chunk away before, so that the limit is exact there. The transaction ends with the limit's failure, no
    // handler inside having run, and the same session goes on, with everything as it was.
    let runs = [
        "(Array new: 3) copy , #(1 2)",
        "'abc' , 'def' , 7 printString",
        "'abc' reversed asSymbol",
        "(1 bitShift: 90) * (1 bitShift: 80) + 1 - (1 bitShift: 170)",
        "(2 raisedTo: 100) printString",
        "1.0e300 * 2.25 + 1.0e290 / 3",
        "(1/3) + (1/7)",
        "3.25s2 * 2",
        "#(3 1 2) asArray asSortedCollection asArray",
        "#(1 2 3) asReadOnlyCopy",
        "| d | d := Dictionary new. 1 to: 6 do: [ :i | d at: i printString put: i ]. d keys size",
        "| o | o := OrderedCollection new. 1 to: 11 do: [ :i | o add: i -> i ]. o asArray",
        "String streamContents: [ :s | 1 to: 5 do: [ :i | s print: i; space ] ]",
        "#(1 2 3) inject: 0 into: [ :a :b | | c | c := [ :x | x + a + b ]. c value: 1 ]",
        "| var n | n := 0. [ :x | n := n + x. [ n ] ] value: 3",
        "[ 1/0 ] on: ZeroDivide do: [ :e | e messageText ]",
        "[ nil foo ] on: MessageNotUnderstood do: [ :e | e return: e message selector ]",
        "[ [ Error signal: 'a' ] ensure: [ Array new: 2 ] ] on: Error do: [ :e | e return: e class name ]",
        "[ Error new signal: 'b' ] on: Error do: [ :e | e signalerContext. e description ]",
        "[ [ Error signal ] on: Error do: [ :e | e pass ] ] on: Error do: [ :e | e retryUsing: [ Array new: 1 ] ]",
        "[ Transaction atomicNested: [ owned at: 1 put: 2. Error signal: 'c' ] ] on: Error do: [ :e | e messageText ]",
        "Transaction atomicNested: [ owned at: 1 put: (Array new: 2). #ok ]",
        "Transaction atomicNested: [ [ :x | x ] value: (Array new: 2). Transaction atomicNested: [ Array new: 3 ] ]",
        "[ Transaction atomicNested: [ Array with: IdentityObject new with: (1/0) ] ] on: Error do: [ :e | e description ]",
        "cell at: 1 put: (Array new: 2) asReadOnlyCopy. cell at: 1",
        "thisContext sender. [ :x | thisContext sender ] value: 1",
        "(Array new: 2) perform: #at:put: withArguments: { 1. 'x' , 'y' }",
        "#[1 2 3] copyFrom: 1 to: 2",
        "'gr\u{fc}n' asByteArray utf8Decoded",
        "[ :a :b | a ] valueWithArguments: { IdentityObject new. IdentityObject new }",
        "Transaction uncounted: [ Array new: 4 ] key: key",
        "Transaction allocationLimit: 1000000 key: key during: [ Array new: 4. Transaction stepLimit: 900 during: [ 1/2 ] ]",
        "Transaction afterCommit: [ Array new: 1 ]. Array new: 2",
        "(Set withAll: #(1 2 3)) add: 4; yourself",
    ];
    let mut s = Session::open(1);
    let values = Arc::clone(&s.values);
    s.interp.set_big_integers(Box::new(BigInts(values)));
    let source = |run: &str, bytes: u64| {
        format!(
            "| owned cell key handled answer | owned := Array with: 1. cell := SharedStorage size: 1 initial: 0. \
             key := IdentityObject new. handled := SharedStorage size: 1 initial: 0. \
             answer := [ Transaction atomic: [ | var value | \
                 owned at: 1 put: 9. \
                 [ value := Transaction allocationLimit: {bytes} during: [ \
                     [ [ {run} ] value ] on: Error, ResourceExhausted do: [ :e | \
                       cell at: 1 put: 7. Checkpoint reach: #tmHandled ] ] ] \
                   ensure: [ owned at: 1 put: 8 ]. \
                 value ]. 0 ] \
               on: TransactionFailure do: [ :e | \
                 (e isAllocationLimit and: [ (owned at: 1) = 1 and: [ (cell at: 1) = 0 ] ]) \
                   ifTrue: [ 1 ] ifFalse: [ 2 ] ]. \
             (RuntimeDiagnostics checkpointTrace includes: #tmHandled) ifTrue: [ 3 ] ifFalse: [ answer ]"
        )
    };
    // Runs `run` within `words` words. A collection takes the chunk away before the step that begins with `from` words
    // taken. From there on it runs in one go, so that whatever would handle a refusal has the steps for it; or, if `each`, that
    // step runs alone and collects at each of its allocations. Answers what the run says and the words taken after each step.
    // How many references the interpreter holds of its own: what a step that was broken off has left there stays for good.
    let held = |s: &mut Session| {
        let mut held = 0;
        s.interp.trace(mt_heap::Visit::Read, &mut |oop| {
            held += u32::from(!oop.is_null())
        });
        held
    };
    let drive = |s: &mut Session, run: &str, words: u64, from: u64, each: bool| {
        let mut process = s.spawn(&source(run, words * 8));
        step_until(s, &mut process, limited);
        let (mut taken, mut quantum) = (vec![0], 1);
        let answer = loop {
            let now = process.attempt.as_ref().map(|attempt| attempt.words);
            if let Some(now) = now.filter(|now| !taken.ends_with(&[*now])) {
                taken.push(now);
            }
            let there = now.is_some_and(|now| now >= from) && quantum == 1;
            if there && !each {
                let mut roots: [&mut dyn Roots; 2] = [&mut process, &mut s.interp];
                s.heap.collect(&mut roots);
                quantum = u32::MAX;
            }
            s.heap.set_gc_stress_every(u32::from(there && each));
            match s.interp.run_for(&mut s.heap, &mut process, quantum) {
                Step::Yield => {}
                Step::Done(answer) => break answer,
                other => panic!(
                    "{run}, {words} words: {other:?}\n{}",
                    s.transcript.lock().unwrap()
                ),
            }
        };
        s.heap.set_gc_stress_every(0);
        assert_eq!(s.heap.open_attempt(), None, "{run}");
        (answer.small_integer_value().unwrap_or(-1), taken)
    };
    let mut refusals = 0;
    for run in runs {
        // The first time interns Symbols.
        drive(&mut s, run, 1 << 20, u64::MAX, false);
        let (answer, taken) = drive(&mut s, run, 1 << 20, u64::MAX, false);
        assert_eq!(answer, 0, "{run}");
        for step in taken.windows(2) {
            for (words, each) in [(step[0], false), (step[1] - 1, true)] {
                let before = held(&mut s);
                let (answer, _) = drive(&mut s, run, words.max(1), step[0], each);
                assert_eq!(answer, 1, "{run}, {words} words of {taken:?}");
                assert_eq!(held(&mut s), before, "{run}, {words} words of {taken:?}");
                refusals += 1;
            }
        }
        // What it took is enough, unless a collection has just taken away a Symbol that it interns.
        let most = taken.last().copied().unwrap_or(0).max(1);
        let answers = (0..3).any(|_| drive(&mut s, run, most, u64::MAX, false).0 == 0);
        assert!(answers, "{run}, {most} words");
    }
    assert!(refusals > 500, "{refusals}");
    assert_eq!(s.collect(), 0);
    // The interpreter's own state is whole: large Integers, Floats, exceptions, a transaction.
    assert_eq!(
        s.int(
            "| var a | a := (1 bitShift: 90) * 3 // (1 bitShift: 90). \
             a := a + ([ 1/0 ] on: ZeroDivide do: [ :e | e return: 4 ]). \
             a + (Transaction atomic: [ (Array new: 5) size ]) + 1.5 truncated"
        ),
        13
    );
}

#[test]
fn no_handler_inside_takes_a_large_refusal_however_many_steps_it_has() {
    // The limit leaves room for an exception and its handler, and the quanta are so long that the handler would run
    // before the attempt's next dispatch. So whoever answers the refusal with a signal is found out: large arithmetic,
    // whose methods signal a want of room, and an allocation under a lease, which signals one itself.
    let scheduler = Scheduler::new(Mode::Reference { seed: 1 }).with_quantum(1 << 20);
    let mut s = Session::over(scheduler);
    let values = Arc::clone(&s.values);
    s.interp.set_big_integers(Box::new(BigInts(values)));
    for request in [
        "large * large",
        "large + 1",
        "large negated",
        "1 bitShift: (1 bitShift: 40)",
        "large asFloat. large / (large + 1)",
        "Array new: 1000000000",
        "ByteArray new: (1 bitShift: 50)",
        "growth allocateDuring: [ Array new: 500000 ]",
    ] {
        let source = format!(
            "| large cell | large := 1 bitShift: 16000000. cell := SharedStorage size: 1 initial: 0. \
             TaskScope run: [ :scope | \
               scope fork: [ :authority | | growth | growth := authority allocationNamed: #growth. \
                 cell at: 1 put: ([ Transaction atomic: [ \
                     Transaction allocationLimit: 1000000 during: [ \
                       [ {request}. 1 ] on: Error, ResourceExhausted do: [ :e | \
                         Checkpoint reach: #tmTaken. e return: 2 ] ] ] ] \
                   on: TransactionFailure do: [ :e | e isAllocationLimit ifTrue: [ 3 ] ifFalse: [ 4 ] ]) ] \
                 under: ((AllocationRequest into: OwnedRegion create named: #growth) withQuota: 1000000). \
               scope join ]. \
             (RuntimeDiagnostics checkpointTrace includes: #tmTaken) ifTrue: [ 5 ] ifFalse: [ cell at: 1 ]"
        );
        assert_eq!(s.int(&source), 3, "{request}");
    }
}

/// A block `deep` that calls itself with `arguments` arguments, and for ever: what it is before `value`, and its call.
fn endless(arguments: usize) -> (String, String) {
    let names = |sep: &str| {
        (1..=arguments)
            .map(|i| format!("{sep}a{i}"))
            .collect::<String>()
    };
    match arguments {
        0 => ("[ deep value ]".into(), "deep value".into()),
        1..=4 => {
            let call = " value: 1".repeat(arguments);
            (
                format!("[ {} | deep{call} ]", names(" :")),
                format!("deep{call}"),
            )
        }
        _ => (
            format!("[ {} | deep valueWithArguments: all ]", names(" :")),
            "deep valueWithArguments: all".into(),
        ),
    }
}

/// Runs `process` in quanta of `quantum` and answers what it ends with, and the most bytes that its stacks held where a
/// quantum ended, above those at the beginning of its limit.
fn deepest(s: &mut Session, process: &mut Process, quantum: u32) -> (Oop, usize) {
    step_until(s, process, limited);
    let (from, mut most) = (process.stack_bytes(), 0);
    loop {
        let step = s.interp.run_for(&mut s.heap, process, quantum);
        most = most.max(process.stack_bytes().saturating_sub(from));
        // A recursion that nothing ends, or room asked for without measure, must not take the machine's memory with it.
        let held = process.frames.capacity() * size_of::<mt_process::Frame>()
            + process.stack.capacity() * size_of::<Oop>();
        assert!(
            held <= 1 << 30,
            "the stacks hold {held} bytes, {most} in use"
        );
        match step {
            Step::Yield => {}
            Step::Done(answer) => return (answer, most),
            other => panic!("{other:?}"),
        }
    }
}

#[test]
fn an_endless_recursion_ends_at_the_allocation_limit() {
    // It allocates nothing, and its stacks count: the end and its reason are the limit's, no handler inside has run, and the
    // process has given the storage back. A stretch of steps is bounded too, so it ends under a quantum without end as
    // well. How late it can be: what is free, and as many activations as the stretch has steps.
    const LIMIT: usize = 8 << 20;
    for form in [Level0Form::Off, Level0Form::Broad] {
        for arguments in [0, 3, 250] {
            let (block, call) = endless(arguments);
            for quantum in [13, 1_024, u32::MAX] {
                let mut s = Session::open(1);
                s.interp.world.set_level0_form(form);
                // Far above the limit, and far below what a machine has.
                s.interp.world.set_stack_bound(128 << 20);
                let mut process = s.spawn(&format!(
                    "| var deep all cell | deep := nil. all := Array new: {arguments}. deep := {block}. \
                     cell := SharedStorage size: 1 initial: 0. \
                     [ Transaction atomic: [ Transaction allocationLimit: {LIMIT} during: [ \
                         [ [ {call} ] on: ResourceExhausted, Error do: [ :e | Checkpoint reach: #tmDeep ] ] \
                           ensure: [ Checkpoint reach: #tmDeep ] ] ] ] \
                       on: TransactionFailure do: [ :e | \
                         (RuntimeDiagnostics checkpointTrace includes: #tmDeep) ifTrue: [ 2 ] \
                           ifFalse: [ e isAllocationLimit ifTrue: [ 0 ] ifFalse: [ 1 ] ] ]"
                ));
                let (answer, most) = deepest(&mut s, &mut process, quantum);
                assert_eq!(
                    answer,
                    int(0),
                    "{form:?}, {arguments} arguments, quanta of {quantum}"
                );
                let activation = size_of::<mt_process::Frame>() + 8 * (arguments + 8);
                let late = mt_interp::LIMITED_STEPS as usize * activation;
                assert!(
                    most <= LIMIT + mt_process::attempt::STACKS_FREE + late,
                    "{arguments} arguments: {most}"
                );
                if quantum < u32::MAX {
                    assert!(most > LIMIT / 2, "{arguments} arguments: {most}");
                }
                assert!(!process.has_large_stacks(), "{arguments} arguments");
            }
        }
    }
}

#[test]
fn where_the_stacks_end_before_the_limit_the_program_handles_it() {
    // The bound of the stacks, and a system that gives them no more memory, are a `ResourceExhausted` like any other (§27.6.1;
    // ADR-003), under a limit too: a handler inside takes it and the transaction goes on, with what was written before and
    // what the handler writes; without one it crosses the transaction, which has done nothing. It comes before a step and
    // breaks none off, so neither an exception nor the recursion's own value is ever the answer.
    for quantum in [13, 1_024, u32::MAX] {
        for (inside, want) in [
            (
                "on: ResourceExhausted do: [ :e | owned at: 2 put: #written. e return: #taken ]",
                "taken before written",
            ),
            (
                "on: ZeroDivide do: [ :e | e return: #wrong ]",
                "crossed entry entry",
            ),
        ] {
            let mut s = Session::open(1);
            s.interp.world.set_stack_bound(2 << 20);
            let source = format!(
                "| var deep owned answer | deep := nil. deep := [ deep value. #never ]. owned := {{ #entry. #entry }}. \
                 answer := [ Transaction atomic: [ owned at: 1 put: #before. \
                     Transaction allocationLimit: 1000000000 during: [ [ deep value ] {inside} ] ] ] \
                   on: ResourceExhausted do: [ :e | e return: #crossed ]. \
                 (answer printString , ' ' , (owned at: 1) , ' ' , (owned at: 2)) copyWithout: $#"
            );
            let mut process = s.spawn(&source);
            let (answer, _) = deepest(&mut s, &mut process, quantum);
            assert_eq!(text_of(&s, answer), want, "quanta of {quantum}");
        }
    }
}

#[test]
fn a_recursion_that_ends_is_paid_once_and_answers_below_the_limit() {
    // The least limit under which it answers is what its stacks grow above what is free, to within the steps between two looks
    // at them, and
    // forty of them one after another need no more than the first. Heap and stacks count together.
    let source = |times: u32, slots: u32, bytes: usize| {
        format!(
            "| var deep | deep := nil. \
             deep := [ :n :a :b :c | n = 0 ifTrue: [ 0 ] ifFalse: [ 1 + (deep value: n - 1 value: a value: b value: c) ] ]. \
             [ Transaction atomic: [ Transaction allocationLimit: {bytes} during: [ | var sum | sum := 0. \
                 Array new: {slots}. \
                 {times} timesRepeat: [ sum := sum + (deep value: 9000 value: 1 value: 2 value: 3) ]. \
                 sum ] ] ] on: TransactionFailure do: [ :e | e isAllocationLimit ifTrue: [ 0 ] ifFalse: [ 1 ] ]"
        )
    };
    let mut s = Session::open(1);
    // What it needs, looked at after every step.
    let mut process = s.spawn(&source(1, 0, 1 << 30));
    let (answer, need) = deepest(&mut s, &mut process, 1);
    assert_eq!(answer, int(9_000));
    assert!(need > 9_000 * size_of::<mt_process::Frame>(), "{need}");
    for (times, slots, quantum) in [
        (1, 0, 1_024),
        (1, 0, 7),
        (40, 0, 1_024),
        (1, 100_000, 1_024),
    ] {
        let (mut refused, mut answered) = (1_000, 4 * need);
        while answered - refused > 8 {
            let bytes = refused.midpoint(answered);
            let mut process = s.spawn(&source(times, slots, bytes));
            match deepest(&mut s, &mut process, quantum).0 {
                answer if answer == int(0) => refused = bytes,
                answer if answer == int(9_000 * i64::from(times)) => answered = bytes,
                other => panic!("{other:?}"),
            }
        }
        let need = need - mt_process::attempt::STACKS_FREE + 8 * slots as usize;
        let between = quantum as usize * (size_of::<mt_process::Frame>() + 8 * 12);
        assert!(
            (need.saturating_sub(between)..need + 2_000).contains(&answered),
            "{times} times, {slots} slots, quanta of {quantum}: {answered} of {need}"
        );
    }
}

/// Ends of a transaction, each a block of its own, whose failure a handler outside receives: what the blocks answer is
/// never an exception. `limit` is the bytes of an allocation limit.
fn ends_of_a_transaction(limit: u32) -> Vec<String> {
    [
        "Transaction allocationLimit: {limit} during: [ 1 to: 20000 do: [ :i | Array new: 3 ] ]",
        "Transaction allocationLimit: {limit} during: [ 1 to: 9 do: [ :i | Array new: 20 ] ]",
        "Transaction allocationLimit: {limit} during: [ Array new: 1000000000 ]",
        "Transaction allocationLimit: {limit} during: [ Transaction stepLimit: 900 during: [ [ true ] whileTrue: [ Array new: 3 ] ] ]",
        "Transaction stepLimit: 900 during: [ Transaction allocationLimit: {limit} during: [ [ true ] whileTrue: [ Array new: 3 ] ] ]",
        "Transaction allocationLimit: {limit} during: [ Transaction stepLimit: 5000 key: key during: [ \
           Array new: 9. Transaction chargeSteps: 9000 key: key ] ]",
        "Transaction stepLimit: 5000 key: key during: [ Transaction allocationLimit: {limit} during: [ \
           Array new: 9. Transaction chargeSteps: 9000 key: key ] ]",
        "Transaction allocationLimit: {limit} during: [ Array new: 9. Error signal: 'typed' ]",
        "Transaction allocationLimit: {limit} during: [ Array new: 9. nil foo ]",
        "Transaction allocationLimit: {limit} during: [ \
           [ Transaction atomicNested: [ Array new: 9. Error signal: 'layer' ] ] on: Error do: [ :e | e signal ] ]",
        "Transaction stepLimit: 5000 key: key during: [ Array new: 9. Transaction chargeSteps: 9000 key: key ]",
        "Error signal: 'typed'",
        "Transaction atomicNested: [ Transaction atomicNested: [ Error signal: 'layers' ] ]",
    ]
    .iter()
    .map(|end| end.replace("{limit}", &limit.to_string()))
    .collect()
}

/// A program that runs a transaction with the end `end` `times` times, the attempt's chunk a little fuller each time, and
/// answers how often the transaction's expression has answered an exception.
fn answered_exceptions(end: &str, times: u32) -> String {
    format!(
        "| key | key := IdentityObject new. \
         (1 to: {times}) count: [ :k | \
           [ (Transaction atomic: [ 1 to: k \\\\ 211 do: [ :i | Array new: 3 ]. {end} ]) isKindOf: Exception ] \
             on: Error do: [ :e | e return: false ] ]"
    )
}

#[test]
fn a_failure_is_signalled_and_never_answered_wherever_the_limit_lies() {
    // The end of a limited run may come in a primitive, in the middle of the steps that the heap was limited for. The
    // failure's delivery at the `atomic:` send is no part of the run any more: refused there, it left the exception on the
    // stack, and the transaction's expression answered it. It is refused only where its first allocation finds no room in
    // the committed chunk, so a collection in the transaction takes that chunk away; and without one there are many.
    for quantum in [1, 64, 1 << 20] {
        let scheduler = Scheduler::new(Mode::Reference { seed: 1 }).with_quantum(quantum);
        let mut s = Session::over(scheduler);
        for limit in [400, 1_200, 2_408, 7_000] {
            for end in ends_of_a_transaction(limit) {
                let collecting = format!("RuntimeDiagnostics collectGarbage. {end}");
                assert_eq!(s.int(&answered_exceptions(&collecting, 2)), 0, "{end}");
                if quantum > 1 {
                    assert_eq!(s.int(&answered_exceptions(&end, 250)), 0, "{end}");
                }
            }
        }
        assert_eq!(s.heap.open_attempt(), None);
    }
}

/// Failures that other operations than a transaction deliver: a future, a task scope, a collection, in a transaction too.
const OTHER_DELIVERIES: [&str; 6] = [
    "[ Error signal: 'child' ] future value",
    "[ Transaction atomic: [ Error signal: 'inside' ] ] future value",
    "TaskScope run: [ :scope | scope fork: [ Error signal: 'forked' ]. scope join ]",
    "#(1 2 3) parallelCollect: [ :x | Error signal: 'member' ]",
    "Transaction atomic: [ #(1 2 3) parallelCollect: [ :x | Error signal: 'member' ] ]",
    "#(1 2 3) parallelReduce: [ :a :b | Error signal: 'member' ] initial: 0",
];

#[test]
fn a_failure_whose_delivery_finds_no_memory_is_never_answered() {
    // The same without a limit, and for every delivery: the heap refuses one allocation, each in turn. The process may
    // fail for it, or a handler take what is signalled; an exception is no answer.
    // Speculating too, where an error takes the process back to an earlier send.
    for form in [Level0Form::Off, Level0Form::Restricted, Level0Form::Broad] {
        no_refused_delivery_is_answered(form);
    }
}

fn no_refused_delivery_is_answered(form: Level0Form) {
    let mut s = Session::open(1);
    s.interp.world.set_level0_form(form);
    let mut refused = 0;
    let transactions = ends_of_a_transaction(2_400)
        .into_iter()
        .map(|end| answered_exceptions(&end, 1));
    let others = OTHER_DELIVERIES.iter().map(|delivery| {
        format!("[ ({delivery}) isKindOf: Exception ] value ifTrue: [ 1 ] ifFalse: [ 0 ]")
    });
    let others = others.map(|source| format!("[ {source} ] on: Error do: [ :e | e return: 0 ]"));
    for source in transactions.chain(others) {
        assert_eq!(s.int(&source), 0, "{source}");
        for class in [
            mt_core::AllocationClass::Application,
            mt_core::AllocationClass::Admission,
            mt_core::AllocationClass::Reporting,
        ] {
            let count = |s: &Session| s.heap.alloc_stats().count[class.index()];
            let before = count(&s);
            s.int(&source);
            let all = count(&s) - before;
            // Where there are very many, the last ones, which the end and its delivery make.
            for after in all.saturating_sub(300)..all {
                let pid = s.admit(&source);
                s.heap.inject_allocation_failure(class, after);
                if let Run::Done(answer) = s.run(pid) {
                    assert_eq!(
                        answer,
                        int(0),
                        "{form:?}, {source}, {class:?} {after} of {all}"
                    );
                }
                // Disarmed, where the run has not got as far this time.
                s.heap
                    .inject_allocation_failure(mt_core::AllocationClass::Settlement, u64::MAX);
                refused += 1;
            }
        }
    }
    assert!(refused > 500, "{refused}");
    assert_eq!(s.heap.open_attempt(), None);
}

#[test]
fn a_failure_at_the_bound_of_the_stack_is_never_answered() {
    // The third resource that can end while a failure is delivered: the transaction lies at the bottom of a recursion that
    // comes to the bound of the process's stacks there, a little deeper each time. What is signalled for the stack comes on
    // top of the delivery, and no handler of it makes the failure an answer.
    for (quantum, times) in [(1, 40), (64, 400)] {
        let scheduler = Scheduler::new(Mode::Reference { seed: 1 }).with_quantum(quantum);
        let mut s = Session::over(scheduler);
        s.interp.world.set_stack_bound(1 << 20);
        for end in ends_of_a_transaction(2_400) {
            let source = format!(
                "| var deep key signalled | key := IdentityObject new. signalled := SharedStorage size: 1 initial: 0. \
                 deep := nil. deep := [ :n | n = 0 \
                   ifTrue: [ [ (Transaction atomic: [ {end} ]) isKindOf: Exception ] on: Error do: [ :e | e return: false ] ] \
                   ifFalse: [ deep value: n - 1 ] ]. \
                 ((1 to: {times}) count: [ :k | \
                   [ deep value: 3000 + (k * 4000 // {times}) ] on: ResourceExhausted do: [ :e | \
                     signalled at: 1 put: (signalled at: 1) + 1. e return: false ] ]) * 10000 + (signalled at: 1)"
            );
            let answer = s.int(&source);
            assert!(answer < 10_000, "{end}: {answer}");
            assert!(
                (1..i64::from(times)).contains(&answer),
                "{end}: {answer} of {times} met the bound"
            );
        }
        assert_eq!(s.heap.open_attempt(), None);
    }
}

/// Large arithmetic that asks the heap for more than any run may have, and answers nevertheless.
struct Careless(BigInts);

impl BigIntegerOps for Careless {
    fn arithmetic(
        &self,
        heap: &mut Heap,
        roots: &mut dyn Roots,
        alloc: AllocContext,
        op: IntegerOp,
        a: Oop,
        b: Oop,
    ) -> Option<Oop> {
        let _ = heap.could_hold_bytes(1 << 50);
        self.0.arithmetic(heap, roots, alloc, op, a, b)
    }

    fn compare(&self, heap: &Heap, op: CompareOp, a: Oop, b: Oop) -> Option<bool> {
        self.0.compare(heap, op, a, b)
    }
}

#[test]
fn a_refusal_that_somebody_took_for_an_answer_ends_the_run_too() {
    // No primitive does that today. The heap has noted the refusal, and the attempt ends after the steps in which it
    // came, or where its block ends.
    let mut s = Session::open(1);
    let values = Arc::clone(&s.values);
    s.interp
        .set_big_integers(Box::new(Careless(BigInts(values))));
    for rest in ["", "[ true ] whileTrue: [ ]"] {
        for quantum in [1, 1_024] {
            let mut process = s.spawn(&format!(
                "| large | large := 1 bitShift: 90. \
                 [ Transaction atomic: [ \
                     Transaction allocationLimit: 100000 during: [ large + 1. {rest} ]. 1 ] ] \
                   on: TransactionFailure do: [ :e | e isAllocationLimit ifTrue: [ 0 ] ifFalse: [ 2 ] ]"
            ));
            let answer = loop {
                match s.interp.run_for(&mut s.heap, &mut process, quantum) {
                    Step::Yield => assert!(process.steps < 100_000, "{rest}: never ended"),
                    Step::Done(answer) => break answer,
                    other => panic!("{other:?}"),
                }
            };
            assert_eq!(answer, int(0), "{rest}, quanta of {quantum}");
        }
    }
    // Without a limit it is an answer like any other.
    assert_eq!(
        s.int("Transaction atomic: [ (1 bitShift: 90) + 1 - (1 bitShift: 90) ]"),
        1
    );
}

/// A run that passes its limit in a loop that yields, so that the workers of a pool take the process in turn: what it
/// has allocated goes with it, and what others allocate does not count.
fn allocation_limit_rolls_back(s: &mut Session) {
    let run = |most: u32| {
        format!(
            "((1 to: 4) collect: [ :k | Task execute: [ | owned | owned := Array with: #entry. \
               [ Transaction atomic: [ owned at: 1 put: #tentative. \
                   Transaction allocationLimit: 800000 during: [ \
                     {most} timesRepeat: [ owned at: 1 put: (Array new: 98). Processor yield ] ] ]. \
                   #answered ] \
                 on: TransactionFailure do: [ :e | \
                   (owned at: 1) == #entry ifTrue: [ e return: e reason ] ifFalse: [ e return: #kept ] ] ] ])"
        )
    };
    let (within, beyond) = (run(900), run(5_000));
    assert_eq!(
        s.int(&format!(
            "| noise within beyond | \
             noise := (1 to: 3) collect: [ :k | \
               Task execute: [ 300 timesRepeat: [ Array new: 2000. Processor yield ]. 1 ] ]. \
             within := {within}. beyond := {beyond}. \
             ((within allSatisfy: [ :task | task value == #answered ]) \
               and: [ (beyond allSatisfy: [ :task | task value == #allocationLimit ]) \
               and: [ noise allSatisfy: [ :task | task value = 1 ] ] ]) ifTrue: [ 1 ] ifFalse: [ 0 ]"
        )),
        1,
        "{}",
        s.transcript.lock().unwrap()
    );
    assert_eq!(s.heap.open_attempt(), None);
}

#[test]
fn an_allocation_limit_goes_with_its_process_between_workers() {
    let mut s = Session::open(1);
    allocation_limit_rolls_back(&mut s);
    assert_eq!(s.collect(), 0);
    let (mut s, pool) = open_parallel(4);
    allocation_limit_rolls_back(&mut s);
    drop(pool);
    assert_eq!(s.collect(), 0);
}

/// Inside one transaction, `refused` — an operation that starts family members, whose callback
/// writes a shared cell — sent inside a limited region is refused with TransactionEffectError
/// whose message names the `operation`, before effect (the cell stays 0 after the commit), and
/// `allowed`, sent after the region, answers 6.
fn family_refused_inside_a_step_limit(refused: &str, allowed: &str, operation: &str) {
    let mut s = Session::open(1);
    let source = format!(
        "| cell answer | cell := SharedStorage size: 1 initial: 0. \
         answer := Transaction atomic: [ | inside outside | \
           inside := Transaction stepLimit: 100000 during: [ \
             [ {refused}. #ran ] on: TransactionEffectError \
               do: [ :e | e return: ((e messageText includesSubstring: '{operation}') \
                 ifTrue: [ #refused ] ifFalse: [ #otherText ]) ] ]. \
           outside := {allowed}. \
           {{ inside. outside }} ]. \
         {{ answer at: 1. answer at: 2. cell at: 1 }}"
    );
    let pid = s.admit(&source);
    let answer = match s.run(pid) {
        Run::Done(answer) => answer,
        other => panic!("{other:?}\n{}", s.transcript.lock().unwrap()),
    };
    assert_eq!(text_of(&s, s.heap.slot(answer, 0)), "refused", "{refused}");
    assert_eq!(
        s.heap.slot(answer, 1),
        int(6),
        "outside the region: {allowed}"
    );
    assert_eq!(
        s.heap.slot(answer, 2),
        int(0),
        "the refused members never ran"
    );
    assert_eq!(s.heap.open_attempt(), None);
}

#[test]
fn collection_run_is_refused_inside_a_step_limit() {
    // ADR-019 B.12 as amended (main's correction 2): while a limit is live, `collectionRun`
    // refuses before effect with TransactionEffectError — `parallelCollect:` and `parallelDo:`,
    // whose members' steps the limit would not count; outside the region, in the same attempt,
    // the operation runs.
    family_refused_inside_a_step_limit(
        "#(1 2) parallelCollect: [ :x | cell at: 1 put: x. x ]",
        "(#(1 2 3) parallelCollect: [ :x | x ]) inject: 0 into: [ :a :b | a + b ]",
        "parallelCollect:",
    );
    family_refused_inside_a_step_limit(
        "#(1 2) parallelDo: [ :x | cell at: 1 put: x ]",
        "(#(1 2 3) parallelCollect: [ :x | x ]) inject: 0 into: [ :a :b | a + b ]",
        "parallelCollect:",
    );
}

#[test]
fn reduction_run_is_refused_inside_a_step_limit() {
    // ADR-019 B.12 as amended (main's correction 2): while a limit is live, `reductionRun`
    // refuses before effect with TransactionEffectError — `parallelReduce:initial:` and
    // `parallelReduceFixed:initial:`; outside the region, in the same attempt, it runs.
    family_refused_inside_a_step_limit(
        "#(1 2 3) parallelReduce: [ :a :b | cell at: 1 put: a. a + b ] initial: 0",
        "#(1 2 3) parallelReduce: [ :a :b | a + b ] initial: 0",
        "parallelReduceFixed:",
    );
    family_refused_inside_a_step_limit(
        "#(1 2 3) parallelReduceFixed: [ :a :b | cell at: 1 put: a. a + b ] initial: 0",
        "#(1 2 3) parallelReduceFixed: [ :a :b | a + b ] initial: 0",
        "parallelReduceFixed:",
    );
}

// -------------------------------------------------------------------------------------------------
// A key, a pause and a charge on a step limit (ADR-019 B.12 as amended again for ADR-T01 H3, the
// decision T47; TESSERA's slice tessera-hood-stepcharge)
// -------------------------------------------------------------------------------------------------

/// One change of a stepped process's pauses: the step count after the step that made it, how
/// many pauses were in force before and after it, and the first meter's limit before and after.
#[derive(Clone, Copy, Debug)]
struct PauseChange {
    steps: u64,
    before: usize,
    after: usize,
    limit_before: Option<u64>,
    limit_after: Option<u64>,
}

/// The pauses in force and the first meter's limit, if `process` runs an attempt.
fn pause_state(process: &Process) -> (usize, Option<u64>) {
    process.attempt.as_ref().map_or((0, None), |attempt| {
        (
            attempt.pauses.len(),
            attempt.meters.first().map(|meter| meter.limit),
        )
    })
}

/// Steps the doIt `source` with `Interpreter::step` to its end and answers its value with every
/// change of its pauses.
fn pause_changes(s: &mut Session, source: &str) -> (Oop, Vec<PauseChange>) {
    let mut process = s.spawn(source);
    let mut changes = Vec::new();
    for _ in 0..10_000_000 {
        let (before, limit_before) = pause_state(&process);
        let step = s.interp.step(&mut s.heap, &mut process);
        let (after, limit_after) = pause_state(&process);
        if before != after {
            changes.push(PauseChange {
                steps: process.steps,
                before,
                after,
                limit_before,
                limit_after,
            });
        }
        match step {
            Step::Continue | Step::Yield => {}
            Step::Done(value) => return (value, changes),
            other => panic!("{source}: {other:?}\n{}", s.transcript.lock().unwrap()),
        }
    }
    panic!("{source}: never finished")
}

/// The meter's limit at its end equals its limit at its beginning moved by the pause's steps.
fn assert_one_pause_moves_the_limit(changes: &[PauseChange], what: &str) {
    assert_eq!(changes.len(), 2, "{what}: {changes:?}");
    let (begin, end) = (changes[0], changes[1]);
    assert_eq!(
        (begin.before, begin.after, end.before, end.after),
        (0, 1, 1, 0)
    );
    assert_eq!(
        begin.limit_before, begin.limit_after,
        "{what}: a pause moves no limit"
    );
    let (Some(limit), Some(moved)) = (begin.limit_after, end.limit_after) else {
        panic!("{what}: no meter: {changes:?}");
    };
    assert_eq!(
        moved,
        limit + (end.steps - begin.steps),
        "{what}: moved by exactly the pause's steps {changes:?}"
    );
}

#[test]
fn a_pause_ends_at_the_right_count_on_every_exit() {
    // B.12 as amended again (T47): a pause of key K moves the meters carrying K by exactly the
    // steps between its beginning and its end, whatever ends it — a return, a non-local return
    // through its `ensure:` end, an exception whose handler lies outside it (the handler search
    // ends the pause as it moves below the pause's activation, and the bracket's end then does
    // nothing), an exception handled inside it (no end until the block returns).
    let cases = [
        (
            "a return",
            "| key | key := IdentityObject new. Transaction atomic: [ \
               Transaction stepLimit: 300 key: key during: [ \
                 Transaction uncounted: [ 1 to: 2000 do: [ :i | i ] ] key: key. 7 ] ]",
        ),
        (
            "a non-local return",
            "| key | key := IdentityObject new. Transaction atomic: [ \
               Transaction stepLimit: 300 key: key during: [ \
                 Transaction uncounted: [ 1 to: 2000 do: [ :i | i ]. ^ 7 ] key: key. 8 ] ]",
        ),
        (
            "a handler outside",
            "| key | key := IdentityObject new. Transaction atomic: [ \
               Transaction stepLimit: 300 key: key during: [ \
                 [ Transaction uncounted: [ 1 to: 2000 do: [ :i | i ]. Error signal. 9 ] \
                     key: key ] \
                   on: Error do: [ :e | e return: 7 ] ] ]",
        ),
        (
            "a handler inside",
            "| key | key := IdentityObject new. Transaction atomic: [ \
               Transaction stepLimit: 300 key: key during: [ \
                 Transaction uncounted: [ \
                   [ 1 to: 2000 do: [ :i | i ]. Error signal ] \
                     on: Error do: [ :e | e return: 7 ] ] \
                   key: key ] ]",
        ),
    ];
    for (what, source) in cases {
        let mut s = Session::open(1);
        let (answer, changes) = pause_changes(&mut s, source);
        assert_eq!(answer, int(7), "{what}");
        assert_one_pause_moves_the_limit(&changes, what);
        assert_eq!(s.heap.open_attempt(), None);
    }
    // Nested pauses of one key: the meter counts again at the outer end, moved once by the
    // outer pause's whole span; the inner end moves nothing.
    let mut s = Session::open(1);
    let (answer, changes) = pause_changes(
        &mut s,
        "| key | key := IdentityObject new. Transaction atomic: [ \
           Transaction stepLimit: 300 key: key during: [ \
             Transaction uncounted: [ \
               Transaction uncounted: [ 1 to: 500 do: [ :i | i ] ] key: key. \
               1 to: 500 do: [ :i | i ]. 7 ] key: key ] ]",
    );
    assert_eq!(answer, int(7));
    let shape: Vec<(usize, usize)> = changes.iter().map(|c| (c.before, c.after)).collect();
    assert_eq!(shape, [(0, 1), (1, 2), (2, 1), (1, 0)], "{changes:?}");
    let limit = changes[0].limit_after.unwrap();
    assert_eq!(
        changes[2].limit_after,
        Some(limit),
        "the inner end moves nothing"
    );
    assert_eq!(
        changes[3].limit_after,
        Some(limit + changes[3].steps - changes[0].steps)
    );
}

/// A pause of 2,000 iterations under a limit of 300 steps, then a loop the limit ends.
const PAUSED_REGION: &str = "| key var n failure | key := IdentityObject new. n := 0. \
     failure := [ Transaction atomic: [ \
         Transaction stepLimit: 300 key: key during: [ \
           Transaction uncounted: [ 1 to: 2000 do: [ :i | n := n + 1 ] ] key: key. \
           Checkpoint reach: #stepchargeAfterPause. \
           [ true ] whileTrue: [ n := n + 1 ] ] ] ] \
       on: TransactionFailure do: [ :e | e return: e reason ]. \
     { failure. n. RuntimeDiagnostics checkpointTrace count: [ :x | x == #stepchargeAfterPause ] }";

#[test]
fn a_pause_runs_past_the_limit_and_the_steps_after_it_count_exactly() {
    // B.12 as amended again (T47): a block of far more steps than the limit runs inside a pause
    // of the meter's key, and the steps after it are counted from where the meter stood: with
    // quanta of 1, 7 and 997 steps, one call for the whole run and the one-step API the process
    // ends after the same number of steps, and under a quantum of one the call that aborts begins
    // exactly at the moved limit.
    let mut totals = Vec::new();
    for quantum in [1u32, 7, 997, u32::MAX] {
        let mut s = Session::open(1);
        let mut process = s.spawn(PAUSED_REGION);
        let mut aborted_at = None;
        let answer = run_for_quanta(
            &mut s,
            &mut process,
            || quantum,
            |before, _, _, after| {
                if let Some(limit) = before.limit {
                    assert!(before.steps <= limit, "never past the limit: {before:?}");
                }
                if before.attempt && after.attempt.is_none() {
                    aborted_at = Some(before);
                }
            },
        );
        assert_eq!(text_of(&s, s.heap.slot(answer, 0)), "stepLimit");
        assert_eq!(s.heap.slot(answer, 1), int(0), "rolled back");
        assert_eq!(s.heap.slot(answer, 2), int(1), "the pause ran to its end");
        if quantum == 1 {
            let before = aborted_at.expect("the attempt ended in a call");
            assert_eq!(
                Some(before.steps),
                before.limit,
                "the abort at the moved limit"
            );
        }
        totals.push(process.steps);
    }
    let mut s = Session::open(1);
    let (answer, changes) = pause_changes(&mut s, PAUSED_REGION);
    assert_eq!(text_of(&s, s.heap.slot(answer, 0)), "stepLimit");
    assert_one_pause_moves_the_limit(&changes, "the paused region");
    let mut s = Session::open(1);
    let mut process = s.spawn(PAUSED_REGION);
    for _ in 0..10_000_000 {
        match s.interp.step(&mut s.heap, &mut process) {
            Step::Continue | Step::Yield => {}
            Step::Done(_) => break,
            other => panic!("the stepped process ended: {other:?}"),
        }
    }
    totals.push(process.steps);
    assert!(
        totals.windows(2).all(|w| w[0] == w[1]),
        "one total whatever the quantum: {totals:?}"
    );
}

/// The reason, as text, that `source` — a doIt answering a TransactionFailure's reason or a
/// marker Symbol — answers.
fn reason_of(source: &str) -> String {
    let mut s = Session::open(1);
    let pid = s.admit(source);
    let answer = match s.run(pid) {
        Run::Done(answer) => answer,
        other => panic!("{source}: {other:?}\n{}", s.transcript.lock().unwrap()),
    };
    assert_eq!(s.heap.open_attempt(), None);
    text_of(&s, answer)
}

#[test]
fn a_pause_of_another_key_and_an_inner_keyless_limit_still_count() {
    // B.12 as amended again (T47): a pause lifts only the meters carrying its key — under another
    // key the limit ends the loop inside the pause —; a limit opened inside the pause without a
    // key counts as before; a pause outside an attempt, or with no meter, just runs its block.
    let wrap = |body: &str| {
        format!(
            "| key other | key := IdentityObject new. other := IdentityObject new. \
             [ Transaction atomic: [ Transaction stepLimit: 300 key: key during: [ {body} ] ] ] \
               on: TransactionFailure do: [ :e | e return: e reason ]"
        )
    };
    assert_eq!(
        reason_of(&wrap(
            "Transaction uncounted: [ 1 to: 2000 do: [ :i | i ] ] key: other. #completed"
        )),
        "stepLimit"
    );
    assert_eq!(
        reason_of(&wrap(
            "Transaction uncounted: [ \
               Transaction stepLimit: 100 during: [ [ true ] whileTrue: [ ] ] ] \
               key: key. #completed"
        )),
        "stepLimit"
    );
    assert_eq!(
        reason_of(&wrap(
            "Transaction uncounted: [ 1 to: 2000 do: [ :i | i ] ] key: key. #completed"
        )),
        "completed"
    );
    // A second meter under another key keeps counting inside the pause of the first key.
    assert_eq!(
        reason_of(
            "| key other | key := IdentityObject new. other := IdentityObject new. \
             [ Transaction atomic: [ Transaction stepLimit: 400 key: other during: [ \
                 Transaction stepLimit: 100000 key: key during: [ \
                   Transaction uncounted: [ 1 to: 2000 do: [ :i | i ] ] key: key. \
                   #completed ] ] ] ] \
               on: TransactionFailure do: [ :e | e return: e reason ]"
        ),
        "stepLimit"
    );
    assert_eq!(
        reason_of(
            "| key | key := IdentityObject new. \
             (Transaction uncounted: [ 3 + 4 ] key: key) = 7 \
               ifTrue: [ (Transaction atomic: [ Transaction uncounted: [ #inside ] key: key ]) ] \
               ifFalse: [ #wrong ]"
        ),
        "inside"
    );
}

#[test]
fn a_charge_reaching_the_limit_ends_the_attempt_at_the_charge() {
    // B.12 as amended again (T47): a charge that reaches the limit ends the attempt at once with
    // `#stepLimit` — no handler, `ensure:` or `ifCurtailed:` block inside runs, never retried —,
    // inside a pause of its key too; a charge of another key, outside an attempt or with no meter
    // does nothing; a charge below the limit lowers it by exactly its count.
    let source = "| key owned failure | key := IdentityObject new. owned := Array with: #entry. \
         failure := [ Transaction atomic: [ owned at: 1 put: #tentative. \
             Transaction stepLimit: 1000 key: key during: [ \
               [ [ [ Transaction chargeSteps: 5000 key: key. #charged ] \
                   on: Error do: [ :e | Checkpoint reach: #stepchargeHandler ] ] \
                 ensure: [ Checkpoint reach: #stepchargeCleanup ] ] \
                 ifCurtailed: [ Checkpoint reach: #stepchargeCleanup ] ] ] ] \
           on: TransactionFailure do: [ :e | e return: e ]. \
         { failure reason. owned at: 1. \
           RuntimeDiagnostics checkpointTrace count: [ :x | \
             x == #stepchargeHandler or: [ x == #stepchargeCleanup ] ]. \
           RuntimeDiagnostics checkpointTrace count: [ :x | x == #atomicRetrying ] }";
    let mut s = Session::open(1);
    let pid = s.admit(source);
    let answer = match s.run(pid) {
        Run::Done(answer) => answer,
        other => panic!("{other:?}\n{}", s.transcript.lock().unwrap()),
    };
    assert_eq!(text_of(&s, s.heap.slot(answer, 0)), "stepLimit");
    assert_eq!(text_of(&s, s.heap.slot(answer, 1)), "entry", "rolled back");
    assert_eq!(
        s.heap.slot(answer, 2),
        int(0),
        "no handler and no cleanup inside ran"
    );
    assert_eq!(s.heap.slot(answer, 3), int(0), "never retried");
    assert_eq!(s.heap.open_attempt(), None);
    let wrap = |body: &str| {
        format!(
            "| key other | key := IdentityObject new. other := IdentityObject new. \
             [ Transaction atomic: [ Transaction stepLimit: 1000 key: key during: [ {body} ] ] ] \
               on: TransactionFailure do: [ :e | e return: e reason ]"
        )
    };
    assert_eq!(
        reason_of(&wrap(
            "Transaction uncounted: [ Transaction chargeSteps: 1000 key: key. #charged ] key: key"
        )),
        "stepLimit",
        "inside a pause of its key"
    );
    assert_eq!(
        reason_of(&wrap(
            "(Transaction chargeSteps: 5000 key: other) isNil ifTrue: [ #uncharged ]"
        )),
        "uncharged"
    );
    assert_eq!(
        reason_of(
            "| key | key := IdentityObject new. \
             ((Transaction chargeSteps: 5000 key: key) isNil \
               and: [ (Transaction atomic: [ Transaction chargeSteps: 5000 key: key ]) isNil ]) \
               ifTrue: [ #nothing ] ifFalse: [ #wrong ]"
        ),
        "nothing"
    );
    // A charge of 100 below the limit: the meter's limit falls by exactly 100 at the charge.
    let mut s = Session::open(1);
    let mut process = s.spawn(
        "| key | key := IdentityObject new. Transaction atomic: [ \
           Transaction stepLimit: 1000 key: key during: [ \
             Transaction chargeSteps: 100 key: key. 7 ] ]",
    );
    step_until(&mut s, &mut process, |p| {
        p.attempt.as_ref().is_some_and(|a| !a.meters.is_empty())
    });
    let limit = process.attempt.as_ref().unwrap().meters[0].limit;
    step_until(&mut s, &mut process, |p| {
        p.attempt
            .as_ref()
            .is_none_or(|a| a.meters.first().is_none_or(|m| m.limit != limit))
    });
    assert_eq!(
        process.attempt.as_ref().unwrap().meters[0].limit,
        limit - 100
    );
}

#[test]
fn pauses_and_charges_never_move_a_quantum_boundary() {
    // B.12 as amended again (T47): each pause, each end and each charge re-reads the clamp
    // through `Step::ModeSwitch` without ending the quantum: driven through `run_for` with quanta
    // drawn as the reference executor draws them, through two hundred pauses and charges that
    // reach no limit and then a charge that does, every call that answers `Step::Yield` spends
    // exactly its budget. The same program under the reference executor answers the same.
    const SOURCE: &str = "| key first second | key := IdentityObject new. \
         first := Transaction atomic: [ | var sum | sum := 0. \
             Transaction stepLimit: 100000 key: key during: [ \
               1 to: 200 do: [ :i | \
                 sum := sum + (Transaction uncounted: [ 1 to: 30 do: [ :j | j ]. i ] key: key). \
                 Transaction chargeSteps: 1 key: key ] ]. \
             sum ]. \
         second := [ Transaction atomic: [ \
             Transaction stepLimit: 500 key: key during: [ \
               Transaction uncounted: [ 1 to: 1000 do: [ :j | j ] ] key: key. \
               Transaction chargeSteps: 600 key: key. 0 ] ] ] \
           on: TransactionFailure do: [ :e | e return: 7 ]. \
         first + second";
    for seed in 1..=4u64 {
        let mut s = Session::open(seed);
        let mut process = s.spawn(SOURCE);
        let mut state = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
        let mut quantum = move || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            1 + (state % 1024) as u32
        };
        let answer = run_for_quanta(
            &mut s,
            &mut process,
            &mut quantum,
            |before, budget, step, after| {
                if *step == Step::Yield {
                    assert_eq!(
                        after.steps - before.steps,
                        u64::from(budget),
                        "seed {seed}: the quantum spent whole"
                    );
                }
            },
        );
        assert_eq!(answer, int(200 * 201 / 2 + 7), "seed {seed}");
        let mut s = Session::open(seed);
        assert_eq!(s.int(SOURCE), 200 * 201 / 2 + 7, "seed {seed}");
    }
}

/// A pause and a charge in a loop that yields, so that the parallel executor's workers take the
/// process in turn with its meters and pauses: the pause completes past the limit, and the
/// charge then ends the attempt, rolled back.
fn pause_and_charge_roll_back(s: &mut Session) {
    assert_eq!(
        s.int(
            "| key owned var n result | key := IdentityObject new. \
             owned := Array with: #entry. n := 0. \
             result := [ Transaction atomic: [ owned at: 1 put: #tentative. \
                 Transaction stepLimit: 3000 key: key during: [ \
                   Transaction uncounted: [ 1 to: 400 do: [ :i | n := n + 1. Processor yield ] ] \
                     key: key. \
                   owned at: 1 put: n. \
                   Transaction chargeSteps: 3000 key: key. #charged ] ] ] \
               on: TransactionFailure do: [ :e | e return: e reason ]. \
             (result == #stepLimit and: [ (owned at: 1) == #entry and: [ n = 0 ] ]) \
               ifTrue: [ 1 ] ifFalse: [ 0 ]"
        ),
        1,
        "{}",
        s.transcript.lock().unwrap()
    );
    assert_eq!(s.heap.open_attempt(), None);
}

#[test]
fn pauses_and_charges_under_both_executors() {
    // B.12 as amended again, B.8 (T47): the meters, their keys and the pauses live in the
    // attempt's record and move with the process between workers.
    let mut s = Session::open(1);
    pause_and_charge_roll_back(&mut s);
    assert_eq!(s.collect(), 0);
    let (mut s, pool) = open_parallel(4);
    pause_and_charge_roll_back(&mut s);
    drop(pool);
    assert_eq!(s.collect(), 0);
}

#[test]
fn keys_anyone_can_name_are_refused() {
    // B.12 as amended again (T47): a key is a capability — every row that takes one refuses an
    // immediate, nil, a Boolean, a value (a Symbol, a String, a Float), a read-only identity
    // object (a literal Array) and a class with InvalidArgument at the send, inside a transaction
    // and outside one; a fresh object is accepted.
    for key in [
        "nil", "true", "3", "$a", "#sym", "'text'", "1.5", "#(1 2)", "Object",
    ] {
        let source = format!(
            "| var refused | refused := 0. \
             [ Transaction atomic: [ Transaction stepLimit: 10 key: {key} during: [ 1 ] ] ] \
               on: InvalidArgument do: [ :e | refused := refused + 1 ]. \
             [ Transaction uncounted: [ 1 ] key: {key} ] \
               on: InvalidArgument do: [ :e | refused := refused + 1 ]. \
             [ Transaction atomic: [ Transaction uncounted: [ 1 ] key: {key} ] ] \
               on: InvalidArgument do: [ :e | refused := refused + 1 ]. \
             [ Transaction chargeSteps: 1 key: {key} ] \
               on: InvalidArgument do: [ :e | refused := refused + 1 ]. \
             refused"
        );
        let mut s = Session::open(1);
        assert_eq!(s.int(&source), 4, "{key}");
    }
    let mut s = Session::open(1);
    assert_eq!(
        s.int(
            "| key | key := IdentityObject new. \
             Transaction atomic: [ Transaction stepLimit: 10 key: key during: [ 1 ] ]"
        ),
        1
    );
}

#[test]
fn the_keys_survive_collections_and_a_discarded_layers_key_is_never_traced() {
    // B.3 as amended again (T47): a key the attempt allocated is traced with the record, so a
    // pause and a charge still find their meter after collections move it (under collector
    // stress); a meter opened inside an `atomicNested:` layer that is discarded leaves no
    // reference into the layer's discarded chunks for a collection to clear.
    for stress in [false, true] {
        let mut s = Session::open(1);
        s.heap.set_gc_stress(stress);
        assert_eq!(
            s.int(
                "| failure | failure := [ Transaction atomic: [ | key var junk | \
                   key := IdentityObject new. \
                   Transaction stepLimit: 2000 key: key during: [ \
                     junk := (1 to: 50) collect: [ :i | Array new: 40 ]. \
                     Transaction uncounted: [ 1 to: 3000 do: [ :i | i ] ] key: key. \
                     Transaction chargeSteps: 5000 key: key. 0 ] ] ] \
                   on: TransactionFailure do: [ :e | e return: e reason ]. \
                 failure == #stepLimit ifTrue: [ 1 ] ifFalse: [ 0 ]"
            ),
            1,
            "stress {stress}"
        );
        assert_eq!(
            s.int(
                "Transaction atomic: [ | r | \
                   r := [ Transaction atomicNested: [ | k | k := IdentityObject new. \
                       Transaction stepLimit: 1000 key: k during: [ Error signal. 0 ] ] ] \
                     on: Error do: [ :e | e return: 5 ]. \
                   (1 to: 20) collect: [ :i | Array new: 100 ]. \
                   r ]"
            ),
            5,
            "stress {stress}"
        );
        s.heap.set_gc_stress(false);
        assert_eq!(s.collect(), 0, "stress {stress}");
        assert_eq!(s.heap.open_attempt(), None);
    }
}

#[test]
fn a_handler_outside_the_pause_runs_counted() {
    // B.12 as amended again (T47): the handler search for an exception signalled inside a pause
    // ends the pause as it moves below the pause's activation, so a handler outside runs counted
    // — its loop meets the limit —, and a resumption back into the block finds the meter counting;
    // a handler inside the pause leaves it in force.
    let wrap = |body: &str| {
        format!(
            "| key | key := IdentityObject new. \
             [ Transaction atomic: [ Transaction stepLimit: 300 key: key during: [ {body} ] ] ] \
               on: TransactionFailure do: [ :e | e return: e reason ]"
        )
    };
    assert_eq!(
        reason_of(&wrap(
            "[ Transaction uncounted: [ Error signal. #notReturned ] key: key ] \
               on: Error do: [ :e | 1 to: 2000 do: [ :i | i ]. e return: #handled ]"
        )),
        "stepLimit",
        "the handler outside is counted"
    );
    assert_eq!(
        reason_of(&wrap(
            "[ Transaction uncounted: [ Warning signal: 'w'. 1 to: 2000 do: [ :i | i ]. #resumed ] \
               key: key ] on: Warning do: [ :e | e resume: nil ]"
        )),
        "stepLimit",
        "the resumed block is counted"
    );
    assert_eq!(
        reason_of(&wrap(
            "Transaction uncounted: [ \
               [ Error signal ] on: Error do: [ :e | 1 to: 2000 do: [ :i | i ]. e return: nil ]. \
               #handledInside ] key: key"
        )),
        "handledInside"
    );
}

/// Slice WS-WK (ADR-011 B.2, fix notes "WS-WK"; ADR-020 D.1): the owner `wkf` of a transactional
/// operation holds at its second arrival at `#scopeJoinParked` behind `#wkLate`, its member
/// settles, and wakes that are not the release reach it. It holds on without running a step;
/// before the slice its join step found the operation settled and went on.
#[test]
fn a_family_join_held_at_scope_join_parked_woken_before_its_release_holds_on() {
    for seed in 1..=4 {
        let mut s = Session::open(seed);
        assert_eq!(
            s.int(
                "| script | Smalltalk at: #WkLog put: (SharedStorage size: 1 initial: nil). \
                 script := ScheduleScript named: #wkj. \
                 script checkpoint: #scopeJoinParked for: 'wkf' occurrence: 2. \
                 script checkpoint: #wkLate. \
                 script order: #wkLate before: #scopeJoinParked. script install. 0"
            ),
            0
        );
        let owner = s.int(
            "| t | t := Task execute: [ Processor activeProcess name: 'wkf'. \
                (Transaction atomic: [ #(3) parallelCollect: [ :i | \
                    Processor activeProcess name: 'wkm'. i ] ]) first ]. \
             WkLog at: 1 put: t observation. \
             [ (RuntimeDiagnostics processes anySatisfy: [ :row | (row at: 2) = 'wkf' \
                 and: [ (row at: 5) == #checkpoint ] ]) and: [ (RuntimeDiagnostics processes \
                   anySatisfy: [ :row | (row at: 2) = 'wkm' ]) not ] ] \
               whileFalse: [ Processor yield ]. \
             (RuntimeDiagnostics processes detect: [ :row | (row at: 2) = 'wkf' ]) at: 1",
        );
        let owner = Pid(u64::try_from(owner).expect("the owner's pid"));
        wake_for_nothing(&mut s, owner, &format!("seed {seed}"));
        assert!(s.sched.holds_at_checkpoint(owner, mt_core::CheckpointId(0)));
        assert_eq!(
            s.int("Checkpoint reach: #wkLate. (WkLog at: 1) value"),
            3,
            "seed {seed}: released"
        );
        assert_eq!(s.sched.uninstall_script(), Some(true), "seed {seed}");
    }
}

/// Wakes the parked `pid` for nothing three times: each time it parks again without having run a
/// step.
fn wake_for_nothing(s: &mut Session, pid: Pid, context: &str) {
    let parked = |s: &Session| {
        s.sched
            .with_process(pid, |p| (p.steps, p.wait_edge))
            .filter(|(_, edge)| edge.is_some())
    };
    let before = parked(s).unwrap_or_else(|| panic!("{context}: the process is parked"));
    for _ in 0..3 {
        assert!(s.sched.wake(pid), "{context}: the process was parked");
        let limit = std::time::Instant::now() + std::time::Duration::from_secs(600);
        while s.sched.slot(pid).map(|slot| slot.state()) != Some(SlotState::Waiting)
            || parked(s).is_none()
        {
            assert!(
                std::time::Instant::now() < limit,
                "{context}: it never parked again: {:?}",
                s.sched.slot(pid).map(|slot| slot.state())
            );
            let run =
                Executor::new(&mut s.interp, &mut s.heap).run_until(pid, Some(10_000), Some(limit));
            assert!(
                matches!(run, Run::Looped | Run::Deadlock(_)),
                "{context}: it ended instead of parking: {run:?}"
            );
        }
        assert_eq!(parked(s), Some(before), "{context}: no step ran");
    }
}

/// A transaction of two members `C0` and `C1` run by the task `owner`: C0 held at `#wkHeld` until
/// `#wkLate`, C1, a candidate, waiting for its turn meanwhile (`WkLog at: 1` the task's
/// observation, `at: 2` its cancellation, `at: 3` what the members' method notes). Answers C1's
/// pid.
fn a_waiting_candidate(s: &mut Session, members: &str) -> Pid {
    assert_eq!(
        s.int(
            "| script log | log := SharedStorage size: 4 initial: 0. \
             log at: 3 put: (SharedStorage size: 3 initial: nil). \
             Smalltalk at: #WkLog put: log. \
             script := ScheduleScript named: #wkCandidate. \
             script checkpoint: #wkHeld for: 'C0' occurrence: 1. script checkpoint: #wkLate. \
             script order: #wkLate before: #wkHeld. script install. 0"
        ),
        0
    );
    let source = format!(
        "| t | t := Task execute: [ {members} ]. WkLog at: 1 put: t observation. \
         WkLog at: 2 put: t cancellation. \
         [ RuntimeDiagnostics processes anySatisfy: [ :row | (row at: 2) = 'C1' \
             and: [ (row at: 4) == #waiting and: [ (row at: 5) == #turn ] ] ] ] \
           whileFalse: [ Processor yield ]. \
         (RuntimeDiagnostics processes detect: [ :row | (row at: 2) = 'C1' ]) at: 1"
    );
    Pid(u64::try_from(s.int(&source)).expect("C1's pid"))
}

/// How many arrivals at `name` the script's trace holds.
fn arrivals(s: &Session, name: &str) -> usize {
    let trace = s.sched.script_status().trace;
    trace.iter().filter(|each| *each == name).count()
}

/// The three places a candidate waits for its turn at: a primitive's access of storage a
/// preceding position's grant holds, a bytecode's access of such a box (J.3), and a nested
/// admission (H.6). Each holds C0 at `#wkHeld`, runs C1 beside it and answers `#done`.
const WK_WAITS: [(&str, &str); 3] = [
    (
        "a primitive's access",
        "TransactionalCollectionTest grantedMembersIn: 'wkOwner' count: 2 reading: 1 \
         hold: #wkHeld out: (WkLog at: 3)",
    ),
    (
        "a bytecode's access",
        "| shared boxes lent answers | shared := SharedRegion create. \
         boxes := shared allocateDuring: [ \
             Array with: TransactionalBoxFixture new with: TransactionalBoxFixture new ]. \
         lent := (boxes collect: [ :box | shared registerSubregionContaining: { box } ]) asArray. \
         answers := Transaction atomic: [ (#(1 2) parallelCollect: [ :position | \
             TransactionalCollectionTest nameAndNoteAt: position - 1. \
             TransactionalCollectionTest note: 'started C' , (position - 1) printString. \
             position = 1 ifTrue: [ Checkpoint reach: #wkHeld. (boxes at: 1) contents: 7. 0 ] \
               ifFalse: [ (boxes at: 1) contents ] ] \
             under: (BorrowRequest exclusiveEach: lent)) asArray ]. \
         (answers at: 2) = 7 ifTrue: [ #done ] ifFalse: [ #early ]",
    ),
    (
        "a nested admission",
        "| answers | answers := Transaction atomic: [ (#(1 2) parallelCollect: [ :position | \
             TransactionalCollectionTest nameAndNoteAt: position - 1. \
             TransactionalCollectionTest note: 'started C' , (position - 1) printString. \
             position = 1 ifTrue: [ Checkpoint reach: #wkHeld ]. \
             (#(5) parallelCollect: [ :x | x ]) first ]) asArray ]. \
         (answers at: 2) = 5 ifTrue: [ #done ] ifFalse: [ #early ]",
    ),
];

/// Slice WS-WK (ADR-020 J.3, H.6; ADR-011 B.2): a candidate woken for nothing waits on for its
/// turn without running a step, and its turn still promotes it: it ran once, nothing was
/// invalidated. Before the slice each such wake executed its access again, and one that came
/// after the preceding position's grant had returned and before the turn's flag was set let it
/// through as a candidate, to be invalidated and run a second time. Without Level 0 and in both
/// its forms, under the reference executor at seeds 1 to 4 and under the parallel one.
#[test]
fn a_candidate_woken_for_nothing_waits_on_for_its_turn() {
    let check = |s: &mut Session, form: Level0Form, members: &str, context: &str| {
        s.interp.world.set_level0_form(form);
        let candidate = a_waiting_candidate(s, members);
        wake_for_nothing(s, candidate, context);
        assert_eq!(
            s.int(
                "Checkpoint reach: #wkLate. \
                 (WkLog at: 1) value == #done ifTrue: [ 1 ] ifFalse: [ 0 ]"
            ),
            1,
            "{context}"
        );
        assert_eq!(arrivals(s, "started C1"), 1, "{context}: C1 ran once");
        assert_eq!(arrivals(s, "childPromoted"), 1, "{context}");
        assert_eq!(arrivals(s, "childInvalidated"), 0, "{context}");
        assert_eq!(s.sched.uninstall_script(), Some(true), "{context}");
    };
    for form in [Level0Form::Off, Level0Form::Restricted, Level0Form::Broad] {
        for (wait, members) in WK_WAITS {
            for seed in 1..=4 {
                let mut s = Session::open(seed);
                check(
                    &mut s,
                    form,
                    members,
                    &format!("{wait}, {form:?}, seed {seed}"),
                );
            }
            let (mut s, pool) = open_parallel(4);
            check(
                &mut s,
                form,
                members,
                &format!("{wait}, {form:?}, 4 workers"),
            );
            drop(pool);
        }
    }
}

/// Slice WS-WK (ADR-020 E.3, J.3): what else ends a candidate's wait still does after a wake for
/// nothing. Its owner's cancellation reaches it beside the held C0, and the transaction ends
/// cancelled; a doom — C0 reads the cell its parent read, stale since — abandons it, and the
/// transaction runs again.
#[test]
fn a_cancellation_and_a_doom_end_a_candidates_wait_after_a_wake_for_nothing() {
    for seed in 1..=4 {
        let mut s = Session::open(seed);
        let candidate = a_waiting_candidate(&mut s, WK_WAITS[2].1);
        wake_for_nothing(&mut s, candidate, &format!("seed {seed}"));
        assert_eq!(
            s.int(
                "(WkLog at: 2) cancel. [ (WkLog at: 1) isPending ] whileTrue: [ Processor yield ]. \
                 (WkLog at: 1) isCancelled ifTrue: [ 1 ] ifFalse: [ 0 ]"
            ),
            1,
            "seed {seed}: cancelled"
        );
        assert_eq!(arrivals(&s, "childPromoted"), 0, "seed {seed}");
        assert_eq!(s.sched.uninstall_script(), Some(false), "seed {seed}");

        let mut s = Session::open(seed);
        let candidate = a_waiting_candidate(
            &mut s,
            "| answers | answers := Transaction atomic: [ | seen | seen := WkLog at: 4. \
                 (#(1 2) parallelCollect: [ :position | \
                     TransactionalCollectionTest nameAndNoteAt: position - 1. \
                     TransactionalCollectionTest note: 'started C' , (position - 1) printString. \
                     position = 1 \
                       ifTrue: [ Checkpoint reach: #wkHeld. seen + (WkLog at: 4) ] \
                       ifFalse: [ (#(5) parallelCollect: [ :x | x ]) first ] ]) asArray ]. \
             answers = #(4 5) asArray ifTrue: [ #done ] ifFalse: [ #stale ]",
        );
        wake_for_nothing(&mut s, candidate, &format!("seed {seed}"));
        assert_eq!(
            s.int(
                "WkLog at: 4 put: 2. Checkpoint reach: #wkLate. \
                 (WkLog at: 1) value == #done ifTrue: [ 1 ] ifFalse: [ 0 ]"
            ),
            1,
            "seed {seed}: doomed and run again"
        );
        assert!(arrivals(&s, "familyDoomed") > 0, "seed {seed}");
        assert_eq!(arrivals(&s, "started C1"), 2, "seed {seed}");
        assert_eq!(s.sched.uninstall_script(), Some(true), "seed {seed}");
    }
}

/// A host whose output waits, as one whose reader does not read: a piece that begins with `waits`, and
/// a report, returns once the checkpoint `until` was passed. It passes `hostWaits` and `hostReturns`
/// itself, at the beginning and at the end of the wait.
struct WaitingHost {
    sched: Arc<Scheduler>,
    transcript: Arc<Mutex<String>>,
    until: &'static str,
}

impl WaitingHost {
    fn wait(&self) {
        let begun = std::time::Instant::now();
        self.sched.pass_if_unscripted("hostWaits");
        let passed = || {
            let trace = self.sched.script_status().trace;
            trace.iter().any(|name| name == self.until)
        };
        while !passed() {
            if begun.elapsed() > std::time::Duration::from_secs(600) {
                self.transcript.lock().unwrap().push_str("for ever");
                return;
            }
            std::thread::yield_now();
        }
        self.sched.pass_if_unscripted("hostReturns");
    }
}

impl Host for WaitingHost {
    fn transcript_write(&mut self, bytes: &[u8]) {
        if bytes.starts_with(b"waits") {
            self.wait();
        }
        self.transcript
            .lock()
            .unwrap()
            .push_str(&String::from_utf8_lossy(bytes));
    }

    fn report_unhandled(&mut self, report: &str) {
        self.wait();
        self.transcript.lock().unwrap().push_str(report);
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

/// Two workers, one of them in a call of the host that returns once `until` was passed: `caller`, the
/// body of a task, makes it and passes `returned` when it is back. A transaction is discarded 32 times
/// and then runs alone (`ConformanceProgressTest`), does what `reads` says, passes `alone`, goes on for
/// 2000 yields, which is less than a pause, passes `aloneEnds` and is established. Both can use the
/// storage `shared`. Answers the number of the attempt that was published, the checkpoints in the
/// order of their passes, and the transcript.
///
/// It did run alone: the disturber, which is ready all the time, changes nothing in attempt 33 until
/// `aloneEnds`.
fn alone_beside_a_waiting_call(
    until: &'static str,
    caller: &str,
    reads: &str,
) -> (i64, Vec<String>, String) {
    let (mut s, pool) = open_parallel_with(2, move |sched, transcript| {
        Box::new(WaitingHost {
            sched: Arc::clone(sched),
            transcript: Arc::clone(transcript),
            until,
        })
    });
    // The processes and the host read the trace, which the parallel executor keeps once it is asked
    // for. The image is not booted, so the writer hands its text to the host itself.
    s.sched.clear_trace();
    let program = format!(
        "| bytes done shared writer disturber published | \
         shared := SharedStorage size: 1 initial: nil. \
         bytes := SharedRegion create allocateDuring: [ ByteBuffer new: 384 ]. \
         done := SharedStorage size: 1 initial: 0. \
         writer := Task execute: [ {caller} ]. \
         ConformanceProgressTest waitForPass: #hostWaits. \
         disturber := Task execute: [ ConformanceProgressTest scatterOver: bytes until: done ]. \
         published := ConformanceProgressTest increment: bytes whenAlone: [ \
           {reads}. \
           ConformanceProgressTest note: #alone. \
           2000 timesRepeat: [ Processor yield ]. \
           ConformanceProgressTest note: #aloneEnds ]. \
         ConformanceProgressTest note: #established. \
         done at: 1 put: 1. \
         writer observation value. \
         disturber observation value. \
         published"
    );
    let published = s.int(&program);
    drop(pool);
    let transcript = s.transcript.lock().unwrap().clone();
    let trace: Vec<String> = s.sched.script_status().trace.to_vec();
    let changes = trace[..passed_at(&trace, "aloneEnds")]
        .iter()
        .filter(|name| *name == "disturbed");
    assert_eq!(changes.count(), 32, "{trace:?}");
    (published, trace, transcript)
}

/// A host whose output waits until no pause stands; how long that took.
struct PausedHost {
    precedence: Arc<OnceLock<Arc<mt_authority::precedence::Precedence>>>,
    waited: Arc<Mutex<Option<std::time::Duration>>>,
}

impl Host for PausedHost {
    fn transcript_write(&mut self, _bytes: &[u8]) {
        let precedence = self.precedence.get().expect("the session is open");
        let begun = std::time::Instant::now();
        while !precedence.pauses().none() && begun.elapsed().as_secs() < 20 {
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        *self.waited.lock().unwrap() = Some(begun.elapsed());
    }

    fn report_unhandled(&mut self, _report: &str) {}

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

/// §16.8.2 (ADR-011, "An idle worker sleeps until it is woken"): a pause ends when nothing else can
/// run, which is so from the moment the last process that runs goes into a call of the host. The
/// other worker sleeps by then, and is woken to see it.
#[test]
fn a_pause_ends_beside_a_sleeping_worker_when_the_last_process_calls_the_host() {
    use mt_authority::precedence::{Answer, HOLD_AFTER};
    let precedence = Arc::new(OnceLock::new());
    let waited = Arc::new(Mutex::new(None));
    let (mut s, pool) = open_parallel_with(2, |_, _| {
        Box::new(PausedHost {
            precedence: Arc::clone(&precedence),
            waited: Arc::clone(&waited),
        })
    });
    let stands = Arc::clone(s.interp.authority.precedence());
    assert!(precedence.set(Arc::clone(&stands)).is_ok());
    s.sched.clear_trace();
    let sched = Arc::clone(&s.sched);
    let transaction = std::thread::spawn(move || {
        // Long enough for the other worker to go to sleep: the process below runs meanwhile.
        std::thread::sleep(std::time::Duration::from_millis(200));
        let age = mt_core::AttemptId(1 << 40);
        let answer = stands.ask(age, Pid(u64::MAX), HOLD_AFTER);
        assert_eq!(answer, Answer::Holds);
        std::thread::sleep(std::time::Duration::from_millis(20));
        assert!(!stands.pauses().none(), "a process runs");
        sched.pass_if_unscripted("paused");
    });
    let program = "ConformanceProgressTest waitForPass: #paused. Transcript primWrite: 'waits'. 1";
    assert_eq!(s.int(program), 1);
    transaction.join().unwrap();
    drop(pool);
    let waited = waited.lock().unwrap().expect("the host was called");
    assert!(waited.as_millis() < 500, "the pause stood for {waited:?}");
}

/// ADR-011, "An idle worker sleeps until it is woken": a timer of a process that has ended is the
/// last thing the host's worker waits for. It fires for nobody, on whichever worker keeps the
/// deadline, and the deadlock is reported then.
///
/// A wake that is lost shows in the test build `idle-events-only` alone, whose sleeps end by
/// themselves after ten minutes. In the others that takes a second, and a busy machine was as late
/// as that with every wake in its place (1,485 ms, where no sleep could end by itself), so the time
/// says nothing there.
#[test]
fn a_deadlock_is_reported_when_the_last_timer_fires_for_nobody() {
    // Which worker keeps the deadline is chance; where it is the host's own, nobody has to wake it.
    for _ in 0..6 {
        let (mut s, pool) = open_parallel(3);
        let pid = s.admit(
            "| sleeper | sleeper := Task execute: [ Checkpoint reach: #sleeps. SystemClock sleepMillis: 500 ]. \
             Checkpoint await: #sleeps. SystemClock sleepMillis: 50. sleeper cancel. Checkpoint await: #never",
        );
        let begun = std::time::Instant::now();
        let run = s.run(pid);
        let elapsed = begun.elapsed().as_millis();
        let Run::Deadlock(report) = run else {
            panic!("{run:?}")
        };
        assert!(report.contains("awaiting #never"), "{report}");
        assert!((450..30_000).contains(&elapsed), "after {elapsed} ms");
        drop(pool);
    }
}

/// A host that notes when the Transcript was written to.
struct ClockHost(Arc<Mutex<Option<std::time::Instant>>>);

impl Host for ClockHost {
    fn transcript_write(&mut self, _bytes: &[u8]) {
        *self.0.lock().unwrap() = Some(std::time::Instant::now());
    }

    fn report_unhandled(&mut self, _report: &str) {}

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

/// ADR-011, "An idle worker sleeps until it is woken": the worker that kept a deadline runs the
/// process it wakes, for longer than the host looks, and the process parks for good then. The host
/// hears of it from that worker, or is that worker itself, and doesn't sleep out its backstop: the
/// build `idle-events-only` tells, as above.
#[test]
fn a_deadlock_after_a_timer_and_a_long_run_is_reported_at_once() {
    for workers in [1, 2, 4] {
        let parked = Arc::new(Mutex::new(None));
        let (mut s, pool) =
            open_parallel_with(workers, |_, _| Box::new(ClockHost(Arc::clone(&parked))));
        for _ in 0..3 {
            let pid = s.admit(
                "SystemClock sleepMillis: 100. 1 to: 3000000 do: [ :i | i * i ]. \
                 Transcript primWrite: 'parks'. Checkpoint await: #never",
            );
            let run = s.run(pid);
            assert!(matches!(run, Run::Deadlock(_)), "{run:?}");
            let late = parked.lock().unwrap().take().unwrap().elapsed();
            assert!(late.as_secs() < 30, "{workers} workers: {late:?} later");
        }
        drop(pool);
    }
}

/// §16.8.2: the process that the host waits for was the last that ran, so nothing can run from its
/// end on, and a pause that stands ends. The host leaves its loop without a look at that; the other
/// worker sleeps, and is woken for it, by the settlement and by the host as it leaves. Where both wakes
/// are lost the build `idle-events-only` tells: here the worker's backstop ends the pause after a second,
/// which a busy machine takes too.
#[test]
fn a_pause_ends_when_the_host_leaves_beside_a_sleeping_worker() {
    use mt_authority::precedence::{Answer, HOLD_AFTER};
    let (mut s, pool) = open_parallel(2);
    let precedence = Arc::clone(s.interp.authority.precedence());
    let asks = Arc::clone(&precedence);
    s.sched.clear_trace();
    let sched = Arc::clone(&s.sched);
    let transaction = std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(200));
        let age = mt_core::AttemptId(1 << 40);
        assert_eq!(asks.ask(age, Pid(u64::MAX), HOLD_AFTER), Answer::Holds);
        sched.pass_if_unscripted("paused");
    });
    assert_eq!(s.int("ConformanceProgressTest waitForPass: #paused. 1"), 1);
    let begun = std::time::Instant::now();
    while !precedence.pauses().none() {
        let stood = begun.elapsed();
        assert!(stood.as_secs() < 60, "the pause stands for {stood:?}");
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    transaction.join().unwrap();
    drop(pool);
}

/// A process that writes to the reader that does not read.
const WRITES: &str = "Transcript primWrite: 'waits'. ConformanceProgressTest note: #returned";

/// Where in `trace` the checkpoint `name` was passed first.
fn passed_at(trace: &[String], name: &str) -> usize {
    let at = trace.iter().position(|passed| passed == name);
    at.unwrap_or_else(|| panic!("{name} was not passed: {trace:?}"))
}

/// §16.8.2, §27.2 (ADR-019's amendment "A bound on the discards of a transaction"): a worker whose
/// process waits in the operating system, for a reader that does not read, counts as running nothing.
/// The transaction that has to run alone begins and is established while the call lasts.
#[test]
fn a_transaction_runs_alone_beside_a_call_that_waits_in_the_operating_system() {
    let (published, trace, transcript) = alone_beside_a_waiting_call("established", WRITES, "nil");
    assert_eq!(published, 33, "{trace:?}");
    assert!(transcript.contains("waits"), "{transcript}");
    let order = [
        "hostWaits",
        "alone",
        "aloneEnds",
        "established",
        "hostReturns",
        "returned",
    ];
    assert!(
        order.map(|name| passed_at(&trace, name)).is_sorted(),
        "{trace:?}"
    );
}

/// The call returns while the transaction runs alone: the process that made it goes on only when that
/// is over.
///
/// No checkpoint holds a thread that is in the operating system, so the call may also return after
/// the 2000 yields. Such a round shows nothing, and there is another one.
#[test]
fn a_call_that_returns_beside_a_transaction_running_alone_waits_for_its_end() {
    let (published, trace, transcript) = returning_while_it_runs_alone(WRITES, "nil");
    assert_eq!(published, 33, "{trace:?}");
    assert!(passed_at(&trace, "aloneEnds") < passed_at(&trace, "returned"));
    assert!(transcript.contains("waits"), "{transcript}");
}

/// The same for a send that follows the call with no instruction between them: a write whose value is
/// the call's answer. It would discard the attempt, which has read the storage.
#[test]
fn a_send_after_a_call_that_returns_beside_a_transaction_running_alone_waits() {
    let writes = "shared at: 1 put: (Transcript primWrite: 'waits') basicSize";
    let (published, trace, _) = returning_while_it_runs_alone(writes, "shared at: 1");
    assert_eq!(published, 33, "{trace:?}");
}

/// The same for the unwinding of an exception that nobody handles, whose report is the call: it ends a
/// child and returns what the child has borrowed, on whose suspension the transaction has relied.
#[test]
fn the_unwinding_after_a_report_beside_a_transaction_running_alone_waits() {
    let caller = ends_with_a_borrow("1 / 0");
    let (published, trace, transcript) = returning_while_it_runs_alone(&caller, FINDS_IT_LENT);
    assert!(
        transcript.contains("A child of a task scope ended with ZeroDivide"),
        "{transcript}"
    );
    assert!(
        passed_at(&trace, "aloneEnds") < passed_at(&trace, "leaseReturned"),
        "{trace:?}"
    );
    assert_eq!(published, 33, "{trace:?}");
}

/// A read of the object that `shared` names. While it is lent the read is refused, and the refusal
/// belongs to the attempt's view as a value would (§3.4.1): the object's return makes it stale.
const FINDS_IT_LENT: &str = "[ (shared at: 1) at: 1 ] on: AccessSuspended do: [ :e | e return: 1 ]";

/// The body of a task whose child borrows the object that `shared` names and evaluates `end`, which
/// ends it.
fn ends_with_a_borrow(end: &str) -> String {
    format!(
        "| region lent request | \
         region := SharedRegion create. \
         lent := region allocateDuring: [ Array with: 0 ]. \
         shared at: 1 put: lent. \
         request := BorrowRequest exclusive: (region registerSubregionContaining: {{ lent }}). \
         [ TaskScope run: [ :scope | scope fork: [ {end} ] under: request ] ] \
           on: Error do: [ :e | ConformanceProgressTest note: #failed ]"
    )
}

/// §16.8.2, §10.5: a child that ends fatally, whose report is the call, settles at once, and its borrow
/// returns. It discards one attempt of the transaction at most, which has found the object lent.
#[test]
fn a_process_that_ends_beside_a_transaction_running_alone_discards_one_attempt_at_most() {
    let caller = ends_with_a_borrow("Array new: 300000000");
    let mut discarded = false;
    for _ in 0..10 {
        let (published, trace, transcript) = returning_while_it_runs_alone(&caller, FINDS_IT_LENT);
        assert!(matches!(published, 33 | 34), "{published} {trace:?}");
        let report = "fatal interpreter error";
        assert!(transcript.contains(report), "{transcript}");
        if published == 34 {
            let returned = passed_at(&trace, "leaseReturned");
            assert!(returned < passed_at(&trace, "established"), "{trace:?}");
            discarded = true;
        }
    }
    assert!(
        discarded,
        "the object's return discards the attempt that found it lent"
    );
}

/// §16.8.2, §27.2: the transaction itself ends fatally while it runs alone. The report waits for its
/// reader, who may be held back, so the others go on before it. The disturber plays the reader: it is
/// the only one that could run.
#[test]
fn the_others_go_on_when_a_transaction_that_runs_alone_reports_its_fatal_end() {
    let (mut s, pool) = open_parallel_with(2, move |sched, transcript| {
        Box::new(WaitingHost {
            sched: Arc::clone(sched),
            transcript: Arc::clone(transcript),
            until: "otherRan",
        })
    });
    s.sched.clear_trace();
    let attempts = s.int(
        "| bytes disturber transaction | \
         bytes := SharedRegion create allocateDuring: [ ByteBuffer new: 384 ]. \
         disturber := Task execute: [ \
           Processor activeProcess name: 'disturber'. \
           1 to: 32 do: [ :k | \
             [ (ConformanceProgressTest passesOf: #attempt) >= k ] \
               whileFalse: [ Processor yield ]. \
             bytes at: 8 * k + 2 put: k. \
             ConformanceProgressTest note: #disturbed ]. \
           ConformanceProgressTest waitForPass: #hostWaits. \
           ConformanceProgressTest note: #otherRan ]. \
         transaction := Task execute: [ \
           ConformanceProgressTest increment: bytes whenAlone: [ \
             ConformanceProgressTest note: #alone. \
             Array new: 300000000 ] ]. \
         transaction awaitOutcome. \
         disturber awaitOutcome. \
         ConformanceProgressTest passesOf: #attempt",
    );
    drop(pool);
    let transcript = s.transcript.lock().unwrap().clone();
    let trace: Vec<String> = s.sched.script_status().trace.to_vec();
    assert_eq!(attempts, 33, "{trace:?}");
    assert!(!transcript.contains("for ever"), "{transcript}");
    let report = "fatal interpreter error";
    assert!(transcript.contains(report), "{transcript}");
    let order = ["alone", "hostWaits", "otherRan", "hostReturns"];
    assert!(
        order.map(|name| passed_at(&trace, name)).is_sorted(),
        "{trace:?}"
    );
}

/// The same beside a process that never stops: the reader waits with it in the queue of the worker
/// that makes the report, and the other worker, busy with the one, takes over the other too.
#[test]
fn the_reader_of_a_fatal_report_is_not_held_up_when_the_transaction_ran_alone() {
    for _ in 0..5 {
        let (mut s, pool) = open_parallel_with(2, move |sched, transcript| {
            Box::new(WaitingHost {
                sched: Arc::clone(sched),
                transcript: Arc::clone(transcript),
                until: "otherRan",
            })
        });
        s.sched.clear_trace();
        let attempts = s.int(
            "| bytes done disturber transaction reader | \
             bytes := SharedRegion create allocateDuring: [ ByteBuffer new: 384 ]. \
             done := SharedStorage size: 1 initial: 0. \
             disturber := Task execute: [ ConformanceProgressTest scatterOver: bytes until: done ]. \
             reader := Task execute: [ \
               ConformanceProgressTest waitForPass: #hostWaits. \
               ConformanceProgressTest note: #otherRan ]. \
             transaction := Task execute: [ \
               ConformanceProgressTest increment: bytes whenAlone: [ Array new: 300000000 ] ]. \
             transaction awaitOutcome. \
             done at: 1 put: 1. \
             disturber awaitOutcome. \
             reader awaitOutcome. \
             ConformanceProgressTest passesOf: #attempt",
        );
        drop(pool);
        assert_eq!(attempts, 33);
        let transcript = s.transcript.lock().unwrap();
        assert!(!transcript.contains("for ever"), "{transcript}");
    }
}

/// §28.3, §27.2: no code of an attempt calls the host, but a process that ends fatally reports it before
/// its attempt is undone. While that report waits for its reader, the class of an object that the
/// attempt has written changes: the undoing finds each variable where it is then.
#[test]
fn a_layout_changes_while_an_attempt_waits_for_its_report() {
    for workers in [2, 4] {
        let (mut s, pool) = open_parallel_with(workers, |sched, transcript| {
            Box::new(WaitingHost {
                sched: Arc::clone(sched),
                transcript: Arc::clone(transcript),
                until: "changed",
            })
        });
        s.sched.clear_trace();
        let kept = s.int(
            "| region own shared request task | \
             region := OwnedRegion create. \
             own := region allocateDuring: [ ConformanceGraphNode basicNew instVarNamed: #payload put: 7; \
               instVarNamed: #link put: 8; yourself ]. \
             shared := SharedRegion create allocateDuring: [ ConformanceGraphNode basicNew \
               instVarNamed: #payload put: 5; instVarNamed: #link put: 6; yourself ]. \
             task := Task execute: [ \
               ConformanceProgressTest waitForPass: #hostWaits. \
               Behavior primReshape: { \
                 #layoutEpoch -> RuntimeDiagnostics layoutEpoch. \
                 #classes -> { { ConformanceGraphNode. #(#link #between #children #payload) } } }. \
               ConformanceProgressTest note: #changed ]. \
             request := BorrowRequest exclusive: (region registerSubregionContaining: { own }). \
             [ TaskScope run: [ :scope | \
                 scope \
                   fork: [ Transaction atomic: [ \
                     own instVarNamed: #payload put: 70. own instVarNamed: #link put: 80. \
                     shared instVarNamed: #payload put: 50. shared instVarNamed: #link put: 60. \
                     Array new: 300000000 ] ] \
                   under: request ] ] on: Error do: [ :e | nil ]. \
             task observation value. \
             ({ own. shared } inject: 0 into: [ :sum :each | \
               (sum * 100) + ((each instVarNamed: #payload) * 10) + (each instVarNamed: #link) ]) * 10 \
                 + (own instVarAt: 1)",
        );
        drop(pool);
        let transcript = s.transcript.lock().unwrap();
        assert!(
            transcript.contains("fatal interpreter error"),
            "{transcript}"
        );
        assert!(!transcript.contains("for ever"), "{transcript}");
        assert_eq!(kept, 78_568, "{workers} workers");
    }
}

/// §16.8.2: the first element of a `parallelDo:` ends fatally, and what settles it waits for its own
/// child. The driver that ran it starts none of the other elements beside the transaction.
#[test]
fn a_driver_starts_nothing_beside_a_transaction_that_runs_alone() {
    let (published, trace, _) = returning_while_it_runs_alone(
        "[ #(1 2 3 4) parallelDo: [ :i | \
             i = 1 ifTrue: [ TaskScope run: [ :scope | \
               scope fork: [ SystemClock sleepMillis: 600000 ]. \
               Array new: 300000000 ] ]. \
             ConformanceProgressTest note: #sibling ] ] \
           on: Error do: [ :e | ConformanceProgressTest note: #failed ]",
        "nil",
    );
    assert_eq!(published, 33, "{trace:?}");
    let alone = passed_at(&trace, "alone")..passed_at(&trace, "aloneEnds");
    assert!(
        !trace[alone].iter().any(|name| name == "sibling"),
        "{trace:?}"
    );
    assert!(passed_at(&trace, "aloneEnds") < passed_at(&trace, "failed"));
}

/// §16.8.2: which ends beside a transaction that runs alone are put down as the cause of its next
/// discard: a fatal one of a process of others, and neither another end nor one of its own family. The
/// worker counts as running for the settlement, though it was away for the report, so that the next
/// attempt waits for it.
#[test]
fn only_a_fatal_end_of_others_excuses_a_discard_of_a_transaction_that_runs_alone() {
    use mt_authority::precedence::{ALONE_AFTER, Answer};
    for (fatal, of_others, excuses) in [
        (true, true, true),
        (false, true, false),
        (true, false, false),
        (false, false, false),
    ] {
        let mut s = Session::over(Scheduler::new(Mode::Parallel { workers: 2 }));
        let owner = s.admit("Task execute: [ Checkpoint await: #never ]. Checkpoint await: #never");
        assert!(matches!(s.run(owner), Run::Deadlock(_)));
        let task = Pid(owner.0 + 1);
        let precedence = Arc::clone(s.interp.authority.precedence());
        let age = AttemptId(1 << 40);
        let holder = if of_others { Pid(u64::MAX) } else { task };
        s.sched.begin_run(WorkerId(0));
        assert_eq!(precedence.ask(age, holder, ALONE_AFTER), Answer::Alone);
        assert!(precedence.begins(age));
        let raw = if fatal {
            Step::Error(VmError::Layout("injected"))
        } else {
            Step::Done(s.interp.nil())
        };
        let mut executor = Executor::new(&mut s.interp, &mut s.heap);
        let process = executor.sched().take(task).expect("parked in its slot");
        assert!(!process.hosted, "a task, whose fatal end is reported");
        executor.settle(task, process, raw);
        assert!(!s.sched.others_rest(WorkerId(1)), "{fatal} {of_others}");
        assert_eq!(precedence.excuses(age), excuses, "{fatal} {of_others}");
    }
}

/// §16.8.2, §27.2: a cause without a mark discards every attempt of a transaction that runs alone, here
/// the code epoch, which the test moves once in each. The others go on after one pause all the same,
/// also when a child of the transaction ends in each attempt.
#[test]
fn an_unknown_cause_holds_the_others_back_for_one_pause_of_a_transaction_that_runs_alone() {
    for child in ["nil", "(1 to: 2) asArray parallelDo: [ :i | i ]"] {
        let mut s = Session::open(1);
        let pid = s.admit(&format!(
            "| bytes done disturber published | \
             bytes := SharedRegion create allocateDuring: [ ByteBuffer new: 384 ]. \
             done := SharedStorage size: 1 initial: 0. \
             disturber := Task execute: [ ConformanceProgressTest scatterOver: bytes until: done ]. \
             published := ConformanceProgressTest increment: bytes whenAlone: [ \
               {child}. \
               ConformanceProgressTest note: #alone. \
               ConformanceProgressTest work: 3000 ]. \
             done at: 1 put: 1. \
             disturber observation value. \
             published"
        ));
        let begun = |s: &Session| {
            let trace = s.sched.script_status().trace;
            trace.iter().filter(|name| *name == "alone").count()
        };
        while begun(&s) == 0 {
            s.run_for(pid, 200);
        }
        assert!(runs_alone(&s), "{child}");
        let (mut steps, mut attempts) = (0, 0);
        while runs_alone(&s) && steps <= FIRST_PAUSE {
            s.run_for(pid, 200);
            steps += 200;
            if begun(&s) > attempts {
                attempts += 1;
                s.interp.bump_code_epoch();
            }
        }
        assert!(attempts > 1, "{child}: the epoch discards an attempt");
        assert!(
            !runs_alone(&s),
            "{child}: {steps} steps, {attempts} attempts"
        );
    }
}

/// [`alone_beside_a_waiting_call`] with a call that returns while the transaction runs alone.
fn returning_while_it_runs_alone(caller: &str, reads: &str) -> (i64, Vec<String>, String) {
    for _ in 0..50 {
        let round = alone_beside_a_waiting_call("alone", caller, reads);
        let trace = &round.1;
        assert!(passed_at(trace, "hostWaits") < passed_at(trace, "alone"));
        if passed_at(trace, "hostReturns") < passed_at(trace, "aloneEnds") {
            return round;
        }
    }
    panic!("the call never returned while the transaction ran alone");
}

/// §16.8.2: an append to a shared `StringBuilder` writes its bytes and two counts, and a transaction
/// on another worker may leave its first mark between any two of them. The append goes on, since it
/// could not wait there: it would be issued again from its start, and append twice.
#[cfg(debug_assertions)]
#[test]
fn a_mark_that_is_set_in_the_middle_of_an_append_does_not_hold_it_back() {
    use mt_authority::precedence::{Answer, HOLD_AFTER, Mark};
    use mt_core::layout::string_builder_object as sb;
    use mt_interp::in_appends;
    for slot in [sb::BYTE_COUNT, sb::CHARACTER_COUNT] {
        let mut s = Session::over(Scheduler::new(Mode::Reference { seed: 1 }));
        let marked = std::rc::Rc::new(std::cell::Cell::new(false));
        let once = std::rc::Rc::clone(&marked);
        in_appends(Some(Box::new(move |interp, heap, object, written| {
            if written != slot || !mt_authority::shares(&interp.authority, heap, object) {
                return;
            }
            if once.replace(true) {
                return;
            }
            let precedence = interp.authority.precedence();
            let age = mt_core::AttemptId(1 << 40);
            assert_eq!(
                precedence.ask(age, Pid(u64::MAX), HOLD_AFTER),
                Answer::Holds
            );
            let location = mt_authority::tm::Location::Slot { object, slot };
            let mark = Mark::of_location(&interp.authority, heap, location);
            precedence.blame(age, Some(mark));
            assert!(precedence.pauses().holds(), "the mark stands");
        })));
        let sizes = s.int(
            "| builder | \
             builder := SharedRegion create allocateDuring: [ StringBuilder new ]. \
             builder nextPutAll: 'abc'. \
             builder size * 10 + builder contents size",
        );
        in_appends(None);
        assert!(marked.get(), "an append to a shared builder");
        assert_eq!(sizes, 33, "slot {slot}");
    }
}

/// An append copies the text of a full buffer into a larger one, and meanwhile a transaction on another
/// worker is published that has put a larger buffer there itself, with more text. The append looks at the
/// builder again before it stores its own, and appends to what is there.
#[cfg(debug_assertions)]
#[test]
fn an_append_does_not_replace_a_buffer_that_a_transaction_has_put_there_meanwhile() {
    use mt_core::layout::string_builder_object as sb;
    let mut s = Session::over(Scheduler::new(Mode::Reference { seed: 1 }));
    let (longer, mut published) = (std::cell::Cell::new(None), false);
    mt_interp::in_appends(Some(Box::new(move |interp, heap, builder, slot| {
        let tables = &interp.authority;
        if !mt_authority::shares(tables, heap, builder) {
            return;
        }
        match longer.get() {
            None if slot == sb::BYTE_COUNT => longer.set(Some(builder)),
            Some(longer) if longer != builder && slot == sb::BUFFER && !published => {
                published = true;
                for slot in [sb::BUFFER, sb::BYTE_COUNT, sb::CHARACTER_COUNT] {
                    let object = builder;
                    let location = mt_authority::tm::Location::Slot { object, slot };
                    let value = heap.slot(longer, slot);
                    mt_authority::shared::plain_write(tables, heap, location, value).unwrap();
                }
            }
            _ => {}
        }
    })));
    let size = s.int(
        "| bs as region longer builder | \
         bs := String new: 500 withAll: $b. as := String new: 32 withAll: $a. \
         region := SharedRegion create. \
         longer := region allocateDuring: [ StringBuilder new nextPutAll: bs; yourself ]. \
         builder := region allocateDuring: [ StringBuilder new nextPutAll: as; yourself ]. \
         region allocateDuring: [ builder nextPutAll: 'abc' ]. \
         builder contents = (bs , 'abc') ifTrue: [ builder size ] ifFalse: [ builder size negated ]",
    );
    mt_interp::in_appends(None);
    assert_eq!(size, 503);
}

/// A transaction that adds one to a byte while a process writes a neighbour of another byte it
/// read, once in each attempt: 32 attempts are discarded, and the 33rd runs alone, with a body that
/// takes a large part of the steps of a pause, and not all. Answers the number of the attempt that
/// was published. The process would discard that attempt too, had it a chance to run.
const PUBLISHED_ALONE: &str = "| bytes done disturber published |
    bytes := SharedRegion create allocateDuring: [ ByteBuffer new: 8 * 48 ].
    done := SharedStorage size: 1 initial: 0.
    disturber := Task execute: [ ConformanceProgressTest scatterOver: bytes until: done ].
    published := ConformanceProgressTest increment: bytes whenAlone: [
        ConformanceProgressTest work: 3600 ].
    done at: 1 put: 1.
    disturber observation value.
    ^ published";

/// A session of two workers over [`PUBLISHED_ALONE`]. Nobody drives the second one: the test
/// publishes that it is inside one long step.
fn beside_a_long_step() -> (Session, Pid) {
    let mut s = Session::over(Scheduler::new(Mode::Parallel { workers: 2 }));
    // The two processes read the trace, which the parallel executor keeps once it is asked for.
    s.sched.clear_trace();
    let pid = s.admit(PUBLISHED_ALONE);
    s.sched.begin_run(WorkerId(1));
    while !runs_alone(&s) {
        s.run_for(pid, 200);
    }
    (s, pid)
}

/// Whether a transaction runs alone, or waits to.
fn runs_alone(s: &Session) -> bool {
    s.interp.authority.precedence().pauses().alone()
}

#[test]
fn a_transaction_that_waited_to_run_alone_has_its_whole_pause() {
    // §16.8.2: nearly all steps of the pause go by before the other worker's step ends. The attempt
    // that follows takes most of a pause itself, and nobody disturbs it.
    let (mut s, pid) = beside_a_long_step();
    s.run_for(pid, FIRST_PAUSE * 9 / 10);
    assert!(runs_alone(&s), "the pause stands");
    s.sched.rest(WorkerId(1));
    match s.run(pid) {
        Run::Done(published) => assert_eq!(published.small_integer_value(), Some(33)),
        other => panic!("{other:?}\n{}", s.transcript.lock().unwrap()),
    }
}

#[test]
fn a_step_that_outlasts_the_wait_to_run_alone_is_waited_for_twice_as_long() {
    // §16.8.2, §27.2: the others go on between two pauses, no attempt is discarded meanwhile, and
    // the second wait is twice as long as the first, so that one of them outlasts the step at last.
    let (mut s, pid) = beside_a_long_step();
    let mut lasted = Vec::new();
    for _ in 0..2 {
        let mut slices = 0;
        while runs_alone(&s) {
            s.run_for(pid, 1_000);
            slices += 1;
        }
        lasted.push(slices);
        while !runs_alone(&s) {
            s.run_for(pid, 1_000);
        }
    }
    // A slice's end may count a few steps to the pause that the slice does not count.
    let first = FIRST_PAUSE / 1_000;
    for (k, slices) in lasted.iter().enumerate() {
        let expected = first << k;
        assert!(
            (expected * 9 / 10..=expected + 2).contains(slices),
            "pauses of {lasted:?} slices"
        );
    }
    s.sched.rest(WorkerId(1));
    match s.run(pid) {
        Run::Done(published) => assert_eq!(published.small_integer_value(), Some(33)),
        other => panic!("{other:?}\n{}", s.transcript.lock().unwrap()),
    }
}
