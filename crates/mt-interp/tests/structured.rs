//! Structured execution under the reference executor over the kernel image built from
//! `corpus/` (ADR-018 D.3, D.6, E, F; WS-F3): settlement of forks and invocations without
//! allocation (the debug guards of `mt_heap::guard` and `Interpreter::alloc` are armed in these
//! tests), a fatal owner settling its structured children before itself (D.6), the scope records
//! freed, and the whole under collector stress. The image is built once per test binary.

use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock};

use mt_boot::{
    BootOptions, ValuesCompleter, build_image_bytes, compile_doit_into_image, open_image_bytes,
    plan_corpus,
};
use mt_core::{Oop, Pid};
use mt_heap::{Heap, HeapConfig, Roots};
use mt_interp::{
    CompileRequest, CompletionFailure, Executor, Host, HostError, Interpreter, PrimitiveRegistry,
    Run, Step, ValueSemantics, VmError,
};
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
