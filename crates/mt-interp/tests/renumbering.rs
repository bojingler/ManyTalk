//! Compiled code after a change of its class's layout (§28.3; slice WS-LY2): a program goes on with
//! the variables that it had, whatever number they have now — running activations, blocks that
//! exist, doits, methods that only the program holds, processes that wait, machine code —, and an
//! access to a variable that is gone signals `FieldRemoved` before effect. At the end tests of the
//! event itself (slices WS-LY3 and WS-LY9): what it does to an open attempt, what another worker may
//! change while it waits for its stop, and which code it must not take for the class's.
//!
//! The changes are events as `classReshape` makes them, asked for by a primitive of the test's
//! (`mt_interp::layouts_by_hand`), so that a method may use what is removed. The image is the corpus
//! and the package in `tests/renumbering/`, built once per test binary.
#![cfg(debug_assertions)]

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, OnceLock};

use mt_boot::{
    BootOptions, BootPlan, ValuesCompleter, assemble_method_into_image, build_image_bytes,
    compile_doit_into_image, compile_method_into_image, open_image_bytes_with,
};
use mt_bytecode::{EffectCategory, Literal};
use mt_core::reshape::ClassAfter;
use mt_core::{Oop, Xorshift64Star};
use mt_heap::{Heap, HeapConfig};
use mt_interp::layouts_by_hand::{self as by_hand, Changed};
use mt_interp::primitives::{PrimCall, PrimResult, PrimitiveEntry};
use mt_interp::{
    CompileRequest, CompletionFailure, Executor, Host, HostError, Interpreter, JIT_OFF, JIT_ON,
    JIT_STRESS, Level0Form, PrimitiveRegistry, Run, ValueSemantics, VmError,
};
use mt_process::{Process, Termination};
use mt_sched::{Mode, Scheduler};
use mt_syntax::tonel::{TonelFile, parse_file, read_corpus, read_package};
use mt_values::Values;

/// What a class's own variables are after a change, and which of them are new names of old ones.
#[derive(Clone, Debug, Default)]
struct Step {
    own: Vec<(&'static str, Vec<String>)>,
    renamed: Vec<(&'static str, &'static str, &'static str)>,
}

impl Step {
    fn new(own: &[(&'static str, &[&str])]) -> Step {
        let own = own
            .iter()
            .map(|(class, own)| (*class, own.iter().map(|name| name.to_string()).collect()));
        Step {
            own: own.collect(),
            renamed: Vec::new(),
        }
    }

    fn renaming(mut self, class: &'static str, old: &'static str, new: &'static str) -> Step {
        self.renamed.push((class, old, new));
        self
    }
}

/// What `Renumbered class >> change:` does, and what it has done.
#[derive(Default)]
struct Script {
    steps: Vec<Step>,
    /// The numbers from 1000 on put the variables into a random order.
    rng: Option<Xorshift64Star>,
    done: Vec<Changed>,
}

thread_local! {
    /// A session's one worker is the test's thread.
    static SCRIPT: RefCell<Option<Script>> = const { RefCell::new(None) };
}

fn with_script<R>(f: impl FnOnce(&mut Script) -> R) -> R {
    SCRIPT.with_borrow_mut(|script| f(script.as_mut().expect("a test's script")))
}

/// The classes whose layouts change, each after its superclass. The random orders leave the last
/// one alone.
const CLASSES: [&str; 3] = ["Renumbered", "RenumberedBelow", "RenumberedWide"];

/// The variables of `RenumberedWide`, more than one operand byte can number.
const WIDE: usize = 260;

/// The class of [`WIDE`] variables `w0` on.
fn wide_class() -> String {
    let vars: Vec<String> = (0..WIDE).map(|k| format!("w{k}")).collect();
    let quoted: Vec<String> = vars.iter().map(|var| format!("'{var}'")).collect();
    let fill: Vec<String> = (0..WIDE).map(|k| format!("w{k} := {k}.")).collect();
    format!(
        "\"I have more variables than an instruction of two bytes can number.\"\n\
         Class {{ #name : #RenumberedWide, #superclass : #IdentityObject, \
         #instVars : [ {} ], #category : 'Renumbered' }}\n\
         RenumberedWide >> fill [ {} ]\n\
         RenumberedWide >> all [ ^ {{ {} }} ]\n\
         RenumberedWide >> low [ ^ w10 ]\n\
         RenumberedWide >> high [ ^ w258 ]\n\
         RenumberedWide >> low: x [ ^ [ w10 := x. w10 + w255 ] value ]\n",
        quoted.join(", "),
        fill.join(" "),
        vars.join(". ")
    )
}

/// `Renumbered class >> change:`.
fn change(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Result<PrimResult, VmError> {
    let number = call.arg(process, 0).small_integer_value().unwrap();
    let step = with_script(|script| match usize::try_from(number) {
        Ok(n) if n < script.steps.len() => Some(script.steps[n].clone()),
        _ => script.rng.as_mut().map(|rng| {
            let own = [CLASSES[0], CLASSES[1]].map(|name| {
                let (class, _, vars) = by_hand::layout(heap, name);
                let own = vars.into_iter().filter(|v| v.declarer == class);
                let mut own: Vec<String> = own.map(|v| v.name.to_string()).collect();
                for k in (1..own.len()).rev() {
                    own.swap(k, (rng.next_u64() % (k as u64 + 1)) as usize);
                }
                (name, own)
            });
            Step {
                own: own.into(),
                renamed: Vec::new(),
            }
        }),
    });
    if let Some(step) = step {
        let index = |name: &str| by_hand::layout(heap, name).0;
        let own = step.own.into_iter().map(|(name, own)| (index(name), own));
        let renamed = step.renamed.into_iter();
        let renamed = renamed.map(|(name, was, is)| (index(name), was.into(), is.into()));
        let (own, renamed) = (own.collect(), renamed.collect());
        match by_hand::change(interp, heap, process, own, renamed)? {
            Ok(done) => with_script(|script| script.done.push(done)),
            // Refused before effect: the program sees nil.
            Err(refusal) => {
                assert!(refusal.contains("more than 256"), "{refusal}");
                assert!(refusal.contains("Let go of the blocks"), "{refusal}");
                return Ok(PrimResult::Return(interp.nil()));
            }
        }
    }
    Ok(PrimResult::Return(call.arg(process, 0)))
}

fn registry() -> PrimitiveRegistry {
    static OWN: OnceLock<Vec<PrimitiveEntry>> = OnceLock::new();
    let own = OWN.get_or_init(|| {
        vec![PrimitiveEntry::new(
            "renumberingTestChange",
            EffectCategory::ReflectiveModification,
            change,
        )]
    });
    PrimitiveRegistry::with(&[
        mt_interp::primitives::PRIMITIVES,
        mt_facilities::PRIMITIVES,
        mt_tx::PRIMITIVES,
        own,
    ])
}

fn effects() -> std::collections::BTreeMap<String, EffectCategory> {
    registry()
        .table()
        .into_iter()
        .map(|(name, effect)| (name.to_string(), effect))
        .collect()
}

fn image_bytes() -> &'static [u8] {
    &image().0
}

/// The image, and how many methods and blocks the compiler made for the two classes that the random
/// orders change.
fn image() -> &'static (Vec<u8>, usize) {
    static IMAGE: OnceLock<(Vec<u8>, usize)> = OnceLock::new();
    fn code_objects(literals: &[Literal]) -> usize {
        let blocks = literals.iter().filter_map(|literal| match literal {
            Literal::Block(block) => Some(code_objects(&block.literals)),
            _ => None,
        });
        1 + blocks.sum::<usize>()
    }
    IMAGE.get_or_init(|| {
        let here = Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut packages = read_corpus(&here.join("../../corpus")).expect("the corpus reads");
        let mut own = read_package(&here.join("tests/renumbering/Renumbered")).unwrap();
        match parse_file(Path::new("RenumberedWide.class.st"), &wide_class()).unwrap() {
            TonelFile::Class(class) => own.classes.push(*class),
            other => panic!("{other:?}"),
        }
        packages.push(own);
        let options = BootOptions {
            primitive_effects: effects(),
            ..BootOptions::default()
        };
        let plan = BootPlan::build(&packages, &options);
        assert!(plan.is_ok(), "{:?}", plan.errors.first());
        let (bytes, _) = build_image_bytes(&plan, &options, Box::new(ValuesCompleter::new()))
            .expect("the corpus lowers into an image");
        let own = plan
            .methods
            .iter()
            .filter(|m| !m.class_side && [CLASSES[0], CLASSES[1]].contains(&m.class_name.as_str()));
        (bytes, own.map(|m| code_objects(&m.method.literals)).sum())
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

/// Compiles the doits of `Compiler evaluate:`, as the command line's sessions do.
struct TestHost(Arc<Values>);

impl Host for TestHost {
    fn transcript_write(&mut self, _bytes: &[u8]) {}

    fn compile_and_install(
        &mut self,
        heap: &mut Heap,
        roots: &mut dyn mt_heap::Roots,
        source: &str,
        request: CompileRequest,
    ) -> Result<Oop, HostError> {
        let class = request.class.is_reference().then_some(request.class);
        let (values, receiver) = (&self.0, request.receiver);
        compile_doit_into_image(
            heap,
            roots,
            values,
            source,
            receiver,
            class,
            &effects(),
            true,
        )
        .map_err(|e| HostError::Compilation(e.to_string()))
    }

    fn assemble_method(
        &mut self,
        heap: &mut Heap,
        roots: &mut dyn mt_heap::Roots,
        method: &mt_bytecode::CompiledMethod,
        class: Oop,
        source: Option<&str>,
        category: Option<&str>,
        after: ClassAfter<'_>,
    ) -> Result<Oop, HostError> {
        let values = &self.0;
        assemble_method_into_image(heap, roots, values, method, class, source, category, after)
            .map_err(|e| HostError::Compilation(e.to_string()))
    }

    fn net_operation(
        &mut self,
        _heap: &mut Heap,
        _roots: &mut dyn mt_heap::Roots,
        _op: &str,
        _args: &[Oop],
    ) -> Result<Oop, HostError> {
        Err(HostError::Unsupported)
    }
}

/// How a session runs.
#[derive(Clone, Copy, Debug)]
struct Setting {
    mode: Mode,
    jit: u8,
    frozen: bool,
    low_latency: bool,
    /// Every how many allocations collect, 0 for none.
    stress: u32,
    level0: Level0Form,
}

const REFERENCE: Setting = Setting {
    mode: Mode::Reference { seed: 7 },
    jit: JIT_OFF,
    frozen: false,
    low_latency: false,
    stress: 0,
    level0: Level0Form::Off,
};

/// One worker of the parallel executor, the JIT off.
const PARALLEL: Setting = Setting {
    mode: Mode::Parallel { workers: 1 },
    ..REFERENCE
};

/// [`PARALLEL`] with the frozen code region formed, as every session of the command line has it.
const FROZEN: Setting = Setting {
    frozen: true,
    ..PARALLEL
};

struct Session {
    heap: Heap,
    interp: Interpreter,
    values: Arc<Values>,
    stress: u32,
}

fn open(setting: Setting) -> Session {
    let config = HeapConfig {
        frozen: setting.frozen,
        low_latency: setting.low_latency,
        ..HeapConfig::default()
    };
    let opened = open_image_bytes_with(image_bytes(), config).expect("the image opens");
    let persisted = opened.roots.clone();
    let heap = opened.heap;
    let values = Arc::new(opened.values);
    let mut interp = Interpreter::new(&heap);
    interp.set_registry(registry());
    mt_facilities::install(&mut interp);
    mt_tx::install(&mut interp);
    interp.set_scheduler(Arc::new(Scheduler::new(setting.mode)));
    interp.set_value_semantics(Box::new(Semantics(Arc::clone(&values))));
    interp.world.set_level0_form(setting.level0);
    interp.set_host(Box::new(TestHost(Arc::clone(&values))));
    interp
        .restore_actors(&heap, &persisted)
        .expect("the image's actors restore");
    if setting.jit != JIT_OFF {
        let region = interp.world.enable_jit(
            setting.jit == JIT_STRESS,
            mt_jit::REGION_BYTES,
            mt_jit::REGION_BYTES,
        );
        // Elsewhere the JIT compiles nothing, and the same programs run interpreted.
        let compiles = cfg!(any(
            all(target_os = "macos", target_arch = "aarch64"),
            all(any(windows, target_os = "linux"), target_arch = "x86_64")
        ));
        if compiles {
            region.expect("a code region on this machine");
        }
    }
    Session {
        heap,
        interp,
        values,
        stress: setting.stress,
    }
}

impl Session {
    /// `source` run with the changes that `steps` names and, for the numbers beyond them, random
    /// orders from `seed`: what it answers as text, and what the changes went through.
    fn eval(
        &mut self,
        source: &str,
        steps: Vec<Step>,
        seed: Option<u64>,
    ) -> (String, Vec<Changed>) {
        SCRIPT.set(Some(Script {
            steps,
            rng: seed.map(Xorshift64Star::new),
            done: Vec::new(),
        }));
        let nil = self.interp.nil();
        let method = compile_doit_into_image(
            &mut self.heap,
            &mut self.interp,
            &self.values,
            &format!("[ {source} ] value printString"),
            nil,
            None,
            &effects(),
            true,
        )
        .unwrap_or_else(|e| panic!("{source}: {e}"));
        let nil = self.interp.nil();
        let process = self
            .interp
            .spawn(&mut self.heap, nil, method, &[])
            .expect("spawn");
        let mut executor = Executor::new(&mut self.interp, &mut self.heap);
        let pid = executor.admit(process).expect("admitted");
        self.heap.set_gc_stress_every(self.stress);
        let mut executor = Executor::new(&mut self.interp, &mut self.heap);
        let run = executor.run_until(pid, Some(500_000_000), None);
        self.heap.set_gc_stress_every(0);
        let answer = match &run {
            Run::Done(v) if v.is_reference() => {
                String::from_utf8_lossy(self.heap.bytes(*v)).into_owned()
            }
            Run::Terminated(Termination::Unhandled(failed)) => {
                let exception = failed.exception;
                let text = self.heap.slot(exception, 0);
                let text =
                    if text.is_reference() && self.heap.format(text) == mt_core::Format::Bytes {
                        String::from_utf8_lossy(self.heap.bytes(text)).into_owned()
                    } else {
                        String::new()
                    };
                format!(
                    "Unhandled {}: {text}",
                    self.interp.class_name_of(&self.heap, exception)
                )
            }
            other => format!("{other:?}"),
        };
        (
            answer,
            with_script(|script| std::mem::take(&mut script.done)),
        )
    }
}

/// Programs that a change of order must not touch: `Renumbered change: 1000` is a random one.
const PROGRAMS: &[&str] = &[
    // Activations at every depth, loops, blocks made before and after, sorting blocks, ensure:.
    "(Renumbered new fill; yourself) run: [ :x | Renumbered change: 1000. x ]",
    "(RenumberedBelow new fill; yourself) run: [ :x | Renumbered change: 1000. x ]",
    // Two instances, one inside the other's run.
    "| r | r := RenumberedBelow new. r fill. (Renumbered new fill; yourself) run: [ :x | \
     Renumbered change: 1000. r sum + x ]",
    // Blocks that outlive every activation of their home, called again and again.
    "| r kept | r := RenumberedBelow new. r fill. kept := r blocks. (1 to: 12) collect: [ :i | \
     Renumbered change: 1000. kept inject: 0 into: [ :sum :each | sum + each value ] ]",
    // A method that only the program holds: taken out of the class, called, put back.
    "| r m | r := Renumbered new. r fill. m := Renumbered compiledMethodAt: #sum. Renumbered \
     removeSelector: #sum. Renumbered change: 1000. Renumbered addSelector: #total withMethod: m. \
     Renumbered addSelector: #sum withMethod: m. r sum",
    // Doits compiled for the class, one of them as a block that stays.
    "| r b | r := RenumberedBelow new. r fill. b := Compiler evaluate: '[ :x | a := a + x. f * a \
     + g ]' for: r. (1 to: 9) collect: [ :i | Renumbered change: 1000. (b value: i) + (Compiler \
     evaluate: 'b * c + f' for: r) ]",
    // Processes that wait in the middle of their methods.
    "| all | all := (1 to: 4) collect: [ :k | [ | r | r := RenumberedBelow new. r fill. (r run: [ \
     :x | Processor yield. k odd ifTrue: [ Renumbered change: 1000 ]. Processor yield. x ]) inject: k into: \
     [ :s :e | s * 31 + e \\\\ 1000003 ] ] future ]. all collect: [ :each | each value ]",
    // Machine code: warm before the change and after it, and a change from inside a loop.
    "| r | r := RenumberedBelow new. r fill. (1 to: 6) collect: [ :i | Renumbered change: 1000. r \
     warm: 2000 ]",
];

/// §28.3, "Transactions": an attempt that a change of a layout finds begins again at once, and not at
/// its next send, for until there it would go on by the old numbers. The body is 400 assignments
/// without a send between them. So what is left to run after the change is the whole body, however
/// far the attempt had come.
#[test]
fn an_attempt_from_before_a_change_runs_no_further_instruction() {
    let body = "b := a. a := b. ".repeat(200);
    let source = format!("| var a var b | a := 7. Transaction atomic: [ {body} ]. a printString");
    let run = |change_after: u64| -> (String, u64) {
        let mut session = open(REFERENCE);
        // A quantum of one step: the budgets below are exact.
        let scheduler = Scheduler::new(REFERENCE.mode).with_quantum(1);
        session.interp.set_scheduler(Arc::new(scheduler));
        let nil = session.interp.nil();
        let (heap, interp) = (&mut session.heap, &mut session.interp);
        let values = &session.values;
        let method =
            compile_doit_into_image(heap, interp, values, &source, nil, None, &effects(), true)
                .expect("it compiles");
        let process = interp.spawn(heap, nil, method, &[]).expect("spawn");
        let mut executor = Executor::new(interp, heap);
        let pid = executor.admit(process).expect("admitted");
        let (first, ran) = executor.run_until_counted(pid, Some(change_after), None);
        assert!(
            !matches!(first, Run::Done(_)) && ran == change_after,
            "{first:?}"
        );
        by_hand::move_layout_epoch(&mut session.interp);
        let (heap, interp) = (&mut session.heap, &mut session.interp);
        let mut executor = Executor::new(interp, heap);
        let mut left = 0;
        let answer = loop {
            left += 1;
            match executor.run_until(pid, Some(1), None) {
                Run::Done(answer) => break answer,
                other => assert!(left < 100_000, "{other:?}"),
            }
        };
        let answer = String::from_utf8_lossy(session.heap.bytes(answer)).into_owned();
        (answer, left)
    };
    let left: Vec<u64> = [200, 300, 400, 600]
        .into_iter()
        .map(|change_after| {
            let (answer, left) = run(change_after);
            assert_eq!(answer, "7");
            left
        })
        .collect();
    assert!(left[0] > 800, "the whole body: {left:?}");
    assert!(
        left.iter()
            .all(|left_over| left_over.abs_diff(left[0]) < 20),
        "{left:?}"
    );
}

/// Every program of [`PROGRAMS`] under `setting`, without a change and under random ones.
fn a_change_of_order_is_invisible(setting: Setting) {
    for (k, program) in PROGRAMS.iter().enumerate() {
        let (expected, none) = open(setting).eval(program, Vec::new(), None);
        assert!(
            none.is_empty() && !expected.starts_with("Unhandled"),
            "{expected}"
        );
        for seed in 1..=2 {
            let mut session = open(setting);
            let (answer, done) = session.eval(program, Vec::new(), Some(seed * 1009));
            assert_eq!(answer, expected, "{setting:?}, seed {seed}: {program}");
            let code: usize = done.iter().map(|c| c.renumbered).sum();
            assert!(code > 10, "{setting:?}, program {k}: {done:?}");
            if setting.frozen {
                assert!(done.iter().any(|c| c.frozen > 10), "{done:?}");
                // The bytecodes they had are the region's garbage.
                assert!(session.heap.code_replaced_words() > 30);
            }
        }
    }
}

#[test]
fn a_change_of_order_is_invisible_under_the_reference_executor() {
    a_change_of_order_is_invisible(REFERENCE);
}

#[test]
fn a_change_of_order_is_invisible_to_machine_code() {
    a_change_of_order_is_invisible(Setting {
        jit: JIT_ON,
        ..PARALLEL
    });
}

#[test]
fn a_change_of_order_is_invisible_with_frozen_code_at_every_exit_of_machine_code() {
    a_change_of_order_is_invisible(Setting {
        jit: JIT_STRESS,
        ..FROZEN
    });
}

#[test]
fn a_change_of_order_is_invisible_to_frozen_code_under_collections() {
    a_change_of_order_is_invisible(Setting {
        jit: JIT_ON,
        stress: 997,
        ..FROZEN
    });
}

#[test]
fn a_change_of_order_is_invisible_with_a_local_space() {
    a_change_of_order_is_invisible(Setting {
        jit: JIT_ON,
        low_latency: true,
        ..FROZEN
    });
}

#[test]
fn a_change_of_order_is_invisible_with_a_local_space_under_collections() {
    a_change_of_order_is_invisible(Setting {
        low_latency: true,
        stress: 499,
        ..PARALLEL
    });
}

#[test]
fn a_change_of_order_is_invisible_under_either_level_0() {
    for level0 in [Level0Form::Restricted, Level0Form::Broad] {
        a_change_of_order_is_invisible(Setting {
            level0,
            ..REFERENCE
        });
    }
}

/// `RenumberedWide`'s variables with these pairs in each other's places.
fn swapped(pairs: &[(usize, usize)]) -> Step {
    let mut own: Vec<String> = (0..WIDE).map(|k| format!("w{k}")).collect();
    pairs.iter().for_each(|&(a, b)| own.swap(a, b));
    Step {
        own: vec![("RenumberedWide", own)],
        renamed: Vec::new(),
    }
}

/// The settings for programs that say what they answer.
fn everywhere() -> [Setting; 5] {
    let reference = |level0| Setting {
        level0,
        ..REFERENCE
    };
    [
        REFERENCE,
        reference(Level0Form::Restricted),
        reference(Level0Form::Broad),
        Setting {
            jit: JIT_ON,
            ..FROZEN
        },
        Setting {
            jit: JIT_STRESS,
            low_latency: true,
            ..FROZEN
        },
    ]
}

/// Programs whose variables go, come back, move and get other names, each with its changes and its
/// answer: in every setting the same.
fn losses() -> Vec<(&'static str, Vec<Step>, &'static str)> {
    let without_b = Step::new(&[("Renumbered", &["d", "a", "other", "e", "c"])]);
    let with_b = Step::new(&[("Renumbered", &["c", "b", "a", "d", "e"])]);
    let b_below = Step::new(&[
        ("Renumbered", &["a", "c", "other", "d", "e"]),
        ("RenumberedBelow", &["f", "b", "g"]),
    ]);
    // c is called b from then on.
    let c_as_b = Step::new(&[("Renumbered", &["a", "b", "other", "d", "e"])]).renaming(
        "Renumbered",
        "c",
        "b",
    );
    vec![
        // b is gone: read, stored and popped it signals; the others go on, at other numbers.
        (
            "| r | r := RenumberedBelow new. r fill. r losing: [ Renumbered change: 0 ]",
            vec![without_b.clone()],
            "#(6 'the variable b of Renumbered was removed after this code was compiled' \
             #refused #refusedToo #FieldRemoved 2 5 4 5)",
        ),
        // A later b is another variable: nil, as an added one is, and only code compiled since
        // reaches it.
        (
            "| r kept gone | r := Renumbered new. r fill. kept := r blocks. gone := [ :block | block \
             on: FieldRemoved do: [ :e | e return: #gone ] ]. Renumbered change: 0. { gone value: \
             (kept at: 2). (kept at: 1) value. Renumbered change: 1. gone value: [ r b ]. gone \
             value: [ r storeB: 3 ]. Compiler evaluate: 'b' for: r. Compiler evaluate: 'b := 20' \
             for: r. gone value: (kept at: 2). Compiler evaluate: '{ a. b. c. d. e }' for: r }",
            vec![without_b.clone(), with_b],
            "#(#gone 2 1 #gone #gone nil 20 #gone #(2 20 3 4 5))",
        ),
        // Another variable gets b's name, in a later change: in the one that removes b it is refused.
        (
            "| r kept | r := Renumbered new. r fill. kept := (r blocks) at: 2. Renumbered change: 0. \
             Renumbered change: 1. { [ kept value ] on: FieldRemoved do: [ :e | e return: #gone ]. \
             Compiler evaluate: '{ a. b. d. e }' for: r }",
            vec![
                Step::new(&[("Renumbered", &["a", "other", "c", "d", "e"])]),
                c_as_b,
            ],
            "#(#gone #(1 3 4 5))",
        ),
        // One of the class below does, and then moves up.
        (
            "| r s gone | r := RenumberedBelow new. r fill. s := Renumbered new. s fill. gone := [ :block \
             | block on: FieldRemoved do: [ :e | e return: #gone ] ]. Renumbered change: 0. { gone \
             value: [ r b ]. Renumbered change: 1. gone value: [ r b ]. gone value: [ s b ]. gone \
             value: [ r storeB: 9 ]. r f. Compiler evaluate: 'b' for: r. Compiler evaluate: 'b' \
             for: s }",
            vec![
                Step::new(&[
                    ("Renumbered", &["a", "other", "c", "d", "e"]),
                    ("RenumberedBelow", &["b", "g", "spare"]),
                ])
                .renaming("RenumberedBelow", "f", "b"),
                Step::new(&[
                    ("Renumbered", &["a", "b", "c", "d", "e"]),
                    ("RenumberedBelow", &["other", "g", "spare"]),
                ]),
            ],
            "#(#gone 1 #gone #gone #gone 6 6 nil)",
        ),
        // Down to the class below: the code above finds it in an instance that has it, and only there.
        (
            "| r s | r := RenumberedBelow new. r fill. s := Renumbered new. s fill. Renumbered \
             change: 0. { r b. [ s b ] on: FieldRemoved do: [ :e | e return: #gone ]. r storeB: 8. \
             r b. r sum }",
            vec![b_below.clone()],
            "#(2 #gone 8 8 1834549)",
        ),
        // There it gets another name, in a change that moves no number.
        (
            "| r | r := RenumberedBelow new. r fill. Renumbered change: 0. Renumbered change: 1. { r \
             b. r storeB: 8. Compiler evaluate: 'beta' for: r }",
            vec![
                b_below.clone(),
                Step::new(&[("RenumberedBelow", &["f", "beta", "g"])]).renaming(
                    "RenumberedBelow",
                    "b",
                    "beta",
                ),
            ],
            "#(2 8 8)",
        ),
        // Only a block that the program holds goes to a by an entry, when c gets one too.
        (
            "| r kept | r := RenumberedBelow new. r fill. kept := r blocks. #(a fill deep:change: blocks \
             readersAndWriters run: sum warm: losing:) do: [ :each | Renumbered removeSelector: each \
             ]. Renumbered change: 0. Renumbered change: 1. { [ (kept at: 1) value ] on: FieldRemoved \
             do: [ :e | e return: #gone ]. (kept at: 2) value. Compiler evaluate: 'c' for: r }",
            vec![
                Step::new(&[("Renumbered", &["x", "b", "c", "d", "e"])]),
                Step::new(&[
                    ("Renumbered", &["x", "b", "other", "d", "e"]),
                    ("RenumberedBelow", &["f", "c", "g"]),
                ]),
            ],
            "#(#gone 7 3)",
        ),
        // b's entry stays through a change that only gives a another name.
        (
            "| r | r := RenumberedBelow new. r fill. Renumbered change: 0. Renumbered change: 1. { [ r b \
             ] on: FieldRemoved do: [ :e | e return: #gone ]. r a }",
            vec![
                Step::new(&[("Renumbered", &["a", "x", "c", "d", "e"])]),
                Step::new(&[("Renumbered", &["alpha", "x", "c", "d", "e"])]).renaming(
                    "Renumbered",
                    "a",
                    "alpha",
                ),
            ],
            "#(#gone 1)",
        ),
        // Another name in its place, then gone under that one; a later one of that name is another.
        (
            "| r kept | r := Renumbered new. r fill. kept := (r blocks) at: 2. Renumbered change: 0. \
             { kept value. Renumbered change: 1. [ kept value ] on: FieldRemoved do: [ :e | e \
             messageText ]. Renumbered change: 2. [ kept value ] on: FieldRemoved do: [ :e | e \
             return: #gone ]. Compiler evaluate: 'beta' for: r }",
            vec![
                Step::new(&[("Renumbered", &["a", "beta", "c", "d", "e"])]).renaming(
                    "Renumbered",
                    "b",
                    "beta",
                ),
                Step::new(&[("Renumbered", &["a", "c", "d", "other", "e"])]),
                Step::new(&[("Renumbered", &["e", "a", "c", "d", "beta"])]),
            ],
            "#(7 1 'the variable beta of Renumbered was removed after this code was compiled' 2 \
             #gone nil)",
        ),
        // A variable of the class below goes, at a number that the class above doesn't have, in a
        // change of both.
        (
            "| r | r := RenumberedBelow new. r fill. Renumbered change: 0. { [ r f ] on: FieldRemoved \
             do: [ :e | e messageText ]. [ r sum ] on: FieldRemoved do: [ :e | e return: #gone ]. r a. \
             r b }",
            vec![Step::new(&[
                ("Renumbered", &["b", "a", "c", "d", "e"]),
                ("RenumberedBelow", &["g", "other", "spare"]),
            ])],
            "#('the variable f of RenumberedBelow was removed after this code was compiled' #gone \
             1 2)",
        ),
        // In a transaction: read and stored by name, and the store taken back with the rest.
        (
            "| r kept | r := RenumberedBelow new. r fill. kept := (r blocks) at: 2. Renumbered change: \
             0. { Transaction atomic: [ r storeB: 7. kept value ]. r b. [ \
             Transaction atomic: [ r storeB: 70. kept value. Error signal: 'x' ] ] on: \
             Error do: [ :e | e return: #undone ]. r b. [ Renumbered change: 1. \
             Transaction atomic: [ r storeB: 1 ] ] on: FieldRemoved do: [ :e | e return: #gone ] }",
            vec![
                b_below,
                Step::new(&[("RenumberedBelow", &["f", "other2", "g"])]),
            ],
            "#(12 9 #undone 9 #gone)",
        ),
        // Numbers beyond 255 and back below it: an instruction of two bytes goes by name, one of
        // five has room for every number.
        (
            "| r | r := RenumberedWide new. r fill. { Renumbered change: 0. r low. r high. r low: \
             1000. r low. r all size. (r all at: 11) + (r all at: 259). Renumbered change: 1. r \
             low. r high. (r all indexOf: 255) }",
            vec![swapped(&[(10, 258), (255, 256)]), swapped(&[])],
            "#(0 10 258 1255 1000 260 1258 1 1000 258 256)",
        ),
        // More variables to be found by name than a class can have: refused, and nothing changed.
        (
            "| r | r := RenumberedWide new. r fill. { Renumbered change: 0. r low. r high. r all = (0 \
             to: 259) asArray }",
            vec![Step {
                own: vec![(
                    "RenumberedWide",
                    (0..WIDE).map(|k| format!("x{k}")).collect(),
                )],
                renamed: Vec::new(),
            }],
            "#(nil 10 258 true)",
        ),
    ]
}

#[test]
fn a_variable_that_is_gone_signals_and_one_that_is_elsewhere_is_found() {
    for (program, steps, expected) in losses() {
        for setting in everywhere() {
            let (answer, _) = open(setting).eval(program, steps.clone(), None);
            assert_eq!(answer, expected, "{setting:?}: {program}");
        }
    }
}

/// The dictionaries lead to every block of their methods, at whatever depth, those in loops that keep
/// a closure for each round among them: where nothing else holds code of the classes, the whole heap
/// has no more.
#[test]
fn the_dictionaries_lead_to_every_block() {
    let steps = vec![Step::new(&[("Renumbered", &["e", "d", "c", "b", "a"])])];
    let (answer, done) = open(REFERENCE).eval("Renumbered change: 0", steps, None);
    assert_eq!(answer, "0");
    let [changed] = done[..] else {
        panic!("{done:?}")
    };
    let made = image().1;
    assert!(made > 30, "{made}");
    assert_eq!((changed.code, changed.elsewhere), (made, 0), "{changed:?}");
}

/// An entry of a class's list is given back once no code uses it: 300 variables come and go, each
/// used by a doit that the next one replaces, and a list has 256 places.
#[test]
fn a_list_of_names_forgets_what_no_code_uses() {
    let steps = (0..300).map(|k| Step {
        own: vec![(
            "Renumbered",
            ["a", &format!("x{k}"), "c", "d", "e"]
                .map(String::from)
                .into(),
        )],
        renamed: Vec::new(),
    });
    let mut session = open(REFERENCE);
    let (answer, done) = session.eval(
        "| r var last | r := Renumbered new. r fill. 0 to: 299 do: [ :i | (Renumbered change: i) ifNil: [ \
         self error: 'full' ]. last := Compiler evaluate: '[ x' , i printString , ' := ' , i \
         printString , ' ]' for: r ]. last value",
        steps.collect(),
        None,
    );
    assert_eq!((answer.as_str(), done.len()), ("299", 300));
    let entries = by_hand::entries(&session.interp, &session.heap, "Renumbered");
    assert!(entries.len() <= 4, "{entries:?}");
    assert!(
        entries.contains(&vec!["b of Renumbered".to_string()]),
        "{entries:?}"
    );
}

/// An entry follows its variable to the class below that takes it over, and under its new name
/// there; the first class's new one of the first name is another.
#[test]
fn an_entry_follows_its_variable() {
    let steps = vec![
        Step::new(&[
            ("Renumbered", &["a", "c", "other", "d", "e"]),
            ("RenumberedBelow", &["f", "b", "g"]),
        ]),
        Step::new(&[("RenumberedBelow", &["beta", "g", "f"])]).renaming(
            "RenumberedBelow",
            "b",
            "beta",
        ),
        Step::new(&[("Renumbered", &["a", "c", "d", "e", "b"])]),
    ];
    for (n, now) in (1..=steps.len()).zip(["b", "beta", "beta"]) {
        let mut session = open(REFERENCE);
        let changes: String = (0..n)
            .map(|k| format!("Renumbered change: {k}. "))
            .collect();
        let program = format!("| r | r := RenumberedBelow new. r fill. {changes} r b");
        let (answer, _) = session.eval(&program, steps.clone(), None);
        assert_eq!(answer, "2", "after {n}");
        let entries = by_hand::entries(&session.interp, &session.heap, "Renumbered");
        let expected = [
            "b of Renumbered".into(),
            format!("{now} of RenumberedBelow"),
        ];
        assert_eq!(entries, [expected], "after {n}");
    }
}

/// The variables of the two classes as one knows them who follows each by itself: by its number,
/// whatever it is called and wherever it is declared.
#[derive(Clone, Debug)]
struct Known {
    own: [Vec<usize>; 2],
    names: Vec<&'static str>,
}

impl Known {
    /// The variables in an instance of `CLASSES[class]`, in slot order.
    fn layout(&self, class: usize) -> Vec<usize> {
        self.own[..=class].concat()
    }

    /// Three edits at most, with names that are used again and again, and the change that makes them.
    fn changed(&self, rng: &mut Xorshift64Star) -> (Known, Step) {
        const NAMES: [&str; 10] = ["a", "b", "c", "d", "e", "f", "g", "p", "q", "spare"];
        let mut below = |n: usize| rng.next_below(n as u64) as usize;
        loop {
            let mut next = self.clone();
            for _ in 0..=below(3) {
                let class = below(2);
                let k = below(next.own[class].len());
                let id = next.own[class][k];
                match below(6) {
                    0 => {
                        let other = below(next.own[class].len());
                        next.own[class].swap(k, other);
                    }
                    1 => {
                        next.own[class][k] = next.names.len();
                        next.names.push(NAMES[below(NAMES.len())]);
                    }
                    2 => next.names[id] = NAMES[below(NAMES.len())],
                    // One more, and one less: the instances get another size.
                    3 => {
                        next.own[class].insert(k, next.names.len());
                        next.names.push(NAMES[below(NAMES.len())]);
                    }
                    4 if next.own[class].len() > 1 => {
                        next.own[class].remove(k);
                    }
                    _ => {
                        let other = below(next.own[1 - class].len());
                        next.own[class][k] = next.own[1 - class][other];
                        next.own[1 - class][other] = id;
                    }
                }
            }
            if let Some(step) = next.step_from(self) {
                return (next, step);
            }
        }
    }

    /// The change from `was` to this, `None` where the layouts can't say it: a name twice in one,
    /// or two variables that only the name could tell apart, which makes them one; and where it is refused, since
    /// a variable takes the name of another one that goes unsaid.
    fn step_from(&self, was: &Known) -> Option<Step> {
        let renamed = |id: usize| {
            was.names
                .get(id)
                .is_some_and(|name| *name != self.names[id])
        };
        let mut step = Step::default();
        for class in 0..2 {
            let own = self.own[class].iter().map(|id| self.names[*id].to_string());
            step.own.push((CLASSES[class], own.collect()));
            for &id in self.own[class].iter().filter(|id| renamed(**id)) {
                // A change of this test states a name for one class.
                if !was.own[class].contains(&id) {
                    return None;
                }
                let mut others = was.own[class].iter().filter(|&&other| !renamed(other));
                if others.any(|&other| was.names[other] == self.names[id]) {
                    return None;
                }
                step = step.renaming(CLASSES[class], was.names[id], self.names[id]);
            }
            let (old, new) = (was.layout(class), self.layout(class));
            let stated = |id: usize| renamed(id) && old.contains(&id) && new.contains(&id);
            let twice = (1..new.len()).any(|k| {
                let same = |id: &usize| self.names[*id] == self.names[new[k]];
                new[..k].iter().any(same)
            });
            let mixed_up = old.iter().any(|&o| {
                let same = |&n: &usize| n != o && self.names[n] == was.names[o];
                let mut others = new.iter().copied().filter(same);
                others.any(|n| !stated(o) && !stated(n))
            });
            if twice || mixed_up {
                return None;
            }
        }
        Some(step)
    }
}

/// Code of every age and two receivers, one of each class, through random changes that use names
/// again: each access reaches the variable that it reached when it was compiled, or signals once the
/// receiver has lost that one, and nothing else in the instances changes.
#[test]
fn old_code_reaches_its_own_variables_whatever_they_are_called() {
    let lives = |first: u64| (first..60).step_by(4).map(a_random_life_of_two_instances);
    let namesakes: usize = std::thread::scope(|scope| {
        let threads = [0, 1, 2, 3].map(|first| scope.spawn(move || lives(first).sum::<usize>()));
        threads.into_iter().map(|t| t.join().unwrap()).sum()
    });
    assert!(namesakes > 200, "{namesakes}");
}

/// Answers how many accesses went to a variable that was gone while another one had its name.
fn a_random_life_of_two_instances(seed: u64) -> usize {
    const CHANGES: usize = 5;
    let mut rng = Xorshift64Star::new(7919 * (seed + 1));
    let mut known = Known {
        own: [(0..5).collect(), (5..8).collect()],
        names: vec!["a", "b", "c", "d", "e", "f", "g", "spare"],
    };
    // By the receiver's class and the variable: what it holds.
    let mut contents: [HashMap<usize, String>; 2] = [0, 1].map(|class| {
        let layout = known.layout(class).into_iter();
        let fill = |id: usize| (id < 7).then(|| (id, (id + 1).to_string()));
        layout.filter_map(fill).collect()
    });
    // By the code that the program keeps: its receiver's class and the variables that it uses, each
    // with the name that stands in the source; `None` for one that the receiver has lost, also where
    // its class gets it back from the class below.
    let uses = |known: &Known, class: usize| -> Vec<(&str, Option<usize>)> {
        let layout = known.layout(class).into_iter();
        layout.map(|id| (known.names[id], Some(id))).collect()
    };
    let mut kept = vec![(0, uses(&known, 0)), (1, uses(&known, 0))];
    let mut namesakes = 0;
    let code_of = |known: &Known, class: usize| {
        let layout = known.layout(class).into_iter();
        let names: Vec<&str> = layout.map(|id| known.names[id]).collect();
        let blocks = |block: &dyn Fn(&str) -> String| -> String {
            names.iter().map(|name| block(name)).collect()
        };
        format!(
            "kept add: (Compiler evaluate: '{{ {{ {} }}. {{ {} }} }}' for: (both at: {})). ",
            blocks(&|name| format!("[ {name} ]. ")),
            blocks(&|name| format!("[ :new | {name} := new ]. ")),
            class + 1
        )
    };
    let mut program = String::from(
        "| both kept out try var n | both := { Renumbered new. RenumberedBelow new }. both do: [ :each | \
         each fill ]. kept := (both collect: [ :each | each readersAndWriters ]) asOrderedCollection. \
         n := 100. out := OrderedCollection new. try := [ :block | block on: FieldRemoved do: [ :x | x \
         return: #gone ] ]. ",
    );
    let mut expected: Vec<String> = Vec::new();
    let mut steps = Vec::new();
    let mut n = 100;
    for change in 0..CHANGES {
        for class in 0..2 {
            program.push_str(&code_of(&known, class));
            kept.push((class, uses(&known, class)));
        }
        let (next, step) = known.changed(&mut rng);
        known = next;
        steps.push(step);
        for (class, contents) in contents.iter_mut().enumerate() {
            let layout = known.layout(class);
            contents.retain(|id, _| layout.contains(id));
            for id in layout {
                contents.entry(id).or_insert_with(|| "nil".into());
            }
        }
        // All old code reads, then all stores, then the instances are looked at from outside.
        program.push_str(&format!(
            "Renumbered change: {change}. kept do: [ :each | (each at: 1) do: [ :read | out add: (try \
             value: read) ] ]. kept do: [ :each | (each at: 2) do: [ :write | n := n + 1. try value: [ \
             write value: n ] ] ]. both with: #({} {}) do: [ :each :size | 1 to: size do: [ :k | out add: \
             (each instVarAt: k) ] ]. ",
            known.layout(0).len(),
            known.layout(1).len()
        ));
        for (class, vars) in &mut kept {
            let layout = known.layout(*class);
            for (name, var) in vars {
                *var = var.filter(|id| layout.contains(id));
                expected.push(var.map_or("#gone".into(), |id| contents[*class][&id].clone()));
                let another = layout.iter().any(|id| known.names[*id] == *name);
                namesakes += usize::from(var.is_none() && another);
            }
        }
        for (class, vars) in &kept {
            for (_, var) in vars {
                n += 1;
                if let Some(id) = var {
                    contents[*class].insert(*id, n.to_string());
                }
            }
        }
        for (class, contents) in contents.iter().enumerate() {
            let layout = known.layout(class).into_iter();
            expected.extend(layout.map(|id| contents[&id].clone()));
        }
    }
    program.push_str("out asArray");
    let setting = everywhere()[seed as usize % 5];
    let (answer, done) = open(setting).eval(&program, steps.clone(), None);
    assert_eq!(done.len(), CHANGES, "seed {seed}: {answer}");
    let expected = format!("#({})", expected.join(" "));
    assert_eq!(answer, expected, "seed {seed}, {setting:?}: {steps:?}");
    namesakes
}

/// The slot that the heap reads a frame's new bytecodes from (`mt_heap::open_plan`) is the one that
/// methods and blocks have them in.
#[test]
fn the_heap_and_the_bytecodes_agree_on_their_slot() {
    use mt_bytecode::layout::{block, method};
    use mt_core::reshape::ReshapePlan;

    let session = open(REFERENCE);
    let heap = &session.heap;
    let plan = ReshapePlan::new(Vec::new(), heap.classes().len(), 0).unwrap();
    let _open = mt_heap::open_plan::open(heap.shared(), &plan);
    let mut seen = [0; 2];
    for (_, record) in heap.classes().iter() {
        let dictionary =
            mt_heap::method_dictionary::MethodDictionary::of_class(heap, record.class_object);
        for (_, code) in dictionary
            .unwrap()
            .into_iter()
            .flat_map(|d| d.entries(heap))
        {
            assert_eq!(
                mt_heap::open_plan::bytecodes(code),
                Some(heap.slot(code, method::BYTECODES))
            );
            seen[0] += 1;
            for literal in (method::LITERALS_START..heap.len(code)).map(|k| heap.slot(code, k)) {
                if session.interp.is_runtime_block(heap, literal) {
                    let bytecodes = mt_heap::open_plan::bytecodes(literal);
                    assert_eq!(bytecodes, Some(heap.slot(literal, block::BYTECODES)));
                    seen[1] += 1;
                }
            }
        }
    }
    assert!(seen[0] > 10_000 && seen[1] > 10_000, "{seen:?}");
}

/// §28.3: what the event has prepared may be out of date when its stop comes. Another worker's change
/// is made here between the two, in place of a race (`before_code_stops`). Either the event does what
/// it would have done had it begun later, or it is refused with nothing changed.
#[test]
fn what_another_worker_changes_while_the_event_waits_is_seen_in_its_stop() {
    use mt_core::ClassIndex;
    use mt_core::layout::class_object::{CLASS_VARIABLES, METHOD_DICTIONARY, SUPERCLASS};
    use mt_interp::primitives::before_code_stops;
    type Other = fn(&mut Interpreter, &mut Heap, [ClassIndex; 2]);
    // What the program sees: the answer; of EventChanged how many variables it has, whether the class
    // variable and the method are there and what its instance holds; the same of EventBeside.
    let program = "| instances answer |
        instances := { EventChanged new. EventBeside new }.
        answer := [ Behavior privateReshape: {
            #layoutEpoch -> RuntimeDiagnostics layoutEpoch.
            #classes -> { { EventChanged. #(#beta) } }.
            #methods -> { { EventChanged. (MethodCompiler modelFor: 'seven ^ 7' in: EventChanged). nil. nil } }.
            #update -> { { EventChanged. { #classVars -> #(#Added) } } } }.
            #done ] on: Error do: [ :e | e return: e class name asSymbol ].
        { answer. EventChanged instSize. EventChanged classVariableNames includes: #Added.
        EventChanged includesSelector: #seven. EventBeside instSize.
        instances collect: [ :each | each class instSize = 0 ifTrue: [ #none ] ifFalse: [ each instVarAt: 1 ] ] }";
    let done = "#(#done 1 true true 0 #(nil #none))";
    let refused = "#(#CodeChangeConflict 0 false false 0 #(#none #none))";
    let cases: [(&str, Other, usize, &str); 6] = [
        ("nothing", |_, _, _| {}, 1, done),
        // That alone is no reason to begin anew.
        ("a method", |interp, _, _| interp.bump_code_epoch(), 1, done),
        (
            "the class's dictionary",
            |interp, heap, [changed, _]| {
                let class = heap.classes().get(changed).unwrap().class_object;
                heap.set_slot(class, METHOD_DICTIONARY, interp.nil());
                interp.bump_code_epoch();
            },
            2,
            done,
        ),
        (
            "a class below",
            |interp, heap, [changed, beside]| {
                let mut record = heap.classes().get(beside).unwrap();
                let above = heap.classes().get(changed).unwrap().class_object;
                record.superclass = Some(changed);
                heap.set_slot(record.class_object, SUPERCLASS, above);
                heap.classes_mut().set(beside, record).unwrap();
                interp.bump_code_epoch();
            },
            2,
            "#(#done 1 true true 1 #(nil nil))",
        ),
        (
            "a layout",
            |interp, _, _| by_hand::move_layout_epoch(interp),
            1,
            refused,
        ),
        (
            // Any longer Array will do: the event compares how many there are.
            "a class variable",
            |interp, heap, [changed, _]| {
                let objects = heap.classes().iter().map(|(_, record)| record.class_object);
                let objects: Vec<Oop> = objects.filter(|object| object.is_reference()).collect();
                let variables = objects
                    .iter()
                    .map(|object| heap.slot(*object, CLASS_VARIABLES));
                let some = variables
                    .filter(|array| array.is_reference() && *array != interp.nil())
                    .find(|array| heap.len(*array) > 0)
                    .expect("a class with a class variable");
                let class = heap.classes().get(changed).unwrap().class_object;
                heap.set_slot(class, CLASS_VARIABLES, some);
                interp.bump_code_epoch();
            },
            1,
            refused,
        ),
    ];
    for (what, other, stops, expected) in cases {
        let mut session = open(REFERENCE);
        session.interp.set_load_step(true);
        let classes = ["EventChanged", "EventBeside"].map(|name| {
            let class = session.interp.global(&session.heap, name).expect(name);
            let mut all = session.heap.classes().iter();
            all.find(|(_, record)| record.class_object == class)
                .unwrap()
                .0
        });
        let counted = std::rc::Rc::new(std::cell::Cell::new(0));
        let count = counted.clone();
        before_code_stops(Some(Box::new(move |interp, heap, _| {
            count.set(count.get() + 1);
            if count.get() == 1 {
                other(interp, heap, classes);
            }
        })));
        let (answer, _) = session.eval(program, Vec::new(), None);
        before_code_stops(None);
        assert_eq!(answer, expected, "{what}");
        assert_eq!(counted.get(), stops, "{what}");
    }
}

/// Runs `program` in a session of its own, with `other` in place of another worker's doings before the
/// world stop number `at` of its changes: the answer, and how many stops there were.
fn beside(
    at: usize,
    program: &str,
    mut other: impl FnMut(&mut Interpreter, &mut Heap, &mut Process, &Values) + 'static,
) -> (String, usize) {
    use mt_interp::primitives::before_code_stops;
    let mut session = open(REFERENCE);
    session.interp.set_load_step(true);
    let values = Arc::clone(&session.values);
    let counted = std::rc::Rc::new(std::cell::Cell::new(0));
    let count = counted.clone();
    before_code_stops(Some(Box::new(move |interp, heap, process| {
        count.set(count.get() + 1);
        if count.get() == at {
            other(interp, heap, process, &values);
        }
    })));
    let program = format!(
        "| change |
        change := [ :names :methods | [ Behavior privateReshape: {{
            #layoutEpoch -> RuntimeDiagnostics layoutEpoch.
            #renamed -> #().
            #classes -> {{ {{ EventChanged. names }} }}.
            #methods -> methods }}.
            #done ] on: Error do: [ :e | e return: e class name asSymbol ] ].
        {program}"
    );
    let (answer, _) = session.eval(&program, Vec::new(), None);
    before_code_stops(None);
    (answer, counted.get())
}

/// `by_hand::change` of EventChanged alone.
fn change_event_class(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    names: &[&str],
) -> Result<Changed, String> {
    let class = by_hand::layout(heap, "EventChanged").0;
    let names = names.iter().map(|name| name.to_string()).collect();
    by_hand::change(interp, heap, process, vec![(class, names)], Vec::new())
        .expect("no error of the interpreter")
}

/// §28.3: a change holds its methods, compiled for the layout after it, while it waits for its stop. The
/// event of another worker, which comes first, doesn't take them for code of the class: one of them has a
/// number that no variable of the class has, which ended the program, the other one of another variable.
#[test]
fn what_a_waiting_change_brings_is_nobodys_code_to_another() {
    let program = "[ :first :third | | both |
        change value: #(#a #b #c) value: #().
        both := { first value. third value }.
        change value: #(#x #y) value: #().
        { change value: #(#a #b #c) value: both. EventChanged instSize.
        EventChanged includesSelector: #b } ]
            value: [ { EventChanged. (MethodCompiler modelFor: 'b ^ b' in: EventChanged). nil. nil } ]
            value: [ { EventChanged. (MethodCompiler modelFor: 'c ^ [ c ]' in: EventChanged). nil. nil } ]";
    let (answer, stops) = beside(3, program, |interp, heap, process, _| {
        let done = change_event_class(interp, heap, process, &["z", "x", "y"]).unwrap();
        assert_eq!((done.code, done.elsewhere, done.renumbered), (0, 0, 0));
    });
    assert_eq!((&*answer, stops), ("#(#CodeChangeConflict 3 false)", 3));
}

/// §28.3: a method that no dictionary has is found in the stop, and the event prepares it for the next
/// one. Where another comes up in between, the next stop finds both, and the one after it changes the
/// class. The two were missing by turns, for ever.
#[test]
fn code_that_comes_up_between_two_stops_is_found_beside_what_was_found_before() {
    struct Both<'a>(&'a mut Interpreter, &'a mut Process);
    impl mt_heap::Roots for Both<'_> {
        fn trace(&mut self, visit: mt_heap::Visit, visitor: &mut dyn FnMut(&mut Oop)) {
            self.0.trace(visit, visitor);
            self.1.trace(visit, visitor);
        }
    }
    let program = "[ :object :kept | | done |
        done := change value: #(#z #a) value: #().
        EventChanged addSelector: #a withMethod: kept value.
        { done. EventChanged instSize. object value a } ]
            valueWithArguments: ([ | object kept |
                change value: #(#a) value: #().
                object := EventChanged new instVarAt: 1 put: 7; yourself.
                kept := MethodCompiler compile: 'a ^ a' in: EventChanged.
                { [ object ]. [ kept ] } ] value)";
    let (answer, stops) = beside(3, program, |interp, heap, process, values| {
        let class = by_hand::layout(heap, "EventChanged").0;
        let class = heap.classes().get(class).unwrap().class_object;
        let source = "between ^ [ a ]";
        let mut roots = Both(interp, process);
        compile_method_into_image(
            heap,
            &mut roots,
            values,
            source,
            class,
            None,
            &effects(),
            true,
        )
        .expect("it compiles");
    });
    // One for the first change, three for the second, one for the method.
    assert_eq!((&*answer, stops), ("#(#done 2 7)", 5));
}

/// Code whose numbers are not those of its class's layout is known to come into being nowhere. Where
/// there is some, a change is refused and says which method it is, and the program goes on.
#[test]
fn code_that_does_not_fit_its_class_refuses_the_change() {
    use mt_bytecode::layout::method;
    use mt_heap::method_dictionary::MethodDictionary;
    fn installed(heap: &Heap, class: &str, selector: &str) -> Oop {
        let class = by_hand::layout(heap, class).0;
        let class = heap.classes().get(class).unwrap().class_object;
        let dictionary = MethodDictionary::of_class(heap, class).ok().flatten();
        let dictionary = dictionary.expect("a dictionary");
        let mut entries = dictionary.entries(heap);
        let named = entries.find(|(name, _)| heap.bytes(*name) == selector.as_bytes());
        named.expect("the method").1
    }
    let program = "change value: #(#a) value: #().
        [ :object |
            EventChanged addSelector: #a withMethod: (MethodCompiler compile: 'a ^ a' in: EventChanged).
            { change value: #(#x #a) value: #(). EventChanged instSize. object a } ]
                value: (EventChanged new instVarAt: 1 put: 7; yourself)";
    let (answer, stops) = beside(3, program, |interp, heap, process, _| {
        let set = |heap: &mut Heap, code: Oop| {
            let changed = installed(heap, "EventChanged", "a");
            heap.set_slot(changed, method::BYTECODES, code);
        };
        let high = installed(heap, "RenumberedWide", "high");
        let foreign = heap.slot(high, method::BYTECODES);
        set(heap, foreign);
        let refusal = change_event_class(interp, heap, process, &["z", "a"]).unwrap_err();
        let expected = "the compiled code of EventChanged>>a doesn't fit the variables that its class has: save this method again";
        assert!(refusal.contains(expected), "{refusal}");
        assert_eq!(by_hand::layout(heap, "EventChanged").2.len(), 1);
        let low = installed(heap, "Renumbered", "a");
        let own = heap.slot(low, method::BYTECODES);
        set(heap, own);
    });
    assert_eq!((&*answer, stops), ("#(#done 2 7)", 3));
}

/// §28.3: what a stop has found is there for the turn after the next one too, whatever a collection moves in
/// between. Here the second turn has a plan that moves no number, and the third one finds a method by the
/// reference that the first stop gave it.
#[test]
fn code_found_by_one_stop_is_still_there_two_turns_later() {
    use mt_interp::primitives::before_code_stops;
    use std::cell::Cell;
    use std::rc::Rc;
    let program = "[ :object :kept |
        change value: #(#a #b) value: #().
        EventChanged addSelector: #a withMethod: kept value.
        { EventChanged instSize. object value a } ]
            valueWithArguments: ([ | object kept |
                change value: #(#a) value: #().
                object := EventChanged new instVarAt: 1 put: 7; yourself.
                kept := MethodCompiler compile: 'a ^ a' in: EventChanged.
                { [ object ]. [ kept ] } ] value)";
    let (answer, _) = beside(2, program, |interp, heap, process, _| {
        let (plans, stops) = (Cell::new(0), Rc::new(Cell::new(0)));
        // Another worker saves a method while the second turn waits for its stop.
        let counted = Rc::clone(&stops);
        before_code_stops(Some(Box::new(move |interp, _, _| {
            counted.set(counted.get() + 1);
            if counted.get() == 2 {
                interp.bump_code_epoch();
            }
        })));
        let class = by_hand::layout(heap, "EventChanged").0;
        let own = vec![(class, vec!["z".to_string(), "a".to_string()])];
        let second = || plans.replace(plans.get() + 1) == 1;
        heap.set_gc_stress_every(1);
        let done = by_hand::change_with_pauses(interp, heap, process, own, Vec::new(), &second);
        heap.set_gc_stress_every(0);
        let done = done.expect("no error").expect("a change");
        assert_eq!((stops.get(), done.elsewhere, done.renumbered), (3, 1, 1));
    });
    // The change of the program is out of date by then.
    assert_eq!(answer, "#(2 7)");
}
