//! A heap with a configured interpreter: what `build` (the boot phase), `run` and `test`
//! share.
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
//! `Interpreter::start_send` (`printString`), never from a second process.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use mt_boot::{
    BootOptions, ImageView, LiveError, OpenedImage, compile_doit_into_image, image_flags,
    open_image, plan_corpus,
};
use mt_bytecode::EffectCategory;
use mt_core::layout::special_objects;
use mt_core::{Format, Oop};
use mt_heap::Heap;
use mt_interp::{Interpreter, Step, VmError};
use mt_process::Process;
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

/// The primitive table of this binary as the planner and compiler want it.
pub fn primitive_effects() -> BTreeMap<String, EffectCategory> {
    mt_interp::primitive_table()
        .iter()
        .map(|(name, effect)| (name.to_string(), *effect))
        .collect()
}

/// How a bounded run ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The interpreter's own outcome (`Done`, `Terminated`, `Error`).
    Step(Step),
    /// The step budget ran out.
    Looped,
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

/// A heap with its interpreter, value semantics and host.
pub struct Session {
    /// The heap.
    pub heap: Heap,
    /// The interpreter (adapters and host installed).
    pub interp: Interpreter,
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
}

impl Session {
    /// Wires an interpreter over `heap`; `echo` copies the transcript to standard output as
    /// it is written.
    pub fn over(heap: Heap, values: Values, echo: bool, booted: bool) -> Session {
        let values = Rc::new(RefCell::new(values));
        let effects = primitive_effects();
        let reports = Rc::new(ReportSink::default());
        let settings = Rc::new(HostSettings::default());
        let mut interp = Interpreter::new(&heap);
        interp.set_value_semantics(Box::new(ValuesAdapter(values.clone())));
        interp.set_big_integers(Box::new(BigIntegerAdapter(values.clone())));
        interp.set_host(Box::new(CliHost::new(
            values.clone(),
            effects.clone(),
            echo,
            reports.clone(),
            settings.clone(),
        )));
        Session {
            heap,
            interp,
            values,
            reports,
            settings,
            effects,
            booted,
        }
    }

    /// Opens `image` and wires the interpreter.
    pub fn open(image: &Path, echo: bool) -> Result<Session, String> {
        let opened = open_image(image).map_err(|e| format!("{}: {e}", image.display()))?;
        let OpenedImage {
            heap, values, meta, ..
        } = opened;
        Ok(Session::over(
            heap,
            values,
            echo,
            image_flags::booted(meta.flags),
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

    /// The in-image boot phase of `manytalk build` (ADR-009): sends `Smalltalk bootstrap` from
    /// a shared-region process and runs it to completion; the process is dropped afterwards so
    /// that nothing of it survives in the image. An unhandled exception, a fatal interpreter
    /// error or an exhausted step budget fails the build with the report.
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
        match self.run_bounded(&mut process) {
            Outcome::Step(Step::Done(_)) => {
                self.booted = true;
                Ok(())
            }
            Outcome::Step(Step::Terminated(mt_process::Termination::Unhandled(exception))) => {
                let report = self.reports.last.borrow().clone().unwrap_or_else(|| {
                    self.interp
                        .describe_exception(&self.heap, &process, exception)
                });
                Err(format!("Smalltalk bootstrap failed: {report}"))
            }
            Outcome::Step(Step::Terminated(mt_process::Termination::Cancelled)) => {
                Err("Smalltalk bootstrap was cancelled".to_string())
            }
            Outcome::Step(Step::Error(error)) => Err(format!(
                "Smalltalk bootstrap: fatal interpreter error: {error}"
            )),
            Outcome::Looped => Err("Smalltalk bootstrap exhausted the step budget".to_string()),
            Outcome::Step(Step::Continue | Step::Yield) => {
                unreachable!("run_bounded steps through these")
            }
        }
    }

    /// The interned Symbol spelled `name`, if the image has it.
    pub fn symbol(&self, name: &str) -> Option<Oop> {
        ImageView::new(&self.heap).ok()?.find_symbol(name)
    }

    /// Runs `process` to its final outcome without a step budget: for `serve`, whose server
    /// loop is meant to run until the process is stopped. Yields are resumed at once (there
    /// is no other process to run in M1).
    pub fn run_unbounded(&mut self, process: &mut Process) -> Step {
        loop {
            match self.interp.run(&mut self.heap, process) {
                Step::Continue | Step::Yield => {}
                other => return other,
            }
        }
    }

    /// Steps `process` until it yields its final outcome or exhausts the budget.
    pub fn run_bounded(&mut self, process: &mut Process) -> Outcome {
        let mut steps = 0u64;
        loop {
            match self.interp.step(&mut self.heap, process) {
                Step::Continue | Step::Yield => {
                    steps += 1;
                    if steps >= STEP_BUDGET {
                        return Outcome::Looped;
                    }
                }
                other => return Outcome::Step(other),
            }
        }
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

    /// Re-arms `process` with the send of `selector` (by name) to `receiver` and runs it.
    pub fn send(
        &mut self,
        process: &mut Process,
        receiver: Oop,
        selector: &str,
        args: &[Oop],
    ) -> Result<Outcome, VmError> {
        let Some(selector) = self.symbol(selector) else {
            return Err(VmError::MissingSelector("selector"));
        };
        self.interp
            .start_send(&mut self.heap, process, receiver, selector, args)?;
        Ok(self.run_bounded(process))
    }

    /// `value printString`, sent inside `process` (the process that produced `value`); a
    /// class-based description when that fails (with a note on standard error saying why).
    pub fn print_string(&mut self, process: &mut Process, value: Oop) -> String {
        self.reports.quiet.set(true);
        *self.reports.last.borrow_mut() = None;
        let printed = match self.send(process, value, "printString", &[]) {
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
