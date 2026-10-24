//! `manytalk verify <corpus> <image> --fixpoint --package <name>`: the bootstrap fixpoint over one
//! package (ADR-021 B.4, slice WS-B6.2; D2). After `verify`'s checks ([`crate::cli`]) the image is
//! loaded and `Recompiler fixpointReportFor: 'P'` runs in a fresh process as `run --eval` runs an
//! expression — under the reference executor, or under the parallel executor with `--parallel`,
//! which the per-package report accepts while it compares serially (the parallel compile is slice
//! WS-B6.3's, B.5) —, with no step budget: the report over one of the kernel packages takes about a
//! second in release and some ten seconds in a debug binary. The report is printed as the image
//! produced it — one line
//! per difference, `Class>>selector: <what>: image <x>, recompiled <y>`, with both disassemblies,
//! then the summary `fixpoint: N methods, M blocks, D differences` — followed by the wall time;
//! the exit status is 1 when the summary counts a difference, when no method was compared (no
//! class of the image belongs to the package), when the report could not run, or when the image
//! carries no sources (`--no-sources`: "no sources", before anything runs). The whole-corpus form
//! without `--package` is slice WS-B6.3's and exits 2 with "not built yet".

use std::path::Path;
use std::process::ExitCode;
use std::time::Instant;

use mt_boot::read_header;
use mt_interp::Step;
use mt_process::Termination;
use mt_sched::Clock;

use crate::session::{Outcome, RuntimeOptions, Session};

/// The fixpoint's arguments (`--fixpoint [--package <name>]` and the runtime flags).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FixpointArgs {
    /// `--package <name>`: the package whose classes are recompiled; `None` is the whole corpus
    /// (not built yet, WS-B6.3).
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

/// Runs the per-package fixpoint on `image`; `verify`'s checks have passed.
pub fn run(image: &Path, args: &FixpointArgs) -> ExitCode {
    let Some(package) = &args.package else {
        eprintln!(
            "manytalk verify --fixpoint: the whole-corpus fixpoint is not built yet (WS-B6.3, ADR-021 B.4); give --package <name>"
        );
        return ExitCode::from(2);
    };
    match std::fs::read(image)
        .map_err(|e| e.to_string())
        .and_then(|bytes| read_header(&bytes).map_err(|e| e.to_string()))
    {
        Ok(header) if !header.has_sources() => {
            eprintln!(
                "manytalk verify --fixpoint: no sources: {} was built with --no-sources, so there is nothing to recompile",
                image.display()
            );
            return ExitCode::from(1);
        }
        Ok(_) => {}
        Err(error) => {
            eprintln!("manytalk verify --fixpoint: {}: {error}", image.display());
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
        Err(message) => {
            eprintln!("manytalk verify --fixpoint: {message}");
            return ExitCode::from(1);
        }
    };
    session.warn_if_pre_boot("verify --fixpoint");
    let expression = format!("Recompiler fixpointReportFor: {}", string_literal(package));
    let method = match session.compile(&expression) {
        Ok(method) => method,
        Err(error) => {
            eprintln!("manytalk verify --fixpoint: {error}");
            return ExitCode::from(1);
        }
    };
    let pid = match session.spawn_eval(method) {
        Ok(pid) => pid,
        Err(error) => {
            eprintln!("manytalk verify --fixpoint: {error}");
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
                    session.print_string(pid, value)
                };
            print!("{report}");
            if !report.ends_with('\n') {
                println!();
            }
            println!(
                "fixpoint over {package}: {:.3} s under the {} executor",
                elapsed.as_secs_f64(),
                args.runtime.mode_name()
            );
            match summary_counts(&report) {
                Some((methods, _, 0)) if methods > 0 => ExitCode::SUCCESS,
                Some((0, _, _)) => {
                    eprintln!(
                        "manytalk verify --fixpoint: no method of the image belongs to the package {package}"
                    );
                    ExitCode::from(1)
                }
                Some(_) => ExitCode::from(1),
                None => {
                    eprintln!("manytalk verify --fixpoint: the report has no summary line");
                    ExitCode::from(1)
                }
            }
        }
        Outcome::Step(Step::Terminated(Termination::Unhandled(exception))) => {
            if !session.reports.reported.get() {
                eprintln!("{}", session.describe_exception(pid, exception));
            }
            ExitCode::from(1)
        }
        Outcome::Step(Step::Terminated(Termination::Cancelled)) => {
            eprintln!("manytalk verify --fixpoint: the report's process was cancelled");
            ExitCode::from(1)
        }
        Outcome::Step(Step::Error(error)) => {
            eprintln!("manytalk verify --fixpoint: fatal interpreter error: {error}");
            ExitCode::from(1)
        }
        Outcome::Looped => {
            eprintln!("manytalk verify --fixpoint: step budget exhausted");
            ExitCode::from(1)
        }
        Outcome::Deadlock(report) => {
            eprintln!("manytalk verify --fixpoint: {report}");
            ExitCode::from(1)
        }
        Outcome::Timeout => {
            eprintln!("manytalk verify --fixpoint: timeout");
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
}
