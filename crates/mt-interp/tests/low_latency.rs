//! The process-local young space's switch, `--low-latency`, in every executor (ADR-037 C.3, F.3;
//! the administrator's decisions D193 (4) and D195; slice WS-Y2): with the heap's switch on,
//! `Plain`'s on twin tests C.3's predicate at the bytecodes' own stores, the primitives' stores
//! test it after the switch, and the JIT's compiled stores test it inline and take the miss to
//! the on twin; with it off nothing tests. Space 3 is empty in this slice, so the out-of-line
//! path is reached only by an immediate whose bits fall in space 3's stride — the probe here —,
//! and it finds nothing: the answers are the same with the switch on and off. The out-of-line
//! path's entries are a process-wide count (`mt_heap::local_slow_paths`), so the tests run one at
//! a time. The image is built once per test binary.

use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use mt_boot::{
    BootOptions, ValuesCompleter, build_image_bytes, compile_doit_into_image,
    open_image_bytes_with, plan_corpus,
};
use mt_core::Oop;
use mt_heap::{
    AllocRequest, Heap, HeapConfig, LocalConfig, RootSet, Roots, Unengaged, Visit,
    with_local_config,
};
use mt_interp::{
    CompletionFailure, Executor, Interpreter, JIT_OFF, JIT_ON, PrimitiveRegistry, Run,
    ValueSemantics,
};
use mt_process::Process;
use mt_sched::{Mode, Scheduler};
use mt_values::Values;

static IMAGE: OnceLock<Vec<u8>> = OnceLock::new();
static SERIAL: Mutex<()> = Mutex::new(());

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

struct Session {
    heap: Heap,
    interp: Interpreter,
    values: Arc<Values>,
}

/// A session under `mode`, its heap's switch `low_latency`, the JIT `setting`.
fn open(mode: Mode, setting: u8, low_latency: bool) -> Session {
    let config = HeapConfig {
        low_latency,
        ..HeapConfig::default()
    };
    let opened = open_image_bytes_with(image_bytes(), config).expect("the image opens");
    let persisted = opened.roots.clone();
    let heap = opened.heap;
    assert_eq!(heap.low_latency(), low_latency);
    let values = Arc::new(opened.values);
    let sched = Arc::new(Scheduler::new(mode));
    let mut interp = Interpreter::new(&heap);
    interp.set_registry(registry());
    mt_facilities::install(&mut interp);
    mt_tx::install(&mut interp);
    interp.set_scheduler(sched);
    interp.set_value_semantics(Box::new(Semantics(Arc::clone(&values))));
    interp
        .restore_actors(&heap, &persisted)
        .expect("the image's actors restore");
    if setting != JIT_OFF {
        interp
            .world
            .enable_jit(false, mt_jit::REGION_BYTES, mt_jit::REGION_BYTES)
            .expect("a code region on this machine");
    }
    Session {
        heap,
        interp,
        values,
    }
}

impl Session {
    fn process(&mut self, source: &str) -> Process {
        let nil = self.interp.nil();
        let effects = registry()
            .table()
            .into_iter()
            .map(|(name, effect)| (name.to_string(), effect))
            .collect();
        let wrapped = format!("[ {source} ] value printString");
        let method = compile_doit_into_image(
            &mut self.heap,
            &mut self.interp,
            &self.values,
            &wrapped,
            nil,
            None,
            &effects,
            true,
        )
        .unwrap_or_else(|e| panic!("{source}: {e}"));
        // Read again: the compiler allocates in the heap, and a collection there moves `nil`.
        let nil = self.interp.nil();
        self.interp
            .spawn(&mut self.heap, nil, method, &[])
            .expect("spawn")
    }

    /// `source` run through the executor: its answer's `printString` and the out-of-line path's
    /// entries meanwhile.
    fn eval(&mut self, source: &str) -> (String, u64) {
        let process = self.process(source);
        let before = mt_heap::local_slow_paths();
        let mut executor = Executor::new(&mut self.interp, &mut self.heap);
        let pid = executor.admit(process).expect("admitted");
        let run = executor.run_until(pid, Some(500_000_000), None);
        let entries = mt_heap::local_slow_paths() - before;
        let answer = match run {
            Run::Done(v) if v.is_reference() => String::from_utf8_lossy(self.heap.bytes(v)).into(),
            other => format!("{other:?}"),
        };
        (answer, entries)
    }
}

/// The SmallInteger whose bits are space 3's base plus one under the default heap's base: C.3's
/// inline test (i) cannot tell it from a reference into space 3, so each store of it reaches the
/// out-of-line path once, which answers at its `is_reference` test.
fn probe() -> i64 {
    let raw = HeapConfig::default().base + mt_heap::LOCAL_SPACE as u64 * mt_heap::SPACE_STRIDE + 1;
    let value = Oop::small_integer((raw >> 1) as i64).expect("a SmallInteger");
    assert_eq!(value.raw(), raw);
    (raw >> 1) as i64
}

/// The doits, each with the stores of the probe it makes — into holders a collection of the heap
/// made global first (since slice WS-Y3 a holder of the process's own local space takes the store
/// inline, C.3 (ii)): the bytecodes' own stores — a block's
/// into its outer context (`StoreOuterTemporary`), a method's into its materialised context
/// (`StoreTemporary`): the on twin's form, compiled code's predicate —, the primitives' stores
/// (`at:put:`, `instVarAt:put:`: the switch tested), and the stores of references, which pass
/// inline. The blocks are held in a variable, so that the compiler does not inline them.
fn doits() -> Vec<(String, u64)> {
    let k = probe();
    vec![
        // First, before any domain of the session ended: a domain that adopts an ended one's
        // chunk (C.4 as amended by slice WS-Y3b) allocates beside escaped objects, in granules
        // whose owner entries carry LX, and its stores into those holders take the out-of-line
        // path, which answers there.
        (
            "| var t a | a := Array new: 4. 1 to: 300 do: [ :i | [ t := Array new: 2 ] value. \
             a at: i \\\\ 4 + 1 put: t ]. a size"
                .to_string(),
            0,
        ),
        (
            format!(
                "| var t b | t := 0. b := [ t := {k} ]. RuntimeDiagnostics collectGarbage. \
                 1 to: 200 do: [ :i | b value ]. t = {k}"
            ),
            200,
        ),
        (
            format!(
                "| var t b | t := 0. b := [ t ]. RuntimeDiagnostics collectGarbage. \
                 1 to: 180 do: [ :i | t := {k} ]. b value = {k}"
            ),
            180,
        ),
        (
            format!(
                "| a | a := Array new: 1. RuntimeDiagnostics collectGarbage. \
                 1 to: 150 do: [ :i | a at: 1 put: {k} ]. a first = {k}"
            ),
            150,
        ),
        (
            format!(
                "| m | m := Message basicNew. RuntimeDiagnostics collectGarbage. \
                 1 to: 120 do: [ :i | m instVarAt: 1 put: {k} ]. (m instVarAt: 1) = {k}"
            ),
            120,
        ),
    ]
}

/// Skips the JIT's leg where the system gives no executable region (ADR-036 C.1).
fn region_available() -> bool {
    mt_jit::Region::new(mt_jit::REGION_BYTES, false).is_ok()
}

/// Every executor honours the switch (D195 (2)): the reference executor, the parallel one
/// interpreted and the parallel one with the JIT on test the predicate at every store of the
/// probe with the switch on, and at none with it off; the answers are the same.
#[test]
fn every_executor_tests_the_stores_as_the_switch_says() {
    let _serial = SERIAL.lock().unwrap_or_else(PoisonError::into_inner);
    let mut settings = vec![
        (
            "the reference executor",
            Mode::Reference { seed: 1 },
            JIT_OFF,
        ),
        ("the interpreter", Mode::Parallel { workers: 1 }, JIT_OFF),
    ];
    if region_available() {
        settings.push(("the JIT", Mode::Parallel { workers: 1 }, JIT_ON));
    }
    for (name, mode, setting) in settings {
        for low_latency in [false, true] {
            let mut session = open(mode, setting, low_latency);
            for (doit, stores) in doits() {
                let (answer, entries) = session.eval(&doit);
                let want = if doit.ends_with("a size") {
                    "4"
                } else {
                    "true"
                };
                assert_eq!(answer, want, "{name}, --low-latency {low_latency}: {doit}");
                // Since slice WS-Y3 the out-of-line path also takes the escapes of the doit's
                // local objects (a few, its answer's among them): at least the probe's stores.
                if low_latency {
                    assert!(
                        entries >= stores && entries <= stores + 16,
                        "{name}: the out-of-line path's entries {entries}, {stores} stores: {doit}"
                    );
                } else {
                    assert_eq!(entries, 0, "{name}, the switch off: {doit}");
                }
            }
        }
    }
}

/// With the switch on, compiled `Plain` code tests the predicate inline and takes the miss to
/// the interpreter's on twin at each store of the probe (ADR-037 C.3, F.3; `local_predicate` on
/// arm64 since slice WS-Y2, on x86-64 since WS-Y5): the probe's bits fall in space 3's stride and
/// the holder, a context the global stop left global, is no L chunk's, so the block's compiled
/// store misses 200 times more than with the switch off, and the store is counted once, by the
/// twin.
#[test]
fn compiled_stores_miss_to_the_on_twin() {
    let _serial = SERIAL.lock().unwrap_or_else(PoisonError::into_inner);
    if !region_available() {
        return;
    }
    let k = probe();
    let doit = format!(
        "| var t b | t := 0. b := [ t := {k} ]. RuntimeDiagnostics collectGarbage. \
         1 to: 200 do: [ :i | b value ]. t = {k}"
    );
    mt_interp::jit::collect_stats(true);
    let mut misses = Vec::new();
    for low_latency in [false, true] {
        let _ = mt_interp::jit::take_totals();
        let mut session = open(Mode::Parallel { workers: 1 }, JIT_ON, low_latency);
        let (answer, entries) = session.eval(&doit);
        assert_eq!(answer, "true");
        if low_latency {
            assert!((200..=216).contains(&entries), "{entries}");
        } else {
            assert_eq!(entries, 0);
        }
        let t = mt_interp::jit::take_totals();
        assert!(t.entries > 0, "compiled code ran: {t:?}");
        misses.push(t.exits[mt_jit::EXIT_STEP_MISS as usize]);
    }
    mt_interp::jit::collect_stats(false);
    assert!(
        misses[1] >= misses[0] + 200,
        "the compiled store missed at each probe: {misses:?}"
    );
}

/// What is wrong before the stop in `a_stop_that_the_checks_ask_for_comes_after_every_domain_was_read`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Planted {
    Nothing,
    /// A global object names an object of the process that waits.
    InAGlobalObject,
    /// So does a slot of its stack below the mark, which a local collection doesn't read as a root.
    BelowTheMark,
}

/// ADR-037 H: where the checks' scans read mostly garbage they ask for a global stop, and every
/// domain is checked before it. So a violation of a process that waits meanwhile is found, though its
/// own next collection, which would have found it, comes after the stop. Without one, nothing is.
#[test]
fn a_stop_that_the_checks_ask_for_comes_after_every_domain_was_read() {
    let _serial = SERIAL.lock().unwrap_or_else(PoisonError::into_inner);
    let checked = LocalConfig {
        verify: true,
        ..LocalConfig::default()
    };
    for planted in [
        Planted::Nothing,
        Planted::InAGlobalObject,
        Planted::BelowTheMark,
    ] {
        let mut session =
            with_local_config(checked, || open(Mode::Reference { seed: 1 }, JIT_OFF, true));
        // The store into a global leaves the process no local object (its row freezes), so that its
        // frames until then lie below the mark; the array comes in a frame above it.
        let (answer, _) = session.eval(
            "Task execute: [ | var down | \
                 down := [ :n | n = 0 \
                     ifTrue: [ Smalltalk at: #Shared put: 1. \
                         [ | kept | kept := Array new: 3. \
                             SystemClock sleepMillis: 100000000. kept at: 1 ] value ] \
                     ifFalse: [ (down value: n - 1) printString ] ]. \
                 down value: 20 ]. \
             1 to: 500 do: [ :i | Processor yield ]. RuntimeDiagnostics collectLocalGarbage. 1",
        );
        assert_eq!(answer, "1");
        let sched = Arc::clone(&session.interp.sched);
        let heap = &mut session.heap;
        let mut kept = None;
        for pid in sched.pids() {
            sched.with_process(pid, |process| {
                process.trace(Visit::Read, &mut |o: &mut Oop| {
                    if heap.is_plain_local_of(pid.0, *o) {
                        kept = Some((pid, *o));
                    }
                });
            });
        }
        let (pid, kept) = kept.expect("the process that waits has a local object");
        match planted {
            Planted::Nothing => {}
            Planted::InAGlobalObject => {
                let array = session.interp.class_of(heap, kept).expect("its class");
                let array = heap.class_index_of(array).expect("a class");
                let worker = heap.worker();
                let request = AllocRequest::pointers(array, 1);
                let holder = heap
                    .alloc(worker, &mut RootSet::new(), request)
                    .expect("room for a global object");
                heap.set_slot_as::<Unengaged>(holder, 0, kept);
            }
            Planted::BelowTheMark => {
                let mark = heap.local_parked_stack_mark(pid.0);
                let below = sched.with_process(pid, |process| {
                    let (_, stack) = process.local_roots_from(mark.generation, mark.frame);
                    process.stack[..stack].last_mut().map(|slot| *slot = kept)
                });
                assert!(below.flatten().is_some(), "{mark:?}");
            }
        }
        let stops = heap.local_counters().stops;
        // Objects past the size cut are global, and garbage at once; each collection scans.
        let (answer, _) = session.eval(
            "1 to: 300 do: [ :i | Array new: 4000 ]. \
             1 to: 400 do: [ :i | RuntimeDiagnostics collectLocalGarbage. Array new: 3 ]. 2",
        );
        assert_eq!(answer, "2");
        let counters = session.heap.local_counters();
        assert!(counters.stops > stops, "{counters:?}");
        let found = u64::from(planted != Planted::Nothing);
        assert_eq!(counters.violations, found, "{planted:?}: {counters:?}");
    }
}

/// Level 0's modes have no on twin (ADR-037 F.3): a `World` given a Level 0 form over a heap that
/// engaged the local space refuses to run Level 0's quantum, whatever wired the pair (the command
/// line refuses it before any session).
#[test]
#[should_panic(expected = "Level 0 with the process-local young space engaged")]
fn level0_over_a_low_latency_heap_is_refused() {
    let mut session = open(Mode::Reference { seed: 1 }, JIT_OFF, true);
    session.interp.world.set_level0(true);
    let _ = session.eval("3 + 4");
}

/// RV-Y1's case driven by `RuntimeDiagnostics collectLocalGarbage` (ADR-037 B.2's `stringAt`;
/// slice WS-Y3, the brief's item 9 and merge gate 4): s1, 'é' and 60 $a, is read at 50 — its
/// position kept —, dropped and collected locally; s2, 20 'é' and 22 $b, the same 62 bytes built
/// by the same allocations over the same holes, takes s1's address, and `s2 at: 30` answers $b.
/// The epoch's refusals (`char_positions_stale`) show the case met: s2 at s1's address with a way
/// still naming it. In every executor, the switch on.
#[test]
fn a_string_recycled_at_its_address_reads_its_own_characters() {
    let _serial = SERIAL.lock().unwrap_or_else(PoisonError::into_inner);
    let mut settings = vec![
        (
            "the reference executor",
            Mode::Reference { seed: 1 },
            JIT_OFF,
        ),
        ("the interpreter", Mode::Parallel { workers: 1 }, JIT_OFF),
    ];
    if region_available() {
        settings.push(("the JIT", Mode::Parallel { workers: 1 }, JIT_ON));
    }
    // The UTF-8 bytes are prepared and kept first, and a local collection precedes s1, so that
    // s1 and s2, each one allocation of 62 bytes (`decodeUtf8From:to:`), find the same holes.
    let doit = "| ca cb a b s2 r var s1 | \
         ca := Array new: 61 withAll: $a. ca at: 1 put: (Character value: 233). \
         a := (String withAll: ca) asByteArray. \
         cb := Array new: 42 withAll: $b. \
         1 to: 20 do: [ :i | cb at: i put: (Character value: 233) ]. \
         b := (String withAll: cb) asByteArray. \
         RuntimeDiagnostics collectLocalGarbage. \
         s1 := a decodeUtf8From: 1 to: 62. (s1 at: 50) = $a ifFalse: [ ^ #s1 ]. s1 := nil. \
         RuntimeDiagnostics collectLocalGarbage. \
         s2 := b decodeUtf8From: 1 to: 62. r := s2 at: 30. \
         (r = $b and: [ (s2 at: 20) = (Character value: 233) ]) ifFalse: [ ^ r ]. true";
    for (name, mode, setting) in settings {
        let mut session = open(mode, setting, true);
        let stale = mt_interp::primitives::char_positions_stale();
        let (answer, _) = session.eval(doit);
        assert_eq!(answer, "true", "{name}");
        assert!(
            mt_interp::primitives::char_positions_stale() > stale,
            "{name}: s2 took s1's address while a way named it"
        );
    }
}
