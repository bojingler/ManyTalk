//! `manytalk run`: load (or build) the kernel image, compile an expression into it, run it on
//! `nil` in a fresh process and print the result's `printString` from inside that process (see
//! [`crate::session`]). The image is expected to be post-boot (ADR-009); `run` initialises
//! nothing and warns on a pre-boot image.

use std::path::PathBuf;
use std::process::ExitCode;

use mt_core::layout::special_objects;
use mt_interp::Step;
use mt_process::Termination;

use crate::session::{Outcome, Session, ensure_image};

/// Arguments of `manytalk run`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RunArgs {
    /// `--image PATH` or the positional image path.
    pub image: Option<PathBuf>,
    /// `--eval EXPR`; without it the image's entry point runs.
    pub eval: Option<String>,
}

/// Runs the command.
pub fn run(args: &RunArgs) -> ExitCode {
    let image = match ensure_image(args.image.as_deref(), "run") {
        Ok(image) => image,
        Err(message) => {
            eprintln!("manytalk run: {message}");
            return ExitCode::from(1);
        }
    };
    let mut session = match Session::open(&image, true) {
        Ok(session) => session,
        Err(message) => {
            eprintln!("manytalk run: {message}");
            return ExitCode::from(1);
        }
    };
    session.warn_if_pre_boot("run");
    let nil = session.interp.nil();
    let method = match &args.eval {
        Some(source) => match session.compile(source) {
            Ok(method) => method,
            Err(error) => {
                eprintln!("manytalk run: {error}");
                return ExitCode::from(1);
            }
        },
        None => {
            let entry = session
                .heap
                .slot(session.heap.image_root(), special_objects::ENTRY_POINT);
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
    let mut process = match session.interp.spawn(&mut session.heap, nil, method, &[]) {
        Ok(process) => process,
        Err(error) => {
            eprintln!("manytalk run: {error}");
            return ExitCode::from(1);
        }
    };
    let code = match session.run_bounded(&mut process) {
        Outcome::Step(Step::Done(value)) => {
            let text = session.print_string(&mut process, value);
            println!("{text}");
            ExitCode::SUCCESS
        }
        Outcome::Step(Step::Terminated(Termination::Unhandled(exception))) => {
            if !session.reports.reported.get() {
                eprintln!(
                    "{}",
                    session
                        .interp
                        .describe_exception(&session.heap, &process, exception)
                );
            }
            ExitCode::from(1)
        }
        Outcome::Step(Step::Terminated(Termination::Cancelled)) => {
            eprintln!("manytalk run: the process was cancelled");
            ExitCode::from(1)
        }
        Outcome::Step(Step::Error(error)) => {
            eprintln!("manytalk run: fatal interpreter error: {error}");
            ExitCode::from(1)
        }
        Outcome::Looped => {
            eprintln!("manytalk run: step budget exhausted; the expression does not finish");
            ExitCode::from(1)
        }
        Outcome::Step(Step::Continue | Step::Yield) => {
            unreachable!("run_bounded steps through these")
        }
    };
    session.interp.host_mut().transcript_flush();
    code
}
