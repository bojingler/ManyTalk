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
//! `2>&1 | head`), with no panic and no backtrace — after the one hook a command may set
//! ([`before_broken_pipe_exit`]: `manytalk serve` removes its token files and releases the
//! project's lock there, slice WS-K38). Any other write error is answered as `println!` answers
//! it, with a panic naming the stream.
//!
//! The status is 141, what a shell reports for a process that `SIGPIPE` stopped (128 + 13), not 0:
//! the status of `test`, `verify`, `lint` and `build` is their verdict, which a run its reader cut
//! short has not earned, and a `set -o pipefail` pipeline then treats `manytalk` as it treats a C
//! tool. `clippy::print_stdout` and `clippy::print_stderr`, denied for the crate in `main.rs`, keep
//! a `println!` from bringing the panic back.
//!
//! **Standard error diverted** ([`divert_stderr`]; `manytalk mcp`, ADR-035 C.3, the review of
//! slice WS-MC1b, m2): a command whose interpreter must never wait on standard error hands
//! everything `err!` and `errln!` write to a writer thread of its own through a bounded queue
//! ([`StderrSink`]). A queue that is full — standard error not read — drops the text and counts
//! it, and a standard error whose reader went away ends nothing: the writer stops writing, so
//! that the command's clean stop still runs. A line `errln!` writes after text that did not end
//! one (a Transcript piece) begins on a line of its own.
//!
//! Windows has no `SIGPIPE`, and the module needs no change there (ADR-024 B.4): a write to a pipe
//! whose reader has closed fails with `ERROR_NO_DATA` (or `ERROR_BROKEN_PIPE`), both of which the
//! standard library answers as [`io::ErrorKind::BrokenPipe`], so the process ends with the same
//! status 141 — no convention of Windows' own names another, and a Git Bash `set -o pipefail`
//! pipeline reads it as on macOS. A console whose host ended (its window gone without the close
//! event, its `conhost` ended) answers every write with `ERROR_PIPE_NOT_CONNECTED` (233), which
//! the standard library leaves uncategorised: since slice WS-MC4 that is a reader gone too
//! ([`reader_gone`]), so that `manytalk serve` removes its token files there rather than panic.

use std::collections::VecDeque;
use std::fmt;
use std::io::{self, Write};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::sync::{Arc, Condvar, Mutex, OnceLock, PoisonError};
use std::time::Duration;

/// The exit status of a command whose standard output or standard error lost its reader: 141,
/// what a shell reports for a process that `SIGPIPE` stopped (128 + 13).
pub const BROKEN_PIPE_STATUS: i32 = 141;

/// What a process's termination handler catches, in words for its messages: the three signals on
/// POSIX, a console's Ctrl-C and Ctrl-Break and its closed window on Windows (the administrator's
/// decision D139; slice WS-MC4).
pub const TERMINATIONS: &str = if cfg!(windows) {
    "a console's Ctrl-C, Ctrl-Break and closed window"
} else {
    "SIGHUP, SIGINT and SIGTERM"
};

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

/// What runs once before a broken stream ends the process (slice WS-K38): `manytalk serve` removes
/// its token files and releases the project's lock there, so that a reader of standard output or
/// standard error that went away — at whichever write, on whichever thread — leaves neither
/// behind. It is taken out before it runs, so that a write of its own to a broken stream ends the
/// process at once.
type BeforeExit = Box<dyn FnOnce() + Send>;

/// The hook [`before_broken_pipe_exit`] set, `None` when no command set one or it ran.
static BEFORE_EXIT: Mutex<Option<BeforeExit>> = Mutex::new(None);

/// Runs `hook` before a broken stream ends the process with [`BROKEN_PIPE_STATUS`], replacing the
/// hook set before; `None` clears it.
pub fn before_broken_pipe_exit(hook: Option<BeforeExit>) {
    *BEFORE_EXIT.lock().unwrap_or_else(PoisonError::into_inner) = hook;
}

/// Runs the hook that [`before_broken_pipe_exit`] set, if it has not run: for whoever else ends the process
/// from where nothing of the command's is dropped.
pub fn run_before_exit() {
    let hook = BEFORE_EXIT
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .take();
    if let Some(hook) = hook {
        hook();
    }
}

/// Whether a write's `error` says that the stream's reader is gone: a broken pipe, and on Windows
/// a console whose host ended (`ERROR_PIPE_NOT_CONNECTED`, 233; slice WS-MC4).
pub fn reader_gone(error: &io::Error) -> bool {
    error.kind() == io::ErrorKind::BrokenPipe
        || (cfg!(windows) && error.raw_os_error() == Some(233))
}

/// Answers `written` unless it failed because the stream's reader is gone ([`reader_gone`]), in
/// which case the process ends here with [`BROKEN_PIPE_STATUS`] and prints nothing, after the
/// hook of [`before_broken_pipe_exit`].
pub fn ending_on_broken_pipe(written: io::Result<()>) -> io::Result<()> {
    match written {
        Err(error) if reader_gone(&error) => {
            run_before_exit();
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

/// Writes `args` to standard error (`err!`), or hands it to the diverted standard error.
pub fn stderr(args: fmt::Arguments<'_>) {
    if let Some(sink) = DIVERTED.get() {
        sink.push(fmt::format(args).into_bytes(), false);
        return;
    }
    let written = io::stderr().lock().write_fmt(args);
    finish(written, "stderr");
}

/// Writes `args` and a line feed to standard error (`errln!`), under one lock, or hands them to
/// the diverted standard error.
pub fn stderr_line(args: fmt::Arguments<'_>) {
    if let Some(sink) = DIVERTED.get() {
        let mut text = fmt::format(args).into_bytes();
        text.push(b'\n');
        sink.push(text, true);
        return;
    }
    let mut out = io::stderr().lock();
    let written = out.write_fmt(args).and_then(|()| out.write_all(b"\n"));
    drop(out);
    finish(written, "stderr");
}

/// The diverted standard error, once [`divert_stderr`] installed it.
static DIVERTED: OnceLock<Arc<StderrSink>> = OnceLock::new();

/// Diverts every later `err!` and `errln!` of the process to a [`StderrSink`] over standard error
/// holding at most `limit` bytes (the module documentation), and answers it; a second call answers
/// the first sink.
pub fn divert_stderr(limit: usize) -> Arc<StderrSink> {
    Arc::clone(DIVERTED.get_or_init(|| StderrSink::over(io::stderr(), limit)))
}

/// Before the process exits at once: what the diverted standard error holds is written, for at most
/// `deadline`, since a reader that doesn't read must not hold the exit up.
pub fn end_stderr(deadline: Duration) {
    if let Some(sink) = DIVERTED.get() {
        let _ = sink.close(deadline);
    }
}

/// What the sink holds.
#[derive(Default)]
struct SinkState {
    queue: VecDeque<Vec<u8>>,
    bytes: usize,
    dropped: u64,
    at_line_start: bool,
    closed: bool,
}

/// A bounded queue of text for standard error, written by a thread of its own (the module
/// documentation): [`push`](Self::push) never waits.
pub struct StderrSink {
    state: Mutex<SinkState>,
    ready: Condvar,
    limit: usize,
    finished: Mutex<Option<Receiver<()>>>,
}

impl StderrSink {
    /// A sink over `writer`, at most `limit` bytes queued, its writer thread started.
    pub fn over<W: Write + Send + 'static>(writer: W, limit: usize) -> Arc<StderrSink> {
        let (done, finished) = mpsc::channel();
        let sink = Arc::new(StderrSink {
            state: Mutex::new(SinkState {
                at_line_start: true,
                ..SinkState::default()
            }),
            ready: Condvar::new(),
            limit,
            finished: Mutex::new(Some(finished)),
        });
        let writing = Arc::clone(&sink);
        let started = std::thread::Builder::new()
            .name("stderr".to_string())
            .spawn(move || {
                writing.write_all(writer);
                let _ = done.send(());
            });
        if started.is_err() {
            sink.state
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .closed = true;
        }
        sink
    }

    /// Queues `text`, or drops it and counts it when the queue would hold more than its limit; a
    /// `line` (an `errln!`) after text that did not end a line begins on a line of its own.
    pub fn push(&self, mut text: Vec<u8>, line: bool) {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        if state.closed {
            return;
        }
        if line && !state.at_line_start {
            text.insert(0, b'\n');
        }
        if state.bytes + text.len() > self.limit {
            state.dropped += 1;
            return;
        }
        if let Some(last) = text.last() {
            state.at_line_start = *last == b'\n';
        }
        state.bytes += text.len();
        state.queue.push_back(text);
        self.ready.notify_one();
    }

    /// How many texts were dropped for want of room.
    #[cfg(test)]
    pub fn dropped(&self) -> u64 {
        self.state
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .dropped
    }

    /// Closes the sink: a last line counting what was dropped, if anything was, then the writer
    /// thread writes what is queued and ends, waited for at most `deadline`. Answers whether it
    /// finished in time. Later texts are dropped silently.
    pub fn close(&self, deadline: Duration) -> bool {
        {
            let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
            if state.dropped > 0 {
                let note = format!(
                    "{}manytalk: {} writes to standard error were dropped: nothing read it\n",
                    if state.at_line_start { "" } else { "\n" },
                    state.dropped
                );
                state.bytes += note.len();
                state.queue.push_back(note.into_bytes());
            }
            state.closed = true;
            self.ready.notify_one();
        }
        let finished = self
            .finished
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        match finished {
            Some(finished) => !matches!(
                finished.recv_timeout(deadline),
                Err(RecvTimeoutError::Timeout)
            ),
            None => true,
        }
    }

    /// The writer thread: each text written and flushed; after a write fails — the reader went
    /// away — the rest is taken and not written.
    fn write_all<W: Write>(&self, mut writer: W) {
        let mut broken = false;
        loop {
            let text = {
                let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
                loop {
                    if let Some(text) = state.queue.pop_front() {
                        state.bytes -= text.len();
                        break text;
                    }
                    if state.closed {
                        return;
                    }
                    state = self
                        .ready
                        .wait(state)
                        .unwrap_or_else(PoisonError::into_inner);
                }
            };
            if !broken {
                broken = writer
                    .write_all(&text)
                    .and_then(|()| writer.flush())
                    .is_err();
            }
        }
    }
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

    /// Slice WS-MC4: a console whose host ended answers 233 on Windows, a reader gone there.
    #[test]
    fn a_vanished_console_is_a_reader_gone_on_windows() {
        assert!(reader_gone(&io::ErrorKind::BrokenPipe.into()));
        assert_eq!(
            reader_gone(&io::Error::from_raw_os_error(233)),
            cfg!(windows)
        );
        assert!(!reader_gone(&io::ErrorKind::Other.into()));
    }

    /// A writer that waits until it is let go, then keeps what it was given.
    #[derive(Clone)]
    struct Held(Arc<(Mutex<bool>, Condvar)>, Arc<Mutex<Vec<u8>>>);

    impl Write for Held {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            let (free, wake) = &*self.0;
            let mut free = free.lock().unwrap();
            while !*free {
                free = wake.wait(free).unwrap();
            }
            self.1.lock().unwrap().extend_from_slice(bytes);
            Ok(bytes.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    /// A writer whose reader went away.
    struct Gone;

    impl Write for Gone {
        fn write(&mut self, _: &[u8]) -> io::Result<usize> {
            Err(io::ErrorKind::BrokenPipe.into())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn a_sink_nobody_reads_drops_and_counts_and_never_waits() {
        let held = Held(
            Arc::new((Mutex::new(false), Condvar::new())),
            Arc::default(),
        );
        let sink = StderrSink::over(held.clone(), 64);
        for i in 0..3000 {
            sink.push(format!("piece {i}").into_bytes(), false);
        }
        sink.push(b"a note".to_vec(), true);
        assert!(sink.dropped() > 2900, "{}", sink.dropped());
        *held.0.0.lock().unwrap() = true;
        held.0.1.notify_all();
        assert!(sink.close(Duration::from_secs(10)));
        let written = String::from_utf8(held.1.lock().unwrap().clone()).unwrap();
        assert!(written.starts_with("piece 0"), "{written}");
        assert!(
            written.contains("writes to standard error were dropped"),
            "{written}"
        );
        assert!(written.ends_with('\n'), "{written:?}");
    }

    #[test]
    fn a_line_after_a_piece_begins_a_line_and_a_gone_reader_ends_nothing() {
        let kept = Held(Arc::new((Mutex::new(true), Condvar::new())), Arc::default());
        let sink = StderrSink::over(kept.clone(), 1 << 20);
        sink.push(b"piece".to_vec(), false);
        sink.push(b"note\n".to_vec(), true);
        sink.push(b"line\n".to_vec(), false);
        sink.push(b"note\n".to_vec(), true);
        assert!(sink.close(Duration::from_secs(10)));
        assert_eq!(&*kept.1.lock().unwrap(), b"piece\nnote\nline\nnote\n");
        let gone = StderrSink::over(Gone, 1 << 20);
        gone.push(b"lost\n".to_vec(), true);
        gone.push(b"lost too\n".to_vec(), true);
        assert!(gone.close(Duration::from_secs(10)));
    }

    #[test]
    fn other_results_pass_through() {
        assert!(ending_on_broken_pipe(Ok(())).is_ok());
        let denied = io::Error::new(io::ErrorKind::PermissionDenied, "denied");
        let passed = ending_on_broken_pipe(Err(denied)).unwrap_err();
        assert_eq!(passed.kind(), io::ErrorKind::PermissionDenied);
        assert_eq!(BROKEN_PIPE_STATUS, 128 + 13);
    }
}
