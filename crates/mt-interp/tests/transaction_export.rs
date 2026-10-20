//! Failure export at a transaction's abort boundary under the executors (ADR-019 L.3–L.7, B.7;
//! slice WS-X1.1), over the kernel image built from `corpus/`, where the image cannot look: after
//! aborts whose exceptions carry what the attempt built — a value payload and a text copied out,
//! an Array embedded in a value and a safe callable refused, an identity graph described through
//! a projection, a cause chain —, every delivery is whole and the next collection clears no
//! reference into the discarded chunks (`GcStats::discarded_refs_cleared`; debug builds also
//! assert it at every rollback and the end of every run). Under the reference executor with and
//! without collector stress at every allocation — the export, the copies and the reconstruction
//! keep their oops rooted across each —, and under the parallel executor, where the attempts yield
//! and migrate between workers while they build. The image is built once per test binary.

use std::path::Path;
use std::sync::{Arc, OnceLock};

use mt_boot::{
    BootOptions, ValuesCompleter, build_image_bytes, compile_doit_into_image, open_image_bytes,
    plan_corpus,
};
use mt_core::{Oop, Pid, WorkerId};
use mt_heap::{Heap, HeapConfig, Roots};
use mt_interp::{CompletionFailure, Executor, Interpreter, PrimitiveRegistry, Run, ValueSemantics};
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

struct Session {
    heap: Heap,
    interp: Interpreter,
    values: Arc<Values>,
}

/// The interpreter of a session over the image, wired as `manytalk` wires it.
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
        interp
            .restore_actors(&heap, &persisted)
            .expect("the image's actors restore");
        Session {
            heap,
            interp,
            values,
        }
    }

    /// Compiles `source` and admits a process running it on `nil`, without running it.
    fn admit(&mut self, source: &str) -> Pid {
        let effects = registry()
            .table()
            .into_iter()
            .map(|(name, effect)| (name.to_string(), effect))
            .collect();
        let receiver = self.interp.nil();
        let method = compile_doit_into_image(
            &mut self.heap,
            &mut self.interp,
            &self.values,
            source,
            receiver,
            None,
            &effects,
            true,
        )
        .unwrap_or_else(|e| panic!("{source}: {e}"));
        // `nil` read after the compilation, which may collect.
        let nil = self.interp.nil();
        let process = self
            .interp
            .spawn(&mut self.heap, nil, method, &[])
            .expect("spawn");
        Executor::new(&mut self.interp, &mut self.heap)
            .admit(process)
            .expect("admitted")
    }

    fn run(&mut self, pid: Pid) -> Run {
        Executor::new(&mut self.interp, &mut self.heap).run_until(pid, Some(200_000_000), None)
    }

    /// Collects with the interpreter's roots and answers the references into discarded chunks
    /// the session's collections cleared so far (ADR-019 B.7: zero).
    fn collect(&mut self) -> u64 {
        let mut roots: [&mut dyn Roots; 1] = [&mut self.interp];
        self.heap.collect(&mut roots);
        self.heap.stats().discarded_refs_cleared
    }
}

/// Aborts whose exceptions carry what their attempts built, each checked outside after a
/// collection; answers the number of deliveries found whole (7). `{yield}` lets the attempt
/// yield its worker while it builds.
fn aborts(yield_inside: bool) -> String {
    let y = if yield_inside {
        "Processor yield. "
    } else {
        ""
    };
    format!(
        "| typed descriptive callable before survived projected chained var sum | \
         before := Array with: #entry. \
         typed := [ Transaction atomic: [ {y}(TransactionValueFailureFixture new setPayload: 1 -> (2 -> ('tw' , 'o')); yourself) signal: 'bo' , 'om' ] ] \
            on: TransactionValueFailureFixture do: [ :e | e ]. \
         descriptive := [ Transaction atomic: [ {y}(TransactionValueFailureFixture new setPayload: 1 -> (Array with: #inside); yourself) signal ] ] \
            on: TransactionFailure do: [ :e | e ]. \
         callable := [ Transaction atomic: [ {y}(ConformanceCallableFailure new setCallable: [ 3 ] asSafeCallable; yourself) signal ] ] \
            on: TransactionFailure do: [ :e | e ]. \
         survived := [ Transaction atomic: [ {y}before at: 1 put: #tentative. (ConformancePayloadFailure new setPayload: nil reference: before items: #(); yourself) signal ] ] \
            on: ConformancePayloadFailure do: [ :e | e ]. \
         projected := [ Transaction atomic: [ {y}(ProjectionFailureFixture report: (ProjectionReportFixture \
                source: 'x := ' , '1 +' errors: (OrderedCollection new add: 'missing ' , 'argument'; yourself) \
                tree: (ProjectionNodeFixture chainOf: 3))) signal: 'parse ' , 'failed' ] ] \
            on: ProjectionFailureFixture do: [ :e | e report ]. \
         chained := [ Transaction atomic: [ {y}Error signal: 'outer' , '!' cause: (ZeroDivide new messageText: 'inner' , '?'; yourself) ] ] \
            on: Error do: [ :e | e ]. \
         RuntimeDiagnostics collectGarbage. \
         sum := 0. \
         (typed payload = (1 -> (2 -> 'two')) and: [ typed messageText = 'boom' ]) ifTrue: [ sum := sum + 1 ]. \
         (descriptive reason == #descriptive and: [ (descriptive description fieldAt: #payload ifAbsent: [ #absent ]) == #absent ]) ifTrue: [ sum := sum + 1 ]. \
         (callable tag == #ConformanceCallableFailure) ifTrue: [ sum := sum + 1 ]. \
         (survived reference == before and: [ (before at: 1) == #entry ]) ifTrue: [ sum := sum + 1 ]. \
         ((projected fieldAt: #source) = 'x := 1 +' and: [ ((projected fieldAt: #errors) fieldAt: #elements) = #('missing argument') ]) ifTrue: [ sum := sum + 1 ]. \
         ((((projected fieldAt: #tree) fieldAt: #children) fieldAt: #elements) first fieldAt: #label) = 'n2' ifTrue: [ sum := sum + 1 ]. \
         (chained class == Error and: [ chained messageText = 'outer!' ]) ifTrue: [ sum := sum + 1 ]. \
         sum"
    )
}

#[test]
fn aborted_attempts_export_without_leaving_references_into_their_chunks() {
    // ADR-019 L.3–L.4, B.7 under the reference executor, then with a collection at every
    // allocation and at every 13th — inside the export, the copies and the reconstruction too:
    // the deliveries are whole, and the collection after them clears nothing.
    for every in [0, 1, 13] {
        let mut s = Session::open(3);
        s.heap.set_gc_stress_every(every);
        let pid = s.admit(&aborts(false));
        let run = s.run(pid);
        s.heap.set_gc_stress_every(0);
        assert_eq!(
            run,
            Run::Done(Oop::small_integer(7).unwrap()),
            "a collection every {every} allocations"
        );
        assert_eq!(s.heap.open_attempt(), None);
        assert_eq!(s.collect(), 0, "a collection every {every} allocations");
    }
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
    };
    (session, pool)
}

#[test]
fn exports_on_several_workers_leave_no_references_into_discarded_chunks() {
    exports_across_workers(None);
}

#[test]
fn exports_on_several_workers_under_collector_stress() {
    exports_across_workers(Some(7));
}

/// ADR-019 L.3, B.8 under the parallel executor: six processes abort the same seven ways, their
/// attempts yielding while they build, so any worker may run an attempt and its export; each
/// delivery is whole, and the final collection clears no reference into a discarded chunk.
fn exports_across_workers(stress: Option<u32>) {
    let (mut s, pool) = open_parallel(4);
    if let Some(every) = stress {
        s.heap.set_gc_stress_every(every);
    }
    let source = aborts(true);
    let pids: Vec<Pid> = (0..6).map(|_| s.admit(&source)).collect();
    for pid in pids {
        assert_eq!(
            s.run(pid),
            Run::Done(Oop::small_integer(7).unwrap()),
            "{pid:?}"
        );
    }
    s.heap.set_gc_stress_every(0);
    drop(pool);
    assert_eq!(s.heap.open_attempt(), None);
    assert_eq!(s.collect(), 0);
}
