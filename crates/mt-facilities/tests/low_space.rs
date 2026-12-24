//! Low space's watchers over the kernel image built from `corpus/` (ADR-032 E.11.4 part 2 and
//! E.11.10; the administrator's decision D200; slice WS-LS2): `RuntimeDiagnostics
//! awaitLowSpaceAfter:`, the wait kind `#lowSpace`, the executor's wake at its scheduling points,
//! the registration `watchLowSpace` with `Processor awaitEventAfter:forMillis:`, and the deadlock
//! rule — E.11.8's forcing tests, under the reference executor and a fixed heap of twice the
//! image's words, which a doit pushes past 3/4 by keeping Arrays. On main c52e00f6 every case
//! fails: the image has none of the rows. The image is built once per test binary.

use std::path::Path;
use std::sync::{Arc, OnceLock};

use mt_boot::{
    BootOptions, ValuesCompleter, build_image_bytes, compile_doit_into_image, open_image_bytes,
    plan_corpus,
};
use mt_core::Oop;
use mt_core::Pid;
use mt_heap::{Heap, HeapConfig, LowSpaceState};
use mt_interp::{CompletionFailure, Executor, Interpreter, PrimitiveRegistry, Run, ValueSemantics};
use mt_process::{Termination, WaitReason};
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
    /// A session whose heap is held at twice the image's live words (`--heap-fixed`'s form):
    /// about x = 0.5 after its first collection, so that the doits push it past 3/4.
    fn open(seed: u64) -> Session {
        let words = {
            let opened = open_image_bytes(image_bytes(), HeapConfig::default().base)
                .expect("the image opens");
            opened.heap.used_words()
        };
        let opened = mt_boot::open_image_bytes_with(image_bytes(), HeapConfig::fixed(2 * words))
            .expect("the image opens into a fixed heap");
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
            Run::Terminated(Termination::Unhandled(mt_process::Failed { exception, .. })) => {
                panic!(
                    "{source}: unhandled {}",
                    self.interp.class_name_of(&self.heap, exception)
                )
            }
            other => panic!("{source}: {other:?}"),
        }
    }
}

/// The doit that pushes the heap past 3/4: Arrays of 1 000 slots kept until the level is low.
const PUSH: &str =
    "[ (RuntimeDiagnostics lowSpace at: 1) == #normal ] whileTrue: [ keep add: (Array new: 1000) ]";

/// E.11.8 (WS-LS2): a `Task` waiting in `awaitLowSpaceAfter:` is woken once by the heap pushed
/// past 3/4, after the collection's round, at the same step at every run of a seed: it answers the
/// count 1 and finds the collection that entered low space the heap's last. A watcher behind the
/// signal then answers at once, and nobody waits any more.
#[test]
fn a_waiting_task_is_woken_once_by_a_heap_pushed_past_three_quarters() {
    let doit = format!(
        "| t keep r | keep := OrderedCollection new. \
         t := Task execute: [ | n | n := RuntimeDiagnostics awaitLowSpaceAfter: 0. \
             ({{ n. (RuntimeDiagnostics lowSpace at: 13). RuntimeDiagnostics collections first }}
                 printString) asSymbol ]. \
         SystemClock sleepMillis: 1. \
         {PUSH}. \
         r := t value. \
         {{ r. RuntimeDiagnostics awaitLowSpaceAfter: 0. RuntimeDiagnostics lowSpace at: 11. keep size > 0 }}"
    );
    let mut answers = Vec::new();
    for _ in 0..2 {
        let mut s = Session::open(1);
        let answer = s.printed(&doit);
        assert_eq!(s.heap.low_space().state, LowSpaceState::Low, "{answer}");
        answers.push(answer);
    }
    assert_eq!(
        answers[0], answers[1],
        "the same step at every run of the seed"
    );
    // `#(#'#(n enteredAt collections)' count waiting kept)`: the task's answer a Symbol.
    let (inner, rest) = answers[0]
        .trim_start_matches("#(#'#(")
        .split_once(")' ")
        .unwrap_or_else(|| panic!("{}", answers[0]));
    let task: Vec<&str> = inner.split(' ').collect();
    assert_eq!(task[0], "1", "the count, one signal: {}", answers[0]);
    assert_eq!(
        task[1], task[2],
        "woken after the collection that entered: {}",
        answers[0]
    );
    assert_eq!(rest, "1 0 true)", "{}", answers[0]);
}

/// E.11.8 (WS-LS2; E.11.10): a process registered with `watchLowSpace`, waiting in
/// `Processor awaitEventAfter:forMillis:`, is woken by the entry and again by the exit — the Arrays
/// dropped and a collection requested —, each before its 100 s deadline on the virtual clock; its
/// end withdraws the registration.
#[test]
fn a_registered_process_is_woken_by_an_entry_and_by_an_exit() {
    let mut s = Session::open(2);
    let answer = s.printed(&format!(
        "| t var keep r c0 | keep := OrderedCollection new. c0 := RuntimeDiagnostics lowSpaceChanges. \
         t := Task execute: [ | e1 r1 e2 r2 | RuntimeDiagnostics watchLowSpace. \
             e1 := Processor eventCount. r1 := Processor awaitEventAfter: e1 forMillis: 100000. \
             e2 := Processor eventCount. r2 := Processor awaitEventAfter: e2 forMillis: 100000. \
             ({{ r1. r2. RuntimeDiagnostics lowSpace at: 1. Processor unwatchAll }} printString)
                 asSymbol ]. \
         SystemClock sleepMillis: 1. \
         {PUSH}. \
         SystemClock sleepMillis: 1. \
         keep := nil. RuntimeDiagnostics collectGarbage. \
         r := t value. \
         {{ r. RuntimeDiagnostics lowSpaceChanges - c0 }}"
    ));
    assert_eq!(answer, "#(#'#(true true #normal 1)' 2)");
    assert!(
        s.sched.now() < 100_000,
        "woken by the changes: {}",
        s.sched.now()
    );
}

/// E.11.8 (WS-LS2): a wake that finds the count unmoved — here the executor's own wake of a
/// waiter, no signal — parks the process again, listed again among the waiters.
#[test]
fn a_wake_that_finds_the_count_unmoved_parks_again() {
    let mut s = Session::open(3);
    assert_eq!(
        s.printed(
            "Task execute: [ RuntimeDiagnostics awaitLowSpaceAfter: 0 ]. \
             SystemClock sleepMillis: 1. RuntimeDiagnostics lowSpace at: 11"
        ),
        "1"
    );
    let waiting = |s: &Session| -> Vec<Pid> {
        s.sched
            .pids()
            .into_iter()
            .filter(|&pid| {
                s.sched.with_process(pid, |p| p.wait_edge) == Some(Some(WaitReason::LowSpace))
            })
            .collect()
    };
    let parked = waiting(&s);
    assert_eq!(parked.len(), 1, "the task waits on #lowSpace");
    assert!(s.sched.wake(parked[0]), "a wake with no signal");
    assert_eq!(s.sched.low_space_waiting(), 1, "listed still");
    let mut executor = Executor::new(&mut s.interp, &mut s.heap);
    let _ = executor.run_all(Some(1_000_000));
    drop(executor);
    assert_eq!(waiting(&s), parked, "parked again on #lowSpace");
    assert_eq!(s.sched.low_space_waiting(), 1);
}

/// E.11.8 (WS-LS2): a process waiting for low space waits for allocation alone, so with every
/// process parked — the watcher among them — the executor reports the deadlock, naming the wait.
#[test]
fn every_process_parked_with_a_watcher_among_them_is_a_deadlock() {
    let mut s = Session::open(4);
    match s.eval("RuntimeDiagnostics awaitLowSpaceAfter: (RuntimeDiagnostics lowSpace at: 2)") {
        Run::Deadlock(report) => assert!(
            report.contains(&format!("process {} waiting for low space", s.last_pid)),
            "{report}"
        ),
        Run::Terminated(Termination::Unhandled(mt_process::Failed { exception, .. })) => {
            panic!("unhandled {}", s.interp.class_name_of(&s.heap, exception))
        }
        other => panic!("{other:?}"),
    }
}
