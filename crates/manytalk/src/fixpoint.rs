//! `manytalk verify <corpus> <image> --fixpoint [--package <name>]`: the bootstrap fixpoint
//! (ADR-021 B.4, B.5; D2) over the whole corpus (slice WS-B6.3) or over one package (slice
//! WS-B6.2). After `verify`'s checks ([`crate::cli`]) the image is loaded and `Recompiler
//! fixpointReport` — `Recompiler fixpointReportFor: 'P'` with `--package P` — runs in a fresh
//! process as `run --eval` runs an expression, under the reference executor or, with
//! `--parallel` (or `--workers N`), under the parallel executor, with no step budget. The image
//! compiles the methods of each package as the callbacks of one `parallelCollect:` (B.5), which
//! the parallel executor spreads over its workers, and compares them serially. The report is
//! printed as the image produced it — one line per difference, `Class>>selector: <what>: image
//! <x>, recompiled <y>`, with both disassemblies, then the summary `fixpoint: N methods, M
//! blocks, D differences` — followed by the wall time; the exit status is 1 when the summary
//! counts a difference, when no method was compared (no class of the image belongs to the
//! package), when the report could not run, or when the image carries no sources
//! (`--no-sources`: "no sources", before anything runs).

use std::path::Path;
use std::process::ExitCode;
use std::time::Instant;

use mt_boot::read_header;
use mt_interp::Step;
use mt_process::Termination;
use mt_sched::Clock;

use crate::session::{ExecutorMode, Outcome, RuntimeOptions, Session};

/// The fixpoint's arguments (`--fixpoint [--package <name>]` and the runtime flags).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FixpointArgs {
    /// `--package <name>`: the package whose classes are recompiled; `None` is the whole corpus
    /// (every class of the image, package by package; slice WS-B6.3).
    pub package: Option<String>,
    /// The runtime flags (`--parallel`, `--workers N`, `--seed N`, ...).
    pub runtime: RuntimeOptions,
}

/// The summary line's counts: `(methods, blocks, differences)`.
fn summary_counts(report: &str) -> Option<(u64, u64, u64)> {
    let line = report
        .lines()
        .rev()
        .find(|line| line.starts_with("fixpoint: "))?;
    let mut numbers = line
        .split(|c: char| !c.is_ascii_digit())
        .filter(|part| !part.is_empty())
        .map(|part| part.parse::<u64>().ok());
    Some((numbers.next()??, numbers.next()??, numbers.next()??))
}

/// A Smalltalk String literal for `text`.
fn string_literal(text: &str) -> String {
    format!("'{}'", text.replace('\'', "''"))
}

/// The expression that answers the report and what the timing line names: the whole corpus,
/// or one package.
fn report_expression(package: Option<&str>) -> (String, String) {
    match package {
        Some(package) => (
            format!("Recompiler fixpointReportFor: {}", string_literal(package)),
            package.to_string(),
        ),
        None => (
            "Recompiler fixpointReport".to_string(),
            "the whole corpus".to_string(),
        ),
    }
}

/// The executor the report ran under, for the timing line: `reference`, or `parallel` with its
/// worker count.
fn executor_description(runtime: &RuntimeOptions) -> String {
    match runtime.executor {
        ExecutorMode::Parallel { workers } => {
            format!("parallel executor ({} workers)", workers.max(1))
        }
        ExecutorMode::Reference => "reference executor".to_string(),
    }
}

/// Runs the fixpoint on `image` — over the whole corpus, or over one package with `--package`;
/// `verify`'s checks have passed.
pub fn run(image: &Path, args: &FixpointArgs) -> ExitCode {
    let (expression, scope) = report_expression(args.package.as_deref());
    match std::fs::read(image)
        .map_err(|e| e.to_string())
        .and_then(|bytes| read_header(&bytes).map_err(|e| e.to_string()))
    {
        Ok(header) if !header.has_sources() => {
            errln!(
                "manytalk verify --fixpoint: no sources: {} was built with --no-sources, so there is nothing to recompile",
                image.display()
            );
            return ExitCode::from(1);
        }
        Ok(_) => {}
        Err(error) => {
            errln!("manytalk verify --fixpoint: {}: {error}", image.display());
            return ExitCode::from(1);
        }
    }
    // The report runs as `run --eval` runs an expression: in real time, under the chosen executor.
    let options = RuntimeOptions {
        clock: Clock::Monotonic,
        ..args.runtime.clone()
    };
    let mut session = match Session::open_with(image, false, &options) {
        Ok(session) => session,
        Err(error) => {
            errln!("manytalk verify --fixpoint: {error}");
            return error.exit_code();
        }
    };
    session.warn_if_pre_boot("verify --fixpoint");
    let method = match session.compile(&expression) {
        Ok(method) => method,
        Err(error) => {
            errln!("manytalk verify --fixpoint: {error}");
            return ExitCode::from(1);
        }
    };
    let pid = match session.spawn_eval(method) {
        Ok(pid) => pid,
        Err(error) => {
            errln!("manytalk verify --fixpoint: {error}");
            return ExitCode::from(1);
        }
    };
    let started = Instant::now();
    let outcome = session.run(pid, None, None);
    let elapsed = started.elapsed();
    let code = match outcome {
        Outcome::Step(Step::Done(value)) => {
            let report =
                if value.is_reference() && session.heap.format(value) == mt_core::Format::Bytes {
                    String::from_utf8_lossy(session.heap.bytes(value)).into_owned()
                } else {
                    session.print_string(pid, value, None)
                };
            out!("{report}");
            if !report.ends_with('\n') {
                outln!();
            }
            outln!(
                "fixpoint over {scope}: {:.3} s under the {}",
                elapsed.as_secs_f64(),
                executor_description(&args.runtime)
            );
            match summary_counts(&report) {
                Some((methods, _, 0)) if methods > 0 => ExitCode::SUCCESS,
                Some((0, _, _)) => {
                    match &args.package {
                        Some(package) => errln!(
                            "manytalk verify --fixpoint: no method of the image belongs to the package {package}"
                        ),
                        None => errln!(
                            "manytalk verify --fixpoint: no method of the image has a source to recompile"
                        ),
                    }
                    ExitCode::from(1)
                }
                Some(_) => ExitCode::from(1),
                None => {
                    errln!("manytalk verify --fixpoint: the report has no summary line");
                    ExitCode::from(1)
                }
            }
        }
        Outcome::Step(Step::Terminated(Termination::Unhandled(mt_process::Failed {
            exception,
            ..
        }))) => {
            if !session.reports.reported.get() {
                errln!("{}", session.describe_exception(pid, exception));
            }
            ExitCode::from(1)
        }
        Outcome::Step(Step::Terminated(Termination::Cancelled)) => {
            errln!("manytalk verify --fixpoint: the report's process was cancelled");
            ExitCode::from(1)
        }
        Outcome::Step(Step::Error(error)) => {
            errln!("manytalk verify --fixpoint: fatal interpreter error: {error}");
            ExitCode::from(1)
        }
        Outcome::Looped => {
            errln!("manytalk verify --fixpoint: step budget exhausted");
            ExitCode::from(1)
        }
        Outcome::Deadlock(report) => {
            errln!("manytalk verify --fixpoint: {report}");
            ExitCode::from(1)
        }
        Outcome::Timeout => {
            errln!("manytalk verify --fixpoint: timeout");
            ExitCode::from(1)
        }
        Outcome::Step(Step::Continue | Step::Yield | Step::Parked(_) | Step::ModeSwitch) => {
            unreachable!("the executor runs through these")
        }
    };
    session.drain_transcript(None);
    session.interp.host_mut().transcript_flush();
    session.stop_workers();
    code
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_summary_line_is_read_from_the_end_of_the_report() {
        let report = "Foo>>bar: bytecodes: image #[1], recompiled #[2]\nmethod Foo>>bar\n  literals\nfixpoint: 162 methods, 40 blocks, 1 differences\n";
        assert_eq!(summary_counts(report), Some((162, 40, 1)));
        assert_eq!(
            summary_counts(
                "fixpoint: 3 methods, 0 blocks, 0 differences (2 boundary warnings among them)\n"
            ),
            Some((3, 0, 0))
        );
        assert_eq!(summary_counts("nothing"), None);
        assert_eq!(string_literal("Kernel-Objects"), "'Kernel-Objects'");
        assert_eq!(string_literal("it's"), "'it''s'");
    }

    #[test]
    fn the_report_is_the_whole_corpus_without_a_package() {
        assert_eq!(
            report_expression(None),
            (
                "Recompiler fixpointReport".to_string(),
                "the whole corpus".to_string()
            )
        );
        assert_eq!(
            report_expression(Some("Kernel-Objects")),
            (
                "Recompiler fixpointReportFor: 'Kernel-Objects'".to_string(),
                "Kernel-Objects".to_string()
            )
        );
        assert_eq!(
            executor_description(&RuntimeOptions::default()),
            "reference executor"
        );
        let parallel = RuntimeOptions {
            executor: ExecutorMode::Parallel { workers: 15 },
            ..RuntimeOptions::default()
        };
        assert_eq!(
            executor_description(&parallel),
            "parallel executor (15 workers)"
        );
    }
}
