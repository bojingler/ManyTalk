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
use mt_process::{Process, Termination};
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

/// A session with the bound [`BOUND`].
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
    if way.jit != JIT_OFF {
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
    /// their storage had at the end of one, and the storage when it had ended.
    fn measured(&mut self, source: &str, quantum: u32) -> (String, usize, usize, usize) {
        let mut process = self.process(source);
        let storage = |process: &Process| {
            process.frames.capacity() * std::mem::size_of::<mt_process::Frame>()
                + process.stack.capacity() * 8
        };
        let (mut used, mut held) = (0, 0);
        loop {
            let step = self.interp.run_for(&mut self.heap, &mut process, quantum);
            // The word is the worker's, whose next process would find it.
            assert_eq!(self.heap.attention(), 0, "{source}");
            used = used.max(process.stack_bytes());
            held = held.max(storage(&process));
            let run = match step {
                Step::Continue | Step::Yield => continue,
                Step::Done(value) => Run::Done(value),
                Step::Terminated(ended) => Run::Terminated(ended),
                Step::Error(error) => Run::Error(error),
                other => panic!("{source}: {other:?}"),
            };
            return (self.text(&run), used, held, storage(&process));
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
                 a := a + 1. [ rec value: n - 1 ] ensure: [ b := b + 1 ] ] ]. \
             [ rec value: DEEP ] on: ResourceExhausted do: [ :e | c := 1 ]. \
             { a > 1000. a = b. c }"
        );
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
        // A handler for `nil`: the search asks it, `nil` does not understand `handles:`, and the search
        // for that asks it again. The signal for the bound takes the same way, so that the handler around
        // it is not reached.
        let search = "[ [ Error new signal: 'x' ] on: nil do: [ :e | 0 ] ] \
             on: ResourceExhausted do: [ :e | 0 ]";
        used_up(&s.eval(&format!(
            "| f | f := [ {search} ] future. \
             [ f value ] on: Error do: [ :e | {{ e class name. e messageText }} ]"
        )));
        for source in [twice, search] {
            let (outcome, used, held, _) = s.measured(source, 1024);
            assert!(
                outcome.starts_with("Error(StackExhausted"),
                "{way:?}: {outcome}"
            );
            assert!(
                used <= MOST && held <= MOST,
                "{way:?}: {used} bytes, {held} held"
            );
        }
        assert_eq!(s.eval("3 + 4"), "7", "{way:?}");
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
            // One quantum past the bound at the most, and one level of the wide one.
            assert!(
                used < BOUND + (2 << 20),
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
        let report = s.interp.describe_exception(&s.heap, &process, nil);
        (shown, report.lines().map(str::to_owned).collect::<Vec<_>>())
    };
    let (shown, lines) = lines_at(900);
    assert!((900..=1000).contains(&shown));
    assert_eq!(lines.len(), 1 + shown, "whole up to a thousand");
    let (shown, lines) = lines_at(3000);
    assert_eq!(lines.len(), 1 + 100 + 1 + 20);
    assert_eq!(lines[101], format!("  … {} more …", shown - 120));
}
