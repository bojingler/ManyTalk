//! Failure export at a transaction's abort boundary under the executors (ADR-019 L.3–L.7, B.7;
//! slice WS-X1.1), over the kernel image built from `corpus/`, where the image cannot look: after
//! aborts whose exceptions carry what the attempt built — a value payload and a text copied out,
//! an Array embedded in a value and a safe callable refused, an identity graph described through
//! a projection, a cause chain —, every delivery is whole and the next collection clears no
//! reference into the discarded chunks (`GcStats::discarded_refs_cleared`; debug builds also
//! assert it at every rollback and the end of every run). Under the reference executor with and
//! without collector stress at every allocation — the export, the copies and the reconstruction
//! keep their oops rooted across each —, and under the parallel executor, where the attempts yield
//! and migrate between workers while they build.
//!
//! Slice WS-X1.2 (L.3, B.6): over a booted image, whose region-0 fixtures the boot process
//! allocated, an export whose read of a region-0 slot — a projection's, the exception's own field's
//! — cannot keep the attempt's view retries the attempt, and the next attempt delivers, under both
//! executors and collector stress; and an exception object of a shared region is read in the
//! exporter's view, outside a transaction, inside one and as a cause at an abort boundary. The
//! image is built once per test binary.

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

    /// [`open`](Self::open), then the boot phase (`Smalltalk bootstrap`): the class-side
    /// `initialize` methods run in the boot process, so what they allocate is region 0's.
    fn booted(seed: u64) -> Session {
        let mut s = Session::open(seed);
        bootstrap(&mut s.heap, &mut s.interp);
        s
    }

    /// Compiles `source` and admits a process running it on `nil`, without running it.
    fn admit(&mut self, source: &str) -> Pid {
        self.admit_on(source, None)
    }

    /// [`admit`](Self::admit) with the oop pinned at `receiver` as the doit's receiver (`self` in
    /// `source`), or `nil`.
    fn admit_on(&mut self, source: &str, receiver: Option<usize>) -> Pid {
        let effects = registry()
            .table()
            .into_iter()
            .map(|(name, effect)| (name.to_string(), effect))
            .collect();
        let receiver_of =
            |s: &Session| receiver.map_or_else(|| s.interp.nil(), |h| s.interp.pinned_roots()[h]);
        let compiled_on = receiver_of(self);
        let method = compile_doit_into_image(
            &mut self.heap,
            &mut self.interp,
            &self.values,
            source,
            compiled_on,
            None,
            &effects,
            true,
        )
        .unwrap_or_else(|e| panic!("{source}: {e}"));
        // The receiver read after the compilation, which may collect.
        let receiver = receiver_of(self);
        let process = self
            .interp
            .spawn(&mut self.heap, receiver, method, &[])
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
         ((projected fieldAt: #source) = 'x := 1 +' and: [ ((projected fieldAt: #errors) fieldAt: #elements) = #('missing argument') asArray ]) ifTrue: [ sum := sum + 1 ]. \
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

/// Failures that leave a transaction, a closed child, a future and a collection in a transaction, each
/// with an offer whose names, texts and values their attempts built; answers how many offers were found
/// whole after a collection (6).
const OFFERS: &str = "| offers fail before | \
     before := Array with: #entry. \
     fail := [ :way | | body | \
        body := [ [ (ConformancePayloadFailure new setPayload: 1 -> ('tw' , 'o') reference: nil items: #(); yourself) signal: 'bo' , 'om' ] \
            withRestart: ('u' , 'se') asSymbol offering: { ('gi' , 'ven') asSymbol -> { #optional. #scalar } } \
            report: 'an' , 'other' do: [ :given | given ] ]. \
        [ way value: body. nil ] on: Error do: [ :e | e ] ]. \
     offers := OrderedCollection new. \
     offers add: (fail value: [ :body | Transaction atomic: body ]) lapsedOffer. \
     offers add: (Transaction atomic: [ (fail value: [ :body | Transaction atomicNested: body ]) lapsedOffer ]). \
     offers add: ([ [ [ (ConformancePayloadFailure new setPayload: 1 -> ('tw' , 'o') reference: nil items: #(); yourself) signal: 'bo' , 'om' ] \
            withRestart: ('u' , 'se') asSymbol offering: { ('gi' , 'ven') asSymbol -> { #optional. #scalar } } \
            report: 'an' , 'other' do: [ :given | given ] ] future value ] on: Error do: [ :e | e lapsedOffer ]). \
     offers add: ([ Transaction atomic: [ #(1) parallelCollect: [ :i | \
            [ (ConformancePayloadFailure new setPayload: 1 -> ('tw' , 'o') reference: nil items: #(); yourself) signal: 'bo' , 'om' ] \
                withRestart: ('u' , 'se') asSymbol offering: { ('gi' , 'ven') asSymbol -> { #optional. #scalar } } \
                report: 'an' , 'other' do: [ :given | given ] ] ] ] on: Error do: [ :e | e description causes first lapsedOffer ]). \
     offers add: (fail value: [ :body | [ Transaction atomic: body ] on: Error do: [ :e | e pass ] ]) lapsedOffer. \
     offers add: ([ Transaction atomic: [ [ (ConformancePayloadFailure new setPayload: nil reference: before items: #(); yourself) signal: 'bo' , 'om' ] \
            withRestart: #use offering: { #given -> { #optional. #scalar } } report: 'an' , 'other' do: [ :given | given ] ] ] on: Error do: [ :e | e lapsedOffer ]). \
     RuntimeDiagnostics collectGarbage. \
     offers inject: 0 into: [ :sum :each | | row payload | \
        row := each restarts at: 1. \
        payload := each summary fieldAt: #payload ifAbsent: [ #fallback ]. \
        (row name == #use and: [ row reportText = 'another' and: [ row parameters = #((given (optional scalar))) \
            and: [ each summary messageText = 'boom' and: [ each summary exceptionClass == ConformancePayloadFailure \
            and: [ payload = (1 -> 'two') or: [ payload == #fallback and: [ each summary reason == #withheldField ] ] ] ] ] ] ]) \
                ifTrue: [ sum + 1 ] ifFalse: [ sum ] ]";

#[test]
fn an_offer_keeps_no_reference_into_the_chunks_it_was_made_in() {
    // §19.12.3; ADR-041 H.3, ADR-019 B.7: the record of the restarts lies in the attempt, and the
    // description, its rows and its summary outside it, whatever the collector moves meanwhile.
    for every in [0, 1, 13] {
        let mut s = Session::open(3);
        s.heap.set_gc_stress_every(every);
        let pid = s.admit(OFFERS);
        let run = s.run(pid);
        s.heap.set_gc_stress_every(0);
        assert_eq!(
            run,
            Run::Done(Oop::small_integer(6).unwrap()),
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

/// Runs `Smalltalk bootstrap` in the shared boot process, as `manytalk build` does (ADR-009), and
/// settles what the boot left: the class-side `initialize` methods allocate in region 0 — the
/// fixtures `ProjectionRegionZeroFixture` and `TransactionRegionZeroFailure` among them (WS-X1.2).
fn bootstrap(heap: &mut Heap, interp: &mut Interpreter) {
    let smalltalk = heap.slot(
        heap.image_root(),
        mt_core::layout::special_objects::SMALLTALK,
    );
    let selector = mt_interp::runtime::find_symbol(heap, interp, "bootstrap")
        .expect("SystemDictionary>>bootstrap is in the image");
    let mut boot = interp.new_shared_process(heap).expect("a boot process");
    interp
        .start_send(heap, &mut boot, smalltalk, selector, &[])
        .expect("the bootstrap starts");
    loop {
        match interp.step(heap, &mut boot) {
            mt_interp::Step::Continue | mt_interp::Step::Yield | mt_interp::Step::ModeSwitch => {}
            mt_interp::Step::Done(_) => break,
            other => panic!("Smalltalk bootstrap: {other:?}"),
        }
    }
    let nil = interp.nil();
    assert_eq!(
        Executor::new(interp, heap).run_all(Some(50_000_000)),
        Run::Done(nil),
        "the processes the boot left settle"
    );
}

/// A session under the parallel executor with `workers` workers, the test thread among them;
/// `boot` runs the boot phase first, on the test thread alone.
fn open_parallel(workers: u32, boot: bool) -> (Session, WorkerPool) {
    let opened =
        open_image_bytes(image_bytes(), HeapConfig::default().base).expect("the image opens");
    let persisted = opened.roots.clone();
    let mut heap = opened.heap;
    let values = Arc::new(opened.values);
    let sched = Arc::new(Scheduler::new(Mode::Parallel { workers }));
    let mut interp = interpreter(&heap, &values, &sched);
    interp
        .restore_actors(&heap, &persisted)
        .expect("the image's actors restore");
    if boot {
        bootstrap(&mut heap, &mut interp);
    }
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
    let (mut s, pool) = open_parallel(4, false);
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

// ---------------------------------------------------------------------------------------------
// WS-X1.2: the export's reads in the attempt's view, and the retry instead of the export
// ---------------------------------------------------------------------------------------------

/// The doit of a retried export (ADR-019 L.3, D.3, B.6; WS-X1.2), the scripted interleaving of
/// `ExportProjectionTest` and `TransactionFailureTest` with what they assert summed as bits: a
/// transaction reads a region-0 slot — `{read}` — and signals `{signal}`; the script holds it at
/// `#atomicAbortIntercepted`, after the crossing and before the export, while the doit's process
/// commits a new value of the slot; released, the export's read of the slot cannot extend the
/// attempt's view (its own read changed), the attempt retries instead of exporting, and the
/// second attempt delivers. 31 when the handler outside received the second attempt's view
/// (`{expected}`), once, the body ran twice and the attempt retried once.
fn retried_export(read: &str, signal: &str, handled: &str, commit: &str, expected: &str) -> String {
    format!(
        "| script holder delivered trace | \
         ProjectionRegionZeroFixture reset. \
         TransactionRegionZeroFailure reset. TransactionRegionZeroFailure shared setNote: 'first' reference: nil. \
         script := ScheduleScript named: #x12retry. \
         script checkpoint: #atomicAbortIntercepted for: 'exporter' occurrence: 1. \
         script checkpoint: #committed. \
         script order: #committed before: #atomicAbortIntercepted. \
         script install. \
         holder := [ \
             Processor activeProcess name: 'exporter'. \
             [ Transaction atomic: [ | value | \
                     Checkpoint reach: #reading. \
                     value := {read}. \
                     {signal} ] ] \
                 on: Error do: [ :e | Checkpoint reach: #delivered. e return: {handled} ] ] future. \
         Checkpoint await: #atomicAbortIntercepted. \
         Transaction atomic: [ {commit} ]. \
         Checkpoint reach: #committed. \
         delivered := holder value. \
         script uninstall. \
         trace := RuntimeDiagnostics checkpointTrace. \
         ProjectionRegionZeroFixture reset. TransactionRegionZeroFailure reset. \
         (delivered = ({expected}) ifTrue: [ 1 ] ifFalse: [ 0 ]) \
             + ((trace count: [ :c | c == #reading ]) = 2 ifTrue: [ 2 ] ifFalse: [ 0 ]) \
             + ((trace count: [ :c | c == #atomicRetrying ]) = 1 ifTrue: [ 4 ] ifFalse: [ 0 ]) \
             + ((trace count: [ :c | c == #delivered ]) = 1 ifTrue: [ 8 ] ifFalse: [ 0 ]) \
             + ((trace count: [ :c | c == #atomicAbortIntercepted ]) = 2 ifTrue: [ 16 ] ifFalse: [ 0 ])"
    )
}

/// A projection's read of the region-0 report's `source`, which the body read first.
fn projection_retry() -> String {
    retried_export(
        "ProjectionRegionZeroFixture report source",
        "(ProjectionFailureFixture report: ProjectionRegionZeroFixture report) signal: value",
        "e messageText -> (e report fieldAt: #source)",
        "ProjectionRegionZeroFixture report setSource: 'concur' , 'rent' errors: nil tree: nil",
        "'concurrent' -> 'concurrent'",
    )
}

/// The read of the region-0 exception's own `note`, which the body read first.
fn field_retry() -> String {
    retried_export(
        "TransactionRegionZeroFailure shared note",
        "TransactionRegionZeroFailure shared signal: 'about ' , value",
        "e messageText -> e note",
        "TransactionRegionZeroFailure shared setNote: 'sec' , 'ond' reference: nil",
        "'about second' -> 'second'",
    )
}

#[test]
fn an_export_that_cannot_keep_its_view_retries_and_the_next_attempt_delivers() {
    // ADR-019 L.3, B.6 (§19.2; WS-X1.2) under the reference executor, then with a collection at
    // every allocation and at every 13th — inside the export that retries, the rollback, the
    // retry point and the next attempt's export: the handler outside runs once, with the second
    // attempt's view, and no collection clears a reference into a discarded chunk.
    for every in [0, 1, 13] {
        for (name, source) in [("projection", projection_retry()), ("field", field_retry())] {
            let mut s = Session::booted(5);
            s.heap.set_gc_stress_every(every);
            let pid = s.admit(&source);
            let run = s.run(pid);
            s.heap.set_gc_stress_every(0);
            assert_eq!(
                run,
                Run::Done(Oop::small_integer(31).unwrap()),
                "{name}, a collection every {every} allocations"
            );
            assert_eq!(s.heap.open_attempt(), None);
            assert_eq!(s.collect(), 0, "{name}, a collection every {every}");
        }
    }
}

#[test]
fn exports_that_retry_on_several_workers() {
    // The same under the parallel executor, the exporter a future another worker may run, with
    // and without collector stress.
    for stress in [None, Some(7)] {
        for (name, source) in [("projection", projection_retry()), ("field", field_retry())] {
            let (mut s, pool) = open_parallel(4, true);
            if let Some(every) = stress {
                s.heap.set_gc_stress_every(every);
            }
            let pid = s.admit(&source);
            let run = s.run(pid);
            s.heap.set_gc_stress_every(0);
            assert_eq!(
                run,
                Run::Done(Oop::small_integer(31).unwrap()),
                "{name}, stress {stress:?}"
            );
            drop(pool);
            assert_eq!(s.heap.open_attempt(), None);
            assert_eq!(s.collect(), 0, "{name}, stress {stress:?}");
        }
    }
}

/// The doit over a shared region's exception (`self`, a `TransactionRegionZeroFailure` whose
/// `note` is `'committed'`): what `FailureDescription of:` reports outside a transaction (1) and
/// inside one that wrote the note and commits (2), what the cause's description reports at the
/// abort boundary of a transaction that wrote it (4), and the note after that abort (8). 15 when
/// every read was the exporter's view.
const SHARED_FAILURE: &str = "| outside inside aborted after | \
     outside := (FailureDescription of: self) fieldAt: #note ifAbsent: [ #absent ]. \
     inside := Transaction atomic: [ \
         self setNote: 'inside' reference: nil. \
         (FailureDescription of: self) fieldAt: #note ifAbsent: [ #absent ] ]. \
     aborted := [ Transaction atomic: [ \
             self setNote: 'aborted' reference: nil. \
             TransactionSchemalessErrorFixture signal: 'outer' cause: self ] ] \
         on: TransactionFailure \
         do: [ :e | e return: (e description causes first fieldAt: #note ifAbsent: [ #absent ]) ]. \
     after := self note. \
     (outside = 'committed' ifTrue: [ 1 ] ifFalse: [ 0 ]) \
         + (inside = 'inside' ifTrue: [ 2 ] ifFalse: [ 0 ]) \
         + (aborted = 'aborted' ifTrue: [ 4 ] ifFalse: [ 0 ]) \
         + (after = 'inside' ifTrue: [ 8 ] ifFalse: [ 0 ])";

#[test]
fn a_shared_regions_exception_is_read_in_the_exporters_view() {
    // ADR-019 L.3, J.3, C.11 (WS-A9.4, WS-X1.2; X1.1's notes: "the fields of shared-region objects
    // belong in `Encoder::field`"): an exception object of a shared region of ordinary objects —
    // which no corpus code makes (an exception allocated under a shared selection goes to the
    // process's own domain, J.2 as built), so the test retags one into the region — has its fields
    // read through the process's mode: `Plain`'s versioned read outside a transaction, the
    // attempt's own write inside one that runs `FailureDescription of:`, and, as the cause of an
    // exception crossing an abort boundary, the aborted attempt's own write, which the rollback
    // then discards. With and without collector stress.
    for every in [0, 1, 13] {
        let mut s = Session::open(7);
        let pid = s.admit("SharedRegion create allocateDuring: [ Array new: 1 ]");
        let tag = match s.run(pid) {
            Run::Done(probe) => s.heap.tag(probe),
            other => panic!("{other:?}"),
        };
        let pid = s.admit(
            "TransactionRegionZeroFailure new setNote: 'committed' reference: nil; messageText: 'shared'; yourself",
        );
        let failure = match s.run(pid) {
            Run::Done(failure) => failure,
            other => panic!("{other:?}"),
        };
        s.heap.set_tag(failure, tag);
        s.interp.pinned().push(failure);
        let handle = s.interp.pinned_roots().len() - 1;
        s.heap.set_gc_stress_every(every);
        let pid = s.admit_on(SHARED_FAILURE, Some(handle));
        let run = s.run(pid);
        s.heap.set_gc_stress_every(0);
        assert_eq!(
            run,
            Run::Done(Oop::small_integer(15).unwrap()),
            "a collection every {every} allocations"
        );
        assert_eq!(s.heap.open_attempt(), None);
        assert_eq!(s.collect(), 0);
    }
}
