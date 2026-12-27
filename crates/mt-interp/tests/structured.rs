//! Structured execution under the reference executor over the kernel image built from
//! `corpus/` (ADR-018 D.3, D.6, E, F; WS-F3): settlement of forks and invocations without
//! allocation (the debug guards of `mt_heap::guard` and `Interpreter::alloc` are armed in these
//! tests), a fatal owner settling its structured children before itself (D.6), the scope records
//! freed, and the whole under collector stress. The image is built once per test binary.

use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, OnceLock};

use mt_boot::{
    BootOptions, ValuesCompleter, build_image_bytes, compile_doit_into_image,
    compile_method_into_image, open_image_bytes, plan_corpus,
};
use mt_core::{AllocationClass, Oop, Pid};
use mt_heap::{Heap, HeapConfig, Roots};
use mt_interp::primitives::{PrimCall, PrimResult, PrimitiveEntry};
use mt_interp::{
    CompileRequest, CompletionFailure, Executor, Host, HostError, Interpreter, PrimitiveRegistry,
    Run, Step, ValueSemantics, VmError,
};
use mt_process::{Cancellation, Process};
use mt_sched::{Mode, Scheduler};
use mt_values::Values;

static IMAGE: OnceLock<Vec<u8>> = OnceLock::new();

fn registry() -> PrimitiveRegistry {
    PrimitiveRegistry::with(&[
        mt_interp::primitives::PRIMITIVES,
        mt_facilities::PRIMITIVES,
        FIXTURES,
    ])
}

/// The primitives of these tests alone.
const FIXTURES: &[PrimitiveEntry] = &[PrimitiveEntry::new(
    "testCancelThisForkAlone",
    mt_bytecode::EffectCategory::ProcessState,
    cancel_this_fork_alone,
)];

/// A cancellation request for the calling fork alone, which no protocol makes (§8.11.4 leaves it
/// optional): the fork polls a word of its own from here on, set already, and its scope's word
/// stays as it is.
fn cancel_this_fork_alone(
    _: &mut Interpreter,
    _: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Result<PrimResult, VmError> {
    process.cancel = Cancellation::sticky(Arc::new(AtomicBool::new(true)));
    Ok(PrimResult::Return(call.receiver(process)))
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

impl Session {
    fn open(seed: u64) -> Session {
        let opened =
            open_image_bytes(image_bytes(), HeapConfig::default().base).expect("the image opens");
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

    /// Compiles `source`, admits a process running it on `nil`, runs until it settles (or
    /// nothing can run) and answers the outcome with the pid.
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

    /// Compiles `source` as a method of `Array` and installs it under `selector`.
    fn install_in_array(&mut self, selector: &str, source: &str) {
        let (Run::Done(array), _) = self.eval("Array") else {
            panic!("the class Array");
        };
        let at = self.interp.pinned().len();
        self.interp.pinned().push(array);
        let effects = registry()
            .table()
            .into_iter()
            .map(|(name, effect)| (name.to_string(), effect))
            .collect();
        let install = format!("install: aMethod self addSelector: #{selector} withMethod: aMethod");
        for (source, of_class) in [(source, true), (install.as_str(), false)] {
            let class = self.interp.pinned()[at];
            let class = if of_class {
                class
            } else {
                self.interp.class_of(&self.heap, class).expect("its class")
            };
            let method = compile_method_into_image(
                &mut self.heap,
                &mut self.interp,
                &self.values,
                source,
                class,
                Some("fixtures"),
                &effects,
                false,
            )
            .unwrap_or_else(|e| panic!("{source}: {e}"));
            self.interp.pinned().push(method);
        }
        let (array, fresh, installer) = {
            let pinned = self.interp.pinned();
            (pinned[at], pinned[at + 1], pinned[at + 2])
        };
        self.interp.pinned().truncate(at);
        let process = self
            .interp
            .spawn(&mut self.heap, array, installer, &[fresh])
            .expect("spawn");
        let mut executor = Executor::new(&mut self.interp, &mut self.heap);
        let pid = executor.admit(process).expect("admitted");
        let run = executor.run_until(pid, Some(50_000_000), None);
        assert!(matches!(run, Run::Done(_)), "{selector}: {run:?}");
    }

    fn trace(&self) -> Vec<String> {
        self.sched.script_status().trace
    }
}

#[test]
fn scopes_settle_their_forks_into_scoped_results_without_allocating() {
    // Debug builds arm the NoAllocZone guard in `settle_child`, `settle_member` and
    // `cancel_scope` and the `settling` assertion of `Interpreter::alloc`: a settling
    // allocation would panic here.
    let mut s = Session::open(1);
    assert_eq!(
        s.int("TaskScope run: [ :scope | | a b | a := scope fork: [ 3 + 4 ]. b := scope fork: [ 30 + 5 ]. scope join. a value + b value ]"),
        42
    );
    assert_eq!(
        s.int("[ TaskScope run: [ :scope | scope fork: [ 1 / 0 ]. scope fork: [ 2 ]. scope join. 0 ] ] on: ScopeFailure do: [ :f | f return: f failures size * 10 + f positions first ]"),
        11,
        "one failure, the first fork's: positions are 1-based"
    );
    // `ledgerCounts`' element 13 counts the live scope records (ADR-018 J).
    assert_eq!(
        s.int("TaskScope run: [ :scope | RuntimeDiagnostics ledgerCounts at: 13 ]"),
        1
    );
    // Every record is freed: the forks' child records, the scope records.
    let counts = s.interp.ledger.counts();
    assert_eq!((counts.children, counts.scopes), (0, 0));
    assert_eq!(s.sched.live_count(), 0);
    // The tag credits of the forks were spent at their materialisation (the interim's eager
    // home regions) or handed back: none is held any more (ADR-018 D.2).
    assert_eq!(s.interp.authority.read().tag_budget().credits, 0);
}

#[test]
fn collections_settle_their_invocations_into_the_result_array() {
    let mut s = Session::open(2);
    assert_eq!(
        s.int("((1 to: 20) parallelCollect: [ :i | i * i ]) inject: 0 into: [ :a :b | a + b ]"),
        2870
    );
    assert_eq!(
        s.int("[ (1 to: 6) parallelCollect: [ :i | i = 4 ifTrue: [ 1 / 0 ]. i ] ] on: CollectionFailure do: [ :f | f return: f positions first ]"),
        4,
        "input 4 is position 4"
    );
    assert_eq!(
        s.int("(1 to: 33) parallelReduceFixed: [ :a :b | a + b ] initial: 0"),
        561
    );
    let counts = s.interp.ledger.counts();
    assert_eq!((counts.children, counts.scopes), (0, 0));
    assert_eq!(s.interp.authority.read().tag_budget().credits, 0);
}

#[test]
fn a_fatal_owner_settles_its_structured_children_first() {
    // ADR-018 D.6: the owner ends in `Step::Error` while its fork waits; its settlement cancels
    // the fork, waits until it settled — its cleanup ran — frees the scope record, and only
    // then settles the owner with the minimal `VmFault`.
    let mut s = Session::open(1);
    let (run, pid) = s.eval(
        "TaskScope run: [ :scope | \
            scope fork: [ [ Checkpoint await: #neverForTheFork ] ensure: [ Checkpoint reach: #forkCleanedUp ] ]. \
            Checkpoint await: #neverForTheOwner ]",
    );
    assert!(matches!(run, Run::Deadlock(_)), "{run:?}");
    assert_eq!(s.interp.ledger.counts().scopes, 1);
    let mut executor = Executor::new(&mut s.interp, &mut s.heap);
    let owner = executor
        .sched()
        .take(pid)
        .expect("the owner is parked in its slot");
    executor.settle(pid, owner, Step::Error(VmError::Layout("injected")));
    assert_eq!(
        executor.run_until(pid, Some(50_000_000), None),
        Run::Error(VmError::Layout("injected"))
    );
    assert!(
        s.trace().iter().any(|name| name == "forkCleanedUp"),
        "the fork was cancelled and its cleanup ran before the owner settled: {:?}",
        s.trace()
    );
    let counts = s.interp.ledger.counts();
    assert_eq!((counts.children, counts.scopes), (0, 0), "{counts:?}");
    assert_eq!(s.sched.live_count(), 0);
}

#[test]
fn a_join_contains_the_cancellation_of_a_scope_its_owner_cancelled_and_no_other() {
    // §8.8, §10.5: one fork is cancelled alone, so that its scope carries the condition without a
    // failure and without its owner's doing. The scope records Cancelled, and the join delivers
    // the cancellation to the owner, whose cleanup runs. The same scope cancelled by its owner
    // before it settles, the condition established already, records that, and the join returns.
    let mut s = Session::open(1);
    s.install_in_array(
        "cancelThisForkAlone",
        "cancelThisForkAlone <primitive: #testCancelThisForkAlone> ^ self primitiveFailed",
    );
    let owner = |cancel: &str| {
        format!(
            "| log task | \
             log := SharedStorage size: 4 initial: nil. \
             task := Task execute: [ TaskScope run: [ :scope | | fork | \
                 fork := scope fork: [ (Array new: 0) cancelThisForkAlone. [ true ] whileTrue: [ Processor yield ] ]. \
                 log at: 1 put: fork outcome isCancelled & scope isCancelled. \
                 {cancel} \
                 [ scope join. log at: 2 put: #joined ] ensure: [ log at: 3 put: scope recordedOutcome ] ] ]. \
             log at: 4 put: task observation awaitOutcome isCancelled. "
        )
    };
    let answers = "((log at: 1) == true and: [ (log at: 2) isNil and: [ (log at: 3) == #cancelled \
                    and: [ (log at: 4) == true ] ] ]) ifTrue: [ 1 ] ifFalse: [ 0 ]";
    assert_eq!(s.int(&(owner("") + answers)), 1, "delivered at the join");
    let answers = "((log at: 1) == true and: [ (log at: 2) == #joined and: [ (log at: 3) == #cancelledByOwner \
                    and: [ (log at: 4) == false ] ] ]) ifTrue: [ 1 ] ifFalse: [ 0 ]";
    assert_eq!(s.int(&(owner("scope cancel.") + answers)), 1, "contained");
    let counts = s.interp.ledger.counts();
    assert_eq!((counts.children, counts.scopes), (0, 0));
}

#[test]
fn a_failing_body_contains_the_cancellation_of_a_child_that_ended_before() {
    // §10.8, §10.5: a fork has been cancelled alone, by nobody whom the corpus knows, before the body
    // fails. The failure cancels the scope as its owner would, and that contains this cancellation
    // too: a join in a cleanup block returns, and what takes the failure's place arrives. Without the
    // failure the same scope delivers the cancellation (the test above).
    let mut s = Session::open(1);
    s.install_in_array(
        "cancelThisForkAlone",
        "cancelThisForkAlone <primitive: #testCancelThisForkAlone> ^ self primitiveFailed",
    );
    let body = |cleanup: &str| {
        format!(
            "TaskScope run: [ :scope | | fork | \
                 fork := scope fork: [ (Array new: 0) cancelThisForkAlone. [ true ] whileTrue: [ Processor yield ] ]. \
                 log at: 1 put: fork outcome isCancelled. \
                 [ ZeroDivide signal ] ensure: [ {cleanup} ] ]"
        )
    };
    let joining = body("scope join. log at: 2 put: scope recordedOutcome");
    let failure = "on: ScopeFailure do: [ :e | e return: e cause class name asSymbol ]";
    let restarting = body("[ Error signal ] on: Error do: [ :e | e invokeRestart: #outside ]");
    let completing = body("w return: #left");
    let signalling = body("ConformanceResumableSignal signal");
    for (program, answer, recorded) in [
        (
            format!("[ {joining} ] {failure}"),
            "ZeroDivide",
            "cancelledByOwner",
        ),
        (
            format!("[ {restarting} ] withRestart: #outside do: [ #left ]"),
            "left",
            "nothing",
        ),
        (
            format!("[ Warning signal ] on: Warning do: [ :w | {completing} ]"),
            "left",
            "nothing",
        ),
        (
            format!("ConformanceFailureExitTest returnBy: #direct from: [ {signalling} ]"),
            "returned",
            "nothing",
        ),
    ] {
        let source = format!(
            "| log outcome | log := SharedStorage size: 2 initial: #nothing. \
             outcome := [ {program} ] future awaitOutcome. \
             (outcome isSucceeded and: [ outcome value == #{answer} and: [ (log at: 1) == true \
                 and: [ (log at: 2) == #{recorded} ] ] ]) ifTrue: [ 1 ] ifFalse: [ 0 ]"
        );
        assert_eq!(s.int(&source), 1, "{program}");
    }
    let counts = s.interp.ledger.counts();
    assert_eq!((counts.children, counts.scopes), (0, 0));
}

#[test]
fn a_scopes_exit_keeps_what_it_delivers_across_a_collection() {
    // The exit makes the Symbols of the scope's last states, which allocates only where they are
    // new: each case is the first scope of its session, and no join made them before. What the
    // exit delivers — its fresh failure, or the value of a transfer through it — must survive a
    // collection there. The second case records unchanged behaviour: the last states of a scope
    // with a failed child, `exited` and `failed`, are Symbols of the image, so its exit makes none;
    // `successful`, the other two's, is new.
    for (source, answer) in [
        (
            "[ TaskScope run: [ :scope | 1 / 0 ] ] on: ScopeFailure do: [ :f | f return: f failures size + 7 ]",
            7,
        ),
        (
            "[ TaskScope run: [ :scope | scope fork: [ 1 / 0 ]. 0 ] ] on: ScopeFailure do: [ :f | f return: f failures size ]",
            1,
        ),
        (
            "([ TaskScope run: [ :scope | Warning signal. 0 ] ] on: Warning do: [ :w | w return: (Array new: 7) ]) size",
            7,
        ),
    ] {
        let mut s = Session::open(5);
        s.heap.set_gc_stress(true);
        assert_eq!(s.int(source), answer, "{source}");
    }
}

#[test]
fn a_turns_outcome_survives_its_end_under_collector_stress() {
    // A turn's end starts its actor's next turn and reports a failure, both of which allocate,
    // before the turn's outcome leaves its process (ADR-037 C.4): `Executor::local_settled` asserts
    // that the outcome's oop is still valid there. `copy` answers a new object of the turn's own.
    let mut s = Session::open(5);
    s.heap.set_gc_stress(true);
    assert_eq!(
        s.int(
            "| a | a := (Actor spawn: OrderedCollection) reference. a send: #add: with: 3. \
             a send: #copy. a send: #copy. a send: #at: with: 9. (a request: #size) value",
        ),
        1
    );
}

#[test]
fn a_super_sends_class_survives_a_primitive_that_collects_and_parks() {
    // A primitive that parks is issued again from a `Resend` frame (ADR-011 B.2), which holds the
    // class a super send looks its method up in. Here the primitive collects, then is held at its
    // checkpoint, while another process collects again.
    let mut s = Session::open(5);
    s.install_in_array(
        "superParallel",
        "superParallel ^ super privateParallel: [ :x | x + 1 ] kind: #collect plan: nil",
    );
    for every in [1, 2, 3, 5] {
        s.heap.set_gc_stress_every(every);
        assert_eq!(
            s.int(
                "| script t answer | script := ScheduleScript named: #superSend. \
                 script checkpoint: #collectionBeforeAdmission. script checkpoint: #collected. \
                 script order: #collected before: #collectionBeforeAdmission. script install. \
                 t := Task execute: [ | r | r := #(1 2 3) asArray superParallel. \
                 (r at: 1) * 100 + ((r at: 2) * 10) + (r at: 3) ]. \
                 20 timesRepeat: [ Processor yield ]. RuntimeDiagnostics collectGarbage. \
                 Checkpoint reach: #collected. answer := t value. script uninstall. answer",
            ),
            234,
            "a collection every {every} allocations"
        );
    }
}

#[test]
fn a_minimal_failure_carries_its_cause_across_a_collection() {
    // The full failure cannot be allocated after a collection moved its cause: the minimal one
    // takes its place (§27.6.10, row 7) and answers the same cause. Which allocation of the run
    // is the failure's depends on the image, so each fails in turn until the run is past them;
    // the runs that end otherwise are not this test's.
    const SOURCE: &str = "[ TaskScope run: [ :scope | 1 / 0 ] ] on: ScopeFailure do: [ :f | \
        f return: (f isTruncated ifTrue: [ 1000 ] ifFalse: [ 0 ]) + f cause messageText size ]";
    let mut s = Session::open(5);
    let full = s.int(SOURCE);
    assert!(full > 0 && full < 1000, "the full failure: {full}");
    let method = s.compile(SOURCE);
    s.interp.pinned().push(method);
    s.heap.set_gc_stress(true);
    let mut minimal = 0;
    for after in 0..400 {
        s.heap
            .inject_allocation_failure(AllocationClass::Application, after);
        let nil = s.interp.nil();
        let method = *s.interp.pinned().last().expect("pinned above");
        let Ok(process) = s.interp.spawn(&mut s.heap, nil, method, &[]) else {
            continue;
        };
        let mut executor = Executor::new(&mut s.interp, &mut s.heap);
        let pid = executor.admit(process).expect("admitted");
        if let Run::Done(v) = executor.run_until(pid, Some(50_000_000), None)
            && let Some(answer) = v.small_integer_value()
        {
            assert!(
                answer == full || answer == 1000 + full,
                "failing allocation {after}: {answer}"
            );
            if answer > 1000 {
                minimal += 1;
            } else if minimal > 0 {
                break;
            }
        }
    }
    assert!(minimal > 0, "no allocation of the full failure was met");
}

#[test]
fn structured_operations_survive_collector_stress() {
    let mut s = Session::open(5);
    s.heap.set_gc_stress(true);
    assert_eq!(
        s.int("TaskScope run: [ :scope | | r | r := scope forkAll: { [ 1 ]. [ 2 ]. [ 3 ] }. scope join. (r collect: [ :each | each value ]) inject: 0 into: [ :a :b | a + b ] ]"),
        6
    );
    assert_eq!(
        s.int("((1 to: 5) parallelCollect: [ :i | i + 1 ]) inject: 0 into: [ :a :b | a + b ]"),
        20
    );
    assert_eq!(
        s.int("[ TaskScope run: [ :scope | scope fork: [ 1 / 0 ]. scope join ] ] on: ScopeFailure do: [ :f | f return: f failures size ]"),
        1
    );
    assert_eq!(
        s.int("(1 to: 6) inject: 1 into: [ :a :b | a * 2 + b ]"),
        184, // ((((((1·2 + 1)·2 + 2)·2 + 3)·2 + 4)·2 + 5)·2 + 6: the fold is sequential (§12.2)
    );
}

#[test]
fn an_accepted_child_that_cannot_start_settles() {
    // §27.6.7: the heap refuses one allocation after the other of a child's creation. Where the child was
    // accepted before, its creation answers and the child fails: it never keeps its record without an
    // outcome. Before the acceptance, and in the program's own code, the refusal ends the program, which
    // is not this test's.
    for body in [
        "[ 7 ] future value",
        "(Task execute: [ 7 ]) value",
        "TaskScope run: [ :scope | (scope fork: [ 7 ]) value ]",
        "((1 to: 1) parallelCollect: [ :i | i + 6 ]) at: 1",
    ] {
        let source = format!("[ {body} ] on: Error do: [ :e | e return: 1 ]");
        let mut s = Session::open(5);
        assert_eq!(s.int(&source), 7);
        let method = s.compile(&source);
        s.interp.pinned().push(method);
        let (mut failed, mut completed) = (0, 0);
        for after in 0..60 {
            let nil = s.interp.nil();
            let method = *s.interp.pinned().last().expect("pinned above");
            let process = s
                .interp
                .spawn(&mut s.heap, nil, method, &[])
                .expect("spawn");
            s.heap
                .inject_allocation_failure(AllocationClass::Application, after);
            let mut executor = Executor::new(&mut s.interp, &mut s.heap);
            let pid = executor.admit(process).expect("admitted");
            if let Run::Done(v) = executor.run_until(pid, Some(50_000_000), None) {
                match v.small_integer_value() {
                    Some(1) => failed += 1,
                    Some(7) => completed += 1,
                    other => panic!("{body}, failing allocation {after}: {other:?}"),
                }
            }
            // Whatever still runs ends, with no failure pending.
            s.heap
                .inject_allocation_failure(AllocationClass::Settlement, u64::MAX);
            assert_eq!(s.int("20 timesRepeat: [ Processor yield ]. 3"), 3);
            let counts = s.interp.ledger.counts();
            assert_eq!(
                (counts.children, counts.scopes),
                (0, 0),
                "{body}, failing allocation {after}: an accepted child without an outcome"
            );
        }
        assert!(failed > 0 && completed > 0, "{body}: {failed} {completed}");
    }
}
