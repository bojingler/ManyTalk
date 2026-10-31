//! Restricted Level 0 at the interpreter's level (ADR-022 B–E, H.1–H.2, I, K.3; slice WS-L1.1),
//! over the kernel image built from `corpus/`: the `Level0` mode's candidacy and issue, the
//! `Speculative` mode's run on the reference executor's one worker (helped at observation, F.4,
//! H.1), acceptance with the result substituted where the deferred reference stands (C.5, D.4),
//! the drop and the rewind for every cause (C.7) — a guard, a signal —, the resolution points
//! (D.3: a send's operands, a special send's slow path, a return, a block's creation,
//! `thisContext`), the full table (C.2), the counters (N.3), the flag off (A.4), the seeded replay
//! (F.4) and collections with attempts live (D.7, I); since slice WS-L1.2 `withoutLevelZeroDo:`'s
//! extent (N.1, F.2) and a method the predictor suppresses until the epoch moves (H.2's
//! suppression bit); since slice WS-L1.5 a refusal of the operands teaching the method's record,
//! a slot freed at its acceptance and, in the measuring build `level0-stats`, the per-method
//! attribution summing to the session's counters. Every answer is the inline execution's: each
//! doit runs with the flag and without it, and the two answers' `printString`s are equal. The
//! image is built once per test binary.

use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock};

use mt_boot::{
    BootOptions, ValuesCompleter, build_image_bytes, compile_doit_into_image, open_image_bytes,
    plan_corpus,
};
use mt_core::Oop;
use mt_heap::{Heap, HeapConfig, Roots};
use mt_interp::level0::{
    LEVEL0_BACKOFF_MAX, LEVEL0_DROP_BACKOFF_MAX, LEVER_CAPS, LEVER_FREE, LEVER_REFUSAL,
};
use mt_interp::{
    AllocContext, BigIntegerOps, CompareOp, CompileRequest, CompletionFailure, Executor, Host,
    HostError, IntegerOp, Interpreter, PrimitiveRegistry, Run, ValueSemantics,
};
use mt_sched::{Mode, Scheduler};
use mt_values::Values;

static IMAGE: OnceLock<Vec<u8>> = OnceLock::new();

/// The registry `manytalk` assembles: the kernel table, the facilities, the transactions'.
fn registry() -> PrimitiveRegistry {
    PrimitiveRegistry::with(&[
        mt_interp::primitives::PRIMITIVES,
        mt_facilities::PRIMITIVES,
        mt_tx::PRIMITIVES,
    ])
}

/// The kernel image as `manytalk build` makes it (ADR-009): the corpus lowered, then the boot phase
/// — `Smalltalk bootstrap` in a shared process, which seals the global bindings (tag 1, read
/// plainly inside an attempt, B.2), and the actors' turns drained — and the heap saved booted.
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
        let (lowered, _) = build_image_bytes(&plan, &options, Box::new(ValuesCompleter::new()))
            .expect("the corpus lowers into an image");
        let mut s = Session::over(&lowered, 1, false);
        let smalltalk = s.heap.slot(
            s.heap.image_root(),
            mt_core::layout::special_objects::SMALLTALK,
        );
        let bootstrap = mt_interp::runtime::find_symbol(&s.heap, &s.interp, "bootstrap")
            .expect("SystemDictionary>>bootstrap is in the image");
        let mut boot = s
            .interp
            .new_shared_process(&mut s.heap)
            .expect("a boot process");
        let smalltalk = if smalltalk.is_reference() {
            s.heap.slot(
                s.heap.image_root(),
                mt_core::layout::special_objects::SMALLTALK,
            )
        } else {
            smalltalk
        };
        s.interp
            .start_send(&mut s.heap, &mut boot, smalltalk, bootstrap, &[])
            .expect("the boot starts");
        let pid = Executor::new(&mut s.interp, &mut s.heap)
            .admit(boot)
            .expect("admitted");
        match Executor::new(&mut s.interp, &mut s.heap).run_until(pid, Some(2_000_000_000), None) {
            Run::Done(_) => {}
            other => panic!(
                "Smalltalk bootstrap: {other:?}\n{}",
                s.transcript.lock().unwrap()
            ),
        }
        let nil = s.interp.nil();
        assert_eq!(
            Executor::new(&mut s.interp, &mut s.heap).run_all(Some(2_000_000_000)),
            Run::Done(nil),
            "the boot's actors drain"
        );
        let roots = s
            .interp
            .persist_actors(&mut s.heap)
            .expect("every actor is idle");
        let mut meta = mt_boot::read_header(&lowered).expect("a header").meta;
        meta.flags |= mt_boot::image_flags::IMAGE_FLAG_BOOTED;
        let byte_array = s
            .interp
            .well_known_class(mt_core::layout::well_known_classes::BYTE_ARRAY)
            .expect("ByteArray");
        let state = s.values.state().to_bytes();
        let values = Arc::clone(&s.values);
        let Session { mut heap, .. } = s;
        mt_boot::save_heap(
            &mut heap,
            byte_array,
            &state,
            &mut |heap, oop| {
                values
                    .complete_bytes(heap, oop)
                    .map_err(mt_boot::CompleterError::Values)
            },
            &meta,
            roots.as_ref().map_or(&[], |roots| roots.as_slice()),
        )
        .expect("the heap saves")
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

/// `BigIntegerOps` over `mt_values`, as `manytalk` installs it.
struct BigInts(Values);

fn map_op(op: IntegerOp) -> mt_values::IntegerOp {
    use mt_values::IntegerOp as V;
    match op {
        IntegerOp::Add => V::Add,
        IntegerOp::Sub => V::Sub,
        IntegerOp::Mul => V::Mul,
        IntegerOp::FloorDiv => V::FloorDiv,
        IntegerOp::FloorMod => V::FloorMod,
        IntegerOp::Quo => V::Quo,
        IntegerOp::Rem => V::Rem,
        IntegerOp::BitAnd => V::BitAnd,
        IntegerOp::BitOr => V::BitOr,
        IntegerOp::BitXor => V::BitXor,
        IntegerOp::BitShift => V::BitShift,
    }
}

impl BigIntegerOps for BigInts {
    fn arithmetic(
        &self,
        heap: &mut Heap,
        roots: &mut dyn Roots,
        alloc: AllocContext,
        op: IntegerOp,
        a: Oop,
        b: Oop,
    ) -> Option<Oop> {
        let (x, y) = (self.0.integer_of(heap, a)?, self.0.integer_of(heap, b)?);
        let r = mt_values::integer_arithmetic(map_op(op), &x, &y).ok()?;
        self.0.alloc_integer(heap, alloc.worker, roots, &r).ok()
    }

    fn compare(&self, heap: &Heap, op: CompareOp, a: Oop, b: Oop) -> Option<bool> {
        let (x, y) = (self.0.integer_of(heap, a)?, self.0.integer_of(heap, b)?);
        let ordering = mt_values::integer_compare(&x, &y);
        Some(match op {
            CompareOp::Less => ordering.is_lt(),
            CompareOp::Greater => ordering.is_gt(),
            CompareOp::LessOrEqual => ordering.is_le(),
            CompareOp::GreaterOrEqual => ordering.is_ge(),
        })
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

/// The counters of `RuntimeDiagnostics levelZero` after the mode, by name (ADR-022 N.1).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Counts {
    candidates: u64,
    attempts: u64,
    accepted: u64,
    dropped: u64,
    by_guard: u64,
    by_exception: u64,
    by_epoch: u64,
    by_cancellation: u64,
    by_pressure: u64,
    helped: u64,
    waited: u64,
    rewinds: u64,
    suppressed: u64,
    live: u64,
}

impl Counts {
    fn of(counts: [u64; 14]) -> Counts {
        Counts {
            candidates: counts[0],
            attempts: counts[1],
            accepted: counts[2],
            dropped: counts[3],
            by_guard: counts[4],
            by_exception: counts[5],
            by_epoch: counts[6],
            by_cancellation: counts[7],
            by_pressure: counts[8],
            helped: counts[9],
            waited: counts[10],
            rewinds: counts[11],
            suppressed: counts[12],
            live: counts[13],
        }
    }
}

struct Session {
    heap: Heap,
    interp: Interpreter,
    values: Arc<Values>,
    transcript: Arc<Mutex<String>>,
}

impl Session {
    /// A session over the image under the reference executor with `seed`, restricted Level 0 on
    /// when `level0` holds (`--level0`, ADR-022 A.1).
    fn open(seed: u64, level0: bool) -> Session {
        Session::over(image_bytes(), seed, level0)
    }

    /// [`open`](Self::open) over the image `bytes`.
    fn over(bytes: &[u8], seed: u64, level0: bool) -> Session {
        let opened = open_image_bytes(bytes, HeapConfig::default().base).expect("the image opens");
        let persisted = opened.roots.clone();
        let heap = opened.heap;
        let values = Arc::new(opened.values);
        let sched = Arc::new(Scheduler::new(Mode::Reference { seed }).with_quantum(64));
        let mut interp = Interpreter::new(&heap);
        interp.set_registry(registry());
        mt_facilities::install(&mut interp);
        mt_tx::install(&mut interp);
        interp.set_scheduler(Arc::clone(&sched));
        interp.set_value_semantics(Box::new(Semantics(Arc::clone(&values))));
        interp.set_big_integers(Box::new(BigInts(Values::new(&heap, *values.known()))));
        let transcript = Arc::new(Mutex::new(String::new()));
        interp.set_host(Box::new(TestHost {
            transcript: Arc::clone(&transcript),
        }));
        interp
            .restore_actors(&heap, &persisted)
            .expect("the image's actors restore");
        interp.world.set_level0(level0);
        Session {
            heap,
            interp,
            values,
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

    /// Runs `source` in a process of its own and answers the `printString` of its value.
    fn eval(&mut self, source: &str) -> String {
        let wrapped = format!("[ {source} ] value printString");
        let method = self.compile(&wrapped);
        let nil = self.interp.nil();
        let process = self
            .interp
            .spawn(&mut self.heap, nil, method, &[])
            .expect("spawn");
        let pid = Executor::new(&mut self.interp, &mut self.heap)
            .admit(process)
            .expect("admitted");
        match Executor::new(&mut self.interp, &mut self.heap).run_until(
            pid,
            Some(200_000_000),
            None,
        ) {
            Run::Done(v) if v.is_reference() => String::from_utf8_lossy(self.heap.bytes(v)).into(),
            other => panic!("{source}: {other:?}\n{}", self.transcript.lock().unwrap()),
        }
    }

    fn counts(&self) -> Counts {
        Counts::of(self.interp.world.level0_counters().snapshot())
    }
}

/// `source`'s answer with restricted Level 0 under `seed`, checked against the inline
/// execution's answer (the flag off), with the counters of the flagged run.
fn both(seed: u64, source: &str) -> (String, Counts) {
    let inline = Session::open(seed, false).eval(source);
    let mut flagged = Session::open(seed, true);
    let answer = flagged.eval(source);
    assert_eq!(
        answer, inline,
        "{source}: the flagged answer is the inline one (§21.4)"
    );
    (answer, flagged.counts())
}

#[test]
fn independent_pure_sends_are_issued_helped_and_accepted() {
    // ADR-022 C.1, C.3, C.5, D.4, H.1: two sends of methods with a loop (`factorial`, `gcd:`) on
    // immediate receivers are candidates; under the reference executor the one worker runs each
    // attempt when the seed picks its entry or helps it at the observation, and the results are
    // substituted where the deferred references stand. The answer's `printString` (the harness's)
    // is a candidate too, whose `printOn:base:` writes the continuation's builder: a guard, and
    // the predictor suppresses it (H.2) — the only drops.
    for seed in 1..=4 {
        let (answer, counts) = both(seed, "| a b | a := 30 factorial. b := 1071 gcd: 462. a + b");
        assert_eq!(answer, "265252859812191058636308480000021");
        assert!(counts.attempts >= 2, "seed {seed}: {counts:?}");
        assert!(counts.accepted >= 2, "seed {seed}: {counts:?}");
        assert_eq!(counts.dropped, counts.by_guard, "seed {seed}: {counts:?}");
        assert_eq!(counts.dropped, counts.rewinds, "seed {seed}: {counts:?}");
        assert!(counts.suppressed >= 1, "seed {seed}: {counts:?}");
        assert_eq!(counts.live, 0, "nothing live after the run");
    }
}

#[test]
fn a_guard_drops_the_attempt_and_the_send_reexecutes_inline_at_its_position() {
    // ADR-022 B.2, C.7: `printOn:base:` is a candidate — its own code stores nothing but its
    // temporaries — whose argument is the continuation's builder, admitted (C.1), and whose write
    // into it is a guard: the attempt drops, the frame is rewound to the send, which re-executes
    // inline and writes the builder exactly once.
    let (answer, counts) = both(
        1,
        "| s | s := StringBuilder new. 12345 printOn: s base: 10. s contents",
    );
    assert_eq!(answer, "'12345'");
    assert!(counts.by_guard >= 1, "{counts:?}");
    assert!(counts.rewinds >= 1, "{counts:?}");
    assert_eq!(counts.live, 0);
}

#[test]
fn a_rewind_restores_the_operands_pending_under_the_send() {
    // ADR-022 C.7 (slice WS-L1.1): a cascade's middle part is a candidate whose attempt drops
    // (its callee writes the continuation's writer, a guard) after the cascade's last part has
    // consumed the receiver the earlier parts duplicated; the rewind rebuilds the frame's region
    // from its snapshot — temporaries and pending operands — so the parts re-execute inline on
    // the right stack.
    let source = "| writer | writer := ByteWriter new. writer nextPutUint16: 16r0102; \
                  nextPutUint32: 16r03040506; nextPutUint64: 16r0708090A0B0C0D0E. \
                  writer contents";
    for seed in 1..=3 {
        let (answer, counts) = both(seed, source);
        assert_eq!(answer, "#[1 2 3 4 5 6 7 8 9 10 11 12 13 14]");
        assert!(counts.rewinds >= 1, "seed {seed}: {counts:?}");
        assert_eq!(counts.live, 0);
    }
}

#[test]
fn a_signal_inside_the_attempt_drops_it_and_the_inline_send_signals_into_the_handler() {
    // ADR-022 B.2, §25.4: no handler runs inside an attempt; `-3 factorial` signals, the attempt
    // drops (cause `Exception`), and the inline re-execution signals into the continuation's
    // handler at the send's position.
    let (answer, counts) = both(
        1,
        "[ | a b | a := -3 factorial. b := 20 factorial. a + b ] on: Error do: [ :e | 42 ]",
    );
    assert_eq!(answer, "42");
    assert!(counts.by_exception >= 1, "{counts:?}");
    assert_eq!(counts.live, 0);
}

#[test]
fn every_resolution_point_resolves_before_its_effect() {
    // ADR-022 D.3, E.1: a special send's slow path, a send's argument, a block's creation (row 11),
    // `thisContext` (row 8), a conditional jump and the frame's return each resolve the deferred
    // reference before they act.
    for source in [
        "| a | a := 25 factorial. a + 1",
        "| a | a := 25 factorial. a printString size",
        "| a b | a := 25 factorial. b := [ a + 1 ]. b value",
        "| a c | a := 25 factorial. c := thisContext. a",
        "| a | a := 1071 gcd: 462. a = 21 ifTrue: [ #yes ] ifFalse: [ #no ]",
        "| a | a := 1071 gcd: 462. (a > 0) ifTrue: [ a ] ifFalse: [ 0 ]",
        "25 factorial",
    ] {
        let (_, counts) = both(1, source);
        assert!(counts.attempts >= 1, "{source}: {counts:?}");
        assert_eq!(counts.live, 0, "{source}");
    }
}

#[test]
fn a_full_table_runs_the_next_send_inline() {
    // ADR-022 C.2: eight slots; the ninth independent candidate send of one frame finds none and
    // runs inline — never a failure, never a wait.
    let source = "| a b c d e f g h i | a := 20 factorial. b := 21 factorial. \
                  c := 22 factorial. d := 23 factorial. e := 24 factorial. f := 25 factorial. \
                  g := 26 factorial. h := 27 factorial. i := 28 factorial. \
                  a + b + c + d + e + f + g + h + i";
    let (_, counts) = both(1, source);
    // At most eight of the nine sends ran as attempts, all accepted at the sum. Since slice
    // WS-L1.5 (lever 2) their slots are freed at their acceptance, so the answer's `printString`
    // issues attempts of its own after them, which its writes drop: the accepted ones count.
    assert!(counts.accepted <= 8, "{counts:?}");
    assert!(counts.candidates > counts.attempts, "{counts:?}");
}

#[test]
fn without_level_zero_do_turns_candidacy_off_for_its_extent_on_every_exit() {
    // ADR-022 N.1, F.2 (slice WS-L1.2): no candidate inside the extent — nested extents
    // included —, and the extent ends however the block ends: after a normal return and after an
    // exception's unwinding through it the process's sends are candidates again (counted under the
    // flag; nothing is counted without it, so the answers agree).
    let source = "| inside before after again | \
                  before := RuntimeDiagnostics levelZero. \
                  RuntimeDiagnostics withoutLevelZeroDo: [ \
                      RuntimeDiagnostics withoutLevelZeroDo: [ 30 factorial ]. 31 factorial ]. \
                  [ RuntimeDiagnostics withoutLevelZeroDo: [ 32 factorial. Error signal: 'out' ] ] \
                      on: Error do: [ :e | e return: nil ]. \
                  after := RuntimeDiagnostics levelZero. \
                  inside := (after at: 2) - (before at: 2). \
                  33 factorial. \
                  again := (RuntimeDiagnostics levelZero at: 2) - (after at: 2). \
                  { inside. again > 0 or: [ RuntimeDiagnostics levelZeroMode == #disabled ] }";
    for seed in 1..=3 {
        let (answer, counts) = both(seed, source);
        assert_eq!(answer, "#(0 true)", "seed {seed}: {counts:?}");
        assert_eq!(counts.live, 0);
    }
    // A block that takes an argument is refused before effect.
    let (answer, _) = both(
        1,
        "[ RuntimeDiagnostics withoutLevelZeroDo: [ :x | x ] ] on: InvalidArgument \
         do: [ :e | e return: #refused ]",
    );
    assert_eq!(answer, "#refused");
}

#[test]
fn a_method_suppressed_until_the_epoch_moves_is_no_candidate_any_more() {
    // ADR-022 H.2 (slice WS-L1.2): a method whose every attempt a guard drops is suppressed after
    // each drop for 2, 4, … 2^cap candidacies — counted down on its cache entry's suppression
    // bit, each a candidacy the predictor suppressed —, then until the epoch moves, when its byte
    // has neither bit and its sends count nothing: about cap + 1 guard drops teach the lessons
    // (the attempts issued before a lesson arrives are abandoned by its rewind), the suppressed
    // candidacies are about the back-off's 2 + 4 + … + 2^cap, and fewer than 3000 sends were
    // candidates. The cap of a drop's lesson is 2 since slice WS-L1.5 (lever 3), 10 before.
    let cap = if LEVER_CAPS {
        LEVEL0_DROP_BACKOFF_MAX
    } else {
        LEVEL0_BACKOFF_MAX
    };
    let lessons = u64::from(cap) + 1;
    let backoff: u64 = (1..=cap).map(|k| 1u64 << k).sum();
    let source = "| s | s := StringBuilder new. \
                  1 to: 3000 do: [ :i | 7 printOn: s base: 10 ]. s size";
    let (answer, counts) = both(1, source);
    assert_eq!(answer, "3000");
    assert!(
        (lessons - 1..=lessons + 3).contains(&counts.by_guard),
        "{counts:?}"
    );
    assert_eq!(
        counts.dropped,
        counts.by_guard + counts.by_cancellation,
        "{counts:?}"
    );
    assert!(counts.suppressed >= backoff * 9 / 10, "{counts:?}");
    assert!(
        counts.candidates < 3000,
        "the suppressed method stops counting: {counts:?}"
    );
    assert_eq!(counts.live, 0);
}

#[test]
fn a_receiver_never_admissible_teaches_its_methods_record() {
    // ADR-022 C.1 item 2, H.2 as slice WS-L1.5 amends them (lever 1): `OrderedCollection >> at:`
    // reads its receiver's slots, and a collection of the process's own is no receiver an
    // attempt may read, so every candidacy of the send is refused. The refusal teaches the
    // method's record as a drop does — suppressed for 2, then 4 candidacies, then (with lever 3's
    // cap of 2) until the epoch moves —, so that a few refusals stand for the 300 sends; before,
    // each send paid the whole candidacy test and was refused.
    let source = "| oc var sum | oc := OrderedCollection new. \
                  1 to: 300 do: [ :i | oc addLast: i ]. \
                  sum := 0. 1 to: 300 do: [ :i | sum := sum + (oc at: i) ]. sum";
    for seed in 1..=2 {
        let (answer, counts) = both(seed, source);
        assert_eq!(answer, "45150", "seed {seed}");
        let refused = counts.candidates - counts.suppressed - counts.attempts;
        if LEVER_REFUSAL {
            assert!(refused < 40, "seed {seed}: {counts:?}");
            assert!(counts.suppressed >= 6, "seed {seed}: {counts:?}");
        } else {
            assert!(refused >= 300, "seed {seed}: {counts:?}");
        }
        assert_eq!(counts.live, 0);
    }
}

#[test]
fn an_accepted_slot_is_freed_at_its_acceptance() {
    // ADR-022 D.5 as slice WS-L1.5 amends it (lever 2): an accepted slot is freed at its
    // acceptance — its result substituted everywhere the deferred reference can stand —, so a
    // loop whose candidate sends are each observed before the next issues more attempts than the
    // table has slots from one frame; before, a resolved slot stayed until its frame returned,
    // and the ninth send of the loop found the table full until the loop's frame returned.
    let source = "| var sum | sum := 0. 1 to: 40 do: [ :i | sum := sum + (i + 20) factorial ]. sum";
    for seed in 1..=3 {
        let (_, counts) = both(seed, source);
        if LEVER_FREE {
            assert!(counts.attempts > 9, "seed {seed}: {counts:?}");
        } else {
            assert!(counts.attempts <= 9, "seed {seed}: {counts:?}");
        }
        assert_eq!(
            counts.attempts,
            counts.accepted + counts.dropped,
            "{counts:?}"
        );
        assert_eq!(counts.live, 0);
    }
}

#[cfg(feature = "level0-stats")]
#[test]
fn the_per_method_attribution_sums_to_the_session_counters() {
    // Slice WS-L1.5's measuring build (`level0-stats`): the per-method counts of the reference
    // executor's one worker sum to `RuntimeDiagnostics levelZero`'s, cause by cause, every
    // candidacy ends suppressed, refused or issued, and the rows name their methods.
    use mt_interp::level0_stats::MethodStats;
    for (seed, source) in [
        (1, "| a b | a := 30 factorial. b := 1071 gcd: 462. a + b"),
        (
            2,
            "| s | s := StringBuilder new. 1 to: 40 do: [ :i | i printOn: s base: 10 ]. s size",
        ),
        (
            1,
            "[ | a b | a := -3 factorial. b := 20 factorial. a + b ] on: Error do: [ :e | 42 ]",
        ),
        (
            3,
            "| oc var sum | oc := OrderedCollection new. 1 to: 30 do: [ :i | oc addLast: i ]. \
             sum := 0. 1 to: 30 do: [ :i | sum := sum + (oc at: i) ]. sum",
        ),
        (
            1,
            "| a b c d e f g h i | a := 20 factorial. b := 21 factorial. c := 22 factorial. \
             d := 23 factorial. e := 24 factorial. f := 25 factorial. g := 26 factorial. \
             h := 27 factorial. i := 28 factorial. a + b + c + d + e + f + g + h + i",
        ),
    ] {
        let mut session = Session::open(seed, true);
        session.eval(source);
        let counts = session.counts();
        let rows = session.interp.level0_stats().rows();
        let mut sum = MethodStats::default();
        for (_, row) in &rows {
            sum.add(row);
            assert_eq!(
                row.candidates,
                row.suppressed + row.refused_total() + row.attempts,
                "{source}: {row:?}"
            );
        }
        assert_eq!(sum.candidates, counts.candidates, "{source}");
        assert_eq!(sum.suppressed, counts.suppressed, "{source}");
        assert_eq!(sum.attempts, counts.attempts, "{source}");
        assert_eq!(sum.accepted, counts.accepted, "{source}");
        assert_eq!(
            sum.dropped,
            [
                counts.by_guard,
                counts.by_exception,
                counts.by_epoch,
                counts.by_cancellation,
                counts.by_pressure
            ],
            "{source}"
        );
        assert_eq!(sum.rewinds, counts.rewinds, "{source}");
        assert!(sum.accepted >= sum.zero_overlap, "{source}");
        assert!(
            rows.iter().all(|(name, _)| name.contains(">>")),
            "{source}: {rows:?}"
        );
        assert!(
            rows.iter()
                .any(|(name, row)| name.ends_with(">>factorial") && row.attempts > 0)
                || !source.contains("factorial"),
            "{source}: {rows:?}"
        );
    }
}

#[test]
fn the_flag_off_considers_no_candidate() {
    // ADR-022 A.4, F.6: without the flag the `Level0` mode never runs.
    let mut s = Session::open(1, false);
    s.eval("| a b | a := 30 factorial. b := 1071 gcd: 462. a + b");
    assert_eq!(s.counts(), Counts::default());
}

#[test]
fn a_seed_replays_the_same_interleaving() {
    // ADR-022 F.4, A.2: under `--reference --level0` the attempt's entry is one more decision the
    // seed draws; two runs of one seed agree on every count.
    let source = "| a b c | a := 30 factorial. b := 1071 gcd: 462. c := 40 factorial. a + b + c";
    for seed in [1, 7, 23] {
        let (_, first) = both(seed, source);
        let (_, second) = both(seed, source);
        assert_eq!(first, second, "seed {seed}");
    }
}

#[test]
fn collections_with_attempts_live_trace_the_table_and_the_shells() {
    // ADR-022 D.7, I: a collection at every allocation (the heap's stress mode) while attempts
    // are issued, preempted (a quantum of 64), run, done and accepted: the table's snapshots,
    // results and shells are traced with their owner, a running shell with its worker.
    let source = "| a b c | a := 18 factorial. b := 1071 gcd: 462. c := 15 factorial. \
                  (a + b + c) printString";
    let inline = Session::open(3, false).eval(source);
    let mut flagged = Session::open(3, true);
    flagged.heap.set_gc_stress(true);
    let answer = flagged.eval(source);
    flagged.heap.set_gc_stress(false);
    assert_eq!(answer, inline);
    let counts = flagged.counts();
    assert!(counts.accepted >= 1, "{counts:?}");
    assert_eq!(counts.live, 0);
}

#[test]
fn an_owner_cancelled_with_live_attempts_gives_each_back_to_the_live_gauge_once() {
    // ADR-022 C.8, N.3 (slice WS-L1.4, WS-P2.2's question): a structured child with private
    // allocation issues an attempt it never observes and loops; a sibling's failure cancels it
    // (§10.5), and its delivery abandons the live slot — counted once as a drop by cancellation,
    // the live gauge lowered once — whatever state the attempt is in (issued, done, or held and
    // dropped by its owner since slice WS-L1.2), and the child's end finds nothing more to count.
    // After the run every attempt is accepted or dropped and nothing is live.
    let source = "TaskScope run: [ :scope | \
                  scope fork: [ | a | a := 30 factorial. [ true ] whileTrue. a ] \
                  under: AllocationRequest private. \
                  scope fork: [ Error signal: 'the sibling fails' ]. \
                  [ scope join. #joined ] on: ScopeFailure do: [ :e | e return: #failed ] ]";
    for seed in 1..=3 {
        let (answer, counts) = both(seed, source);
        assert_eq!(answer, "#failed", "seed {seed}");
        assert!(counts.attempts >= 1, "seed {seed}: {counts:?}");
        assert!(counts.by_cancellation >= 1, "seed {seed}: {counts:?}");
        assert_eq!(
            counts.attempts,
            counts.accepted + counts.dropped,
            "seed {seed}: every attempt accepted or dropped once: {counts:?}"
        );
        assert_eq!(counts.live, 0, "seed {seed}: {counts:?}");
    }
}

#[test]
fn the_contract_states_every_rows_third_column() {
    // ADR-022 C.4, N.1 (slice WS-L1.1): `corpus/PRIMITIVES.md` lists the rows whose third
    // function is the row's own (`shared`), the rows with a function of their own (`built`) and
    // the rows of the three admitted categories without one (`none`, guards) — exactly the
    // registry's, over the kernel's, the facilities' and the transactions' tables.
    use mt_bytecode::EffectCategory as E;
    use std::collections::BTreeSet;
    let contract = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus/PRIMITIVES.md"),
    )
    .expect("the contract");
    let registry = registry();
    let rows: Vec<&mt_interp::PrimitiveEntry> = [
        mt_interp::primitives::PRIMITIVES,
        mt_facilities::PRIMITIVES,
        mt_tx::PRIMITIVES,
    ]
    .into_iter()
    .flatten()
    .collect();
    let named = |bullet: &str| -> BTreeSet<String> {
        let start = contract
            .find(bullet)
            .unwrap_or_else(|| panic!("no {bullet} bullet"));
        let rest = &contract[start + bullet.len()..];
        let end = [rest.find("\n- "), rest.find("\n\n")]
            .into_iter()
            .flatten()
            .min()
            .expect("the bullet ends");
        rest[..end]
            .split('`')
            .skip(1)
            .step_by(2)
            .filter(|name| registry.lookup(name.as_bytes()).is_some())
            .map(str::to_owned)
            .collect()
    };
    let of = |keep: &dyn Fn(&mt_interp::PrimitiveEntry) -> bool| -> BTreeSet<String> {
        rows.iter()
            .filter(|e| keep(e))
            .map(|e| e.name.to_owned())
            .collect()
    };
    let shared = of(&|e| {
        e.fun_speculative
            .is_some_and(|f| std::ptr::fn_addr_eq(f, e.fun))
    });
    let built = of(&|e| {
        e.fun_speculative
            .is_some_and(|f| !std::ptr::fn_addr_eq(f, e.fun))
    });
    let none = of(&|e| {
        e.fun_speculative.is_none()
            && matches!(e.effect, E::Pure | E::ImmutableRead | E::ManagedReadWrite)
    });
    assert_eq!(named("- **shared**"), shared, "the shared rows");
    assert_eq!(named("- **built**"), built, "the built rows");
    assert_eq!(
        named("- **none**"),
        none,
        "the guards of the three categories"
    );
    assert_eq!(shared.len() + built.len(), 70);
}
