//! The ledger-dependent facilities over the kernel image built from `corpus/` (ADR-011 C.3,
//! C.4, F; M2 round 2): failure publication through the encoder at settlement and its typed and
//! descriptive delivery, the cancelled outcome's description, `awaitOutcome`, the cancellation
//! capability, and the endpoint state machine — escrow publication, claim, abandonment, managed
//! discard, recipient termination — observed where SUnit cannot look: the authority domain of
//! the unit's region and the ledger's record counts. Debug builds arm the no-allocation guards
//! of settlement (`mt_heap::guard`, `Interpreter::alloc`), so every settlement these tests
//! drive proves §27.6.8. The image is built once per test binary.

use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;
use std::sync::{Arc, OnceLock};

use mt_authority::Domain;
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

struct Semantics(Rc<RefCell<Values>>);

impl ValueSemantics for Semantics {
    fn semantic_equal(&self, heap: &Heap, a: Oop, b: Oop) -> bool {
        self.0.borrow().semantic_equal(heap, a, b)
    }

    fn semantic_hash(&self, heap: &Heap, value: Oop) -> u32 {
        self.0.borrow().semantic_hash(heap, value)
    }

    fn complete(&self, heap: &mut Heap, value: Oop) -> Result<(), CompletionFailure> {
        self.0
            .borrow()
            .complete(heap, value)
            .map_err(|_| CompletionFailure::Invalid)
    }

    fn complete_bytes(&self, heap: &mut Heap, value: Oop) -> Result<(), CompletionFailure> {
        self.0
            .borrow()
            .complete_bytes(heap, value)
            .map_err(|_| CompletionFailure::Invalid)
    }
}

struct Session {
    heap: Heap,
    interp: Interpreter,
    values: Rc<RefCell<Values>>,
    sched: Arc<Scheduler>,
}

impl Session {
    fn open(seed: u64) -> Session {
        let opened =
            open_image_bytes(image_bytes(), HeapConfig::default().base).expect("the image opens");
        let heap = opened.heap;
        let values = Rc::new(RefCell::new(opened.values));
        let sched = Arc::new(Scheduler::new(Mode::Reference { seed }).with_quantum(64));
        let mut interp = Interpreter::new(&heap);
        interp.set_registry(registry());
        mt_facilities::install(&mut interp);
        interp.set_scheduler(Arc::clone(&sched));
        interp.set_value_semantics(Box::new(Semantics(Rc::clone(&values))));
        Session {
            heap,
            interp,
            values,
            sched,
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

    /// Compiles `source`, admits a process running it on `nil`, runs the executor until it
    /// settles and answers the outcome.
    fn eval(&mut self, source: &str) -> Run {
        let method = self.compile(source);
        let nil = self.interp.nil();
        let process = self
            .interp
            .spawn(&mut self.heap, nil, method, &[])
            .expect("spawn");
        let mut executor = Executor::new(&mut self.interp, &mut self.heap);
        let pid = executor.admit(process).expect("admitted");
        executor.run_until(pid, Some(50_000_000), None)
    }

    fn int(&mut self, source: &str) -> i64 {
        match self.eval(source) {
            Run::Done(v) => v
                .small_integer_value()
                .unwrap_or_else(|| panic!("{source}: not a SmallInteger: {v:?}")),
            other => panic!("{source}: {other:?}"),
        }
    }

    /// The class name of the unhandled exception `source` ends with.
    fn unhandled(&mut self, source: &str) -> (String, Oop) {
        match self.eval(source) {
            Run::Terminated(Termination::Unhandled(exception)) => {
                (self.interp.class_name_of(&self.heap, exception), exception)
            }
            other => panic!("{source}: {other:?}"),
        }
    }

    fn trace(&self) -> Vec<String> {
        self.sched.script_status().trace
    }

    fn domains(&self) -> Vec<Domain> {
        (0..self.interp.authority.region_count() as u32)
            .filter_map(|id| self.interp.authority.region(mt_authority::RegionId(id)))
            .map(|r| r.domain)
            .collect()
    }

    fn discarded_regions(&self) -> usize {
        self.domains()
            .iter()
            .filter(|d| **d == Domain::Discarded)
            .count()
    }

    fn escrowed_regions(&self) -> usize {
        self.domains()
            .iter()
            .filter(|d| **d == Domain::Escrow)
            .count()
    }
}

const TRANSFER_BLOCK: &str = "[ | region unit | region := OwnedRegion create. unit := TransferUnit define: region. TransferResult root: 1 unit: unit ]";

#[test]
fn a_published_failure_is_a_description_delivered_typed_or_wrapped() {
    // F.2 at settlement (allocation-free settlement proper under the debug guards), F.3 at
    // observation: a typed schema reconstructs, a descriptive one wraps (F-34.3-182).
    let mut s = Session::open(1);
    let (class, exception) = s.unhandled("[ ZeroDivide signal: 'by zero' ] future value");
    assert_eq!(class, "ZeroDivide");
    assert!(s.interp.is_non_resumable(exception), "F-34.3-185");
    // The description is the same identity on every observation; `exception` answers a fresh
    // reconstruction each time without signalling.
    assert_eq!(
        s.int(
            "| f a b | f := [ Error signal: 'x' ] future. a := f awaitOutcome. b := f awaitOutcome. \
             (a failureDescription == b failureDescription and: [ a ~~ b and: [ f exception ~~ f exception and: [ f exception class == Error ] ] ]) ifTrue: [ 1 ] ifFalse: [ 0 ]"
        ),
        1
    );
    // Exception's own schema is descriptive: delivered as IndependentFailure carrying it.
    assert_eq!(
        s.int(
            "| f | f := [ (Exception new messageText: 'plain') signal; yourself. Error signal: 'then' ] future. \
             [ f value. 0 ] on: Error do: [ :e | e return: (e messageText = 'then' ifTrue: [ 2 ] ifFalse: [ 3 ]) ]"
        ),
        2
    );
    assert_eq!(s.interp.ledger.counts().children, 0);
}

#[test]
fn a_cancelled_child_publishes_a_cancellation_description() {
    let mut s = Session::open(2);
    assert_eq!(
        s.int(
            "| t f o | t := Task execute: [ Checkpoint await: #nobody ]. f := t observation. \
             3 timesRepeat: [ Processor yield ]. t cancel. o := f awaitOutcome. \
             (o isCancelled and: [ o cancellationDescription reason isNil and: [ o cancellationDescription origin > 0 ] ]) ifTrue: [ 1 ] ifFalse: [ 0 ]"
        ),
        1
    );
    // Observing the same future as control delivers the cancellation (§8.8).
    let run = s.eval(
        "| t f | t := Task execute: [ Checkpoint await: #nobodyEither ]. f := t observation. \
         3 timesRepeat: [ Processor yield ]. t cancellation request. f awaitOutcome. f value",
    );
    assert_eq!(run, Run::Terminated(Termination::Cancelled));
}

#[test]
fn escrow_publication_claim_and_abandonment_move_the_region_between_domains() {
    let mut s = Session::open(3);
    let before = s.discarded_regions();
    // Publication puts the unit's region into escrow; the claim moves it to the recipient.
    assert_eq!(
        s.int(&format!(
            "| r | r := TransferReceiver new. {TRANSFER_BLOCK} futureTransferTo: r. r claim"
        )),
        1
    );
    assert_eq!(
        s.escrowed_regions(),
        0,
        "nothing stays in escrow after a claim"
    );
    assert_eq!(s.discarded_regions(), before);
    assert_eq!(
        s.interp.ledger.counts().endpoints,
        0,
        "the record is freed at the claim"
    );
    // Abandoning a ready result discards the region.
    assert_eq!(
        s.int(&format!(
            "| r | r := TransferReceiver new. {TRANSFER_BLOCK} futureTransferTo: r. \
             [ r isPending ] whileTrue: [ Processor yield ]. r abandon. r isAbandoned ifTrue: [ 1 ] ifFalse: [ 0 ]"
        )),
        1
    );
    assert_eq!(s.discarded_regions(), before + 1);
    assert_eq!(s.interp.ledger.counts().discarded_units, 1);
    assert_eq!(s.interp.ledger.counts().endpoints, 0);
    // The settlement checkpoints and the claim checkpoints are in the trace.
    let trace = s.trace();
    for name in ["escrowPublishBeforeAcceptance", "escrowPublished"] {
        assert!(trace.iter().any(|n| n == name), "{name} in {trace:?}");
    }
}

#[test]
fn recipient_termination_abandons_and_discards() {
    // §4.20.4: a child that is the recipient of a ready result terminates; its endpoint is
    // abandoned and the unit discarded during its settlement, without allocating.
    let mut s = Session::open(4);
    let before = s.discarded_regions();
    assert_eq!(
        s.int(&format!(
            "| h | h := [ | r | r := TransferReceiver new. {TRANSFER_BLOCK} futureTransferTo: r. \
             [ r isPending ] whileTrue: [ Processor yield ]. r ] future. \
             h value isAbandoned ifTrue: [ 1 ] ifFalse: [ 0 ]"
        )),
        1
    );
    assert_eq!(s.discarded_regions(), before + 1);
    assert_eq!(s.escrowed_regions(), 0);
    assert_eq!(s.interp.ledger.counts().endpoints, 0);
    // A pending endpoint of a terminated recipient keeps its record while the producer lives
    // (§4.20.4: the late offer must find Abandoned), then the offer is discarded.
    assert_eq!(
        s.int(&format!(
            "| h | h := [ | r | r := TransferReceiver new. \
             [ Checkpoint await: #producerMayGo. {TRANSFER_BLOCK} value ] futureTransferTo: r. r ] future. \
             h value isAbandoned ifTrue: [ 1 ] ifFalse: [ 0 ]"
        )),
        1
    );
    assert_eq!(
        s.interp.ledger.counts().endpoints,
        1,
        "kept for the late offer"
    );
    // Releasing the producer: it publishes to the abandoned endpoint, its unit is discarded
    // and the record freed once it has settled (the yields give it its quanta).
    assert_eq!(
        s.int(
            "Checkpoint reach: #producerMayGo. \
             [ (RuntimeDiagnostics ledgerCounts at: 3) > 0 ] whileTrue: [ Processor yield ]. \
             RuntimeDiagnostics ledgerCounts at: 3"
        ),
        0,
        "the producer settled: its offer went to discard and the record is freed"
    );
    assert_eq!(s.discarded_regions(), before + 2);
}

#[test]
fn the_encoder_fallback_leaves_a_minimal_record_the_observer_materialises() {
    // Without an installed encoder (a bare interpreter) settlement publishes the class object
    // stand-in; with it, the description. Both are allocation-free at settlement proper.
    let mut s = Session::open(5);
    let shape = s.int(
        "| f d | f := [ Error signal: 'm' ] future. d := f awaitOutcome failureDescription. \
         (d class == FailureDescription and: [ d isTyped and: [ d messageText = 'm' ] ]) ifTrue: [ 1 ] ifFalse: [ 0 ]",
    );
    assert_eq!(shape, 1);
}
