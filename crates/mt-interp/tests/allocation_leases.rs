//! Allocation leases over the kernel image built from `corpus/` (ADR-018 C; WS-A8): a lease
//! granted to a process through the interpreter's acceptance API (B.3) — the API WS-F3's forks
//! and collections call in round 2 — and used from Smalltalk through `AllocationLease
//! allocateDuring:`. The debug guards of `mt_heap::guard` and `Interpreter::alloc` are armed, so
//! an acceptance or a return that allocated would panic; every scenario also runs under collector
//! stress (a collection at every allocation). The image is built once per test binary.

use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock};

use mt_authority::{
    Access, AllocationGrantRequest, AuthorityContext, Coverage, Delegation, Domain, GrantRequest,
    RegionId, SubdivisionId, Trusted, read_slot_trusted, write_slot_trusted,
};
use mt_boot::{
    BootOptions, ValuesCompleter, build_image_bytes, compile_doit_into_image, open_image_bytes,
    plan_corpus,
};
use mt_core::layout::well_known_classes;
use mt_core::{LeaseIdx, Oop, Pid, Tag};
use mt_heap::{AllocRequest, Heap, HeapConfig, Roots};
use mt_interp::placeholders::region_control_object as rc;
use mt_interp::{
    CompileRequest, CompletionFailure, Executor, Host, HostError, Interpreter, PrimitiveRegistry,
    Run, ValueSemantics,
};
use mt_ledger::{GrantClass, Holder, LeaseKind, Plan};
use mt_process::Process;
use mt_sched::{Mode, Scheduler};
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

/// A host that keeps the transcript (unhandled-exception reports included).
struct ReportHost(Arc<Mutex<String>>);

impl Host for ReportHost {
    fn transcript_write(&mut self, bytes: &[u8]) {
        self.0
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
    fn open(stress: Option<u32>) -> Session {
        let opened =
            open_image_bytes(image_bytes(), HeapConfig::default().base).expect("the image opens");
        let persisted = opened.roots.clone();
        let heap = opened.heap;
        let values = Arc::new(opened.values);
        let sched = Arc::new(Scheduler::new(Mode::Reference { seed: 1 }).with_quantum(64));
        let mut interp = Interpreter::new(&heap);
        interp.set_registry(registry());
        mt_facilities::install(&mut interp);
        interp.set_scheduler(Arc::clone(&sched));
        interp.set_value_semantics(Box::new(Semantics(Arc::clone(&values))));
        let transcript = Arc::new(Mutex::new(String::new()));
        interp.set_host(Box::new(ReportHost(Arc::clone(&transcript))));
        interp
            .restore_actors(&heap, &persisted)
            .expect("the image's actors restore");
        if let Some(every) = stress {
            heap.set_gc_stress_every(every);
        }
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

    /// Compiles `source`, admits a process running it on `nil`, runs the executor until it
    /// settles (or every process waits) and answers the outcome together with the pid.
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
            (other, _) => panic!("{source}: {other:?}\n{}", self.transcript()),
        }
    }

    fn transcript(&self) -> String {
        self.transcript.lock().unwrap().clone()
    }

    /// The `OwnedRegion` regions process `pid` created, in creation order.
    fn owned_regions(&self, pid: Pid) -> Vec<RegionId> {
        (0..self.interp.authority.next_region_id())
            .map(RegionId)
            .filter(|&r| {
                self.interp.authority.region(r).map(|r| r.domain) == Some(Domain::Process(pid.0))
                    && !self.interp.authority.region_control(r).is_null()
            })
            .collect()
    }

    /// The `RegionDescriptor` of a region made by `OwnedRegion create`.
    fn region_descriptor(&self, region: RegionId) -> Oop {
        let control = self.interp.authority.region_control(region);
        read_slot_trusted(
            &self.heap,
            control,
            rc::PLACEHOLDER_DESCRIPTOR,
            Trusted::primitive(),
        )
        .unwrap()
    }

    /// The `index`-th registration (0-based) of a region made by `OwnedRegion create`.
    fn registration(&self, region: RegionId, index: usize) -> Oop {
        let control = self.interp.authority.region_control(region);
        let t = Trusted::primitive();
        let list = read_slot_trusted(&self.heap, control, rc::PLACEHOLDER_FOOTPRINTS, t).unwrap();
        read_slot_trusted(&self.heap, list, index, t).unwrap()
    }

    /// An `Array` in `process`'s home region holding `elements` (pinned oops, read afresh after
    /// the allocation): the receiver a test hands a holder.
    fn array_for(&mut self, process: &mut Process, pins: &[usize]) -> Oop {
        let class = self
            .interp
            .well_known_class(well_known_classes::ARRAY)
            .unwrap();
        let tag = process.authority.home_tag();
        let array = self
            .interp
            .alloc(
                &mut self.heap,
                process,
                AllocRequest::pointers(class, pins.len()).with_tag(tag),
            )
            .unwrap();
        for (i, &pin) in pins.iter().enumerate() {
            let element = self.interp.pinned()[pin];
            write_slot_trusted(&mut self.heap, array, i, element, Trusted::primitive()).unwrap();
        }
        array
    }
}

/// What a holder process was given: its pid, its ledger record and the leases of its plan.
struct Holding {
    pid: Pid,
    leases: Vec<LeaseIdx>,
    /// The pin of the holder's receiver Array `[handles..., extra pins...]`.
    receiver: usize,
    /// The pins of the allocation leases' handles.
    handles: Vec<usize>,
}

/// Accepts a plan for the not-yet-admitted `child` issued by the process `issuer_pid` (parked in
/// the scheduler): `borrows` and `allocations` validated, reserved and installed together (the
/// acceptance point, B.3), the handles of the allocation leases materialised and pinned, then
/// `child` armed to run the method pinned at `method_pin` on an Array of `[handles..., extra
/// pins...]`, admitted, and the ledger records accepted with the child's record as holder. Every
/// oop crosses the allocations here pinned.
#[allow(clippy::too_many_arguments)]
fn grant_and_admit(
    s: &mut Session,
    issuer_pid: Pid,
    mut child: Process,
    mut borrows: Vec<GrantRequest>,
    mut allocations: Vec<AllocationGrantRequest>,
    destination: Oop,
    method_pin: usize,
    extra_pins: &[usize],
) -> Holding {
    let child_pid = Pid(child.pid);
    let mut issuer: AuthorityContext = s
        .sched
        .with_process(issuer_pid, |p| p.authority.clone())
        .expect("the issuer waits in the scheduler");
    s.interp
        .validate_borrows(&issuer, &mut borrows)
        .verdict
        .expect("the borrows validate");
    s.interp
        .validate_allocations(&issuer, &mut allocations, &borrows)
        .expect("the allocations validate");
    let ledger = Arc::clone(&s.interp.ledger);
    let mut reservation = ledger
        .reserve(Plan {
            leases: (borrows.len() + allocations.len()) as u32,
            ..Plan::default()
        })
        .unwrap();
    s.interp.reserve_borrows(&issuer, &borrows);
    s.interp.reserve_allocations(&allocations).unwrap();
    s.interp
        .install_plan(&mut issuer, &mut borrows, &mut allocations, &reservation)
        .expect("the plan is accepted");
    // The issuer flushes its caches (B.3 step 4).
    s.sched.with_process(issuer_pid, |p| p.authority.flush());
    let leases: Vec<LeaseIdx> = reservation.lease_indices().to_vec();
    // The handles, pinned (the collector moves them at every allocation under stress).
    let destination_pin = s.interp.pinned().len();
    s.interp.pinned().push(destination);
    let mut pins = Vec::new();
    for (i, lease) in leases[borrows.len()..].iter().enumerate() {
        let name = s
            .interp
            .intern(&mut s.heap, &mut child, format!("growth{i}").as_bytes())
            .unwrap();
        let destination = s.interp.pinned()[destination_pin];
        let handle = s
            .interp
            .allocation_lease_handle(&mut s.heap, &mut child, *lease, name, destination)
            .unwrap();
        pins.push(s.interp.pinned().len());
        s.interp.pinned().push(handle);
    }
    let handles = pins.clone();
    pins.extend_from_slice(extra_pins);
    let receiver = s.array_for(&mut child, &pins);
    let receiver_pin = s.interp.pinned().len();
    s.interp.pinned().push(receiver);
    let method = s.interp.pinned()[method_pin];
    s.interp
        .continue_with(&s.heap, &mut child, receiver, method, &[])
        .unwrap();
    child.authority.leases.extend_from_slice(&leases);
    let mut executor = Executor::new(&mut s.interp, &mut s.heap);
    executor.admit(child).unwrap();
    let idx = s
        .sched
        .with_process(child_pid, |p| p.child)
        .flatten()
        .expect("the holder's record");
    s.interp
        .accept_borrows(&issuer, &borrows, &mut reservation, |_| Holder::Child(idx));
    s.interp
        .accept_allocations(&issuer, &allocations, &mut reservation, |_| {
            Holder::Child(idx)
        });
    drop(reservation);
    Holding {
        pid: child_pid,
        leases,
        receiver: receiver_pin,
        handles,
    }
}

/// Admits a process without leases running the method pinned at `method_pin` on an Array of the
/// pinned `pins`, and answers its pid.
fn admit_plain(s: &mut Session, method_pin: usize, pins: &[usize]) -> Pid {
    let mut process = s.interp.new_process(&mut s.heap).unwrap();
    let receiver = s.array_for(&mut process, pins);
    let method = s.interp.pinned()[method_pin];
    s.interp
        .continue_with(&s.heap, &mut process, receiver, method, &[])
        .unwrap();
    let mut executor = Executor::new(&mut s.interp, &mut s.heap);
    executor.admit(process).unwrap()
}

/// Pins `oop` and answers its pin.
fn pin(s: &mut Session, oop: Oop) -> usize {
    s.interp.pinned().push(oop);
    s.interp.pinned().len() - 1
}

/// Runs the executor until `pid` settles or every process waits.
fn run(s: &mut Session, pid: Pid) -> Run {
    let mut executor = Executor::new(&mut s.interp, &mut s.heap);
    executor.run_until(pid, Some(50_000_000), None)
}

/// Releases the processes awaiting the checkpoint `name`.
fn release(s: &mut Session, name: &str) {
    assert_eq!(s.int(&format!("Checkpoint reach: #{name}. 0")), 0);
}

/// Whether `ctx` may read objects tagged `tag` (the slow path's verdict).
fn reads(s: &Session, ctx: &AuthorityContext, tag: Tag) -> bool {
    s.interp
        .authority
        .read()
        .verdict(ctx, tag, Access::Read)
        .is_ok()
}

/// The authority context of the process `pid`, waiting in the scheduler.
fn context_of(s: &Session, pid: Pid) -> AuthorityContext {
    s.sched
        .with_process(pid, |p| p.authority.clone())
        .expect("the process waits in the scheduler")
}

/// The checks of a Smalltalk Array of Booleans as a bit string, first element highest.
const FOLD: &str = "inject: 0 into: [ :acc :each | acc * 2 + (each ifTrue: [ 1 ] ifFalse: [ 0 ]) ]";

#[test]
fn an_allocation_lease_makes_the_holders_allocations_fresh_destination_storage() {
    allocation_lease_scenario(None);
}

#[test]
fn an_allocation_lease_survives_collector_stress() {
    allocation_lease_scenario(Some(1));
}

/// ADR-018 C.1–C.3 (slice A8.1): the owner of an `OwnedRegion` lends a slot of an Array in it
/// exclusively and grants an allocation lease into the region, in one plan. The holder allocates
/// under the lease — constructors included — and installs a fresh node into the lent slot; its
/// other allocations stay its own; the objects the runtime creates for it stay in its home region;
/// child-private references are refused before they enter fresh storage, by a bytecode store, a
/// constructor and a primitive's fill. While the lease lives only its holder reaches the fresh
/// storage; the settlement returns both leases, and the owner then reads the installed graph.
fn allocation_lease_scenario(stress: Option<u32>) {
    let mut s = Session::open(stress);
    let (run, owner_pid) = s.eval(&format!(
        "| r existing slots fp | \
         r := OwnedRegion create. \
         existing := r allocateDuring: [ Array new: 1 ]. \
         slots := r allocateDuring: [ Array new: 1 ]. \
         fp := r registerRangeOf: slots from: 1 length: 1. \
         Checkpoint await: #leased. \
         {{ (slots at: 1) class == Array. \
            ((slots at: 1) at: 1) class == Array. \
            ((slots at: 1) at: 2) isNil. \
            ([ (slots at: 1) at: 2 put: existing. true ] on: OwnershipError do: [ :e | e return: false ]) }} {FOLD}"
    ));
    assert!(matches!(run, Run::Deadlock(_)), "{run:?}");
    let region = s.owned_regions(owner_pid)[0];
    let slots_fp = s.registration(region, 0);
    let resolved = s.interp.footprint_coverage(&s.heap, slots_fp).unwrap();
    let slots = match resolved.coverage {
        Coverage::Range { target, .. } => target,
        ref other => panic!("{other:?}"),
    };
    let slots_pin = s.interp.pinned().len();
    s.interp.pinned().push(slots);
    // The holder: `self` is { the lease. the lent slots }.
    let method = s.compile(&format!(
        "| lease slots node made outside closure holder value checks r2 a2 spec | \
         lease := self at: 1. slots := self at: 2. \
         node := lease allocateDuring: [ Array new: 2 ]. \
         made := lease allocateDuring: [ OrderedCollection new add: 3; yourself ]. \
         value := lease allocateDuring: [ Association key: #k value: 3 ]. \
         outside := Array new: 1. \
         holder := Array with: outside. \
         closure := lease allocateDuring: [ [ 42 ] ]. \
         r2 := OwnedRegion create. \
         a2 := r2 allocateDuring: [ Array new: 2 ]. \
         spec := {{ {{ a2. 1. 1 }} }}. \
         node at: 1 put: (lease allocateDuring: [ Array new: 1 ]). \
         slots at: 1 put: node. \
         checks := {{ \
           ([ node at: 2 put: outside. false ] on: BoundaryViolation do: [ :e | e return: true ]). \
           ([ lease allocateDuring: [ Association key: outside value: 1 ]. false ] on: BoundaryViolation do: [ :e | e return: true ]). \
           ([ lease allocateDuring: [ holder shallowCopy ]. false ] on: BoundaryViolation do: [ :e | e return: true ]). \
           (lease allocateDuring: [ (Array with: 1 with: node) shallowCopy ]) size = 2. \
           ([ lease allocateDuring: [ outside fooBar ]. false ] on: MessageNotUnderstood do: [ :e | e return: true ]). \
           (lease allocateDuring: [ AllocationDomain current == lease ]). \
           AllocationDomain current isNil. \
           ([ node at: 2 put: closure. false ] on: BoundaryViolation do: [ :e | e return: true ]). \
           value isCompleted. \
           (made includes: 3). \
           ((lease allocateDuring: [ [ :x | x + 1 ] asSafeCallable ]) value: 2) = 3. \
           ([ lease allocateDuring: [ Error new signal: 'inside' ]. false ] on: Error do: [ :e | e return: e messageText = 'inside' ]). \
           (lease allocateDuring: [ (r2 registerDisjointRanges: spec) size = 1 and: [ r2 registeredFootprints size = 1 ] ]). \
           (lease allocateDuring: [ | r3 | r3 := OwnedRegion create. (TransferUnit define: r3) notNil ]). \
           (lease allocateDuring: [ (Object >> #printString) pragmas ]) isArray }}. \
         {{ checks {FOLD}. node. made. outside. closure. value }}"
    ));
    let method_pin = s.interp.pinned().len();
    s.interp.pinned().push(method);
    let child = s.interp.new_process(&mut s.heap).unwrap();
    let child_pid = Pid(child.pid);
    // Every oop is read afresh after the last allocation before the acceptance (the collector
    // moves the image's objects too, B.3).
    let destination = s.region_descriptor(region);
    let footprint = s
        .interp
        .footprint_coverage(&s.heap, s.registration(region, 0))
        .unwrap();
    let borrows = vec![GrantRequest {
        kind: LeaseKind::Exclusive,
        class: GrantClass::Ordinary,
        delegation: Delegation::None,
        footprint: footprint.footprint,
        region: footprint.region,
        coverage: footprint.coverage,
        holder: child_pid,
        parent: None,
        manager: false,
    }];
    let allocations = vec![AllocationGrantRequest::into(child_pid, region)];
    let holding = grant_and_admit(
        &mut s,
        owner_pid,
        child,
        borrows,
        allocations,
        destination,
        method_pin,
        &[slots_pin],
    );
    let lease = holding.leases[1];
    let fresh = s
        .interp
        .authority
        .read()
        .allocation_lease(lease)
        .expect("the lease lives")
        .fresh;
    assert_eq!(s.interp.ledger.counts().leases, 2);
    // The owner's alias into fresh storage faults while the lease lives; its region's other
    // storage stays its own (B.4 step 2).
    let owner_ctx = s
        .sched
        .with_process(owner_pid, |p| p.authority.clone())
        .unwrap();
    assert!(
        s.interp
            .authority
            .read()
            .verdict(&owner_ctx, fresh.tag(), Access::Read)
            .is_err()
    );
    let mut executor = Executor::new(&mut s.interp, &mut s.heap);
    let result = match executor.run_until(holding.pid, Some(50_000_000), None) {
        Run::Done(v) => v,
        other => panic!("the holder: {other:?}\n{}", s.transcript()),
    };
    let t = Trusted::primitive();
    let slot = |s: &Session, i| read_slot_trusted(&s.heap, result, i, t).unwrap();
    assert_eq!(
        slot(&s, 0),
        Oop::small_integer(0b111_1111_1111_1111).unwrap(),
        "every holder check (bit 14 first)\n{}",
        s.transcript()
    );
    let home = s
        .sched
        .with_process(holding.pid, |p| p.authority.home_tag());
    let tag_of = |s: &Session, i| s.heap.tag(slot(s, i));
    assert_eq!(
        tag_of(&s, 1),
        fresh.tag(),
        "allocated under the lease (F-34.3-093)"
    );
    assert_eq!(
        tag_of(&s, 2),
        fresh.tag(),
        "a constructor inherits the selection (F-34.3-094)"
    );
    let made_storage = read_slot_trusted(&s.heap, slot(&s, 2), 0, t).unwrap();
    assert_eq!(
        s.heap.tag(made_storage),
        fresh.tag(),
        "and so does its internal storage"
    );
    assert_eq!(
        tag_of(&s, 5),
        Tag::VALUE,
        "a value constructed under the lease completes"
    );
    let _ = home;
    assert_ne!(
        tag_of(&s, 3),
        fresh.tag(),
        "allocations outside the block stay the holder's (F-34.3-095)"
    );
    assert_ne!(
        tag_of(&s, 4),
        fresh.tag(),
        "a closure is the runtime's: never fresh (C.2)"
    );
    assert_eq!(
        tag_of(&s, 3),
        tag_of(&s, 4),
        "both in the holder's home region"
    );
    // The settlement returned both leases (D.3): the fresh storage consolidated into the region.
    assert_eq!(s.interp.ledger.counts().leases, 0);
    assert!(s.interp.authority.read().allocation_lease(lease).is_none());
    assert!(
        s.interp
            .authority
            .read()
            .verdict(&owner_ctx, fresh.tag(), Access::Read)
            .is_ok()
    );
    // The owner reads the installed graph: destination-owned, identity unchanged.
    assert_eq!(s.int("Checkpoint reach: #leased. 0"), 0);
    let mut executor = Executor::new(&mut s.interp, &mut s.heap);
    assert_eq!(
        executor.run_until(owner_pid, Some(50_000_000), None),
        Run::Done(Oop::small_integer(0b1111).unwrap()),
        "every owner check\n{}",
        s.transcript()
    );
    let _ = SubdivisionId(0);
}

#[test]
fn a_returned_descendant_consolidates_into_its_issuer() {
    consolidation_scenario(None);
}

#[test]
fn consolidation_survives_collector_stress() {
    consolidation_scenario(Some(1));
}

/// ADR-018 C.1, C.4, B.4 (slice A8.2; §4.22.3–4.22.7, F-34.3-162 to F-34.3-165): the owner grants
/// a builder a lease, the builder (parked) issues a descendant lease to a grandchild,
/// which allocates a node under it. While the descendant lease lives only the grandchild reaches
/// the node — not the builder, not the owner —; the node is nevertheless an admissible result for
/// the builder, which holds the lease it descends from (`validate_result`'s ancestry), and for the
/// owner. When the grandchild settles its lease returns and the node consolidates into the
/// builder's lease: the builder writes it, the owner is still excluded; when the builder settles,
/// the owner reaches the whole surviving graph.
fn consolidation_scenario(stress: Option<u32>) {
    let mut s = Session::open(stress);
    let (run0, owner_pid) = s.eval(&format!(
        "| r m | \
         r := OwnedRegion create. \
         m := r allocateDuring: [ Array new: 1 ]. \
         r registerRangeOf: m from: 1 length: 1. \
         Checkpoint await: #owner. \
         {{ ((m at: 1) at: 1) = 8. ((m at: 1) at: 1 put: 9; at: 1) = 9 }} {FOLD}"
    ));
    assert!(matches!(run0, Run::Deadlock(_)), "{run0:?}");
    let region = s.owned_regions(owner_pid)[0];
    let nil = s.interp.nil();
    let nil_pin = pin(&mut s, nil);
    // The builder: `self` is { its lease. the node, once handed over }.
    let builder_method = s.compile(&format!(
        "| lease checks | \
         lease := self at: 1. \
         checks := OrderedCollection new. \
         checks add: lease isDelegable. \
         Checkpoint await: #b1. \
         checks add: ([ (self at: 2) at: 1 ] on: OwnershipError do: [ :e | e return: #fault ]) == #fault. \
         Checkpoint await: #b2. \
         checks add: ((self at: 2) at: 1) = 7. \
         checks add: (((self at: 2) at: 1 put: 8; at: 1) = 8). \
         checks {FOLD}"
    ));
    let builder_pin = pin(&mut s, builder_method);
    let builder = s.interp.new_process(&mut s.heap).unwrap();
    let builder_pid = Pid(builder.pid);
    let destination = s.region_descriptor(region);
    let b = grant_and_admit(
        &mut s,
        owner_pid,
        builder,
        vec![],
        vec![AllocationGrantRequest::into(builder_pid, region)],
        destination,
        builder_pin,
        &[nil_pin],
    );
    let l1 = b.leases[0];
    assert!(matches!(run(&mut s, builder_pid), Run::Deadlock(_)));
    // The grandchild, under a lease the parked builder redelegates.
    let grandchild_method = s.compile(
        "| lease node | \
         lease := self at: 1. \
         node := lease allocateDuring: [ Array new: 1 ]. \
         node at: 1 put: 7. \
         self at: 2 put: node. \
         Checkpoint await: #g. \
         lease isReturned ifTrue: [ 1 ] ifFalse: [ 0 ]",
    );
    let grandchild_pin = pin(&mut s, grandchild_method);
    let grandchild = s.interp.new_process(&mut s.heap).unwrap();
    let grandchild_pid = Pid(grandchild.pid);
    let destination = s.region_descriptor(region);
    let g = grant_and_admit(
        &mut s,
        builder_pid,
        grandchild,
        vec![],
        vec![AllocationGrantRequest::from_lease(grandchild_pid, l1)],
        destination,
        grandchild_pin,
        &[nil_pin],
    );
    let l2 = g.leases[0];
    assert_eq!(
        s.interp.ledger.lease(l2).unwrap().parent,
        Some(l1),
        "the lease tree"
    );
    assert!(matches!(run(&mut s, grandchild_pid), Run::Deadlock(_)));
    // The node, handed to the builder and to the owner as structured results would be.
    let t = Trusted::primitive();
    let receiver = s.interp.pinned()[g.receiver];
    let node = read_slot_trusted(&s.heap, receiver, 1, t).unwrap();
    let node_tag = s.heap.tag(node);
    let fresh2 = s
        .interp
        .authority
        .read()
        .allocation_lease(l2)
        .unwrap()
        .fresh;
    assert_eq!(node_tag, fresh2.tag());
    let (owner_ctx, builder_ctx, grandchild_ctx) = (
        context_of(&s, owner_pid),
        context_of(&s, builder_pid),
        context_of(&s, grandchild_pid),
    );
    assert!(reads(&s, &grandchild_ctx, node_tag));
    assert!(!reads(&s, &builder_ctx, node_tag), "F-34.3-162");
    assert!(!reads(&s, &owner_ctx, node_tag));
    let principal = |pid: Pid| mt_authority::Principal::process(pid.0);
    assert_eq!(
        mt_authority::validate_result(&s.heap, &s.interp.authority, node, principal(builder_pid))
            .verdict,
        Ok(()),
        "fresh storage descending from a lease the invoker holds (B.4, E.7)"
    );
    assert_eq!(
        mt_authority::validate_result(&s.heap, &s.interp.authority, node, principal(owner_pid))
            .verdict,
        Ok(()),
        "the destination's own domain"
    );
    assert!(
        mt_authority::validate_result(&s.heap, &s.interp.authority, node, principal(Pid(1 << 40)))
            .verdict
            .is_err(),
        "anyone else"
    );
    let builder_receiver = s.interp.pinned()[b.receiver];
    write_slot_trusted(&mut s.heap, builder_receiver, 1, node, t).unwrap();
    let mailbox = match s
        .interp
        .footprint_coverage(&s.heap, s.registration(region, 0))
        .unwrap()
        .coverage
    {
        Coverage::Range { target, .. } => target,
        ref other => panic!("{other:?}"),
    };
    write_slot_trusted(&mut s.heap, mailbox, 0, node, t).unwrap();
    // The builder faults on the node; the grandchild settles and its lease returns.
    release(&mut s, "b1");
    assert!(matches!(run(&mut s, builder_pid), Run::Deadlock(_)));
    release(&mut s, "g");
    assert_eq!(
        run(&mut s, grandchild_pid),
        Run::Done(Oop::small_integer(0).unwrap())
    );
    assert_eq!(s.interp.ledger.counts().leases, 1);
    assert!(s.interp.authority.read().allocation_lease(l2).is_none());
    assert!(
        reads(&s, &builder_ctx, node_tag),
        "consolidated (F-34.3-164)"
    );
    assert!(
        !reads(&s, &owner_ctx, node_tag),
        "until the outermost return (F-34.3-165)"
    );
    // The builder writes the consolidated node and settles: the owner reaches everything.
    release(&mut s, "b2");
    assert_eq!(
        run(&mut s, builder_pid),
        Run::Done(Oop::small_integer(0b1111).unwrap()),
        "every builder check\n{}",
        s.transcript()
    );
    assert_eq!(s.interp.ledger.counts().leases, 0);
    assert!(reads(&s, &owner_ctx, node_tag));
    release(&mut s, "owner");
    assert_eq!(
        run(&mut s, owner_pid),
        Run::Done(Oop::small_integer(0b11).unwrap()),
        "every owner check\n{}",
        s.transcript()
    );
}

#[test]
fn an_explicit_return_waits_for_the_leases_issued_beneath_it() {
    explicit_return_scenario(None);
}

#[test]
fn an_explicit_return_survives_collector_stress() {
    explicit_return_scenario(Some(1));
}

/// ADR-018 B.6, C.4 (slice A8.2; §4.16.1, §4.22.6): a builder returns its lease while a lease it
/// redelegated lives. The return parks on `WaitReason::Lease` with cancellation masked; a
/// cancellation requested meanwhile wakes it, is not delivered and does not abandon the return;
/// once the grandchild has settled the return completes, and only then is the cancellation
/// delivered — the builder's `ensure:` block finds the lease returned.
fn explicit_return_scenario(stress: Option<u32>) {
    let mut s = Session::open(stress);
    let (run0, owner_pid) = s.eval("| r | r := OwnedRegion create. Checkpoint await: #owner. 0");
    assert!(matches!(run0, Run::Deadlock(_)), "{run0:?}");
    let region = s.owned_regions(owner_pid)[0];
    let nil = s.interp.nil();
    let nil_pin = pin(&mut s, nil);
    let builder_method = s.compile(
        "| lease | \
         lease := self at: 1. \
         Checkpoint await: #b1. \
         [ lease return. self at: 2 put: #completed ] ensure: [ self at: 3 put: lease isReturned ]. \
         #notCancelled",
    );
    let builder_pin = pin(&mut s, builder_method);
    let builder = s.interp.new_process(&mut s.heap).unwrap();
    let builder_pid = Pid(builder.pid);
    let destination = s.region_descriptor(region);
    let b = grant_and_admit(
        &mut s,
        owner_pid,
        builder,
        vec![],
        vec![AllocationGrantRequest::into(builder_pid, region)],
        destination,
        builder_pin,
        &[nil_pin, nil_pin],
    );
    let l1 = b.leases[0];
    assert!(matches!(run(&mut s, builder_pid), Run::Deadlock(_)));
    let grandchild_method = s.compile(
        "| node | node := (self at: 1) allocateDuring: [ Array new: 1 ]. Checkpoint await: #g. 0",
    );
    let grandchild_pin = pin(&mut s, grandchild_method);
    let grandchild = s.interp.new_process(&mut s.heap).unwrap();
    let grandchild_pid = Pid(grandchild.pid);
    let destination = s.region_descriptor(region);
    grant_and_admit(
        &mut s,
        builder_pid,
        grandchild,
        vec![],
        vec![AllocationGrantRequest::from_lease(grandchild_pid, l1)],
        destination,
        grandchild_pin,
        &[],
    );
    assert!(matches!(run(&mut s, grandchild_pid), Run::Deadlock(_)));
    // The builder starts its return and waits for the grandchild's lease, masked.
    release(&mut s, "b1");
    assert!(matches!(run(&mut s, builder_pid), Run::Deadlock(_)));
    let waiting = |s: &Session| {
        s.sched
            .with_process(builder_pid, |p| (p.wait_edge, p.cancel.mask_depth))
            .unwrap()
    };
    assert_eq!(
        waiting(&s),
        (Some(mt_process::WaitReason::Lease(l1)), 1),
        "parked on its own lease, cancellation masked (§4.16.1)"
    );
    assert_eq!(
        s.interp.ledger.lease(l1).unwrap().state,
        mt_ledger::LeaseState::Returning
    );
    // A cancellation request wakes it; the re-executed return parks again, undelivered.
    s.sched
        .with_process(builder_pid, |p| p.cancel.request())
        .unwrap();
    s.sched.wake(builder_pid);
    assert!(matches!(run(&mut s, builder_pid), Run::Deadlock(_)));
    assert_eq!(waiting(&s), (Some(mt_process::WaitReason::Lease(l1)), 1));
    // The grandchild settles: its lease returns, the builder's return completes, and then the
    // pending cancellation is delivered.
    release(&mut s, "g");
    assert_eq!(
        run(&mut s, grandchild_pid),
        Run::Done(Oop::small_integer(0).unwrap())
    );
    assert_eq!(
        run(&mut s, builder_pid),
        Run::Terminated(mt_process::Termination::Cancelled),
        "the request stayed pending through the return (§4.16.1)\n{}",
        s.transcript()
    );
    let t = Trusted::primitive();
    let receiver = s.interp.pinned()[b.receiver];
    assert_eq!(
        read_slot_trusted(&s.heap, receiver, 2, t).unwrap(),
        s.interp.true_object(),
        "the cleanup ran after the return completed"
    );
    assert_eq!(s.interp.ledger.counts().leases, 0);
    assert!(s.interp.authority.read().allocation_lease(l1).is_none());
}

#[test]
fn an_allocation_lease_is_its_holders_alone() {
    holder_scenario(None);
}

#[test]
fn an_allocation_lease_is_its_holders_alone_under_collector_stress() {
    holder_scenario(Some(1));
}

/// ADR-018 B.6, C.2, A9.3 (slice A8.2; §4.16.1, §4.21.4, §4.21.9, §4.22.2, §4.22.3; F-34.3-160,
/// F-34.3-504): another process holding a copy of the handle can neither select, return nor
/// inspect the lease; its holder inspects it, cannot return it while an `allocateDuring:` of it
/// runs (`OwnershipError`, the lease untouched), returns it
/// explicitly — after which its retained alias into its fresh storage faults, the storage being
/// the destination owner's —, and returns it again as a no-op.
fn holder_scenario(stress: Option<u32>) {
    let mut s = Session::open(stress);
    let (run0, owner_pid) = s.eval("| r | r := OwnedRegion create. Checkpoint await: #owner. 0");
    assert!(matches!(run0, Run::Deadlock(_)), "{run0:?}");
    let region = s.owned_regions(owner_pid)[0];
    let destination = s.region_descriptor(region);
    let destination_pin = pin(&mut s, destination);
    let holder_method = s.compile(&format!(
        "| lease node checks | \
         lease := self at: 1. \
         Checkpoint await: #holder. \
         node := lease allocateDuring: [ Array new: 1 ]. \
         checks := {{ \
           lease isReturned not. \
           lease isDelegable. \
           lease destination == (self at: 2). \
           (lease allocateDuring: [ [ lease return. false ] on: OwnershipError do: [ :e | e return: true ] ]). \
           lease isReturned not. \
           lease return == lease. \
           lease isReturned. \
           ([ node at: 1 ] on: OwnershipError do: [ :e | e return: #fault ]) == #fault. \
           ([ lease allocateDuring: [ Array new: 1 ] ] on: OwnershipError do: [ :e | e return: #fault ]) == #fault. \
           lease isDelegable. \
           lease return == lease. \
           lease destination == (self at: 2) }}. \
         checks {FOLD}"
    ));
    let holder_pin = pin(&mut s, holder_method);
    let holder = s.interp.new_process(&mut s.heap).unwrap();
    let holder_pid = Pid(holder.pid);
    let destination = s.interp.pinned()[destination_pin];
    let h = grant_and_admit(
        &mut s,
        owner_pid,
        holder,
        vec![],
        vec![AllocationGrantRequest::into(holder_pid, region)],
        destination,
        holder_pin,
        &[destination_pin],
    );
    // A copy of the handle in another process's hands (F-34.3-160): unusable.
    let stranger_method = s.compile(&format!(
        "| lease | lease := self at: 1. \
         {{ ([ lease allocateDuring: [ Array new: 1 ] ] on: OwnershipError do: [ :e | e return: #fault ]) == #fault. \
            ([ lease return ] on: OwnershipError do: [ :e | e return: #fault ]) == #fault. \
            ([ lease isReturned ] on: OwnershipError do: [ :e | e return: #fault ]) == #fault. \
            ([ lease isDelegable ] on: OwnershipError do: [ :e | e return: #fault ]) == #fault }} {FOLD}"
    ));
    let stranger_pin = pin(&mut s, stranger_method);
    let stranger = admit_plain(&mut s, stranger_pin, &[h.handles[0]]);
    assert_eq!(
        run(&mut s, stranger),
        Run::Done(Oop::small_integer(0b1111).unwrap()),
        "every stranger check\n{}",
        s.transcript()
    );
    assert_eq!(s.interp.ledger.counts().leases, 1, "the lease is untouched");
    release(&mut s, "holder");
    assert_eq!(
        run(&mut s, h.pid),
        Run::Done(Oop::small_integer(0b1111_1111_1111).unwrap()),
        "every holder check (bit 11 first)\n{}",
        s.transcript()
    );
    assert_eq!(s.interp.ledger.counts().leases, 0);
}

#[test]
fn a_quota_bounds_a_whole_lease_tree_and_exhaustion_is_an_exception() {
    quota_scenario(None);
}

#[test]
fn a_quota_survives_collector_stress() {
    quota_scenario(Some(1));
}

/// ADR-018 C.6 (slice A8.3; §4.22.2, §27.6.1, §27.6.5; F-34.3-171): the owner builds `(AllocationRequest
/// into: r named: #growth) withQuota: 100` in Smalltalk, and the acceptance
/// resolves it (`resolve_allocation_request`). The builder and a grandchild under a redelegated
/// lease charge the one counter of the root lease, so the quota is not multiplied; an allocation
/// beyond what is left signals `ResourceExhausted` in the allocating process — caught like any
/// exception — and charges nothing; allocations outside the lease are not charged.
fn quota_scenario(stress: Option<u32>) {
    let mut s = Session::open(stress);
    let (run0, owner_pid) = s.eval(
        "| r m | \
         r := OwnedRegion create. \
         m := r allocateDuring: [ Array new: 1 ]. \
         r registerRangeOf: m from: 1 length: 1. \
         m at: 1 put: ((AllocationRequest into: r named: #growth) withQuota: 100). \
         Checkpoint await: #owner. \
         0",
    );
    assert!(matches!(run0, Run::Deadlock(_)), "{run0:?}");
    let region = s.owned_regions(owner_pid)[0];
    let builder_method = s.compile(&format!(
        "| lease checks a b | \
         lease := self at: 1. \
         checks := OrderedCollection new. \
         a := lease allocateDuring: [ Array new: 30 ]. \
         Checkpoint await: #b1. \
         checks add: ([ lease allocateDuring: [ Array new: 40 ] ] on: ResourceExhausted do: [ :e | e return: #exhausted ]) == #exhausted. \
         b := lease allocateDuring: [ Array new: 30 ]. \
         checks add: b size = 30. \
         checks add: ([ lease allocateDuring: [ Array new: 3 ] ] on: ResourceExhausted do: [ :e | e return: #exhausted ]) == #exhausted. \
         checks add: (lease allocateDuring: [ Array new: 2 ]) size = 2. \
         checks add: ([ lease allocateDuring: [ Array new: 0 ] ] on: ResourceExhausted do: [ :e | e return: #exhausted ]) == #exhausted. \
         checks add: (Array new: 1000) size = 1000. \
         checks {FOLD}"
    ));
    let builder_pin = pin(&mut s, builder_method);
    let builder = s.interp.new_process(&mut s.heap).unwrap();
    let builder_pid = Pid(builder.pid);
    // The owner's request, resolved for the builder after the last allocation before acceptance.
    let mailbox = match s
        .interp
        .footprint_coverage(&s.heap, s.registration(region, 0))
        .unwrap()
        .coverage
    {
        Coverage::Range { target, .. } => target,
        ref other => panic!("{other:?}"),
    };
    let request = read_slot_trusted(&s.heap, mailbox, 0, Trusted::primitive()).unwrap();
    let (resolved, name) = s
        .interp
        .resolve_allocation_request(&s.heap, builder_pid, request)
        .unwrap();
    assert_eq!(
        (resolved.destination, resolved.delegable, resolved.quota),
        (Some(region), true, Some(100))
    );
    assert_eq!(name, s.interp.symbol_named(&s.heap, "growth").unwrap());
    let destination = s.region_descriptor(region);
    let b = grant_and_admit(
        &mut s,
        owner_pid,
        builder,
        vec![],
        vec![resolved],
        destination,
        builder_pin,
        &[],
    );
    let l1 = b.leases[0];
    assert_eq!(s.interp.ledger.quota_lease(l1), Some(l1));
    assert!(matches!(run(&mut s, builder_pid), Run::Deadlock(_)));
    assert_eq!(
        s.interp.ledger.quota_remaining(l1),
        Some(68),
        "32 words charged"
    );
    // A grandchild under a redelegated lease charges the same counter.
    let grandchild_method = s.compile(&format!(
        "| lease | lease := self at: 1. \
         {{ (lease allocateDuring: [ Array new: 30 ]) size = 30. \
            ([ lease allocateDuring: [ Array new: 40 ] ] on: ResourceExhausted do: [ :e | e return: #exhausted ]) == #exhausted }} {FOLD}"
    ));
    let grandchild_pin = pin(&mut s, grandchild_method);
    let grandchild = s.interp.new_process(&mut s.heap).unwrap();
    let grandchild_pid = Pid(grandchild.pid);
    let destination = s.region_descriptor(region);
    let g = grant_and_admit(
        &mut s,
        builder_pid,
        grandchild,
        vec![],
        vec![AllocationGrantRequest::from_lease(grandchild_pid, l1)],
        destination,
        grandchild_pin,
        &[],
    );
    assert_eq!(s.interp.ledger.quota_lease(g.leases[0]), Some(l1));
    assert_eq!(
        run(&mut s, grandchild_pid),
        Run::Done(Oop::small_integer(0b11).unwrap()),
        "every grandchild check\n{}",
        s.transcript()
    );
    assert_eq!(
        s.interp.ledger.quota_remaining(l1),
        Some(36),
        "one counter for the tree; the refused allocation charged nothing"
    );
    release(&mut s, "b1");
    assert_eq!(
        run(&mut s, builder_pid),
        Run::Done(Oop::small_integer(0b11_1111).unwrap()),
        "every builder check\n{}",
        s.transcript()
    );
    assert_eq!(s.interp.ledger.counts().leases, 0);
}

#[test]
fn a_heap_refusal_under_a_lease_signals_the_reserved_exception() {
    heap_refusal_scenario(None);
}

#[test]
fn a_heap_refusal_survives_collector_stress() {
    heap_refusal_scenario(Some(1));
}

/// ADR-018 C.6 (slice A8.3; §27.6.5): the heap refuses an allocation under an unquoted lease (a
/// length beyond its limit). The holder's reserved `ResourceExhausted` — allocated in its home
/// region when it selected the lease — is signalled without allocating it; the next selection
/// reserves another, so a second refusal signals a different instance; the holder goes on
/// allocating. The same allocation outside any lease stays the fatal error it was (D.6).
fn heap_refusal_scenario(stress: Option<u32>) {
    let mut s = Session::open(stress);
    let (run0, owner_pid) = s.eval("| r | r := OwnedRegion create. Checkpoint await: #owner. 0");
    assert!(matches!(run0, Run::Deadlock(_)), "{run0:?}");
    let region = s.owned_regions(owner_pid)[0];
    let holder_method = s.compile(&format!(
        "| lease e1 e2 | \
         lease := self at: 1. \
         lease allocateDuring: [ nil ]. \
         Checkpoint await: #armed. \
         e1 := [ lease allocateDuring: [ Array new: (1 bitShift: 41) ] ] on: ResourceExhausted do: [ :e | e return: e ]. \
         self at: 2 put: e1. \
         e2 := [ lease allocateDuring: [ Array new: (1 bitShift: 41) ] ] on: ResourceExhausted do: [ :e | e return: e ]. \
         {{ e1 class == ResourceExhausted. \
            e2 class == ResourceExhausted. \
            e1 ~~ e2. \
            (e1 messageText includesSubstring: 'heap refused'). \
            (lease allocateDuring: [ Array new: 2 ]) size = 2 }} {FOLD}"
    ));
    let holder_pin = pin(&mut s, holder_method);
    let nil = s.interp.nil();
    let nil_pin = pin(&mut s, nil);
    let holder = s.interp.new_process(&mut s.heap).unwrap();
    let holder_pid = Pid(holder.pid);
    let destination = s.region_descriptor(region);
    let h = grant_and_admit(
        &mut s,
        owner_pid,
        holder,
        vec![],
        vec![AllocationGrantRequest::into(holder_pid, region)],
        destination,
        holder_pin,
        &[nil_pin],
    );
    // The selection reserved an instance in the holder's home region.
    assert!(matches!(run(&mut s, h.pid), Run::Deadlock(_)));
    let reserved = s
        .sched
        .with_process(h.pid, |p| p.reserved_exhaustion)
        .unwrap();
    assert!(!reserved.is_null());
    let home = s.sched.with_process(h.pid, |p| p.authority.home_tag());
    assert_eq!(Some(s.heap.tag(reserved)), home);
    let reserved_pin = pin(&mut s, reserved);
    release(&mut s, "armed");
    assert_eq!(
        run(&mut s, h.pid),
        Run::Done(Oop::small_integer(0b1_1111).unwrap()),
        "every holder check\n{}",
        s.transcript()
    );
    let receiver = s.interp.pinned()[h.receiver];
    assert_eq!(
        read_slot_trusted(&s.heap, receiver, 1, Trusted::primitive()).unwrap(),
        s.interp.pinned()[reserved_pin],
        "the first refusal signalled the reserved instance"
    );
    // Outside a lease the heap's refusal is the runtime's own failure, as before (D.6).
    let (outside, _) = s.eval("Array new: (1 bitShift: 41)");
    assert!(matches!(outside, Run::Error(_)), "{outside:?}");
}

#[test]
fn temporary_footprints_are_established_all_or_none_and_lent_by_the_builder() {
    temporary_footprint_scenario(None);
}

#[test]
fn temporary_footprints_survive_collector_stress() {
    temporary_footprint_scenario(Some(1));
}

/// ADR-018 C.7, B.4 step 4 (slice A8.4; §4.23.2–4.23.6, F-34.3-134, F-34.3-136): a builder holding
/// an allocation lease describes ranges of a fresh buffer and named slots of a fresh node; bad
/// batches establish nothing (`ledgerCounts` element 15 unchanged). It lends one range to a worker
/// through the acceptance API, as `exclusiveEach:` would; while the worker holds it the builder's
/// alias faults there and works elsewhere, a lent descriptor cannot be released and an unused one
/// can; the worker reaches its range only. After the worker settles the builder reads its writes;
/// after the builder settles its temporaries are gone.
fn temporary_footprint_scenario(stress: Option<u32>) {
    let mut s = Session::open(stress);
    let (run0, owner_pid) = s.eval("| r | r := OwnedRegion create. Checkpoint await: #owner. 0");
    assert!(matches!(run0, Run::Deadlock(_)), "{run0:?}");
    let region = s.owned_regions(owner_pid)[0];
    let nil = s.interp.nil();
    let nil_pin = pin(&mut s, nil);
    let builder_method = s.compile(&format!(
        "| lease buffer node private before ranges slots checks | \
         lease := self at: 1. \
         buffer := lease allocateDuring: [ Array new: 6 ]. \
         node := lease allocateDuring: [ ConformanceGraphNode payload: #node ]. \
         private := Array new: 6. \
         before := RuntimeDiagnostics ledgerCounts at: 15. \
         checks := OrderedCollection new. \
         checks add: ([ lease temporaryDisjointRangesOf: buffer specifications: #(#(1 4) #(3 4)) ] on: InvalidFootprint do: [ :e | e return: #invalid ]) == #invalid. \
         checks add: ([ lease temporaryDisjointRangesOf: buffer specifications: #(#(5 3)) ] on: InvalidFootprint do: [ :e | e return: #invalid ]) == #invalid. \
         checks add: ([ lease temporaryDisjointRangesOf: private specifications: #(#(1 2)) ] on: InvalidFootprint do: [ :e | e return: #invalid ]) == #invalid. \
         checks add: ([ lease temporarySlotsOf: node indices: #(1 4) ] on: InvalidFootprint do: [ :e | e return: #invalid ]) == #invalid. \
         checks add: (RuntimeDiagnostics ledgerCounts at: 15) = before. \
         ranges := lease temporaryDisjointRangesOf: buffer specifications: #(#(1 3) #(4 3)). \
         slots := lease temporarySlotsOf: node indices: #(1 3). \
         checks add: ((ranges , slots) allSatisfy: [ :each | each isTemporary and: [ each isValid ] ]). \
         checks add: (ranges first isRange and: [ slots first isSlot ]). \
         checks add: (RuntimeDiagnostics ledgerCounts at: 15) = (before + 4). \
         self at: 2 put: ranges. \
         self at: 3 put: buffer. \
         Checkpoint await: #lent. \
         checks add: ([ buffer at: 2 ] on: OwnershipError do: [ :e | e return: #fault ]) == #fault. \
         checks add: (buffer at: 5 put: #builder) == #builder. \
         checks add: ([ ranges first release ] on: BorrowConflict do: [ :e | e return: #conflict ]) == #conflict. \
         checks add: slots last release isTemporary. \
         checks add: slots last isValid not. \
         Checkpoint await: #returned. \
         checks add: (buffer at: 2) == #w. \
         checks {FOLD}"
    ));
    let builder_pin = pin(&mut s, builder_method);
    let builder = s.interp.new_process(&mut s.heap).unwrap();
    let builder_pid = Pid(builder.pid);
    let destination = s.region_descriptor(region);
    let b = grant_and_admit(
        &mut s,
        owner_pid,
        builder,
        vec![],
        vec![AllocationGrantRequest::into(builder_pid, region)],
        destination,
        builder_pin,
        &[nil_pin, nil_pin],
    );
    assert!(matches!(run(&mut s, builder_pid), Run::Deadlock(_)));
    // The worker: `self` is { the buffer }, lent its first range by the parked builder.
    let worker_method = s.compile(&format!(
        "| buffer | buffer := self at: 1. \
         1 to: 3 do: [ :i | buffer at: i put: #w ]. \
         {{ ([ buffer at: 4 ] on: OwnershipError do: [ :e | e return: #fault ]) == #fault. \
            ([ buffer at: 4 put: 0 ] on: OwnershipError do: [ :e | e return: #fault ]) == #fault }} {FOLD}"
    ));
    let worker_pin = pin(&mut s, worker_method);
    let worker = s.interp.new_process(&mut s.heap).unwrap();
    let worker_pid = Pid(worker.pid);
    let t = Trusted::primitive();
    let receiver = s.interp.pinned()[b.receiver];
    let buffer = read_slot_trusted(&s.heap, receiver, 2, t).unwrap();
    let buffer_pin = pin(&mut s, buffer);
    let receiver = s.interp.pinned()[b.receiver];
    let ranges = read_slot_trusted(&s.heap, receiver, 1, t).unwrap();
    let first = read_slot_trusted(&s.heap, ranges, 0, t).unwrap();
    let resolved = s.interp.footprint_coverage(&s.heap, first).unwrap();
    assert_eq!(resolved.region, Some(region));
    let borrows = vec![GrantRequest {
        kind: LeaseKind::Exclusive,
        class: GrantClass::Ordinary,
        delegation: Delegation::None,
        footprint: resolved.footprint,
        region: resolved.region,
        coverage: resolved.coverage,
        holder: worker_pid,
        parent: None,
        manager: false,
    }];
    let destination = s.region_descriptor(region);
    let w = grant_and_admit(
        &mut s,
        builder_pid,
        worker,
        borrows,
        vec![],
        destination,
        worker_pin,
        &[buffer_pin],
    );
    assert_eq!(
        s.interp.ledger.lease(w.leases[0]).unwrap().parent,
        Some(b.leases[0]),
        "the borrow is a child of the allocation lease"
    );
    release(&mut s, "lent");
    assert!(matches!(run(&mut s, builder_pid), Run::Deadlock(_)));
    assert_eq!(
        run(&mut s, worker_pid),
        Run::Done(Oop::small_integer(0b11).unwrap()),
        "every worker check\n{}",
        s.transcript()
    );
    release(&mut s, "returned");
    assert_eq!(
        run(&mut s, builder_pid),
        Run::Done(Oop::small_integer(0b11_1111_1111_1111).unwrap()),
        "every builder check (bit 13 first)\n{}",
        s.transcript()
    );
    assert_eq!(s.interp.ledger.counts().leases, 0);
    assert_eq!(s.int("RuntimeDiagnostics ledgerCounts at: 15"), 0);
}

/// §4.17.4 (ADR-011's amendment "what lies in the region first"): how many units go to an actor because all that lies
/// in their region may go, when `build` has filled the region `region` and answered the unit's root.
fn looks_after(build: &str) -> u64 {
    looks_in(Session::open(None), build)
}

fn looks_in(mut s: Session, build: &str) -> u64 {
    let source = format!(
        "| actor region root own | \
         own := OrderedCollection with: 3. \
         actor := (Actor spawn: ConformanceUnitKeeper with: (ActorSpec named: 'sink')) reference. \
         region := OwnedRegion create. \
         root := {build}. \
         actor send: #receive: with: (TransferArgument root: root unit: (TransferUnit define: region)). \
         own size"
    );
    assert_eq!(s.int(&source), 1, "{build}");
    s.interp.unit_looks()
}

#[test]
fn a_unit_goes_after_a_look_at_its_region() {
    for build in [
        "region allocateDuring: [ Array new: 3 ]",
        // What the builder leaves behind may go along.
        "region allocateDuring: [ | c | c := OrderedCollection new. 1 to: 200 do: [ :i | c add: i printString ]. c ]",
        // Values are looked into, and the registration of a part moves no object.
        "region allocateDuring: [ | a | a := Array with: #(1 $a (2 3)) with: 1 -> 'one'. region control registerSubregionContaining: { a }. a ]",
        // In several stretches, with objects of others between them.
        "[ | a | a := region allocateDuring: [ Array new: 50 ]. \
           1 to: 50 do: [ :i | Array new: 300. a at: i put: (region allocateDuring: [ Array with: i ]) ]. a ] value",
        // No object of the region at all: the root is a value.
        "#(1 2 3)",
    ] {
        assert_eq!(looks_after(build), 1, "{build}");
    }
}

#[test]
fn where_an_object_may_be_missing_or_may_not_go_the_walks_decide() {
    for build in [
        // An object that nobody holds refers to the sender's storage.
        "region allocateDuring: [ Array with: own. Array new: 3 ]",
        // At the end of a long one, which takes the look several steps.
        "region allocateDuring: [ (Array new: 20000) at: 19999 put: own. Array new: 3 ]",
        // And so it does through a value.
        "region allocateDuring: [ Array with: 1 -> (Array with: own). Array new: 3 ]",
        // The objects have moved.
        "[ | a | a := region allocateDuring: [ Array new: 3 ]. RuntimeDiagnostics collectGarbage. a ] value",
        // Children allocate in the region too.
        "region allocateDuring: [ (1 to: 3) parallelCollect: [ :i | Array with: i ] ]",
    ] {
        assert_eq!(looks_after(build), 0, "{build}");
    }
}

#[test]
fn a_look_lets_others_go_on_within_a_long_object() {
    for (build, looks) in [
        ("region allocateDuring: [ Array new: 100 ]", 1),
        ("region allocateDuring: [ Array new: 100000 ]", 0),
    ] {
        // A run that forces collections, be it one in so many allocations that none comes, has each pause of a
        // look end it.
        let s = Session::open(None);
        s.heap.set_gc_stress_every(u32::MAX);
        assert_eq!(looks_in(s, build), looks, "{build}");
    }
}

#[test]
fn what_was_left_behind_is_looked_at_once() {
    // The second actor leaves a member behind that may not go along, and everybody is asked. The third and the fourth
    // have nothing to do with that any more, though it still lies in the region.
    let mut s = Session::open(None);
    if s.heap.gc_stress_every() > 0 {
        return;
    }
    let source = "| var make actors region var root stops | \
         actors := (1 to: 5) collect: [ :i | (Actor spawn: ConformanceUnitKeeper with: (ActorSpec named: 'keeper')) reference ]. \
         region := OwnedRegion create. \
         root := region allocateDuring: [ (1 to: 50) asArray collect: [ :i | Array with: i ] ]. \
         stops := [ (RuntimeDiagnostics transferStops) at: 1 ]. \
         ((actors at: 1) request: #receive: with: (TransferArgument root: root unit: (TransferUnit define: region))) value. \
         ((actors at: 1) request: #passOnTo: with: (actors at: 2)) value. \
         ((actors at: 2) request: #spoil) value. \
         make := stops value. \
         ((actors at: 2) request: #passOnTo: with: (actors at: 3)) value. \
         make := stops value - make * 10. \
         ((actors at: 3) request: #passOnTo: with: (actors at: 4)) value == #accepted ifFalse: [ make := 1000 ]. \
         ((actors at: 4) request: #passOnTo: with: (actors at: 5)) value == #accepted ifFalse: [ make := 2000 ]. \
         make + stops value";
    assert_eq!(s.int(source), 11, "one stop, and none after it");
}

#[test]
fn who_has_received_a_unit_asks_nobody_about_its_own() {
    // The actor keeps the unit that it has received, and the sender could hold something of it. Then the actor answers
    // with units of its own, each with something left behind that may not go along. After a collection one
    // walk through the heap finds what lies in the received one again.
    let mut s = Session::open(None);
    if s.heap.gc_stress_every() > 0 {
        return;
    }
    let source = "| actor region stops three | \
         actor := (Actor spawn: ConformanceUnitKeeper with: (ActorSpec named: 'keeper')) reference. \
         region := OwnedRegion create. \
         (actor request: #receive: with: (TransferArgument \
           root: (region allocateDuring: [ (1 to: 40) asArray collect: [ :i | Array with: i ] ]) \
           unit: (TransferUnit define: region))) value. \
         three := [ 3 timesRepeat: [ | receiver | \
           receiver := TransferReceiver new. \
           actor request: #resultKeepingItsMember: withArguments: { false } transferTo: receiver. \
           receiver claim ]. (RuntimeDiagnostics transferStops) at: 1 ]. \
         stops := three value. \
         RuntimeDiagnostics collectGarbage. \
         stops * 10 + three value";
    assert_eq!(
        s.int(source),
        1,
        "none before the collection, and one after it"
    );
}

#[test]
fn a_received_region_that_nobody_else_has_anything_of_becomes_its_owners_own() {
    // Everybody is asked once the actor has gone through the region often enough.
    let mut s = Session::open(None);
    if s.heap.gc_stress_every() > 0 {
        return;
    }
    for (kept, held_outside) in [("nil", false), ("it", true), ("WeakArray with: it", true)] {
        let first = s.interp.authority.next_region_id();
        let source = format!(
            "| keeper kept asked | \
             keeper := (Actor spawn: ConformanceUnitKeeper with: (ActorSpec named: 'keeper')) reference. \
             kept := ConformanceUnitHeldOutsideTest giveARegionTo: keeper keeping: [ :it | {kept} ]. \
             asked := (keeper request: #sendUntilEverybodyIsAskedTo: with: \
               (Actor spawn: ConformanceUnitKeeper with: (ActorSpec named: 'next')) reference) value. \
             kept isNil. (keeper request: #letGo) value. \
             asked ifTrue: [ 1 ] ifFalse: [ 0 ]"
        );
        assert_eq!(s.int(&source), 1, "{kept}");
        let received = (first..s.interp.authority.next_region_id())
            .filter_map(|r| s.interp.authority.region(RegionId(r)))
            .find(|r| r.sealed.is_some() && matches!(r.domain, Domain::Actor(_)));
        let received = received.expect("the actor has it still");
        assert_eq!(received.held_outside, held_outside, "{kept}");
    }
}

#[test]
fn a_unit_that_comes_back_and_is_not_claimed_ends_with_its_process() {
    // §27.6.8: the unit has had another owner before, and the process gives it up as it settles, where nothing may be
    // allocated. A debug build checks that.
    let mut s = Session::open(None);
    let source = "| actor region | \
         actor := (Actor spawn: ConformanceUnitKeeper with: (ActorSpec named: 'keeper')) reference. \
         region := OwnedRegion create. \
         (actor request: #receive: with: (TransferArgument \
           root: (region allocateDuring: [ Array with: 7 ]) unit: (TransferUnit define: region))) value. \
         (actor request: #giveBack withArguments: #() transferTo: TransferReceiver new) value. \
         7";
    assert_eq!(s.int(source), 7);
    assert_eq!(s.int("RuntimeDiagnostics collectGarbage. 1"), 1);
}

#[test]
fn units_that_children_fill_stop_nobody() {
    // It isn't known where what children have allocated lies. The actor has received a region as well, of which the sender may
    // hold something, but nobody else can hold anything of the actor's own units.
    let mut s = Session::open(None);
    if s.heap.gc_stress_every() > 0 {
        return;
    }
    let source = "| actor next region before | \
         actor := (Actor spawn: ConformanceUnitKeeper with: (ActorSpec named: 'keeper')) reference. \
         next := (Actor spawn: ConformanceUnitKeeper with: (ActorSpec named: 'next')) reference. \
         region := OwnedRegion create. \
         (actor request: #receive: with: (TransferArgument \
           root: (region allocateDuring: [ Array with: 7 ]) unit: (TransferUnit define: region))) value. \
         before := RuntimeDiagnostics transferStops at: 1. \
         (actor request: #send:unitsFilledByChildrenTo: with: 20 with: next) value. \
         (RuntimeDiagnostics transferStops at: 1) - before";
    assert_eq!(s.int(source), 0, "stops for 20 units");
}

#[test]
fn a_received_region_is_gone_through_only_for_something_left_behind() {
    // The actor keeps the region of 2,000 objects that it has received, and answers with small units of its own.
    let mut s = Session::open(None);
    if s.heap.gc_stress_every() > 0 {
        return;
    }
    let gone_through = |s: &Session| {
        let tables = s.interp.authority.read();
        let all: Vec<_> = (0..s.interp.authority.next_region_id())
            .map(RegionId)
            .collect();
        tables.gone_through(&all)
    };
    let given = "| actor region answer | \
         actor := (Actor spawn: ConformanceUnitKeeper with: (ActorSpec named: 'keeper')) reference. \
         region := OwnedRegion create. \
         (actor request: #receive: with: (TransferArgument \
           root: (region allocateDuring: [ (1 to: 2000) asArray collect: [ :i | Array with: i ] ]) \
           unit: (TransferUnit define: region))) value. \
         answer := [ :selector :arguments | | receiver | \
           receiver := TransferReceiver new. \
           actor request: selector withArguments: arguments transferTo: receiver. \
           receiver claim size ]. ";
    let plain = "(1 to: 3) inject: 0 into: [ :sum :i | \
         sum + (answer value: #resultWhoseMemberIReachBy: value: { #object }) ]";
    assert_eq!(s.int(&format!("{given}{plain}")), 3);
    assert_eq!(gone_through(&s), 0, "nothing was left behind");
    let stray = "answer value: #resultKeepingItsMember: value: { false }";
    assert_eq!(s.int(&format!("{given}{stray}")), 1);
    let objects = gone_through(&s);
    assert!((2001..2100).contains(&objects), "{objects} objects");
}

#[test]
fn what_two_units_of_one_message_leave_behind_is_looked_at_once() {
    // §15.11.3: they refer to each other, and each has an object that nobody holds and that may not go. So the first message takes a
    // walk, and the second, which passes both on, no more than a look at each region.
    let mut s = Session::open(None);
    let source = "| make one two first second | \
         make := [ | region root | \
           region := OwnedRegion create. \
           root := region allocateDuring: [ Array with: #name with: nil with: nil ]. \
           ConformanceTransferUnitCase leaveAStrayIn: region. \
           { region. root } ]. \
         one := make value. \
         two := make value. \
         (one at: 2) at: 2 put: (two at: 2). \
         (two at: 2) at: 2 put: (one at: 2). \
         first := (Actor spawn: ConformanceUnitsReader with: (ActorSpec named: 'first')) reference. \
         second := (Actor spawn: ConformanceUnitsReader with: (ActorSpec named: 'second')) reference. \
         (first request: #take:and: \
           with: (TransferArgument root: (one at: 2) unit: (TransferUnit define: (one at: 1))) \
           with: (TransferArgument root: (two at: 2) unit: (TransferUnit define: (two at: 1)))) value. \
         (first request: #passOnTo: with: second) value == #accepted ifTrue: [ 1 ] ifFalse: [ 0 ]";
    assert_eq!(s.int(source), 1);
    if s.heap.gc_stress_every() == 0 {
        assert_eq!(s.interp.unit_looks(), 2, "as both are passed on");
    }
}

#[test]
fn after_a_collection_one_walk_through_the_heap_finds_the_regions_again() {
    // The units have had another owner, so that the walk through one owner's storage would not do.
    let mut s = Session::open(None);
    let source = "| first second third make one other | \
         first := (Actor spawn: ConformanceUnitKeeper with: (ActorSpec named: 'first')) reference. \
         second := (Actor spawn: ConformanceUnitKeeper with: (ActorSpec named: 'second')) reference. \
         third := (Actor spawn: ConformanceUnitKeeper with: (ActorSpec named: 'third')) reference. \
         make := [ | region root | \
           region := OwnedRegion create. \
           root := region allocateDuring: [ (1 to: 50) collect: [ :i | Array with: i ] ]. \
           TransferArgument root: root unit: (TransferUnit define: region) ]. \
         (first request: #receive: with: make value) value. \
         (second request: #receive: with: make value) value. \
         RuntimeDiagnostics collectGarbage. \
         one := (first request: #passOnTo: with: third) value. \
         other := (second request: #passOnTo: with: third) value. \
         (one == #accepted and: [ other == #accepted ]) ifTrue: [ 1 ] ifFalse: [ 0 ]";
    assert_eq!(s.int(source), 1);
    assert_eq!(
        s.interp.unit_looks(),
        4,
        "two before the collection and two after it"
    );
    assert_eq!(
        s.interp.unit_finds(),
        1,
        "the walk for the first serves the second"
    );
}
