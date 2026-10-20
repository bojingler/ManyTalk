//! Transactions over owner-only state under the executors, over the kernel image built from
//! `corpus/` (ADR-019 B, C; slice WS-T1.1): an attempt's chunks attached to the worker only while
//! its process runs, so another process never allocates into them, and resumed wherever the
//! process runs next (B.8) — under the reference executor and across the parallel one's workers;
//! a rollback that allocates nothing (the debug guard of `mt_heap::guard` is armed in these tests)
//! and leaves no reference into the discarded chunks for the next collection to clear (B.7); a
//! process that ends fatally inside an attempt, rolled back by its settlement (B.7); and
//! F-34.3-010's leg that the image cannot reach — a non-local return through an activation the
//! abort discarded signals `CannotReturn` (C.5, §17.4). The image is built once per test binary.

use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock};

use mt_boot::{
    BootOptions, ValuesCompleter, build_image_bytes, compile_doit_into_image, open_image_bytes,
    plan_corpus,
};
use mt_core::{AttemptId, Oop, Pid, WorkerId};
use mt_heap::{Heap, HeapConfig, Roots};
use mt_interp::{
    CompileRequest, CompletionFailure, Executor, Host, HostError, Interpreter, PrimitiveRegistry,
    Run, Step, ValueSemantics, VmError,
};
use mt_process::{FrameKind, Process, Termination};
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
        let opened =
            open_image_bytes(image_bytes(), HeapConfig::default().base).expect("the image opens");
        let persisted = opened.roots.clone();
        let heap = opened.heap;
        let values = Arc::new(opened.values);
        let sched = Arc::new(Scheduler::new(Mode::Reference { seed }).with_quantum(64));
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
        let method = self.compile(source);
        let nil = self.interp.nil();
        let process = self
            .interp
            .spawn(&mut self.heap, nil, method, &[])
            .expect("spawn");
        Executor::new(&mut self.interp, &mut self.heap)
            .admit(process)
            .expect("admitted")
    }

    /// Runs the executor until `pid` settles, the budget is spent or nothing can run.
    fn run(&mut self, pid: Pid) -> Run {
        Executor::new(&mut self.interp, &mut self.heap).run_until(pid, Some(50_000_000), None)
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
    // set to fresh objects, a process-local value, a dynamic binding, the process's name, a
    // selection — runs its rollback inside a `NoAllocZone` (a debug build panics on an allocation
    // there) and restores everything; the next collection clears no reference into the discarded
    // chunks. The same under collector stress.
    for stress in [false, true] {
        let mut s = Session::open(3);
        s.heap.set_gc_stress(stress);
        assert_eq!(
            s.int(
                "| arr local binding name region | \
                 arr := Array new: 2000. local := ProcessLocal default: 0. \
                 binding := DynamicBinding default: 0. name := Processor activeProcess name. \
                 region := OwnedRegion create. \
                 [ Transaction atomic: [ \
                    1 to: 2000 do: [ :i | arr at: i put: (Array with: i) ]. \
                    local value: 1. binding privateBind: 1. \
                    Processor activeProcess name: 'inside'. \
                    region allocateDuring: [ (Array new: 3) at: 1 put: 1 / 0 ] ] ] \
                   on: ZeroDivide do: [ :e | nil ]. \
                 ((arr allSatisfy: [ :x | x isNil ]) and: [ local value = 0 and: [ binding isBound not \
                   and: [ Processor activeProcess name = name ] ] ]) ifTrue: [ 1 ] ifFalse: [ 0 ]"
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
        Run::Terminated(Termination::Unhandled(e)) => {
            assert_eq!(s.interp.class_name_of(&s.heap, e), "CannotReturn")
        }
        other => panic!("{other:?}\n{}", s.transcript.lock().unwrap()),
    }
    // The CannotReturn's signal context refers to the discarded activation the test smuggled
    // out; once the settled process is forgotten nothing does, and the collection clears nothing.
    Executor::new(&mut s.interp, &mut s.heap).forget(pid);
    assert_eq!(s.collect(), 0);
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
    let opened =
        open_image_bytes(image_bytes(), HeapConfig::default().base).expect("the image opens");
    let persisted = opened.roots.clone();
    let heap = opened.heap;
    let values = Arc::new(opened.values);
    let sched = Arc::new(Scheduler::new(Mode::Parallel { workers }));
    let mut interp = interpreter(&heap, &values, &sched);
    let transcript = Arc::new(Mutex::new(String::new()));
    interp.set_host(Box::new(TestHost {
        transcript: Arc::clone(&transcript),
    }));
    interp
        .restore_actors(&heap, &persisted)
        .expect("the image's actors restore");
    let shared = Arc::clone(heap.shared());
    shared.ensure_workers(workers);
    let mut threads = Vec::new();
    for i in 1..workers {
        let worker_heap = shared.attach(WorkerId(i));
        let worker_interp = interp.sibling(
            &worker_heap,
            Box::new(Semantics(Arc::clone(&values))),
            Box::new(mt_interp::StubBigIntegers),
            Box::new(mt_interp::NullHost::default()),
        );
        threads.push(std::thread::spawn(move || {
            let (mut interp, mut heap) = (worker_interp, worker_heap);
            Executor::pool_worker(&mut interp, &mut heap).run_worker();
        }));
    }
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
