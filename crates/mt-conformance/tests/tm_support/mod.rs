//! What `tx_stress.rs` and `shared_cells.rs` share (ADR-019 Q.4, R slice T2.1): a booted kernel
//! session whose `SharedStorage` cells — created by the corpus's `SharedStorage size:initial:`,
//! the `sharedStorageCreate` primitive — the tests drive through `mt_authority::tm` with the
//! attempt records of `mt_process::attempt::Attempt`, as `InAttempt` will (WS-T1.2):
//!
//! - **from threads**, each an attached worker of the session's heap that polls its safepoint
//!   between accesses with its roots and its attempt record lent — the parallel executor's case;
//! - **as seeded step-interleaved sequences** on the session's one worker — the reference
//!   executor's discipline: one access or one commit per step, so no process ever meets a held
//!   orec (D.6), which the cell protocol asserts in debug builds for a single-worker heap and the
//!   tests check after every step.
//!
//! The attempts of those are Rust loops that read, write, commit and retry as the boundary frame
//! does (B.4–B.6). Since WS-T1.2 the interpreter runs `Transaction atomic:` itself, and
//! [`ExecSession`] runs Smalltalk workloads of it under an executor — the reference executor with
//! a seed, or the parallel executor with a pool of workers —: the executor-level legs, whose
//! attempts the executor preempts, which conflict through `sharedAt` and `sharedAtPut` and retry
//! with their backoff (ADR-019 B.6, B.9).
#![allow(dead_code)]

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Arc, OnceLock};
use std::thread;

use mt_authority::SharedTables;
use mt_authority::shared::Orec;
use mt_authority::tm::{self, Location, Tx};
use mt_boot::{
    BootOptions, ValuesCompleter, build_image_bytes, compile_doit_into_image, open_image_bytes,
    plan_corpus,
};
use mt_bytecode::EffectCategory;
use mt_core::layout::{shared_reference as sr, shared_storage_object as so};
use mt_core::{AttemptId, Oop, WorkerId};
use mt_heap::{Heap, HeapConfig, RootSet, Roots};
use mt_interp::{
    CompletionFailure, Executor, Interpreter, PrimitiveRegistry, Run, ValueSemantics, World,
};
use mt_process::FrameRef;
use mt_process::attempt::{Attempt, EntryCheckpoint};
use mt_sched::{Mode, Scheduler};
use mt_values::Values;

static IMAGE: OnceLock<Vec<u8>> = OnceLock::new();

/// The registry `manytalk` assembles: the kernel table, the facilities, `mt-tx`'s rows.
fn registry() -> PrimitiveRegistry {
    PrimitiveRegistry::with(&[
        mt_interp::primitives::PRIMITIVES,
        mt_facilities::PRIMITIVES,
        mt_tx::PRIMITIVES,
    ])
}

fn effects() -> BTreeMap<String, EffectCategory> {
    registry()
        .table()
        .into_iter()
        .map(|(name, effect)| (name.to_string(), effect))
        .collect()
}

/// The kernel image built from `corpus/`, once per test binary.
fn image_bytes() -> &'static [u8] {
    IMAGE.get_or_init(|| {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus");
        let options = BootOptions {
            primitive_effects: effects(),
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

/// A booted kernel session: its heap (worker 0, this thread) and its interpreter, whose pinned
/// roots keep the storages the tests create.
pub struct Session {
    pub heap: Heap,
    pub interp: Interpreter,
    values: Arc<Values>,
}

impl Session {
    /// Opens the kernel image with the reference executor, as `manytalk` wires a session.
    pub fn open() -> Session {
        let opened =
            open_image_bytes(image_bytes(), HeapConfig::default().base).expect("the image opens");
        let heap = opened.heap;
        let values = Arc::new(opened.values);
        let sched = Arc::new(Scheduler::new(Mode::Reference { seed: 1 }));
        let mut interp = Interpreter::new(&heap);
        interp.set_registry(registry());
        mt_facilities::install(&mut interp);
        mt_tx::install(&mut interp);
        interp.set_scheduler(sched);
        interp.set_value_semantics(Box::new(Semantics(Arc::clone(&values))));
        Session {
            heap,
            interp,
            values,
        }
    }

    /// Evaluates `source` as a doit in a process of its own under the reference executor and
    /// answers its value.
    pub fn eval(&mut self, source: &str) -> Oop {
        let nil = self.interp.nil();
        let method = compile_doit_into_image(
            &mut self.heap,
            &mut self.interp,
            &self.values,
            source,
            nil,
            None,
            &effects(),
            true,
        )
        .unwrap_or_else(|e| panic!("{source}: {e}"));
        let process = self
            .interp
            .spawn(&mut self.heap, nil, method, &[])
            .expect("spawn");
        let mut executor = Executor::new(&mut self.interp, &mut self.heap);
        let pid = executor.admit(process).expect("admitted");
        match executor.run_until(pid, Some(10_000_000), None) {
            Run::Done(value) => value,
            other => panic!("{source}: {other:?}"),
        }
    }

    /// A fresh `SharedStorage` of `cells` cells holding 0, created by the corpus
    /// (`SharedStorage size:initial:`): its storage object, pinned in the interpreter; answers
    /// the pin's index for [`Session::pinned`].
    pub fn storage(&mut self, cells: usize) -> usize {
        let reference = self.eval(&format!("^ SharedStorage size: {cells} initial: 0"));
        let storage = self.heap.slot(reference, sr::STORAGE);
        assert_eq!(
            mt_authority::shared::cell_count(&self.heap, storage),
            Some(cells)
        );
        self.interp.pinned().push(storage);
        self.interp.pinned_roots().len() - 1
    }

    /// The pinned storage `k`, as relocated by every collection since.
    pub fn pinned(&self, k: usize) -> Oop {
        self.interp.pinned_roots()[k]
    }

    /// The session's authority tables, which the TM calls take.
    pub fn tables(&self) -> Arc<SharedTables> {
        Arc::clone(&self.interp.authority)
    }

    /// The session's world, whose counter issues attempt ids (ADR-019 A.1).
    pub fn world(&self) -> Arc<World> {
        Arc::clone(&self.interp.world)
    }

    /// `n` more workers of the session's heap (1..=n), attached before any of them runs, as the
    /// parallel executor's pool attaches its workers.
    pub fn workers(&self, n: u32) -> Vec<Heap> {
        let shared = Arc::clone(self.heap.shared());
        shared.ensure_workers(n + 1);
        (1..=n).map(|w| shared.attach(WorkerId(w))).collect()
    }
}

/// The first attempt of a new transaction (B.4 step 2): a fresh id, which is also its age, and
/// `rv := GVC`.
pub fn attempt(world: &World) -> Attempt {
    let id = world.next_attempt_id().expect("an attempt id");
    Attempt::new(
        id,
        FrameRef {
            index: 0,
            generation: 0,
        },
        0,
        tm::read_version(),
        0,
        EntryCheckpoint::default(),
    )
}

/// The transition to the next attempt of the same transaction (B.6): the logs dropped, a fresh
/// id, the same age, one more retry, `rv` sampled afresh.
pub fn retry(world: &World, a: &mut Attempt) {
    a.id = world.next_attempt_id().expect("an attempt id");
    a.retries += 1;
    tx(a).begin();
}

/// The TM state of `a` for one access or one commit, as `InAttempt` builds it.
pub fn tx(a: &mut Attempt) -> Tx<'_> {
    Tx::new(a.age, &mut a.rv, &mut a.reads, &mut a.redo)
}

/// An attempt record lent to a safepoint: its logs hold the storages' oops (ADR-019 M).
pub struct AttemptRoots<'a>(pub &'a mut Attempt);

impl Roots for AttemptRoots<'_> {
    fn trace(&mut self, visitor: &mut dyn FnMut(&mut Oop)) {
        self.0.trace(visitor);
    }
}

/// A workload size: `debug` in a debug build, which checks every assertion and allocation guard
/// slowly, ten times as much in a release build, where the stress is the point (ADR-019 Q.6 runs
/// these suites in release).
pub const fn scaled(debug: u64) -> u64 {
    if cfg!(debug_assertions) {
        debug
    } else {
        debug * 10
    }
}

pub fn int(v: i64) -> Oop {
    Oop::small_integer(v).expect("a SmallInteger")
}

pub fn small(oop: Oop) -> i64 {
    oop.small_integer_value().expect("a SmallInteger")
}

pub fn cell(storage: Oop, index: usize) -> Location {
    Location::Cell { storage, index }
}

/// The orec of cell `i`, one sequentially consistent load.
pub fn orec(heap: &Heap, storage: Oop, i: usize) -> Orec {
    Orec::from_oop(heap.slot_seqcst(storage, so::orec_slot(i))).expect("a state word")
}

/// Whether some cell of `storage` is held (`TxLocked`): what no process may meet between steps
/// under the reference executor's discipline (ADR-019 D.6).
pub fn any_held(heap: &Heap, storage: Oop) -> bool {
    let cells = mt_authority::shared::cell_count(heap, storage).expect("a storage");
    (0..cells).any(|i| matches!(orec(heap, storage, i), Orec::TxLocked(_)))
}

/// The body of one worker thread: its own heap handle and roots holding what it was given.
pub type Body<T> = Box<dyn FnOnce(Heap, RootSet) -> T + Send>;

/// Runs `bodies` on threads, worker `i + 1` each with a root set of `rooted`, while this thread
/// (worker 0) waits in a managed wait with the interpreter lent, so that a collection any of them
/// leads relocates the pinned storages too.
pub fn run_threads<T: Send + 'static>(
    session: &mut Session,
    rooted: &[Oop],
    bodies: Vec<Body<T>>,
) -> Vec<T> {
    let handles = session.workers(bodies.len() as u32);
    let threads: Vec<thread::JoinHandle<T>> = bodies
        .into_iter()
        .zip(handles)
        .map(|(body, heap)| {
            let mut roots = RootSet::new();
            rooted.iter().for_each(|&oop| roots.push(oop));
            thread::spawn(move || body(heap, roots))
        })
        .collect();
    let Session { heap, interp, .. } = session;
    let mut lent: [&mut dyn Roots; 1] = [interp];
    heap.idle(&mut lent, || {
        threads
            .into_iter()
            .map(|t| t.join().expect("a worker thread"))
            .collect()
    })
}

/// A worker's poll of its safepoint between two steps, with its roots and its attempt record
/// lent; answers its roots' oops as they are after any collection.
pub fn poll(heap: &mut Heap, roots: &mut RootSet, a: &mut Attempt) {
    heap.safepoint(&mut [roots, &mut AttemptRoots(a)]);
}

/// The age of an attempt record (A.1), for diagnostics.
pub fn age(a: &Attempt) -> AttemptId {
    a.age
}

/// The executor an [`ExecSession`] runs its workloads under (ADR-011 A.1, A.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Executors {
    /// One worker, every scheduling decision drawn from the seed.
    Reference(u64),
    /// This many workers over the shared heap, the test thread worker 0.
    Parallel(u32),
}

/// The pool threads of a parallel [`ExecSession`]: dropping it stops, wakes and joins them.
struct WorkerPool {
    heap: Arc<mt_heap::SharedHeap>,
    sched: Arc<Scheduler>,
    threads: Vec<thread::JoinHandle<()>>,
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
        if thread::panicking() {
            return;
        }
        for thread in self.threads.drain(..) {
            let _ = thread.join();
        }
    }
}

/// A kernel session under an executor (slice WS-T1.2): the image opened and wired as `manytalk`
/// wires it, and, for the parallel executor, a pool of worker threads. Workloads are Smalltalk
/// doits that run `Transaction atomic:` in processes of their own.
pub struct ExecSession {
    pub heap: Heap,
    pub interp: Interpreter,
    values: Arc<Values>,
    pool: Option<WorkerPool>,
}

impl ExecSession {
    /// Opens the kernel image under `executors`.
    pub fn open(executors: Executors) -> ExecSession {
        let opened =
            open_image_bytes(image_bytes(), HeapConfig::default().base).expect("the image opens");
        let persisted = opened.roots.clone();
        let heap = opened.heap;
        let values = Arc::new(opened.values);
        let sched = Arc::new(match executors {
            Executors::Reference(seed) => Scheduler::new(Mode::Reference { seed }).with_quantum(64),
            Executors::Parallel(workers) => Scheduler::new(Mode::Parallel { workers }),
        });
        let mut interp = Interpreter::new(&heap);
        interp.set_registry(registry());
        mt_facilities::install(&mut interp);
        mt_tx::install(&mut interp);
        interp.set_scheduler(Arc::clone(&sched));
        interp.set_value_semantics(Box::new(Semantics(Arc::clone(&values))));
        interp
            .restore_actors(&heap, &persisted)
            .expect("the image's actors restore");
        let pool = match executors {
            Executors::Reference(_) => None,
            Executors::Parallel(workers) => {
                let shared = Arc::clone(heap.shared());
                shared.ensure_workers(workers);
                let threads = (1..workers)
                    .map(|i| {
                        let worker_heap = shared.attach(WorkerId(i));
                        let worker_interp = interp.sibling(
                            &worker_heap,
                            Box::new(Semantics(Arc::clone(&values))),
                            Box::new(mt_interp::StubBigIntegers),
                            Box::new(mt_interp::NullHost::default()),
                        );
                        thread::spawn(move || {
                            let (mut interp, mut heap) = (worker_interp, worker_heap);
                            Executor::pool_worker(&mut interp, &mut heap).run_worker();
                        })
                    })
                    .collect();
                Some(WorkerPool {
                    heap: shared,
                    sched,
                    threads,
                })
            }
        };
        ExecSession {
            heap,
            interp,
            values,
            pool,
        }
    }

    /// Evaluates `source` as a doit in a process of its own under the session's executor and
    /// answers its value; anything but a value within the budget and the time limit fails the
    /// test.
    pub fn eval(&mut self, source: &str) -> Oop {
        self.eval_with_receiver(None, source)
    }

    /// [`eval`](Self::eval) of a doit whose `self` is the pinned root `pin` — a shareable object
    /// an earlier doit answered, such as a `SharedReference` (slice WS-A9.3's harness).
    pub fn eval_on(&mut self, pin: usize, source: &str) -> Oop {
        self.eval_with_receiver(Some(pin), source)
    }

    fn eval_with_receiver(&mut self, pin: Option<usize>, source: &str) -> Oop {
        let receiver = pin.map_or(self.interp.nil(), |k| self.interp.pinned_roots()[k]);
        let method = compile_doit_into_image(
            &mut self.heap,
            &mut self.interp,
            &self.values,
            source,
            receiver,
            None,
            &effects(),
            true,
        )
        .unwrap_or_else(|e| panic!("{source}: {e}"));
        // The compilation allocated (a collection point under collector stress): the receiver
        // read again.
        let receiver = pin.map_or(self.interp.nil(), |k| self.interp.pinned_roots()[k]);
        let process = self
            .interp
            .spawn(&mut self.heap, receiver, method, &[])
            .expect("spawn");
        let mut executor = Executor::new(&mut self.interp, &mut self.heap);
        let pid = executor.admit(process).expect("admitted");
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(300);
        match executor.run_until(pid, Some(2_000_000_000), Some(deadline)) {
            Run::Done(value) => value,
            other => panic!("{source}: {other:?}"),
        }
    }

    /// [`eval`](Self::eval) of a doit that answers an Array of SmallIntegers.
    pub fn ints(&mut self, source: &str) -> Vec<i64> {
        let array = self.eval(source);
        (0..self.heap.len(array))
            .map(|i| small(self.heap.slot(array, i)))
            .collect()
    }

    /// The attempts begun since the last call (or since the session opened): the attempt ids the
    /// session's counter issued meanwhile — one per attempt, retries included (ADR-019 A.1) —,
    /// less the one this call draws.
    pub fn attempts_since(&self, mark: AttemptId) -> u64 {
        let now = self.interp.world.next_attempt_id().expect("an attempt id");
        now.0 - mark.0 - 1
    }

    /// A mark for [`attempts_since`](Self::attempts_since): an attempt id drawn now.
    pub fn attempt_mark(&self) -> AttemptId {
        self.interp.world.next_attempt_id().expect("an attempt id")
    }

    /// Whether the session runs a pool of workers.
    pub fn is_parallel(&self) -> bool {
        self.pool.is_some()
    }
}
