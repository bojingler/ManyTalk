//! What the harnesses that start `manytalk` share (ADR-032 D.4; slice WS-R1P.4): the command they
//! start it with.

use std::ffi::OsStr;
use std::process::Command;

/// `manytalk` as the tests start it ([`command_at`] of the binary Cargo built).
#[allow(dead_code)]
pub fn manytalk_command() -> Command {
    command_at(env!("CARGO_BIN_EXE_manytalk"))
}

/// The binary at `exe` with `MANYTALK_GC_THREADS` set, unless the environment sets it already, to
/// ADR-032 D.6's fixed count, the processors less one within 1 and 16 — the copy's default before
/// the count-up —, so that the tests' many short runs pay no count-up (D.4: "the test harnesses
/// that start `manytalk` set `MANYTALK_GC_THREADS`"). A test of the count-up removes it.
#[allow(dead_code)]
pub fn command_at(exe: impl AsRef<OsStr>) -> Command {
    let mut command = Command::new(exe);
    if std::env::var_os("MANYTALK_GC_THREADS").is_none() {
        let processors = std::thread::available_parallelism().map_or(1, |n| n.get());
        let threads = processors.saturating_sub(1).clamp(1, 16);
        command.env("MANYTALK_GC_THREADS", threads.to_string());
    }
    command
}
