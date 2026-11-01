//! Standard output and standard error whose reader may go away (slice WS-K7; ADR-007: `std` only,
//! no `unsafe`).
//!
//! The Rust runtime ignores `SIGPIPE`, so a write to a pipe whose reader has closed — `manytalk
//! inspect <image> | head`, or a `grep -q` that found its line — fails with `EPIPE` instead of
//! stopping the process, and `println!` turns the failure into a panic ("failed printing to
//! stdout: Broken pipe"). Every command of the CLI therefore prints through this module: the macros
//! `out!` and `outln!` for standard output, `err!` and `errln!` for standard error, and
//! [`ending_on_broken_pipe`] around the writes that are not `print!`-shaped (the Transcript's echo
//! of `manytalk run`, the URL lines of `manytalk serve`). A reader that went away is the end of
//! the command's output: the process ends at once and quietly, with exit status
//! [`BROKEN_PIPE_STATUS`], printing nothing (standard error may be the same closed pipe, as under
//! `2>&1 | head`), with no panic and no backtrace. Any other write error is answered as `println!`
//! answers it, with a panic naming the stream.
//!
//! The status is 141, what a shell reports for a process that `SIGPIPE` stopped (128 + 13), not 0:
//! the status of `test`, `verify`, `lint` and `build` is their verdict, which a run its reader cut
//! short has not earned, and a `set -o pipefail` pipeline then treats `manytalk` as it treats a C
//! tool. `clippy::print_stdout` and `clippy::print_stderr`, denied for the crate in `main.rs`, keep
//! a `println!` from bringing the panic back.
//!
//! Windows has no `SIGPIPE`, and the module needs no change there (ADR-024 B.4): a write to a pipe
//! whose reader has closed fails with `ERROR_NO_DATA` (or `ERROR_BROKEN_PIPE`), both of which the
//! standard library answers as [`io::ErrorKind::BrokenPipe`], so the process ends with the same
//! status 141 — no convention of Windows' own names another, and a Git Bash `set -o pipefail`
//! pipeline reads it as on macOS.

use std::fmt;
use std::io::{self, Write};

/// The exit status of a command whose standard output or standard error lost its reader: 141,
/// what a shell reports for a process that `SIGPIPE` stopped (128 + 13).
pub const BROKEN_PIPE_STATUS: i32 = 141;

/// `print!` that ends the process quietly when standard output's reader is gone (see the module).
macro_rules! out {
    ($($arg:tt)*) => {
        $crate::output::stdout(format_args!($($arg)*))
    };
}

/// `println!` that ends the process quietly when standard output's reader is gone.
macro_rules! outln {
    () => {
        $crate::output::stdout(format_args!("\n"))
    };
    ($($arg:tt)*) => {
        $crate::output::stdout_line(format_args!($($arg)*))
    };
}

/// `eprint!` that ends the process quietly when standard error's reader is gone.
macro_rules! err {
    ($($arg:tt)*) => {
        $crate::output::stderr(format_args!($($arg)*))
    };
}

/// `eprintln!` that ends the process quietly when standard error's reader is gone.
macro_rules! errln {
    () => {
        $crate::output::stderr(format_args!("\n"))
    };
    ($($arg:tt)*) => {
        $crate::output::stderr_line(format_args!($($arg)*))
    };
}

/// Answers `written` unless it failed because the stream's reader is gone, in which case the
/// process ends here with [`BROKEN_PIPE_STATUS`] and prints nothing.
pub fn ending_on_broken_pipe(written: io::Result<()>) -> io::Result<()> {
    match written {
        Err(error) if error.kind() == io::ErrorKind::BrokenPipe => {
            std::process::exit(BROKEN_PIPE_STATUS)
        }
        other => other,
    }
}

/// Writes `args` to standard output (`out!`).
pub fn stdout(args: fmt::Arguments<'_>) {
    let written = io::stdout().lock().write_fmt(args);
    finish(written, "stdout");
}

/// Writes `args` and a line feed to standard output (`outln!`), under one lock.
pub fn stdout_line(args: fmt::Arguments<'_>) {
    let mut out = io::stdout().lock();
    let written = out.write_fmt(args).and_then(|()| out.write_all(b"\n"));
    drop(out);
    finish(written, "stdout");
}

/// Writes `args` to standard error (`err!`).
pub fn stderr(args: fmt::Arguments<'_>) {
    let written = io::stderr().lock().write_fmt(args);
    finish(written, "stderr");
}

/// Writes `args` and a line feed to standard error (`errln!`), under one lock.
pub fn stderr_line(args: fmt::Arguments<'_>) {
    let mut out = io::stderr().lock();
    let written = out.write_fmt(args).and_then(|()| out.write_all(b"\n"));
    drop(out);
    finish(written, "stderr");
}

/// A broken pipe ends the process ([`ending_on_broken_pipe`], the stream's lock released first);
/// any other failure panics as `println!` does, naming the stream.
fn finish(written: io::Result<()>, stream: &str) {
    if let Err(error) = ending_on_broken_pipe(written) {
        panic!("failed printing to {stream}: {error}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn other_results_pass_through() {
        assert!(ending_on_broken_pipe(Ok(())).is_ok());
        let denied = io::Error::new(io::ErrorKind::PermissionDenied, "denied");
        let passed = ending_on_broken_pipe(Err(denied)).unwrap_err();
        assert_eq!(passed.kind(), io::ErrorKind::PermissionDenied);
        assert_eq!(BROKEN_PIPE_STATUS, 128 + 13);
    }
}
