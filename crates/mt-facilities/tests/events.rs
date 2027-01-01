//! A process's events over the kernel image built from `corpus/` (slice WS-K89; ADR-011 B.1, C.4
//! as amended): a watched cell's publication signals its watcher, whose wait for an event or a
//! deadline (`processAwaitEvent`) it ends, under the reference executor's virtual clock — on
//! which a wait that no signal ended lasts to its deadline the moment nothing else can run, so
//! that `true` after a long deadline is a signal's. The image is built once per test binary.

use std::path::Path;
use std::sync::{Arc, OnceLock};

use mt_boot::{
    BootOptions, ValuesCompleter, build_image_bytes, compile_doit_into_image, open_image_bytes,
    plan_corpus,
};
use mt_core::Oop;
use mt_heap::{Heap, HeapConfig};
use mt_interp::{CompletionFailure, Executor, Interpreter, PrimitiveRegistry, Run, ValueSemantics};
use mt_process::Termination;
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

struct Session {
    heap: Heap,
    interp: Interpreter,
    values: Arc<Values>,
    sched: Arc<Scheduler>,
    /// The pid of the last doit's process.
    last_pid: u64,
}

impl Session {
    fn open(seed: u64) -> Session {
        let opened =
            open_image_bytes(image_bytes(), HeapConfig::default().base).expect("the image opens");
        let heap = opened.heap;
        let values = Arc::new(opened.values);
        let sched = Arc::new(Scheduler::new(Mode::Reference { seed }).with_quantum(64));
        let mut interp = Interpreter::new(&heap);
        interp.set_registry(registry());
        mt_facilities::install(&mut interp);
        interp.set_scheduler(Arc::clone(&sched));
        interp.set_value_semantics(Box::new(Semantics(Arc::clone(&values))));
        Session {
            heap,
            interp,
            values,
            sched,
            last_pid: 0,
        }
    }

    fn eval(&mut self, source: &str) -> Run {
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
        self.last_pid = pid.0;
        executor.run_until(pid, Some(50_000_000), None)
    }

    /// The printString of what `source` answers.
    fn printed(&mut self, source: &str) -> String {
        let wrapped = format!("^ [ {source} ] value printString");
        match self.eval(&wrapped) {
            Run::Done(v) => String::from_utf8_lossy(self.heap.bytes(v)).into_owned(),
            other => panic!("{source}: {other:?}"),
        }
    }

    fn unhandled(&mut self, source: &str) -> String {
        match self.eval(source) {
            Run::Terminated(Termination::Unhandled(mt_process::Failed { exception, .. })) => {
                self.interp.class_name_of(&self.heap, exception)
            }
            other => panic!("{source}: {other:?}"),
        }
    }
}

#[test]
fn a_process_that_ends_without_withdrawing_its_watches_leaves_none() {
    // The scheduler withdraws a watcher's registrations at its settlement, so that the pid's next
    // life inherits none; the storage's bit goes at its next store.
    let mut session = Session::open(1);
    assert_eq!(
        session
            .printed("| q | q := SharedQueue new: 4 producers: #one consumers: #one. q watchPuts. q unwatchTakes. q nextPut: 1. 7"),
        "7"
    );
    let sink: Arc<dyn mt_authority::watch::EventSink> = session.sched.clone();
    assert_eq!(
        mt_authority::watch::watched_by(session.last_pid, &Arc::downgrade(&sink)),
        0,
        "withdrawn at the doit's end"
    );
}

#[test]
fn a_put_on_a_watched_queue_ends_the_wait_and_raises_the_count() {
    // The producer puts 50 ms into a wait of 100 s: only its signal ends the wait so soon.
    let mut s = Session::open(1);
    let answer = s.printed(
        "| q ref e r | q := SharedQueue new: 4 producers: #one consumers: #one. ref := q reference. q watchPuts. \
         e := Processor eventCount. \
         Task execute: [ SystemClock sleepMillis: 50. (SharedQueue on: ref) nextPut: 7 ]. \
         r := Processor awaitEventAfter: e forMillis: 100000. \
         { e. r. Processor eventCount. q next. Processor unwatchAll }",
    );
    assert_eq!(answer, "#(0 true 1 7 1)");
    assert!(
        s.sched.now() < 100_000,
        "the wait ended at the signal, not at its deadline: {}",
        s.sched.now()
    );
}

#[test]
fn a_wait_nothing_signals_ends_at_its_deadline_and_an_unwatched_put_signals_nothing() {
    let mut s = Session::open(2);
    let answer = s.printed(
        "| q ref e r1 r2 | q := SharedQueue new: 4 producers: #one consumers: #one. ref := q reference. \
         e := Processor eventCount. \
         r1 := Processor awaitEventAfter: e forMillis: 40. \
         q watchPuts. q unwatchPuts. \
         Task execute: [ SystemClock sleepMillis: 5. (SharedQueue on: ref) nextPut: 7 ]. \
         r2 := Processor awaitEventAfter: e forMillis: 1000. \
         { r1. r2. Processor eventCount - e. q next }",
    );
    assert_eq!(answer, "#(false false 0 7)");
}

#[test]
fn a_signal_whose_wake_another_park_consumed_still_ends_the_wait() {
    // ADR-011 B.2's wake_pending carries one wake to the next park, whichever it is: here the
    // sleep's, so a wait that compared nothing would wait for its deadline. The count read before
    // the look is compared instead: the wait answers at once.
    let mut s = Session::open(3);
    let answer = s.printed(
        "| q ref e r | q := SharedQueue new: 4 producers: #one consumers: #one. ref := q reference. q watchPuts. \
         e := Processor eventCount. \
         Task execute: [ (SharedQueue on: ref) nextPut: 7 ]. \
         SystemClock sleepMillis: 20. \
         r := Processor awaitEventAfter: e forMillis: 100000. \
         { r. q size. Processor unwatchAll }",
    );
    assert_eq!(answer, "#(true 1 1)");
    assert!(s.sched.now() < 100_000, "answered at once");
}

#[test]
fn a_cell_watched_whole_or_one_by_one_signals_its_own_cells_alone() {
    let mut s = Session::open(4);
    let answer = s.printed(
        "| ref e1 e2 e3 | ref := SharedStorage size: 3 initial: 0. \
         ref watchAt: 2. e1 := Processor eventCount. \
         ref at: 1 put: 10. e2 := Processor eventCount. \
         ref at: 2 put: 20. e3 := Processor eventCount. \
         ref unwatchAt: 2. ref watchAt: nil. ref at: 3 put: 30. \
         { e2 - e1. e3 - e2. Processor eventCount - e3. Processor unwatchAll }",
    );
    // A process's own writes signal it too: what it watches, whoever writes it.
    assert_eq!(answer, "#(0 1 1 1)");
}

#[test]
fn the_rows_refuse_a_bad_index_and_a_bad_count() {
    let mut s = Session::open(5);
    assert_eq!(
        s.unhandled("(SharedStorage size: 2 initial: 0) watchAt: 3"),
        "SubscriptOutOfBounds"
    );
    assert_eq!(
        s.unhandled("Processor awaitEventAfter: -1 forMillis: 10"),
        "Error",
        "primitiveFailed"
    );
}
