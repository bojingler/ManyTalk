//! The bound of a process's two stacks (ADR-003's amendment "the bound of a process's stacks"; §27.6.1):
//! a recursion without an end is a failure of its process and of nothing else, on both executors, in
//! compiled code, under Level 0 and with `--low-latency`. The bound is set to 2 MiB here, so that no test
//! needs much memory, and every recursion ends by itself where the bound should not hold.

use std::path::Path;
use std::sync::{Arc, OnceLock};

use mt_boot::{
    BootOptions, ValuesCompleter, build_image_bytes, compile_doit_into_image,
    open_image_bytes_with, plan_corpus,
};
use mt_core::Oop;
use mt_heap::{Heap, HeapConfig, LocalConfig, with_local_config};
use mt_interp::{
    CompletionFailure, Executor, Interpreter, JIT_OFF, JIT_ON, Level0Form, PrimitiveRegistry, Run,
    Step, ValueSemantics,
};
use mt_process::{Pending, Process, Termination};
use mt_sched::{Mode, Scheduler};
use mt_values::Values;

/// The bound of every session here.
const BOUND: usize = 2 << 20;
/// What a process may use at most: the room above the bound, 4 MiB at least, before the signal, and as much
/// again for what it runs (`stack_bound.rs`).
const MOST: usize = BOUND + 3 * (4 << 20);
/// The levels of a recursion that stands for one without an end: some 35 MB, far past the bound.
const DEEP: usize = 200_000;

static IMAGE: OnceLock<Vec<u8>> = OnceLock::new();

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

/// How a session runs its processes.
#[derive(Clone, Copy, Debug)]
struct Way {
    mode: Mode,
    jit: u8,
    level0: Level0Form,
    low_latency: bool,
}

const PLAIN: Way = Way {
    mode: Mode::Reference { seed: 1 },
    jit: JIT_OFF,
    level0: Level0Form::Off,
    low_latency: false,
};
const PARALLEL: Way = Way {
    mode: Mode::Parallel { workers: 1 },
    ..PLAIN
};
const COMPILED: Way = Way {
    jit: JIT_ON,
    ..PARALLEL
};
const WAYS: [Way; 7] = [
    PLAIN,
    PARALLEL,
    COMPILED,
    Way {
        level0: Level0Form::Restricted,
        ..PLAIN
    },
    Way {
        level0: Level0Form::Broad,
        ..PLAIN
    },
    Way {
        low_latency: true,
        ..PLAIN
    },
    Way {
        low_latency: true,
        ..COMPILED
    },
];

/// Whether the system gives the JIT an executable region. Where the JIT compiles, it must
/// (ADR-036 C.2, C.3, C.6).
fn region_available() -> bool {
    let given = mt_jit::Region::new(mt_jit::REGION_BYTES, false).is_ok();
    assert!(
        given
            || !cfg!(any(
                all(target_os = "macos", target_arch = "aarch64"),
                all(any(windows, target_os = "linux"), target_arch = "x86_64")
            )),
        "macOS on arm64, Windows and Linux on x86-64 give the JIT its region (ADR-036 C.2, C.3, C.6)"
    );
    given
}

/// A session with the bound [`BOUND`]. A way with compiled code has none where the system gives no region
/// for it, and runs its processes interpreted on the parallel executor.
fn open(way: Way) -> Session {
    let config = HeapConfig {
        low_latency: way.low_latency,
        ..HeapConfig::default()
    };
    // Each local collection of `--low-latency` looks for holders of what it moves that are none of its roots.
    let checked = LocalConfig {
        verify: true,
        ..LocalConfig::default()
    };
    let opened = with_local_config(checked, || open_image_bytes_with(image_bytes(), config))
        .expect("the image opens");
    let persisted = opened.roots.clone();
    let heap = opened.heap;
    let values = Arc::new(opened.values);
    let sched = Arc::new(Scheduler::new(way.mode));
    let mut interp = Interpreter::new(&heap);
    interp.set_registry(registry());
    mt_facilities::install(&mut interp);
    mt_tx::install(&mut interp);
    interp.set_scheduler(sched);
    interp.set_value_semantics(Box::new(Semantics(Arc::clone(&values))));
    interp
        .restore_actors(&heap, &persisted)
        .expect("the image's actors restore");
    interp.world.set_level0_form(way.level0);
    interp.world.set_stack_bound(BOUND);
    if way.jit != JIT_OFF && region_available() {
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
    /// A process evaluating `source`, the text of its answer its result.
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
        let nil = self.interp.nil();
        self.interp
            .spawn(&mut self.heap, nil, method, &[])
            .expect("spawn")
    }

    /// The outcome of `run`: the text, the class of an unhandled exception, or the run itself.
    fn text(&self, run: &Run) -> String {
        match run {
            Run::Done(v) => String::from_utf8_lossy(self.heap.bytes(*v)).into(),
            Run::Terminated(Termination::Unhandled(failed)) => format!(
                "Unhandled {}",
                self.interp.class_name_of(&self.heap, failed.exception)
            ),
            other => format!("{other:?}"),
        }
    }

    /// The outcome of `source`, run by the executor.
    fn eval(&mut self, source: &str) -> String {
        let process = self.process(source);
        let mut executor = Executor::new(&mut self.interp, &mut self.heap);
        let pid = executor.admit(process).expect("admitted");
        let run = executor.run_until(pid, Some(200_000_000), None);
        self.text(&run)
    }

    /// The outcome of `source` in quanta of `quantum` steps, the most bytes that its stacks used and that
    /// their storage took at the end of one, and the capacity of the storage when it had ended.
    fn measured(&mut self, source: &str, quantum: u32) -> (String, usize, usize, usize) {
        let mut process = self.process(source);
        // On the way, of a mapping what is in use: its pages above that have not been written then.
        fn bytes<T: Copy>(stack: &mt_core::Stack<T>, ended: bool) -> usize {
            let elements = if stack.is_mapped() && !ended {
                stack.len()
            } else {
                stack.capacity()
            };
            elements * std::mem::size_of::<T>()
        }
        let storage =
            |process: &Process, ended| bytes(&process.frames, ended) + bytes(&process.stack, ended);
        let (mut used, mut held) = (0, 0);
        loop {
            let step = self.interp.run_for(&mut self.heap, &mut process, quantum);
            // The word is the worker's, whose next process would find it.
            assert_eq!(self.heap.attention(), 0, "{source}");
            used = used.max(process.stack_bytes());
            held = held.max(storage(&process, false));
            let run = match step {
                Step::Continue | Step::Yield => continue,
                Step::Done(value) => Run::Done(value),
                Step::Terminated(ended) => Run::Terminated(ended),
                Step::Error(error) => Run::Error(error),
                other => panic!("{source}: {other:?}"),
            };
            return (self.text(&run), used, held, storage(&process, true));
        }
    }
}

/// A source that begins with `rec`, a block that calls itself `n` levels deep and answers `n`, and with the
/// variables `a`, `b` and `c`, which are 0. `DEEP` stands for the number [`DEEP`].
macro_rules! rec {
    ($source:literal) => {
        concat!(
            "| var rec var a var b var c | rec := nil. a := 0. b := 0. c := 0. ",
            "rec := [ :n | n = 0 ifTrue: [ 0 ] ifFalse: [ 1 + (rec value: n - 1) ] ]. ",
            $source
        )
        .replace("DEEP", &DEEP.to_string())
    };
}

/// Runs `test` in every way.
fn in_every_way(test: impl Fn(&mut Session, Way)) {
    for way in WAYS {
        test(&mut open(way), way);
    }
}

/// The levels that a message of the bound names, whose limit it names too.
fn levels(message: &str) -> usize {
    let (levels, rest) = message
        .trim_start_matches('\'')
        .split_once(' ')
        .unwrap_or_else(|| panic!("{message}"));
    assert_eq!(
        rest.trim_end_matches('\''),
        "nested calls are open, and the stack of a process ends at 2 MB. Is the recursion endless?"
    );
    levels.parse().unwrap_or_else(|e| panic!("{message}: {e}"))
}

#[test]
fn a_quantum_without_end_asks_the_system_for_no_more_room_than_one_that_has_an_end() {
    // Room for 2^32 steps is 640 GiB. A system that hands out addresses alone gives them, one that counts them as memory
    // takes that much or refuses it, and a refusal passed for the end of the memory: a recursion that was nowhere near the
    // bound of its stacks was signalled for it. So what the storage holds is looked at here, in use or not.
    in_every_way(|s, way| {
        for (source, want) in [
            (rec!("rec value: 9000"), "9000"),
            (
                rec!("[ rec value: DEEP ] on: ResourceExhausted do: [ :e | #taken ]"),
                "#taken",
            ),
        ] {
            for quantum in [1_024, 1 << 20, u32::MAX] {
                let mut process = s.process(&source);
                let (mut most, mut large) = (0, false);
                let answer = loop {
                    let step = s.interp.run_for(&mut s.heap, &mut process, quantum);
                    large |= process.has_large_stacks();
                    most = most.max(
                        process.frames.capacity() * size_of::<mt_process::Frame>()
                            + process.stack.capacity() * size_of::<Oop>(),
                    );
                    match step {
                        Step::Yield => {}
                        Step::Done(value) => break s.text(&Run::Done(value)),
                        other => panic!("{way:?}, {source}: {other:?}"),
                    }
                };
                assert_eq!(answer, want, "{way:?}, quanta of {quantum}");
                assert!(large, "{way:?}: no large stack");
                // All that a process may use, and twice that while it is not mapped; never more by the quantum.
                assert!(most <= 2 * MOST, "{way:?}, quanta of {quantum}: {most}");
            }
        }
    });
}

#[test]
fn a_recursion_past_the_bound_is_an_exception_that_a_handler_takes() {
    in_every_way(|s, way| {
        let source = rec!("[ rec value: DEEP ] on: ResourceExhausted do: [ :e | e messageText ]");
        let first = levels(&s.eval(&source));
        assert!((8_000..60_000).contains(&first), "{way:?}: {first}");
        // The process goes on, a shallow recursion is what it was, and the next deep one is found too.
        let again = s.eval(&rec!(
            "1 to: 5 do: [ :i | [ rec value: DEEP ] on: ResourceExhausted do: [ :e | a := a + 1 ] ]. \
             { a. rec value: 5000 }"
        ));
        assert!(again.contains("5 5000"), "{way:?}: {again}");
        assert_eq!(
            s.eval(&rec!("rec value: DEEP")),
            "Unhandled ResourceExhausted",
            "{way:?}"
        );
        assert_eq!(s.eval("3 + 4"), "7", "{way:?}");
    });
}

/// A block for another process, whose recursion is [`DEEP`] levels deep.
const ELSEWHERE: &str = "[ :ignored | | var r | r := nil. \
     r := [ :n | n = 0 ifTrue: [ 0 ] ifFalse: [ 1 + (r value: n - 1) ] ]. r value: 200000 ]";

/// The text in `answer`, an Array of `#ResourceExhausted` and the text.
fn message(answer: &str) -> &str {
    answer
        .strip_prefix("#(#ResourceExhausted '")
        .and_then(|rest| rest.strip_suffix("')"))
        .unwrap_or_else(|| panic!("{answer}"))
}

#[test]
fn a_child_that_recurses_without_an_end_fails_alone() {
    in_every_way(|s, way| {
        // A future, a child of a task scope, an actor's turn: whoever observes it gets the failure.
        for (name, source) in [
            (
                "a future",
                format!(
                    "| f | f := [ {ELSEWHERE} value: 1 ] future. \
                     [ f value ] on: Error do: [ :e | {{ e class name. e messageText }} ]"
                ),
            ),
            (
                "a scope's child",
                format!(
                    "[ TaskScope run: [ :scope | scope fork: [ {ELSEWHERE} value: 1 ]. scope join ] ] \
                     on: ScopeFailure do: [ :e | \
                         {{ #ResourceExhausted. e failures first messageText }} ]"
                ),
            ),
            (
                "an actor's turn",
                format!(
                    "| actor failed | \
                     actor := (Actor spawn: OrderedCollection) reference. \
                     (actor request: #add: with: 3) value. \
                     failed := [ (actor request: #collect: with: {ELSEWHERE} asSafeCallable) value ] \
                         on: Error do: [ :e | {{ e class name. e messageText }} ]. \
                     (actor request: #size) value = 1 ifTrue: [ failed ] ifFalse: [ #theActorIsGone ]"
                ),
            ),
        ] {
            let found = levels(message(&s.eval(&source)));
            assert!((8_000..60_000).contains(&found), "{way:?}, {name}: {found}");
        }
        assert_eq!(s.eval("[ 3 + 4 ] future value"), "7", "{way:?}");
    });
}

#[test]
fn a_transaction_takes_back_what_it_wrote_before_the_recursion() {
    in_every_way(|s, way| {
        let source = rec!(
            "b := SharedStorage size: 1 initial: 1. \
             a := [ Transaction atomic: [ b at: 1 put: 2. rec value: DEEP ] ] \
                 on: Error do: [ :e | e class name ]. \
             { a. b at: 1 }"
        );
        assert_eq!(s.eval(&source), "#(#ResourceExhausted 1)", "{way:?}");
        // A handler inside is asked like any other, and the transaction goes on.
        let source = rec!(
            "b := SharedStorage size: 1 initial: 1. \
             a := Transaction atomic: [ b at: 1 put: 2. \
                 [ rec value: DEEP ] on: ResourceExhausted do: [ :e | #handled ] ]. \
             { a. b at: 1 }"
        );
        assert_eq!(s.eval(&source), "#(#handled 2)", "{way:?}");
    });
}

#[test]
fn every_cleanup_block_of_the_recursion_runs() {
    in_every_way(|s, way| {
        let source = rec!(
            "rec := [ :n | n = 0 ifFalse: [ \
                 [ a := a + 1. rec value: n - 1 ] ensure: [ b := b + 1 ] ] ]. \
             [ rec value: DEEP ] on: ResourceExhausted do: [ :e | c := 1 ]. \
             { a > 1000. b - a between: 0 and: 1. c }"
        );
        // Each protected block that began is followed by its cleanup block. The bound may fall just where the
        // last one is to begin, and then its cleanup block runs alone.
        assert_eq!(s.eval(&source), "#(true true 1)", "{way:?}");
        // A cleanup block that recurses in turn is found once the first recursion has gone, and the handler
        // is asked for that one too.
        let source = rec!(
            "[ [ rec value: DEEP ] ensure: [ a := a + 1. rec value: DEEP ] ] \
             on: ResourceExhausted do: [ :e | b := b + 1 ]. { a. b }"
        );
        assert_eq!(s.eval(&source), "#(1 2)", "{way:?}");
    });
}

/// The levels of a recursion with two hundred temporaries each, some 1.2 MB: less than [`BOUND`], and enough
/// for a large stack, of which alone the bound is asked.
const WIDE: usize = 700;

/// The outcomes of a recursion of [`WIDE`] levels that does `operation` at its bottom, where the bound falls
/// below its stacks at the first step of the operation, at the second and so on. `after` is asked when the
/// handler around the recursion has answered.
fn at_every_step(s: &mut Session, operation: &str, after: &str) -> Vec<String> {
    let many = (0..200)
        .map(|i| format!("var t{i}"))
        .collect::<Vec<_>>()
        .join(" ");
    let source = rec!(
        "b := DynamicBinding default: 0. \
         rec := [ :n | | MANY | n = 0 ifTrue: [ OPERATION. 3 + 4. 0 ] \
             ifFalse: [ 1 + (rec value: n - 1) ] ]. \
         { [ rec value: WIDE. #missed ] on: ResourceExhausted do: [ :e | #handled ]. AFTER }"
    )
    .replace("MANY", &many)
    .replace("WIDE", &WIDE.to_string())
    .replace("OPERATION", operation)
    .replace("AFTER", after);
    let mut outcomes = Vec::new();
    loop {
        let mut process = s.process(&source);
        while process.frames.len() <= WIDE {
            let step = s.interp.run_for(&mut s.heap, &mut process, 1);
            assert_eq!(step, Step::Yield, "{operation}");
        }
        for _ in 0..outcomes.len() {
            let step = s.interp.run_for(&mut s.heap, &mut process, 1);
            assert_eq!(step, Step::Yield, "{operation}");
        }
        if process.frames.len() <= WIDE {
            return outcomes;
        }
        s.interp.world.set_stack_bound(64 << 10);
        let run = loop {
            match s.interp.run_for(&mut s.heap, &mut process, 1) {
                Step::Continue | Step::Yield => {}
                Step::Done(value) => break Run::Done(value),
                other => panic!("{operation}: {other:?}"),
            }
        };
        s.interp.world.set_stack_bound(BOUND);
        outcomes.push(s.text(&run));
    }
}

#[test]
fn the_signal_comes_only_where_a_cancellation_could() {
    // What the library or a program has written against a cancellation holds against the bound too: no cleanup
    // is cut in half, and nothing comes between two statements that send nothing.
    in_every_way(|s, way| {
        for (operation, after, expected) in [
            ("b value: 7 during: [ 3 ]", "b value", "0"),
            (
                "(SharedRegion create) allocateDuring: [ 3 ]",
                "AllocationDomain current",
                "nil",
            ),
            ("[ 3 ] ensure: [ a := a + 1. c := c + 1 ]", "a - c", "0"),
            // A cleanup within a cleanup: the mask falls with the outer one alone.
            (
                "[ 3 ] ensure: [ [ 3 ] ensure: [ a := a + 1 ]. c := c + 1 ]",
                "a - c",
                "0",
            ),
            // The protected block has ended: its cleanup runs.
            ("[ a := 1 ] ensure: [ c := 1 ]", "a <= c", "true"),
            // The protected block has ended: its cleanup runs.
            ("[ a := 1 ] ensure: [ c := 1 ]", "a <= c", "true"),
            (
                "[ [ 1 / 0 ] ifCurtailed: [ a := a + 1. c := c + 1 ] ] on: ZeroDivide do: [ :e | 0 ]",
                "a - c",
                "0",
            ),
            ("a := 7. c := 7. a := 1. c := 1", "a = c", "true"),
        ] {
            let outcomes = at_every_step(s, operation, after);
            // Compiled code answers at its polls, not at each step.
            assert!(
                outcomes.len() > 5,
                "{way:?}: {operation}: {}",
                outcomes.len()
            );
            let wrong: Vec<_> = (outcomes.iter().enumerate())
                .filter(|(_, outcome)| **outcome != format!("#(#handled {expected})"))
                .collect();
            assert!(
                wrong.is_empty(),
                "{way:?}: {operation}: {} of {} steps: {:?}",
                wrong.len(),
                outcomes.len(),
                &wrong[..wrong.len().min(6)]
            );
        }
    });
}

#[test]
fn a_cleanup_block_may_go_on_in_the_room_above_the_bound() {
    in_every_way(|s, way| {
        // Past the bound and within the room: no signal, neither where the block runs after a return nor where
        // an exit runs it. When its mask falls the stacks are within the bound again, and nothing is left of
        // the question.
        for run in ["[ 3 ]", "[ Error signal ]"] {
            let source = rec!(
                "a := [ [ RUN ensure: [ b := rec value: 18000 ]. #ended ] on: Error do: [ :e | #left ] ] \
                     on: ResourceExhausted do: [ :e | #signalled ]. { a. b }"
            )
            .replace("RUN", run);
            let ended = if run == "[ 3 ]" { "ended" } else { "left" };
            assert_eq!(
                s.eval(&source),
                format!("#(#{ended} 18000)"),
                "{way:?}, {run}"
            );
            // A recursion without an end is signalled where that room ends, 4 MiB up, and a handler has as
            // much again. The top is within a quantum, and `used` is what its end shows.
            let source = source.replace("18000", &DEEP.to_string());
            assert_eq!(s.eval(&source), "#(#left 0)", "{way:?}, {run}");
            let (outcome, used, held, _) = s.measured(&source, 1024);
            assert_eq!(outcome, "#(#left 0)", "{way:?}, {run}");
            assert!(
                used > BOUND + (3 << 20) && used <= MOST && held <= MOST,
                "{way:?}, {run}: {used} bytes, {held} held"
            );
        }
    });
}

#[test]
fn a_cleanup_block_has_begun_before_the_last_signal_cuts_it() {
    // Within a cleanup, where only the end of the room above the bound brings the signal, 6 MB up. It may come
    // before the inner block or in it, or in its cleanup, but not between the two.
    let many = (0..400)
        .map(|i| format!("var t{i}"))
        .collect::<Vec<_>>()
        .join(" ");
    let source = rec!(
        "rec := [ :n | | MANY | n = 0 \
             ifTrue: [ b := 1. [ a := 1 ] ensure: [ c := 1 ]. 3 + 4. 0 ] \
             ifFalse: [ 1 + (rec value: n - 1) ] ]. \
         { [ [ 3 ] ensure: [ rec value: 1800 ]. #missed ] \
             on: ResourceExhausted do: [ :e | #handled ]. a <= c }"
    )
    .replace("MANY", &many);
    for way in [PLAIN, COMPILED] {
        let s = &mut open(way);
        let mut at = 0;
        loop {
            let mut process = s.process(&source);
            // The bound of the session is out of the way until the innermost level has begun.
            s.interp.world.set_stack_bound(64 << 20);
            while process.frames.len() <= 1_800 {
                let step = s.interp.run_for(&mut s.heap, &mut process, 1);
                assert_eq!(step, Step::Yield, "{way:?}");
            }
            for _ in 0..at {
                let step = s.interp.run_for(&mut s.heap, &mut process, 1);
                assert_eq!(step, Step::Yield, "{way:?}");
            }
            if process.frames.len() <= 1_800 {
                break;
            }
            assert!(process.stack_bytes() > (64 << 10) + (4 << 20), "{way:?}");
            s.interp.world.set_stack_bound(64 << 10);
            let run = loop {
                match s.interp.run_for(&mut s.heap, &mut process, 1) {
                    Step::Continue | Step::Yield => {}
                    Step::Done(value) => break Run::Done(value),
                    other => panic!("{way:?}: {other:?}"),
                }
            };
            assert_eq!(s.text(&run), "#(#handled true)", "{way:?}: step {at}");
            at += 1;
        }
        assert!(at > 5, "{way:?}: {at} steps");
    }
}

#[test]
fn a_level_as_long_as_a_quantum_is_signalled_like_any_other() {
    // A question for each quantum alone would meet the same instruction of every level: the same cleanup or
    // the same native frame, until the room above the bound was used up.
    let many = (0..200)
        .map(|i| format!("var t{i}"))
        .collect::<Vec<_>>()
        .join(" ");
    for (level, after) in [
        ("[ 3 ] ensure: [ a := a + 1. c := c + 1 ]", "a - c"),
        ("b value: 7 during: [ 3 ]", "b value"),
        (
            "[ Warning signal: 'w' ] on: Warning do: [ :w | w resume: 3 ]",
            "0",
        ),
    ] {
        let source = rec!(
            "b := DynamicBinding default: 0. \
             rec := [ :n | | MANY | \
                 n = 0 ifTrue: [ 0 ] ifFalse: [ LEVEL. 1 + (rec value: n - 1) ] ]. \
             { [ rec value: DEEP ] on: ResourceExhausted do: [ :e | e messageText ]. AFTER }"
        )
        .replace("MANY", &many)
        .replace("LEVEL", level)
        .replace("AFTER", after);
        for way in [PLAIN, COMPILED] {
            let s = &mut open(way);
            // The steps from one level to the next.
            let mut process = s.process(&source);
            let mut steps_at = |frames: usize| {
                let mut steps = 0;
                while process.frames.len() < frames {
                    let step = s.interp.run_for(&mut s.heap, &mut process, 1);
                    assert_eq!(step, Step::Yield, "{way:?}: {level}");
                    steps += 1;
                }
                steps
            };
            steps_at(100);
            let period = steps_at(101);
            assert_eq!(steps_at(102), period, "{way:?}: {level}");
            let mut found = Vec::new();
            for offset in 0..period {
                let mut process = s.process(&source);
                for _ in 0..offset {
                    let step = s.interp.run_for(&mut s.heap, &mut process, 1);
                    assert_eq!(step, Step::Yield, "{way:?}: {level}");
                }
                let run = loop {
                    match s.interp.run_for(&mut s.heap, &mut process, period) {
                        Step::Continue | Step::Yield => {}
                        Step::Done(value) => break Run::Done(value),
                        other => panic!("{way:?}: {level}, {offset} of {period}: {other:?}"),
                    }
                };
                let text = s.text(&run);
                let message = text
                    .strip_prefix("#(")
                    .and_then(|rest| rest.strip_suffix(" 0)"))
                    .unwrap_or_else(|| panic!("{way:?}: {level}, {offset} of {period}: {text}"));
                found.push(levels(message));
            }
            // Wherever the quantum ends, the signal comes within a level or two of the bound.
            let (least, most) = (found.iter().min(), found.iter().max());
            assert!(
                most.zip(least)
                    .is_some_and(|(most, least)| most - least <= 12),
                "{way:?}: {level}: {found:?}"
            );
        }
    }
}

#[test]
fn a_recursion_that_waits_is_signalled_like_any_other() {
    // It wakes with a native frame on top, where no signal may come, and waits again before the quantum ends.
    in_every_way(|s, way| {
        let source = rec!(
            "rec := [ :n | n \\\\ 20 = 0 ifTrue: [ a := a + ([ 1 ] future value) ]. \
                 n = 0 ifTrue: [ 0 ] ifFalse: [ 1 + (rec value: n - 1) ] ]. \
             { [ [ rec value: 60000 ] ensure: [ c := 1 ] ] \
                 on: ResourceExhausted do: [ :e | e messageText ]. c }"
        );
        let text = s.eval(&source);
        let message = text
            .strip_prefix("#(")
            .and_then(|rest| rest.strip_suffix(" 1)"))
            .unwrap_or_else(|| panic!("{way:?}: {text}"));
        let found = levels(message);
        assert!((8_000..20_000).contains(&found), "{way:?}: {found}");
    });
}

#[test]
fn the_question_of_one_process_reaches_no_other() {
    in_every_way(|s, way| {
        // The first is over the bound in a cleanup, where it yields and waits for a future, and returns from
        // there. The second ends there. The third has a large stack below the bound and cleanups of its own.
        let source = "| one two three | \
             one := [ | var r var k | k := 0. r := nil. \
                 r := [ :n | n = 0 \
                     ifTrue: [ 1 to: 30 do: [ :i | Processor yield. k := k + ([ i ] future value) ]. k ] \
                     ifFalse: [ 1 + (r value: n - 1) ] ]. \
                 [ 3 ] ensure: [ k := r value: 18000 ]. k ] future. \
             two := [ | var r | r := nil. \
                 r := [ :n | n = 0 ifTrue: [ Processor yield. 0 ] ifFalse: [ 1 + (r value: n - 1) ] ]. \
                 [ 3 ] ensure: [ r value: DEEP ] ] future. \
             three := [ | var r var k | k := 0. r := nil. \
                 r := [ :n | n = 0 \
                     ifTrue: [ 1 to: 60 do: [ :i | \
                         Processor yield. [ k := k + 1 ] ensure: [ k := k + 1 ] ]. 0 ] \
                     ifFalse: [ 1 + (r value: n - 1) ] ]. \
                 (r value: 8000) + k ] future. \
             { one value. [ two value ] on: Error do: [ :e | e class name ]. three value }"
        .replace("DEEP", &DEEP.to_string());
        assert_eq!(
            s.eval(&source),
            "#(18465 #ResourceExhausted 8120)",
            "{way:?}"
        );
    });
}

#[test]
fn a_yield_above_the_bound_ends_the_quantum() {
    for way in [PLAIN, COMPILED] {
        let s = &mut open(way);
        let mut process = s.process(&rec!(
            "rec := [ :n | n = 0 ifTrue: [ [ true ] whileTrue: [ Processor yield ] ] \
                 ifFalse: [ 1 + (rec value: n - 1) ] ]. \
             [ 3 ] ensure: [ rec value: 18000 ]"
        ));
        while process.frames.len() < 18_000 {
            let step = s.interp.run_for(&mut s.heap, &mut process, 1024);
            assert_eq!(step, Step::Yield, "{way:?}");
        }
        assert!(process.stack_bytes() > BOUND, "{way:?}");
        s.interp.run_for(&mut s.heap, &mut process, 1024);
        for _ in 0..10 {
            let before = process.steps;
            let step = s.interp.run_for(&mut s.heap, &mut process, 1024);
            assert_eq!(step, Step::Yield, "{way:?}");
            let taken = process.steps - before;
            assert!(
                (1..50).contains(&taken),
                "{way:?}: {taken} steps, {} frames, {} bytes, end {}",
                process.frames.len(),
                process.stack_bytes(),
                process.stack_end
            );
        }
    }
}

#[test]
fn what_a_cleanup_above_the_bound_hands_over_has_left_the_local_space() {
    // `--low-latency` (ADR-037 B.2, H): the strings lie in the process's own space, whose collection moves or
    // frees them, and a message that waits in a mailbox is none of its roots. The send that puts one there
    // makes it global first, above the bound as well, where each step is a quantum of its own.
    for way in WAYS.into_iter().filter(|way| way.low_latency) {
        let s = &mut open(way);
        let source = rec!(
            "b := (Actor spawn: OrderedCollection) reference. \
             c := (1 to: 40) collect: [ :i | 'text ' , i printString ]. \
             rec := [ :n | n = 0 \
                 ifTrue: [ c do: [ :each | b send: #add: with: each ]. \
                     Smalltalk at: #StackBoundText put: (c at: 7). 0 ] \
                 ifFalse: [ 1 + (rec value: n - 1) ] ]. \
             [ 3 ] ensure: [ a := rec value: 18000 ]. \
             c := nil. 1 to: 5 do: [ :i | \
                 RuntimeDiagnostics collectLocalGarbage. \
                 (1 to: 40) collect: [ :k | 'other ' , k printString ] ]. \
             { a. (b request: #size) value. (b request: #first) value. (b request: #last) value. \
                 Smalltalk at: #StackBoundText }"
        );
        assert_eq!(
            s.eval(&source),
            "#(18000 40 'text 1' 'text 40' 'text 7')",
            "{way:?}"
        );
        assert_eq!(s.heap.local_counters().violations, 0, "{way:?}");
    }
}

#[test]
fn a_join_within_a_cleanup_does_not_bring_the_signal_forward() {
    in_every_way(|s, way| {
        for before in 0..6 {
            let source = rec!(
                "rec := [ :n | BEFORE n > 11000 ifTrue: [ \
                         [ 3 ] ensure: [ a := a + 1. \
                             TaskScope run: [ :scope | scope fork: [ 3 ] ]. c := c + 1 ] ]. \
                     n = 30000 ifTrue: [ 0 ] ifFalse: [ 1 + (rec value: n + 1) ] ]. \
                 { [ rec value: 0 ] on: ResourceExhausted do: [ :e | #handled ]. a > 0. a - c }"
            )
            .replace("BEFORE", &"3 yourself. ".repeat(before));
            assert_eq!(s.eval(&source), "#(#handled true 0)", "{way:?}: {before}");
        }
    });
}

#[test]
fn a_handler_has_room_of_its_own_above_the_bound() {
    // It works on top of the recursion for many quanta, some 0.9 MB higher at times.
    in_every_way(|s, way| {
        let source = rec!(
            "[ rec value: DEEP ] on: ResourceExhausted do: [ :e | \
             1 to: 20 do: [ :i | a := a + (rec value: 5000) ] ]. a"
        );
        assert_eq!(s.eval(&source), "100000", "{way:?}");
        // So does a cleanup block of the innermost call, which runs before anything else has gone.
        let source = rec!(
            "rec := [ :n | n = 0 ifFalse: [ [ rec value: n - 1 ] \
                 ensure: [ a = 0 ifTrue: [ 1 to: 20000 do: [ :i | a := a + 1 ] ] ] ] ]. \
             [ rec value: DEEP ] on: ResourceExhausted do: [ :e | b := 1 ]. { a. b }"
        );
        assert_eq!(s.eval(&source), "#(20000 1)", "{way:?}");
    });
}

#[test]
fn an_earlier_send_of_level_0_signals_before_the_bound_does() {
    // The fiftieth level sends what will signal, and looks at the answer when the levels above it have
    // returned. Under Level 0 that is an attempt, which lives when the bound is reached: two hundred
    // temporaries a level bring it within some thousand levels, before an attempt is resolved for its age.
    let many = (0..200)
        .map(|i| format!("var t{i}"))
        .collect::<Vec<_>>()
        .join(" ");
    let source = rec!(
        "rec := [ :n | | x MANY | \
             x := n = 199950 ifTrue: [ (n - 199951) factorial ] ifFalse: [ 0 ]. \
             n = 0 ifTrue: [ 0 ] ifFalse: [ (rec value: n - 1) + x ] ]. \
         [ rec value: 200000 ] on: Error do: [ :e | e class name ]"
    )
    .replace("MANY", &many);
    in_every_way(|s, way| {
        assert_eq!(s.eval(&source), "#Error", "{way:?}: factorial's own error");
        // Restricted Level 0 took the process back to that send first, as an accepted cancellation does.
        let field = mt_interp::level0::Level0Counters::FIELDS
            .iter()
            .position(|field| *field == "droppedByCancellation")
            .expect("a field of the counters");
        let taken_back = s.interp.world.level0_counters().snapshot()[field - 1];
        let restricted = way.level0 == Level0Form::Restricted;
        assert_eq!(taken_back, u64::from(restricted), "{way:?}");
        // The same recursion without the error finds the bound.
        let harmless = source.replace("(n - 199951)", "(n - 199930)");
        assert_eq!(s.eval(&harmless), "#ResourceExhausted", "{way:?}");
    });
}

#[test]
fn a_cleanup_block_that_a_cancellation_runs_is_bounded_as_well() {
    // The cancellation is masked there; the failure takes its place, as every failure of a cleanup does.
    in_every_way(|s, way| {
        let source = rec!(
            "a := Task execute: [ | var r | r := nil. \
                 r := [ :n | n = 0 ifTrue: [ 0 ] ifFalse: [ 1 + (r value: n - 1) ] ]. \
                 [ [ true ] whileTrue: [ Processor yield ] ] ensure: [ r value: DEEP ] ]. \
             20 timesRepeat: [ Processor yield ]. a cancel. \
             b := a observation awaitOutcome. \
             { b isCancelled. [ a observation value ] on: Error do: [ :e | e class name ] }"
        );
        assert_eq!(s.eval(&source), "#(false #ResourceExhausted)", "{way:?}");
    });
}

#[test]
fn a_process_that_uses_up_the_room_of_its_handler_ends_and_no_other() {
    in_every_way(|s, way| {
        let used_up = |answer: &str| {
            let text = message(answer);
            assert!(
                text.starts_with("process ")
                    && text.ends_with(
                        " has used up its stack, and the room for handling that as well. Is the \
                         recursion endless?"
                    ),
                "{way:?}: {answer}"
            );
        };
        // The handler recurses on top of the recursion that it handles.
        let twice = "| var r | r := nil. \
             r := [ :n | n = 0 ifTrue: [ 0 ] ifFalse: [ 1 + (r value: n - 1) ] ]. \
             [ r value: 200000 ] on: ResourceExhausted do: [ :e | r value: 200000 ]";
        used_up(&s.eval(&format!(
            "| f | f := [ {twice} ] future. \
             [ f value ] on: Error do: [ :e | {{ e class name. e messageText }} ]"
        )));
        // A member of a transaction's parallel collection hands its end in to its owner.
        let member = s.eval(&format!(
            "Transaction atomic: [ [ (1 to: 3) parallelCollect: [ :i | \
                 i = 2 ifTrue: [ {twice} ] ifFalse: [ i ] ] ] \
                 on: CollectionFailure do: [ :e | e failures first messageText ] ]"
        ));
        assert!(
            member.contains(" has used up its stack, and the room for handling that as well."),
            "{way:?}: {member}"
        );
        let (outcome, used, held, _) = s.measured(twice, 1024);
        assert!(
            outcome.starts_with("Error(StackExhausted"),
            "{way:?}: {outcome}"
        );
        assert!(
            used <= MOST && held <= MOST,
            "{way:?}: {used} bytes, {held} held"
        );
        assert_eq!(s.eval("3 + 4"), "7", "{way:?}");
    });
}

#[test]
fn a_handler_for_what_does_not_understand_the_question_is_asked_once() {
    // §5.5.5, F-34.3-907: the error of the selector goes to the handlers around the `on:do:`. In 0.11.0 the
    // search for that asked the selector again, and so on to the bound of the stack.
    in_every_way(|s, way| {
        let search = "[ [ Error new signal: 'x' ] on: nil do: [ :e | 0 ] ] \
             on: Error do: [ :e | e message selector == #handles: ifTrue: [ 7 ] ifFalse: [ 8 ] ]";
        let (outcome, used, _, _) = s.measured(search, 1024);
        assert_eq!(outcome, "7", "{way:?}");
        assert!(used < 64 << 10, "{way:?}: {used} bytes");
    });
}

#[test]
fn the_storage_stays_near_the_bound_and_is_given_back() {
    in_every_way(|s, way| {
        // Six thousand temporaries take 48 KB a level: a quantum of 8,192 steps, as under the JIT, would
        // push 100 MB of them. The stack's growth ends it.
        let many = (0..6000)
            .map(|i| format!("var t{i}"))
            .collect::<Vec<_>>()
            .join(" ");
        let wide = rec!(
            "rec := [ :n | | MANY | n = 0 ifTrue: [ 0 ] ifFalse: [ 1 + (rec value: n - 1) ] ]. \
             [ rec value: 5000 ] on: ResourceExhausted do: [ :e | a := 1 ]. a"
        )
        .replace("MANY", &many);
        let narrow = rec!("[ rec value: DEEP ] on: ResourceExhausted do: [ :e | a := 1 ]. a");
        for (name, source, quantum) in [
            ("narrow", &narrow, 1024),
            ("narrow", &narrow, 8192),
            ("wide", &wide, 1024),
            ("wide", &wide, 8192),
        ] {
            let (outcome, used, held, left) = s.measured(source, quantum);
            assert_eq!(outcome, "1", "{way:?}, {name}, {quantum}");
            // A push that finds no room gives a stack that has become large four times the mebibyte that it
            // has then, and ends the quantum. So a quantum goes no further than that, and one level.
            assert!(
                used < (4 << 20) + (64 << 10),
                "{way:?}, {name}, {quantum}: {used} bytes"
            );
            assert!(held < MOST, "{way:?}, {name}, {quantum}: {held} bytes held");
            assert!(
                left <= 3 << 20,
                "{way:?}, {name}, {quantum}: {left} bytes kept"
            );
        }
    });
}

#[test]
fn a_deep_recursion_that_is_repeated_gets_its_storage_once() {
    in_every_way(|s, way| {
        // Below the bound, five times, with little on the stack in between.
        let mut process = s.process(&rec!(
            "1 to: 5 do: [ :i | a := a + (rec value: 9000). \
                 1 to: 3000 do: [ :k | b := b + 1 ] ]. { a. b }"
        ));
        let (mut storage, mut changes, mut deep, mut shallow) = ((0, 0), 0, 0, true);
        let run = loop {
            let step = s.interp.run_for(&mut s.heap, &mut process, 1024);
            let now = (process.frames.capacity(), process.stack.capacity());
            if process.frames.len() > 6_000 && shallow {
                (deep, shallow) = (deep + 1, false);
            } else if process.frames.len() < 100 {
                shallow = true;
            }
            if deep > 1 {
                changes += usize::from(now != storage);
            }
            storage = now;
            match step {
                Step::Continue | Step::Yield => {}
                Step::Done(value) => break Run::Done(value),
                other => panic!("{way:?}: {other:?}"),
            }
        };
        assert_eq!(s.text(&run), "#(45000 15000)", "{way:?}");
        assert!(deep >= 4, "{way:?}: seen {deep} times at depth");
        assert_eq!(changes, 0, "{way:?}: the storage changed after the first");
        assert!(process.has_large_stacks(), "{way:?}");
    });
}

/// The variable that names the test which this process runs alone.
#[cfg(any(target_os = "macos", target_os = "linux"))]
const ALONE: &str = "MT_STACK_BOUND_ALONE";

/// What this process has in memory, in megabytes, as the system counts it.
#[cfg(any(target_os = "macos", target_os = "linux"))]
fn resident() -> usize {
    let output = std::process::Command::new("/bin/ps")
        .args(["-o", "rss=", "-p", &std::process::id().to_string()])
        .output()
        .expect("ps runs");
    let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
    text.parse::<usize>()
        .unwrap_or_else(|e| panic!("{text}: {e}"))
        >> 10
}

/// In a process of its own, so that no other test takes memory beside it.
#[cfg(any(target_os = "macos", target_os = "linux"))]
#[test]
fn recursions_past_the_bound_leave_no_memory_behind() {
    let name = "recursions_past_the_bound_leave_no_memory_behind";
    if std::env::var_os(ALONE).is_none_or(|test| test != name) {
        let out = std::process::Command::new(std::env::current_exe().expect("this test binary"))
            .args([name, "--exact", "--nocapture", "--test-threads", "1"])
            .env(ALONE, name)
            .output()
            .expect("the test's process starts");
        let text = String::from_utf8_lossy(&out.stdout) + String::from_utf8_lossy(&out.stderr);
        assert!(
            out.status.success() && text.contains("1 passed"),
            "{}\n{text}",
            out.status
        );
        return;
    }
    // The allocator kept each stack's storage on macOS, and that of every size on its way up. What it may
    // keep of the sizes below a mapping shows only after many recursions.
    let s = &mut open(PLAIN);
    s.interp.world.set_stack_bound(64 << 20);
    let source = rec!(
        "1 to: TIMES do: [ :i | \
             [ rec value: 2000000 ] on: ResourceExhausted do: [ :e | a := a + 1 ] ]. a"
    );
    assert_eq!(s.eval(&source.replace("TIMES", "1")), "1");
    let before = resident();
    // Half of them in one process, the others each in one of its own.
    assert_eq!(s.eval(&source.replace("TIMES", "20")), "20");
    for _ in 0..20 {
        assert_eq!(s.eval(&source.replace("TIMES", "1")), "1");
    }
    let after = resident();
    let left = after.saturating_sub(before);
    println!("{left} MB more, {after} MB in all");
    assert!(left < 150, "{left} MB more, {after} MB in all");
}

/// The first mapping refused, and one that a deeper stack would grow into: an error of the process alone.
#[cfg(debug_assertions)]
#[test]
fn a_stack_that_the_system_refuses_storage_is_an_error_of_its_process() {
    for way in [PLAIN, COMPILED] {
        for most in [3 << 20, 20 << 20] {
            let s = &mut open(way);
            s.interp.world.set_stack_bound(256 << 20);
            let source = rec!(
                "a := [ rec value: 1000000 ] on: ResourceExhausted do: [ :e | e messageText ]. \
                 { a. rec value: 100 } printString"
            );
            let zone = mt_core::no_alloc::BoundedZone::refusing(most);
            let answer = s.eval(&source);
            drop(zone);
            println!("{most}: {answer}");
            assert!(
                answer.contains("and the system gives it no more memory") && answer.contains("100"),
                "{way:?}, {most}: {answer}"
            );
            // With the memory there again, the same session goes as deep as before.
            assert_eq!(s.eval(&rec!("rec value: 1000000")), "1000000");
        }
    }
}

/// At Linux's limit on the number of mappings a program goes on as it did when its stacks had none.
#[cfg(debug_assertions)]
#[test]
fn a_stack_that_the_system_refuses_mappings_has_its_storage_from_the_allocator() {
    in_every_way(|s, way| {
        s.interp.world.set_stack_bound(256 << 20);
        let zone = mt_core::no_alloc::UnmappedZone::enter();
        let answer = s.eval(&rec!("a := rec value: DEEP. b := rec value: 300. { a. b }"));
        drop(zone);
        assert_eq!(answer, format!("#({DEEP} 300)"), "{way:?}");
        assert_eq!(
            s.eval(&rec!("rec value: DEEP")),
            DEEP.to_string(),
            "{way:?}"
        );
    });
}

#[test]
fn a_deep_process_can_be_cancelled() {
    in_every_way(|s, way| {
        let source = rec!(
            "a := Task execute: [ | var r | r := nil. \
                 r := [ :n | n = 0 ifTrue: [ [ true ] whileTrue: [ Processor yield ] ] \
                     ifFalse: [ 1 + (r value: n - 1) ] ]. r value: 9000 ]. \
             200 timesRepeat: [ Processor yield ]. a cancel. \
             a observation awaitOutcome isCancelled"
        );
        assert_eq!(s.eval(&source), "true", "{way:?}");
    });
}

/// The outcome of `source`, a recursion through cleanups, the most frames that it had, and the frames that its
/// unwinding looked at. With `cancel` the process is asked to end once it has a thousand frames.
#[cfg(debug_assertions)]
fn unwound(s: &mut Session, source: &str, cancel: bool) -> (String, u64, u64) {
    let mut process = s.process(source);
    let mut most = 0;
    let run = loop {
        let step = s.interp.run_for(&mut s.heap, &mut process, 256);
        most = most.max(process.frames.len());
        if cancel && most > 1_000 {
            process.cancel.request();
        }
        break match step {
            Step::Continue | Step::Yield => continue,
            Step::Done(value) => Run::Done(value),
            Step::Terminated(ended) => Run::Terminated(ended),
            other => panic!("{source}: {other:?}"),
        };
    };
    (s.text(&run), most as u64, process.frames_looked_at)
}

#[cfg(debug_assertions)]
#[test]
fn an_unwinding_looks_at_each_frame_a_few_times_and_not_once_for_each_cleanup() {
    // ADR-003's amendment "an unwinding walks the stack once": counted, not timed. A walk to the bottom for
    // each of the 600 cleanups would be a million looks.
    let shapes = [
        ("[ DEEPER ] ensure: [ a := a + 1 ]", "600"),
        ("[ DEEPER ] ifCurtailed: [ a := a + 1 ]", "600"),
        ("b value: n during: [ DEEPER ]", "0"),
        ("[ DEEPER ] ensure: [ [ 3 ] ensure: [ a := a + 1 ] ]", "600"),
        // A cleanup that recurses through cleanups in turn, and leaves them by an exception of its own.
        (
            "[ DEEPER ] ensure: [ n \\\\ 100 = 0 ifTrue: [ \
                 [ inner value: 20 ] on: Error do: [ :e | 0 ] ] ]",
            "120",
        ),
    ];
    let ends = [
        (
            "[ RUN ] on: Error do: [ :e | #left ]. a",
            "Error signal",
            false,
        ),
        ("RUN. a", "Error signal", false),
        (
            "[ Transaction atomic: [ RUN ] ] on: Error do: [ :e | #left ]. a",
            "Error signal",
            false,
        ),
        (
            "[ TaskScope run: [ :s | RUN ] ] on: Error do: [ :e | #left ]. a",
            "Error signal",
            false,
        ),
        ("RUN. a", "[ true ] whileTrue: [ 3 + 4 ]", true),
    ];
    in_every_way(|s, way| {
        for (level, counted) in shapes {
            for (run, bottom, cancel) in ends {
                let source = rec!(
                    "inner := nil. b := DynamicBinding default: 0. \
                     inner := [ :n | n = 0 ifTrue: [ Error signal ] \
                         ifFalse: [ [ inner value: n - 1 ] ensure: [ a := a + 1 ] ] ]. \
                     rec := [ :n | n = 0 ifTrue: [ BOTTOM ] ifFalse: [ LEVEL ] ]. END"
                )
                .replace("| var rec ", "| var rec var inner ")
                .replace("LEVEL", level)
                .replace("DEEPER", "rec value: n - 1")
                .replace("BOTTOM", bottom)
                .replace("END", run)
                .replace("RUN", "rec value: 600");
                let (outcome, most, looked) = unwound(s, &source, cancel);
                let expected = match run {
                    "RUN. a" if cancel => "Terminated(Cancelled)",
                    "RUN. a" => "Unhandled Error",
                    // The attempt is taken back, and with it what its cleanups wrote.
                    _ if run.contains("atomic:") => "0",
                    _ => counted,
                };
                println!("{way:?}: {run}, {level}: {looked} looks at {most} frames");
                assert_eq!(outcome, expected, "{way:?}: {run}, {level}");
                assert!(
                    looked <= 5 * most,
                    "{way:?}: {run}, {level}: {looked} looks at {most} frames"
                );
            }
        }
    });
}

#[cfg(debug_assertions)]
#[test]
fn an_exception_that_leaves_many_layers_looks_for_an_offers_wait_at_none_of_them() {
    // Nothing is offered at the layers, so that look at the whole stack is spared, and those of the unwinding
    // are a few for each frame. The search for a handler, which begins at each layer anew, is not counted.
    in_every_way(|s, way| {
        for (bottom, outcome) in [
            ("Error signal", "#left"),
            ("[ true ] whileTrue: [ 3 + 4 ]", ""),
        ] {
            let source = rec!(
                "rec := [ :n | n = 0 ifTrue: [ BOTTOM ] \
                     ifFalse: [ Transaction atomicNested: [ 1 + (rec value: n - 1) ] ] ]. \
                 [ Transaction atomic: [ rec value: 400 ] ] on: Error do: [ :e | #left ]"
            )
            .replace("BOTTOM", bottom);
            let (text, most, looked) = unwound(s, &source, outcome.is_empty());
            if outcome.is_empty() {
                assert_eq!(text, "Terminated(Cancelled)", "{way:?}");
            } else {
                assert_eq!(text, outcome, "{way:?}");
            }
            println!("{way:?}: {bottom}: {looked} looks at {most} frames");
            assert!(
                looked <= 5 * most,
                "{way:?}: {bottom}: {looked} looks at {most} frames"
            );
        }
    });
}

#[cfg(debug_assertions)]
#[test]
fn a_cancellation_delivered_in_a_cleanup_looks_for_the_bodies_it_ends_once() {
    // §8.4, §8.8: an operation in a cleanup of the cancellation delivers cancellation as its outcome, which
    // ends that cleanup and runs those within it. Here the test delivers it, at the bottom of a recursion.
    for way in WAYS {
        let s = &mut open(way);
        let mut process = s.process(&rec!(
            "rec := [ :n | n = 0 ifTrue: [ [ true ] whileTrue: [ 3 + 4 ] ] \
                 ifFalse: [ [ rec value: n - 1 ] ensure: [ a := a + 1 ] ] ]. \
             [ [ true ] whileTrue: [ 3 + 4 ] ] ensure: [ rec value: 600 ]"
        ));
        while process.next_cleanup_above(0).is_none() {
            let step = s.interp.run_for(&mut s.heap, &mut process, 1);
            assert_eq!(step, Step::Yield, "{way:?}");
        }
        process.cancel.request();
        while process.frames.len() < 1_800 {
            let step = s.interp.run_for(&mut s.heap, &mut process, 64);
            assert_eq!(step, Step::Yield, "{way:?}");
        }
        assert!(process.cancel.is_masked(), "{way:?}");
        let (most, before) = (process.frames.len() as u64, process.frames_looked_at);
        let cancelled = Termination::Cancelled;
        let mut step = s
            .interp
            .unwind(&mut s.heap, &mut process, Pending::Terminate(cancelled));
        while matches!(step, Step::Continue | Step::Yield) {
            step = s.interp.run_for(&mut s.heap, &mut process, 64);
        }
        assert_eq!(step, Step::Terminated(cancelled), "{way:?}");
        let looked = process.frames_looked_at - before;
        assert!(
            looked <= 6 * most,
            "{way:?}: {looked} looks at {most} frames"
        );
    }
}

#[test]
fn the_cleanups_run_in_order_whatever_leaves_them() {
    in_every_way(|s, way| {
        for (name, source, expected) in [
            (
                "a cleanup that recurses through cleanups",
                "rec := [ :n | n = 0 ifTrue: [ Error signal ] ifFalse: [ \
                     [ rec value: n - 1 ] ensure: [ log add: 100 + n. \
                         n even ifTrue: [ [ inner value: 3 ] on: Error do: [ :e | log add: 0 ] ]. \
                         log add: 200 + n ] ] ]. \
                 inner := [ :n | n = 0 ifTrue: [ Error signal ] \
                     ifFalse: [ [ inner value: n - 1 ] ensure: [ log add: n ] ] ]. \
                 [ rec value: 4 ] on: Error do: [ :e | log add: 1000 ]",
                "1000 101 201 102 0 1 2 3 202 103 203 104 0 1 2 3 204",
            ),
            (
                "a retry that leaves in the middle",
                "rec := [ :n | n = 0 ifTrue: [ a := a + 1. a < 3 ifTrue: [ Error signal ] ] ifFalse: [ \
                     | level | level := [ [ rec value: n - 1 ] ensure: [ log add: n ] ]. n = 3 \
                         ifTrue: [ level on: Error do: [ :e | log add: 1000. e retry ] ] \
                         ifFalse: [ level value ] ] ]. \
                 rec value: 5",
                "1000 1 2 3 1000 1 2 3 1 2 3 4 5",
            ),
            (
                "a restart that leaves in the middle",
                "rec := [ :n | n = 0 ifTrue: [ Error signal ] ifFalse: [ \
                     | level | level := [ [ rec value: n - 1 ] ensure: [ log add: n ] ]. n = 3 \
                         ifTrue: [ level withRestart: #again do: [ log add: 2000 ] ] \
                         ifFalse: [ level value ] ] ]. \
                 [ rec value: 5 ] on: Error do: [ :e | log add: 1000. e invokeRestart: #again ]",
                "1000 1 2 3 2000 4 5",
            ),
        ] {
            let source = rec!("log := OrderedCollection new. inner := nil. BODY. log asArray")
                .replace("| var rec ", "| var rec var inner log ")
                .replace("BODY", source);
            assert_eq!(s.eval(&source), format!("#({expected})"), "{way:?}: {name}");
        }
    });
}

#[test]
fn a_cancellation_that_arrives_in_a_failures_cleanup_runs_the_cleanups_that_are_left() {
    // The failure's unwinding is in the cleanup of its second level when the request arrives (§8.3, §8.4).
    in_every_way(|s, way| {
        for (run, cancelled, expected) in [
            // Nobody handles the failure: it ends the process, and every cleanup runs for it.
            ("fail value: 4", "false", "1 11 2 12 3 13 4 14"),
            // A handler takes it: its unwinding is finished, then the cancellation leaves what is around it.
            ("around value: 3", "true", "1 11 2 12 3 13 61 62 63"),
        ] {
            let source = rec!(
                "flags := SharedStorage size: 2 initial: 0. log := SharedStorage size: 40 initial: 0. \
                 task := Task execute: [ | var fail var around note | \
                     fail := nil. around := nil. \
                     note := [ :n | log at: 1 put: (log at: 1) + 1. log at: (log at: 1) + 1 put: n ]. \
                     fail := [ :n | n = 0 ifTrue: [ Error signal ] ifFalse: [ \
                         [ fail value: n - 1 ] ensure: [ note value: n. n = 2 ifTrue: [ \
                                 flags at: 1 put: 1. \
                                 [ (flags at: 2) = 1 ] whileFalse: [ Processor yield ] ]. \
                             note value: 10 + n ] ] ]. \
                     around := [ :n | n = 0 \
                         ifTrue: [ [ fail value: 3 ] on: Error do: [ :e | 0 ]. note value: 50 ] \
                         ifFalse: [ [ around value: n - 1 ] ensure: [ note value: 60 + n ] ] ]. \
                     RUN ]. \
                 [ (flags at: 1) = 1 ] whileFalse: [ Processor yield ]. \
                 task cancel. flags at: 2 put: 1. \
                 a := task observation awaitOutcome isCancelled. \
                 { a } , ((2 to: (log at: 1) + 1) collect: [ :i | log at: i ])"
            )
            .replace("| var rec ", "| flags log task var rec ")
            .replace("RUN", run);
            assert_eq!(
                s.eval(&source),
                format!("#({cancelled} {expected})"),
                "{way:?}: {run}"
            );
        }
    });
}

#[test]
fn a_stop_gets_in_between_two_cleanups_of_an_unwinding() {
    // A collection on another worker sets the attention word and waits for this one; here it is set by hand.
    for level in [
        // No send, so nothing else in it looks at the word.
        "[ DEEPER ] ensure: [ 5 ]",
        "[ DEEPER ] ifCurtailed: [ 5 ]",
        // Two whose unwinding is slow: each level searches for a handler anew.
        "[ DEEPER ] ensure: [ Error signal ]",
        "TaskScope run: [ :s | DEEPER ]",
        "Transaction atomicNested: [ DEEPER ]",
    ] {
        let source = rec!(
            "rec := [ :n | n = 0 ifTrue: [ Error signal ] ifFalse: [ LEVEL ] ]. \
             [ RUN ] on: Error do: [ :e | #left ]"
        )
        .replace(
            "RUN",
            if level.contains("atomicNested:") {
                "Transaction atomic: [ rec value: 600 ]"
            } else {
                "rec value: 600"
            },
        )
        .replace("LEVEL", level)
        .replace("DEEPER", "rec value: n - 1");
        for way in [PLAIN, COMPILED] {
            let s = &mut open(way);
            let mut process = s.process(&source);
            let mut most = 0;
            // Until the unwinding has come down some levels.
            while process.frames.len() + 40 > most {
                let step = s.interp.run_for(&mut s.heap, &mut process, 1);
                assert_eq!(step, Step::Yield, "{way:?}: {level}");
                most = most.max(process.frames.len());
            }
            let before = process.frames.len();
            assert!(before > 600, "{way:?}: {level}: {before}");
            s.heap.worker_slot().request_stop();
            let step = s.interp.run_for(&mut s.heap, &mut process, 8192);
            assert_eq!(step, Step::Yield, "{way:?}: {level}");
            let after = process.frames.len();
            assert!(
                after + 12 >= before,
                "{way:?}: {level}: from {before} to {after} frames before the stop"
            );
        }
    }
}

#[test]
fn the_report_of_a_very_deep_stack_leaves_its_middle_out() {
    let mut s = open(PLAIN);
    let mut process = s.process(&rec!("rec value: 5000"));
    let nil = s.interp.nil();
    let mut lines_at = |least: usize| {
        while process.frames.len() < least {
            assert_eq!(s.interp.run_for(&mut s.heap, &mut process, 16), Step::Yield);
        }
        let shown = process.frames.iter().filter(|f| !f.is_native()).count();
        let report = s.interp.describe_exception(&s.heap, &mut process, nil);
        (shown, report.lines().map(str::to_owned).collect::<Vec<_>>())
    };
    let (shown, lines) = lines_at(900);
    assert!((900..=1000).contains(&shown));
    assert_eq!(lines.len(), 1 + shown, "whole up to a thousand");
    let (shown, lines) = lines_at(3000);
    assert_eq!(lines.len(), 1 + 100 + 1 + 20);
    assert_eq!(lines[101], format!("  … {} more …", shown - 120));
}
