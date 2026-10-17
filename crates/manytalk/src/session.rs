//! A heap with a configured interpreter, scheduler and ledger: what `build` (the boot phase),
//! `run`, `test` and `serve` share. The session is a thin driver over
//! [`mt_interp::Executor`] (ADR-011 A.1): every process a command creates is admitted into the
//! scheduler with a ledger record, and the executor loop runs it — with every other live
//! process interleaved — until it settles.
//!
//! # The boot phase (ADR-009)
//!
//! The image builder cannot run Smalltalk, so the instances it binds to the packages'
//! `#globals` (`Processor`, `Smalltalk`, `Transcript`) have every instance variable `nil`
//! after lowering. `manytalk build` therefore starts the interpreter on the fresh heap and
//! sends `Smalltalk bootstrap` ([`Session::boot`]) from an `Interpreter::new_shared_process`,
//! whose allocations carry `IMAGE_SHARED_TAG` and are readable by every later process; the
//! corpus method initialises the globals and the classes and checks the image. `run` and
//! `test` initialise nothing: they warn when an image is pre-boot
//! (`image_flags::IMAGE_FLAG_BOOTED` unset).
//!
//! # Results are inspected inside their process
//!
//! Objects a process allocates belong to its region; another process has no authority to read
//! them. A result is therefore printed by re-arming the same process with
//! `Interpreter::start_send` (`printString`) and re-admitting it under its pid
//! ([`Session::send`]), never from a second process.
//!
//! # Reference mode (ADR-011 A.1)
//!
//! The scheduler runs in `Mode::Reference { seed }` (`--seed N`, default 1): the quantum, the
//! band, the wake order and the yield at an unscripted checkpoint are drawn from the seed, so
//! a run replays from it; `--band-weights`, `--ledger-children` and `--ledger-endpoints`
//! configure the scheduler and the ledger ([`RuntimeOptions`]).

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use mt_boot::{
    BootOptions, ImageView, LiveError, OpenedImage, compile_doit_into_image, image_flags,
    open_image, plan_corpus,
};
use mt_bytecode::EffectCategory;
use mt_core::layout::special_objects;
use mt_core::{Format, Oop, Pid};
use mt_heap::Heap;
use mt_interp::{Executor, Interpreter, PrimitiveRegistry, Run, Step, VmError};
use mt_ledger::{Capacities, Ledger};
use mt_process::Process;
use mt_sched::{DEFAULT_QUANTUM, DEFAULT_WEIGHTS, Mode, Scheduler};
use mt_values::Values;

use crate::host::{CliHost, HostSettings, ReportSink};
use crate::services::{BigIntegerAdapter, ValuesAdapter};

/// The image `run` and `test` use when none is given; built from `corpus/` when it does not
/// exist.
pub const DEFAULT_IMAGE: &str = "build/kernel.mtimage";

/// The corpus the default image is built from.
pub const DEFAULT_CORPUS: &str = "corpus";

/// Interpreter steps one run may take before it is declared an endless loop.
pub const STEP_BUDGET: u64 = 200_000_000;

/// The seed of reference mode without `--seed`.
pub const DEFAULT_SEED: u64 = 1;

/// What the runtime flags configure (`docs/development.md`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RuntimeOptions {
    /// `--seed N`: the seed of every scheduling decision.
    pub seed: u64,
    /// `--seeds A..B`: run each selected test once per seed (`manytalk test`).
    pub seeds: Option<(u64, u64)>,
    /// `--timeout SECONDS`: the wall-clock limit of one test. `None` (the reference-mode
    /// default) means no limit: a parked test is a structural deadlock and a runaway one exhausts
    /// the step budget; the parallel executor of slice 2 defaults to 10 s (ADR-011 A.1).
    pub timeout: Option<Duration>,
    /// `--band-weights a,b,c`: weighted round-robin weights of the three bands.
    pub band_weights: [u32; 3],
    /// `--ledger-children N`, `--ledger-endpoints N`.
    pub capacities: Capacities,
    /// The largest quantum reference mode draws.
    pub quantum: u32,
}

impl Default for RuntimeOptions {
    fn default() -> Self {
        RuntimeOptions {
            seed: DEFAULT_SEED,
            seeds: None,
            timeout: None,
            band_weights: DEFAULT_WEIGHTS,
            capacities: Capacities::default(),
            quantum: DEFAULT_QUANTUM,
        }
    }
}

impl RuntimeOptions {
    /// The seeds a `test` run covers: `--seeds A..B`, or the single `--seed`.
    pub fn seed_range(&self) -> std::ops::RangeInclusive<u64> {
        match self.seeds {
            Some((a, b)) => a..=b,
            None => self.seed..=self.seed,
        }
    }
}

/// The primitive registry of this binary (ADR-011 C.4): the interpreter's kernel table first,
/// then the facilities' table (`mt-facilities`: shared storage, transfer units, boundary
/// assessment, failure publication).
pub fn primitive_registry() -> PrimitiveRegistry {
    PrimitiveRegistry::with(&[mt_interp::primitives::PRIMITIVES, mt_facilities::PRIMITIVES])
}

/// The primitive table of this binary as the planner and compiler want it.
pub fn primitive_effects() -> BTreeMap<String, EffectCategory> {
    primitive_registry()
        .table()
        .into_iter()
        .map(|(name, effect)| (name.to_string(), effect))
        .collect()
}

/// How a run ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The interpreter's own outcome (`Done`, `Terminated`, `Error`).
    Step(Step),
    /// The step budget ran out.
    Looped,
    /// Nothing can run and the process is parked (ADR-011 A.1); the report.
    Deadlock(String),
    /// The wall-clock limit passed.
    Timeout,
}

impl From<Run> for Outcome {
    fn from(run: Run) -> Outcome {
        match run {
            Run::Done(v) => Outcome::Step(Step::Done(v)),
            Run::Terminated(t) => Outcome::Step(Step::Terminated(t)),
            Run::Error(e) => Outcome::Step(Step::Error(e)),
            Run::Deadlock(report) => Outcome::Deadlock(report),
            Run::Looped => Outcome::Looped,
            Run::Timeout => Outcome::Timeout,
            Run::Missing => Outcome::Step(Step::Error(VmError::NotRunnable)),
        }
    }
}

/// Resolves the image path: the given one (which must exist) or the default, built from the
/// corpus when missing.
pub fn ensure_image(image: Option<&Path>, command: &str) -> Result<PathBuf, String> {
    let path = image.map_or_else(|| PathBuf::from(DEFAULT_IMAGE), Path::to_path_buf);
    if path.is_file() {
        return Ok(path);
    }
    if image.is_some() {
        return Err(format!("{} does not exist", path.display()));
    }
    eprintln!(
        "manytalk {command}: {} does not exist; building it from {}/",
        path.display(),
        DEFAULT_CORPUS
    );
    let options = BootOptions {
        primitive_effects: primitive_effects(),
        ..BootOptions::default()
    };
    let plan = plan_corpus(Path::new(DEFAULT_CORPUS), &options).map_err(|e| e.to_string())?;
    if !plan.is_ok() {
        for error in &plan.errors {
            eprintln!("{error}");
        }
        return Err("the corpus does not compile; no image built".to_string());
    }
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
    }
    crate::build::build(&plan, &options, true, &path)?;
    eprintln!(
        "manytalk {command}: built {} from {}/",
        path.display(),
        DEFAULT_CORPUS
    );
    Ok(path)
}

/// A heap with its interpreter, value semantics, host, scheduler and ledger.
pub struct Session {
    /// The heap.
    pub heap: Heap,
    /// The interpreter (adapters and host installed).
    pub interp: Interpreter,
    /// The scheduler every process of this session runs under (the interpreter shares it, as
    /// it shares the admission ledger, `Interpreter::ledger`).
    pub sched: Arc<Scheduler>,
    /// The image's value-semantics state, shared with the adapters and the host.
    pub values: Rc<RefCell<Values>>,
    /// Unhandled-exception reports and the transcript buffer.
    pub reports: Rc<ReportSink>,
    /// Host policy the command may adjust: transcript retention, file access.
    pub settings: Rc<HostSettings>,
    /// This binary's primitive table.
    pub effects: BTreeMap<String, EffectCategory>,
    /// Whether the heap is post-boot (`image_flags::IMAGE_FLAG_BOOTED`).
    pub booted: bool,
    /// The runtime options the session was created with.
    pub options: RuntimeOptions,
}

impl Session {
    /// Wires an interpreter over `heap` with the default runtime options; `echo` copies the
    /// transcript to standard output as it is written.
    pub fn over(heap: Heap, values: Values, echo: bool, booted: bool) -> Session {
        Session::over_with(heap, values, echo, booted, &RuntimeOptions::default())
    }

    /// Wires an interpreter, a reference-mode scheduler and a ledger over `heap`.
    pub fn over_with(
        heap: Heap,
        values: Values,
        echo: bool,
        booted: bool,
        options: &RuntimeOptions,
    ) -> Session {
        let values = Rc::new(RefCell::new(values));
        let effects = primitive_effects();
        let reports = Rc::new(ReportSink::default());
        let settings = Rc::new(HostSettings::default());
        let sched = Arc::new(
            Scheduler::new(Mode::Reference { seed: options.seed })
                .with_weights(options.band_weights)
                .with_quantum(options.quantum),
        );
        let ledger = Arc::new(Ledger::new(options.capacities));
        let mut interp = Interpreter::new(&heap);
        interp.set_registry(primitive_registry());
        mt_facilities::install(&mut interp);
        interp.set_scheduler(Arc::clone(&sched));
        interp.set_ledger(Arc::clone(&ledger));
        interp.set_value_semantics(Box::new(ValuesAdapter(values.clone())));
        interp.set_big_integers(Box::new(BigIntegerAdapter(values.clone())));
        interp.set_host(Box::new(CliHost::new(
            values.clone(),
            effects.clone(),
            echo,
            reports.clone(),
            settings.clone(),
            Arc::clone(&sched),
        )));
        Session {
            heap,
            interp,
            sched,
            values,
            reports,
            settings,
            effects,
            booted,
            options: options.clone(),
        }
    }

    /// Opens `image` and wires the interpreter with `options`.
    pub fn open_with(
        image: &Path,
        echo: bool,
        options: &RuntimeOptions,
    ) -> Result<Session, String> {
        let opened = open_image(image).map_err(|e| format!("{}: {e}", image.display()))?;
        let OpenedImage {
            heap, values, meta, ..
        } = opened;
        Ok(Session::over_with(
            heap,
            values,
            echo,
            image_flags::booted(meta.flags),
            options,
        ))
    }

    /// Warns on standard error when the heap is pre-boot: global services are then
    /// uninitialised (`run`/`test` never initialise anything, ADR-009).
    pub fn warn_if_pre_boot(&self, command: &str) {
        if !self.booted {
            eprintln!(
                "manytalk {command}: warning: the image is pre-boot (built without the boot phase); global services such as Transcript are uninitialised"
            );
        }
    }

    /// The executor over this session's interpreter and heap.
    pub fn executor(&mut self) -> Executor<'_> {
        Executor::new(&mut self.interp, &mut self.heap)
    }

    /// Admits a process (its entry activation pushed) into the scheduler; answers its pid.
    pub fn admit(&mut self, process: Process) -> Result<Pid, VmError> {
        self.executor().admit(process)
    }

    /// A process running `method` (a compiled doit taking no arguments) on `nil`, admitted.
    pub fn spawn_eval(&mut self, method: Oop) -> Result<Pid, VmError> {
        let nil = self.interp.nil();
        let process = self.interp.spawn(&mut self.heap, nil, method, &[])?;
        self.admit(process)
    }

    /// A process sending `selector` (a Symbol) with `args` to `receiver`, admitted.
    pub fn spawn_send(
        &mut self,
        receiver: Oop,
        selector: Oop,
        args: &[Oop],
    ) -> Result<Pid, VmError> {
        let process = self
            .interp
            .spawn_send(&mut self.heap, receiver, selector, args)?;
        self.admit(process)
    }

    /// Runs the executor until `pid` settles, the budget is spent, the deadline passes or
    /// nothing can run.
    pub fn run(&mut self, pid: Pid, budget: Option<u64>, deadline: Option<Instant>) -> Outcome {
        self.executor().run_until(pid, budget, deadline).into()
    }

    /// Runs `pid` with the step budget and no wall-clock limit.
    pub fn run_bounded(&mut self, pid: Pid) -> Outcome {
        self.run(pid, Some(STEP_BUDGET), None)
    }

    /// Re-arms the settled process `pid` with the send of `selector` (by name) to `receiver`,
    /// re-admits it and runs it with the step budget.
    pub fn send(
        &mut self,
        pid: Pid,
        receiver: Oop,
        selector: &str,
        args: &[Oop],
    ) -> Result<Outcome, VmError> {
        self.send_with(pid, receiver, selector, args, Some(STEP_BUDGET), None)
    }

    /// [`send`](Self::send) with an explicit budget and deadline.
    pub fn send_with(
        &mut self,
        pid: Pid,
        receiver: Oop,
        selector: &str,
        args: &[Oop],
        budget: Option<u64>,
        deadline: Option<Instant>,
    ) -> Result<Outcome, VmError> {
        let Some(selector) = self.symbol(selector) else {
            return Err(VmError::MissingSelector("selector"));
        };
        let Some(mut process) = self.sched.take_terminal(pid) else {
            return Err(VmError::NotRunnable);
        };
        self.interp
            .start_send(&mut self.heap, &mut process, receiver, selector, args)?;
        self.executor().readmit(process)?;
        Ok(self.run(pid, budget, deadline))
    }

    /// The in-image boot phase of `manytalk build` (ADR-009): sends `Smalltalk bootstrap` from
    /// a shared-region process and runs it to completion under the executor; the process is
    /// dropped with the session afterwards so that nothing of it survives in the image. An
    /// unhandled exception, a fatal interpreter error or an exhausted step budget fails the
    /// build with the report.
    pub fn boot(&mut self) -> Result<(), String> {
        let smalltalk = self
            .heap
            .slot(self.heap.image_root(), special_objects::SMALLTALK);
        if !smalltalk.is_reference() || smalltalk == self.interp.nil() {
            return Err("the image binds no Smalltalk (SystemDictionary) instance".to_string());
        }
        let Some(selector) = self.symbol("bootstrap") else {
            return Err("the corpus defines no SystemDictionary>>bootstrap".to_string());
        };
        let mut process = self
            .interp
            .new_shared_process(&mut self.heap)
            .map_err(|e| format!("cannot create the boot process: {e}"))?;
        self.interp
            .start_send(&mut self.heap, &mut process, smalltalk, selector, &[])
            .map_err(|e| format!("cannot start Smalltalk bootstrap: {e}"))?;
        let pid = self
            .admit(process)
            .map_err(|e| format!("cannot admit the boot process: {e}"))?;
        match self.run_bounded(pid) {
            Outcome::Step(Step::Done(_)) => {
                self.booted = true;
                Ok(())
            }
            Outcome::Step(Step::Terminated(mt_process::Termination::Unhandled(exception))) => {
                let report = self
                    .reports
                    .last
                    .borrow()
                    .clone()
                    .unwrap_or_else(|| self.describe_exception(pid, exception));
                Err(format!("Smalltalk bootstrap failed: {report}"))
            }
            Outcome::Step(Step::Terminated(mt_process::Termination::Cancelled)) => {
                Err("Smalltalk bootstrap was cancelled".to_string())
            }
            Outcome::Step(Step::Error(error)) => Err(format!(
                "Smalltalk bootstrap: fatal interpreter error: {error}"
            )),
            Outcome::Looped => Err("Smalltalk bootstrap exhausted the step budget".to_string()),
            Outcome::Deadlock(report) => Err(format!("Smalltalk bootstrap: {report}")),
            Outcome::Timeout => Err("Smalltalk bootstrap timed out".to_string()),
            Outcome::Step(Step::Continue | Step::Yield | Step::Parked(_)) => {
                unreachable!("the executor runs through these")
            }
        }
    }

    /// The interned Symbol spelled `name`, if the image has it.
    pub fn symbol(&self, name: &str) -> Option<Oop> {
        ImageView::new(&self.heap).ok()?.find_symbol(name)
    }

    /// Compiles `source` as a doit on `nil` into the image.
    pub fn compile(&mut self, source: &str) -> Result<Oop, LiveError> {
        let nil = self.interp.nil();
        compile_doit_into_image(
            &mut self.heap,
            &mut self.interp,
            &self.values,
            source,
            nil,
            None,
            &self.effects,
            true,
        )
    }

    /// `value printString`, sent inside the settled process `pid` (the process that produced
    /// `value`); a class-based description when that fails (with a note on standard error
    /// saying why).
    pub fn print_string(&mut self, pid: Pid, value: Oop) -> String {
        self.reports.quiet.set(true);
        *self.reports.last.borrow_mut() = None;
        let printed = match self.send(pid, value, "printString", &[]) {
            Ok(Outcome::Step(Step::Done(text)))
                if text.is_reference() && self.heap.format(text) == Format::Bytes =>
            {
                Some(String::from_utf8_lossy(self.heap.bytes(text)).into_owned())
            }
            _ => None,
        };
        self.reports.quiet.set(false);
        printed.unwrap_or_else(|| {
            if let Some(report) = self.reports.last.borrow().as_deref() {
                let first = report.lines().next().unwrap_or(report);
                eprintln!("manytalk: printString failed ({first}); showing the class instead");
            }
            self.describe(value)
        })
    }

    /// `Interpreter::describe_exception` for the settled process `pid`.
    pub fn describe_exception(&self, pid: Pid, exception: Oop) -> String {
        let interp = &self.interp;
        let heap = &self.heap;
        self.sched
            .with_process(pid, |process| {
                interp.describe_exception(heap, process, exception)
            })
            .unwrap_or_else(|| {
                format!(
                    "Unhandled {}",
                    self.interp.class_name_of(&self.heap, exception)
                )
            })
    }

    /// Restarts the scheduler's decision stream from `seed` (`--seeds A..B`).
    pub fn reseed(&self, seed: u64) {
        self.sched.reseed(seed);
    }

    /// A description that needs no Smalltalk code.
    pub fn describe(&self, value: Oop) -> String {
        if let Some(n) = value.small_integer_value() {
            return n.to_string();
        }
        if let Some(c) = value.character_value().and_then(char::from_u32) {
            return format!("${c}");
        }
        if value == self.interp.nil() {
            return "nil".to_string();
        }
        if value == self.interp.true_object() {
            return "true".to_string();
        }
        if value == self.interp.false_object() {
            return "false".to_string();
        }
        let class = self.interp.class_name_of(&self.heap, value);
        let article = if class
            .chars()
            .next()
            .is_some_and(|c| "AEIOUaeiou".contains(c))
        {
            "an"
        } else {
            "a"
        };
        format!("{article} {class}")
    }

    /// Whether `object`'s class or one of its superclasses is named `name`.
    pub fn is_kind_of(&self, object: Oop, name: &str) -> bool {
        let Ok(view) = ImageView::new(&self.heap) else {
            return false;
        };
        view.class_of(object).is_some_and(|class| {
            view.superclass_chain(class)
                .into_iter()
                .any(|c| view.class_name(c).as_deref() == Some(name))
        })
    }

    /// The `messageText` of an exception object, if it has one.
    pub fn message_text(&self, exception: Oop) -> Option<String> {
        let view = ImageView::new(&self.heap).ok()?;
        let class = view.class_of(exception)?;
        let position = view
            .superclass_chain(class)
            .into_iter()
            .flat_map(|c| view.instance_variable_names(c))
            .position(|name| name == "messageText")?;
        view.text(view.slot(exception, position)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runtime_options_default_to_seed_one_and_one_seed() {
        let options = RuntimeOptions::default();
        assert_eq!(options.seed, 1);
        assert_eq!(options.seed_range(), 1..=1);
        assert_eq!(options.timeout, None);
        assert_eq!(options.band_weights, [1, 4, 16]);
        assert_eq!(options.capacities.children, 65_536);
        let soak = RuntimeOptions {
            seeds: Some((3, 7)),
            ..RuntimeOptions::default()
        };
        assert_eq!(soak.seed_range(), 3..=7);
        assert_eq!(Outcome::from(Run::Looped), Outcome::Looped);
        assert_eq!(
            Outcome::from(Run::Deadlock("d".into())),
            Outcome::Deadlock("d".into())
        );
        assert_eq!(
            Outcome::from(Run::Missing),
            Outcome::Step(Step::Error(VmError::NotRunnable))
        );
        assert!(primitive_effects().contains_key("childCreate"));
    }
}
