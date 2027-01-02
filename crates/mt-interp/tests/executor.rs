//! The reference executor over the kernel image built from `corpus/` (ADR-011 A.1, B, C.3):
//! futures that park and re-execute (`Resend`), settlement into the handle without allocation
//! (the debug guards of `mt_heap::guard` and `Interpreter::alloc` are armed in these tests),
//! the service wait through a fake host (the `wake_pending` race and the idle wait), the
//! deadlock report, cancellation delivered at a park, and seed replay. The image is built once
//! per test binary.

use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::RecvTimeoutError;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use mt_boot::{
    BootOptions, ValuesCompleter, build_image_bytes, compile_doit_into_image, open_image_bytes,
    plan_corpus,
};
use mt_core::layout::footprint_descriptor_object as fd;
use mt_core::layout::{special_objects, symbol_table, well_known_classes};
use mt_core::{ActorId, Oop, Pid, ServiceId};
use mt_heap::symbols::SymbolCounts;
use mt_heap::{ATTN_GATE, Heap, HeapConfig, Roots};
use mt_interp::primitives::{PrimCall, PrimResult, PrimitiveEntry};
use mt_interp::{
    CompileRequest, CompletionFailure, Executor, Host, HostError, Interpreter, PrimitiveRegistry,
    Run, Step, ValueSemantics, VmError,
};
use mt_ledger::PendingAdmission;
use mt_process::{Process, Termination, WaitReason};
use mt_sched::{Clock, Mode, Scheduler, SlotState};
use mt_values::Values;

/// How long a test waits for what comes sooner or later: longer than any machine takes, however busy it
/// is, so that what has not come by then never will.
const HANG: Duration = Duration::from_secs(600);

static IMAGE: OnceLock<Vec<u8>> = OnceLock::new();

/// The registry of the product: the kernel table, the facilities, the transactions' (ADR-011 C.4).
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

/// A host whose blocking services complete through a programmable table: `submit` hands out
/// ids and either wakes the scheduler at once (the `wake_pending` race) or from a thread after
/// a delay (the idle wait), or, with the delay `Duration::MAX`, when the test says so
/// ([`Session::complete_services`]); `completion` answers once the completion is marked ready.
struct FakeHost {
    sched: Arc<Scheduler>,
    next: AtomicU64,
    ready: Arc<Mutex<Vec<u64>>>,
    held: Arc<Mutex<Vec<u64>>>,
    delay: Option<Duration>,
    transcript: Arc<Mutex<String>>,
    submitted: Arc<Mutex<Vec<String>>>,
    polls: Arc<Mutex<u32>>,
}

impl Host for FakeHost {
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

    fn submit(
        &mut self,
        _heap: &mut Heap,
        _roots: &mut dyn Roots,
        op: &str,
        _args: &[Oop],
    ) -> Result<ServiceId, HostError> {
        self.submitted.lock().unwrap().push(op.to_owned());
        let id = self.next.fetch_add(1, Ordering::Relaxed) + 1;
        let ready = Arc::clone(&self.ready);
        let sched = Arc::clone(&self.sched);
        match self.delay {
            None => {
                ready.lock().unwrap().push(id);
                sched.service_completed(ServiceId(id));
            }
            Some(Duration::MAX) => self.held.lock().unwrap().push(id),
            Some(delay) => {
                std::thread::spawn(move || {
                    std::thread::sleep(delay);
                    ready.lock().unwrap().push(id);
                    sched.service_completed(ServiceId(id));
                });
            }
        }
        Ok(ServiceId(id))
    }

    fn completion(
        &mut self,
        _heap: &mut Heap,
        _roots: &mut dyn Roots,
        id: ServiceId,
    ) -> Option<Result<Oop, HostError>> {
        *self.polls.lock().unwrap() += 1;
        let mut ready = self.ready.lock().unwrap();
        let position = ready.iter().position(|r| *r == id.0)?;
        ready.remove(position);
        Some(Ok(Oop::small_integer(id.0 as i64 * 100).unwrap()))
    }
}

struct Session {
    heap: Heap,
    interp: Interpreter,
    values: Arc<Values>,
    sched: Arc<Scheduler>,
    transcript: Arc<Mutex<String>>,
    submitted: Arc<Mutex<Vec<String>>>,
    polls: Arc<Mutex<u32>>,
    ready: Arc<Mutex<Vec<u64>>>,
    held: Arc<Mutex<Vec<u64>>>,
}

impl Session {
    fn open(seed: u64, delay: Option<Duration>) -> Session {
        Session::open_bytes(image_bytes(), seed, delay)
    }

    /// [`open`](Self::open) with sleeps measured on `clock` (ADR-011 notes "WS-K3").
    fn open_on(clock: Clock, delay: Option<Duration>) -> Session {
        Session::open_bytes_on(image_bytes(), 1, delay, clock)
    }

    /// A session over `bytes`, with the image's actors restored (ADR-017 H).
    fn open_bytes(bytes: &[u8], seed: u64, delay: Option<Duration>) -> Session {
        Session::open_bytes_on(bytes, seed, delay, Clock::Virtual)
    }

    /// [`open_bytes`](Self::open_bytes) with sleeps measured on `clock`.
    fn open_bytes_on(bytes: &[u8], seed: u64, delay: Option<Duration>, clock: Clock) -> Session {
        let opened = open_image_bytes(bytes, HeapConfig::default().base).expect("the image opens");
        let persisted = opened.roots.clone();
        let heap = opened.heap;
        let values = Arc::new(opened.values);
        let sched = Arc::new(
            Scheduler::new(Mode::Reference { seed })
                .with_quantum(64)
                .with_clock(clock),
        );
        let mut interp = Interpreter::new(&heap);
        interp.set_registry(registry());
        mt_facilities::install(&mut interp);
        interp.set_scheduler(Arc::clone(&sched));
        interp.set_value_semantics(Box::new(Semantics(Arc::clone(&values))));
        let transcript = Arc::new(Mutex::new(String::new()));
        let submitted = Arc::new(Mutex::new(Vec::new()));
        let polls = Arc::new(Mutex::new(0));
        let ready = Arc::new(Mutex::new(Vec::new()));
        let held = Arc::new(Mutex::new(Vec::new()));
        interp.set_host(Box::new(FakeHost {
            sched: Arc::clone(&sched),
            next: AtomicU64::new(0),
            ready: Arc::clone(&ready),
            held: Arc::clone(&held),
            delay,
            transcript: Arc::clone(&transcript),
            submitted: Arc::clone(&submitted),
            polls: Arc::clone(&polls),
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
            submitted,
            polls,
            ready,
            held,
        }
    }

    /// Completes the services that wait for the test's word.
    fn complete_services(&self) {
        for id in self.held.lock().unwrap().drain(..) {
            self.ready.lock().unwrap().push(id);
            self.sched.service_completed(ServiceId(id));
        }
    }

    /// Runs every live process to quiescence.
    fn drain(&mut self) {
        let nil = self.interp.nil();
        let mut executor = Executor::new(&mut self.interp, &mut self.heap);
        assert_eq!(executor.run_all(Some(50_000_000)), Run::Done(nil));
    }

    /// Saves the heap as `manytalk build` does (ADR-017 H: the actor table and the authority
    /// marks as roots 1 and 2) and answers the image bytes.
    fn save(&mut self) -> Vec<u8> {
        let roots = self
            .interp
            .persist_actors(&mut self.heap)
            .expect("every actor is idle")
            .expect("the session has actors, or has issued footprints");
        self.save_roots(&roots)
    }

    /// Saves the heap as [`save`](Self::save) does with `roots` persisted after the values'
    /// state (`OpenedImage::roots` from 1 on).
    fn save_roots(&mut self, roots: &[Oop]) -> Vec<u8> {
        let meta = mt_boot::read_header(image_bytes()).unwrap().meta;
        let byte_array = self
            .interp
            .well_known_class(mt_core::layout::well_known_classes::BYTE_ARRAY)
            .expect("ByteArray");
        let state = self.values.state().to_bytes();
        let values = Arc::clone(&self.values);
        mt_boot::save_heap(
            &mut self.heap,
            byte_array,
            &state,
            &mut |heap, oop| {
                values
                    .complete_bytes(heap, oop)
                    .map_err(mt_boot::CompleterError::Values)
            },
            &meta,
            roots,
        )
        .expect("the heap saves")
    }

    /// The `(state, regions, turns)` of actor `aid`.
    fn actor(&self, aid: mt_core::ActorId) -> (mt_ledger::ActorState, Vec<u64>, u64) {
        self.interp
            .ledger
            .with_actor(aid, |r| (r.state, r.regions.clone(), r.turns))
            .expect("an actor")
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

    /// Compiles `source`, admits a process running it on `nil`, runs the executor until it
    /// settles and answers the outcome together with the pid.
    fn eval(&mut self, source: &str) -> (Run, Pid) {
        let method = self.compile(source);
        let nil = self.interp.nil();
        let process = self
            .interp
            .spawn(&mut self.heap, nil, method, &[])
            .expect("spawn");
        let mut executor = Executor::new(&mut self.interp, &mut self.heap);
        let pid = executor.admit(process).expect("admitted");
        let run = executor.run_until(pid, Some(50_000_000), None);
        (run, pid)
    }

    fn int(&mut self, source: &str) -> i64 {
        match self.eval(source) {
            (Run::Done(v), _) => v
                .small_integer_value()
                .unwrap_or_else(|| panic!("{source}: not a SmallInteger: {v:?}")),
            (other, _) => panic!("{source}: {other:?}\n{}", self.transcript.lock().unwrap()),
        }
    }

    fn trace(&self) -> Vec<String> {
        self.sched.script_status().trace
    }
}

#[test]
fn a_future_parks_the_observer_and_resends_after_settlement() {
    let mut s = Session::open(1, None);
    assert_eq!(s.int("([ 3 + 4 ] future) value"), 7);
    // The observer passed the runtime-internal checkpoint before parking, the child passed
    // nothing; the creator passed #childAccepted after the acceptance.
    assert_eq!(
        s.trace(),
        vec!["childAccepted", "awaitOutcomeParked"],
        "the observer parked once and the resent `value` found the outcome"
    );
    // Repeated observation re-delivers; two futures yield to each other.
    assert_eq!(
        s.int("| f | f := [ 20 + 1 ] future. f value + f value + f join + f result"),
        84
    );
    assert_eq!(
        s.int(
            "| a b | a := [ 1 to: 4 do: [ :i | Processor yield ]. 40 ] future. b := [ 2 ] future. a value + b value"
        ),
        42
    );
    // Every process the run created has settled; the records are freed.
    assert_eq!(s.sched.live_count(), 0);
    assert_eq!(s.interp.ledger.counts().children, 0);
}

#[test]
fn settlement_publishes_into_the_handle_without_allocating() {
    // Debug builds arm the NoAllocZone guard in `settle_child` and the `settling` assertion in
    // `Interpreter::alloc`: a settling allocation would panic here.
    let mut s = Session::open(1, None);
    let (run, _) = s.eval("| f | f := [ Array new: 2 ] future. f value");
    match run {
        Run::Terminated(Termination::Unhandled(mt_process::Failed { exception, .. })) => {
            assert_eq!(
                s.interp.class_name_of(&s.heap, exception),
                "BoundaryViolation",
                "a process-owned result fails the future with a safe boundary failure, \
                 delivered as the typed reconstruction its schema declares (F-34.3-006, F.3)"
            );
            assert!(
                s.interp.is_non_resumable(exception),
                "a reconstruction has no resumption authority (F-34.3-185)"
            );
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(
        s.int("| f | f := [ Array new: 2 ] future. [ f value. 0 ] on: BoundaryViolation do: [ :e | e return: (f isFailed ifTrue: [ 1 ] ifFalse: [ 2 ]) ]"),
        1
    );
    // An unhandled Error: encoded through its typed schema at settlement (F.2), reconstructed
    // at observation; awaitOutcome answers the description as data (§9.8).
    assert_eq!(
        s.int("| f | f := [ Error signal: 'boom' ] future. [ f value. 0 ] on: Error do: [ :e | e return: ((e messageText = 'boom' and: [ e class == Error ]) ifTrue: [ 3 ] ifFalse: [ 4 ]) ]"),
        3
    );
    assert_eq!(
        s.int("| o | o := [ Error signal: 'boom' ] future awaitOutcome. (o isFailed and: [ o failureDescription tag == #Error and: [ o failureDescription messageText = 'boom' ] ]) ifTrue: [ 5 ] ifFalse: [ 6 ]"),
        5
    );
    assert_eq!(s.interp.ledger.counts().children, 0);
}

#[test]
fn a_service_completion_that_arrives_before_the_park_is_not_lost() {
    // The fake host completes inside `submit`: the wake reaches a Running process and is kept
    // in `wake_pending`, so the park answers WokenMeanwhile and the resent primitive takes the
    // completion (B.2, B.3).
    let mut s = Session::open(1, None);
    assert_eq!(
        s.int("NetSocket primRead: 5 max: 10 timeout: nil"),
        100,
        "the fake completion of the first submitted operation"
    );
    assert_eq!(s.submitted.lock().unwrap().as_slice(), ["netRead"]);
    assert_eq!(*s.polls.lock().unwrap(), 1, "taken on the re-executed send");
    assert_eq!(s.sched.pending_services(), 0);
}

#[test]
fn a_service_completion_from_another_thread_wakes_the_idle_executor() {
    let mut s = Session::open(1, Some(Duration::from_millis(30)));
    assert_eq!(
        s.int(
            "(NetListener primAccept: 3 timeout: 50) + (NetSocket primRead: 5 max: 10 timeout: nil)"
        ),
        300,
        "100 + 200: two submitted operations, each parked and resumed"
    );
    assert_eq!(
        s.submitted.lock().unwrap().as_slice(),
        ["netAccept", "netRead"]
    );
    assert_eq!(*s.polls.lock().unwrap(), 2);
}

#[test]
fn sleeps_end_on_the_virtual_clock_without_waiting() {
    let mut s = Session::open(1, None);
    let started = std::time::Instant::now();
    assert_eq!(
        s.int("SystemClock sleepMillis: 3600000. SystemClock sleepMillis: 0. 9"),
        9
    );
    assert!(
        started.elapsed() < HANG,
        "an hour's sleep is instantaneous on the virtual clock"
    );
    assert!(s.sched.now() >= 3_600_000);
}

/// ADR-011 notes "WS-K3" (the reproduction): on the virtual clock a sleep ends only when no
/// service operation is pending, so a process that waits for a service — `manytalk serve`'s
/// listener waiting for a connection, here an accept that completes when the test says so — keeps a
/// 100 ms sleep from ending; on the monotonic clock (`manytalk run`, `serve`) the sleep ends
/// after its 100 ms while the service is still pending.
#[test]
fn a_pending_service_holds_a_virtual_sleep_but_not_a_monotonic_one() {
    for (clock, limit) in [(Clock::Virtual, 500), (Clock::Monotonic, 60_000)] {
        let mut s = Session::open_on(clock, Some(Duration::MAX));
        let accept = s.admit("NetListener primAccept: 3 timeout: 50");
        let sleeper = s.admit("SystemClock sleepMillis: 100. 7");
        let started = std::time::Instant::now();
        let mut executor = Executor::new(&mut s.interp, &mut s.heap);
        let run = executor.run_until(
            sleeper,
            Some(50_000_000),
            Some(started + Duration::from_millis(limit)),
        );
        match clock {
            Clock::Virtual => {
                assert_eq!(run, Run::Timeout, "the sleep waits for the service");
                assert_eq!(s.sched.slot(sleeper).unwrap().state(), SlotState::Waiting);
            }
            Clock::Monotonic => {
                assert_eq!(run, Run::Done(Oop::small_integer(7).unwrap()));
                assert!(started.elapsed() >= Duration::from_millis(100));
            }
        }
        assert_eq!(s.sched.pending_services(), 1, "the accept is still pending");
        s.complete_services();
        // Either way the accept completes, and on the virtual clock the sleep follows it.
        let mut executor = Executor::new(&mut s.interp, &mut s.heap);
        assert_eq!(
            executor.run_until(accept, Some(50_000_000), None),
            Run::Done(Oop::small_integer(100).unwrap())
        );
        assert_eq!(
            executor.run_until(sleeper, Some(50_000_000), None),
            Run::Done(Oop::small_integer(7).unwrap()),
            "{clock:?}"
        );
    }
}

/// ADR-011 notes "WS-K3": on the monotonic clock a sleep lasts its duration even when nothing
/// else can run — the virtual clock would jump — and the executor's idle wait ends at the
/// deadline rather than a slice later.
#[test]
fn a_sleep_on_the_monotonic_clock_lasts_its_duration() {
    let mut s = Session::open_on(Clock::Monotonic, None);
    let started = std::time::Instant::now();
    assert_eq!(
        s.int("SystemClock sleepMillis: 300. SystemClock sleepMillis: 0. 9"),
        9
    );
    let elapsed = started.elapsed();
    assert!(
        elapsed >= Duration::from_millis(300) && elapsed < Duration::from_secs(3),
        "{elapsed:?}"
    );
    assert!(s.sched.now() >= 300);
    // Futures that sleep overlap: each begins before the other ends, however slow the machine is.
    let started = std::time::Instant::now();
    assert_eq!(
        s.int(
            "| begun a b | begun := SharedStorage size: 2 initial: 0. \
             a := [ begun at: 1 put: 1. SystemClock sleepMillis: 200. begun at: 2 ] future. \
             b := [ begun at: 2 put: 2. SystemClock sleepMillis: 200. begun at: 1 ] future. \
             a value + b value"
        ),
        3
    );
    assert!(started.elapsed() >= Duration::from_millis(200));
}

#[test]
fn a_parked_process_nobody_can_wake_is_a_deadlock() {
    let mut s = Session::open(1, None);
    let (run, pid) = s.eval("Checkpoint await: #never");
    match run {
        Run::Deadlock(report) => {
            assert!(
                report.starts_with(&format!("deadlock: process {} awaiting #never", pid.0)),
                "{report}"
            );
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(s.sched.slot(pid).unwrap().state(), SlotState::Waiting);
    // Another process arriving releases it; the run then completes.
    let method = s.compile("Checkpoint reach: #never. 5");
    let nil = s.interp.nil();
    let process = s.interp.spawn(&mut s.heap, nil, method, &[]).unwrap();
    let mut executor = Executor::new(&mut s.interp, &mut s.heap);
    let second = executor.admit(process).unwrap();
    assert_eq!(
        executor.run_until(second, None, None),
        Run::Done(Oop::small_integer(5).unwrap())
    );
    assert!(matches!(executor.run_until(pid, None, None), Run::Done(_)));
}

/// The doit of [`an_own_budget_spends_the_targets_steps_not_the_work_it_waits_for`]: four
/// `parallelCollect:` callbacks of 20 000 iterations each, whose steps far exceed the budget
/// there, and the doit's own few.
const PARALLEL_DOIT: &str = "((1 to: 4) parallelCollect: [ :i | | var n | n := 0. \
     1 to: 20000 do: [ :k | n := n + 1 ]. n ]) inject: 0 into: [ :a :b | a + b ]";

/// The budget of that test: more than the doit's own steps, far fewer than its callbacks'.
const OWN_BUDGET: u64 = 100_000;

/// Admits `source` as a process on `nil` and runs it with `budget` counted by `run_until` or,
/// with `own`, by `run_until_own`.
fn run_budgeted(s: &mut Session, source: &str, budget: u64, own: bool) -> Run {
    let pid = s.admit(source);
    let mut executor = Executor::new(&mut s.interp, &mut s.heap);
    if own {
        executor.run_until_own(pid, Some(budget), None)
    } else {
        executor.run_until(pid, Some(budget), None)
    }
}

#[test]
fn an_own_budget_spends_the_targets_steps_not_the_work_it_waits_for() {
    // ADR-028 O.4 item 3 (slice WS-K12; ADR-024's notes of slice N2.1, finding 6): `run
    // --eval`'s budget counted every step its worker ran, the children it waited for too, so a
    // long parallel doit ended at it. `run_until`'s count still does (the old outcome: the
    // budget spent); `run_until_own` counts the target's own steps, so the same doit answers.
    let mut s = Session::open(1, None);
    assert_eq!(
        run_budgeted(&mut s, PARALLEL_DOIT, OWN_BUDGET, false),
        Run::Looped
    );
    let mut s = Session::open(1, None);
    assert_eq!(
        run_budgeted(&mut s, PARALLEL_DOIT, OWN_BUDGET, true),
        Run::Done(Oop::small_integer(80_000).unwrap())
    );
    // An endless loop of the target's own still ends at the budget.
    let mut s = Session::open(1, None);
    assert_eq!(
        run_budgeted(&mut s, "[ true ] whileTrue. 1", OWN_BUDGET, true),
        Run::Looped
    );
}

#[test]
fn an_own_budget_counts_the_targets_steps_on_every_worker() {
    // ADR-011's amendment of 2026-12-31: the count took the quanta that the host's own worker ran,
    // so an evaluation that went on on another worker after a wait spent nothing there, and its
    // endless loop ended when it happened to come back. Here it can't come back: the target is a
    // Task of the secondary pool, whose one worker is not the host's. Without the repair this waits
    // for the deadline.
    let (mut s, pool) = open_parallel_on(
        Scheduler::new(Mode::Parallel { workers: 1 }).with_secondary_pool(1),
        || Box::new(mt_interp::NullHost::default()),
    );
    let deadline = || Some(std::time::Instant::now() + HANG);
    let maker = s.admit("Task execute: [ [ true ] whileTrue ] on: #secondary. 7");
    let mut executor = Executor::new(&mut s.interp, &mut s.heap);
    assert_eq!(
        executor.run_until(maker, None, deadline()),
        Run::Done(Oop::small_integer(7).unwrap())
    );
    let endless = Pid(maker.0 + 1);
    assert_eq!(
        executor.run_until_own(endless, Some(OWN_BUDGET), deadline()),
        Run::Looped
    );
    // The host's worker is asleep when a longer budget is spent, and is woken for it (ADR-011, "An
    // idle worker sleeps until it is woken"). Where the wake is lost the build `idle-events-only`
    // tells: here the backstop wakes the worker after a second, which a busy machine takes too.
    let budget = 30_000_000;
    let sched = Arc::clone(&s.sched);
    // When the budget was spent, or `None` where the host was faster than the look at the count,
    // which starts again from 0 once the host waits no longer.
    let watch = std::thread::spawn(move || {
        let mut spent = None;
        let mut counts = false;
        loop {
            match sched.metered_steps() {
                0 if counts => return spent,
                0 => {}
                steps => {
                    counts = true;
                    if steps >= budget && spent.is_none() {
                        spent = Some(std::time::Instant::now());
                    }
                }
            }
            std::thread::sleep(Duration::from_millis(1));
        }
    });
    let mut executor = Executor::new(&mut s.interp, &mut s.heap);
    assert_eq!(
        executor.run_until_own(endless, Some(budget), deadline()),
        Run::Looped
    );
    let ended = std::time::Instant::now();
    if let Some(spent) = watch.join().unwrap() {
        let late = ended.saturating_duration_since(spent);
        assert!(
            late < Duration::from_secs(30),
            "{late:?} after it was spent"
        );
    }
    // Nothing is counted once nobody waits: the loop goes on until the pool ends.
    assert_eq!(s.sched.metered_steps(), 0);
    drop(pool);
}

/// The budget of the next test: more than the target's own steps, fewer than its own and four
/// endless processes' together.
const SINCE_BUDGET: u64 = 1_000_000;

/// A session with four endless processes admitted — an earlier test's leftovers — and then
/// `source`, whose pid it answers.
fn beside_leftovers(source: &str) -> (Session, Pid) {
    let mut s = Session::open(1, None);
    for _ in 0..4 {
        s.admit("[ true ] whileTrue. 1");
    }
    let pid = s.admit(source);
    (s, pid)
}

#[test]
fn a_since_budget_spends_none_of_an_earlier_processs_steps() {
    // Slice WS-K77 (the size audit's F19): processes admitted before the target — an earlier
    // test's leftovers — spend its `run_until` budget, which counts every step the worker runs,
    // but not its `run_until_since` budget counted from its pid, so the same work answers.
    let target = "| var n | n := 0. 1 to: 50000 do: [ :k | n := n + 1 ]. n";
    let (mut s, pid) = beside_leftovers(target);
    assert_eq!(
        Executor::new(&mut s.interp, &mut s.heap).run_until(pid, Some(SINCE_BUDGET), None),
        Run::Looped
    );
    let (mut s, pid) = beside_leftovers(target);
    let (run, steps) = Executor::new(&mut s.interp, &mut s.heap).run_until_since(
        pid,
        pid,
        Some(SINCE_BUDGET),
        None,
    );
    assert_eq!(run, Run::Done(Oop::small_integer(50_000).unwrap()));
    assert!(steps > 0 && steps < SINCE_BUDGET, "{steps}");
    // A target that waits for what never comes beside them — no deadlock, as they run — still
    // ends, at `SINCE_CAP` budgets of every step, its own count far below the budget.
    let (mut s, pid) = beside_leftovers("Checkpoint await: #nobodyComesBesideLeftovers. 1");
    let (run, steps) = Executor::new(&mut s.interp, &mut s.heap).run_until_since(
        pid,
        pid,
        Some(SINCE_BUDGET),
        None,
    );
    assert_eq!(run, Run::Looped);
    assert!(steps < SINCE_BUDGET, "{steps}");
}

/// The actor whose mailbox [`waits_for_room`] waits for.
static FULL: OnceLock<ActorId> = OnceLock::new();

/// Stands for the primitive of `Future >> value`: waits for room in the mailbox of [`FULL`] as a
/// sender does, and answers nil.
fn waits_for_room(
    interp: &mut Interpreter,
    _heap: &mut Heap,
    process: &mut Process,
    _call: &PrimCall,
) -> Result<PrimResult, VmError> {
    let actor = *FULL.get().expect("the test names the actor");
    let sender = Pid(process.pid);
    match interp.ledger.register_pending(actor, sender) {
        PendingAdmission::Registered => Ok(PrimResult::Park(WaitReason::Mailbox(actor))),
        _ => {
            if let Some(next) = interp.ledger.release_sender(sender) {
                interp.sched.wake(next);
            }
            Ok(PrimResult::Return(interp.nil()))
        }
    }
}

#[test]
fn a_cancelled_sender_gives_its_place_up_before_its_cleanup_begins() {
    // Companion §3.4, ADR-017 B.5: a sender is cancelled while it waits for room in a mailbox. Its
    // `ensure:` argument is no block, so the unwinder sends it `value` in the step that delivers
    // the cancellation. No primitive of the product that takes no argument waits as a sender does;
    // one of this test does, in place of a future's. The place of the wait that has ended goes
    // before that, and the new one stays, or no room would ever wake the process: a cancellation
    // does not reach a cleanup.
    let facilities: Vec<PrimitiveEntry> = mt_facilities::PRIMITIVES
        .iter()
        .map(|entry| PrimitiveEntry {
            fun: if entry.name == "futureValue" {
                waits_for_room
            } else {
                entry.fun
            },
            ..*entry
        })
        .collect();
    let mut s = Session::open(3, None);
    s.interp.set_registry(PrimitiveRegistry::with(&[
        mt_interp::primitives::PRIMITIVES,
        facilities.leak(),
    ]));
    let main = s.admit(
        "| case log flag actor sender | case := ActorMailboxTest new. log := case newLog. \
         flag := case newFlag. \
         actor := (case spawn: 'full' log: log capacity: 1 admission: #wait reporter: nil) \
            reference. \
         actor send: #holdUntil: with: flag. \
         case waitUntil: [ (case entriesOf: log) includes: #holdStarted ]. \
         actor send: #note: with: #queued. \
         sender := Task execute: [ | future | Processor activeProcess name: 'sender'. \
            future := (Task execute: [ 0 ]) observation. \
            [ actor send: #note: with: #late ] ensure: future ]. \
         Checkpoint await: #cancelTheSender. sender cancel. \
         Checkpoint await: #makeRoom. flag at: 1 put: 1. \
         (sender awaitOutcome isCancelled and: [ ((case entriesOf: log) includes: #late) not ]) \
            ifTrue: [ 1 ] ifFalse: [ 0 ]",
    );
    let parked = "| var row | [ row := RuntimeDiagnostics processes \
            detect: [ :each | (each at: 2) = 'sender' ] ifNone: [ nil ]. \
         row notNil and: [ (row at: 5) == #mailbox and: [ (row at: 6) > STEPS ] ] ] \
            whileFalse: [ Processor yield ]. ";
    let steps = s.int(&format!("{}row at: 6", parked.replace("STEPS", "0")));
    let sender = Pid(s.int(&format!("{}row at: 1", parked.replace("STEPS", "0"))) as u64);
    let Some(Some(WaitReason::Mailbox(actor))) = s.sched.with_process(sender, |p| p.wait_edge)
    else {
        panic!("the sender waits for the mailbox");
    };
    FULL.set(actor).expect("this test alone names it");
    s.int("Checkpoint reach: #cancelTheSender. 0");
    s.int(&format!("{}0", parked.replace("STEPS", &steps.to_string())));
    s.int("Checkpoint reach: #makeRoom. 0");
    let mut executor = Executor::new(&mut s.interp, &mut s.heap);
    let run = executor.run_until(main, Some(50_000_000), None);
    assert_eq!(run, Run::Done(Oop::small_integer(1).unwrap()));
}

#[test]
fn cancellation_requested_while_parked_is_delivered_at_the_resend() {
    let mut s = Session::open(3, None);
    assert_eq!(
        s.int(
            "| t f | t := Task execute: [ [ Checkpoint await: #nobodyComes ] ensure: [ Checkpoint reach: #cleanedUp ] ]. \
             f := t observation. 3 timesRepeat: [ Processor yield ]. t cancel. \
             [ f isPending ] whileTrue: [ Processor yield ]. f isCancelled ifTrue: [ 1 ] ifFalse: [ 0 ]"
        ),
        1
    );
    assert!(
        s.trace().iter().any(|n| n == "cleanedUp"),
        "{:?}",
        s.trace()
    );
    // Observing a cancelled producer with value fails the observer with the cancelled-producer
    // condition; it does not cancel it (§9.3 as revised on 2026-10-19).
    let (run, _) = s.eval(
        "| t f | t := Task execute: [ Checkpoint await: #nobodyComesEither ]. f := t observation. \
         3 timesRepeat: [ Processor yield ]. t cancel. [ f isPending ] whileTrue: [ Processor yield ]. f value",
    );
    assert!(
        matches!(run, Run::Terminated(Termination::Unhandled(_))),
        "{run:?}"
    );
}

#[test]
fn the_same_seed_replays_the_same_trace() {
    let source = "| a b c | a := [ Checkpoint reach: #a. 1 ] future. b := [ Checkpoint reach: #b. 2 ] future. \
                  c := [ Checkpoint reach: #c. 3 ] future. Checkpoint reach: #main. a value + b value + c value";
    let traces: Vec<Vec<String>> = [7u64, 7, 8, 9, 10, 11]
        .iter()
        .map(|&seed| {
            let mut s = Session::open(seed, None);
            assert_eq!(s.int(source), 6);
            s.trace()
        })
        .collect();
    assert_eq!(traces[0], traces[1], "seed 7 replays");
    assert!(
        traces[1..].iter().any(|t| *t != traces[0]),
        "some other seed interleaves differently: {traces:?}"
    );
}

#[test]
fn scripts_force_both_orders_and_roles_filter_arrivals() {
    for (order, expected_first) in [("#(left right)", "left"), ("#(right left)", "right")] {
        let mut s = Session::open(1, None);
        let source = format!(
            "| script l r | script := ScheduleScript named: #order. script sequence: {order}. script install. \
             l := [ Checkpoint reach: #left. 1 ] future. r := [ Checkpoint reach: #right. 2 ] future. \
             l value + r value + (script isComplete ifTrue: [ 10 ] ifFalse: [ 0 ]) + (script uninstall ifTrue: [ 100 ] ifFalse: [ 0 ])"
        );
        assert_eq!(s.int(&source), 113);
        let trace = s.trace();
        let first = trace
            .iter()
            .find(|n| *n == "left" || *n == "right")
            .cloned()
            .unwrap();
        assert_eq!(first, expected_first, "{trace:?}");
        assert_eq!(s.sched.take_completed_scripts(), vec!["order"]);
    }
    let mut s = Session::open(1, None);
    assert_eq!(
        s.int(
            "| script r o | script := ScheduleScript named: #roles. script thread: #recipient sequence: #(one two). \
             script install. r := [ Processor activeProcess name: 'recipient'. Checkpoint reach: #one. Checkpoint reach: #two. 1 ] future. \
             o := [ Checkpoint reach: #two. Checkpoint reach: #one. 2 ] future. \
             r value + o value + (script uninstall ifTrue: [ 10 ] ifFalse: [ 0 ])"
        ),
        13
    );
    // An invalid script never installs.
    assert_eq!(
        s.int(
            "| script | script := ScheduleScript named: #bad. script sequence: #(a b). script order: #b before: #a. \
             [ script install. 0 ] on: InvalidSchedule do: [ :e | e return: 1 ]"
        ),
        1
    );
    assert!(!s.sched.has_script());
}

#[test]
fn a_held_settlement_woken_before_its_release_holds_again() {
    // Slice WS-K28 (ADR-011 A.1, C.3; F-34.3-011, ConformanceTransferTest >>
    // testRecipientTerminatesWhileProducerInsidePublication): the producer's settlement holds at
    // #escrowPublishBeforeAcceptance, the recipient terminates and abandons the endpoint, and a
    // wake that is not the hold's release reaches the held producer — the moot wake the parallel
    // executor leaves for a process's next park (`Scheduler::wake`). The settlement stays held:
    // before the fix its re-run assembly found the endpoint abandoned and sent the unit to managed
    // discard without arriving at the checkpoint again, so the producer completed before
    // #releasePublication (1 seed in about 30,000 of the parallel soak).
    let mut s = Session::open(1, None);
    assert_eq!(
        s.int("Smalltalk at: #K28Log put: (SharedStorage size: 2 initial: nil). 0"),
        0
    );
    let producer = s.int(
        "| script recipient | script := ScheduleScript named: #k28. \
         script checkpoint: #escrowPublishBeforeAcceptance for: #producer. \
         script checkpoint: #recipientReturns for: #recipient. \
         script checkpoint: #releasePublication. \
         script order: #escrowPublishBeforeAcceptance before: #recipientReturns. \
         script order: #releasePublication before: #escrowPublishBeforeAcceptance. script install. \
         recipient := Task execute: [ | endpoint | Processor activeProcess name: 'recipient'. \
            endpoint := TransferReceiver new. K28Log at: 1 put: endpoint. \
            K28Log at: 2 put: (Task execute: [ Processor activeProcess name: 'producer'. \
               TransferResult build: [ Array new: 3 ] ] transferTo: endpoint) observation. \
            Checkpoint reach: #recipientReturns. #returned ]. \
         recipient observation value == #returned ifFalse: [ ^ -1 ]. \
         (K28Log at: 1) isAbandoned ifFalse: [ ^ -2 ]. \
         (RuntimeDiagnostics processes detect: [ :row | (row at: 2) = 'producer' ]) at: 1",
    );
    let producer = Pid(u64::try_from(producer).expect("the producer's pid"));
    let parked = |s: &Session| s.sched.slot(producer).map(|slot| slot.state());
    assert_eq!(parked(&s), Some(SlotState::Waiting), "the producer holds");
    let discarded = s.interp.ledger.counts().discarded_units;
    // The wake that is not a release: the held producer becomes runnable.
    assert!(s.sched.wake(producer), "the producer was parked");
    assert_eq!(
        s.int(
            "| var n | n := 0. [ (K28Log at: 2) isPending and: [ (n := n + 1) < 100 ] ] \
             whileTrue: [ Processor yield ]. (K28Log at: 2) isPending ifTrue: [ 1 ] ifFalse: [ 0 ]"
        ),
        1,
        "the producer still holds after the wake: {:?}",
        s.trace()
    );
    assert_eq!(
        parked(&s),
        Some(SlotState::Waiting),
        "parked at the hold again"
    );
    assert_eq!(s.interp.ledger.counts().discarded_units, discarded);
    // The release: the publication re-validates the endpoint, the unit goes to managed discard
    // and the producer succeeds (§4.20.2).
    assert_eq!(
        s.int(
            "Checkpoint reach: #releasePublication. \
             [ (K28Log at: 2) isPending ] whileTrue: [ Processor yield ]. \
             ((K28Log at: 2) isCompleted ifTrue: [ 1 ] ifFalse: [ 0 ]) \
               + ((K28Log at: 1) isAbandoned ifTrue: [ 10 ] ifFalse: [ 0 ]) \
               + ((ScheduleScript named: #k28) uninstall ifTrue: [ 100 ] ifFalse: [ 0 ])"
        ),
        111
    );
    assert_eq!(s.interp.ledger.counts().discarded_units, discarded + 1);
}

#[test]
fn a_settlement_held_at_escrow_published_woken_before_its_release_holds_again() {
    // Slice WS-K28 (the review's m2; ADR-011 A.1, C.3): the producer has published — the endpoint
    // is `Ready` — and its settlement holds at #escrowPublished, to resume at settlement proper;
    // a wake that is not the hold's release reaches it. It stays held, pending, until
    // #releasePublication; then it succeeds and the recipient claims the unit. Before the fix the
    // wake completed the producer at once; a re-park that lost the stashed settlement would re-run
    // the publication on the release and fail the producer (the endpoint no longer `Pending`).
    let mut s = Session::open(1, None);
    assert_eq!(
        s.int("Smalltalk at: #K28Pub put: (SharedStorage size: 3 initial: nil). 0"),
        0
    );
    let producer = s.int(
        "| script recipient | script := ScheduleScript named: #k28pub. \
         script checkpoint: #escrowPublished for: #producer. \
         script checkpoint: #releasePublication. \
         script order: #releasePublication before: #escrowPublished. script install. \
         recipient := Task execute: [ | endpoint | Processor activeProcess name: 'recipient'. \
            endpoint := TransferReceiver new. K28Pub at: 1 put: endpoint. \
            K28Pub at: 2 put: (Task execute: [ Processor activeProcess name: 'producer'. \
               TransferResult build: [ Array new: 3 ] ] transferTo: endpoint) observation. \
            Checkpoint await: #k28Claim. endpoint claim size ]. \
         K28Pub at: 3 put: recipient observation. \
         Checkpoint await: #escrowPublished. \
         (K28Pub at: 1) isReady ifFalse: [ ^ -1 ]. \
         (K28Pub at: 2) isPending ifFalse: [ ^ -2 ]. \
         (RuntimeDiagnostics processes detect: [ :row | (row at: 2) = 'producer' ]) at: 1",
    );
    let producer = Pid(u64::try_from(producer).expect("the producer's pid"));
    let parked = |s: &Session| s.sched.slot(producer).map(|slot| slot.state());
    assert_eq!(parked(&s), Some(SlotState::Waiting), "the producer holds");
    // The wake that is not a release.
    assert!(s.sched.wake(producer), "the producer was parked");
    assert_eq!(
        s.int(
            "| var n | n := 0. [ (K28Pub at: 2) isPending and: [ (n := n + 1) < 100 ] ] \
             whileTrue: [ Processor yield ]. (K28Pub at: 2) isPending ifTrue: [ 1 ] ifFalse: [ 0 ]"
        ),
        1,
        "the producer still holds after the wake: {:?}",
        s.trace()
    );
    assert_eq!(
        parked(&s),
        Some(SlotState::Waiting),
        "parked at the hold again"
    );
    // The release: settlement proper, then the recipient's claim.
    assert_eq!(
        s.int(
            "Checkpoint reach: #releasePublication. \
             [ (K28Pub at: 2) isPending ] whileTrue: [ Processor yield ]. \
             Checkpoint reach: #k28Claim. \
             ((K28Pub at: 2) isCompleted ifTrue: [ 1 ] ifFalse: [ 0 ]) \
               + ((K28Pub at: 3) value = 3 ifTrue: [ 10 ] ifFalse: [ 0 ]) \
               + ((ScheduleScript named: #k28pub) uninstall ifTrue: [ 100 ] ifFalse: [ 0 ])"
        ),
        111
    );
}

#[test]
fn a_cancelled_hold_does_not_hold_a_later_settlement_hold() {
    // Slice WS-K28 (the review's m1; ADR-011 A.1, C.3; ADR-018 I): a borrower held at a declared
    // Smalltalk checkpoint (#k28rHeld, ordered after #k28rLate, which nobody reaches) is cancelled
    // there — its sibling fails and the scope cancels it (§10.5). The cancellation is delivered
    // at the re-sent primitive without a re-arrival, so its hold-list entry at #k28rHeld stays.
    // Its settlement then holds at #leaseReturnBeforeAcceptance, ordered after #k28rGate, and
    // #k28rGate's release must resume it: the settlement looks for its hold at that checkpoint,
    // not at any. Answer 1: not settled before the gate (0), settled after it (1).
    let mut s = Session::open(1, None);
    assert_eq!(
        s.int("Smalltalk at: #K28R put: (SharedStorage size: 4 initial: 9). 0"),
        0
    );
    let answer = s.int(
        "| script region data | script := ScheduleScript named: #k28r. \
         script checkpoint: #k28rHeld for: 'k28rb'. \
         script checkpoint: #k28rLate. \
         script checkpoint: #leaseReturnBeforeAcceptance for: 'k28rb'. \
         script checkpoint: #k28rGate. \
         script order: #k28rLate before: #k28rHeld. \
         script order: #k28rGate before: #leaseReturnBeforeAcceptance. \
         script install. \
         region := OwnedRegion create. \
         data := region allocateDuring: [ Array new: 2 ]. \
         [ TaskScope run: [ :scope | | borrower failer | \
             borrower := scope \
               fork: [ Processor activeProcess name: 'k28rb'. data at: 1 put: 1. \
                       Checkpoint reach: #k28rHeld. 7 ] \
               under: (BorrowRequest exclusive: region control wholeRegionFootprint). \
             failer := scope fork: [ Processor activeProcess name: 'k28rf'. \
               Checkpoint await: #k28rHeld. Error signal: 'the sibling fails' ]. \
             Checkpoint await: #leaseReturnBeforeAcceptance. \
             K28R at: 1 put: (borrower isSettled ifTrue: [ 1 ] ifFalse: [ 0 ]). \
             Checkpoint reach: #k28rGate. \
             1 to: 500 do: [ :i | borrower isSettled ifFalse: [ Processor yield ] ]. \
             K28R at: 2 put: (borrower isSettled ifTrue: [ 1 ] ifFalse: [ 0 ]). \
             (ScheduleScript named: #k28r) uninstall. \
             scope join ] ] on: ScopeFailure do: [ :e | e return: nil ]. \
         (K28R at: 1) * 10 + (K28R at: 2)",
    );
    assert_eq!(
        answer,
        1,
        "the borrower's settlement resumes on #k28rGate's release (10 * before + after): {:?}",
        s.trace()
    );
    assert!(!s.sched.has_script());
}

/// The script of slice WS-K29's tests: `#k29Held`, bound to the process named `k29v`, held until
/// `#k29Late`, which the test reaches when it means to release it.
const K29_SCRIPT: &str = "| script | script := ScheduleScript named: #k29. \
     script checkpoint: #k29Held for: 'k29v'. script checkpoint: #k29Late. \
     script order: #k29Late before: #k29Held. script install. 0";

/// Spawns the task `k29v` running `body` (which names itself first), waits until it has arrived at
/// `#k29Held`, cancels it, and lets it run until its `ensure:` block has set `K29Log at: 1` (the
/// last thing before the wait the test means). Answers the task's pid.
fn cancel_while_held(s: &mut Session, body: &str) -> Pid {
    assert_eq!(
        s.int("Smalltalk at: #K29Log put: (SharedStorage size: 3 initial: 0). 0"),
        0
    );
    let source = format!(
        "| t pid var n | t := Task execute: [ Processor activeProcess name: 'k29v'. {body} ]. \
         K29Log at: 3 put: t observation. Checkpoint await: #k29Held. \
         pid := (RuntimeDiagnostics processes detect: [ :row | (row at: 2) = 'k29v' ]) at: 1. \
         t cancel. n := 0. \
         [ (K29Log at: 1) = 0 and: [ (n := n + 1) < 1000 ] ] whileTrue: [ Processor yield ]. \
         5 timesRepeat: [ Processor yield ]. pid"
    );
    let pid = Pid(u64::try_from(s.int(&source)).expect("the task's pid"));
    assert_eq!(
        s.sched.slot(pid).map(|slot| slot.state()),
        Some(SlotState::Waiting),
        "the cancelled task waits in its ensure: block"
    );
    pid
}

/// The seeds slice WS-K29's reference tests run under (the review's n4).
const K29_SEEDS: [u64; 4] = [1, 2, 3, 4];

#[test]
fn a_hold_cancelled_at_its_checkpoint_leaves_the_hold_list() {
    for seed in K29_SEEDS {
        hold_cancelled_at_its_checkpoint(seed);
    }
}

fn hold_cancelled_at_its_checkpoint(seed: u64) {
    // Slice WS-K29 (the WS-K28 review's m1; ADR-011 A.1, B.2, B.4): `k29v` holds at #k29Held and
    // is cancelled there; the cancellation is delivered at the re-sent primitive (the `Resend`
    // frame), and its `ensure:` block then awaits #k29After. The hold list no longer names it at
    // #k29Held: the deadlock report names the wait it is in — before the fix it named the hold it
    // had left ("parked at #k29Held waiting for #k29Late") — and #k29Late's release, which before
    // the fix woke it out of that wait, finds no entry of it.
    let mut s = Session::open(seed, None);
    assert_eq!(s.int(K29_SCRIPT), 0);
    let victim = cancel_while_held(
        &mut s,
        "[ Checkpoint reach: #k29Held ] ensure: [ K29Log at: 1 put: 1. \
         Checkpoint await: #k29After ]",
    );
    let report = s.sched.deadlock_report().expect("the task waits for ever");
    assert!(
        report.starts_with(&format!(
            "deadlock: process {} awaiting #k29After; script #k29 remaining #k29Late",
            victim.0
        )),
        "seed {seed}: {report}"
    );
    assert!(
        !s.sched
            .holds_at_checkpoint(victim, mt_core::CheckpointId(0)),
        "the cancelled hold's entry is gone"
    );
    // The release, then #k29After: the task finishes its unwinding, cancelled.
    assert_eq!(
        s.int(
            "Checkpoint reach: #k29Late. Checkpoint reach: #k29After. \
             [ (K29Log at: 3) isPending ] whileTrue: [ Processor yield ]. \
             ((K29Log at: 3) isCancelled ifTrue: [ 1 ] ifFalse: [ 0 ]) \
               + ((ScheduleScript named: #k29) uninstall ifTrue: [ 10 ] ifFalse: [ 0 ])"
        ),
        11
    );
}

#[test]
fn a_cancelled_hold_arriving_again_holds_until_its_release() {
    for seed in K29_SEEDS {
        cancelled_hold_arriving_again(seed);
    }
}

fn cancelled_hold_arriving_again(seed: u64) {
    // Slice WS-K29 (ADR-011 A.1, B.2): `k29v`, cancelled while held at #k29Held, arrives there
    // again from its `ensure:` block. The scheduler takes it, as before, for the holder's
    // re-arrival — the name is its own — and holds it until #k29Late's release; with its entry
    // gone since the delivery, the re-arrival lists it again, or the release would not wake it.
    let mut s = Session::open(seed, None);
    assert_eq!(s.int(K29_SCRIPT), 0);
    let victim = cancel_while_held(
        &mut s,
        "[ Checkpoint reach: #k29Held ] ensure: [ K29Log at: 1 put: 1. \
         Checkpoint reach: #k29Held. K29Log at: 2 put: 1 ]",
    );
    assert!(
        s.sched
            .holds_at_checkpoint(victim, mt_core::CheckpointId(0)),
        "the re-arrival is held, and listed"
    );
    assert_eq!(
        s.int(
            "| var n | n := 0. Checkpoint reach: #k29Late. \
             [ (K29Log at: 3) isPending and: [ (n := n + 1) < 1000 ] ] \
               whileTrue: [ Processor yield ]. \
             (K29Log at: 2) + ((K29Log at: 3) isCancelled ifTrue: [ 10 ] ifFalse: [ 0 ]) \
               + ((ScheduleScript named: #k29) uninstall ifTrue: [ 100 ] ifFalse: [ 0 ])"
        ),
        111,
        "seed {seed}: the release resumes the re-arrival: {:?}",
        s.trace()
    );
}

#[test]
fn an_await_cancelled_at_its_checkpoint_leaves_the_awaiters() {
    for seed in K29_SEEDS {
        await_cancelled_at_its_checkpoint(seed);
    }
}

fn await_cancelled_at_its_checkpoint(seed: u64) {
    // Slice WS-K29 (ADR-011 A.1, B.4): an awaiter cancelled while it waits for a name nobody
    // reaches, without a script, whose `ensure:` block awaits another name. Its first entry goes
    // with the delivery: the deadlock report names the wait it is in (before the fix: the one it
    // had left).
    let mut s = Session::open(seed, None);
    assert_eq!(
        s.int("Smalltalk at: #K29Log put: (SharedStorage size: 3 initial: 0). 0"),
        0
    );
    let victim = s.int(
        "| t pid var n | t := Task execute: [ Processor activeProcess name: 'k29a'. \
            [ Checkpoint await: #k29Never ] ensure: [ K29Log at: 1 put: 1. \
              Checkpoint await: #k29Cleanup ] ]. \
         K29Log at: 3 put: t observation. n := 0. \
         [ (RuntimeDiagnostics processes anySatisfy: [ :row | (row at: 2) = 'k29a' \
             and: [ (row at: 4) == #waiting and: [ (row at: 5) == #checkpoint ] ] ]) not \
           and: [ (n := n + 1) < 1000 ] ] whileTrue: [ Processor yield ]. \
         pid := (RuntimeDiagnostics processes detect: [ :row | (row at: 2) = 'k29a' ]) at: 1. \
         t cancel. n := 0. \
         [ (K29Log at: 1) = 0 and: [ (n := n + 1) < 1000 ] ] whileTrue: [ Processor yield ]. \
         5 timesRepeat: [ Processor yield ]. pid",
    );
    let victim = Pid(u64::try_from(victim).expect("the task's pid"));
    let report = s.sched.deadlock_report().expect("the task waits for ever");
    assert!(
        report.starts_with(&format!(
            "deadlock: process {} awaiting #k29Cleanup",
            victim.0
        )),
        "seed {seed}: {report}"
    );
    assert_eq!(
        s.int(
            "Checkpoint reach: #k29Cleanup. \
             [ (K29Log at: 3) isPending ] whileTrue: [ Processor yield ]. \
             (K29Log at: 3) isCancelled ifTrue: [ 1 ] ifFalse: [ 0 ]"
        ),
        1
    );
}

/// The script of slice WS-K29's join tests: the owner `k29o`'s `#scopeJoinParked` held until
/// `#k29Late`.
const K29_JOIN_SCRIPT: &str = "| script | script := ScheduleScript named: #k29j. \
     script checkpoint: #scopeJoinParked for: 'k29o'. script checkpoint: #k29Late. \
     script order: #k29Late before: #scopeJoinParked. script install. 0";

/// Spawns the task `k29o`, whose `TaskScope run:` forks a child that waits until its owner holds
/// at `#scopeJoinParked` and then settles, with `ensure` around the scope (`K29Log at: 3` the
/// task's observation, `at: 4` its cancellation capability); waits until the child has settled,
/// its owner still held. Answers the owner's pid.
fn hold_a_settled_join(s: &mut Session, ensure: &str) -> Pid {
    assert_eq!(
        s.int("Smalltalk at: #K29Log put: (SharedStorage size: 4 initial: 0). 0"),
        0
    );
    assert_eq!(s.int(K29_JOIN_SCRIPT), 0);
    let source = format!(
        "| t pid var n | t := Task execute: [ Processor activeProcess name: 'k29o'. \
            [ TaskScope run: [ :scope | scope fork: [ Processor activeProcess name: 'k29c'. \
                Checkpoint await: #scopeJoinParked. K29Log at: 2 put: 1 ] ]. #joined ] \
              ensure: [ {ensure} ] ]. \
         K29Log at: 3 put: t observation. K29Log at: 4 put: t cancellation. \
         Checkpoint await: #scopeJoinParked. \
         pid := (RuntimeDiagnostics processes detect: [ :row | (row at: 2) = 'k29o' ]) at: 1. \
         n := 0. [ ((K29Log at: 2) = 0 or: [ RuntimeDiagnostics processes anySatisfy: [ :row | \
             (row at: 2) = 'k29c' ] ]) and: [ (n := n + 1) < 1000 ] ] \
           whileTrue: [ Processor yield ]. pid"
    );
    let pid = Pid(u64::try_from(s.int(&source)).expect("the owner's pid"));
    assert_eq!(
        s.sched.slot(pid).map(|slot| slot.state()),
        Some(SlotState::Waiting),
        "the owner holds at #scopeJoinParked"
    );
    assert!(s.sched.holds_at_checkpoint(pid, mt_core::CheckpointId(0)));
    pid
}

#[test]
fn a_join_hold_ended_by_the_owners_cancellation_leaves_the_hold_list() {
    // Slice WS-K29 (the review's m1; ADR-011 A.1, B.4; ADR-018 E.5): `k29o` holds at
    // #scopeJoinParked behind #k29Late, its child settles, and it is cancelled there. The scope's
    // exit accepts the cancellation in the join and, the scope settled, ends without arriving at
    // the checkpoint again; its `ensure:` block then awaits #k29After. The hold list no longer
    // names it: before the fix the deadlock report read "parked at #scopeJoinParked waiting for
    // #k29Late".
    for seed in K29_SEEDS {
        let mut s = Session::open(seed, None);
        let owner = hold_a_settled_join(&mut s, "K29Log at: 1 put: 1. Checkpoint await: #k29After");
        assert_eq!(
            s.int(
                "| var n | (K29Log at: 4) cancel. n := 0. \
                 [ (K29Log at: 1) = 0 and: [ (n := n + 1) < 1000 ] ] whileTrue: [ Processor yield ]. \
                 5 timesRepeat: [ Processor yield ]. K29Log at: 1"
            ),
            1,
            "seed {seed}: the owner's ensure: block runs"
        );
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
fn a_join_held_at_scope_join_parked_woken_before_its_release_holds_again() {
    // Slice WS-K29 (the review's n1; ADR-011 A.1, C.3's fix notes "WS-K28"; ADR-018 E.5): the
    // owner holds at #scopeJoinParked, its child settles, and a wake that is not the release
    // reaches it — the moot wake the parallel executor leaves for a process's next park, here
    // from the host. Its exit stays held until #k29Late: before the fix it found the scope settled
    // and ended without the release.
    for seed in K29_SEEDS {
        let mut s = Session::open(seed, None);
        let owner = hold_a_settled_join(&mut s, "nil");
        assert!(s.sched.wake(owner), "seed {seed}: the owner was held");
        assert_eq!(
            s.int(
                "| var n | n := 0. [ (K29Log at: 3) isPending and: [ (n := n + 1) < 100 ] ] \
                 whileTrue: [ Processor yield ]. (K29Log at: 3) isPending ifTrue: [ 1 ] ifFalse: [ 0 ]"
            ),
            1,
            "seed {seed}: the owner still holds after the wake: {:?}",
            s.trace()
        );
        assert_eq!(
            s.sched.slot(owner).map(|slot| slot.state()),
            Some(SlotState::Waiting)
        );
        assert!(s.sched.holds_at_checkpoint(owner, mt_core::CheckpointId(0)));
        assert_eq!(
            s.int(
                "Checkpoint reach: #k29Late. [ (K29Log at: 3) isPending ] whileTrue: [ Processor yield ]. \
                 ((K29Log at: 3) value == #joined ifTrue: [ 1 ] ifFalse: [ 0 ]) \
                   + ((ScheduleScript named: #k29j) uninstall ifTrue: [ 10 ] ifFalse: [ 0 ])"
            ),
            11,
            "seed {seed}"
        );
    }
}

#[test]
fn an_owner_whose_child_cancels_it_and_settles_at_once_loses_no_child() {
    // §10.3 (F-34.3-874; ADR-018's amendment on the next settled child): the owner waits in nextSettled.
    // One child cancels it and settles, as a rule before the owner runs again, so that the settlement
    // finds the owner noted as waiting and the owner finds itself cancelled. The wait has taken
    // nothing: the cleanup block is answered both children, each once.
    for seed in K29_SEEDS {
        let mut s = Session::open(seed, None);
        assert_eq!(
            s.int("Smalltalk at: #NextLog put: (SharedStorage size: 4 initial: 0). 0"),
            0
        );
        assert_eq!(
            s.int(
                "| t | t := Task execute: [ Processor activeProcess name: 'nextOwner'. \
                    TaskScope run: [ :scope | | first second | scope keepSettled. \
                      first := scope fork: [ [ true ] whileTrue: [ Processor yield ] ]. \
                      second := scope fork: [ [ (NextLog at: 1) = 1 ] whileFalse: [ Processor yield ]. \
                        (NextLog at: 2) cancel ]. \
                      [ scope nextSettled. NextLog at: 3 put: 1 ] ensure: [ | one other | \
                        one := scope nextSettled. other := scope nextSettled. \
                        (((one == first and: [ other == second ]) or: [ \
                          one == second and: [ other == first ] ]) and: [ scope nextSettled isNil ]) \
                            ifTrue: [ NextLog at: 4 put: 1 ] ] ] ]. \
                 NextLog at: 2 put: t cancellation. \
                 [ RuntimeDiagnostics processes anySatisfy: [ :row | (row at: 2) = 'nextOwner' \
                     and: [ (row at: 4) == #waiting and: [ (row at: 5) == #scope ] ] ] ] \
                   whileFalse: [ Processor yield ]. \
                 NextLog at: 1 put: 1. \
                 [ t observation isPending ] whileTrue: [ Processor yield ]. \
                 (NextLog at: 3) * 10 + (NextLog at: 4)"
            ),
            1,
            "seed {seed}: {:?}",
            s.trace()
        );
    }
}

/// The script of slice WS-WK's hold tests: the process `wkCloser`'s `#actorClosed` held until
/// `#wkLate`.
const WK_SCRIPT: &str = "Smalltalk at: #WkLog put: (SharedStorage size: 2 initial: nil). \
     [ | script | script := ScheduleScript named: #wkClosed. \
       script checkpoint: #actorClosed for: 'wkCloser'. script checkpoint: #wkLate. \
       script order: #wkLate before: #actorClosed. script install ] value. 0";

/// A process that closes an actor it spawned, held at `#actorClosed` once `WK_SCRIPT` is
/// installed: the primitive, executed again, finds the actor closed and answers without arriving
/// at the checkpoint again (ADR-018 I), so only the hold itself keeps it there.
const WK_CLOSER: &str = "| control | \
     control := Actor spawn: ActorTestRecorder with: (ActorSpec named: 'wkActor'). \
     Processor activeProcess name: 'wkCloser'. control close. 7";

/// The steps `pid` has run, read while it is parked.
fn steps_of(s: &Session, pid: Pid) -> u64 {
    s.sched
        .with_process(pid, |p| p.steps)
        .expect("a parked process lies in its slot")
}

/// Wakes the held `pid` for nothing three times: each time it parks at its hold again without
/// having run a step.
fn wake_for_nothing(s: &mut Session, pid: Pid, context: &str) {
    let steps = steps_of(s, pid);
    for _ in 0..3 {
        assert!(s.sched.wake(pid), "{context}: the process was parked");
        until_parked(s, pid);
        assert_eq!(steps_of(s, pid), steps, "{context}: no step ran");
        assert!(
            s.sched.holds_at_checkpoint(pid, mt_core::CheckpointId(0)),
            "{context}"
        );
    }
}

#[test]
fn a_hold_outlasts_a_wake_for_nothing() {
    // Slice WS-WK (ADR-011 B.2; ActorTest >> testActorClosedFollowsTheTransition): `wkCloser`
    // holds at #actorClosed behind #wkLate, and wakes that are not the release reach it. Before
    // the slice its step ran at the first: the primitive found the actor closed and the process
    // ended before #wkLate. Under the parallel executor a wake is also left for it while it runs,
    // which its park at the hold takes (`Scheduler::wake`).
    for seed in K29_SEEDS {
        let mut s = Session::open(seed, None);
        assert_eq!(s.int(WK_SCRIPT), 0);
        let closer = s.admit(WK_CLOSER);
        until_parked(&mut s, closer);
        wake_for_nothing(&mut s, closer, &format!("seed {seed}"));
        assert_eq!(s.int("Checkpoint reach: #wkLate. 0"), 0);
        assert_eq!(s.run_to_its_end(closer), 7, "seed {seed}: released");
        assert_eq!(s.sched.uninstall_script(), Some(true), "seed {seed}");
    }
    for round in 0..8 {
        let (mut s, pool) = open_parallel(2);
        let deadline = || Some(std::time::Instant::now() + HANG);
        assert_eq!(s.int_until(WK_SCRIPT, deadline()), 0);
        let closer = s.admit(WK_CLOSER);
        // The wake it is left with, unless it holds already.
        s.sched.wake(closer);
        until_parked(&mut s, closer);
        wake_for_nothing(&mut s, closer, &format!("round {round}"));
        assert_eq!(s.int_until("Checkpoint reach: #wkLate. 0", deadline()), 0);
        assert_eq!(s.run_to_its_end(closer), 7, "round {round}: released");
        assert_eq!(s.sched.uninstall_script(), Some(true), "round {round}");
        drop(pool);
    }
}

#[test]
fn a_cancellation_ends_a_hold_that_outlasted_a_wake() {
    // Slice WS-WK (ADR-011 B.4): `wkCloser`, a task this time, holds at #actorClosed, is woken
    // for nothing and holds on; its cancellation then ends the hold, at which it is delivered,
    // and takes its entry off the hold list.
    for seed in K29_SEEDS {
        let mut s = Session::open(seed, None);
        assert_eq!(s.int(WK_SCRIPT), 0);
        let source = format!(
            "| t | t := Task execute: [ {WK_CLOSER} ]. WkLog at: 1 put: t observation. \
             WkLog at: 2 put: t cancellation. \
             [ RuntimeDiagnostics processes anySatisfy: [ :row | (row at: 2) = 'wkCloser' \
                 and: [ (row at: 5) == #checkpoint ] ] ] whileFalse: [ Processor yield ]. \
             (RuntimeDiagnostics processes detect: [ :row | (row at: 2) = 'wkCloser' ]) at: 1"
        );
        let closer = Pid(u64::try_from(s.int(&source)).expect("the closer's pid"));
        wake_for_nothing(&mut s, closer, &format!("seed {seed}"));
        assert_eq!(
            s.int(
                "(WkLog at: 2) cancel. [ (WkLog at: 1) isPending ] whileTrue: [ Processor yield ]. \
                 (WkLog at: 1) isCancelled ifTrue: [ 1 ] ifFalse: [ 0 ]"
            ),
            1,
            "seed {seed}"
        );
        assert!(
            !s.sched
                .holds_at_checkpoint(closer, mt_core::CheckpointId(0))
        );
        assert_eq!(s.sched.uninstall_script(), Some(false), "seed {seed}");
    }
}

#[test]
fn a_hold_a_masked_request_passed_never_parks_its_process_later() {
    // Slice WS-WK (§8.3; ADR-011 B.4): `wkCloser` closes its actor from an `ensure:` block and
    // holds at #actorClosed when its cancellation is requested. The request is masked there, so
    // the step runs, as it always has, and the primitive answers without arriving again, its entry
    // still on the hold list. Delivered after the block, the cancellation runs the outer `ensure:`
    // block, which yields: a look made at each of its runs would park it at the hold it has left,
    // behind a #wkLate nobody reaches; the look is made once for each wake.
    for seed in K29_SEEDS {
        let mut s = Session::open(seed, None);
        assert_eq!(s.int(WK_SCRIPT), 0);
        assert_eq!(
            s.int(
                "| t | t := Task execute: [ | control | \
                     control := Actor spawn: ActorTestRecorder with: (ActorSpec named: 'wkActor'). \
                     Processor activeProcess name: 'wkCloser'. \
                     [ [ 1 ] ensure: [ control close. WkLog at: 2 put: #closed ]. \
                       Processor yield. WkLog at: 2 put: #wentOn ] \
                       ensure: [ 20 timesRepeat: [ Processor yield ]. \
                                 WkLog at: 1 put: #cleaned ] ]. \
                 [ RuntimeDiagnostics processes anySatisfy: [ :row | (row at: 2) = 'wkCloser' \
                     and: [ (row at: 5) == #checkpoint ] ] ] whileFalse: [ Processor yield ]. \
                 t cancel. [ t observation isPending ] whileTrue: [ Processor yield ]. \
                 (t observation isCancelled and: [ (WkLog at: 2) == #closed \
                   and: [ (WkLog at: 1) == #cleaned ] ]) ifTrue: [ 1 ] ifFalse: [ 0 ]"
            ),
            1,
            "seed {seed}"
        );
        assert_eq!(s.sched.uninstall_script(), Some(false), "seed {seed}");
    }
}

#[test]
fn diagnostics_answer_processes_and_ledger_counts() {
    let mut s = Session::open(1, None);
    assert_eq!(
        s.int("(RuntimeDiagnostics processes detect: [ :row | (row at: 4) == #running ]) at: 1"),
        1,
        "the running process is pid 1 (the first the scheduler handed out)"
    );
    assert_eq!(s.int("RuntimeDiagnostics ledgerCounts size"), 17);
    assert_eq!(
        s.int("(RuntimeDiagnostics ledgerCounts at: 11)"),
        0,
        "no lease lives"
    );
    assert_eq!(s.int("(RuntimeDiagnostics ledgerCounts at: 12)"), 16_384);
    assert_eq!(s.int("(RuntimeDiagnostics ledgerCounts at: 14)"), 4_096);
    assert_eq!(s.int("(RuntimeDiagnostics ledgerCounts at: 1)"), 1);
    assert_eq!(
        s.int("Processor checkCancellation == Processor ifTrue: [ 1 ] ifFalse: [ 0 ]"),
        1
    );
}

#[test]
fn without_the_transaction_rows_the_owned_read_methods_answer_their_bodies() {
    // ADR-T01 F row H14 (ADR-019 C.12 as amended; slice tessera-hood-readset): this registry
    // carries the kernel's and the facilities' rows, not `mt-tx`'s, as a runtime without the
    // transaction primitives does: `Transaction recordReads` answers its body's nil and
    // `Transaction readObjects` its body's empty Array — a literal, read-only, so no caller can
    // grow a record nobody keeps.
    let mut s = Session::open(1, None);
    assert_eq!(
        s.int(
            "| a read | a := Array new: 1. read := Transaction readObjects. \
             (Transaction recordReads isNil and: [ a at: 1. \
               read isEmpty and: [ read isArray ] ]) ifTrue: [ 1 ] ifFalse: [ 0 ]"
        ),
        1
    );
}

#[test]
fn fault_injection_answers_not_available_without_the_feature() {
    let mut s = Session::open(1, None);
    let answer = s.int(
        "| a | a := RuntimeFaultInjection failAt: #beforeCompoundAcceptance class: #admission nth: 1 \
         during: [ [ [ 3 ] future value ] on: ResourceExhausted do: [ :e | e return: nil ] ]. \
         a == #notAvailable ifTrue: [ 1 ] ifFalse: [ a == true ifTrue: [ 2 ] ifFalse: [ 3 ] ]",
    );
    if mt_ledger::is_available() {
        assert_eq!(answer, 2, "the governor fired at the first admission check");
    } else {
        assert_eq!(answer, 1);
    }
    assert_eq!(
        s.int(
            "[ RuntimeFaultInjection failAt: #nowhere class: #admission nth: 1 during: [ nil ]. 0 ] \
             on: InvalidArgument do: [ :e | e return: 1 ]"
        ),
        1
    );
    let _ = Step::Yield;
}

/// `Task >> priority:` (ADR-011 C.4, §8.11.6) under the reference executor: two equal loops,
/// one lowered to band 0 and one raised to band 2 while they wait, finish high band first under
/// every seed — the weighted round-robin of `[1, 4, 16]` (ADR-003) draws the high band sixteen
/// times as often while both run —, and swapping the priorities swaps the order, so it is the
/// band and not the creation order. The low task still finishes (§27.2: no band starves).
#[test]
fn base_priority_orders_the_bands_in_reference_mode() {
    for (first, second, expected_first) in [(0, 2, "secondDone"), (2, 0, "firstDone")] {
        let source = format!(
            "| first second | \
             first := Task execute: [ Checkpoint await: #bandsGo. 1 to: 2000 do: [ :i | i * 2 ]. \
                 Checkpoint reach: #firstDone. Processor activeProcess priority ]. \
             second := Task execute: [ Checkpoint await: #bandsGo. 1 to: 2000 do: [ :i | i * 2 ]. \
                 Checkpoint reach: #secondDone. Processor activeProcess priority ]. \
             first priority: {first}. second priority: {second}. \
             Checkpoint reach: #bandsGo. \
             (first value * 10) + second value"
        );
        for seed in 1..=20 {
            let mut s = Session::open(seed, None);
            assert_eq!(s.int(&source), first * 10 + second, "seed {seed}");
            let trace = s.trace();
            let at = |name: &str| trace.iter().position(|n| n == name).expect(name);
            let other = if expected_first == "firstDone" {
                "secondDone"
            } else {
                "firstDone"
            };
            assert!(
                at(expected_first) < at(other),
                "seed {seed}: the high band ends first: {trace:?}"
            );
        }
    }
}

/// A queued task changes band in the run queue itself (ADR-011 C.4: the record and the
/// scheduler slot are updated together): created and raised before it ever runs, it is picked
/// in the high band and reports it; the creator's priority is untouched.
#[test]
fn a_queued_task_moves_into_its_new_band() {
    let mut s = Session::open(3, None);
    assert_eq!(
        s.int(
            "| task | task := Task execute: [ Processor activeProcess priority ]. task priority: 2. \
             (task value * 10) + Processor activeProcess priority"
        ),
        21
    );
}

/// ADR-017 C (slice A4.1): messages to an actor run as turns in acceptance order, one at a time,
/// each settling like a child — the debug guards of settlement are armed here too — and a
/// request's reply is published into its future. Every message record is freed once its turn
/// settled; the actor stays, idle. The trace shows the turns' entry and exit checkpoints in
/// order.
#[test]
fn actor_turns_run_in_acceptance_order_and_free_their_records() {
    let mut s = Session::open(1, None);
    assert_eq!(
        s.int(
            "| a | a := (Actor spawn: OrderedCollection) reference. a send: #add: with: 3. \
             a send: #add: with: 4. ((a request: #size) value * 10) + (a request: #first) value"
        ),
        23
    );
    assert_eq!(s.interp.ledger.counts().children, 0);
    assert_eq!(s.interp.ledger.actor_count(), 1);
    let trace = s.trace();
    let started = trace.iter().filter(|n| *n == "actorTurnStarted").count();
    let ended = trace.iter().filter(|n| *n == "actorTurnEnded").count();
    assert_eq!((started, ended), (5, 5), "{trace:?}");
    let first_end = trace.iter().position(|n| n == "actorTurnEnded").unwrap();
    let second_start = trace
        .iter()
        .enumerate()
        .filter(|(_, n)| *n == "actorTurnStarted")
        .nth(1)
        .unwrap()
        .0;
    assert!(first_end < second_start, "one turn at a time: {trace:?}");
}

/// The host-side send of ADR-017 J (`Executor::send_to_actor`): accepted like a one-way send,
/// the turn runs under the executor's loop; a wrong arity accepts nothing.
#[test]
fn the_host_sends_one_way_messages_to_an_actor() {
    let mut s = Session::open(1, None);
    let (run, _) = s.eval("(Actor spawn: OrderedCollection) reference");
    let Run::Done(reference) = run else {
        panic!("{run:?}");
    };
    s.interp.pinned().push(reference);
    let five = Oop::small_integer(5).unwrap();
    let mut executor = Executor::new(&mut s.interp, &mut s.heap);
    assert_eq!(
        executor.send_to_actor(reference, "add:", &[five]),
        Ok(Ok(()))
    );
    assert_eq!(
        executor.send_to_actor(reference, "add:", &[]),
        Ok(Err(mt_interp::actors::Undelivered::Inadmissible))
    );
    let nil = executor.interp.nil();
    assert_eq!(executor.run_all(Some(10_000_000)), Run::Done(nil));
    let reference = executor.interp.pinned_roots()[0];
    let aid = executor
        .interp
        .actor_of_reference(executor.heap, reference)
        .expect("an actor");
    assert_eq!(
        executor
            .interp
            .ledger
            .with_actor(aid, |r| (r.turns, r.is_idle())),
        Some((2, true)),
        "the init turn and the host's message ran"
    );
    assert_eq!(executor.interp.ledger.counts().children, 0);
}

/// `Executor::run_all_until` (ADR-017 J, WS-E4: `manytalk serve` drives the executor in slices
/// and watches its standard input in between): a slice ends at its deadline with `Run::Timeout`
/// while work remains, and with `Run::Done(nil)` once every process has settled.
#[test]
fn a_slice_ends_at_its_deadline_or_at_quiescence() {
    let mut s = Session::open(1, None);
    let (run, _) = s.eval("3 + 4");
    assert!(matches!(run, Run::Done(_)), "{run:?}");
    let far = std::time::Instant::now() + HANG;
    let mut executor = Executor::new(&mut s.interp, &mut s.heap);
    let nil = executor.interp.nil();
    assert_eq!(executor.run_all_until(None, Some(far)), Run::Done(nil));
    drop(executor);
    let (run, _) = s.eval("[ [ true ] whileTrue: [ Processor yield ] ] future. 3");
    assert!(matches!(run, Run::Done(_)), "{run:?}");
    let mut executor = Executor::new(&mut s.interp, &mut s.heap);
    let started = std::time::Instant::now();
    let slice = Duration::from_millis(30);
    assert_eq!(
        executor.run_all_until(None, Some(started + slice)),
        Run::Timeout,
        "the spinning future is still there"
    );
    assert!(started.elapsed() >= slice);
    assert_eq!(executor.run_all_until(Some(1_000), None), Run::Looped);
}

/// ADR-017 F.2 (slice A4.5, F-34.3-117): a deadlock whose wait chain involves actors is reported
/// in actor terms — the request cycle of §15.9.1, A's turn waiting for a request to B whose turn
/// waits for a request queued behind A's turn, reached from the evaluating process — and marked
/// as a cycle; the scheduler's own report comes first, unchanged.
#[test]
fn an_actor_request_cycle_is_reported_in_actor_terms() {
    let mut s = Session::open(1, None);
    let (run, pid) = s.eval(
        "| a b | a := (Actor spawn: ActorTestRecorder with: (ActorSpec named: 'A')) reference. \
         b := (Actor spawn: ActorTestRecorder with: (ActorSpec named: 'B')) reference. \
         (a request: #relayTo: with: b) value",
    );
    let Run::Deadlock(report) = run else {
        panic!("{run:?}");
    };
    assert!(report.starts_with("deadlock: process "), "{report}");
    let chains = format!(
        "; wait chains: process {} waits for #relayTo: to 'A' (active, turn ",
        pid.0
    );
    assert!(report.contains(&chains), "{report}");
    assert!(
        report.contains("waits for #ask: to 'B' (active, turn "),
        "{report}"
    );
    assert!(
        report.contains("waits for #yourself to 'A' (queued behind turn "),
        "{report}"
    );
    assert!(report.ends_with(" (cycle)"), "{report}");
    let chains = mt_interp::actor_diagnostics::wait_chains(
        &s.interp.ledger,
        &s.sched,
        &s.interp.authority,
        &s.heap,
    );
    let cycle = chains
        .iter()
        .find(|c| c.edges.first().is_some_and(|e| e.pid == pid))
        .expect("the evaluating process heads a chain");
    assert!(cycle.cycle);
    assert_eq!(cycle.edges.len(), 3);
    assert!(cycle.edges.iter().all(|e| e.known));
}

/// D205 (slice WS-PF6; round PF's C2): a resized object's logical length travels in the image —
/// H0's RESIZED and the length in its dropped tail, copied with the object —, where the world's
/// table of resized objects, never saved, left a reloaded object at its physical size. An Array
/// and a ByteBuffer, each shrunk, persisted as roots, saved (a collection: the objects move) and
/// read by a fresh interpreter over the loaded image.
#[test]
fn a_resized_object_keeps_its_logical_length_in_the_image() {
    let mut s = Session::open(1, None);
    let resized = |s: &mut Session, doit: &str| match s.eval(doit) {
        (Run::Done(v), _) => v,
        (other, _) => panic!("{doit}: {other:?}"),
    };
    let array = resized(
        &mut s,
        "| a | a := Array new: 10. a at: 3 put: 3; at: 4 put: 4. a basicResize: 3. a",
    );
    assert_eq!(s.interp.logical_len(&s.heap, array), 3);
    // The array is a root of the save only: no allocation between the run and the save.
    let bytes = s.save_roots(&[array]);
    let opened = open_image_bytes(&bytes, HeapConfig::default().base).expect("the image opens");
    let heap = opened.heap;
    let array = opened.roots[1];
    let interp = Interpreter::new(&heap);
    assert_eq!(heap.len(array), 10, "the physical size travels");
    assert_eq!(
        interp.logical_len(&heap, array),
        3,
        "the logical size travels with the object"
    );
    assert_eq!(heap.slot(array, 2).small_integer_value(), Some(3));

    let mut s = Session::open(1, None);
    let bytes = resized(
        &mut s,
        "| b | b := ByteBuffer new: 1000. b at: 2 put: 2. b basicResize: 2. b",
    );
    assert_eq!(s.interp.logical_len(&s.heap, bytes), 2);
    let saved = s.save_roots(&[bytes]);
    let opened = open_image_bytes(&saved, HeapConfig::default().base).expect("the image opens");
    let interp = Interpreter::new(&opened.heap);
    assert_eq!(interp.logical_len(&opened.heap, opened.roots[1]), 2);
}

/// ADR-017 H (slice A4.6, amended in M4 slice 0): idle actors travel in the image. A session's
/// idle actor becomes persisted roots 1 and 2 with the actor table's slots; an actor closed
/// before the save was reclaimed and does not travel, but the idle actor's behaviour keeps its
/// reference. The heap is saved and opened again: the restore recreates the actor region under
/// its saved tag with a fresh id beyond the retired ones, the restored actor keeps its id and
/// runs later messages on its behaviour, and the kept reference of the reclaimed actor refuses
/// every message — also after a fresh actor reuses its slot under the next generation.
#[test]
fn idle_actors_travel_in_the_image() {
    let mut s = Session::open(1, None);
    assert_eq!(
        s.int(
            "| kept gone | kept := (Actor spawn: OrderedCollection with: (ActorSpec named: 'kept')) \
             reference. gone := Actor spawn: OrderedCollection with: (ActorSpec named: 'gone'). \
             gone close. kept send: #add: with: gone reference. kept send: #add: with: 3. \
             (kept request: #size) value"
        ),
        2
    );
    s.drain();
    let ids = s.interp.ledger.actor_ids();
    assert_eq!(ids.len(), 1, "the closed actor was reclaimed");
    assert_eq!(s.interp.ledger.reclaimed_actors(), 1);
    let kept = ids[0];
    let (_, kept_regions, _) = s.actor(kept);
    let home = mt_authority::RegionId(kept_regions[0]);
    let saved_tag = s.interp.authority.root_tag(home);
    let saved_regions = s.interp.authority.next_region_id();
    let saved_next_tag = s.interp.authority.next_tag();
    // Layout version 4: a reference holds the actor's id and name only.
    let reference = s.interp.ledger.with_actor(kept, |r| r.reference).unwrap();
    assert_eq!(
        s.heap.len(reference),
        mt_core::layout::actor_reference::SLOT_COUNT
    );
    assert_eq!(mt_core::layout::actor_reference::SLOT_COUNT, 2);
    let marks = s.interp.ledger.actor_slot_marks();
    let bytes = s.save();

    let mut s = Session::open_bytes(&bytes, 1, None);
    assert_eq!(s.interp.ledger.actor_count(), 1);
    assert_eq!(s.interp.ledger.actor_ids(), vec![kept], "the id travels");
    assert_eq!(s.interp.ledger.actor_slot_marks(), marks);
    let (state, regions, turns) = s.actor(kept);
    assert_eq!(
        (state, regions.len(), turns),
        (mt_ledger::ActorState::Accepting, 1, 0)
    );
    let home = mt_authority::RegionId(regions[0]);
    assert!(
        home.0 >= saved_regions,
        "a fresh id beyond the retired ones"
    );
    assert_eq!(s.interp.authority.root_tag(home), saved_tag);
    assert_eq!(
        s.interp.authority.region(home).map(|r| r.domain),
        Some(mt_authority::Domain::Actor(kept))
    );
    assert!(s.interp.authority.next_tag() >= saved_next_tag);
    // The behaviour, an OrderedCollection { array. firstIndex. lastIndex }, holds the reclaimed
    // actor's reference and 3.
    let behaviour = s.interp.ledger.with_actor(kept, |r| r.behaviour).unwrap();
    let array = s.heap.slot(behaviour, 0);
    let first = s.heap.slot(behaviour, 1).small_integer_value().unwrap() as usize;
    let gone = s.heap.slot(array, first - 1);
    let gone_id = s
        .interp
        .actor_of_reference(&s.heap, gone)
        .expect("an ActorReference");
    assert_eq!(s.interp.ledger.with_actor(gone_id, |_| ()), None);
    let kept_reference = s.interp.ledger.with_actor(kept, |r| r.reference).unwrap();
    s.interp.pinned().extend([kept_reference, gone]);
    // A fresh actor takes the reclaimed actor's slot under the slot's saved mark: the kept
    // reference does not name it.
    let (run, _) = s.eval("(Actor spawn: OrderedCollection) reference");
    assert!(matches!(run, Run::Done(_)), "{run:?}");
    let fresh = *s.interp.ledger.actor_ids().last().unwrap();
    assert_eq!(fresh.slot, gone_id.slot);
    assert!(fresh.generation > gone_id.generation);
    let four = Oop::small_integer(4).unwrap();
    {
        let mut executor = Executor::new(&mut s.interp, &mut s.heap);
        let kept_reference = executor.interp.pinned_roots()[0];
        let gone = executor.interp.pinned_roots()[1];
        assert_eq!(
            executor.send_to_actor(kept_reference, "add:", &[four]),
            Ok(Ok(()))
        );
        assert_eq!(
            executor.send_to_actor(gone, "add:", &[four]),
            Ok(Err(mt_interp::actors::Undelivered::Unavailable))
        );
    }
    s.drain();
    let behaviour = s.interp.ledger.with_actor(kept, |r| r.behaviour).unwrap();
    let index = |i| s.heap.slot(behaviour, i).small_integer_value().unwrap();
    assert_eq!(index(2) - index(1) + 1, 3);
    assert_eq!(s.actor(kept).2, 1, "one turn since the open");
    assert_eq!(
        s.interp.ledger.with_actor(fresh, |r| r.turns),
        Some(1),
        "the fresh actor ran its init turn only"
    );
}

/// §4.13.4, §4.14.4; ADR-017 H, ADR-018's amendment on the ranges of a shared storage: no
/// registration lives on in an image, and what is registered in the restored session takes no number
/// of a saved descriptor, which stays invalid. An actor that managed a storage manages it there.
#[test]
fn registrations_end_with_the_image() {
    let mut s = Session::open(1, None);
    assert_eq!(
        s.int(
            "| actor | actor := (Actor spawn: SharedStorageManagerFixture) reference. \
             (actor request: #makeStorage) value. (actor request: #wholeIsValid) value. \
             (actor request: #registerTwo) value"
        ),
        12
    );
    s.drain();
    let ids = s.interp.ledger.actor_ids();
    let [keeper] = ids[..] else {
        panic!("one actor: {ids:?}")
    };
    let issued = s.interp.authority.next_footprint_id();
    assert!(issued >= 2);
    let bytes = s.save();

    let mut s = Session::open_bytes(&bytes, 1, None);
    assert_eq!(s.interp.authority.next_footprint_id(), issued);
    let ask = |s: &mut Session, source: &str| {
        let method = s.compile(source);
        let actor = s.interp.ledger.with_actor(keeper, |r| r.reference).unwrap();
        let process = s.interp.spawn(&mut s.heap, actor, method, &[]).unwrap();
        let mut executor = Executor::new(&mut s.interp, &mut s.heap);
        let pid = executor.admit(process).expect("admitted");
        match executor.run_until(pid, Some(50_000_000), None) {
            Run::Done(v) => v.small_integer_value().expect("a SmallInteger"),
            other => panic!("{source}: {other:?}"),
        }
    };
    let valid = "(self request: #firstIsValid) value ifTrue: [ 1 ] ifFalse: [ 0 ]";
    let registered = "(self request: #registeredCount) value";
    assert_eq!([ask(&mut s, valid), ask(&mut s, registered)], [0, 0]);
    // Nor does the footprint of the whole: the storage gets one in this session, and not one at each question.
    let whole = "(self request: #wholeIsValid) value ifTrue: [ 1 ] ifFalse: [ 0 ]";
    assert_eq!([ask(&mut s, whole), ask(&mut s, whole)], [1, 1]);
    let id = mt_authority::FootprintId(issued);
    assert!(s.interp.authority.footprint(id).is_some());
    assert_eq!(s.interp.authority.next_footprint_id(), issued + 1);
    let others = "| control | control := SharedStorage managedSize: 4 initial: 0. \
         (control registerDisjointRanges: #( #(1 1) #(2 1) #(3 1) )) size";
    assert_eq!(s.int(others), 3);
    assert_eq!([ask(&mut s, valid), ask(&mut s, registered)], [0, 0]);
    assert_eq!(ask(&mut s, "(self request: #registerTwo) value"), 12);
    assert_eq!([ask(&mut s, valid), ask(&mut s, registered)], [1, 2]);

    // A session without an actor keeps the number too, and one that has issued none saves nothing.
    let mut s = Session::open(1, None);
    assert_eq!(s.interp.persist_actors(&mut s.heap), Ok(None));
    assert_eq!(s.int(others), 3);
    let bytes = s.save();
    let s = Session::open_bytes(&bytes, 1, None);
    assert_eq!(s.interp.authority.next_footprint_id(), 3);
    assert_eq!(s.interp.ledger.actor_count(), 0);
}

/// §4.12.4, ADR-018's amendment on what a descriptor holds: an image ends the registrations, so a
/// descriptor that an actor has kept in it holds nothing of what it described. The actor has registered the
/// footprint itself, of a storage, or a task that had ended before the save.
#[test]
fn a_descriptor_holds_nothing_in_an_image() {
    let own = ["storage", "slots"].map(|kind| (kind, "me"));
    let others = ["range", "subregion", "union", "shared", "storage", "slots"];
    let others = others.map(|kind| (kind, "another"));
    for (kind, by) in own.into_iter().chain(others) {
        let mut s = Session::open(1, None);
        let keep = format!(
            "((Actor spawn: SharedStorageManagerFixture) reference \
                request: #keepOnlyTheDescriptorOf:by: with: #{kind} with: #{by}) value"
        );
        assert_eq!(s.int(&keep), 1, "{kind} by {by}: registered");
        s.drain();
        let ids = s.interp.ledger.actor_ids();
        let [keeper] = ids[..] else {
            panic!("one actor: {ids:?}")
        };
        let bytes = s.save();
        let mut s = Session::open_bytes(&bytes, 1, None);
        let ask = |s: &mut Session| {
            let method = s.compile("(self request: #holdsTheMark) value");
            let actor = s.interp.ledger.with_actor(keeper, |r| r.reference).unwrap();
            let process = s.interp.spawn(&mut s.heap, actor, method, &[]).unwrap();
            let mut executor = Executor::new(&mut s.interp, &mut s.heap);
            let pid = executor.admit(process).expect("admitted");
            match executor.run_until(pid, Some(50_000_000), None) {
                Run::Done(v) => v.small_integer_value().expect("a SmallInteger"),
                other => panic!("{kind} by {by}: {other:?}"),
            }
        };
        assert_eq!(ask(&mut s), 0, "{kind} by {by}: in the image");
    }
}

/// §4.13.5, ADR-017 H: an image that is saved between the unregistration of a subregion and the next
/// registration of its members. No region with a control lives on in an image, so the opened session
/// refuses the registration, as it does for any object of such a region, and the old descriptor is no
/// valid one there either, whatever has been registered since.
#[test]
fn an_image_saved_before_former_members_are_registered_anew() {
    let mut s = Session::open(1, None);
    let make =
        "((Actor spawn: SharedStorageManagerFixture) reference request: #endASubregion) value";
    assert_eq!(s.int(make), 1);
    s.drain();
    let keeper = s.interp.ledger.actor_ids()[0];
    let bytes = s.save();
    let ask = |s: &mut Session| {
        let method = s.compile("(self request: #registerTheFormerMembers) value");
        let actor = s.interp.ledger.with_actor(keeper, |r| r.reference).unwrap();
        let process = s.interp.spawn(&mut s.heap, actor, method, &[]).unwrap();
        let mut executor = Executor::new(&mut s.interp, &mut s.heap);
        let pid = executor.admit(process).expect("admitted");
        match executor.run_until(pid, Some(50_000_000), None) {
            Run::Done(v) => v.small_integer_value().expect("a SmallInteger"),
            other => panic!("{other:?}"),
        }
    };
    let mut s = Session::open_bytes(&bytes, 1, None);
    let other = "| r | r := SharedRegion create.
        (r control registerSubregionContaining: { r allocateDuring: [ Array new: 1 ] }) isValid ifTrue: [ 1 ] ifFalse: [ 0 ]";
    assert_eq!(s.int(other), 1);
    assert_eq!(ask(&mut s), 0);
    // Not saved, the same actor registers them in its next turn.
    let mut s = Session::open(1, None);
    assert_eq!(s.int(make), 1);
    s.drain();
    assert_eq!(ask(&mut s), 1);
}

/// §4.13.1, §4.13.5: the list of registrations in a region's control has room for what is registered at
/// once, however many registrations have ended: here two stay, and a thousand come and go.
#[test]
fn a_controls_list_does_not_grow_with_what_has_ended() {
    use mt_authority::RegionId;
    use mt_interp::placeholders::region_control_object as rc;
    let mut s = Session::open(1, None);
    let source = "| r a one | r := SharedRegion create. a := r allocateDuring: [ Array new: 3 ].
         one := r allocateDuring: [ Array new: 1 ].
         r control registerRangeOf: a from: 1 length: 1.
         1 to: 500 do: [ :i |
             r control unregister: (r control registerRangeOf: a from: 2 length: 1).
             r control unregister: (r control registerSubregionContaining: { one }) ].
         r control registerRangeOf: a from: 3 length: 1.
         r control registeredFootprints size";
    assert_eq!(s.int(source), 2);
    let controls: Vec<Oop> = (0..s.interp.authority.next_region_id())
        .map(|r| s.interp.authority.region_control(RegionId(r)))
        .filter(|control| !control.is_null())
        .collect();
    let [control] = controls[..] else {
        panic!("one region with a control: {controls:?}")
    };
    let t = mt_authority::Trusted::primitive();
    let slot = |object, i| mt_authority::read_slot_trusted(&s.heap, object, i, t).unwrap();
    let list = slot(control, rc::PLACEHOLDER_FOOTPRINTS);
    let count = slot(control, rc::PLACEHOLDER_FOOTPRINT_COUNT);
    assert!(count.small_integer_value().unwrap() <= 6, "{count:?}");
    assert!(s.heap.len(list) <= 6, "{}", s.heap.len(list));
}

/// §4.13.5, ADR-018 G.3 and its amendment on the members of an ended registration: a subregion that has
/// ended goes with its last member, and its tag stays taken as long as the region's owner lives. With the
/// region it comes back like the region's own.
#[test]
fn an_owners_end_gives_back_the_tags_of_its_ended_subregions() {
    let mut s = Session::open(1, None);
    let phases = "[ | r a | r := OwnedRegion create. a := r allocateDuring: [ Array new: 1 ].
         1 to: 1000 do: [ :i |
             r control unregister: (r control registerSubregionContaining: { a }) ].
         2 timesRepeat: [ RuntimeDiagnostics collectGarbage ]. 1 ] future value";
    let before = s.interp.authority.tag_budget().held;
    assert_eq!(s.int(phases), 1);
    let taken = s.interp.authority.tag_budget().held - before;
    assert!(taken >= 1000, "{taken}");
    s.interp.retire_settled(true);
    assert_eq!(s.int("RuntimeDiagnostics collectGarbage. 1"), 1);
    let left = s.interp.authority.tag_budget().held - before;
    assert!(left <= 10, "{left}");
}

/// ADR-018 G.3, §4.14.4: the records of a shared storage's footprints, whole and ranges, go with the
/// process that managed it, and `isValid` answers as before.
#[test]
fn the_footprints_of_a_storage_retire_with_its_manager() {
    let mut s = Session::open(1, None);
    let valid = s.int(
        "| ended | ended := (1 to: 20) inject: 0 into: [ :sum :i | sum + [ | control range |
             control := SharedStorage managedSize: 2 initial: 0.
             range := control registerRangeFrom: 1 length: 1.
             control unregister: (control registerRangeFrom: 2 length: 1).
             (control footprint isValid and: [ range isValid ]) ifTrue: [ 1 ] ifFalse: [ 0 ] ] future value ].
         ended",
    );
    assert_eq!(valid, 20);
    let issued = s.interp.authority.next_footprint_id();
    assert!(issued >= 60);
    s.interp.retire_settled(true);
    let ids = || (0..issued).map(mt_authority::FootprintId);
    let recorded = ids().filter(|&id| s.interp.authority.footprint(id).is_some());
    assert_eq!(recorded.count(), 0);
    let valid = ids().filter(|&id| s.interp.authority.footprint_is_valid(id));
    assert_eq!(valid.count(), 40, "a whole footprint and a range of each");
}

/// ADR-018 G.3 and its amendment on what a descriptor holds: what a batch does for the managers of shared
/// storages that have ended grows with what they had described, and not with what a living one keeps. The
/// descriptors that it looks at are counted; nothing is timed.
#[test]
fn a_batch_looks_at_the_descriptors_of_the_managers_that_have_ended() {
    for kept in [1, 1_000, 100_000] {
        for ending in [1, 256] {
            let mut s = Session::open(1, None);
            let source = format!(
                "| control kept ended |
                 control := SharedStorage managedSize: 1 initial: 0.
                 kept := (1 to: {kept}) collect: [ :i | control footprint ].
                 ended := (1 to: {ending}) collect: [ :i |
                     [ (SharedStorage managedSize: 1 initial: 7) footprint ] future value ].
                 RuntimeDiagnostics collectGarbage.
                 (kept count: [ :each | each target notNil ])
                     + (ended count: [ :each | each target isNil ])"
            );
            assert_eq!(s.int(&source), kept + ending, "told and not told");
            let looked_at = s.interp.retirement().descriptors();
            assert_eq!(looked_at, ending as u64, "{kept} kept, {ending} ended");
        }
    }
}

/// ADR-018 G.3, §4.14.1: a storage has one footprint of the whole, which stands for it however often its
/// manager asks, so that a loop that lends it leaves no record at each turn.
#[test]
fn a_storage_has_one_footprint_however_often_it_is_asked_for() {
    let mut s = Session::open(1, None);
    let issued = |s: &Session| s.interp.authority.next_footprint_id();
    let before = issued(&s);
    let valid = s.int(
        "| control two | control := SharedStorage managedSize: 2 initial: 0. two := SharedStorage managedSize: 2 initial: 0.
         two footprint.
         (1 to: 1000) inject: 0 into: [ :sum :i |
             (TaskScope run: [ :scope |
                 (scope fork: [ 1 ] under: (BorrowRequest exclusive: control footprint)) value ])
                 + sum ]",
    );
    assert_eq!((valid, issued(&s) - before), (1000, 2));
}

/// ADR-018 G.3: an identity hash is not unique, and the tables know a storage by its hash. Two storages of
/// one actor, given one hash, are kept apart in every answer, whichever is asked for first, and only the one
/// for which the tables keep a footprint of the whole gets the same number again. Once that one has died, the
/// next storage with its hash takes its place, and its number is invalid for good.
#[cfg(debug_assertions)]
#[test]
fn two_storages_with_one_identity_hash_have_footprints_of_their_own() {
    use mt_authority::FootprintId;
    use mt_core::layout::shared_storage_control as sc;
    let ask = |s: &mut Session, message: &str| {
        let method = s.compile(&format!("(self request: {message}) value"));
        let keeper = s.interp.ledger.actor_ids()[0];
        let actor = s.interp.ledger.with_actor(keeper, |r| r.reference).unwrap();
        let process = s.interp.spawn(&mut s.heap, actor, method, &[]).unwrap();
        let mut executor = Executor::new(&mut s.interp, &mut s.heap);
        let pid = executor.admit(process).expect("admitted");
        match executor.run_until(pid, Some(50_000_000), None) {
            Run::Done(v) => v.small_integer_value().expect("a SmallInteger"),
            other => panic!("{message}: {other:?}"),
        }
    };
    let storage = |s: &Session, slot| {
        let keeper = s.interp.ledger.actor_ids()[0];
        let behaviour = s.interp.ledger.with_actor(keeper, |r| r.behaviour).unwrap();
        s.heap.slot(s.heap.slot(behaviour, slot), sc::STORAGE)
    };
    let collect = |s: &mut Session| assert_eq!(s.int("RuntimeDiagnostics collectGarbage. 1"), 1);
    let issued = |s: &Session| s.interp.authority.next_footprint_id();
    for one_first in ["true", "false"] {
        let mut s = Session::open(1, None);
        // The global keeps the actor between its turns.
        let make = "Smalltalk at: #TwinStorages put: (Actor spawn: SharedStorageTwinFixture) reference. \
                    ((Smalltalk at: #TwinStorages) request: #makeBoth) value";
        assert_eq!(s.int(make), 0);
        s.drain();
        let hash = s.heap.ident_hash(storage(&s, 0));
        assert_ne!(s.heap.ident_hash(storage(&s, 1)), hash);
        s.heap.set_ident_hash(storage(&s, 1), hash);
        // One number for the storage that is asked for first, and one at each of ten questions for the
        // other.
        let before = issued(&s);
        assert_eq!(ask(&mut s, &format!("#askOneFirst: with: {one_first}")), 0);
        assert_eq!(issued(&s) - before, 11);
        for _ in 0..2 {
            assert_eq!(ask(&mut s, "#wrongAnswers"), 0);
            collect(&mut s);
        }
        if one_first == "false" {
            continue;
        }
        // One dies, and with it the descriptor that is left of it, held weakly. Another storage with its
        // hash gets a number of its own, and the same one from then on.
        let old = FootprintId(before);
        assert!(s.interp.authority.footprint_is_valid(old));
        assert_eq!(ask(&mut s, "#dropOne"), 0);
        collect(&mut s);
        assert_eq!(ask(&mut s, "#renewOne"), 0);
        s.heap.set_ident_hash(storage(&s, 0), hash);
        let before = issued(&s);
        assert_eq!(ask(&mut s, "#askOneFirst: with: true"), 0);
        assert_eq!(issued(&s) - before, 11);
        assert!(s.interp.authority.footprint(old).is_none());
        assert!(!s.interp.authority.footprint_is_valid(old));
        assert_eq!(ask(&mut s, "#wrongAnswers"), 0);
    }
}

/// §4.13.4 "Empty footprints", §4.16.3: a union may name an empty registration, or a union of these, as
/// often as a program likes. The coverage of a loan has each once, here through eight unions that name
/// the one within them twice.
#[test]
fn a_loan_covers_what_a_union_names_again_once() {
    let mut s = Session::open(1, None);
    let (run, _) = s.eval(
        "| r a none one var u | r := OwnedRegion create. a := r allocateDuring: [ Array new: 2 ].
         none := r registerRangeOf: a from: 1 length: 0. one := r registerRangeOf: a from: 1 length: 1.
         u := FootprintDescriptor unionOf: { none. none }.
         1 to: 7 do: [ :i | u := FootprintDescriptor unionOf: { u. u } ].
         ^ FootprintDescriptor unionOf: { u. one. none }",
    );
    let Run::Done(union) = run else {
        panic!("{run:?}")
    };
    let resolved = s.interp.footprint_coverage(&s.heap, union).unwrap();
    let mt_authority::Coverage::Union(parts) = resolved.coverage else {
        panic!("a union: {:?}", resolved.coverage)
    };
    assert_eq!(parts.len(), 2, "{parts:?}");
}

/// ADR-014's amendment on the runtime's own names: an image keeps what a name is bound to, and the
/// session that begins with it finds the kernel's class all the same.
#[test]
fn an_image_in_which_a_name_of_the_runtimes_was_changed_has_the_kernels_class() {
    let mut s = Session::open(1, None);
    let kernels = s.interp.global_class(&s.heap, "RegionDescriptor");
    let create = "(OwnedRegion create allocateDuring: [ Array new: 2 ]) size";
    let source = format!("Smalltalk at: #RegionDescriptor put: Object. {create}");
    assert_eq!(s.int(&source), 2);
    let bytes = s.save_roots(&[]);
    let mut s = Session::open_bytes(&bytes, 1, None);
    let bound = s.interp.global(&s.heap, "RegionDescriptor");
    assert_eq!(bound, s.interp.global_class_object(&s.heap, "Object"));
    let found = s.interp.global_class(&s.heap, "RegionDescriptor");
    assert!(found.is_some() && found == kernels);
    assert_eq!(s.int(create), 2);
}

/// ADR-017 amendment "M4 slice 0": a terminated actor's record is reclaimed once its last turn
/// is done with, and the next spawn reuses its slot under the next generation. The unit an
/// envelope moved into the reclaimed actor keeps that actor's id as its domain, so a turn of the
/// slot's next actor is denied there exactly like any other principal (§14.1, §15.8), while it
/// holds its own home region; the reclaimed actor's reference refuses messages and names the
/// slot's old generation only.
#[test]
fn a_reclaimed_actors_unit_stays_out_of_reach_of_the_slots_next_actor() {
    use mt_authority::{Access, AccessFault, AuthorityContext, Domain, RegionId, SubdivisionId};
    let mut s = Session::open(1, None);
    let (run, _) = s.eval(
        "| owner envelope | owner := (Actor spawn: ActorTestRecorder with: (ActorSpec named: \
         'owner')) reference. envelope := ActorTest argumentFor: [ Array with: #secret ]. \
         owner send: #receive: with: envelope. (owner request: #yourself) value. owner",
    );
    let Run::Done(owner_reference) = run else {
        panic!("{run:?}");
    };
    s.interp.pinned().push(owner_reference);
    let owner = s
        .interp
        .actor_of_reference(&s.heap, owner_reference)
        .expect("an ActorReference");
    let (_, regions, _) = s.actor(owner);
    assert_eq!(regions.len(), 2, "the home region and the received unit's");
    let unit = RegionId(regions[1]);
    let unit_tag = s.interp.authority.root_tag(unit);
    // The owner's own turn closes it; its end terminates the actor, its release reclaims it.
    {
        let mut executor = Executor::new(&mut s.interp, &mut s.heap);
        let owner_reference = executor.interp.pinned_roots()[0];
        assert_eq!(
            executor.send_to_actor(owner_reference, "closeSelf", &[]),
            Ok(Ok(()))
        );
    }
    s.drain();
    assert_eq!(s.interp.ledger.with_actor(owner, |_| ()), None);
    assert_eq!(s.interp.ledger.reclaimed_actors(), 1);
    let (run, _) =
        s.eval("(Actor spawn: ActorTestRecorder with: (ActorSpec named: 'successor')) reference");
    let Run::Done(successor_reference) = run else {
        panic!("{run:?}");
    };
    let successor = s
        .interp
        .actor_of_reference(&s.heap, successor_reference)
        .expect("an ActorReference");
    assert_eq!(successor.slot, owner.slot, "the slot is reused");
    assert_eq!(successor.generation, owner.generation + 1);
    assert_eq!(
        s.interp.authority.region(unit).map(|r| r.domain),
        Some(Domain::Actor(owner)),
        "the unit stays in the reclaimed actor's domain"
    );
    let (_, successor_regions, _) = s.actor(successor);
    let home = RegionId(successor_regions[0]);
    let home_tag = s.interp.authority.root_tag(home);
    let turn = AuthorityContext::for_turn(
        mt_core::Pid::LIMIT - 1,
        home,
        SubdivisionId(home_tag.0),
        successor,
    );
    assert_eq!(
        s.interp.authority.check(&turn, home_tag, Access::Write),
        Ok(())
    );
    for access in [Access::Read, Access::Write] {
        assert_eq!(
            s.interp.authority.check(&turn, unit_tag, access),
            Err(AccessFault::Ownership)
        );
    }
    assert!(!s.interp.authority.owns(&turn, unit));
    // The reclaimed actor's reference keeps naming the old generation: it reaches nobody.
    let owner_reference = s.interp.pinned_roots()[0];
    let mut executor = Executor::new(&mut s.interp, &mut s.heap);
    assert_eq!(
        executor.send_to_actor(owner_reference, "note:", &[Oop::small_integer(1).unwrap()]),
        Ok(Err(mt_interp::actors::Undelivered::Unavailable))
    );
}

/// ADR-018 G.3: a session goes on from its image's counts of regions and of footprints, however much
/// the image has given out, and nothing is made for what it has. A count that would leave the session
/// too few numbers is no count that a session has saved: the image is refused.
#[test]
fn a_session_goes_on_from_the_counts_of_its_image() {
    use mt_core::layout::session_marks;
    let mut s = Session::open(1, None);
    s.int("(Actor spawn: ActorTestRecorder) reference send: #note: with: 1. 1");
    s.drain();
    let roots = s.interp.persist_actors(&mut s.heap).unwrap().unwrap();
    let roots = [s.interp.nil(), roots[0], roots[1]];
    let open = |s: &mut Session, mark: usize, count: i64| {
        let counted = s.heap.slot(roots[2], mark);
        (s.heap).set_slot(roots[2], mark, Oop::small_integer(count).unwrap());
        let mut opened = Interpreter::new(&s.heap);
        let restored = opened.restore_actors(&s.heap, &roots);
        s.heap.set_slot(roots[2], mark, counted);
        restored.map(|_| opened)
    };
    for (mark, whose) in [
        (session_marks::REGION_COUNT, "region"),
        (session_marks::FOOTPRINT_COUNT, "footprint"),
    ] {
        let opened = open(&mut s, mark, 1 << 40).unwrap();
        let tables = &opened.authority;
        assert_eq!(tables.region_count(), 1 + opened.ledger.actor_count());
        let (regions, footprints) = (tables.next_region_id(), tables.next_footprint_id());
        match mark {
            session_marks::REGION_COUNT => {
                assert_eq!(regions, (1 << 40) + opened.ledger.actor_count() as u64);
            }
            _ => assert_eq!(footprints, 1 << 40),
        }
        for count in [(1 << 61) + 1, Oop::SMALL_INTEGER_MAX, -1] {
            let refused = open(&mut s, mark, count).err().unwrap();
            assert!(refused.contains(&format!("the {whose} count")), "{refused}");
        }
    }
}

/// ADR-017 H: an image is restored into a session that has given out nothing yet, so a second restore is
/// refused, and one into a session with a region of its own. The regions of an image have no records (ADR-018
/// G.3): without an actor, the next number alone says that one has been restored.
#[test]
fn an_image_is_restored_into_a_fresh_session_only() {
    for (actors, spawn) in [
        (0, ""),
        (
            1,
            "(Actor spawn: ActorTestRecorder) reference send: #note: with: 1.",
        ),
    ] {
        let mut s = Session::open(1, None);
        let valid = s.int(&format!(
            "| region array | {spawn}
             region := OwnedRegion create.
             array := region allocateDuring: [ Array new: 2 ].
             (region registerRangeOf: array from: 1 length: 1) isValid ifTrue: [ 1 ] ifFalse: [ 0 ]"
        ));
        assert_eq!(valid, 1);
        s.drain();
        let roots = s.interp.persist_actors(&mut s.heap).unwrap().unwrap();
        let roots = [s.interp.nil(), roots[0], roots[1]];
        let refused = Err("actors are restored into a fresh session only".to_owned());
        let mut opened = Interpreter::new(&s.heap);
        assert_eq!(opened.restore_actors(&s.heap, &roots), Ok(actors));
        assert_eq!(opened.authority.region_count(), 1 + actors);
        assert_eq!(opened.restore_actors(&s.heap, &roots), refused);
        let mut begun = Interpreter::new(&s.heap);
        (begun.authority.write()).create_region(mt_authority::Domain::Process(1));
        assert_eq!(begun.restore_actors(&s.heap, &roots), refused);
    }
}

/// ADR-018 G.3: a descriptor holds its number in a slot, a SmallInteger, from which every operation reads
/// it. A program does all of them here on an image whose numbers are beyond 32 bits.
#[cfg(debug_assertions)]
#[test]
fn every_operation_reads_a_number_beyond_32_bits() {
    use mt_core::layout::{
        region_descriptor_object, session_marks, shared_region, transfer_unit as tu,
    };
    const FIRST: i64 = 1 << 40;
    let mut s = Session::open(1, None);
    s.int("(Actor spawn: ActorTestRecorder) reference send: #note: with: 1. 1");
    s.drain();
    let roots = s.interp.persist_actors(&mut s.heap).unwrap().unwrap();
    for mark in [session_marks::REGION_COUNT, session_marks::FOOTPRINT_COUNT] {
        (s.heap).set_slot(roots[1], mark, Oop::small_integer(FIRST).unwrap());
    }
    let bytes = s.save_roots(&roots);
    let mut s = Session::open_bytes(&bytes, 1, None);
    s.interp.authority.write().retire_units(FIRST as u64);
    let (run, _) = s.eval(
        "| checks region array other one two sub union shared storage sealed unit receiver |
         checks := OrderedCollection new.
         region := OwnedRegion create.
         array := region allocateDuring: [ Array with: 1 with: 2 with: 3 ].
         other := region allocateDuring: [ Array with: 0 ].
         one := region registerRangeOf: array from: 1 length: 1.
         two := region registerRangeOf: array from: 3 length: 1.
         sub := region registerSubregionContaining: { other }.
         union := FootprintDescriptor unionOf: { one. two }.
         checks add: (TaskScope run: [ :scope |
             (scope fork: [ array at: 1 put: 5. array at: 3 put: 6. (array at: 1) + (array at: 3) ]
                 under: (BorrowRequest exclusive: union)) value ]) = 11.
         checks add: (TaskScope run: [ :scope |
             (scope fork: [ other at: 1 put: 7. other at: 1 ]
                 under: (BorrowRequest exclusive: sub)) value ]) = 7.
         checks add: region registeredFootprints size = 3.
         checks add: ([ region registerRangeOf: array from: 1 length: 2. false ]
             on: InvalidFootprint do: [ :e | e return: true ]).
         region unregister: two.
         checks add: (two isValid not and: [ union isValid not and: [ one isValid and: [ sub isValid ] ] ]).
         checks add: one target == array.
         checks add: (TaskScope run: [ :scope |
             (scope
                 fork: [ :mine | | lease made range valid |
                     lease := mine allocationNamed: #growth.
                     made := lease allocateDuring: [ Array new: 4 ].
                     range := (lease temporaryDisjointRangesOf: made specifications: { { 1. 2 } }) first.
                     valid := range isValid.
                     range release.
                     valid and: [ range isValid not ] ]
                 under: (AllocationRequest into: region named: #growth)) value ]).
         shared := SharedRegion create.
         checks add: ((shared allocateDuring: [ Array with: 4 ]) at: 1) = 4.
         storage := (SharedStorage managedSize: 2 initial: 0) footprint.
         checks add: storage isValid.
         sealed := OwnedRegion create.
         unit := TransferUnit define: sealed.
         checks add: (unit isSealed and: [ sealed isSealed ]).
         unit unseal.
         checks add: (unit isSealed or: [ sealed isSealed ]) not.
         receiver := TransferReceiver new.
         [ TransferResult build: [ Array new: 3 ] ] futureTransferTo: receiver.
         checks add: receiver claim size = 3.
         { checks indexOf: false. region descriptor. shared. unit. one. two. sub. union. storage }",
    );
    let Run::Done(answer) = run else {
        panic!("{run:?}\n{}", s.transcript.lock().unwrap())
    };
    let int = |oop: Oop| oop.small_integer_value().unwrap();
    assert_eq!(
        int(slot_of(&s, answer, 0)),
        0,
        "the first check that failed"
    );
    let region = region_descriptor_object::REGION_ID;
    let numbers = [region, shared_region::REGION, tu::UNIT]
        .into_iter()
        .chain([fd::FOOTPRINT_ID; 5]);
    for (i, slot) in (1..).zip(numbers) {
        let number = int(slot_of(&s, slot_of(&s, answer, i), slot));
        assert!((FIRST..FIRST + 1000).contains(&number), "{i}: {number}");
    }
}

/// A program of each kind of record of the ledger; each answers 3.
#[cfg(debug_assertions)]
const EACH_RECORD: [(&str, &str); 8] = [
    ("future", "[ 3 ] future value"),
    ("task", "(Task execute: [ 3 ]) value"),
    (
        "scope",
        "TaskScope run: [ :scope | (scope fork: [ 3 ]) value ]",
    ),
    (
        "borrow",
        "| r a | r := OwnedRegion create. a := r allocateDuring: [ Array with: 1 ].
         TaskScope run: [ :scope | (scope fork: [ a at: 1 put: 3. a at: 1 ]
             under: (BorrowRequest exclusive: (r registerSubregionContaining: { a }))) value ]",
    ),
    (
        "allocation lease",
        "| r | r := OwnedRegion create.
         TaskScope run: [ :scope | (scope
             fork: [ :mine | ((mine allocationNamed: #growth) allocateDuring: [ Array new: 3 ]) size ]
             under: (AllocationRequest into: r named: #growth)) value ]",
    ),
    (
        "endpoint",
        "| receiver | receiver := TransferReceiver new.
         [ TransferResult build: [ Array new: 3 ] ] futureTransferTo: receiver.
         receiver claim size",
    ),
    (
        "offer",
        "[ [ [ Error signal: 'no entry' ] withRestart: #three offering: #() do: [ 3 ] ]
             futureSupervised value ]
             on: RestartOffered do: [ :offer | offer answer: #three ]",
    ),
    (
        "sequential lending",
        "| r a | r := OwnedRegion create. a := r allocateDuring: [ Array with: 1 ].
         (#(1 1) parallelCollect: [ :i | a at: 1 put: (a at: 1) + i. a at: 1 ]
             under: (BorrowRequest sequential: (r registerSubregionContaining: { a }))) last",
    ),
];

/// ADR-011 C.3: a slot of the ledger retires while an index still carries its generation, so no
/// operation meets the end of the generations. The records of every kind cross it here under both
/// executors, from the last generation that a slot is taken under and from the last but one that an
/// index can carry. A sequential lending advances the generation within one record, for which the
/// second leaves it no room.
#[cfg(debug_assertions)]
#[test]
fn no_operation_ends_with_the_generations_of_a_slot() {
    use mt_core::INDEX_HALF_MAX;
    for workers in [1, 4] {
        let (mut s, pool) = match workers {
            1 => (Session::open(1, None), None),
            _ => {
                let (s, pool) = open_parallel(workers);
                (s, Some(pool))
            }
        };
        let run = |s: &mut Session, kind: &str, program: &str| {
            let source = format!(
                "| each | each := [ {program} ].
                 1 to: 40 do: [ :i | each value = 3 ifFalse: [ ^ i ] ]. 0"
            );
            let deadline = std::time::Instant::now() + HANG;
            let wrong = s.int_until(&source, Some(deadline));
            assert_eq!(wrong, 0, "{kind}, {workers} workers");
        };
        for (kind, program) in EACH_RECORD {
            run(&mut s, kind, program);
        }
        for generation in [INDEX_HALF_MAX / 2, INDEX_HALF_MAX - 1] {
            let before = s.interp.ledger.retired_slots();
            for (kind, program) in EACH_RECORD {
                if kind == "sequential lending" && generation > INDEX_HALF_MAX / 2 {
                    continue;
                }
                s.interp.ledger.age_free_slots(generation);
                run(&mut s, kind, program);
            }
            let after = s.interp.ledger.retired_slots();
            let crossed = before
                .iter()
                .zip(after)
                .all(|(&before, after)| before < after);
            assert!(crossed, "{workers} workers: {before:?} {after:?}");
        }
        drop(pool);
    }
}

/// ADR-017 H (slice A4.6): a save refuses an actor that is not idle and one holding a region the
/// image cannot carry (here the sealed unit a turn built and kept), naming the actor.
#[test]
fn a_busy_actor_or_an_unplain_region_refuses_the_save() {
    let mut s = Session::open(1, None);
    let (run, _) = s.eval(
        "(Actor spawn: ActorTestRecorder with: (ActorSpec named: 'busy')) reference \
         send: #waitOn: with: [ Checkpoint await: #neverForPersistence ] future. 1",
    );
    assert_eq!(run, Run::Done(Oop::small_integer(1).unwrap()));
    let refused = s.interp.persist_actors(&mut s.heap).unwrap_err();
    assert_eq!(refused, "actor 'busy' is not idle");

    let mut s = Session::open(1, None);
    let (run, _) = s.eval(
        "(Actor spawn: ActorTestRecorder with: (ActorSpec named: 'holder')) reference \
         send: #buildReply. 1",
    );
    assert_eq!(run, Run::Done(Oop::small_integer(1).unwrap()));
    s.drain();
    let refused = s.interp.persist_actors(&mut s.heap).unwrap_err();
    assert!(
        refused.starts_with("actor 'holder' holds a sealed transfer unit"),
        "{refused}"
    );
}

/// ADR-018 B.3, B.4, B.6 (WS-A6, slice A6.1): a lease granted to a spawned process. The owner's
/// alias into the lent subregion faults while the holder lives (§4.15.4, §4.15.6); the holder
/// writes there, and a store of its own private object is refused before it lands (B.4 step 5);
/// the settlement returns the lease without allocating (`return_all`, D.3; the debug guards are
/// armed), after which the owner reads the holder's write (ADR-015 H3).
#[test]
fn a_lease_granted_to_a_spawned_process_returns_at_its_settlement() {
    lease_to_a_spawned_process(None);
}

/// The same under collector stress (a collection at every allocation): the grant's oops and
/// the pinned Array move, the verdicts do not.
#[test]
fn a_lease_granted_to_a_spawned_process_survives_collector_stress() {
    lease_to_a_spawned_process(Some(1));
}

fn lease_to_a_spawned_process(stress: Option<u32>) {
    use mt_authority::{Coverage, Delegation, GrantRequest, Principal};
    use mt_ledger::{GrantClass, Holder, LeaseKind, Plan};

    let mut s = Session::open(1, None);
    if let Some(every) = stress {
        s.heap.set_gc_stress_every(every);
    }
    // The owner: a process with its home region, a registered subregion and an Array in it.
    let mut owner = s.interp.new_process(&mut s.heap).expect("owner");
    let owner_pid = Pid(owner.pid);
    let region = owner.authority.home.region;
    let (sub, footprint) = s
        .interp
        .authority
        .register_subregion(
            Principal::process(owner.pid),
            owner.authority.home.subdivision,
        )
        .unwrap();
    let array_class = s
        .interp
        .well_known_class(mt_core::layout::well_known_classes::ARRAY)
        .unwrap();
    let array = s
        .interp
        .alloc(
            &mut s.heap,
            &mut owner,
            mt_heap::AllocRequest::pointers(array_class, 2).with_tag(sub.tag()),
        )
        .unwrap();
    s.interp.pinned().push(array);
    // Processes held outside the scheduler are rooted while others allocate.
    s.interp.park(owner);
    // The holder: `self` is the lent Array.
    let method = s.compile(
        "self at: 1 put: 42. \
         ([ self at: 2 put: (Array new: 1). 0 ] on: BoundaryViolation do: [ :e | e return: 5 ]) + 2",
    );
    let array = s.interp.pinned()[0];
    let child = s.interp.spawn(&mut s.heap, array, method, &[]).unwrap();
    let child_pid = Pid(child.pid);
    s.interp.park(child);
    let mut owner = s.interp.unpark(owner_pid.0).unwrap();
    // B.3: validate, reserve, then the acceptance point.
    let ledger = Arc::clone(&s.interp.ledger);
    let mut requests = vec![GrantRequest {
        kind: LeaseKind::Exclusive,
        class: GrantClass::Ordinary,
        delegation: Delegation::None,
        footprint,
        region: Some(region),
        coverage: Coverage::Subtree(sub),
        holder: child_pid,
        parent: None,
        manager: false,
    }];
    s.interp
        .validate_borrows(&owner.authority, &mut requests)
        .verdict
        .unwrap();
    let mut reservation = ledger
        .reserve(Plan {
            leases: 1,
            ..Plan::default()
        })
        .unwrap();
    s.interp.reserve_borrows(&owner.authority, &requests);
    s.interp
        .install_borrows(&mut s.heap, &mut owner, &mut requests, &reservation)
        .unwrap();
    let lease = reservation.lease_idx(0).unwrap();
    let issuer = owner.authority.clone();
    // The owner's alias faults while the lease lives, its authority suspended: AccessSuspended,
    // an OwnershipError (ADR-019 I.1). (Every oop is read afresh after a GC point: the collector
    // moves the image's objects too.)
    let at = s.interp.symbol_named(&s.heap, "at:").unwrap();
    let array = s.interp.pinned()[0];
    s.interp
        .start_send(
            &mut s.heap,
            &mut owner,
            array,
            at,
            &[Oop::small_integer(1).unwrap()],
        )
        .unwrap();
    let mut executor = Executor::new(&mut s.interp, &mut s.heap);
    executor.admit(owner).unwrap();
    match executor.run_until(owner_pid, Some(10_000_000), None) {
        Run::Terminated(Termination::Unhandled(mt_process::Failed { exception: e, .. })) => {
            assert_eq!(s.interp.class_name_of(&s.heap, e), "AccessSuspended")
        }
        other => panic!("the owner read through its alias: {other:?}"),
    }
    // The holder materialises after the acceptance, with its lease in its context.
    let mut child = s.interp.unpark(child_pid.0).unwrap();
    child.authority.leases.push(lease);
    let mut executor = Executor::new(&mut s.interp, &mut s.heap);
    executor.admit(child).unwrap();
    let idx = s
        .sched
        .with_process(child_pid, |p| p.child)
        .flatten()
        .unwrap();
    let set = s
        .interp
        .accept_borrows(&issuer, &requests, &mut reservation, |_| Holder::Child(idx));
    drop(reservation);
    assert_eq!(set.of(child_pid), vec![lease]);
    assert_eq!(ledger.counts().leases, 1);
    assert!(s.interp.holds_leases(child_pid));
    let mut executor = Executor::new(&mut s.interp, &mut s.heap);
    assert_eq!(
        executor.run_until(child_pid, Some(10_000_000), None),
        Run::Done(Oop::small_integer(7).unwrap()),
        "the holder wrote, and its private Array was refused (5 + 2)"
    );
    // The settlement returned the lease (D.3) and freed its record.
    assert_eq!(ledger.counts().leases, 0);
    assert!(!s.interp.holds_leases(child_pid));
    assert!(s.interp.authority.read().grant(lease).is_none());
    // The owner reads the holder's write; the refused store left the slot as it was.
    let mut owner = s.sched.take_terminal(owner_pid).unwrap();
    let at = s.interp.symbol_named(&s.heap, "at:").unwrap();
    let array = s.interp.pinned()[0];
    s.interp
        .start_send(
            &mut s.heap,
            &mut owner,
            array,
            at,
            &[Oop::small_integer(1).unwrap()],
        )
        .unwrap();
    let mut executor = Executor::new(&mut s.interp, &mut s.heap);
    executor.readmit(owner).unwrap();
    assert_eq!(
        executor.run_until(owner_pid, Some(10_000_000), None),
        Run::Done(Oop::small_integer(42).unwrap())
    );
    let array = s.interp.pinned()[0];
    assert_eq!(s.heap.slot(array, 1), s.interp.nil());
}

/// ADR-018 B.4 step 4 and C.8 (WS-A6, slice A6.2), through the corpus: a range of an Array the
/// owner registered is lent exclusively to a spawned process while the owner waits at a
/// checkpoint. The owner then reaches the Array's other slots and its other objects but not the
/// lent ones, a bulk copy over them faults, and every structural operation on the lent storage —
/// `basicResize:`, `unregister:`, a new registration over it, moving it into a subregion,
/// `TransferUnit define:` — answers `BorrowConflict`, while a range of the other slots is registered
/// (§4.13.3); the holder reaches only the lent slots,
/// cannot resize and cannot store its own private Array. Its settlement returns the lease and
/// the owner reads its write.
#[test]
fn a_lent_range_is_checked_per_slot_and_refuses_structural_change() {
    lent_range(None);
}

/// The same under collector stress: the grant's range target is a root of the tables.
#[test]
fn a_lent_range_survives_collector_stress() {
    lent_range(Some(1));
}

fn lent_range(stress: Option<u32>) {
    use mt_authority::{Delegation, GrantRequest, RegionId};
    use mt_interp::placeholders::region_control_object as rc;
    use mt_ledger::{GrantClass, Holder, LeaseKind, Plan};

    let mut s = Session::open(1, None);
    if let Some(every) = stress {
        s.heap.set_gc_stress_every(every);
    }
    let (run, owner_pid) = s.eval(
        "| r a b fp checks | \
         r := OwnedRegion create. \
         a := r allocateDuring: [ Array new: 4 ]. \
         b := r allocateDuring: [ Array new: 2 ]. \
         fp := r registerRangeOf: a from: 2 length: 2. \
         Checkpoint await: #lent. \
         checks := { \
           ([ a at: 1 ] on: OwnershipError do: [ :e | e return: #fault ]) isNil. \
           ([ a at: 2 ] on: OwnershipError do: [ :e | e return: #fault ]) == #fault. \
           ([ a at: 4 put: 9 ] on: OwnershipError do: [ :e | e return: #fault ]) = 9. \
           ([ a copy. #copied ] on: OwnershipError do: [ :e | e return: #fault ]) == #fault. \
           ([ b copy. #copied ] on: OwnershipError do: [ :e | e return: #fault ]) == #copied. \
           ([ a basicResize: 1. #resized ] on: BorrowConflict do: [ :e | e return: #conflict ]) == #conflict. \
           ([ r unregister: fp. #gone ] on: BorrowConflict do: [ :e | e return: #conflict ]) == #conflict. \
           ([ r registerRangeOf: a from: 1 length: 2. #registered ] on: BorrowConflict do: [ :e | e return: #conflict ]) == #conflict. \
           ([ r registerRangeOf: a from: 1 length: 1. #registered ] on: BorrowConflict do: [ :e | e return: #conflict ]) == #registered. \
           ([ r registerSubregionContaining: { a }. #moved ] on: BorrowConflict do: [ :e | e return: #conflict ]) == #conflict. \
           ([ TransferUnit define: r. #sealed ] on: BorrowConflict do: [ :e | e return: #conflict ]) == #conflict. \
           ([ r registerRangeOf: b from: 1 length: 1. #registered ] on: BorrowConflict do: [ :e | e return: #conflict ]) == #registered }. \
         checks inject: 0 into: [ :acc :each | acc * 2 + (each ifTrue: [ 1 ] ifFalse: [ 0 ]) ]",
    );
    assert!(matches!(run, Run::Deadlock(_)), "{run:?}");
    // The owner's OwnedRegion, its first registration and the lent Array. The resolved coverage
    // holds the Array: it is resolved afresh after the last allocation before the acceptance
    // (B.3; the installed grant is a root of the tables).
    let region = (0..s.interp.authority.next_region_id())
        .map(RegionId)
        .find(|&r| {
            s.interp.authority.region(r).map(|r| r.domain)
                == Some(mt_authority::Domain::Process(owner_pid.0))
                && !s.interp.authority.region_control(r).is_null()
        })
        .expect("the owner's OwnedRegion");
    let resolve = |s: &Session| {
        let control = s.interp.authority.region_control(region);
        let t = mt_authority::Trusted::primitive();
        let list = mt_authority::read_slot_trusted(&s.heap, control, rc::PLACEHOLDER_FOOTPRINTS, t)
            .unwrap();
        let descriptor = mt_authority::read_slot_trusted(&s.heap, list, 0, t).unwrap();
        s.interp.footprint_coverage(&s.heap, descriptor).unwrap()
    };
    let resolved = resolve(&s);
    assert_eq!(resolved.region, Some(region));
    let array = match resolved.coverage {
        mt_authority::Coverage::Range {
            target, first, len, ..
        } => {
            assert_eq!((first, len), (1, 2));
            target
        }
        ref other => panic!("{other:?}"),
    };
    s.interp.pinned().push(array);
    // The holder: `self` is the Array.
    let method = s.compile(
        "{ ([ self at: 2 put: 5. true ] on: OwnershipError do: [ :e | e return: false ]). \
           ([ self at: 1 ] on: OwnershipError do: [ :e | e return: #fault ]) == #fault. \
           ([ self copy. false ] on: OwnershipError do: [ :e | e return: true ]). \
           ([ self basicResize: 1. false ] on: BorrowConflict do: [ :e | e return: true ]). \
           ([ self at: 3 put: (Array new: 1). false ] on: BoundaryViolation do: [ :e | e return: true ]) } \
         inject: 0 into: [ :acc :each | acc * 2 + (each ifTrue: [ 1 ] ifFalse: [ 0 ]) ]",
    );
    let array = s.interp.pinned()[0];
    let child = s.interp.spawn(&mut s.heap, array, method, &[]).unwrap();
    let child_pid = Pid(child.pid);
    s.interp.park(child);
    let resolved = resolve(&s);
    // The grant, issued by the owner, which waits in the scheduler (its caches are flushed at
    // the acceptance, as an issuer's are).
    let issuer = s
        .sched
        .with_process(owner_pid, |p| p.authority.clone())
        .unwrap();
    let mut requests = vec![GrantRequest {
        kind: LeaseKind::Exclusive,
        class: GrantClass::Ordinary,
        delegation: Delegation::None,
        footprint: resolved.footprint,
        region: resolved.region,
        coverage: resolved.coverage.clone(),
        holder: child_pid,
        parent: None,
        manager: false,
    }];
    s.interp
        .validate_borrows(&issuer, &mut requests)
        .verdict
        .unwrap();
    let ledger = Arc::clone(&s.interp.ledger);
    let mut reservation = ledger
        .reserve(Plan {
            leases: 1,
            ..Plan::default()
        })
        .unwrap();
    s.interp.reserve_borrows(&issuer, &requests);
    let (interp, heap) = (&mut s.interp, &mut s.heap);
    s.sched
        .with_process(owner_pid, |p| {
            interp.install_borrows(heap, p, &mut requests, &reservation)
        })
        .unwrap()
        .unwrap();
    let lease = reservation.lease_idx(0).unwrap();
    // The owner resumes once #lent is arrived at.
    assert_eq!(s.int("Checkpoint reach: #lent. 0"), 0);
    let mut executor = Executor::new(&mut s.interp, &mut s.heap);
    assert_eq!(
        executor.run_until(owner_pid, Some(50_000_000), None),
        Run::Done(Oop::small_integer(0b1111_1111_1111).unwrap()),
        "every owner check (bit 11 first)"
    );
    // The holder.
    let mut child = s.interp.unpark(child_pid.0).unwrap();
    child.authority.leases.push(lease);
    let mut executor = Executor::new(&mut s.interp, &mut s.heap);
    executor.admit(child).unwrap();
    let idx = s
        .sched
        .with_process(child_pid, |p| p.child)
        .flatten()
        .unwrap();
    s.interp
        .accept_borrows(&issuer, &requests, &mut reservation, |_| Holder::Child(idx));
    drop(reservation);
    let mut executor = Executor::new(&mut s.interp, &mut s.heap);
    assert_eq!(
        executor.run_until(child_pid, Some(50_000_000), None),
        Run::Done(Oop::small_integer(0b1_1111).unwrap()),
        "every holder check (bit 4 first)"
    );
    assert_eq!(
        ledger.counts().leases,
        0,
        "returned at the holder's settlement"
    );
    // The owner reads the holder's write.
    let mut owner = s.sched.take_terminal(owner_pid).unwrap();
    let at = s.interp.symbol_named(&s.heap, "at:").unwrap();
    let array = s.interp.pinned()[0];
    s.interp
        .start_send(
            &mut s.heap,
            &mut owner,
            array,
            at,
            &[Oop::small_integer(2).unwrap()],
        )
        .unwrap();
    let mut executor = Executor::new(&mut s.interp, &mut s.heap);
    executor.readmit(owner).unwrap();
    assert_eq!(
        executor.run_until(owner_pid, Some(10_000_000), None),
        Run::Done(Oop::small_integer(5).unwrap())
    );
}

/// ADR-018 B.5 (WS-A6, slice A6.3; F-34.3-018's runtime half): the manager lends its shared
/// storage exclusively through `SharedStorageControl >> footprint`. The grant is accepted inside
/// a world stop; while it lives the manager's own reference reaches no cell, the holder reads and
/// writes in place; its settlement restores the cells, whose versions keep growing.
#[test]
fn a_shared_storage_lent_exclusively_admits_its_holder_alone() {
    shared_storage_lent(None);
}

/// The same under collector stress: the grant's storage is a root of the tables.
#[test]
fn a_shared_storage_lent_exclusively_survives_collector_stress() {
    shared_storage_lent(Some(1));
}

fn shared_storage_lent(stress: Option<u32>) {
    use mt_authority::{Delegation, GrantRequest};
    use mt_ledger::{GrantClass, Holder, LeaseKind, Plan};

    let mut s = Session::open(1, None);
    if let Some(every) = stress {
        s.heap.set_gc_stress_every(every);
    }
    let (run, owner_pid) = s.eval(
        "| control ref fp first second | \
         control := SharedStorage managedSize: 3 initial: 0. \
         ref := control readWrite. \
         fp := control footprint. \
         Checkpoint await: #lentShared. \
         first := { \
           ([ ref at: 1 put: 5. #written ] on: OwnershipError do: [ :e | e return: #suspended ]) == #suspended. \
           ([ ref at: 1 ] on: OwnershipError do: [ :e | e return: #suspended ]) == #suspended. \
           fp kind == #sharedStorage. \
           fp target isReadOnly. \
           fp region isNil }. \
         Checkpoint await: #returnedShared. \
         second := { \
           (ref at: 2) = 9. \
           ([ ref at: 1 put: 6. true ] on: OwnershipError do: [ :e | e return: false ]). \
           (ref at: 1) = 6 }. \
         (first , second) inject: 0 into: [ :acc :each | acc * 2 + (each ifTrue: [ 1 ] ifFalse: [ 0 ]) ]",
    );
    assert!(matches!(run, Run::Deadlock(_)), "{run:?}");
    // The descriptor and the read-write reference, from the owner's temporaries (read afresh
    // after every GC point).
    let find = |s: &Session, class: &str| {
        s.sched
            .with_process(owner_pid, |p| p.stack.clone())
            .unwrap()
            .into_iter()
            .find(|&oop| oop.is_reference() && s.interp.class_name_of(&s.heap, oop) == class)
            .unwrap_or_else(|| panic!("no {class} on the owner's stack"))
    };
    let method = s.compile(
        "{ ([ self at: 2 put: 9. true ] on: OwnershipError do: [ :e | e return: false ]). \
           (self at: 2) = 9 } \
         inject: 0 into: [ :acc :each | acc * 2 + (each ifTrue: [ 1 ] ifFalse: [ 0 ]) ]",
    );
    let reference = find(&s, "SharedReference");
    let child = s.interp.spawn(&mut s.heap, reference, method, &[]).unwrap();
    let child_pid = Pid(child.pid);
    s.interp.park(child);
    let descriptor = find(&s, "FootprintDescriptor");
    let resolved = s.interp.footprint_coverage(&s.heap, descriptor).unwrap();
    assert_eq!(
        resolved.manager,
        Some(mt_authority::Domain::Process(owner_pid.0))
    );
    assert_eq!(resolved.region, None);
    let mut requests = vec![GrantRequest {
        kind: LeaseKind::Exclusive,
        class: GrantClass::Ordinary,
        delegation: Delegation::None,
        footprint: resolved.footprint,
        region: None,
        coverage: resolved.coverage.clone(),
        holder: child_pid,
        parent: None,
        manager: resolved.manager.is_some(),
    }];
    let issuer = s
        .sched
        .with_process(owner_pid, |p| p.authority.clone())
        .unwrap();
    s.interp
        .validate_borrows(&issuer, &mut requests)
        .verdict
        .unwrap();
    let ledger = Arc::clone(&s.interp.ledger);
    let mut reservation = ledger
        .reserve(Plan {
            leases: 1,
            ..Plan::default()
        })
        .unwrap();
    s.interp.reserve_borrows(&issuer, &requests);
    let (interp, heap) = (&mut s.interp, &mut s.heap);
    s.sched
        .with_process(owner_pid, |p| {
            interp.install_borrows(heap, p, &mut requests, &reservation)
        })
        .unwrap()
        .unwrap();
    let lease = reservation.lease_idx(0).unwrap();
    assert_eq!(s.int("Checkpoint reach: #lentShared. 0"), 0);
    let mut executor = Executor::new(&mut s.interp, &mut s.heap);
    assert!(matches!(
        executor.run_until(owner_pid, Some(50_000_000), None),
        Run::Deadlock(_)
    ));
    let mut child = s.interp.unpark(child_pid.0).unwrap();
    child.authority.leases.push(lease);
    let mut executor = Executor::new(&mut s.interp, &mut s.heap);
    executor.admit(child).unwrap();
    let idx = s
        .sched
        .with_process(child_pid, |p| p.child)
        .flatten()
        .unwrap();
    s.interp
        .accept_borrows(&issuer, &requests, &mut reservation, |_| Holder::Child(idx));
    drop(reservation);
    let mut executor = Executor::new(&mut s.interp, &mut s.heap);
    assert_eq!(
        executor.run_until(child_pid, Some(50_000_000), None),
        Run::Done(Oop::small_integer(0b11).unwrap()),
        "the holder wrote and read the cell"
    );
    assert_eq!(ledger.counts().leases, 0);
    assert_eq!(s.int("Checkpoint reach: #returnedShared. 0"), 0);
    let mut executor = Executor::new(&mut s.interp, &mut s.heap);
    assert_eq!(
        executor.run_until(owner_pid, Some(50_000_000), None),
        Run::Done(Oop::small_integer(0b1111_1111).unwrap()),
        "every owner check (the first one in bit 7)"
    );
}

/// The objects of class `class` an owner process keeps in its temporaries, in declaration order
/// — on its value stack, or in a frame's materialised `Context` (read afresh after every GC
/// point).
fn temps_of_class(s: &Session, pid: Pid, class: &str) -> Vec<Oop> {
    let (stack, contexts) = s
        .sched
        .with_process(pid, |p| {
            (
                p.stack.clone(),
                p.frames.iter().map(|f| f.context).collect::<Vec<_>>(),
            )
        })
        .unwrap();
    let t = mt_authority::Trusted::primitive();
    let mut found: Vec<Oop> = Vec::new();
    for context in contexts.into_iter().filter(|c| c.is_reference()) {
        for i in 0..s.heap.len(context) {
            if let Ok(oop) = mt_authority::read_slot_trusted(&s.heap, context, i, t) {
                found.push(oop);
            }
        }
    }
    found.extend(stack);
    let mut seen = Vec::new();
    found
        .into_iter()
        .filter(|&oop| oop.is_reference() && s.interp.class_name_of(&s.heap, oop) == class)
        .filter(|oop| {
            let fresh = !seen.contains(oop);
            seen.push(*oop);
            fresh
        })
        .collect()
}

/// Slot `i` of `oop`, read as the runtime does.
fn slot_of(s: &Session, oop: Oop, i: usize) -> Oop {
    mt_authority::read_slot_trusted(&s.heap, oop, i, mt_authority::Trusted::primitive()).unwrap()
}

/// ADR-018 B.1, B.7 (WS-A6, slice A6.4): a plan's borrow requests are resolved for the
/// operation that carries them — `exclusiveEach:` footprint i to child or position i, as many as
/// there are; an exclusive footprint for one child only; `sequential:` for a collection only —
/// and validated whole: overlapping exclusive footprints are `InvalidFootprint` before any child
/// (§4.16.3); an entry naming a lexical cell is `InvalidCapture` (B.9, slice A6.5). A sequential
/// lending reuses one record, granting it to each invocation in turn once its predecessor
/// returned, and frees it at the end (§4.16.4).
#[test]
fn plans_are_resolved_by_assignment_and_sequential_lending_reuses_one_record() {
    use mt_interp::{BorrowAssignment, BorrowRefusal};
    use mt_ledger::{Holder, LeaseState, Plan};

    let mut s = Session::open(1, None);
    let (run, owner_pid) = s.eval(
        "| r x y fa fb each overlapping lending binding cell | \
         r := OwnedRegion create. \
         x := r allocateDuring: [ Array new: 1 ]. \
         y := r allocateDuring: [ Array new: 1 ]. \
         fa := r registerSubregionContaining: { x }. \
         fb := r registerSubregionContaining: { y }. \
         each := CapturePlan build: [ :p | p exclusiveEach: { fa. fb } ]. \
         overlapping := CapturePlan build: [ :p | p exclusiveEach: { fa. fa } ]. \
         lending := CapturePlan build: [ :p | p readOnly: fa; sequential: fb ]. \
         binding := CapturePlan snapshotting: nil borrowing: #(x) allocating: nil. \
         cell := CapturePlan snapshotting: nil borrowing: { BorrowRequest exclusive: #x } allocating: nil. \
         Checkpoint await: #plans. \
         y at: 1",
    );
    assert!(matches!(run, Run::Deadlock(_)), "{run:?}");
    let issuer = s
        .sched
        .with_process(owner_pid, |p| p.authority.clone())
        .unwrap();
    let holders = |i: u32| Pid(1_000 + u64::from(i));
    let resolve = |s: &Session, plan: usize, assignment| {
        let plan = temps_of_class(s, owner_pid, "CapturePlan")[plan];
        s.interp
            .resolve_borrows(&s.heap, &issuer, slot_of(s, plan, 1), assignment, holders)
    };
    // exclusiveEach: — footprint i to position i.
    let each = resolve(&s, 0, BorrowAssignment::ForkAll(2)).unwrap();
    assert_eq!(each.leases(), 2);
    assert_eq!(
        each.grants
            .iter()
            .map(|(r, position, index)| (r.holder, *position, *index))
            .collect::<Vec<_>>(),
        vec![(Pid(1_000), 0, 0), (Pid(1_001), 1, 0)]
    );
    assert!(resolve(&s, 0, BorrowAssignment::Collection(2)).is_ok());
    assert!(matches!(
        resolve(&s, 0, BorrowAssignment::Collection(3)),
        Err(BorrowRefusal::InvalidArgument(_))
    ));
    assert!(matches!(
        resolve(&s, 0, BorrowAssignment::Fork),
        Err(BorrowRefusal::InvalidArgument(_))
    ));
    // Overlapping exclusive footprints: InvalidFootprint before any child (§4.16.3).
    match resolve(&s, 1, BorrowAssignment::ForkAll(2)) {
        Err(BorrowRefusal::Grant(refusal)) => assert_eq!(
            (refusal.category, refusal.request),
            (mt_core::ErrorCategory::InvalidFootprint, 1)
        ),
        other => panic!("{other:?}"),
    }
    // readOnly: to every position — one grant the collection's pid block holds (B.7), resolved
    // and validated once however many positions there are (ADR-018 G.5, WS-A7) —, sequential:
    // for a collection only.
    let lending = resolve(&s, 2, BorrowAssignment::Collection(2)).unwrap();
    assert_eq!(
        lending.grants.len(),
        1,
        "one read-only grant for the whole collection"
    );
    assert_eq!(lending.leases(), 2);
    assert!(matches!(
        resolve(&s, 2, BorrowAssignment::ForkAll(2)),
        Err(BorrowRefusal::InvalidArgument(_))
    ));
    // B.9: a lexical cell is never borrowed — its name in the facet, or a request over it.
    for plan in [3, 4] {
        assert!(matches!(
            resolve(&s, plan, BorrowAssignment::Fork),
            Err(BorrowRefusal::InvalidCapture(_))
        ));
    }
    // The sequential lending of fb: admitted once, granted to two holders in turn.
    let ledger = Arc::clone(&s.interp.ledger);
    let (sequential, _) = lending.sequential.unwrap();
    let mut reservation = ledger
        .reserve(Plan {
            leases: 1,
            ..Plan::default()
        })
        .unwrap();
    let interp = &mut s.interp;
    let mut lending = s
        .sched
        .with_process(owner_pid, |p| {
            interp.admit_sequential(&mut p.authority, sequential.clone(), &mut reservation)
        })
        .unwrap();
    drop(reservation);
    let record = lending.lease;
    assert_eq!(ledger.lease(record).unwrap().state, LeaseState::Returned);
    let write = s.compile("self at: 1 put: 5. self at: 1");
    let mut granted: Vec<mt_core::LeaseIdx> = Vec::new();
    for turn in 0..2u32 {
        // y, from fb's descriptor (its members), from the sequential request of the third plan.
        let y = {
            let plan = temps_of_class(&s, owner_pid, "CapturePlan")[2];
            let request = slot_of(&s, slot_of(&s, plan, 1), 1);
            let fb = slot_of(&s, request, 1);
            slot_of(&s, slot_of(&s, fb, fd::COVERED), 0)
        };
        let mut holder = s.interp.spawn(&mut s.heap, y, write, &[]).unwrap();
        let pid = Pid(holder.pid);
        let lease = s
            .interp
            .grant_sequential(
                &mut lending,
                Holder::Child(mt_core::ChildIdx::new(turn, 0)),
                pid,
            )
            .unwrap();
        assert_eq!(lease.slot, record.slot, "one record for every grant");
        if let Some(&previous) = granted.last() {
            assert!(
                ledger.lease(previous).is_none(),
                "the predecessor's index is stale"
            );
        }
        assert!(
            s.interp
                .grant_sequential(
                    &mut lending,
                    Holder::Child(mt_core::ChildIdx::new(9, 0)),
                    Pid(9)
                )
                .is_err(),
            "never two grants at once (§4.7)"
        );
        granted.push(lease);
        holder.authority.leases.push(lease);
        let mut executor = Executor::new(&mut s.interp, &mut s.heap);
        executor.admit(holder).unwrap();
        assert_eq!(
            executor.run_until(pid, Some(50_000_000), None),
            Run::Done(Oop::small_integer(5).unwrap())
        );
        // The holder's settlement returned the grant; the record waits for the next one.
        assert_eq!(ledger.lease(lease).unwrap().state, LeaseState::Returned);
        assert!(s.interp.authority.read().grant(lease).is_none());
    }
    s.interp.end_sequential(lending);
    assert_eq!(ledger.counts().leases, 0, "freed at the operation's end");
    assert_eq!(s.int("Checkpoint reach: #plans. 0"), 0);
    let mut executor = Executor::new(&mut s.interp, &mut s.heap);
    assert_eq!(
        executor.run_until(owner_pid, Some(50_000_000), None),
        Run::Done(Oop::small_integer(5).unwrap()),
        "the owner reads the last holder's write"
    );
}

/// ADR-018 B.6, B.8 (WS-A6, slice A6.4; §4.16.1): an explicit return waits — masked — while a
/// lease issued beneath it lives. A holder H of an exclusive `#partition` lease lends it on to G;
/// H's `return` parks on `WaitReason::Lease` until G settles and its sub-lease returns, then
/// completes; the handle reads as returned, a second return is a no-op, and a process that is not
/// the holder is refused with `OwnershipError`. The owner's grants inspection and the lease
/// diagnostics list the live grants meanwhile.
#[test]
fn an_explicit_return_waits_for_the_leases_beneath_it() {
    use mt_authority::{Delegation, GrantRequest};
    use mt_core::layout::borrow_lease;
    use mt_ledger::{GrantClass, Holder, LeaseKind, Plan};

    let mut s = Session::open(1, None);
    let (run, owner_pid) = s.eval(
        "| r x fa grants leases | \
         r := OwnedRegion create. \
         x := r allocateDuring: [ Array new: 1 ]. \
         fa := r registerSubregionContaining: { x }. \
         Checkpoint await: #lentOn. \
         grants := r grants. \
         leases := RuntimeDiagnostics leases. \
         Checkpoint await: #allReturned. \
         ((grants size = 1 and: [ (grants first at: 1) == #exclusive and: [ (grants first at: 2) == #subregion ] ]) \
           and: [ leases size = 2 and: [ r grants isEmpty ] ]) ifTrue: [ 1 ] ifFalse: [ 0 ]",
    );
    assert!(matches!(run, Run::Deadlock(_)), "{run:?}");
    let ledger = Arc::clone(&s.interp.ledger);
    let method_h = s.compile(
        "Checkpoint await: #hGo. self return. \
         (self isReturned and: [ self return isReturned ]) ifTrue: [ 1 ] ifFalse: [ 0 ]",
    );
    let method_g = s.compile("Checkpoint await: #gDone. 0");
    let method_stranger =
        s.compile("[ self return. 0 ] on: OwnershipError do: [ :e | e return: 7 ]");
    // H's lease is reserved first, so that its handle can be H's receiver; the handle names H
    // once H exists.
    let mut reservation_h = ledger
        .reserve(Plan {
            leases: 1,
            ..Plan::default()
        })
        .unwrap();
    let lease_h = reservation_h.lease_idx(0).unwrap();
    let fa = temps_of_class(&s, owner_pid, "FootprintDescriptor")[0];
    let (interp, heap) = (&mut s.interp, &mut s.heap);
    let handle = s
        .sched
        .with_process(owner_pid, |p| {
            interp.new_borrow_lease(heap, p, lease_h, Pid(0), fa, LeaseKind::Exclusive)
        })
        .unwrap()
        .unwrap();
    s.interp.pinned().push(handle);
    let h = s.interp.spawn(&mut s.heap, handle, method_h, &[]).unwrap();
    let pid_h = Pid(h.pid);
    s.interp.park(h);
    let handle = s.interp.pinned()[0];
    mt_authority::write_slot_trusted(
        &mut s.heap,
        handle,
        borrow_lease::HOLDER,
        Oop::small_integer(pid_h.as_small()).unwrap(),
        mt_authority::Trusted::primitive(),
    )
    .unwrap();
    let stranger = s
        .interp
        .spawn(&mut s.heap, handle, method_stranger, &[])
        .unwrap();
    let stranger_pid = Pid(stranger.pid);
    s.interp.park(stranger);
    let fa = temps_of_class(&s, owner_pid, "FootprintDescriptor")[0];
    let resolved = s.interp.footprint_coverage(&s.heap, fa).unwrap();
    let request = |holder, delegation| GrantRequest {
        kind: LeaseKind::Exclusive,
        class: GrantClass::Ordinary,
        delegation,
        footprint: resolved.footprint,
        region: resolved.region,
        coverage: resolved.coverage.clone(),
        holder,
        parent: None,
        manager: false,
    };
    let mut requests = vec![request(pid_h, Delegation::Partition)];
    s.sched
        .with_process(owner_pid, |p| {
            s.interp.reserve_borrows(&p.authority, &requests)
        })
        .unwrap();
    let (interp, heap) = (&mut s.interp, &mut s.heap);
    s.sched
        .with_process(owner_pid, |p| {
            interp.install_borrows(heap, p, &mut requests, &reservation_h)
        })
        .unwrap()
        .unwrap();
    let owner_ctx = s
        .sched
        .with_process(owner_pid, |p| p.authority.clone())
        .unwrap();
    let mut h = s.interp.unpark(pid_h.0).unwrap();
    h.authority.leases.push(lease_h);
    let mut executor = Executor::new(&mut s.interp, &mut s.heap);
    executor.admit(h).unwrap();
    let idx_h = s.sched.with_process(pid_h, |p| p.child).flatten().unwrap();
    s.interp
        .accept_borrows(&owner_ctx, &requests, &mut reservation_h, |_| {
            Holder::Child(idx_h)
        });
    drop(reservation_h);
    // G: H lends the subregion on (B.8).
    let mut g = s
        .interp
        .spawn(&mut s.heap, Oop::NULL, method_g, &[])
        .unwrap();
    let pid_g = Pid(g.pid);
    let mut requests_g = vec![request(pid_g, Delegation::None)];
    let mut reservation_g = ledger
        .reserve(Plan {
            leases: 1,
            ..Plan::default()
        })
        .unwrap();
    s.sched
        .with_process(pid_h, |p| {
            s.interp.reserve_borrows(&p.authority, &requests_g)
        })
        .unwrap();
    let (interp, heap) = (&mut s.interp, &mut s.heap);
    s.sched
        .with_process(pid_h, |p| {
            interp.install_borrows(heap, p, &mut requests_g, &reservation_g)
        })
        .unwrap()
        .unwrap();
    assert_eq!(
        requests_g[0].parent,
        Some(lease_h),
        "delegated from H's lease"
    );
    let lease_g = reservation_g.lease_idx(0).unwrap();
    g.authority.leases.push(lease_g);
    let h_ctx = s
        .sched
        .with_process(pid_h, |p| p.authority.clone())
        .unwrap();
    let mut executor = Executor::new(&mut s.interp, &mut s.heap);
    executor.admit(g).unwrap();
    let idx_g = s.sched.with_process(pid_g, |p| p.child).flatten().unwrap();
    s.interp
        .accept_borrows(&h_ctx, &requests_g, &mut reservation_g, |_| {
            Holder::Child(idx_g)
        });
    drop(reservation_g);
    assert_eq!(ledger.lease(lease_h).unwrap().first_child, Some(lease_g));
    // The owner inspects its grants and the diagnostics while both leases live.
    assert_eq!(s.int("Checkpoint reach: #lentOn. 0"), 0);
    let mut executor = Executor::new(&mut s.interp, &mut s.heap);
    assert!(matches!(
        executor.run_until(owner_pid, Some(50_000_000), None),
        Run::Deadlock(_)
    ));
    // A stranger is refused before anything happens.
    let stranger = s.interp.unpark(stranger_pid.0).unwrap();
    let mut executor = Executor::new(&mut s.interp, &mut s.heap);
    executor.admit(stranger).unwrap();
    assert_eq!(
        executor.run_until(stranger_pid, Some(50_000_000), None),
        Run::Done(Oop::small_integer(7).unwrap())
    );
    // H returns: it waits, masked, while G holds its sub-lease.
    assert_eq!(s.int("Checkpoint reach: #hGo. 0"), 0);
    let mut executor = Executor::new(&mut s.interp, &mut s.heap);
    assert!(matches!(
        executor.run_until(pid_h, Some(50_000_000), None),
        Run::Deadlock(_)
    ));
    assert_eq!(
        s.sched
            .with_process(pid_h, |p| (p.wait_edge, p.cancel.mask_depth)),
        Some((Some(mt_process::WaitReason::Lease(lease_h)), 1)),
        "a managed wait with the mask raised"
    );
    assert_eq!(
        ledger.lease(lease_h).unwrap().state,
        mt_ledger::LeaseState::Returning
    );
    // G settles: its sub-lease returns and wakes H, whose return completes.
    assert_eq!(s.int("Checkpoint reach: #gDone. 0"), 0);
    let mut executor = Executor::new(&mut s.interp, &mut s.heap);
    assert_eq!(
        executor.run_until(pid_g, Some(50_000_000), None),
        Run::Done(Oop::small_integer(0).unwrap())
    );
    assert_eq!(
        executor.run_until(pid_h, Some(50_000_000), None),
        Run::Done(Oop::small_integer(1).unwrap())
    );
    assert_eq!(ledger.counts().leases, 0);
    assert_eq!(s.int("Checkpoint reach: #allReturned. 0"), 0);
    let mut executor = Executor::new(&mut s.interp, &mut s.heap);
    assert_eq!(
        executor.run_until(owner_pid, Some(50_000_000), None),
        Run::Done(Oop::small_integer(1).unwrap()),
        "the owner listed one exclusive subregion grant and both leases, then none"
    );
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
            if let Some(slot) = self.heap.worker_slot_of(mt_core::WorkerId(i as u32)) {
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

/// A session under the parallel executor with `workers` workers, the test thread among them
/// (worker 0), wired as `manytalk`'s parallel session is.
fn open_parallel(workers: u32) -> (Session, WorkerPool) {
    open_parallel_with(workers, || Box::new(mt_interp::NullHost::default()))
}

/// [`open_parallel`] with a host of `hosts` for each worker.
fn open_parallel_with(
    workers: u32,
    hosts: impl Fn() -> Box<dyn Host + Send>,
) -> (Session, WorkerPool) {
    open_parallel_on(Scheduler::new(Mode::Parallel { workers }), hosts)
}

/// [`open_parallel_with`] over `sched`, whose worker threads, a secondary pool's among them, it
/// starts.
fn open_parallel_on(
    sched: Scheduler,
    hosts: impl Fn() -> Box<dyn Host + Send>,
) -> (Session, WorkerPool) {
    let workers = sched.worker_threads();
    let opened =
        open_image_bytes(image_bytes(), HeapConfig::default().base).expect("the image opens");
    let persisted = opened.roots.clone();
    let heap = opened.heap;
    let values = Arc::new(opened.values);
    let sched = Arc::new(sched);
    let mut interp = Interpreter::new(&heap);
    interp.set_registry(registry());
    mt_facilities::install(&mut interp);
    mt_tx::install(&mut interp);
    interp.set_scheduler(Arc::clone(&sched));
    interp.set_value_semantics(Box::new(Semantics(Arc::clone(&values))));
    interp.set_host(hosts());
    interp
        .restore_actors(&heap, &persisted)
        .expect("the image's actors restore");
    let shared = Arc::clone(heap.shared());
    shared.ensure_workers(workers);
    // Every handle is attached before the first worker runs: `attach` waits for a round in progress,
    // and a round a running worker leads waits for this thread's own handle.
    let others: Vec<_> = (1..workers)
        .map(|i| {
            let worker_heap = shared.attach(mt_core::WorkerId(i));
            let worker_interp = interp.sibling(
                &worker_heap,
                Box::new(Semantics(Arc::clone(&values))),
                Box::new(mt_interp::StubBigIntegers),
                hosts(),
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
        transcript: Arc::new(Mutex::new(String::new())),
        submitted: Arc::new(Mutex::new(Vec::new())),
        polls: Arc::new(Mutex::new(0)),
        ready: Arc::default(),
        held: Arc::default(),
    };
    (session, pool)
}

/// §28.3; ADR-011's amendment of 2027-01-01: a stop in which no worker is inside an operation comes
/// beside eight workers that allocate in endless loops and collect at every twentieth allocation, and
/// each of them goes on afterwards. However slow the machine is, a round in vain is followed by one
/// that is opened when all eight stand at the gate.
#[test]
fn a_clean_stop_comes_beside_workers_that_allocate_and_collect() {
    const STOPS: u32 = 10;
    let (mut s, pool) = open_parallel(9);
    s.heap.set_gc_stress_every(20);
    for _ in 0..8 {
        s.admit("[ true ] whileTrue: [ Array new: 10 ]");
    }
    // Where the executor's safepoint counted as one inside an operation, no such stop would come; where
    // the executor passed the gate by, its workers would end a quantum at every poll from then on.
    let (done, waits) = std::sync::mpsc::channel::<()>();
    let watch = std::thread::spawn(move || {
        if waits.recv_timeout(HANG) == Err(RecvTimeoutError::Timeout) {
            eprintln!("no clean stop beside eight busy workers, or one that kept them");
            std::process::abort();
        }
    });
    let collections = |s: &Session| s.heap.stats().collections;
    let mut rounds = 0;
    for _ in 0..STOPS {
        // Each stop meets workers that have gone on since the last one.
        let before = collections(&s);
        while collections(&s) < before + 2 {
            s.heap.safepoint(&mut [&mut s.interp]);
            std::thread::yield_now();
        }
        rounds += s.heap.stop_world_clean(&mut [&mut s.interp]).rounds();
    }
    // No worker is kept at the gate once nobody asks.
    let kept = |s: &Session| {
        let slots = s.heap.shared().slots();
        slots.iter().any(|w| w.attention() & ATTN_GATE != 0)
    };
    while kept(&s) {
        s.heap.safepoint(&mut [&mut s.interp]);
        std::thread::yield_now();
    }
    drop(done);
    watch.join().unwrap();
    assert!(rounds <= 2 * STOPS, "{rounds} rounds for {STOPS} stops");
    // As a session ends its pool: the workers still collect.
    s.heap.idle(&mut [&mut s.interp], || drop(pool));
}

/// §28.3: a change of a layout is made whole or not at all, whichever of its allocations fails: none
/// comes after the event, where a failure would end the caller with the class changed.
#[test]
fn a_change_of_a_layout_allocates_nothing_after_its_event() {
    let mut s = Session::open(1, None);
    s.interp.set_load_step(true);
    let size = |s: &mut Session| s.int("ConformanceGraphNode instSize");
    let (mut failed, mut done) = (0, 0);
    for after in 0..400 {
        let before = size(&mut s);
        let method = s.compile(&format!(
            "(Behavior privateReshape: {{ #layoutEpoch -> RuntimeDiagnostics layoutEpoch. #classes -> {{ {{ \
             ConformanceGraphNode. ConformanceGraphNode instanceVariableNames copyWith: 'v{after}' }} }} \
             }}) size"
        ));
        let nil = s.interp.nil();
        let process = s
            .interp
            .spawn(&mut s.heap, nil, method, &[])
            .expect("spawn");
        let mut executor = Executor::new(&mut s.interp, &mut s.heap);
        let pid = executor.admit(process).expect("admitted");
        let application = mt_core::AllocationClass::Application;
        s.heap.inject_allocation_failure(application, after);
        let run = Executor::new(&mut s.interp, &mut s.heap).run_until(pid, Some(1_000_000), None);
        s.heap.inject_allocation_failure(application, u64::MAX);
        let answered = matches!(run, Run::Done(v) if v.small_integer_value() == Some(1));
        let grown = size(&mut s) - before;
        assert_eq!(grown, i64::from(answered), "allocation {after}: {run:?}");
        failed += u32::from(!answered);
        done += u32::from(answered);
        // The program has fewer allocations than that.
        if done == 2 {
            break;
        }
    }
    assert!(failed > 5 && done == 2, "{failed} failed, {done} done");
}

/// §28.3: a worker sent to the gate from inside the last operation of its process is idle when the
/// clean stop comes, so it does not pass the executor's safepoint there. What runs on it next has to
/// come on, with no other stop to help it: where the executor asked only for a stop, the bit ended
/// each of its quanta at the first poll.
#[cfg(debug_assertions)]
#[test]
fn a_worker_sent_to_the_gate_goes_on_after_a_wait() {
    use mt_interp::held::Point;
    const LENGTH: usize = 777;
    let (mut s, pool) = open_parallel(2);
    let inside = Arc::new(AtomicU64::new(0));
    let asked = Arc::clone(&inside);
    s.interp
        .hold_processes(Some(Box::new(move |_, heap, _, point| {
            point == Point::Allocation(LENGTH) && {
                asked.fetch_add(1, Ordering::AcqRel);
                // Until the gate asks for this worker, which stands inside an operation.
                heap.attention() & ATTN_GATE == 0
            }
        })));
    s.admit("Array new: 777");
    while inside.load(Ordering::Acquire) == 0 {
        s.heap.idle(&mut [&mut s.interp], std::thread::yield_now);
    }
    let rounds = s.heap.stop_world_clean(&mut [&mut s.interp]).rounds();
    assert!(rounds > 1, "the allocation stood inside an operation");
    s.interp.hold_processes(None);
    let pid = s.admit("| var n | n := 0. 1 to: 1000 do: [ :i | n := n + i ]. n");
    let until = std::time::Instant::now() + HANG;
    let finished = |s: &Session| {
        let slot = s.sched.slot(pid);
        slot.is_none_or(|slot| slot.state() == SlotState::Terminal)
    };
    while !finished(&s) {
        assert!(
            std::time::Instant::now() < until,
            "the worker never comes on"
        );
        let pause = || std::thread::sleep(Duration::from_millis(1));
        s.heap.idle(&mut [&mut s.interp], pause);
    }
    s.heap.idle(&mut [&mut s.interp], || drop(pool));
}

/// ADR-015 H3 under the parallel executor (WS-A6, slice A6.5; ADR-018 B.3, B.6): an owner lends
/// eight subregions exclusively to eight holders in one acceptance (a disjoint plan); the
/// holders run in a pool of four workers, each rewriting its Array word by word under its lease;
/// their settlements return the leases on whichever worker settles them, and the owner, woken
/// afterwards, reads every word they wrote.
#[test]
fn borrows_hand_storage_over_between_workers_word_by_word() {
    lent_across_workers(None);
}

/// The same under collector stress (a collection at every third allocation of each worker): the
/// holders' Arrays move while they are lent, the grants do not.
#[test]
fn borrows_hand_storage_over_between_workers_under_collector_stress() {
    lent_across_workers(Some(3));
}

fn lent_across_workers(stress: Option<u32>) {
    use mt_authority::{Delegation, GrantRequest, RegionId};
    use mt_interp::placeholders::region_control_object as rc;
    use mt_ledger::{GrantClass, Holder, LeaseKind, Plan};

    const HOLDERS: usize = 8;
    let (mut s, pool) = open_parallel(4);
    if let Some(every) = stress {
        s.heap.set_gc_stress_every(every);
    }
    let deadline = || Some(std::time::Instant::now() + HANG);
    let method = s.compile(
        "| r arrays | \
         r := OwnedRegion create. \
         arrays := (1 to: 8) collect: [ :i | r allocateDuring: [ Array new: 64 ] ]. \
         arrays do: [ :each | r registerSubregionContaining: { each } ]. \
         Checkpoint await: #lentAll. \
         Checkpoint await: #returnedAll. \
         arrays inject: 0 into: [ :sum :each | sum + (each inject: 0 into: [ :a :b | a + b ]) ]",
    );
    let nil = s.interp.nil();
    let owner = s.interp.spawn(&mut s.heap, nil, method, &[]).unwrap();
    let owner_pid = Pid(owner.pid);
    let mut executor = Executor::new(&mut s.interp, &mut s.heap);
    executor.admit(owner).unwrap();
    until_parked(&mut s, owner_pid);
    let region = (0..s.interp.authority.next_region_id())
        .map(RegionId)
        .find(|&r| {
            s.interp.authority.region(r).map(|r| r.domain)
                == Some(mt_authority::Domain::Process(owner_pid.0))
                && !s.interp.authority.region_control(r).is_null()
        })
        .expect("the owner's OwnedRegion");
    // Descriptor i, read afresh after every GC point (the collector moves it).
    let descriptor = |s: &Session, i: usize| {
        let control = s.interp.authority.region_control(region);
        let list = slot_of(s, control, rc::PLACEHOLDER_FOOTPRINTS);
        slot_of(s, list, i)
    };
    // The holders: `self` is their Array; they wait at #go until every record is accepted.
    let work = s.compile(
        "Checkpoint await: #go. \
         1 to: self size do: [ :k | self at: k put: k ]. \
         1 to: 100 do: [ :round | 1 to: self size do: [ :k | self at: k put: (self at: k) + 1 ] ]. \
         self inject: 0 into: [ :a :b | a + b ]",
    );
    s.interp.pinned().push(work);
    let mut pids = Vec::new();
    for i in 0..HOLDERS {
        let array = slot_of(&s, slot_of(&s, descriptor(&s, i), fd::COVERED), 0);
        let work = *s.interp.pinned().last().unwrap();
        let holder = s.interp.spawn(&mut s.heap, array, work, &[]).unwrap();
        pids.push(Pid(holder.pid));
        s.interp.park(holder);
    }
    // B.3: one acceptance for the eight grants (a disjoint plan), issued by the parked owner.
    let issuer = s
        .sched
        .with_process(owner_pid, |p| p.authority.clone())
        .unwrap();
    let mut requests: Vec<GrantRequest> = (0..HOLDERS)
        .map(|i| {
            let resolved = s
                .interp
                .footprint_coverage(&s.heap, descriptor(&s, i))
                .unwrap();
            GrantRequest {
                kind: LeaseKind::Exclusive,
                class: GrantClass::Ordinary,
                delegation: Delegation::None,
                footprint: resolved.footprint,
                region: resolved.region,
                coverage: resolved.coverage,
                holder: pids[i],
                parent: None,
                manager: false,
            }
        })
        .collect();
    s.interp
        .validate_borrows(&issuer, &mut requests)
        .verdict
        .unwrap();
    let ledger = Arc::clone(&s.interp.ledger);
    let mut reservation = ledger
        .reserve(Plan {
            leases: HOLDERS as u32,
            ..Plan::default()
        })
        .unwrap();
    s.interp.reserve_borrows(&issuer, &requests);
    let (interp, heap) = (&mut s.interp, &mut s.heap);
    s.sched
        .with_process(owner_pid, |p| {
            interp.install_borrows(heap, p, &mut requests, &reservation)
        })
        .unwrap()
        .unwrap();
    // The holders materialise after the acceptance point, each with its lease, and park at #go
    // on whichever worker runs them; their child records exist once admitted.
    let mut holders = Vec::new();
    for (i, &pid) in pids.iter().enumerate() {
        let mut holder = s.interp.unpark(pid.0).unwrap();
        holder
            .authority
            .leases
            .push(reservation.lease_idx(i).unwrap());
        let mut executor = Executor::new(&mut s.interp, &mut s.heap);
        executor.admit(holder).unwrap();
        until_parked(&mut s, pid);
        holders.push(Holder::Child(
            s.sched.with_process(pid, |p| p.child).flatten().unwrap(),
        ));
    }
    s.interp
        .accept_borrows(&issuer, &requests, &mut reservation, |i| holders[i]);
    drop(reservation);
    assert_eq!(ledger.counts().leases, HOLDERS as u32);
    // Go: the owner waits for #returnedAll, the holders run in the pool.
    assert_eq!(
        s.int_until(
            "Checkpoint reach: #lentAll. Checkpoint reach: #go. 0",
            deadline()
        ),
        0
    );
    let per_array = (1..=64).sum::<i64>() + 64 * 100;
    for &pid in &pids {
        let mut executor = Executor::new(&mut s.interp, &mut s.heap);
        assert_eq!(
            executor.run_until(pid, None, deadline()),
            Run::Done(Oop::small_integer(per_array).unwrap())
        );
    }
    assert_eq!(
        ledger.counts().leases,
        0,
        "every lease returned at its holder's settlement"
    );
    assert!(pids.iter().all(|p| {
        s.interp
            .authority
            .read()
            .grants_held_by(p.0)
            .next()
            .is_none()
    }));
    assert_eq!(
        s.int_until("Checkpoint reach: #returnedAll. 0", deadline()),
        0
    );
    let mut executor = Executor::new(&mut s.interp, &mut s.heap);
    assert_eq!(
        executor.run_until(owner_pid, None, deadline()),
        Run::Done(Oop::small_integer(per_array * HOLDERS as i64).unwrap()),
        "the owner reads every word the holders wrote"
    );
    drop(pool);
}

/// Slice WS-K29 (ADR-011 A.1, B.4) under the parallel executor, without a script: an awaiter
/// cancelled while it waits takes its registration with it. Before the fix its entry stayed among
/// the awaiters, counted, so that every later unscripted checkpoint pass took the checkpoint lock
/// to wake it (`Scheduler::pass_if_unscripted` answered `false`) until somebody arrived at the
/// name or a script was uninstalled.
#[test]
fn an_await_cancelled_under_the_parallel_executor_leaves_the_unscripted_pass_free() {
    let (mut s, pool) = open_parallel(2);
    let deadline = || Some(std::time::Instant::now() + HANG);
    assert!(s.sched.pass_if_unscripted("k29Probe"), "nobody awaits");
    assert_eq!(
        s.int_until(
            "| t f var n | t := Task execute: [ Processor activeProcess name: 'k29p'. \
                Checkpoint await: #k29Never ]. f := t observation. \
             n := 0. [ (RuntimeDiagnostics processes anySatisfy: [ :row | (row at: 2) = 'k29p' \
                 and: [ (row at: 4) == #waiting and: [ (row at: 5) == #checkpoint ] ] ]) not \
               and: [ (n := n + 1) < 100000 ] ] whileTrue: [ Processor yield ]. \
             t cancel. [ f isPending ] whileTrue: [ Processor yield ]. \
             f isCancelled ifTrue: [ 1 ] ifFalse: [ 0 ]",
            deadline()
        ),
        1
    );
    assert!(
        s.sched.pass_if_unscripted("k29Probe"),
        "the cancelled awaiter no longer counts"
    );
    drop(pool);
}

/// Runs the executor until `pid` is parked (`Waiting`, back in its slot), whichever worker runs
/// it meanwhile; the test thread stays inside the executor, so it answers the other workers'
/// world stops. Panics when the process settles instead or two minutes pass.
fn until_parked(s: &mut Session, pid: Pid) {
    let deadline = Some(std::time::Instant::now() + HANG);
    loop {
        match s.sched.slot(pid).map(|slot| slot.state()) {
            Some(SlotState::Waiting) if s.sched.with_process(pid, |_| ()).is_some() => return,
            Some(SlotState::Terminal) | None => {
                let mut executor = Executor::new(&mut s.interp, &mut s.heap);
                let run = executor.run_until(pid, None, None);
                panic!("{pid:?} settled instead of parking: {run:?}");
            }
            _ => {}
        }
        let mut executor = Executor::new(&mut s.interp, &mut s.heap);
        if executor.run_until(pid, Some(10_000), deadline) == Run::Timeout {
            panic!("{pid:?} never parked");
        }
    }
}

/// A host whose calls wait: for a reader of the output, for a thread of the service pool. Once the
/// process `behind` is named, each returns when that process has ended, or after a minute; `ended`
/// notes which of the two it was.
struct HeldHost {
    sched: Arc<Scheduler>,
    behind: Arc<OnceLock<Pid>>,
    ended: Arc<Mutex<Vec<bool>>>,
}

impl HeldHost {
    fn hold(&self) {
        let Some(&behind) = self.behind.get() else {
            return;
        };
        let limit = std::time::Instant::now() + HANG;
        let ended = || {
            let state = self.sched.slot(behind).map(|slot| slot.state());
            matches!(state, None | Some(SlotState::Terminal))
        };
        while !ended() && std::time::Instant::now() < limit {
            std::thread::yield_now();
        }
        self.ended.lock().unwrap().push(ended());
    }
}

impl Host for HeldHost {
    fn transcript_write(&mut self, _bytes: &[u8]) {
        self.hold();
    }

    fn report_unhandled(&mut self, _report: &str) {
        self.hold();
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
        op: &str,
        _args: &[Oop],
    ) -> Result<Oop, HostError> {
        assert_eq!(op, "clockMonotonicMillis");
        self.hold();
        Ok(Oop::small_integer(0).unwrap())
    }
}

/// §27.2: while a worker waits in a host call, the process queued behind the caller runs, although
/// the only other worker has a process that never parks. Caller and second process wait at a
/// checkpoint until that worker runs the endless one; released on the test thread, worker 0, they
/// stand in its deque in this order, and the host holds the call until the second has ended — which
/// was stolen, so it ended on the other worker, during the call.
/// Without the mark (`Scheduler::mark_stalled`) nobody takes it: a worker steals only once its
/// own deque is empty.
///
/// On a loaded machine the other worker takes the caller itself now and then. Its host holds no call,
/// so nothing is noted, and the case is set up again.
#[test]
fn a_process_queued_behind_a_host_call_runs_during_the_call() {
    let calls = [
        "TranscriptStream basicNew primWrite: 'a line'",
        "SystemClock monotonicMillis",
        "Error signal: 'a report'",
    ];
    for call in calls {
        let held = (0..20).any(|_| a_call_was_held_beside_an_endless_process(call));
        assert!(held, "{call}: the other worker took the caller each time");
    }
}

/// One case of the test above: whether the host of worker 0 held `call`.
fn a_call_was_held_beside_an_endless_process(call: &str) -> bool {
    let (mut s, pool) = open_parallel(2);
    let (behind, ended) = (Arc::new(OnceLock::new()), Arc::new(Mutex::new(Vec::new())));
    s.interp.set_host(Box::new(HeldHost {
        sched: Arc::clone(&s.sched),
        behind: Arc::clone(&behind),
        ended: Arc::clone(&ended),
    }));
    let caller = s.admit(&format!("Checkpoint await: #released. {call}. 1"));
    until_parked(&mut s, caller);
    let second = s.admit("Checkpoint await: #released. 2");
    until_parked(&mut s, second);
    let endless = s.admit("[ true ] whileTrue: [ Processor yield ]");
    let sched = Arc::clone(&s.sched);
    s.heap.idle(&mut [&mut s.interp], || {
        while sched.worker_runs()[1].pid != Some(endless) {
            std::thread::yield_now();
        }
    });
    behind.set(second).expect("named once");
    s.sched
        .pass(second, "released", None, &mt_sched::FrameContext::none())
        .expect("no script is installed");
    let steals = s.sched.steals();
    let limit = Some(std::time::Instant::now() + HANG);
    let run = Executor::new(&mut s.interp, &mut s.heap).run_until(caller, None, limit);
    assert!(
        matches!(run, Run::Done(_) | Run::Terminated(_)),
        "{call}: {run:?}"
    );
    let (noted, stolen) = (ended.lock().unwrap().clone(), s.sched.steals() > steals);
    drop(pool);
    if noted.is_empty() {
        println!("{call}: the other worker took the caller: again");
        return false;
    }
    assert_eq!(noted, [true], "{call}");
    assert!(stolen, "{call}: not stolen");
    true
}

impl Session {
    /// Runs `pid` to its end within two minutes and answers its small integer.
    fn run_to_its_end(&mut self, pid: Pid) -> i64 {
        let deadline = Some(std::time::Instant::now() + HANG);
        match Executor::new(&mut self.interp, &mut self.heap).run_until(pid, None, deadline) {
            Run::Done(v) => v.small_integer_value().unwrap(),
            other => panic!("{pid:?}: {other:?}"),
        }
    }

    /// [`Session::int`] with a wall-clock deadline (parallel mode).
    fn int_until(&mut self, source: &str, deadline: Option<std::time::Instant>) -> i64 {
        let method = self.compile(source);
        let nil = self.interp.nil();
        let process = self.interp.spawn(&mut self.heap, nil, method, &[]).unwrap();
        let mut executor = Executor::new(&mut self.interp, &mut self.heap);
        let pid = executor.admit(process).unwrap();
        match executor.run_until(pid, None, deadline) {
            Run::Done(v) => v.small_integer_value().unwrap(),
            other => panic!("{source}: {other:?}"),
        }
    }
}

/// The invocation path of ADR-018 G.4–G.5 (WS-A7, slice A7.3) under the parallel executor: a
/// driver runs the invocations it claims on its own worker, each in a native process re-armed
/// from a settled one; a collection's invocation that succeeds settles without the scope slab's
/// lock; an Interval receiver is enumerated by the admission itself. Whatever ran, nothing is
/// left behind: no record, driver, live process or tag credit — the inline runs never joined
/// the live count, the escaped ones left it again.
fn run_invocations_in_parallel(workers: u32, stress: Option<u32>, k: i64) {
    let (mut s, pool) = open_parallel(workers);
    if let Some(every) = stress {
        s.heap.set_gc_stress_every(every);
    }
    let deadline = || Some(std::time::Instant::now() + HANG);
    let sum = |k: i64| k * (k + 1);
    assert_eq!(
        s.int_until(
            &format!(
                "((1 to: {k}) parallelCollect: [ :i | i * 2 ]) inject: 0 into: [ :a :b | a + b ]"
            ),
            deadline()
        ),
        sum(k)
    );
    assert_eq!(
        s.int_until(
            &format!("| r | r := 1 to: {k}. (r parallelDo: [ :i | i * 2 ]) == r ifTrue: [ 1 ] ifFalse: [ 0 ]"),
            deadline()
        ),
        1,
        "parallelDo: answers the Interval itself"
    );
    assert_eq!(
        s.int_until(
            &format!("((1 to: {k}) parallelCollect: [ :i | i * 2 ]) parallelReduceFixed: [ :a :b | a + b ] initial: 0"),
            deadline()
        ),
        sum(k)
    );
    // One that waits — it sleeps, then looks — until a later one sets a flag: the positions its
    // driver still held start at once (§27.4).
    assert_eq!(
        s.int_until(
            "| flag results | flag := SharedStorage size: 1 initial: false. \
             results := (1 to: 40) parallelCollect: [ :i | \
                i = 1 ifTrue: [ [ flag at: 1 ] whileFalse: [ SystemClock sleepMillis: 1 ] ]. \
                i = 2 ifTrue: [ flag at: 1 put: true ]. \
                i = 3 ifTrue: [ 5 timesRepeat: [ Processor yield ] ]. i ]. \
             results = (1 to: 40) asArray ifTrue: [ 1 ] ifFalse: [ 0 ]",
            deadline()
        ),
        1
    );
    s.heap.set_gc_stress_every(0);
    let counts = s.interp.ledger.counts();
    assert_eq!((counts.children, counts.scopes), (0, 0));
    // A driver retires on its next step that finds nothing ready (`Scheduler::retire_driver`),
    // which may come after the owner's result is in: the worker that holds the last driver can
    // be descheduled meanwhile on a loaded machine (WS-D5 round 2 met "left 1" at load 30–57),
    // and this thread's own deque, worker 0's, is served only while it runs the loop. The test
    // checks the retirement, not its timing: worker 0 runs the loop until nothing is live,
    // within the deadline (WS-K4).
    let nil = s.interp.nil();
    let mut executor = Executor::new(&mut s.interp, &mut s.heap);
    assert_eq!(executor.run_all_until(None, deadline()), Run::Done(nil));
    assert_eq!(s.sched.driver_count(), 0, "every driver retired");
    assert_eq!(s.sched.live_count(), 0, "the live count did not drift");
    assert_eq!(s.interp.authority.read().tag_budget().credits, 0);
    drop(pool);
}

#[test]
fn invocations_run_on_their_drivers_worker_and_leave_nothing_behind() {
    run_invocations_in_parallel(4, None, 3_000);
}

#[test]
fn invocations_on_one_parallel_worker_never_wait_behind_a_waiting_one() {
    run_invocations_in_parallel(1, None, 300);
}

#[test]
fn invocations_run_on_their_drivers_worker_under_collector_stress() {
    run_invocations_in_parallel(3, Some(3), 200);
}

/// The symbol table's numbers, its invariants checked (ADR-038 B): each spelling once and found
/// from its home slot, no other word in a slot, every empty slot the current nil.
fn symbol_table_shape(s: &Session) -> SymbolCounts {
    s.heap
        .check_symbols()
        .unwrap_or_else(|fault| panic!("{fault}"))
}

/// Interns Symbols of its own until the table takes no more without a rehash (ADR-038 B's rule:
/// Symbols and tombstones half the slots) and answers the table as it then is, so that the next
/// insertion rehashes whatever the corpus holds. `held` roots them; else the next collection drops
/// them, and the rehash finds tombstones and garbage.
fn fill_symbol_table(s: &mut Session, held: bool) -> SymbolCounts {
    use mt_heap::symbols::Insertion;
    let class = {
        let symbol = s.interp.symbol_named(&s.heap, "value").unwrap();
        s.heap.class_index(symbol)
    };
    let worker = s.heap.worker();
    for i in 0.. {
        let name = format!("filler{i}");
        let request = mt_heap::AllocRequest::bytes(class, name.len())
            .in_branch(mt_core::Branch::Value)
            .with_tag(mt_core::Tag::RUNTIME);
        let symbol = s.heap.alloc(worker, &mut s.interp, request).unwrap();
        s.heap.set_bytes(symbol, name.as_bytes());
        let hash = s.heap.symbol_hash(name.as_bytes());
        s.heap.complete_value(symbol, hash).unwrap();
        match s.heap.insert_symbol(symbol, None).unwrap() {
            Insertion::Interned(interned) => assert_eq!(interned, symbol),
            Insertion::Rehash { .. } => break,
        }
        if held {
            s.interp.pinned().push(symbol);
        }
    }
    let full = symbol_table_shape(s);
    assert_eq!(full.symbols + full.tombstones, full.slots / 2);
    full
}

/// ADR-023 D.3 (slice WS-W2.3), ADR-038 E (slice WS-S1): the symbol table's rehash under concurrent
/// interning. A collection drops entries in place, so the entries are moved and the new array
/// installed under the symbol lock in one critical section, the array alone allocated outside
/// it. The table is filled to the point where the next insertion rehashes — whatever the corpus
/// holds —, and four workers intern at once — names their process keeps in shared storage and names
/// nothing holds — with a collection at every third allocation of each worker, so that
/// collections fall between the rehash and the insertions around it. The table was rehashed,
/// every name has exactly one Symbol whichever worker interned it, and the table's invariants
/// hold.
fn the_symbol_table_rehashes_under_concurrent_interning(held: bool) {
    const NAMES: i64 = 24;
    let (mut s, pool) = open_parallel(4);
    let deadline = Some(std::time::Instant::now() + HANG);
    let method = s.compile(&format!(
        "| prefix cells futures | \
         prefix := 'growRace'. \
         cells := SharedStorage size: 4 * {NAMES} initial: nil. \
         futures := (1 to: 4) collect: [ :k | [ 1 to: {NAMES} do: [ :i | \
             cells at: k - 1 * {NAMES} + i put: (prefix , i printString) asSymbol. \
             ('growGone' , k printString , 'x' , i printString) asSymbol ]. k ] future ]. \
         futures do: [ :f | f value ]. \
         (1 to: {NAMES}) inject: 0 into: [ :sum :i | | expected | \
             expected := (prefix , i printString) asSymbol. \
             sum + ((1 to: 4) inject: 0 into: [ :n :k | \
                 (cells at: k - 1 * {NAMES} + i) == expected ifTrue: [ n + 1 ] ifFalse: [ n ] ]) ]"
    ));
    let at = s.interp.pinned().len();
    s.interp.pinned().push(method);
    let full = fill_symbol_table(&mut s, held);
    s.heap.set_gc_stress_every(3);
    let method = s.interp.pinned()[at];
    let nil = s.interp.nil();
    let process = s.interp.spawn(&mut s.heap, nil, method, &[]).unwrap();
    let mut executor = Executor::new(&mut s.interp, &mut s.heap);
    let pid = executor.admit(process).unwrap();
    let found = match executor.run_until(pid, None, deadline) {
        Run::Done(v) => v.small_integer_value().unwrap(),
        other => panic!("the interning ended with {other:?}"),
    };
    s.heap.set_gc_stress_every(0);
    assert_eq!(
        found,
        4 * NAMES,
        "one Symbol per name, whichever worker interned it"
    );
    let now = symbol_table_shape(&s);
    // The array a rehash installed, whichever worker allocated it: an Array of the runtime's tag,
    // as the builder's.
    let table = s
        .heap
        .slot(s.heap.image_root(), special_objects::SYMBOL_TABLE);
    let array = s.heap.slot(table, symbol_table::SYMBOLS);
    let class = s.interp.require_class(well_known_classes::ARRAY).unwrap();
    assert_eq!(
        (s.heap.class_index(array), s.heap.tag(array)),
        (class, mt_core::Tag::RUNTIME)
    );
    if held {
        assert!(now.slots > full.slots, "{full:?} grew: {now:?}");
    } else {
        // Nothing but a rehash gives tombstones back.
        assert!(
            now.symbols + now.tombstones < now.slots / 2,
            "{full:?} was rehashed: {now:?}"
        );
    }
    assert!(now.symbols > NAMES as usize);
    assert!(
        s.heap.stats().symbols_dropped > 0,
        "the transient names were dropped meanwhile"
    );
    drop(pool);
}

#[test]
fn the_symbol_table_grows_under_concurrent_interning_and_collector_stress() {
    the_symbol_table_rehashes_under_concurrent_interning(true);
}

#[test]
fn the_symbol_tables_tombstones_go_under_concurrent_interning_and_collector_stress() {
    the_symbol_table_rehashes_under_concurrent_interning(false);
}

/// ADR-023 D.4 (slice WS-W2.3), end to end over the bridge to the heap's ephemeron roots: with room
/// for four actor records, a doit spawns ten idle actors one after another and keeps none — each
/// one's init turn ended before the next spawn, a request answered after it —, and never meets
/// `ResourceExhausted`: the spawn that finds the table full collects once, which reclaims the idle
/// actors nothing reaches, and tries again. The ledger counts those collected among the
/// reclaimed; an actor the doit answers, which the host then holds, survives every collection,
/// accepting, and goes at the first collection after the host lets go of it.
#[test]
fn a_full_actor_table_is_collected_once_and_an_unreached_idle_actor_reclaimed() {
    let mut s = Session::open(1, None);
    s.interp
        .set_ledger(Arc::new(mt_ledger::Ledger::new(mt_ledger::Capacities {
            actors: 4,
            ..mt_ledger::Capacities::default()
        })));
    assert_eq!(
        s.int(
            "1 to: 10 do: [ :i | ((Actor spawn: ActorTestRecorder with: (ActorSpec named: 'idle')) \
             reference request: #yourself) value ]. 10"
        ),
        10
    );
    let ledger = Arc::clone(&s.interp.ledger);
    assert!(
        ledger.collected_actors() >= 6,
        "{}",
        ledger.collected_actors()
    );
    assert!(ledger.reclaimed_actors() >= ledger.collected_actors());
    let (run, pid) = s.eval(
        "| r | r := (Actor spawn: ActorTestRecorder with: (ActorSpec named: 'held')) reference. \
         (r request: #yourself) value. r",
    );
    let Run::Done(reference) = run else {
        panic!("{run:?}");
    };
    s.interp.pinned().push(reference);
    // The host keeps its settled process's outcome — the reference — until it forgets the process,
    // as `manytalk test` forgets every test's: from here on only the pin holds the reference.
    Executor::new(&mut s.interp, &mut s.heap).forget(pid);
    // Every turn ends and every message is done with: the actor is idle and unheld.
    s.drain();
    for _ in 0..3 {
        s.heap.collect(&mut [&mut s.interp]);
    }
    let reference = *s.interp.pinned().last().unwrap();
    let aid = s
        .interp
        .actor_of_reference(&s.heap, reference)
        .expect("the held actor keeps its record");
    assert_eq!(
        ledger.with_actor(aid, |r| r.state),
        Some(mt_ledger::ActorState::Accepting)
    );
    let collected = ledger.collected_actors();
    s.interp.pinned().pop();
    s.heap.collect(&mut [&mut s.interp]);
    assert_eq!(ledger.with_actor(aid, |_| ()), None, "let go of: reclaimed");
    assert_eq!(ledger.collected_actors(), collected + 1);
}

/// What the processes of a test tell (`TranscriptStream >> primWrite:`), and what they write to files, on
/// whichever worker; the first line of each report of an unhandled exception among it.
#[cfg(debug_assertions)]
#[derive(Clone, Default)]
struct Told {
    lines: Arc<Mutex<Vec<String>>>,
    written: Arc<Mutex<Vec<Vec<u8>>>>,
}

#[cfg(debug_assertions)]
impl Host for Told {
    fn transcript_write(&mut self, bytes: &[u8]) {
        let line = String::from_utf8_lossy(bytes).into_owned();
        self.lines.lock().unwrap().push(line);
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

    fn report_unhandled(&mut self, report: &str) {
        let first = report.lines().next().unwrap_or_default();
        self.written.lock().unwrap().push(first.into());
    }

    /// Notes what it is given, and leaves the work to [`net_operation`](Self::net_operation).
    fn submit(
        &mut self,
        heap: &mut Heap,
        _roots: &mut dyn Roots,
        op: &str,
        args: &[Oop],
    ) -> Result<ServiceId, HostError> {
        assert_eq!(op, "fileWrite");
        let contents = heap.bytes(args[2]).to_vec();
        self.written.lock().unwrap().push(contents);
        Err(HostError::Unsupported)
    }

    /// Notes the paths it is given, too.
    fn net_operation(
        &mut self,
        heap: &mut Heap,
        _roots: &mut dyn Roots,
        op: &str,
        args: &[Oop],
    ) -> Result<Oop, HostError> {
        if op == "sourcesDiverged" {
            let paths = (0..heap.len(args[1])).map(|i| heap.bytes(heap.slot(args[1], i)).to_vec());
            self.written.lock().unwrap().extend(paths);
        }
        Ok(Oop::small_integer(0).unwrap())
    }
}

/// An allocation of so many slots at which an object on the stack of the process moves into the shared region
/// of the object above it: nothing in the kernel makes a value under construction or an exception there.
#[cfg(debug_assertions)]
const MOVES_AN_OBJECT: usize = 5303;

#[cfg(debug_assertions)]
fn move_an_object(interp: &Interpreter, heap: &mut Heap, process: &Process) {
    let tables = interp.authority.read();
    let shared = |o: &Oop| o.is_reference() && tables.shared_region_of_tag(heap.tag(*o)).is_some();
    let above = (process.stack.iter().position(shared)).expect("an object of the shared region");
    let (moved, tag) = (process.stack[above - 1], heap.tag(process.stack[above]));
    assert!(moved.is_reference());
    heap.set_tag(moved, tag);
}

/// Runs `program` on two workers, and answers what the String that it answers says, and what the host was
/// given to write. Every process but the first is held at `points`, one after the other, each until
/// somebody has told `go` and its number, from 1 on. The checkpoint `held` and that number are reached
/// when a process is held there.
#[cfg(debug_assertions)]
fn run_beside(points: Vec<mt_interp::held::Point>, program: &str) -> (String, Vec<Vec<u8>>) {
    use mt_interp::held::Point;
    let told = Told::default();
    let (mut s, pool) = open_parallel_with(2, || Box::new(told.clone()));
    // An arrival is kept from here on, also one that nobody waits for yet.
    s.sched.clear_trace();
    // Which process is the first is known only when a worker may be running it already, and what it has
    // made. Until then the workers hold everybody, or the process that the test is about could be past its
    // point. This thread goes on: it allocates for the program before anybody can know it.
    let first = Arc::new(OnceLock::new());
    let known = Arc::clone(&first);
    let admitting = std::thread::current().id();
    let lines = Arc::clone(&told.lines);
    let mut points = points.into_iter();
    let (mut number, mut next) = (1, points.next());
    // Said once for each process held, and not at each look: the trace keeps the newest 4096 passes alone, and a
    // program that counts others in it would miss them when the borrower is slow.
    let mut said = 0;
    s.interp
        .hold_processes(Some(Box::new(move |interp, heap, process, point| {
            let Some(&Pid(first)) = known.get() else {
                return std::thread::current().id() != admitting;
            };
            if process.pid == first {
                return false;
            }
            if point == Point::Allocation(MOVES_AN_OBJECT) {
                move_an_object(interp, heap, process);
            }
            if next != Some(point) {
                return false;
            }
            if lines.lock().unwrap().contains(&format!("go{number}")) {
                (number, next) = (number + 1, points.next());
                return false;
            }
            if said < number {
                said = number;
                let held = format!("held{number}");
                let context = mt_sched::FrameContext::none();
                (interp.sched)
                    .pass(Pid(process.pid), &held, None, &context)
                    .unwrap();
            }
            true
        })));
    let main = s.admit(program);
    first.set(main).expect("set once");
    let limit = Some(std::time::Instant::now() + HANG);
    let run = Executor::new(&mut s.interp, &mut s.heap).run_until(main, None, limit);
    let Run::Done(answer) = run else {
        panic!("{program}: {run:?}, told {:?}", told.lines);
    };
    let answer = String::from_utf8_lossy(s.heap.bytes(answer)).into_owned();
    drop(pool);
    let written = told.written.lock().unwrap().clone();
    (answer, written)
}

/// A shared region with `data` in it, made by `make`, and a process that evaluates `ask`. It is held at
/// `point` until another process has the region on an exclusive loan and has run `lent`; the loan lasts
/// until the first has its answer, the class of the error where it was refused, and ends with `back`.
/// Answers that answer and the one of `after`, which runs when the loan is over.
#[cfg(debug_assertions)]
fn while_lent(
    point: mt_interp::held::Point,
    make: &str,
    ask: &str,
    (lent, back): (&str, &str),
    after: &str,
) -> (String, Vec<Vec<u8>>) {
    let program = format!(
        "| region whole data done text answer | \
         region := SharedRegion create. \
         whole := region control wholeRegionFootprint. \
         text := String new: 3001 withAll: $a. \
         data := region allocateDuring: [ {make} ]. \
         done := SharedStorage size: 1 initial: false. \
         answer := [ [ [ {ask} ] on: OwnershipError do: [ :e | e return: e class name ] ] \
             ensure: [ done at: 1 put: true ] ] future. \
         Checkpoint await: #held1. \
         TaskScope run: [ :scope | \
             scope \
                 fork: [ \
                     {lent}. \
                     TranscriptStream basicNew primWrite: 'go1'. \
                     [ done at: 1 ] whileFalse: [ Processor yield ]. \
                     {back} ] \
                 under: (BorrowRequest exclusive: whole). \
             scope join ]. \
         {{ answer value. [ {after} ] value }} printString"
    );
    run_beside(vec![point], &program)
}

/// §4.14.2, §4.15.4 (ADR-018, what a verdict rests on once the lock is released): a primitive asks whether
/// it may read an object of a shared region, allocates, and reads. An exclusive loan of the region that
/// begins at the allocation suspends the read: the copy is refused, and nobody has a copy of what the
/// borrower writes.
#[cfg(debug_assertions)]
#[test]
fn a_loan_that_begins_while_a_copy_is_allocated_suspends_the_copy() {
    use mt_interp::held::Point::Allocation;
    for (length, copy) in [(37, "shallowCopy"), (38, "asReadOnlyCopy")] {
        let copied = while_lent(
            Allocation(length),
            &format!("(Array new: {length}) atAllPut: 0; yourself"),
            &format!("data {copy} at: {length}"),
            ("data atAllPut: 9", "data atAllPut: 0"),
            &format!("data {copy} at: {length}"),
        );
        assert_eq!(copied.0, "#(#AccessSuspended 0)", "{copy}");
    }
}

/// The same inside a transaction, which would commit what the borrower wrote: it records the state of the
/// grants with each read, and the loan stands by then.
#[cfg(debug_assertions)]
#[test]
fn a_loan_that_begins_while_a_transaction_copies_suspends_the_copy() {
    let copied = while_lent(
        mt_interp::held::Point::Allocation(39),
        "(Array new: 39) atAllPut: 0; yourself",
        "Transaction atomic: [ \
             Checkpoint reach: #attempt. \
             [ data shallowCopy at: 39 ] on: AccessSuspended do: [ :e | e return: #suspended ] ]",
        ("data atAllPut: 9", "data atAllPut: 0"),
        "RuntimeDiagnostics checkpointTrace count: [ :each | each == #attempt ]",
    );
    // The answer, and the number of attempts.
    assert_eq!(copied.0, "#(#suspended 1)");
}

/// §28.2, ADR-018 C.6: the copy that is refused after its allocation charges nothing. The quota of 100
/// words holds an Array of 98 slots and its header afterwards, and not a word more.
#[cfg(debug_assertions)]
#[test]
fn a_copy_that_a_loan_suspends_charges_no_quota() {
    let copied = while_lent(
        mt_interp::held::Point::Allocation(40),
        "(Array new: 40) atAllPut: 0; yourself",
        "TaskScope run: [ :scope | \
             (scope \
                 fork: [ :authority | | lease | \
                     lease := authority allocationNamed: #growth. \
                     ({ [ data shallowCopy at: 40 ]. [ (Array new: 98) size ]. [ (Array new: 0) size ] } \
                         collect: [ :each | \
                             [ [ lease allocateDuring: each ] on: AccessSuspended do: [ :e | e return: #suspended ] ] \
                                 on: ResourceExhausted do: [ :e | e return: #exhausted ] ]) \
                         printString ] \
                 under: ((AllocationRequest into: OwnedRegion create named: #growth) withQuota: 100) \
                     , AllocationRequest private) value ]",
        ("data atAllPut: 9", "data atAllPut: 0"),
        "0",
    );
    assert_eq!(copied.0, "#('#(#suspended 98 #exhausted)' 0)");
}

/// The host is given its arguments together: where one of them is lent while the copy of another is
/// allocated, it is given none.
#[cfg(debug_assertions)]
#[test]
fn a_loan_that_begins_while_the_arguments_of_the_host_are_copied_keeps_them_from_it() {
    let write = "SystemFile write: (data at: 1) contents: (data at: 2)";
    let (answer, written) = while_lent(
        mt_interp::held::Point::Allocation(41),
        "Array with: (ByteBuffer new: 41) with: (ByteBuffer new: 3)",
        write,
        ("(data at: 2) at: 1 put: 9", "(data at: 2) at: 1 put: 0"),
        write,
    );
    assert_eq!(answer, "#(#AccessSuspended 0)");
    assert_eq!(written, [vec![0, 0, 0]], "what the host was given, once");
}

/// The same for the texts of one Array: the copies are the host's, and while one is made a loan can begin
/// over the next.
#[cfg(debug_assertions)]
#[test]
fn a_loan_that_begins_while_a_list_for_the_host_is_copied_keeps_it_from_the_host() {
    let ask = "SystemSources primDiverged: data texts: 0";
    let (answer, given) = while_lent(
        mt_interp::held::Point::Allocation(42),
        "Array with: (ByteBuffer new: 42) with: (ByteBuffer new: 3)",
        ask,
        ("(data at: 2) at: 1 put: 9", "(data at: 2) at: 1 put: 0"),
        ask,
    );
    assert_eq!(answer, "#(#AccessSuspended 0)");
    assert_eq!(
        given,
        [vec![0; 42], vec![0; 3]],
        "what the host was given, once"
    );
}

/// §15.1, §15.3: an actor gets the arguments that were validated when they were sent. Their Array lies in a
/// shared region here, and between validation and message somebody else stores into it, has it on a loan, or
/// a collection moves it. The argument that is lent itself arrives, and its reader is refused.
#[cfg(debug_assertions)]
#[test]
fn an_actor_receives_the_arguments_that_were_validated() {
    let lent = |part: &str, body: &str| {
        format!(
            "part := {part}. \
             TaskScope run: [ :scope | \
                 scope \
                     fork: [ \
                         {body}. \
                         TranscriptStream basicNew primWrite: 'go1'. \
                         [ done at: 1 ] whileFalse: [ Processor yield ] ] \
                     under: (BorrowRequest exclusive: part). \
                 scope join ]"
        )
    };
    let store = "data at: 1 put: 9; at: 2 put: 9";
    let go = "TranscriptStream basicNew primWrite: 'go1'";
    for (beside, arrives) in [
        (format!("{store}. {go}"), "1 5"),
        (format!("RuntimeDiagnostics collectGarbage. {go}"), "1 5"),
        (
            lent("region control wholeRegionFootprint", store),
            "1 AccessSuspended",
        ),
        (
            lent(
                "region control registerSubregionContaining: { data }",
                store,
            ),
            "1 5",
        ),
        (
            lent(
                "region control registerSubregionContaining: { inner }",
                "inner at: 1 put: 9",
            ),
            "1 AccessSuspended",
        ),
    ] {
        let program = format!(
            "| region inner data actor done answer var part | \
             region := SharedRegion create. \
             inner := region allocateDuring: [ Array with: 5 ]. \
             data := region allocateDuring: [ Array with: 1 with: inner ]. \
             actor := (Actor spawn: ActorTestEcho with: (ActorSpec named: 'echo')) reference. \
             done := SharedStorage size: 1 initial: false. \
             answer := [ [ [ (actor request: #take:and: withArguments: data) value ] \
                 on: Error do: [ :e | e return: e class name asString ] ] \
                 ensure: [ done at: 1 put: true ] ] future. \
             Checkpoint await: #held1. \
             {beside}. \
             answer value"
        );
        let (arrived, _) = run_beside(vec![mt_interp::held::Point::Message], &program);
        assert_eq!(arrived, arrives, "{beside}");
    }
}

/// §27.6.1: where the heap refuses an allocation in the middle of a primitive, the process ends. The roots that
/// the primitive has left on its worker's stack go when its call ends, whatever it answers. Here they are the
/// selector and the arguments of a request to an actor, or what has been made for it so far.
#[cfg(debug_assertions)]
#[test]
fn a_process_that_a_refused_allocation_ends_leaves_no_roots_behind() {
    use mt_interp::held::Point;
    for made in 0..4 {
        let mut s = Session::open(1, None);
        let before = s.interp.roots_on_the_stack();
        s.interp
            .hold_processes(Some(Box::new(move |_, heap, _, point| {
                if point == Point::Message {
                    heap.inject_allocation_failure(mt_core::AllocationClass::Admission, made);
                }
                false
            })));
        let (run, _) = s.eval(
            "| actor | \
             actor := (Actor spawn: ActorTestEcho with: (ActorSpec named: 'echo')) reference. \
             actor request: #take:and: withArguments: { 1. 2 }",
        );
        assert!(matches!(run, Run::Error(_)), "{made} made before: {run:?}");
        assert_eq!(s.interp.roots_on_the_stack(), before, "{made} made before");
    }
}

/// §19.11.5, §19.11.6: where a part that an exception refers to can no longer be read halfway through its
/// description, that part alone is told of as one that could not be read from the start. The report's own
/// slots are refused, and it has its class name; or those of the Array that a collection keeps its
/// elements in, and it has no elements. The rest of the exception stays.
#[cfg(debug_assertions)]
#[test]
fn a_loan_that_begins_while_a_part_of_a_failure_is_described_leaves_out_that_part() {
    let describe = "(FailureDescription of: \
         (ProjectionFailureFixture new messageText: 'kept'; setReport: data; yourself))";
    let ask = format!(
        "| failure report | failure := {describe}. report := failure fieldAt: #report ifAbsent: [ nil ]. \
         {{ failure messageText. failure isTruncated. report className. report isUnreadable. \
            report fieldNames size. report isTruncated }} printString"
    );
    for (make, class) in [
        (
            "ProjectionReportFixture source: 'text' errors: (Array new: 29) tree: (Array new: 2)",
            "ProjectionReportFixture",
        ),
        (
            "OrderedCollection with: (Array new: 29) with: (Array new: 2)",
            "OrderedCollection",
        ),
        ("Array with: (Array new: 29) with: (Array new: 2)", "Array"),
    ] {
        let described = while_lent(
            mt_interp::held::Point::Allocation(29),
            make,
            &ask,
            ("data yourself", "data yourself"),
            &format!("({describe} fieldAt: #report ifAbsent: [ nil ]) isUnreadable"),
        );
        assert_eq!(
            described.0,
            format!("#('#(''kept'' false #{class} true 0 false)' false)")
        );
    }
}

/// §19.11.5: where the signaled exception itself can no longer be read halfway through its description,
/// that has its type tag, and no text, payload or cause, as if it could not have been read from the start.
#[cfg(debug_assertions)]
#[test]
fn a_loan_that_begins_while_an_exception_is_described_leaves_its_type_tag_alone() {
    let ask = format!(
        "| exception beside failure | \
         exception := (ProjectionPairFailureFixture \
             first: (OrderedCollection new addAll: (1 to: 29); yourself) second: 7) \
             messageText: 'text'; yourself. \
         beside := data. \
         Array new: {MOVES_AN_OBJECT}. \
         failure := FailureDescription of: exception. \
         {{ failure tag. failure isTyped. failure messageText. failure fields size. \
            failure causes size. failure isOmitted. beside size }} printString"
    );
    let described = while_lent(
        mt_interp::held::Point::Allocation(29),
        "Array new: 1",
        &ask,
        ("data yourself", "data yourself"),
        "0",
    );
    assert_eq!(
        described.0,
        "#('#(#ProjectionPairFailureFixture false nil 0 0 true 1)' 0)"
    );
}

/// §8.3, §4.15.4: the report of an unhandled exception goes to whoever runs the program, and shows a text
/// that nobody can change any more. Any other could be what a borrower has written into it: here one of a
/// region that is lent exclusively. The class is told alone then.
#[cfg(debug_assertions)]
#[test]
fn the_report_of_an_unhandled_exception_shows_a_completed_text_alone() {
    for (text, report) in [
        ("'a String'", "A future ended with Error: a String"),
        ("#aSymbol", "A future ended with Error: aSymbol"),
        ("nil", "A future ended with Error"),
        ("42", "A future ended with Error"),
        ("ByteBuffer new: 3", "A future ended with Error"),
        (
            "shared allocateDuring: [ ByteBuffer new: 3 ]",
            "A future ended with Error",
        ),
        ("#[ 97 98 99 ]", "A future ended with Error"),
        ("Array with: 'a String'", "A future ended with Error"),
    ] {
        let signal = format!(
            "| shared | shared := SharedRegion create. \
             [ Error new messageText: ({text}); signal ] future awaitOutcome. 'done'"
        );
        let (_, reports) = run_beside(vec![], &signal);
        assert_eq!(reports, [report.as_bytes()], "{text}");
    }

    let (_, reports) = while_lent(
        mt_interp::held::Point::Allocation(43),
        "ByteBuffer new: 6",
        "[ Array new: 43. Error new messageText: data; signal ] future awaitOutcome. 0",
        (
            "1 to: 6 do: [ :i | data at: i put: 87 ]",
            "1 to: 6 do: [ :i | data at: i put: 0 ]",
        ),
        "0",
    );
    assert_eq!(reports, [b"A future ended with Error"]);
}

/// The same for the exception itself: the default action has asked for it, and then the restart that was
/// offered with it is described, which allocates. A loan that begins there has the report leave out its text.
#[cfg(debug_assertions)]
#[test]
fn a_loan_that_begins_before_the_report_of_an_exception_leaves_out_its_text() {
    let ask = format!(
        "[ [ [ (ProjectionPairFailureFixture \
                 first: (OrderedCollection new addAll: (1 to: 29); yourself) second: 7) \
                 messageText: 'text'; signal ] \
             withRestart: #again offering: {{ #item -> #completedValue }} do: [ :item | item ] ] \
             on: Error \
             do: [ :exception | | beside | \
                 beside := data. \
                 Array new: {MOVES_AN_OBJECT}. \
                 exception pass. beside size ] ] future awaitOutcome. 0"
    );
    let (_, reports) = while_lent(
        mt_interp::held::Point::Allocation(29),
        "Array new: 1",
        &ask,
        ("data yourself", "data yourself"),
        "0",
    );
    assert_eq!(
        reports,
        [b"A future ended with ProjectionPairFailureFixture"]
    );
}

/// The report of a process that has settled, for a command that has shown none: it may still read its own.
#[test]
fn an_exception_of_a_settled_process_is_described_with_its_text() {
    let mut s = Session::open(1, None);
    let (run, pid) = s.eval("Error signal: 'text'");
    let Run::Terminated(Termination::Unhandled(failed)) = run else {
        panic!("{run:?}");
    };
    let (interp, heap) = (&s.interp, &s.heap);
    let report = (s.sched)
        .with_process(pid, |process| {
            interp.describe_exception(heap, process, failed.exception)
        })
        .expect("the process is there");
    assert_eq!(report.lines().next(), Some("Unhandled Error: text"));
}

/// §13.3, §4.15.4: what an init turn declares as its actor's environment is read once, with the turn's
/// authority. An Array that is lent exclusively declares nothing. Where a loan begins after the reading,
/// while the runtime makes its copy, what the borrower writes is no part of the declaration.
#[cfg(debug_assertions)]
#[test]
fn a_loan_leaves_an_actors_environment_as_it_was_declared() {
    use mt_interp::held::Point::Allocation;
    let pairs = "| pairs | pairs := Array new: 46 withAll: #spawners. \
         pairs at: 1 put: (SharedRegion create allocateDuring: [ DynamicBinding default: #default ]). \
         3 to: 45 by: 2 do: [ :i | pairs at: i put: (pairs at: 1) ]. pairs";
    let ask = "| binding actor | binding := data at: 1. \
         actor := binding value: #spawners during: [ \
             (Actor spawn: ActorTestEnvironment with: (ActorSpec build: [ :spec | \
                 spec name: 'environment'; arguments: data ])) reference ]. \
         { (actor request: #declared) value. (actor request: #valueOf: with: binding) value } printString";
    for (point, answer) in [
        (47, "#('#(#AccessSuspended #default)' 0)"),
        (46, "#('#(#declared #spawners)' 0)"),
    ] {
        let declared = while_lent(
            Allocation(point),
            pairs,
            ask,
            (
                "2 to: 46 by: 2 do: [ :i | data at: i put: #theBorrowers ]",
                "2 to: 46 by: 2 do: [ :i | data at: i put: #spawners ]",
            ),
            "0",
        );
        assert_eq!(declared.0, answer);
    }
}

/// ADR-018 C.8 (§4.13.4): the completion of a value under construction in a shared region stops the world,
/// and a loan that has begun in a stop just before refuses it.
#[cfg(debug_assertions)]
#[test]
fn a_loan_that_begins_before_a_completion_stops_the_world_refuses_it() {
    let completed = while_lent(
        mt_interp::held::Point::Stop,
        "Array new: 1",
        &format!(
            "| raw beside | \
             raw := Fraction basicNew setNumerator: 1 denominator: 3; yourself. \
             beside := data. \
             Array new: {MOVES_AN_OBJECT}. \
             raw complete. beside size"
        ),
        ("data at: 1 put: 9", "data at: 1 put: nil"),
        "0",
    );
    assert_eq!(completed.0, "#(#OwnershipError 0)");
}

/// A builder that grows is asked for again, and so is the buffer that it copies: where the append is
/// suspended, the builder has what it had.
#[cfg(debug_assertions)]
#[test]
fn a_loan_that_begins_while_a_builder_grows_suspends_the_append() {
    let appended = while_lent(
        mt_interp::held::Point::Allocation(3004),
        "StringBuilder new nextPutAll: 'abc'; yourself",
        "region allocateDuring: [ data nextPutAll: text ]. data size",
        (
            "data reset; nextPutAll: 'uvw'",
            "data reset; nextPutAll: 'abc'",
        ),
        "| before | before := data contents. \
         region allocateDuring: [ data nextPutAll: text ]. { before. data contents size }",
    );
    assert_eq!(appended.0, "#(#AccessSuspended #('abc' 3004))");
}

/// §4.14.5: processes that append to one builder of a shared region without coordination get no error for
/// it. Here another process fills the builder beyond the larger buffer while that is allocated, once or each
/// of many times that the append tries: it begins again until the text fits, and nothing is lost.
#[cfg(debug_assertions)]
#[test]
fn an_append_whose_builder_others_fill_meanwhile_begins_again_until_it_fits() {
    use mt_interp::held::Point::Allocation;
    for (rounds, append, len) in [
        (1, "nextPutAll: text", 20),
        (9, "nextPutAll: text", 20),
        (1, "nextPut: $a", 1),
        (9, "nextPut: $a", 1),
    ] {
        // The builder's first buffer is full, with 32 bytes; from then on the append asks for twice what it
        // needs beside what the others have filled.
        let filled = |round: u32| 600 * 3_usize.pow(round - 1);
        let mut points = vec![Allocation(64)];
        points.extend((1..rounds).map(|round| Allocation(2 * (filled(round) + len))));
        let program = format!(
            "| region data text answer var size | \
             region := SharedRegion create. \
             text := String new: 20 withAll: $a. \
             data := region allocateDuring: [ StringBuilder new ]. \
             data nextPutAll: (String new: 32 withAll: $b). \
             answer := [ [ region allocateDuring: [ data {append} ]. data size ] \
                 on: Error do: [ :e | e return: e messageText ] ] future. \
             size := 600. \
             1 to: {rounds} do: [ :round | \
                 Checkpoint await: ('held' , round printString) asSymbol. \
                 region allocateDuring: [ data nextPutAll: (String new: size - data size withAll: $b) ]. \
                 size := size * 3. \
                 TranscriptStream basicNew primWrite: 'go' , round printString ]. \
             size := answer value. \
             {{ size. data contents size. data contents last }} printString"
        );
        let (told, _) = run_beside(points, &program);
        let size = filled(rounds) + len;
        assert_eq!(
            told,
            format!("#({size} {size} $a)"),
            "{append}, {rounds} rounds"
        );
    }
}
