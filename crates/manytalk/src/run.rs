//! `manytalk run`: load (or build) the kernel image, compile an expression into it, run it on
//! `nil` and print the result's `printString`.
//!
//! # Printing happens in the expression's process
//!
//! Objects a process allocates live in its own region, and another process has no authority
//! to read them (ADR-002), so the result cannot be printed from a second process. `run`
//! therefore compiles the expression once as written — so that compile errors carry the
//! user's positions — and then executes `[ <expression> ] value printString`: the
//! `printString` send runs in the same process and the process result is the String to show.
//! A doit that returns with `^` skips the printing; its result is then described from its
//! class (immediates, `nil`, `true`, `false` by value).
//!
//! # Known gap: the `#globals` instances are not initialised
//!
//! The image builder cannot run Smalltalk, so the instances it binds to the packages'
//! `#globals` (`Processor`, `Smalltalk`, `Transcript`) have every instance variable `nil`;
//! `TranscriptStream>>nextPutAll:` therefore fails on `listeners do:`. Sending `initialize`
//! from the host's own process does not help: the collection it creates is owned by that
//! process and every other process is denied access to it (ADR-002). Global services need
//! their state allocated in the boot-created shared region (tag `IMAGE_SHARED_TAG`), which
//! only the runtime can arrange — a boot process whose allocation domain is that region, or
//! a corpus method that tolerates `nil`. Until then `Transcript show:` fails; everything that
//! does not touch the transcript's listeners works.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::rc::Rc;

use mt_boot::{
    BootOptions, OpenedImage, ValuesCompleter, build_image, compile_doit_into_image, open_image,
    plan_corpus,
};
use mt_bytecode::EffectCategory;
use mt_core::layout::special_objects;
use mt_core::{Format, Oop};
use mt_heap::Heap;
use mt_interp::{Interpreter, Step};
use mt_process::Termination;

use crate::host::{CliHost, ReportSink};
use crate::services::{BigIntegerAdapter, ValuesAdapter};

/// The image `run` uses when none is given; built from `corpus/` when it does not exist.
pub const DEFAULT_IMAGE: &str = "build/kernel.mtimage";

/// The corpus the default image is built from.
pub const DEFAULT_CORPUS: &str = "corpus";

/// Arguments of `manytalk run`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RunArgs {
    /// `--image PATH` or the positional image path.
    pub image: Option<PathBuf>,
    /// `--eval EXPR`; without it the image's entry point runs.
    pub eval: Option<String>,
}

/// The primitive table of this binary as the planner and compiler want it.
pub fn primitive_effects() -> BTreeMap<String, EffectCategory> {
    mt_interp::primitive_table()
        .iter()
        .map(|(name, effect)| (name.to_string(), *effect))
        .collect()
}

fn build_default_image(image: &Path) -> Result<(), ExitCode> {
    let options = BootOptions {
        primitive_effects: primitive_effects(),
        ..BootOptions::default()
    };
    let plan = plan_corpus(Path::new(DEFAULT_CORPUS), &options).map_err(|error| {
        eprintln!("{error}");
        ExitCode::from(1)
    })?;
    if !plan.is_ok() {
        for error in &plan.errors {
            eprintln!("{error}");
        }
        eprintln!("manytalk run: the corpus does not compile; no image built");
        return Err(ExitCode::from(1));
    }
    if let Some(parent) = image.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent).map_err(|error| {
            eprintln!("manytalk run: cannot create {}: {error}", parent.display());
            ExitCode::from(1)
        })?;
    }
    build_image(&plan, &options, Box::new(ValuesCompleter::new()), image).map_err(|error| {
        eprintln!("manytalk run: {error}");
        ExitCode::from(1)
    })?;
    eprintln!(
        "manytalk run: built {} from {}/",
        image.display(),
        DEFAULT_CORPUS
    );
    Ok(())
}

/// Runs a process to completion, stepping through yields.
fn run_to_end(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut mt_process::Process,
) -> Step {
    loop {
        match interp.run(heap, process) {
            Step::Continue | Step::Yield => continue,
            other => return other,
        }
    }
}

/// A description that needs no Smalltalk code.
fn describe(interp: &Interpreter, heap: &Heap, value: Oop) -> String {
    if let Some(n) = value.small_integer_value() {
        return n.to_string();
    }
    if let Some(c) = value.character_value().and_then(char::from_u32) {
        return format!("${c}");
    }
    if value == interp.nil() {
        return "nil".to_string();
    }
    if value == interp.true_object() {
        return "true".to_string();
    }
    if value == interp.false_object() {
        return "false".to_string();
    }
    let class = interp.class_name_of(heap, value);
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

/// Runs the command.
pub fn run(args: &RunArgs) -> ExitCode {
    let image = args
        .image
        .clone()
        .unwrap_or_else(|| PathBuf::from(DEFAULT_IMAGE));
    if !image.is_file() {
        if args.image.is_some() {
            eprintln!("manytalk run: {} does not exist", image.display());
            return ExitCode::from(1);
        }
        eprintln!(
            "manytalk run: {} does not exist; building it from {}/",
            image.display(),
            DEFAULT_CORPUS
        );
        if let Err(code) = build_default_image(&image) {
            return code;
        }
    }
    let opened = match open_image(&image) {
        Ok(opened) => opened,
        Err(error) => {
            eprintln!("manytalk run: {}: {error}", image.display());
            return ExitCode::from(1);
        }
    };
    let OpenedImage {
        mut heap, values, ..
    } = opened;
    let values = Rc::new(values);
    let effects = primitive_effects();
    let reports = Rc::new(ReportSink::default());
    let mut interp = Interpreter::new(&heap);
    interp.set_value_semantics(Box::new(ValuesAdapter(values.clone())));
    interp.set_big_integers(Box::new(BigIntegerAdapter(values.clone())));
    interp.set_host(Box::new(CliHost::new(
        values.clone(),
        effects.clone(),
        true,
        reports.clone(),
    )));
    let nil = interp.nil();
    let method = match &args.eval {
        Some(source) => {
            // The expression as written, for error positions; then the printing wrapper.
            let wrapped = format!("[ {source} ] value printString");
            let compiled = compile_doit_into_image(
                &mut heap,
                &mut interp,
                &values,
                source,
                nil,
                None,
                &effects,
                true,
            )
            .and_then(|_| {
                compile_doit_into_image(
                    &mut heap,
                    &mut interp,
                    &values,
                    &wrapped,
                    nil,
                    None,
                    &effects,
                    true,
                )
            });
            match compiled {
                Ok(method) => method,
                Err(error) => {
                    eprintln!("manytalk run: {error}");
                    return ExitCode::from(1);
                }
            }
        }
        None => {
            let entry = heap.slot(heap.image_root(), special_objects::ENTRY_POINT);
            if !entry.is_reference() || entry == nil {
                println!(
                    "{}: the image has no entry point; use --eval <expression>",
                    image.display()
                );
                return ExitCode::from(2);
            }
            entry
        }
    };
    let mut process = match interp.spawn(&mut heap, nil, method, &[]) {
        Ok(process) => process,
        Err(error) => {
            eprintln!("manytalk run: {error}");
            return ExitCode::from(1);
        }
    };
    let code = match run_to_end(&mut interp, &mut heap, &mut process) {
        Step::Done(value) => {
            let text = if value.is_reference() && heap.format(value) == Format::Bytes {
                String::from_utf8_lossy(heap.bytes(value)).into_owned()
            } else {
                describe(&interp, &heap, value)
            };
            println!("{text}");
            ExitCode::SUCCESS
        }
        Step::Terminated(Termination::Unhandled(exception)) => {
            if !reports.reported.get() {
                eprintln!("{}", interp.describe_exception(&heap, &process, exception));
            }
            ExitCode::from(1)
        }
        Step::Terminated(Termination::Cancelled) => {
            eprintln!("manytalk run: the process was cancelled");
            ExitCode::from(1)
        }
        Step::Error(error) => {
            eprintln!("manytalk run: fatal interpreter error: {error}");
            ExitCode::from(1)
        }
        Step::Continue | Step::Yield => unreachable!("run_to_end steps through these"),
    };
    interp.host_mut().transcript_flush();
    code
}
