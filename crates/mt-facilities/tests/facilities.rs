//! The ledger-dependent facilities over the kernel image built from `corpus/` (ADR-011 C.3,
//! C.4, F; M2 round 2): failure publication through the encoder at settlement and its typed and
//! descriptive delivery, the cancelled outcome's description, `awaitOutcome`, the cancellation
//! capability, and the endpoint state machine — escrow publication, claim, abandonment, managed
//! discard, recipient termination — observed where SUnit cannot look: the authority domain of
//! the unit's region and the ledger's record counts. Debug builds arm the no-allocation guards
//! of settlement (`mt_heap::guard`, `Interpreter::alloc`), so every settlement these tests
//! drive proves §27.6.8. The image is built once per test binary.

use std::path::Path;
use std::sync::{Arc, OnceLock};

use mt_authority::Domain;
use mt_boot::{
    BootOptions, ValuesCompleter, build_image_bytes, compile_doit_into_image, open_image_bytes,
    plan_corpus,
};
use mt_core::Oop;
use mt_heap::{Heap, HeapConfig};
use mt_interp::{
    CompletionFailure, Executor, Interpreter, PrimitiveRegistry, Run, Step, ValueSemantics, VmError,
};
use mt_process::{FrameKind, NativeKind, Termination, WaitReason};
use mt_sched::{Mode, Parked, Scheduler, SlotState};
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
            Run::Terminated(Termination::Unhandled(mt_process::Failed { exception, .. })) => {
                (self.interp.class_name_of(&self.heap, exception), exception)
            }
            other => panic!("{source}: {other:?}"),
        }
    }

    fn trace(&self) -> Vec<String> {
        self.sched.script_status().trace
    }

    fn domains(&self) -> Vec<Domain> {
        (0..self.interp.authority.next_region_id())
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

/// A scope whose body fails with a restart on offer: the length of the text that the offer's summary has.
const FAILING_BODY: &str = "[ TaskScope run: [ :scope | \
     [ Error signal: 'four' ] withRestart: #skip offering: #() do: [ nil ] ] ] \
         on: ScopeFailure \
         do: [ :e | e return: (e cause lapsedOffer ifNil: [ 0 ] ifNotNil: [ :offer | offer summary messageText size ]) ]";

#[test]
fn a_shortage_at_the_exit_of_a_scope_costs_the_description_of_its_bodys_failure() {
    // §27.6.4, §27.6.10: the scope failure is delivered whatever cannot be allocated, and says what is lost.
    let mut s = Session::open(53);
    assert_eq!(s.int(FAILING_BODY), 4);
    every_shortage(&mut s);
    // 1: the description is there with its offer; 2: with the mark of an omitted offer; 3: lost, and the
    // failure says so. Nothing is missing without a word.
    let told = "[ TaskScope run: [ :scope | \
        [ Error signal: 'four' ] withRestart: #skip offering: #() do: [ nil ] ]. 0 ] \
            on: ScopeFailure \
            do: [ :e | | body | \
                body := e bodyFailure. \
                e return: (e isBodyFailureOmitted \
                    ifTrue: [ 3 ] \
                    ifFalse: [ body lapsedOffer notNil \
                        ifTrue: [ 1 ] \
                        ifFalse: [ body isOfferOmitted ifTrue: [ 2 ] ifFalse: [ -1 ] ] ]) ]";
    let mut seen = std::collections::BTreeMap::new();
    for k in 0..200 {
        s.heap
            .inject_allocation_failure(mt_core::AllocationClass::Reporting, k);
        *seen.entry(s.int(told)).or_insert(0) += 1;
    }
    assert!(
        !seen.contains_key(&-1) && [1, 2, 3].iter().all(|answer| seen.contains_key(answer)),
        "{seen:?}"
    );
}

/// The body of a scope fails while the k-th Reporting allocation does, for every k until none is left:
/// the scope failure is handled each time.
fn every_shortage(s: &mut Session) {
    for k in 0..200 {
        s.heap
            .inject_allocation_failure(mt_core::AllocationClass::Reporting, k);
        let told = s.int(FAILING_BODY);
        assert!(told == 4 || told == 0, "allocation {k}: {told}");
    }
}

const TRANSFER_BLOCK: &str = "[ | region unit | region := OwnedRegion create. unit := TransferUnit define: region. TransferResult root: 1 unit: unit ]";

#[test]
fn a_reconstruction_is_recorded_while_it_lives() {
    // ADR-011 F.3, the record held weakly since WS-F3.6: what makes a reconstructed exception
    // non-resumable (F-34.3-185) lasts as long as the exception — across a collection while it is
    // referenced, dropped at the first collection after it became garbage —, so a long run keeps
    // no reconstruction nobody references (a root holding every one was the M4 soak's growth).
    let mut s = Session::open(1);
    let before = s.interp.non_resumable_count();
    assert_eq!(
        s.int(
            "| d r | d := FailureDescription of: (ConformanceResumableFailure new messageText: 'r'; yourself). \
             1 to: 40 do: [ :i | d reconstruct ]. \
             r := d reconstruct. \
             RuntimeDiagnostics collectGarbage. \
             [ [ r signal ] on: ConformanceResumableFailure do: [ :e | e resume: 7 ]. 0 ] \
                on: ProtectedSemanticsError do: [ :e | e return: 1 ]"
        ),
        1,
        "a referenced reconstruction stays non-resumable across a collection"
    );
    let recorded = s.interp.non_resumable_count();
    assert!(
        recorded >= 1,
        "the last reconstruction is recorded until a collection"
    );
    assert!(
        recorded <= before + 1,
        "the forty unreferenced reconstructions left at the collection"
    );
    assert_eq!(s.int("RuntimeDiagnostics collectGarbage. 0"), 0);
    assert!(s.interp.non_resumable_count() <= before);
}

#[test]
#[cfg(debug_assertions)]
fn a_signal_costs_the_same_however_many_reconstructions_there_are() {
    // §5.5.5: every signal asks whether its exception was reconstructed. ADR-019 L.5: that takes no
    // lock and looks at a few places of the table, however many reconstructions are kept or have been
    // dropped since the last collection. Counted, not timed.
    const SIGNALS: u64 = 1000;
    let work_of = |kept: usize, dropped: usize| {
        let mut s = Session::open(1);
        let made = s.eval(&format!(
            "| d keep | d := FailureDescription of: (ConformanceResumableFailure new messageText: 'r'; yourself). \
             keep := Array new: {kept}. \
             1 to: {kept} do: [ :i | keep at: i put: d reconstruct ]. \
             1 to: {dropped} do: [ :i | d reconstruct ]. \
             keep"
        ));
        let Run::Done(keep) = made else {
            panic!("{made:?}")
        };
        s.interp.pinned().push(keep);
        assert!(s.interp.non_resumable_count() >= kept);
        mt_interp::non_resumable::take_work();
        assert_eq!(
            s.int(
                "| var sum | sum := 0. \
                 1 to: 1000 do: [ :i | sum := sum + ([ Error signal ] on: Error do: [ :e | e return: 1 ]) ]. \
                 sum"
            ),
            SIGNALS as i64
        );
        mt_interp::non_resumable::take_work()
    };
    let none = work_of(0, 0);
    assert_eq!(none.questions, SIGNALS, "one question for each signal");
    assert_eq!((none.places, none.locks), (0, 0), "nothing to look at");
    for (kept, dropped) in [(1000, 0), (10_000, 0), (0, 100_000), (1000, 100_000)] {
        let work = work_of(kept, dropped);
        assert_eq!((work.questions, work.locks), (SIGNALS, 0));
        assert!(
            work.places < 4 * SIGNALS,
            "{kept} kept, {dropped} dropped: {work:?}"
        );
    }
}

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
fn a_packed_outcome_keeps_its_48_bit_origin_in_the_handles_origin_slot() {
    // ADR-018 A.1 (slice M4.0): the packed minimal record keeps category, reason and flags in 24
    // bits; settlement writes the origin — a pid beyond 32 bits here — into the handle's ORIGIN
    // slot with the outcome, and the first observation materialises the description with it.
    // The observation runs under GC stress: `awaitOutcome` (§9.8) must not keep the state Symbol
    // it read before the materialisation allocates (a stale reference fixed in slice M4.0).
    use mt_core::layout::future_object;
    use mt_ledger::{MinimalFailure, Reason, Settled, flags};
    let mut s = Session::open(5);
    // Resolves the Symbols settlement writes (`ensure_outcome_symbols` runs at admission).
    assert_eq!(s.int("3 + 4"), 7);
    let origin = mt_core::Pid((1 << 40) + 3);
    let minimal =
        MinimalFailure::new(Reason::EncodingExhaustion, origin.0).with_flag(flags::DETAIL_OMITTED);
    let cancelled = Oop::small_integer(minimal.with_flag(flags::CANCEL_INCORPORATED).pack())
        .expect("a packed record is a SmallInteger");
    for (settled, source) in [
        (
            Settled::Failed(Oop::NULL, minimal),
            "self awaitOutcome failureDescription origin",
        ),
        (
            Settled::Cancelled(cancelled),
            "self awaitOutcome cancellationDescription origin",
        ),
    ] {
        let handle = s
            .interp
            .new_future_handle(&mut s.heap, &mut [], false)
            .expect("a Future");
        s.interp
            .publish_outcome(&mut s.heap, handle, &settled, origin);
        assert_eq!(
            s.heap.slot(handle, future_object::ORIGIN),
            Oop::small_integer(origin.as_small()).unwrap(),
            "the ORIGIN slot beside the packed outcome"
        );
        assert_eq!(
            s.heap
                .slot(handle, future_object::OUTCOME)
                .small_integer_value()
                .map(|v| v >> 24),
            Some(0),
            "24 packed bits"
        );
        // The doit observes the handle as its receiver; compiling it may move the handle.
        s.interp.pinned().push(handle);
        let method = s.compile(source);
        let handle = s.interp.pinned().pop().expect("pinned above");
        let process = s
            .interp
            .spawn(&mut s.heap, handle, method, &[])
            .expect("spawn");
        s.heap.set_gc_stress(true);
        let mut executor = Executor::new(&mut s.interp, &mut s.heap);
        let pid = executor.admit(process).expect("admitted");
        let run = executor.run_until(pid, Some(1_000_000), None);
        drop(executor);
        s.heap.set_gc_stress(false);
        assert_eq!(
            run,
            Run::Done(Oop::small_integer(origin.as_small()).unwrap()),
            "{source}"
        );
    }
}

#[test]
fn the_allocation_path_dispatches_on_the_current_selection() {
    // ADR-018 A.7 (slice M4.0): the default domain goes to the home_tag hook, an explicit region
    // and an allocation lease to their branches; the interim bodies keep M3's tags and never
    // fail, and the return_all stub returns nothing.
    use mt_authority::{Selection, SubdivisionId};
    let mut s = Session::open(6);
    let mut process = s.interp.new_process(&mut s.heap).expect("a process");
    let home = process.authority.home_tag();
    assert_eq!(s.interp.alloc_tag(&s.heap, &mut process), Ok(home));
    assert_eq!(s.interp.home_tag(&mut process), Ok(home));
    let region = s
        .interp
        .authority
        .create_region(Domain::Process(process.pid));
    let sub = SubdivisionId(s.interp.authority.root_tag(region).0);
    process
        .authority
        .push_selection(Selection::region(region, sub));
    assert_eq!(s.interp.alloc_tag(&s.heap, &mut process), Ok(sub.tag()));
    process.authority.push_selection(Selection {
        lease: Some(mt_core::LeaseIdx::new(0, 0)),
        ..Selection::region(region, sub)
    });
    assert_eq!(
        s.interp.alloc_tag(&s.heap, &mut process),
        Ok(sub.tag()),
        "the lease branch answers the selection's tag until WS-A8"
    );
    process.authority.restore_selection_depth(0);
    assert_eq!(s.interp.alloc_tag(&s.heap, &mut process), Ok(home));
    assert_eq!(
        s.interp
            .return_all(mt_ledger::Holder::Child(mt_core::ChildIdx::new(0, 0))),
        0
    );
}

#[test]
fn a_selected_region_admits_allocations_while_it_is_held_unsealed_and_not_lent() {
    // §4.12.2, §4.17.1 (slice WS-RG): the one place of decision, asked by the tag and by the
    // target of an instance alike. A seal, a hand-over and a grant over the whole region refuse,
    // and not being held goes before being sealed. A value's construction storage goes into the
    // region while it accepts, and takes the home region's tag where it refuses; an exception and
    // the runtime's own objects always take the home region's (§4.14.5).
    use mt_authority::{
        AccessFault, Coverage, Delegation, GrantRequest, Principal, Selection, SubdivisionId,
    };
    use mt_core::layout::well_known_classes as w;
    use mt_interp::AllocFault;
    use mt_ledger::{GrantClass, LeaseKind};
    let mut s = Session::open(6);
    let mut process = s.interp.new_process(&mut s.heap).expect("a process");
    let home = process.authority.home_tag();
    let tables = s.interp.authority.clone();
    let mine = Domain::Process(process.pid);
    let region = tables.create_region(mine);
    let sub = SubdivisionId(tables.root_tag(region).0);
    let selection = Selection::region(region, sub);
    process.authority.push_selection(selection);
    let class = |position: usize| {
        let index = s.interp.require_class(position).expect("well known");
        s.interp.class_object(&s.heap, index).expect("its object")
    };
    let array = class(w::ARRAY);
    let exception = class(w::OWNERSHIP_ERROR);
    let value = class(w::FRACTION);
    let ask = |process: &mut mt_process::Process, want: Result<mt_core::Tag, AllocFault>| {
        assert_eq!(s.interp.alloc_tag(&s.heap, process), want);
        assert_eq!(s.interp.alloc_target(&s.heap, process).map(|t| t.tag), want);
        let instance = s.interp.instance_target(&s.heap, process, array);
        assert_eq!(instance.map(|t| t.tag), want);
        let instance = s.interp.instance_target(&s.heap, process, value);
        assert_eq!(instance.map(|t| t.tag), Ok(want.unwrap_or(home)));
        let instance = s.interp.instance_target(&s.heap, process, exception);
        assert_eq!(instance.map(|t| t.tag), Ok(home));
        assert_eq!(s.interp.runtime_tag(process), Ok(home));
        assert_eq!(
            process.authority.alloc_stack,
            [selection],
            "the selection stays"
        );
    };
    ask(&mut process, Ok(sub.tag()));
    let unit = tables
        .seal(Principal::of(&process.authority), region)
        .expect("sealed");
    ask(&mut process, Err(AllocFault::RegionSealed));
    tables.unseal(region, unit).expect("unsealed");
    ask(&mut process, Ok(sub.tag()));
    // A grant over the whole region, exclusive or read-only, suspends the owner's allocations
    // until its return; one over a subregion does not.
    let owner = process.authority.clone();
    let whole = tables
        .write()
        .whole_region_footprint(Principal::of(&owner), region)
        .expect("the whole region's footprint");
    let (part, part_footprint) = tables
        .register_subregion(Principal::of(&owner), sub)
        .expect("a subregion");
    for (kind, footprint, lent, want) in [
        (
            LeaseKind::Exclusive,
            whole,
            sub,
            Err(AccessFault::Suspended),
        ),
        (LeaseKind::ReadOnly, whole, sub, Err(AccessFault::Suspended)),
        (LeaseKind::Exclusive, part_footprint, part, Ok(sub.tag())),
    ] {
        let lease = mt_core::LeaseIdx::new(0, 0);
        let mut requests = [GrantRequest {
            kind,
            class: GrantClass::Ordinary,
            delegation: Delegation::None,
            footprint,
            region: Some(region),
            coverage: Coverage::Subtree(lent),
            holder: mt_core::Pid(process.pid + 1000),
            parent: None,
            manager: false,
        }];
        tables
            .write()
            .install_grants(&owner, &mut requests, &[lease])
            .expect("lent");
        ask(&mut process, want.map_err(AllocFault::RegionLent));
        tables.write().remove_grant(lease).expect("returned");
        ask(&mut process, Ok(sub.tag()));
    }
    let unit = tables
        .seal(Principal::of(&process.authority), region)
        .expect("sealed again");
    let other = Domain::Process(process.pid + 1000);
    tables
        .transfer_to(region, unit, Principal::of(&process.authority), other)
        .expect("handed over");
    ask(&mut process, Err(AllocFault::RegionNotHeld));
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
    // Observing the same future as control signals the cancelled-producer condition, carrying
    // the description awaitOutcome answers (§9.3 as revised on 2026-10-19; ADR-011 amendment
    // "observing a cancelled producer")...
    assert_eq!(
        s.int(
            "| t f | t := Task execute: [ Checkpoint await: #nobodyHandled ]. f := t observation. \
             3 timesRepeat: [ Processor yield ]. t cancel. f awaitOutcome. \
             [ f value. 0 ] on: ProducerCancelled do: [ :e | \
                e return: (e cancellationDescription == f awaitOutcome cancellationDescription \
                    ifTrue: [ 1 ] ifFalse: [ 2 ]) ]"
        ),
        1
    );
    // ...an ordinary failure: unhandled, it ends the observer with that error, not cancelled.
    let run = s.eval(
        "| t f | t := Task execute: [ Checkpoint await: #nobodyEither ]. f := t observation. \
         3 timesRepeat: [ Processor yield ]. t cancellation request. f awaitOutcome. f value",
    );
    assert!(
        matches!(run, Run::Terminated(Termination::Unhandled(_))),
        "observing a cancelled producer fails the observer: {run:?}"
    );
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
    // The producer of a pending endpoint is cancelled with its recipient's termination, which does
    // not wait for it (§4.20.4, §4.20.2): the endpoint keeps its record while the producer lives,
    // here in its cleanup block, since a late offer would have to find `Abandoned`.
    assert_eq!(
        s.int(&format!(
            "| h | h := [ | r started | r := TransferReceiver new. \
             started := SharedStorage size: 1 initial: 0. \
             [ [ started at: 1 put: 1. Checkpoint await: #neverArrives ] \
                 ensure: [ Checkpoint await: #cleanupMayEnd ]. \
               {TRANSFER_BLOCK} value ] futureTransferTo: r. \
             [ (started at: 1) = 1 ] whileFalse: [ Processor yield ]. r ] future. \
             h value isAbandoned ifTrue: [ 1 ] ifFalse: [ 0 ]"
        )),
        1
    );
    assert_eq!(
        s.interp.ledger.counts().endpoints,
        1,
        "kept while the producer lives"
    );
    // Its cleanup block ends: the producer settles as cancelled, having built no unit, and the
    // record is freed (the yields give it its quanta).
    assert_eq!(
        s.int(
            "Checkpoint reach: #cleanupMayEnd. \
             [ (RuntimeDiagnostics ledgerCounts at: 3) > 0 ] whileTrue: [ Processor yield ]. \
             RuntimeDiagnostics ledgerCounts at: 3"
        ),
        0,
        "the producer settled and the record is freed"
    );
    assert_eq!(s.discarded_regions(), before + 1, "no second unit");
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

// ----- ADR-016 §3: export projections in the trusted encoder ------------------------------

use mt_authority::boundary::Recipient;
use mt_core::layout::{failure_description as fd, projected_description as pd};
use mt_facilities::failure::{Encoded, Limits, encode};
use mt_process::Process;

/// The graph of `ExportProjectionTest >> report`, signalled through `#projection`.
const REPORT_FAILURE: &str = "ProjectionFailureFixture report: (ProjectionReportFixture \
     source: 'x := 1 +' \
     errors: (OrderedCollection new add: 'missing argument'; add: #expectedExpression; yourself) \
     tree: (ProjectionNodeFixture chainOf: 3))";

impl Session {
    /// Runs the doit `source` in `process` — outside the scheduler, which a doit that never
    /// waits does not need — so that what it allocates belongs to that process's region, and
    /// pins the answer; answers its pin index.
    fn build_in(&mut self, process: &mut Process, source: &str) -> usize {
        let method = self.compile(source);
        let nil = self.interp.nil();
        self.interp
            .continue_with(&self.heap, process, nil, method, &[])
            .expect("the doit activates");
        match self.interp.run(&mut self.heap, process) {
            mt_interp::Step::Done(value) => {
                self.interp.pinned().push(value);
                self.interp.pinned_roots().len() - 1
            }
            other => panic!("{source}: {other:?}"),
        }
    }

    fn pin(&self, handle: usize) -> Oop {
        self.interp.pinned_roots()[handle]
    }

    /// The trusted encoder on the pinned exception, for `process` (the failing execution, whose
    /// read authority the projection uses) with `limits`.
    fn encode_pinned(
        &mut self,
        process: &mut Process,
        exception: usize,
        limits: &Limits,
    ) -> Encoded {
        let exception = self.pin(exception);
        encode(
            &mut self.interp,
            &mut self.heap,
            process,
            exception,
            Recipient::Repeated,
            limits,
        )
        .expect("the layouts are intact")
    }

    /// The `#report` field of the description `encoded`.
    fn report_of(&self, encoded: Encoded) -> Oop {
        let Encoded::Description(description) = encoded else {
            panic!("a minimal failure where a description was expected");
        };
        self.field_of_description(description, "report")
            .expect("the report field is encoded")
    }

    fn text(&self, symbol: Oop) -> String {
        String::from_utf8(self.heap.bytes(symbol).to_vec()).expect("UTF-8")
    }

    /// A field of a `FailureDescription` (its `FIELDS` pairs) by name.
    fn field_of_description(&self, description: Oop, name: &str) -> Option<Oop> {
        let fields = self.heap.slot(description, fd::FIELDS);
        (0..self.heap.len(fields)).find_map(|i| {
            let pair = self.heap.slot(fields, i);
            (self.text(self.heap.slot(pair, 0)) == name).then(|| self.heap.slot(pair, 1))
        })
    }

    /// The class name of a `ProjectedDescription`.
    fn described_class(&self, description: Oop) -> String {
        self.text(self.heap.slot(description, pd::CLASS_NAME))
    }

    fn marks(&self, description: Oop) -> i64 {
        self.heap
            .slot(description, pd::MARKS)
            .small_integer_value()
            .expect("the marks are a SmallInteger")
    }

    fn truncation(&self, description: Oop) -> Option<String> {
        let reason = self.heap.slot(description, pd::TRUNCATION);
        (reason != self.interp.nil()).then(|| self.text(reason))
    }

    /// The field names of a `ProjectedDescription`, empty for a marks-only one.
    fn described_fields(&self, description: Oop) -> Vec<String> {
        let names = self.heap.slot(description, pd::FIELD_NAMES);
        if names == self.interp.nil() {
            return Vec::new();
        }
        (0..self.heap.len(names))
            .map(|i| self.text(self.heap.slot(names, i)))
            .collect()
    }

    /// A described field's encoded value.
    fn described(&self, description: Oop, name: &str) -> Oop {
        let names = self.heap.slot(description, pd::FIELD_NAMES);
        let values = self.heap.slot(description, pd::FIELD_VALUES);
        let index = self
            .described_fields(description)
            .iter()
            .position(|n| n == name)
            .unwrap_or_else(|| {
                panic!(
                    "no field {name} in {:?}",
                    self.described_fields(description)
                )
            });
        assert_eq!(self.heap.len(names), self.heap.len(values));
        self.heap.slot(values, index)
    }

    /// The `#elements` of a kernel collection's description.
    fn elements(&self, description: Oop) -> Vec<Oop> {
        let elements = self.described(description, "elements");
        (0..self.heap.len(elements))
            .map(|i| self.heap.slot(elements, i))
            .collect()
    }
}

#[test]
fn projections_describe_with_raw_reads_explicit_marks_and_the_failing_executions_authority() {
    // ADR-016 §3 through `failure::encode`: the graph is built in `owner`; encoded for `owner`
    // it is described, for `other` it is unreadable (§19.11.5: the failing execution's read
    // authority).
    let mut s = Session::open(31);
    let mut owner = s.interp.new_process(&mut s.heap).expect("a process");
    let mut other = s.interp.new_process(&mut s.heap).expect("a process");
    let failure = s.build_in(&mut owner, REPORT_FAILURE);
    let defaults = Limits::default();

    let encoded = s.encode_pinned(&mut owner, failure, &defaults);
    let report = s.report_of(encoded);
    assert_eq!(s.described_class(report), "ProjectionReportFixture");
    assert_eq!(s.marks(report), 0);
    assert_eq!(s.described_fields(report), ["source", "errors", "tree"]);
    assert!(s.heap.is_completed(report) && s.heap.branch(report) == mt_core::Branch::Value);
    assert!(
        !s.heap.is_reference_free(report),
        "the projection and the field arrays are identity references"
    );
    assert_eq!(s.text(s.described(report, "source")), "x := 1 +");
    let errors = s.described(report, "errors");
    assert_eq!(s.described_class(errors), "OrderedCollection");
    assert_eq!(s.described_fields(errors), ["size", "elements"]);
    assert_eq!(s.described(errors, "size").small_integer_value(), Some(2));
    let elements = s.elements(errors);
    assert_eq!(s.text(elements[0]), "missing argument");
    assert_eq!(s.text(elements[1]), "expectedExpression");
    let tree = s.described(report, "tree");
    assert_eq!(s.text(s.described(tree, "label")), "n1");
    assert_eq!(s.described(tree, "parent"), s.interp.nil());
    let child = s.elements(s.described(tree, "children"))[0];
    assert_eq!(s.text(s.described(child, "label")), "n2");
    // The back-reference to an object on the current path: cut, class name only.
    let back = s.described(child, "parent");
    assert_eq!(s.marks(back), pd::MARK_CYCLE);
    assert_eq!(s.described_class(back), "ProjectionNodeFixture");
    assert!(s.described_fields(back).is_empty());
    assert!(
        s.heap.is_reference_free(back),
        "a marks-only description holds no identity reference"
    );

    // Another execution may not read the exception (§19.11.5): its tag and class, incomplete, and neither
    // text nor field nor cause.
    let Encoded::Description(told) = s.encode_pinned(&mut other, failure, &defaults) else {
        panic!("a minimal failure where a description was expected");
    };
    assert_eq!(
        s.text(s.heap.slot(told, fd::TAG)),
        "ProjectionFailureFixture"
    );
    assert_eq!(s.text(s.heap.slot(told, fd::DELIVERY)), "descriptive");
    assert_eq!(s.heap.slot(told, fd::MESSAGE_TEXT), s.interp.nil());
    assert_eq!(s.heap.len(s.heap.slot(told, fd::FIELDS)), 0);
    assert_eq!(s.heap.slot(told, fd::OMITTED), s.interp.true_object());
    assert_eq!(s.heap.slot(told, fd::TRUNCATED), s.interp.true_object());

    // Nor may it read the report where its own exception holds the reference: the report's class name,
    // marked, nothing else.
    let theirs = s.build_in(&mut other, "ProjectionFailureFixture report: nil");
    let last = s.heap.len(s.pin(theirs)) - 1;
    let report = s.heap.slot(s.pin(failure), last);
    s.heap.set_slot(s.pin(theirs), last, report);
    let encoded = s.encode_pinned(&mut other, theirs, &defaults);
    let unreadable = s.report_of(encoded);
    assert_eq!(s.marks(unreadable), pd::MARK_UNREADABLE);
    assert_eq!(s.described_class(unreadable), "ProjectionReportFixture");
    assert!(s.described_fields(unreadable).is_empty());
    assert_eq!(s.heap.slot(unreadable, pd::PROJECTION), s.interp.nil());

    // Inherited: described through the superclass's projection, the subclass's field unread.
    let special = s.build_in(
        &mut owner,
        "ProjectionFailureFixture report: ((ProjectionSpecialReportFixture source: 'special' errors: nil tree: nil) secret: [ :x | x ]; yourself)",
    );
    let encoded = s.encode_pinned(&mut owner, special, &defaults);
    let inherited = s.report_of(encoded);
    assert_eq!(s.marks(inherited), pd::MARK_INHERITED);
    assert_eq!(
        s.described_class(inherited),
        "ProjectionSpecialReportFixture"
    );
    assert_eq!(s.described_fields(inherited), ["source", "errors", "tree"]);

    // No projection along the class chain: the class name only.
    let opaque = s.build_in(
        &mut owner,
        "ProjectionFailureFixture report: (ProjectionOpaqueFixture holding: OrderedCollection new)",
    );
    let encoded = s.encode_pinned(&mut owner, opaque, &defaults);
    let none = s.report_of(encoded);
    assert_eq!(s.marks(none), pd::MARK_NO_PROJECTION);
    assert_eq!(s.described_class(none), "ProjectionOpaqueFixture");
    assert!(s.described_fields(none).is_empty());
}

#[test]
fn projections_are_bounded_by_the_exports_limits() {
    // The projection's own limits (#depth 32, #nodes 20000, #bytes 1 MiB) are capped by the
    // export's (§19.8): each cap cuts the description where it says, explicitly.
    let mut s = Session::open(37);
    let mut owner = s.interp.new_process(&mut s.heap).expect("a process");
    let failure = s.build_in(&mut owner, REPORT_FAILURE);
    let limited = |change: &dyn Fn(&mut Limits)| {
        let mut limits = Limits::default();
        change(&mut limits);
        limits
    };

    // Depth 2: the report is level 1, the tree level 2, the tree's children level 3.
    let encoded = s.encode_pinned(&mut owner, failure, &limited(&|l| l.projection_depth = 2));
    let report = s.report_of(encoded);
    let tree = s.described(report, "tree");
    assert_eq!(s.marks(tree), 0);
    let children = s.described(tree, "children");
    assert_eq!(s.marks(children), pd::MARK_TRUNCATED);
    assert_eq!(s.truncation(children).as_deref(), Some("depth"));
    assert!(s.described_fields(children).is_empty());

    // Nodes 6: the exception's two fields (1, 2), the report (3), its source (4), its errors field
    // (5) and the collection's description (6); no element fits, nor the tree field.
    let encoded = s.encode_pinned(&mut owner, failure, &limited(&|l| l.payload_nodes = 6));
    let report = s.report_of(encoded);
    assert_eq!(s.truncation(report).as_deref(), Some("nodes"));
    assert_eq!(s.described_fields(report), ["source", "errors"]);
    let errors = s.described(report, "errors");
    assert_eq!(s.truncation(errors).as_deref(), Some("nodes"));
    assert_eq!(s.described(errors, "size").small_integer_value(), Some(2));
    assert!(s.elements(errors).is_empty());

    // Bytes 3: the source text is cut to three bytes.
    let encoded = s.encode_pinned(&mut owner, failure, &limited(&|l| l.payload_bytes = 3));
    let report = s.report_of(encoded);
    assert_eq!(s.text(s.described(report, "source")), "x :");
    assert_eq!(s.truncation(report).as_deref(), Some("bytes"));

    // Sequence length 1: one element of two, and the size.
    let encoded = s.encode_pinned(&mut owner, failure, &limited(&|l| l.sequence_len = 1));
    let report = s.report_of(encoded);
    let errors = s.described(report, "errors");
    assert_eq!(s.elements(errors).len(), 1);
    assert_eq!(s.described(errors, "size").small_integer_value(), Some(2));
    assert_eq!(s.truncation(errors).as_deref(), Some("sequenceLength"));
    assert_eq!(s.marks(report), 0, "the report itself was not cut");
}

#[test]
fn a_payload_counts_each_distinct_value_once_and_refuses_what_does_not_fit_whole() {
    // §1.4 and §19.8: a pair of two equal pairs, built separately, in one field and a large integer
    // in another. The payload's limits count the equal pairs once; what does not fit is omitted as a
    // whole, and the description says so.
    let mut s = Session::open(43);
    let mut owner = s.interp.new_process(&mut s.heap).expect("a process");
    let failure = s.build_in(
        &mut owner,
        // 2 to the power of 100, twice, and of 200.
        "ConformanceMeasuredFailure new \
             setPayload: ('shared' -> 1267650600228229401496703205376) \
                 -> ('sha' , 'red' -> 1267650600228229401496703205376) \
             code: 1606938044258990275541962092341162602522202993782792835301376 \
             measured: nil; \
             yourself",
    );
    // The two fields, the omission and truncation marks, and the delivery.
    let mut delivered = |nodes: usize, bytes: usize| {
        let limits = Limits {
            payload_nodes: nodes,
            payload_bytes: bytes,
            ..Limits::default()
        };
        let encoded = s.encode_pinned(&mut owner, failure, &limits);
        let Encoded::Description(description) = encoded else {
            panic!("a minimal failure where a description was expected");
        };
        let marked = |slot| s.heap.slot(description, slot) == s.interp.true_object();
        (
            ["payload", "code"].map(|name| s.field_of_description(description, name)),
            marked(fd::OMITTED) && marked(fd::TRUNCATED),
            s.text(s.heap.slot(description, fd::DELIVERY)),
        )
    };
    // Nodes: the message text's field, the first of the two, two of the pair and two of the pair in
    // it, and the second field.
    // Bytes: the text's six, the 101 bits of the one integer and the 201 bits of the other.
    let (nodes, bytes) = (1 + 1 + 2 + 2 + 1, 6 + 13 + 26);
    let ([payload, code], incomplete, delivery) = delivered(nodes, bytes);
    assert!(payload.is_some() && code.is_some() && !incomplete);
    assert_eq!(delivery, "typed");
    let descriptive = |fields| (fields, true, "descriptive".to_string());
    assert_eq!(delivered(nodes, bytes - 1), descriptive([payload, None]));
    // What is omitted counts nothing, so the second field fits after it.
    assert_eq!(delivered(nodes - 2, bytes), descriptive([None, code]));
}

#[test]
fn projection_exhaustion_at_every_reporting_allocation_ends_in_the_minimal_failure() {
    // ADR-016 §3: every allocation of the projection is AllocationClass::Reporting, and a
    // failure at any of them makes the whole export the minimal failure (§27.6.4) — never a
    // partial description. The allocator-level injection fails the k-th Reporting allocation
    // for every k until the export completes.
    let mut s = Session::open(41);
    let mut owner = s.interp.new_process(&mut s.heap).expect("a process");
    let failure = s.build_in(&mut owner, REPORT_FAILURE);
    let mut minimal = 0u64;
    loop {
        s.heap
            .inject_allocation_failure(mt_core::AllocationClass::Reporting, minimal);
        match s.encode_pinned(&mut owner, failure, &Limits::default()) {
            Encoded::Minimal(record) => {
                assert_eq!(
                    record.reason(),
                    Some(mt_facilities::failure::Reason::EncodingExhaustion)
                );
                minimal += 1;
            }
            Encoded::Description(description) => {
                let report = s
                    .field_of_description(description, "report")
                    .expect("complete once nothing failed");
                assert_eq!(s.described_class(report), "ProjectionReportFixture");
                break;
            }
            Encoded::Retry(_) | Encoded::Exhausted => {
                panic!("a retry or a witness exhaustion is an attempt's only (ADR-019 L.3)")
            }
        }
        assert!(minimal < 10_000, "the export never completed");
    }
    // Disarm: a Settlement allocation never happens.
    s.heap
        .inject_allocation_failure(mt_core::AllocationClass::Settlement, u64::MAX);
    assert!(
        minimal > 20,
        "every description, field array, copy and the FailureDescription itself is a Reporting allocation ({minimal})"
    );
}

/// The tags the authority tables issued from `from` up to (excluding) the mark now.
fn issued_since(s: &Session, from: u32) -> std::ops::Range<u32> {
    from..s.interp.authority.next_tag()
}

#[test]
fn children_create_their_regions_lazily_from_a_credit_and_retire_with_them() {
    // ADR-018 G.2–G.3 (WS-A7): a child's Process object is runtime-protected and its own region
    // is created at its first allocation, from the tag credit its admission secured; a child
    // that only computes creates none and hands its credit back. Forgotten children's regions
    // retire in a batch, each tag keeping its kind bit. Under collector stress: the lazy creation
    // sits on the allocation path.
    use mt_authority::RetiredKind;
    let mut s = Session::open(3);
    assert_eq!(s.int("3 + 4"), 7);
    let (regions, budget) = (
        s.interp.authority.region_count(),
        s.interp.authority.tag_budget(),
    );
    s.heap.set_gc_stress(true);
    assert_eq!(
        s.int("| fs | fs := (1 to: 40) collect: [ :i | [ i * 2 ] future ]. fs inject: 0 into: [ :a :f | a + f value ]"),
        1640
    );
    s.heap.set_gc_stress(false);
    assert_eq!(
        s.interp.authority.region_count(),
        regions + 1,
        "only the evaluating host process's own region"
    );
    assert_eq!(s.interp.authority.tag_budget().issued, budget.issued + 1);
    assert_eq!(
        s.interp.authority.tag_budget().credits,
        0,
        "every unspent credit handed back"
    );
    // Children that allocate: one region each, from their credits.
    let from = s.interp.authority.next_tag();
    s.heap.set_gc_stress(true);
    assert_eq!(
        s.int("| fs | fs := (1 to: 30) collect: [ :i | [ (Array new: 2) size + i ] future ]. fs inject: 0 into: [ :a :f | a + f value ]"),
        525
    );
    s.heap.set_gc_stress(false);
    let tags = issued_since(&s, from);
    assert_eq!(tags.len(), 31, "the host's region and one per child");
    assert_eq!(s.interp.authority.region_count(), regions + 2 + 30);
    assert_eq!(s.interp.authority.tag_budget().credits, 0);
    assert_eq!(
        s.sched.forgotten_count(),
        70,
        "the 70 children were forgotten"
    );
    // The batch a host's `forget` would run: the forgotten children's regions retire.
    assert_eq!(s.interp.retire_settled(true), 30);
    assert_eq!(s.sched.forgotten_count(), 0);
    assert_eq!(s.interp.authority.region_count(), regions + 2);
    let retired: Vec<Option<RetiredKind>> = tags
        .clone()
        .skip(1)
        .map(|t| s.interp.authority.retired_tag_kind(mt_core::Tag(t)))
        .collect();
    assert!(
        retired.iter().all(|k| *k == Some(RetiredKind::Process)),
        "{retired:?}"
    );
    assert_eq!(
        s.interp
            .authority
            .retired_tag_kind(mt_core::Tag(tags.start)),
        None,
        "the host's region lives: its process is not forgotten"
    );
    assert_eq!(s.interp.retire_settled(true), 0, "nothing pending");
    assert_eq!(s.interp.retire_settled(false), 0);
}

#[test]
fn process_objects_are_runtime_protected() {
    // ADR-018 G.2, Companion §2.1: a host's process, a child and an actor's turn answer
    // runtime-protected Process objects, which cross every boundary as protocol objects.
    let mut s = Session::open(4);
    let mut tags = Vec::new();
    for source in [
        "Processor activeProcess",
        "[ Processor activeProcess ] future value",
        "| c p | c := Actor spawn: ActorTestRecorder with: (ActorSpec named: 'probe'). p := (c reference request: #process) value. c close. p",
    ] {
        match s.eval(source) {
            Run::Done(process) => {
                assert_eq!(
                    s.interp.class_name_of(&s.heap, process),
                    "Process",
                    "{source}"
                );
                tags.push(s.heap.tag(process));
            }
            other => panic!("{source}: {other:?}"),
        }
    }
    assert_eq!(tags, vec![mt_core::Tag::RUNTIME; 3]);
    // The process still names itself and reports its own priority (primitives, trusted reads).
    assert_eq!(
        s.int("Processor activeProcess name: 'probe'. (Processor activeProcess name = 'probe' and: [ Processor activeProcess priority = 1 ]) ifTrue: [ 1 ] ifFalse: [ 0 ]"),
        1
    );
}

#[test]
fn a_spent_tag_budget_refuses_creation_before_any_effect() {
    // ADR-018 G.3, D.2 (WS-A7): with one tag left — the evaluating host process takes it — a
    // future, an actor spawn (its home region's tag reserved with its record) and `OwnedRegion
    // create` each signal ResourceExhausted and leave nothing behind.
    let mut s = Session::open(6);
    assert_eq!(s.int("3 + 4"), 7);
    let actors = s.interp.ledger.actor_count();
    s.interp.authority.retire_tags(mt_authority::TAG_LIMIT - 1);
    let regions = s.interp.authority.region_count();
    assert_eq!(
        s.int(
            "| a b c | \
             a := [ [ 1 ] future. 0 ] on: ResourceExhausted do: [ :e | e return: 1 ]. \
             b := [ Actor spawn: ActorTestRecorder with: (ActorSpec named: 'late'). 0 ] on: ResourceExhausted do: [ :e | e return: 2 ]. \
             c := [ OwnedRegion create. 0 ] on: ResourceExhausted do: [ :e | e return: 4 ]. \
             a + b + c"
        ),
        7
    );
    assert_eq!(
        s.interp.authority.region_count(),
        regions + 1,
        "the host's region only"
    );
    assert_eq!(s.interp.authority.tag_budget().available(), 0);
    assert_eq!(s.interp.authority.tag_budget().credits, 0);
    assert_eq!(s.interp.ledger.actor_count(), actors, "no actor record");
    assert_eq!(s.interp.ledger.counts().children, 0, "no child record");
}

#[test]
fn a_reclaimed_actors_regions_retire_and_its_descriptors_answer_as_before() {
    // ADR-018 G.3 (WS-A7): a closed idle actor's record is reclaimed; the next batch retires its
    // home region and the region its turn created, each tag keeping the actor kind bit, and a
    // RegionDescriptor of the retired region answers isSealed false as before.
    use mt_authority::RetiredKind;
    let mut s = Session::open(7);
    assert_eq!(s.int("3 + 4"), 7);
    let regions = s.interp.authority.region_count();
    let from = s.interp.authority.next_tag();
    let run = s.eval(
        "| c d | c := Actor spawn: ActorTestRecorder with: (ActorSpec named: 'regions'). \
         d := (c reference request: #regionDescriptor) value. c close. d",
    );
    let Run::Done(descriptor) = run else {
        panic!("{run:?}")
    };
    s.interp.pinned().push(descriptor);
    assert_eq!(
        s.interp.authority.region_count(),
        regions + 3,
        "the host's, the actor's home and the region its turn created"
    );
    assert_eq!(s.interp.retire_settled(true), 2);
    assert_eq!(s.interp.authority.region_count(), regions + 1);
    let kinds: Vec<Option<RetiredKind>> = issued_since(&s, from)
        .map(|t| s.interp.authority.retired_tag_kind(mt_core::Tag(t)))
        .collect();
    assert_eq!(
        kinds,
        vec![None, Some(RetiredKind::Actor), Some(RetiredKind::Actor)],
        "the host's region, then the actor's two"
    );
    let descriptor = s.interp.pinned().pop().expect("pinned above");
    let is_sealed = s.compile("self isSealed");
    let process = s
        .interp
        .spawn(&mut s.heap, descriptor, is_sealed, &[])
        .expect("spawn");
    let mut executor = Executor::new(&mut s.interp, &mut s.heap);
    let pid = executor.admit(process).expect("admitted");
    let answer = executor.run_until(pid, Some(1_000_000), None);
    drop(executor);
    assert_eq!(answer, Run::Done(s.interp.false_object()));
}

/// A collection whose callbacks yield in between, answering the sum of its results.
const YIELDING_COLLECTION: &str = "((1 to: 12) parallelCollect: [ :i | Processor yield. Checkpoint reach: #stepped. i * i ]) inject: 0 into: [ :a :b | a + b ]";

#[test]
fn drivers_start_a_collections_invocations_deterministically_under_a_seed() {
    // ADR-018 G.1 (WS-A7): in reference mode one driver claims one position per step, so the
    // seed decides every interleaving: two sessions of one seed pass the same checkpoints in the
    // same order. The drivers retire once nothing is ready and no reflection ever lists one.
    let trace = |seed: u64| {
        let mut s = Session::open(seed);
        assert_eq!(s.int(YIELDING_COLLECTION), 650);
        assert_eq!(s.sched.driver_count(), 0, "every driver retired");
        assert!(
            s.sched.pids().iter().all(|p| p.0 < mt_core::Pid::LIMIT),
            "drivers are not processes"
        );
        s.trace()
    };
    let a = trace(9);
    assert_eq!(a, trace(9), "one seed, one interleaving");
    assert_eq!(a.iter().filter(|n| *n == "callbackStarted").count(), 12);
    assert_eq!(a.iter().filter(|n| *n == "stepped").count(), 12);
}

#[test]
fn a_spinning_invocation_cannot_keep_a_later_one_from_starting() {
    // ADR-018 G.1, §27.2, §27.4: drivers are ordinary entries of the bands, so while the first
    // callback spins for a flag only a later callback sets, the driver still gets its turn and
    // starts that later callback (one worker, the reference executor).
    let mut s = Session::open(4);
    assert_eq!(
        s.int(
            "| flag results | flag := SharedStorage size: 1 initial: false. \
             results := (1 to: 3) parallelCollect: [ :i | \
                i = 1 ifTrue: [ [ flag at: 1 ] whileFalse: [ Processor yield ] ]. \
                i = 3 ifTrue: [ flag at: 1 put: true ]. i ]. \
             results = #(1 2 3) asArray ifTrue: [ 1 ] ifFalse: [ 0 ]"
        ),
        1
    );
    assert_eq!(s.sched.driver_count(), 0);
}

#[test]
fn drivers_materialise_under_collector_stress() {
    // ADR-018 G.1: a driver has no process; the empty stand-in it roots and the operation's
    // record keep every oop of the materialisation current across a collection at every
    // allocation.
    let mut s = Session::open(12);
    assert_eq!(s.int("3 + 4"), 7);
    s.heap.set_gc_stress(true);
    assert_eq!(
        s.int("((1 to: 6) parallelCollect: [ :i | (Array new: i) size ]) inject: 0 into: [ :a :each | a + each ]"),
        21
    );
    s.heap.set_gc_stress(false);
    assert_eq!(s.sched.driver_count(), 0);
}

/// Runs `source` as a doit on `receiver` (pinned meanwhile) and answers the outcome.
fn eval_on(s: &mut Session, receiver: Oop, source: &str) -> Run {
    s.interp.pinned().push(receiver);
    let method = s.compile(source);
    let receiver = *s.interp.pinned().last().expect("pinned above");
    let process = s
        .interp
        .spawn(&mut s.heap, receiver, method, &[])
        .expect("spawn");
    let mut executor = Executor::new(&mut s.interp, &mut s.heap);
    let pid = executor.admit(process).expect("admitted");
    let run = executor.run_until(pid, Some(10_000_000), None);
    drop(executor);
    s.interp.pinned().pop();
    run
}

#[test]
fn units_left_sealed_and_discards_retire_and_answer_as_before() {
    // ADR-018 G.3 (WS-A7, slice A7.4): a unit a child left sealed retires once the child is
    // forgotten, and a managed discard with any batch, each tag keeping its kind — a process's,
    // a discard's — and its sealed bit: the descriptors answer isSealed true and unseal fails
    // with OwnershipError for anyone else, before and after; the live regions drop back.
    use mt_authority::RetiredKind;
    let mut s = Session::open(5);
    assert_eq!(s.int("3 + 4"), 7);
    let regions = s.interp.authority.region_count();
    let from = s.interp.authority.next_tag();
    let run = s.eval(
        "| unit receiver | \
         unit := [ | r | r := OwnedRegion create. r allocateDuring: [ Array new: 2 ]. \
            TransferUnit define: r ] future value. \
         receiver := TransferReceiver new. \
         [ TransferResult build: [ Array with: 1 ] ] futureTransferTo: receiver. \
         [ receiver isReady ] whileFalse: [ Processor yield ]. \
         receiver abandon. \
         unit",
    );
    let Run::Done(unit) = run else {
        panic!("{run:?}")
    };
    s.interp.pinned().push(unit);
    // The producer of the abandoned transfer settles — its unit goes to managed discard — and
    // every child is forgotten.
    let mut executor = Executor::new(&mut s.interp, &mut s.heap);
    assert!(matches!(executor.run_all(Some(10_000_000)), Run::Done(_)));
    drop(executor);
    let answers = |s: &mut Session| {
        let unit = s.interp.pinned()[0];
        [
            "self isSealed ifTrue: [ 1 ] ifFalse: [ 0 ]",
            "self region isSealed ifTrue: [ 1 ] ifFalse: [ 0 ]",
            "[ self unseal. 0 ] on: OwnershipError do: [ :e | e return: 1 ]",
        ]
        .map(|source| eval_on(s, unit, source))
    };
    let before = answers(&mut s);
    assert_eq!(
        before,
        [1, 1, 1].map(|n| Run::Done(Oop::small_integer(n).unwrap()))
    );
    let live = s.interp.authority.region_count();
    assert!(
        live >= regions + 2,
        "the sealed unit and the discard are live"
    );
    s.interp.retire_settled(true);
    assert!(
        s.interp.authority.region_count() + 2 <= live,
        "the sealed unit and the discard retired"
    );
    let kinds: Vec<Option<RetiredKind>> = issued_since(&s, from)
        .map(|t| s.interp.authority.retired_tag_kind(mt_core::Tag(t)))
        .collect();
    assert!(kinds.contains(&Some(RetiredKind::Discarded)), "{kinds:?}");
    assert!(kinds.contains(&Some(RetiredKind::Process)), "{kinds:?}");
    assert_eq!(answers(&mut s), before, "every answer as before");
    s.interp.pinned().pop();
}

/// Two writers waiting in one storage's queue (ADR-019 I.2; §4.14.2): an owner task lends its
/// storage read-only to a holder that keeps the borrow until cell 3 of the answered cells holds
/// true, and publishes the storage's read-write reference in cell 1; then W1 queues
/// `awaitAt: 1 put: #w1` (its answer in cell 4, or `#outOfBounds` for a `SubscriptOutOfBounds`,
/// whose handler first waits until W2 has written) and, once W1 waits on `#access`, W2 queues
/// `awaitAt: 1 put: #w2` (its answer in cell 6). The doit answers the cells with both waiting
/// and the holder spinning; the tasks outlive it.
const ACCESS_QUEUE: &str = "| cells ref | cells := SharedStorage size: 6 initial: nil. \
     Task execute: [ \
        Processor activeProcess name: 'queueOwner'. \
        TaskScope run: [ :scope | | control | \
            control := SharedStorage managedSize: 1 initial: 0. \
            scope \
                fork: [ Processor activeProcess name: 'queueHolder'. cells at: 2 put: true. \
                    [ (cells at: 3) == true ] whileFalse: [ Processor yield ]. #held ] \
                under: (BorrowRequest readOnly: control footprint). \
            [ (cells at: 2) == true ] whileFalse: [ Processor yield ]. \
            cells at: 1 put: control readWrite ] ]. \
     [ (cells at: 1) isNil ] whileTrue: [ Processor yield ]. \
     ref := cells at: 1. \
     Task execute: [ Processor activeProcess name: 'queueW1'. \
        cells at: 4 put: ([ ref awaitAt: 1 put: #w1 ] \
            on: SubscriptOutOfBounds do: [ :e | \
                [ (cells at: 6) isNil ] whileTrue: [ Processor yield ]. e return: #outOfBounds ]) ]. \
     [ RuntimeDiagnostics processes anySatisfy: [ :row | \
        (row at: 2) = 'queueW1' and: [ (row at: 5) == #access ] ] ] whileFalse: [ Processor yield ]. \
     Task execute: [ Processor activeProcess name: 'queueW2'. \
        cells at: 6 put: (ref awaitAt: 1 put: #w2) ]. \
     [ RuntimeDiagnostics processes anySatisfy: [ :row | \
        (row at: 2) = 'queueW2' and: [ (row at: 5) == #access ] ] ] whileFalse: [ Processor yield ]. \
     cells";

/// Opens a session, runs [`ACCESS_QUEUE`] and pins its cells (`s.interp.pinned().last()`);
/// answers the one queue the writers wait in and its waiters, in their order (W1, W2).
fn queued_writers(seed: u64) -> (Session, mt_core::AccessWaitIdx, Vec<mt_core::Pid>) {
    let mut s = Session::open(seed);
    let cells = match s.eval(ACCESS_QUEUE) {
        Run::Done(cells) => cells,
        other => panic!("the writers queue: {other:?}"),
    };
    s.interp.pinned().push(cells);
    let queues: Vec<mt_core::AccessWaitIdx> = s
        .sched
        .wait_edges()
        .into_iter()
        .filter_map(|(_, reason, _)| match reason {
            WaitReason::Access(queue) => Some(queue),
            _ => None,
        })
        .collect();
    assert_eq!(queues.len(), 2, "both writers wait on #access");
    assert_eq!(queues[0], queues[1], "in one storage's queue");
    let waiters = s
        .interp
        .authority
        .read()
        .access_queues()
        .tickets(queues[0])
        .iter()
        .map(|t| t.pid)
        .collect();
    (s, queues[0], waiters)
}

/// The borrow's return and what it lets run, on [`ACCESS_QUEUE`]'s cells: the holder is
/// released, the doit waits until W2's cell is written — and W1's when `w1_settles` — and answers
/// 1 when `expected` holds of the cells (`self`), 0 otherwise.
fn release_and_check(s: &mut Session, w1_settles: bool, expected: &str) -> Run {
    let cells = *s.interp.pinned().last().expect("the cells are pinned");
    let wait_w1 = if w1_settles {
        "[ (self at: 4) isNil ] whileTrue: [ Processor yield ]. "
    } else {
        ""
    };
    eval_on(
        s,
        cells,
        &format!(
            "self at: 3 put: true. [ (self at: 6) isNil ] whileTrue: [ Processor yield ]. \
             {wait_w1}({expected}) ifTrue: [ 1 ] ifFalse: [ 0 ]"
        ),
    )
}

#[test]
fn a_waiting_access_that_ends_fatally_passes_the_turn_on() {
    // ADR-019 I.2, "the baton passes on every exit" — the process's fatal end: the borrow returns,
    // which gives W1 the turn, and W1 ends with a VM error before it proceeds. Settlement does not
    // unwind it, so `Process::leave_access_waits` runs its access frame's hook from
    // `Executor::settle` (allocation-free, as settlement is, §27.6.8; debug builds enforce it): its
    // ticket leaves and W2, which nothing else would wake any more, is woken and writes; W1 wrote
    // nothing.
    let (mut s, queue, waiters) = queued_writers(11);
    let [w1, w2] = waiters[..] else {
        panic!("two tickets, W1's first: {waiters:?}")
    };
    let process = s.sched.take(w1).expect("W1 is parked");
    let cells = *s.interp.pinned().last().expect("the cells are pinned");
    assert_eq!(
        eval_on(
            &mut s,
            cells,
            "self at: 3 put: true. \
             [ [ (self at: 1) at: 1 put: 0. true ] on: AccessSuspended do: [ :e | e return: false ] ] \
                whileFalse: [ Processor yield ]. 1"
        ),
        Run::Done(Oop::small_integer(1).unwrap()),
        "the borrow has returned"
    );
    assert_eq!(
        s.sched.slot(w2).map(|slot| slot.state()),
        Some(SlotState::Waiting),
        "the turn is W1's"
    );
    Executor::new(&mut s.interp, &mut s.heap).settle(
        w1,
        process,
        Step::Error(VmError::Layout(
            "a fatal end while waiting for a shared access",
        )),
    );
    assert!(s.sched.slot(w1).is_none(), "W1 settled and its slot went");
    let left: Vec<mt_core::Pid> = (s.interp.authority.read().access_queues().tickets(queue))
        .iter()
        .map(|t| t.pid)
        .collect();
    assert_eq!(left, [w2], "W1's ticket left the queue");
    assert_eq!(
        s.sched.slot(w2).map(|slot| slot.state()),
        Some(SlotState::Runnable),
        "the turn passed: W2 was woken"
    );
    assert_eq!(
        release_and_check(
            &mut s,
            false,
            "(self at: 6) == #w2 and: [ ((self at: 1) at: 1) == #w2 and: [ (self at: 4) isNil ] ]"
        ),
        Run::Done(Oop::small_integer(1).unwrap()),
        "W2 wrote; W1 wrote nothing"
    );
    {
        let tables = s.interp.authority.read();
        assert_eq!(tables.access_queues().waiting(), 0, "no ticket is left");
        assert_eq!(
            tables.access_queues().queue_count(),
            0,
            "the queue was freed"
        );
    }
    let nil = s.interp.nil();
    assert_eq!(
        Executor::new(&mut s.interp, &mut s.heap).run_all(Some(10_000_000)),
        Run::Done(nil),
        "the owner's scope joined its holder: every process settled"
    );
    s.interp.pinned().pop();
}

#[test]
fn a_waiting_access_whose_revalidation_fails_passes_the_turn_on() {
    // ADR-019 I.2, "the baton passes on every exit" — a failed revalidation: woken at the
    // borrow's return, the head re-executes its send and revalidates everything before its
    // linearization point (§4.14.2). Nothing a waiter holds changes while it waits at stage 5 —
    // the reference's mode, the storage's size and the value's admissibility are fixed —, so the
    // test moves W1's index argument on its stack beyond the storage while W1 is parked: the
    // revalidation fails and the access's frame pops before the method body signals
    // `SubscriptOutOfBounds`, its hook waking W2 — so W1's handler, which waits until W2 has
    // written, ends: an unwind that dropped the frame only after the handler would never let W2
    // run.
    let (mut s, queue, waiters) = queued_writers(12);
    let [w1, w2] = waiters[..] else {
        panic!("two tickets, W1's first: {waiters:?}")
    };
    let mut process = s.sched.take(w1).expect("W1 is parked");
    let base = process
        .frames
        .iter()
        .rev()
        .find_map(|frame| match frame.kind {
            FrameKind::Native(NativeKind::AccessWait { queue: q, .. }) if q == queue => {
                Some(frame.base as usize)
            }
            _ => None,
        })
        .expect("W1's queued access has its frame");
    assert_eq!(
        process.stack[base],
        Oop::small_integer(1).unwrap(),
        "the frame's first argument is the index"
    );
    process.stack[base] = Oop::small_integer(2).unwrap();
    assert!(matches!(
        s.sched.park(w1, process, WaitReason::Access(queue)),
        Parked::Waiting
    ));
    assert_eq!(
        release_and_check(
            &mut s,
            true,
            "(self at: 4) == #outOfBounds and: [ (self at: 6) == #w2 and: [ ((self at: 1) at: 1) == #w2 ] ]"
        ),
        Run::Done(Oop::small_integer(1).unwrap()),
        "W1's revalidation failed and passed the turn; W2 wrote"
    );
    {
        let tables = s.interp.authority.read();
        assert!(tables.access_queues().ticket_of(queue, w2).is_none());
        assert_eq!(tables.access_queues().waiting(), 0, "no ticket is left");
        assert_eq!(
            tables.access_queues().queue_count(),
            0,
            "the queue was freed"
        );
    }
    let nil = s.interp.nil();
    assert_eq!(
        Executor::new(&mut s.interp, &mut s.heap).run_all(Some(10_000_000)),
        Run::Done(nil),
        "every process settled"
    );
    s.interp.pinned().pop();
}

// ----- The specification of an actor (§15.12.1, §15.1; ADR-017's amendment to E.1) -----

/// Another worker of the heap: parks at every stop, and at the `after`-th one writes the second
/// element of the Array `pair` into field `field` of the specification that is its first. Answers
/// whether it has written when it is asked to end.
fn write_into_a_specification(mut heap: Heap, pair: Oop, field: usize, after: usize) -> bool {
    let mut roots = mt_heap::RootSet::new();
    roots.push(pair);
    let mut stops = 0;
    while !heap.worker_slot().stop_requested() {
        if heap.attention() == 0 {
            std::hint::spin_loop();
            continue;
        }
        if stops == after {
            let (spec, thing) = (heap.slot(roots[0], 0), heap.slot(roots[0], 1));
            heap.set_slot(spec, field, thing);
        }
        stops += 1;
        heap.safepoint(&mut [&mut roots]);
    }
    stops > after
}

/// Creates an actor from a specification that is not completed while a worker writes `thing` into its
/// field `field` at the `after`-th stop. Answers whether it was written and whether the creation was
/// refused; an actor has what the program had put there.
fn create_while_a_field_changes(thing: &str, field: usize, after: usize) -> (bool, bool) {
    use mt_core::layout::{actor_control, actor_spec};
    let mut s = Session::open(61);
    let mut process = s.interp.new_process(&mut s.heap).expect("a process");
    let pair = s.build_in(
        &mut process,
        &format!(
            "| reporter | reporter := (Actor spawn: ActorTestRecorder) reference.
            {{ ActorSpec basicNew setName: 'given' capacity: nil admission: nil pool: nil
                priority: nil reporter: reporter arguments: nil; yourself. {thing}. reporter }}"
        ),
    );
    let method = s.compile(
        "^ [ Actor spawn: ActorTestRecorder with: (self at: 1) ]
            on: InvalidArgument, BoundaryViolation do: [ :e | e return: nil ]",
    );
    let shared = Arc::clone(s.heap.shared());
    shared.ensure_workers(2);
    let heap = shared.attach(mt_core::WorkerId(1));
    let receiver = s.pin(pair);
    let worker =
        std::thread::spawn(move || write_into_a_specification(heap, receiver, field, after));
    s.interp
        .continue_with(&s.heap, &mut process, receiver, method, &[])
        .expect("the doit activates");
    s.heap.set_gc_stress_every(1);
    let mut executor = Executor::new(&mut s.interp, &mut s.heap);
    let pid = executor.admit(process).expect("admitted");
    let run = executor.run_until(pid, Some(50_000_000), None);
    s.heap.set_gc_stress_every(0);
    let slot = shared
        .worker_slot_of(mt_core::WorkerId(1))
        .expect("the worker");
    slot.request_stop();
    let written = worker.join().expect("the worker ends");
    let Run::Done(control) = run else {
        panic!("{thing} into {field} at {after}: {run:?}");
    };
    if control == s.interp.nil() {
        return (written, true);
    }
    let what = format!("{thing} into {field} at {after}");
    let reference = s.heap.slot(control, actor_control::REFERENCE);
    let aid = s
        .interp
        .actor_of_reference(&s.heap, reference)
        .expect("an actor");
    s.interp.pinned().push(reference);
    let reference = s.interp.pinned_roots().len() - 1;
    // The init turn has run once a request is answered.
    let method = s.compile("(self request: #yourself) value");
    let receiver = s.pin(reference);
    let process = s
        .interp
        .spawn(&mut s.heap, receiver, method, &[])
        .expect("spawn");
    let mut executor = Executor::new(&mut s.interp, &mut s.heap);
    let pid = executor.admit(process).expect("admitted");
    let run = executor.run_until(pid, Some(50_000_000), None);
    assert!(matches!(run, Run::Done(_)), "{what}: {run:?}");
    let (name, reporter, behaviour) = s
        .interp
        .ledger
        .with_actor(aid, |r| (r.name, r.reporter, r.behaviour))
        .expect("its record");
    let arguments = s.heap.slot(behaviour, 0);
    let found = [
        (
            actor_spec::NAME,
            name.is_reference() && s.text(name) == "given",
        ),
        (
            actor_spec::REPORTER,
            reporter == s.heap.slot(s.pin(pair), 2),
        ),
        (actor_spec::ARGUMENTS, arguments == s.interp.nil()),
    ];
    for (index, is_what_was_judged) in found {
        assert!(is_what_was_judged, "{what}: field {index} of the actor");
    }
    (written, false)
}

/// §15.12.1: what the creation request supplies is validated, and what was validated is what the actor
/// gets, whatever changes in the specification while the primitive runs. Every allocation collects, so
/// the moments run from before the primitive to after its last allocation.
#[test]
fn an_actor_gets_what_was_judged_of_its_specification() {
    use mt_core::layout::actor_spec::{ARGUMENTS, NAME, REPORTER};
    for (thing, field) in [
        ("Array with: 41", ARGUMENTS),
        ("41", NAME),
        ("41", REPORTER),
    ] {
        let outcomes: Vec<(bool, bool)> = std::thread::scope(|scope| {
            let runs: Vec<_> = (0..24)
                .map(|after| scope.spawn(move || create_while_a_field_changes(thing, field, after)))
                .collect();
            runs.into_iter()
                .map(|run| run.join().unwrap_or_else(|e| std::panic::resume_unwind(e)))
                .collect()
        });
        // Written before the reading it is refused, and written afterwards it has no effect.
        assert_eq!(outcomes[0], (true, true), "{thing} into {field}: early");
        assert!(
            outcomes.contains(&(true, false)),
            "{thing} into {field}: late, {outcomes:?}"
        );
    }
}

/// Three writers waiting under one read-only borrow of a storage of two cells, in this order: `W1`
/// and `W2` for slot 1, `W3` for slot 2. Cell 1 of the answered cells has the reference, cell 2
/// releases the borrower when it holds true, cells 3 to 5 get what the writers answer.
const TWO_SLOTS: &str = "| cells ref | cells := SharedStorage size: 5 initial: nil. \
     Task execute: [ \
        TaskScope run: [ :scope | | control | \
            control := SharedStorage managedSize: 2 initial: 0. \
            scope \
                fork: [ cells at: 1 put: false. \
                    [ (cells at: 2) == true ] whileFalse: [ Processor yield ]. #held ] \
                under: (BorrowRequest readOnly: control footprint). \
            [ (cells at: 1) isNil ] whileTrue: [ Processor yield ]. \
            cells at: 1 put: control readWrite ] ]. \
     [ (cells at: 1) isNil or: [ (cells at: 1) == false ] ] whileTrue: [ Processor yield ]. \
     ref := cells at: 1. \
     #(1 1 2) doWithIndex: [ :slot :k | \
        Task execute: [ Processor activeProcess name: 'W' , k printString. \
            cells at: k + 2 put: (ref awaitAt: slot put: k) ]. \
        [ RuntimeDiagnostics processes anySatisfy: [ :row | \
            (row at: 2) = ('W' , k printString) and: [ (row at: 5) == #access ] ] ] \
                whileFalse: [ Processor yield ] ]. \
     cells";

#[test]
fn a_write_that_a_mark_holds_back_keeps_the_turn_of_its_own_slot_and_of_no_other() {
    // §4.14.2, "Waiting order"; §16.8.2; ADR-019's amendments on the turn and on a transaction's
    // discards: the borrow has returned, and a transaction that conflicts keep discarding holds
    // back the first write, to slot 1. The write keeps its turn: the second one, to slot 1 too,
    // waits behind it. The third, to slot 2, is made meanwhile. When the pause ends, the first is
    // made and then the second. The transaction is the test's own, so its pause ends when the test
    // says so.
    use mt_authority::precedence::{Answer, HOLD_AFTER, Mark};
    use mt_core::layout::shared_reference as sr;
    let mut s = Session::open(5);
    let cells = match s.eval(TWO_SLOTS) {
        Run::Done(cells) => cells,
        other => panic!("the writers queue: {other:?}"),
    };
    s.interp.pinned().push(cells);
    let reference = match eval_on(&mut s, cells, "self at: 1") {
        Run::Done(reference) => reference,
        other => panic!("the reference: {other:?}"),
    };
    let storage = s.heap.slot(reference, sr::STORAGE);
    let precedence = Arc::clone(s.interp.authority.precedence());
    let age = mt_core::AttemptId(1 << 40);
    let nobody = mt_core::Pid(u64::MAX);
    assert_eq!(precedence.ask(age, nobody, HOLD_AFTER), Answer::Holds);
    let slot_one = mt_authority::tm::Location::Cell { storage, index: 0 };
    let mark = Mark::of_location(&s.interp.authority, s.heap.shared(), slot_one);
    precedence.blame(age, Some(mark));
    assert!(precedence.pauses().holds(), "the mark stands");
    let cells = *s.interp.pinned().last().expect("the cells are pinned");
    let waits = "[ :name :kind | RuntimeDiagnostics processes anySatisfy: [ :row | \
        (row at: 2) = name and: [ (row at: 5) == kind ] ] ]";
    assert_eq!(
        eval_on(
            &mut s,
            cells,
            &format!(
                "| waits | waits := {waits}. self at: 2 put: true. \
                 [ (self at: 5) isNil or: [ (waits value: 'W1' value: #precedence) not ] ] \
                    whileTrue: [ Processor yield ]. \
                 ((self at: 5) = 3 and: [ ((self at: 1) at: 2) = 3 and: [ ((self at: 1) at: 1) = 0 \
                    and: [ waits value: 'W2' value: #access ] ] ]) ifTrue: [ 1 ] ifFalse: [ 0 ]"
            )
        ),
        Run::Done(Oop::small_integer(1).unwrap()),
        "slot 2 is written; slot 1 is not, and its second writer waits for the first"
    );
    let mut ended = precedence.end(age).expect("the pause ends");
    s.sched.wake_all(&mut ended.held);
    let cells = *s.interp.pinned().last().expect("the cells are pinned");
    assert_eq!(
        eval_on(
            &mut s,
            cells,
            "[ (self at: 3) isNil or: [ (self at: 4) isNil ] ] whileTrue: [ Processor yield ]. \
             (self at: 3) * 100 + ((self at: 4) * 10) + ((self at: 1) at: 1)"
        ),
        Run::Done(Oop::small_integer(122).unwrap()),
        "the first, then the second"
    );
    assert_eq!(s.interp.authority.read().access_queues().queue_count(), 0);
    s.interp.pinned().pop();
}

#[cfg(debug_assertions)]
#[test]
fn an_access_whose_wait_cannot_be_recorded_is_resource_exhausted_and_leaves_nothing() {
    // §27.6.2, §4.14.2: a write that would wait under a borrow, its ticket denied at each
    // allocation it takes. The program gets `ResourceExhausted`, nothing is written, no queue is
    // left, and the borrow and later accesses go on as if it had not been made.
    let mut s = Session::open(6);
    let source = "| control ref flag answer | \
         control := SharedStorage managedSize: 1 initial: 0. \
         ref := control readWrite. \
         flag := SharedStorage size: 2 initial: false. \
         answer := SharedStorage size: 1 initial: 0. \
         TaskScope run: [ :scope | \
            scope \
                fork: [ flag at: 2 put: true. \
                    [ flag at: 1 ] whileFalse: [ Processor yield ]. #held ] \
                under: (BorrowRequest readOnly: control footprint). \
            [ flag at: 2 ] whileFalse: [ Processor yield ]. \
            Task execute: [ Processor activeProcess name: 'denied'. \
                answer at: 1 put: ([ ref awaitAt: 1 put: 5. 1 ] \
                    on: ResourceExhausted do: [ :e | e return: 2 ]) ]. \
            [ (answer at: 1) = 2 or: [ RuntimeDiagnostics processes anySatisfy: [ :row | \
                (row at: 2) = 'denied' and: [ (row at: 5) == #access ] ] ] ] \
                    whileFalse: [ Processor yield ]. \
            flag at: 1 put: true. \
            scope join. \
            [ (answer at: 1) = 0 ] whileTrue: [ Processor yield ] ]. \
         (answer at: 1) * 100 + ((ref at: 1) * 10) + (ref awaitAt: 1 put: 7)";
    let mut denied = 0;
    loop {
        mt_authority::deny_access_room(Some(denied));
        let answer = s.int(source);
        mt_authority::deny_access_room(None);
        let queues = s.interp.authority.read().access_queues().queue_count();
        assert_eq!(queues, 0, "allocation {denied}");
        if answer == 157 {
            break;
        }
        assert_eq!(answer, 207, "allocation {denied}");
        denied += 1;
    }
    assert_eq!(denied, 3, "each allocation was denied once");
}

#[cfg(debug_assertions)]
#[test]
fn an_access_to_a_shared_regions_object_whose_wait_cannot_be_recorded_leaves_nothing() {
    // §27.6.2, §4.14.5: an access inside a waiting-access selection, by a method's instruction and by a
    // primitive, a write and a read, its ticket denied at each allocation it takes. The program gets
    // `ResourceExhausted`, and everything goes on as if the access had not been made.
    let mut s = Session::open(6);
    for (access, left) in [
        ("slots a: 5", 5),
        ("slots a", 3),
        ("slots instVarAt: 1 put: 5", 5),
        ("slots instVarAt: 1", 3),
    ] {
        let source = format!(
            "| shared slots flag answer | \
             shared := SharedRegion create. \
             slots := shared allocateDuring: [ ConformanceRegionSlots a: 3 b: 4 ]. \
             flag := SharedStorage size: 2 initial: false. \
             answer := SharedStorage size: 1 initial: 0. \
             TaskScope run: [ :scope | \
                scope \
                    fork: [ flag at: 2 put: true. \
                        [ flag at: 1 ] whileFalse: [ Processor yield ]. #held ] \
                    under: (BorrowRequest exclusive: shared control wholeRegionFootprint). \
                [ flag at: 2 ] whileFalse: [ Processor yield ]. \
                Task execute: [ Processor activeProcess name: 'denied'. \
                    answer at: 1 put: ([ SharedRegion awaitAccessDuring: [ {access} ]. 1 ] \
                        on: ResourceExhausted do: [ :e | e return: 2 ]) ]. \
                [ (answer at: 1) = 2 or: [ RuntimeDiagnostics processes anySatisfy: [ :row | \
                    (row at: 2) = 'denied' and: [ (row at: 5) == #access ] ] ] ] \
                        whileFalse: [ Processor yield ]. \
                flag at: 1 put: true. \
                scope join. \
                [ (answer at: 1) = 0 ] whileTrue: [ Processor yield ] ]. \
             (answer at: 1) * 100 + ((SharedRegion awaitAccessDuring: [ slots a ]) * 10) \
                + (slots a: 7; a)"
        );
        let mut denied = 0;
        loop {
            mt_authority::deny_access_room(Some(denied));
            let answer = s.int(&source);
            mt_authority::deny_access_room(None);
            let queues = s.interp.authority.read().access_queues().queue_count();
            assert_eq!(queues, 0, "{access}, allocation {denied}");
            if answer == 107 + left * 10 {
                break;
            }
            assert_eq!(answer, 237, "{access}, allocation {denied}");
            denied += 1;
        }
        assert_eq!(denied, 3, "{access}: each allocation was denied once");
    }
}
