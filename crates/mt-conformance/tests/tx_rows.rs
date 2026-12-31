//! The Rust row of stage 5, R-3.4.1-01 ("instrumentation follows authority", spec §3.4.1;
//! ADR-019 C.10, Q.1): inside a transaction attempt an access to owner-only storage records
//! rollback state and no read-validation or conflict-detection entry, while an access to shared
//! storage records both. It reports through the `cargo test` adapter (`mt_conformance::results`)
//! as `mt-conformance::tx_rows::owner_only_access_records_rollback_state_only` when `MT_RESULTS`
//! names a results file; the matrix lists that name by hand (`docs/maintain/conformance.md`).
//!
//! The scenario is C.10's. The harness boots the kernel image built from `corpus/`, as
//! `mt-interp/tests/image.rs` does, and runs `ConformanceInstrumentationProbe runScenario`
//! (`corpus/Conformance-Transactions`): a structured child that holds an ordinary exclusive
//! borrow of a `SharedStorage` runs one attempt that writes an owned Array's slot twice and reads
//! it, writes an object it allocated itself, writes the borrowed storage's `Granted` cell, and
//! reads and writes another storage's cell, a shared region's object and a `var` class variable.
//! The probe's script holds the child at `#atomicBeforeCommit`, where the harness reads
//! `Attempt::census()` from the held process (`Scheduler::with_process`) and expects undo entries
//! for the owned slot (logged once) and the `Granted` cell only, none for the attempt's own
//! object, read-set entries for the three shared reads and for the grants over what the shared
//! accesses touch only, and redo entries for the three shared writes only ([`expected_census`]). Released, the child commits and is held at
//! `#atomicCommitted` without a record; released again, it makes the same accesses outside the
//! transaction and is held at `#outsideAttempt341`, still without one. Each seed runs the
//! scenario under the reference executor (seeded) and under the parallel executor (four workers,
//! the test thread among them), as C.10 asks.
//!
//! WS-D5's round 1 wrote the row against M5.0's vocabulary (ADR-019 A); the whole scenario
//! could not run before the slices that build its legs: WS-T1.2 with WS-T2.1 (an attempt reading
//! and writing `SharedStorage` cells, C.10's cell legs), WS-T2.2 (the `var` binding under its
//! orec) and WS-A9.4 (shared regions, which completes the row; ADR-019 R). Until then the row's
//! test recorded itself `skipped` with the slices still missing ([`NEEDS`]) before it built
//! anything, as a corpus test calls `self skip:`; WS-A9.4 emptied [`NEEDS`], and the row runs the
//! whole scenario. Its companions run the earlier legs alone:
//! `cell_legs_record_rollback_state_only` C.10's cell legs (since WS-T1.2) — the probe's
//! `runCellScenario`: the owned slot, the attempt's own object, the `Granted` cell and another
//! storage's cell, without the shared region and the `var` binding —, and
//! `binding_legs_record_rollback_state_only` (since WS-T2.2) the `var` class variable beside them
//! — the probe's `runBindingScenario`, every leg but the shared region's —; both record no
//! result: the matrix links the row's test alone.
//!
//! Stage 6 adds the Rust companion of F-34.3-059 ("rejection of mixed-version observations
//! lacking one coherent base view", spec §16.3, §16.7.2; ADR-020 C.3–C.5, R.1), whose in-image
//! test is `ConformanceWitnessTest >> testMixedVersionsAreRejected`:
//! `members_never_see_mixed_versions` boots the same image and runs
//! `ConformanceMixedVersionProbe runUnscripted:` (`corpus/Conformance-ClosedChildren`) — a writer
//! task moving a pair of cells together, a bounded number of times, while transactions of four
//! closed-child members each read the pair — under the reference executor (seeded) and a
//! four-worker parallel executor over 64 seeds, and expects no member to observe the pair from two
//! committed states. WS-D6's round 1
//! wrote it against slice M6.0's vocabulary; it recorded itself skipped
//! ([`MIXED_VERSIONS_NEEDS`]) until WS-T4.1 (the family's view and the members' extensions) and
//! WS-F4.1 (members) had merged — since WS-F4.1 it runs —, and the matrix links it beside the
//! corpus test (`docs/maintain/conformance.md` "Stage 6 plan").

use std::path::Path;
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use mt_authority::tm::{ReadCounts, RedoCounts};
use mt_boot::{
    BootOptions, ValuesCompleter, build_image_bytes, compile_doit_into_image, open_image_bytes,
    plan_corpus,
};
use mt_conformance::{ResultsStatus, RowTest};
use mt_core::{Oop, Pid, WorkerId};
use mt_heap::{Heap, HeapConfig, SharedHeap};
use mt_interp::{
    CompletionFailure, Executor, Interpreter, PrimitiveRegistry, Run, Step, ValueSemantics,
};
use mt_process::attempt::Census;
use mt_sched::{Mode, Scheduler};
use mt_values::Values;

const MODULE: &str = "tx_rows";

/// The slices of ADR-019 R the row waits for, as `self skip:` names them in the corpus; `None`
/// once they have all merged — as they have: WS-T1.2 and WS-T2.1 (the cell legs, which
/// `cell_legs_record_rollback_state_only` runs), WS-T2.2 (the `var` binding's leg,
/// `binding_legs_record_rollback_state_only`) and WS-A9.4 (the shared region's leg, which
/// completes the row).
const NEEDS: Option<&str> = None;

/// The slices of ADR-020 S that F-34.3-059's companion waits for, as `self skip:` names them in
/// the corpus; `None` once they have all merged — as they have: WS-T4.1 (the family's view, the
/// members' read versions and extensions) and WS-F4.1 (members of transaction-compatible
/// collections).
const MIXED_VERSIONS_NEEDS: Option<&str> = None;

/// The transactions one run of `ConformanceMixedVersionProbe runUnscripted:` makes, each of four
/// members against the writer task.
const MIXED_VERSION_ROUNDS: u32 = 8;

/// The name the probe gives the instrumented child (`ConformanceInstrumentationProbe`).
const INSTRUMENTED: &str = "instrumented341";

/// The step budget and the wall-clock limit of one run of the executor.
const BUDGET: u64 = 50_000_000;
const LIMIT: Duration = Duration::from_secs(60);

static IMAGE: OnceLock<Vec<u8>> = OnceLock::new();

/// The registry of the product (`manytalk`'s `primitive_registry`): the kernel table, the
/// facilities and the transactions (ADR-019 A.7).
fn registry() -> PrimitiveRegistry {
    PrimitiveRegistry::with(&[
        mt_interp::primitives::PRIMITIVES,
        mt_facilities::PRIMITIVES,
        mt_tx::PRIMITIVES,
    ])
}

fn primitive_effects() -> std::collections::BTreeMap<String, mt_bytecode::EffectCategory> {
    registry()
        .table()
        .into_iter()
        .map(|(name, effect)| (name.to_string(), effect))
        .collect()
}

/// The pre-boot kernel image built from `corpus/`, once per test binary.
fn image_bytes() -> &'static [u8] {
    IMAGE.get_or_init(|| {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus");
        let options = BootOptions {
            primitive_effects: primitive_effects(),
            ..BootOptions::default()
        };
        let plan = plan_corpus(&root, &options).expect("the corpus plans");
        let (bytes, _) = build_image_bytes(&plan, &options, Box::new(ValuesCompleter::new()))
            .expect("the corpus lowers into an image");
        bytes
    })
}

/// `ValueSemantics` over `mt_values::Values`.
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

/// The executor a scenario runs under (ADR-011 A.1, A.2).
#[derive(Clone, Copy, Debug)]
enum Executors {
    /// One worker, every scheduling decision drawn from the seed.
    Reference,
    /// Four workers over the shared heap, the test thread worker 0.
    Parallel,
}

/// The pool threads of a parallel session: dropping it stops, wakes and joins them.
struct WorkerPool {
    heap: Arc<SharedHeap>,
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

/// A booted kernel image under one executor.
struct Session {
    heap: Heap,
    interp: Interpreter,
    values: Arc<Values>,
    sched: Arc<Scheduler>,
    _pool: Option<WorkerPool>,
}

impl Session {
    /// Opens the image, wires the interpreter as `manytalk` does, runs the boot phase
    /// (`Smalltalk bootstrap` in a shared process, then the processes it left) and, under the
    /// parallel executor, starts the pool.
    fn open(executors: Executors, seed: u64) -> Session {
        let opened =
            open_image_bytes(image_bytes(), HeapConfig::default().base).expect("the image opens");
        let mut heap = opened.heap;
        let values = Arc::new(opened.values);
        let workers = 4;
        let sched = Arc::new(match executors {
            Executors::Reference => Scheduler::new(Mode::Reference { seed }).with_quantum(64),
            Executors::Parallel => Scheduler::new(Mode::Parallel { workers }),
        });
        let mut interp = Interpreter::new(&heap);
        interp.set_registry(registry());
        mt_facilities::install(&mut interp);
        mt_tx::install(&mut interp);
        interp.set_scheduler(Arc::clone(&sched));
        interp.set_value_semantics(Box::new(Semantics(Arc::clone(&values))));
        let smalltalk = heap.slot(
            heap.image_root(),
            mt_core::layout::special_objects::SMALLTALK,
        );
        let bootstrap = mt_interp::runtime::find_symbol(&heap, &interp, "bootstrap")
            .expect("SystemDictionary>>bootstrap is in the image");
        let mut boot = interp
            .new_shared_process(&mut heap)
            .expect("a boot process");
        interp
            .start_send(&mut heap, &mut boot, smalltalk, bootstrap, &[])
            .expect("the bootstrap starts");
        loop {
            match interp.step(&mut heap, &mut boot) {
                Step::Continue | Step::Yield | Step::ModeSwitch => {}
                Step::Done(_) => break,
                other => panic!("Smalltalk bootstrap: {other:?}"),
            }
        }
        let nil = interp.nil();
        assert_eq!(
            Executor::new(&mut interp, &mut heap).run_all(Some(BUDGET)),
            Run::Done(nil),
            "the processes the boot left settle"
        );
        let pool = match executors {
            Executors::Reference => None,
            Executors::Parallel => {
                let shared = Arc::clone(heap.shared());
                shared.ensure_workers(workers);
                // Every handle is attached before the first worker runs: `attach` waits for a round in
                // progress, and a round a running worker leads waits for this thread's own handle.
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
                Some(WorkerPool {
                    heap: shared,
                    sched: Arc::clone(&sched),
                    threads,
                })
            }
        };
        Session {
            heap,
            interp,
            values,
            sched,
            _pool: pool,
        }
    }

    /// Compiles `source` as a doit and admits a process running it on `nil`.
    fn admit(&mut self, source: &str) -> Pid {
        let nil = self.interp.nil();
        let method = compile_doit_into_image(
            &mut self.heap,
            &mut self.interp,
            &self.values,
            source,
            nil,
            None,
            &primitive_effects(),
            true,
        )
        .unwrap_or_else(|e| panic!("{source}: {e}"));
        // Read again: the compiler allocates in the heap, and a collection there moves `nil`.
        let nil = self.interp.nil();
        let process = self
            .interp
            .spawn(&mut self.heap, nil, method, &[])
            .expect("spawn");
        Executor::new(&mut self.interp, &mut self.heap)
            .admit(process)
            .expect("admitted")
    }

    /// Runs the executor until `pid` settles or nothing can run.
    fn run_until(&mut self, pid: Pid) -> Run {
        Executor::new(&mut self.interp, &mut self.heap).run_until(
            pid,
            Some(BUDGET),
            Some(Instant::now() + LIMIT),
        )
    }

    /// Runs until nothing can run while `main` waits: the instrumented process is held at the
    /// probe's next checkpoint and `main` joins it.
    fn run_until_held(&mut self, main: Pid, at: &str) {
        match self.run_until(main) {
            Run::Deadlock(_) => {}
            other => panic!("expected {INSTRUMENTED} held at #{at}, got {other:?}"),
        }
    }

    /// Arrives at `checkpoint` from a process of its own, releasing what the script holds there.
    fn release(&mut self, checkpoint: &str) {
        let pid = self.admit(&format!("Checkpoint reach: #{checkpoint}. 0"));
        assert_eq!(
            self.run_until(pid),
            Run::Done(Oop::small_integer(0).unwrap()),
            "the release of #{checkpoint}"
        );
    }

    /// The pid of the live process named `name`.
    fn pid_named(&self, name: &str) -> Pid {
        self.sched
            .snapshot()
            .into_iter()
            .find(|info| {
                info.object.is_reference() && {
                    let text = self
                        .heap
                        .slot(info.object, mt_core::layout::process_object::NAME);
                    text.is_reference()
                        && self.heap.format(text) == mt_core::Format::Bytes
                        && self.heap.bytes(text) == name.as_bytes()
                }
            })
            .unwrap_or_else(|| panic!("no process named {name}"))
            .pid
    }

    /// The census of the attempt the parked process `pid` is in, if any, and whether it is
    /// marked inside a transaction (`Process.txn`).
    fn record_of(&self, pid: Pid) -> (Option<Census>, bool) {
        self.sched
            .with_process(pid, |p| {
                (p.attempt.as_deref().map(|a| a.census()), p.txn.is_some())
            })
            .unwrap_or_else(|| panic!("{pid:?} is not parked in its slot"))
    }
}

/// The legs of C.10's scenario a run makes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Legs {
    /// The whole scenario (`ConformanceInstrumentationProbe runScenario`).
    All,
    /// The cell legs (`runCellScenario`): no shared region, no `var` binding.
    Cells,
    /// The cell legs and the `var` class variable (`runBindingScenario`): no shared region.
    Bindings,
}

/// C.10's census at `#atomicBeforeCommit`: the owner-only slot written twice (one undo entry, the
/// filter skipping the second) and the `Granted` cell (an undo entry: owner-only for its holder,
/// C.2), nothing for the attempt's own object; one read-set entry each for the shared cell, the
/// `var` binding and the shared region's slot (a stripe), and one redo entry each for their
/// writes — the cell's, the binding's and the slot's. The cell legs have the cell's alone, the
/// binding legs the cell's and the binding's.
///
/// Beside them stands the state of the grants the shared accesses were admitted under (§4.14.2;
/// ADR-019's amendment "Refusals and grants in an attempt's view"), each a stripe: over the
/// storage for the write of its cell, and over the region's subdivision for the read and for the
/// write of its object. The owner-only accesses add none.
fn expected_census(legs: Legs) -> Census {
    let binding = usize::from(legs != Legs::Cells);
    let region = usize::from(legs == Legs::All);
    Census {
        undo_slots: 1,
        undo_cells: 1,
        reads: ReadCounts {
            cells: 1,
            bindings: binding,
            stripes: 1 + 3 * region,
        },
        redo: RedoCounts {
            cells: 1,
            slots: binding + region,
        },
        after_commit: 0,
        local_grants: 0,
        retries: 0,
    }
}

/// One run of C.10's scenario, or of its `legs`, under `executors`.
fn scenario(executors: Executors, seed: u64, legs: Legs) {
    let mut s = Session::open(executors, seed);
    let main = s.admit(match legs {
        Legs::All => "ConformanceInstrumentationProbe runScenario",
        Legs::Cells => "ConformanceInstrumentationProbe runCellScenario",
        Legs::Bindings => "ConformanceInstrumentationProbe runBindingScenario",
    });
    s.run_until_held(main, "atomicBeforeCommit");
    let child = s.pid_named(INSTRUMENTED);
    let (census, in_transaction) = s.record_of(child);
    assert!(
        in_transaction,
        "seed {seed}, {executors:?}: held inside its attempt"
    );
    assert_eq!(
        census,
        Some(expected_census(legs)),
        "seed {seed}, {executors:?}, {legs:?}: §3.4.1 — rollback state for owner-only storage, \
         read-set and redo entries for shared storage only"
    );
    s.release("release341a");
    s.run_until_held(main, "atomicCommitted");
    assert_eq!(
        s.record_of(child),
        (None, false),
        "seed {seed}, {executors:?}: the commit leaves no record"
    );
    s.release("release341b");
    s.run_until_held(main, "outsideAttempt341");
    assert_eq!(
        s.record_of(child),
        (None, false),
        "seed {seed}, {executors:?}: the same accesses outside atomic: create no record"
    );
    s.release("release341c");
    match s.run_until(main) {
        Run::Done(value) => assert!(value.is_reference(), "the probe answers #done"),
        other => panic!("seed {seed}, {executors:?}: the probe did not settle: {other:?}"),
    }
}

// conforms: R-3.4.1-01
/// §3.4.1 "Instrumentation follows authority" (ADR-019 C.10): over 64 seeds, under the reference
/// and the parallel executor, an attempt's census shows rollback state for owner-only storage
/// only and read-set and redo entries for shared storage only; the commit leaves no record, and
/// the same accesses outside a transaction create none. Skipped, with the slices it needs, until
/// they have merged ([`NEEDS`]).
#[test]
fn owner_only_access_records_rollback_state_only() {
    let row = RowTest::new(MODULE, "owner_only_access_records_rollback_state_only");
    if let Some(reason) = NEEDS {
        eprintln!("{}: skipped: {reason}", row.name());
        row.record(ResultsStatus::Skipped, reason.to_string());
        return;
    }
    row.run_seeds(64, |seed| {
        scenario(Executors::Reference, seed, Legs::All);
        scenario(Executors::Parallel, seed, Legs::All);
    });
}

/// R-3.4.1-01's cell legs (ADR-019 C.10, R: slice WS-T1.2's share of the row, which completes at
/// WS-A9.4): the same holds and census over the owned slot, the attempt's own object, the
/// `Granted` cell of an exclusive ordinary borrow — an undo entry, owner-only for its holder
/// (C.2) — and another storage's cell — a read-set and a redo entry —, under the reference and
/// the parallel executor over 32 seeds; the commit leaves no record and the same accesses
/// outside `atomic:` create none. A companion of the row: it records no result.
#[test]
fn cell_legs_record_rollback_state_only() {
    for seed in 1..=32 {
        scenario(Executors::Reference, seed, Legs::Cells);
        scenario(Executors::Parallel, seed, Legs::Cells);
    }
}

/// R-3.4.1-01's legs without the shared region (ADR-019 C.10, D.7; slice WS-T2.2's share of the
/// row, which completes at WS-A9.4): the cell legs and the `var` class variable `Shared`, read and
/// written inside the attempt — a read-set entry of the binding (its own `OREC`, D.1) and a redo
/// entry beside the cell's —, under the reference and the parallel executor over 32 seeds; the
/// commit leaves no record and the same accesses outside `atomic:` create none. A companion of
/// the row: it records no result.
#[test]
fn binding_legs_record_rollback_state_only() {
    for seed in 1..=32 {
        scenario(Executors::Reference, seed, Legs::Bindings);
        scenario(Executors::Parallel, seed, Legs::Bindings);
    }
}

/// One run of `ConformanceMixedVersionProbe runUnscripted:` under `executors`: the probe answers
/// how many members observed the pair `x`, `y` from two committed states.
fn mixed_versions(executors: Executors, seed: u64) {
    let mut s = Session::open(executors, seed);
    let main = s.admit(&format!(
        "ConformanceMixedVersionProbe runUnscripted: {MIXED_VERSION_ROUNDS}"
    ));
    match s.run_until(main) {
        Run::Done(value) => assert_eq!(
            value,
            Oop::small_integer(0).unwrap(),
            "seed {seed}, {executors:?}: a member observed x and y from two committed states \
             (§16.3: one consistent serialization view; ADR-020 C.4, C.5)"
        ),
        other => panic!("seed {seed}, {executors:?}: the probe did not settle: {other:?}"),
    }
}

/// The lists of the processes and of the transactions' attempts answer whatever stands in a process's
/// `NAME` slot (ADR-019 N, ADR-020 N.1). `Process >> name:` stores completed text alone, so the
/// test puts a String under construction there itself, whose bytes are no UTF-8 (§1.8): both lists
/// have U+FFFD in place of what is no character. It records no result.
#[test]
fn a_name_that_is_no_text_is_listed_with_replacement_characters() {
    let mut s = Session::open(Executors::Reference, 1);
    s.admit(
        "Processor activeProcess name: 'held'. \
         Transaction atomic: [ \
             Checkpoint reach: #heldInAttempt. \
             [ true ] whileTrue: [ Processor yield ] ]",
    );
    let reached = s.admit("Checkpoint await: #heldInAttempt. 0");
    assert_eq!(
        s.run_until(reached),
        Run::Done(Oop::small_integer(0).unwrap())
    );
    let raw = s.admit("(String basicNew: 2) basicAt: 1 put: 255; basicAt: 2 put: 97; yourself");
    let Run::Done(raw) = s.run_until(raw) else {
        panic!("no String under construction");
    };
    let held = s.pid_named("held");
    let object = s
        .sched
        .snapshot()
        .into_iter()
        .find(|info| info.pid == held)
        .expect("the held process")
        .object;
    s.heap
        .set_slot(object, mt_core::layout::process_object::NAME, raw);
    let listed = s.admit(
        "| name | name := String with: (Character value: 65533) with: $a. \
         ((RuntimeDiagnostics processes anySatisfy: [ :row | (row at: 2) = name ]) and: [ \
             RuntimeDiagnostics attempts anySatisfy: [ :row | (row at: 2) = name ] ]) \
                 ifTrue: [ 1 ] ifFalse: [ 0 ]",
    );
    assert_eq!(
        s.run_until(listed),
        Run::Done(Oop::small_integer(1).unwrap())
    );
}

// conforms: F-34.3-059
/// §34.3 "rejection of mixed-version observations lacking one coherent base view" (ADR-020 C.3–C.5,
/// R.1), the Rust companion of `ConformanceWitnessTest >> testMixedVersionsAreRejected`: over 64
/// seeds, under the reference and the parallel executor, the members of a transaction's
/// `parallelCollect:` read a pair of cells that another task moves together, one transaction per
/// step, and none observes the pair torn — a read whose version exceeds a member's read version
/// extends its view, and the extension revalidates every read the view depends on. Skipped, with
/// the slices it needs, while one has not merged ([`MIXED_VERSIONS_NEEDS`]: none since WS-F4.1).
#[test]
fn members_never_see_mixed_versions() {
    let row = RowTest::new(MODULE, "members_never_see_mixed_versions");
    if let Some(reason) = MIXED_VERSIONS_NEEDS {
        eprintln!("{}: skipped: {reason}", row.name());
        row.record(ResultsStatus::Skipped, reason.to_string());
        return;
    }
    row.run_seeds(64, |seed| {
        mixed_versions(Executors::Reference, seed);
        mixed_versions(Executors::Parallel, seed);
    });
}
