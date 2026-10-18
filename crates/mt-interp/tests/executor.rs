//! The reference executor over the kernel image built from `corpus/` (ADR-011 A.1, B, C.3):
//! futures that park and re-execute (`Resend`), settlement into the handle without allocation
//! (the debug guards of `mt_heap::guard` and `Interpreter::alloc` are armed in these tests),
//! the service wait through a fake host (the `wake_pending` race and the idle wait), the
//! deadlock report, cancellation delivered at a park, and seed replay. The image is built once
//! per test binary.

use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use mt_boot::{
    BootOptions, ValuesCompleter, build_image_bytes, compile_doit_into_image, open_image_bytes,
    plan_corpus,
};
use mt_core::{Oop, Pid, ServiceId};
use mt_heap::{Heap, HeapConfig, Roots};
use mt_interp::{
    CompileRequest, CompletionFailure, Executor, Host, HostError, Interpreter, PrimitiveRegistry,
    Run, Step, ValueSemantics,
};
use mt_process::Termination;
use mt_sched::{Mode, Scheduler, SlotState};
use mt_values::Values;

static IMAGE: OnceLock<Vec<u8>> = OnceLock::new();

/// The registry of the product: the kernel table then the facilities (ADR-011 C.4).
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

/// A host whose blocking services complete through a programmable table: `submit` hands out
/// ids and either wakes the scheduler at once (the `wake_pending` race) or from a thread after
/// a delay (the idle wait); `completion` answers once the completion is marked ready.
struct FakeHost {
    sched: Arc<Scheduler>,
    next: AtomicU64,
    ready: Arc<Mutex<Vec<u64>>>,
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
}

impl Session {
    fn open(seed: u64, delay: Option<Duration>) -> Session {
        Session::open_bytes(image_bytes(), seed, delay)
    }

    /// A session over `bytes`, with the image's actors restored (ADR-017 H).
    fn open_bytes(bytes: &[u8], seed: u64, delay: Option<Duration>) -> Session {
        let opened = open_image_bytes(bytes, HeapConfig::default().base).expect("the image opens");
        let persisted = opened.roots.clone();
        let heap = opened.heap;
        let values = Arc::new(opened.values);
        let sched = Arc::new(Scheduler::new(Mode::Reference { seed }).with_quantum(64));
        let mut interp = Interpreter::new(&heap);
        interp.set_registry(registry());
        mt_facilities::install(&mut interp);
        interp.set_scheduler(Arc::clone(&sched));
        interp.set_value_semantics(Box::new(Semantics(Arc::clone(&values))));
        let transcript = Arc::new(Mutex::new(String::new()));
        let submitted = Arc::new(Mutex::new(Vec::new()));
        let polls = Arc::new(Mutex::new(0));
        interp.set_host(Box::new(FakeHost {
            sched: Arc::clone(&sched),
            next: AtomicU64::new(0),
            ready: Arc::new(Mutex::new(Vec::new())),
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
            .expect("the session has actors");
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
            &roots,
        )
        .expect("the heap saves")
    }

    /// The `(state, regions, turns)` of actor `aid`.
    fn actor(&self, aid: u32) -> (mt_ledger::ActorState, Vec<u32>, u64) {
        self.interp
            .ledger
            .with_actor(mt_core::ActorId(aid), |r| {
                (r.state, r.regions.clone(), r.turns)
            })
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
        Run::Terminated(Termination::Unhandled(exception)) => {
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
        s.int("SystemClock sleepMillis: 5000. SystemClock sleepMillis: 0. 9"),
        9
    );
    assert!(
        started.elapsed() < Duration::from_secs(2),
        "a five-second sleep is instantaneous on the virtual clock"
    );
    assert!(s.sched.now() >= 5000);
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
    // Delivering the cancellation of a cancelled producer to an observer terminates the
    // observer as cancelled (§8.8).
    let (run, _) = s.eval(
        "| t f | t := Task execute: [ Checkpoint await: #nobodyComesEither ]. f := t observation. \
         3 timesRepeat: [ Processor yield ]. t cancel. [ f isPending ] whileTrue: [ Processor yield ]. f value",
    );
    assert_eq!(run, Run::Terminated(Termination::Cancelled));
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
fn diagnostics_answer_processes_and_ledger_counts() {
    let mut s = Session::open(1, None);
    assert_eq!(
        s.int("(RuntimeDiagnostics processes detect: [ :row | (row at: 4) == #running ]) at: 1"),
        1,
        "the running process is pid 1 (the first the scheduler handed out)"
    );
    assert_eq!(s.int("RuntimeDiagnostics ledgerCounts size"), 10);
    assert_eq!(s.int("(RuntimeDiagnostics ledgerCounts at: 1)"), 1);
    assert_eq!(
        s.int("Processor checkCancellation == Processor ifTrue: [ 1 ] ifFalse: [ 0 ]"),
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
    let far = std::time::Instant::now() + Duration::from_secs(60);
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
    let chains = mt_interp::actor_diagnostics::wait_chains(&s.interp.ledger, &s.sched, &s.heap);
    let cycle = chains
        .iter()
        .find(|c| c.edges.first().is_some_and(|e| e.pid == pid))
        .expect("the evaluating process heads a chain");
    assert!(cycle.cycle);
    assert_eq!(cycle.edges.len(), 3);
    assert!(cycle.edges.iter().all(|e| e.known));
}

/// ADR-017 H (slice A4.6): idle actors travel in the image. A session's idle actor and a
/// terminated one become persisted roots 1 and 2; the heap is saved and opened again, the restore
/// recreates the actor region under its saved tag with a fresh id beyond the retired ones, and the
/// restored actor runs later messages on its behaviour while the terminated one refuses them.
#[test]
fn idle_actors_travel_in_the_image() {
    let mut s = Session::open(1, None);
    assert_eq!(
        s.int(
            "| kept gone | kept := (Actor spawn: OrderedCollection with: (ActorSpec named: 'kept')) \
             reference. kept send: #add: with: 3. \
             gone := Actor spawn: OrderedCollection with: (ActorSpec named: 'gone'). gone close. \
             (kept request: #size) value"
        ),
        1
    );
    s.drain();
    let (_, kept_regions, _) = s.actor(0);
    let home = mt_authority::RegionId(kept_regions[0]);
    let saved_tag = s.interp.authority.root_tag(home);
    let saved_regions = s.interp.authority.region_count() as u32;
    let saved_next_tag = s.interp.authority.next_tag();
    assert_eq!(s.actor(1).0, mt_ledger::ActorState::Terminated);
    // No state cache on the references (the A4.7 review): the record is the only state.
    let nil = s.interp.nil();
    for aid in [0, 1] {
        let reference = s
            .interp
            .ledger
            .with_actor(mt_core::ActorId(aid), |r| r.reference)
            .unwrap();
        assert_eq!(
            s.heap
                .slot(reference, mt_core::layout::actor_reference::STATE),
            nil
        );
    }
    let bytes = s.save();

    let mut s = Session::open_bytes(&bytes, 1, None);
    assert_eq!(s.interp.ledger.actor_count(), 2);
    let (state, regions, turns) = s.actor(0);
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
        Some(mt_authority::Domain::Actor(0))
    );
    assert!(s.interp.authority.next_tag() >= saved_next_tag);
    let (gone_state, gone_regions, _) = s.actor(1);
    assert_eq!(gone_state, mt_ledger::ActorState::Terminated);
    assert!(gone_regions.is_empty());
    let kept = s
        .interp
        .ledger
        .with_actor(mt_core::ActorId(0), |r| r.reference)
        .unwrap();
    let gone = s
        .interp
        .ledger
        .with_actor(mt_core::ActorId(1), |r| r.reference)
        .unwrap();
    s.interp.pinned().extend([kept, gone]);
    let four = Oop::small_integer(4).unwrap();
    {
        let mut executor = Executor::new(&mut s.interp, &mut s.heap);
        assert_eq!(executor.send_to_actor(kept, "add:", &[four]), Ok(Ok(())));
        assert_eq!(
            executor.send_to_actor(gone, "add:", &[four]),
            Ok(Err(mt_interp::actors::Undelivered::Unavailable))
        );
    }
    s.drain();
    // The behaviour, an OrderedCollection { array. firstIndex. lastIndex }, holds 3 and 4.
    let behaviour = s
        .interp
        .ledger
        .with_actor(mt_core::ActorId(0), |r| r.behaviour)
        .unwrap();
    let index = |i| s.heap.slot(behaviour, i).small_integer_value().unwrap();
    assert_eq!(index(2) - index(1) + 1, 2);
    assert_eq!(s.actor(0).2, 1, "one turn since the open");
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
