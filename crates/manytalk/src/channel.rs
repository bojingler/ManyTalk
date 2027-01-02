//! The line channel of `manytalk mcp` (ADR-035 C.3, J.9; slice WS-MC1b): newline-delimited
//! JSON-RPC messages in and out, moved by the host as bytes. Rust moves lines and nothing else:
//! the parsing, the dispatch and every rule are the endpoint's, corpus code (ADR-008's "Rust
//! serves bytes only"; `corpus/Mcp-Server`).
//!
//! A [`Channel`] is built over any writer, its input [`fed`](Channel::fed) line by line: since
//! slice WS-RJ2 (ADR-035 J.6) `manytalk mcp` is a supervisor, whose child builds its channel over
//! the pipe pair to its parent — its standard input carries the client's lines beside its parent's
//! control lines, which a demultiplexer separates and feeds (`crate::supervisor`) —, and whose
//! parent writes to its client through a channel's output; `Channel::over`, a reader
//! thread over any reader, is the tests'. The image's body runs unchanged either way. Its two
//! halves:
//!
//! - **The input** ([`Inbox`]): a reader thread — the host's watcher thread of C.3 — reads the
//!   lines, each without its line end, and queues them; blank lines are skipped, and a line longer
//!   than [`MAX_LINE`] is read to its end and dropped, and its place in the queue says so
//!   ([`Line::TooLong`], never the end of the input), so that the endpoint answers it as a parse
//!   error (`-32700`) and reads on; the drop is named on standard error. The image
//!   takes them one at a time through the host primitive `stdioReadLine` between its slices
//!   ([`Inbox::take`]). The input **ends** at the end of the reader (the client closed standard
//!   input: Windows' stop, and a supervisor's), when the termination flag is set (`SIGINT` or
//!   `SIGTERM`, [`mt_platform::on_termination`], the administrator's decision D127, and since
//!   slice WS-K38 `SIGHUP`: the queued
//!   lines are dropped then, since the client has gone), or when the output broke (the reader of
//!   standard output went away); [`Inbox::ended`] says which.
//! - **The output** ([`Outbox`]): the host primitive `stdioWriteLine` hands each message to a
//!   writer thread, which writes it with a line feed and flushes, so that a slow reader never
//!   holds up the interpreter; a message holding a line end is refused (MCP's stdio binding: no
//!   embedded newlines; `Json` renders none). [`Outbox::close`] lets the writer finish what was
//!   handed to it, within a deadline, at the stop.
//!
//! Nothing but the endpoint's messages reaches the output: the host's own messages and the
//! Transcript go to standard error ([`crate::host::HostSettings::transcript_to_stderr`]).
//!
//! **The trace** (`manytalk mcp --trace-file <file>`), when asked for, copies every line the
//! reader queued and every message the writer wrote to a file of its own, each on a line of its own
//! after the milliseconds since the channel's start and `<` (in) or `>` (out): what a client sent and
//! was answered, for reading a client's behaviour — whether it sends a `progressToken`, how it
//! probes the eras (ADR-035's "What the record does not settle") — and for a report. The file holds
//! whatever the messages hold, sources and print strings among them; it holds no token, since stdio
//! has none ([`Trace`]).

use std::collections::VecDeque;
use std::fs::File;
use std::io::{BufRead, Write};
#[cfg(test)]
use std::io::{BufReader, Read};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

/// The longest input line handed to the image, in bytes: a request body's bound over HTTP
/// (ADR-035 D.3's bounds), the same for stdio. A longer line is dropped and answered as a parse
/// error (the module documentation).
pub const MAX_LINE: usize = 1 << 20;

/// What [`Inbox::take`] answers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Line {
    /// The next line's bytes, without its line end.
    Text(Vec<u8>),
    /// A line longer than [`MAX_LINE`] was dropped here: its length in bytes. The input goes on.
    TooLong(usize),
    /// No line waits now.
    Waiting,
    /// The input has ended: nothing more comes.
    End,
}

/// How much of what the image has in hand it may still do: the answer to [`Inbox::owes`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Haste {
    /// All of it.
    None = 0,
    /// What writes. Evaluations and runs of tests end now: a signal came after the end of the input, or
    /// nobody reads the answers any more.
    Evaluations = 1,
    /// Nothing.
    AtOnce = 2,
}

/// How long the image may say nothing of the messages it took and has not done ([`Inbox::owes`])
/// before the host takes it for stuck. It says it with every message, and every 200 ms while one
/// takes long.
const SILENT_AT_WORK: Duration = Duration::from_secs(if cfg!(debug_assertions) { 180 } else { 60 });

/// Why the input ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ended {
    /// The reader reached its end: the client closed standard input.
    Input,
    /// The termination flag was set: `SIGINT` or `SIGTERM`, or `SIGHUP` (slice WS-K38).
    Signal,
    /// The output broke: its reader went away.
    Output,
}

/// One place of the input's queue: a line, or a line too long that was dropped.
enum Queued {
    Line(Vec<u8>),
    TooLong(usize),
}

/// What the input runs when a line is queued or the input ends ([`Inbox::set_waker`]).
pub type Waker = Box<dyn Fn() + Send + Sync>;

/// The channel's input: the lines the reader thread queued.
pub struct Inbox {
    lines: Mutex<VecDeque<Queued>>,
    end_of_input: AtomicBool,
    output_broken: Arc<AtomicBool>,
    termination: Option<&'static AtomicBool>,
    taken: AtomicU64,
    /// How many messages the image has taken and not done, and since when that is its last word
    /// ([`Inbox::owes`]).
    owed: Mutex<(usize, Instant)>,
    /// Evaluations end, though what writes goes on ([`Haste::Evaluations`]).
    hurried: AtomicBool,
    /// Slice WS-K89 (ADR-035's amendment): signals the serving process, which waits for its input
    /// without polling, whenever a line is queued or the reader's input ends.
    waker: Mutex<Option<Waker>>,
}

impl Inbox {
    /// The next line, [`Line::Waiting`] when none waits, or [`Line::End`] once the input ended
    /// (after the queued lines when the reader reached its end; at once on a signal or a broken
    /// output).
    pub fn take(&self) -> Line {
        if self
            .termination
            .is_some_and(|flag| flag.load(Ordering::Acquire))
            || self.output_broken.load(Ordering::Acquire)
        {
            return Line::End;
        }
        let mut lines = self.lines.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(queued) = lines.pop_front() {
            self.taken.fetch_add(1, Ordering::Relaxed);
            // At work from here on, before anybody sees the queue empty.
            self.owes(self.in_hand().max(1));
            return match queued {
                Queued::Line(line) => Line::Text(line),
                Queued::TooLong(length) => Line::TooLong(length),
            };
        }
        if self.end_of_input.load(Ordering::Acquire) {
            Line::End
        } else {
            Line::Waiting
        }
    }

    /// Why the input ended, or `None` while it goes on. A signal is named first, then a broken
    /// output, then the end of the reader once its queued lines were taken and what they ask is done
    /// ([`owes`](Self::owes)): what came before the end is answered, however long it takes, and the
    /// time for the stop counts from there.
    pub fn ended(&self) -> Option<Ended> {
        if self
            .termination
            .is_some_and(|flag| flag.load(Ordering::Acquire))
        {
            return Some(Ended::Signal);
        }
        if self.output_broken.load(Ordering::Acquire) {
            return Some(Ended::Output);
        }
        // The image's word is read with the queue locked, in the order of `take`.
        let lines = self.lines.lock().unwrap_or_else(PoisonError::into_inner);
        let done = lines.is_empty() && !self.is_at_work();
        (done && self.end_of_input.load(Ordering::Acquire)).then_some(Ended::Input)
    }

    /// The image's word on how many of the messages it took it has not done yet: what it put aside
    /// while a call takes long counts, which the queue no longer shows. None at the end of its work,
    /// before its stop, and where a call stands still that nothing will end. Answers how much of it the
    /// image may still do.
    pub fn owes(&self, count: usize) -> Haste {
        *self.owed.lock().unwrap_or_else(PoisonError::into_inner) = (count, Instant::now());
        self.haste()
    }

    fn haste(&self) -> Haste {
        if self
            .termination
            .is_some_and(|flag| flag.load(Ordering::Acquire))
            || self.output_broken.load(Ordering::Acquire)
        {
            Haste::AtOnce
        } else if self.hurried.load(Ordering::Acquire) {
            Haste::Evaluations
        } else {
            Haste::None
        }
    }

    /// The image could say nothing until now, for the host worked itself or a collection ran: its
    /// silence counts from here.
    pub fn excuse(&self) {
        self.owed.lock().unwrap_or_else(PoisonError::into_inner).1 = Instant::now();
    }

    /// How many messages the image has in hand.
    pub fn in_hand(&self) -> usize {
        self.owed.lock().unwrap_or_else(PoisonError::into_inner).0
    }

    fn is_at_work(&self) -> bool {
        let (count, said) = *self.owed.lock().unwrap_or_else(PoisonError::into_inner);
        count > 0 && said.elapsed() < SILENT_AT_WORK
    }

    /// How many lines the image took.
    pub fn taken(&self) -> u64 {
        self.taken.load(Ordering::Relaxed)
    }

    /// Sets what runs whenever a line is queued or the reader's input ends — the signal of the
    /// process that serves the endpoint, its event count raised (`mt_sched::Scheduler::
    /// signal_event`; slice WS-K89) —, or none. A line queued before is the serving process's first
    /// look's. The stop's other causes — a signal, a broken output — reach the process through
    /// the host loop, which sees them between its slices (`crate::mcp`).
    pub fn set_waker(&self, waker: Option<Waker>) {
        *self.waker.lock().unwrap_or_else(PoisonError::into_inner) = waker;
    }

    /// Runs the waker, if any.
    fn wake(&self) {
        if let Some(waker) = self
            .waker
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .as_ref()
        {
            waker();
        }
    }

    /// Queues `queued` and runs the waker with the queue still locked, so that whoever finds the
    /// line ([`take`](Self::take)) finds it signalled: the endpoint's backstop counts a line it
    /// finds unsignalled as a lost wake (slice WS-K89).
    fn push(&self, queued: Queued) {
        let mut lines = self.lines.lock().unwrap_or_else(PoisonError::into_inner);
        lines.push_back(queued);
        self.wake();
    }

    /// Ends the input (the reader's end), and runs the waker.
    fn end(&self) {
        let _lines = self.lines.lock().unwrap_or_else(PoisonError::into_inner);
        // While the input goes on an image that waits says nothing, an evaluation of its running.
        self.excuse();
        self.end_of_input.store(true, Ordering::Release);
        self.wake();
    }
}

/// Why a message was not handed to the output.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refused {
    /// The message holds a line feed or a carriage return.
    LineEnd,
    /// The output was closed.
    Closed,
}

/// The channel's output: a writer thread fed through a queue.
pub struct Outbox {
    sender: Mutex<Option<Sender<Vec<u8>>>>,
    finished: Mutex<Option<Receiver<()>>>,
    broken: Arc<AtomicBool>,
    written: Arc<AtomicU64>,
}

impl Outbox {
    /// Hands one message to the writer thread, which writes it with a line feed. A message
    /// holding a line end is refused, and so is any once the output is closed; a message handed
    /// to an output whose reader went away is dropped quietly (the input then ends,
    /// [`Ended::Output`]).
    pub fn write_line(&self, message: &[u8]) -> Result<(), Refused> {
        if message.iter().any(|b| *b == b'\n' || *b == b'\r') {
            return Err(Refused::LineEnd);
        }
        let sender = self.sender.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(sender) = sender.as_ref() else {
            return Err(Refused::Closed);
        };
        // A writer thread that ended (its reader went away) drops the message.
        let _ = sender.send(message.to_vec());
        Ok(())
    }

    /// Closes the output: the writer thread writes what it was handed and ends, waited for at
    /// most `deadline`. Answers whether it finished in time.
    pub fn close(&self, deadline: Duration) -> bool {
        drop(
            self.sender
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .take(),
        );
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

    /// How many messages the writer thread wrote.
    pub fn written(&self) -> u64 {
        self.written.load(Ordering::Relaxed)
    }

    /// Whether the output's reader went away.
    pub fn is_broken(&self) -> bool {
        self.broken.load(Ordering::Acquire)
    }
}

/// The channel's trace (the module documentation): each line in and out, after the milliseconds
/// since the start and its direction. A write that fails ends the trace, never the channel.
pub struct Trace {
    file: Mutex<Option<File>>,
    origin: Instant,
}

impl Trace {
    /// A trace into `file`.
    pub fn into(file: File) -> Arc<Trace> {
        Arc::new(Trace {
            file: Mutex::new(Some(file)),
            origin: Instant::now(),
        })
    }

    /// Notes one line: `direction` `<` for a line read, `>` for a message written.
    pub(crate) fn note(&self, direction: char, line: &[u8]) {
        let mut file = self.file.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(out) = file.as_mut() else {
            return;
        };
        let millis = self.origin.elapsed().as_millis();
        // One write a line: a reader of the file never meets half of one.
        let mut whole = format!("{millis} {direction} ").into_bytes();
        whole.extend_from_slice(line);
        whole.push(b'\n');
        let written = out.write_all(&whole).and_then(|()| out.flush());
        if written.is_err() {
            *file = None;
        }
    }
}

/// Notes `line` in `trace`, when there is one.
fn trace(trace: Option<&Arc<Trace>>, direction: char, line: &[u8]) {
    if let Some(trace) = trace {
        trace.note(direction, line);
    }
}

/// The line channel: its input and its output (the module documentation).
pub struct Channel {
    /// The input.
    pub input: Inbox,
    /// The output.
    pub output: Outbox,
}

impl std::fmt::Debug for Channel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Channel")
            .field("taken", &self.input.taken())
            .field("ended", &self.input.ended())
            .field("written", &self.output.written())
            .finish()
    }
}

impl Channel {
    /// A channel over `reader` and `writer`, its two threads started; `termination`, when given,
    /// is the flag whose setting ends the input at once (`SIGHUP`, `SIGINT` and `SIGTERM`);
    /// `traced`, when given, the trace every line in and out is copied to. Since slice WS-RJ2 the
    /// command's channels are [`fed`](Channel::fed) — the supervised child's from its parent's
    /// pipe, the parent's output to its client —, and this one is the tests'.
    #[cfg(test)]
    pub fn over<R, W>(
        reader: R,
        writer: W,
        termination: Option<&'static AtomicBool>,
        traced: Option<Arc<Trace>>,
    ) -> Arc<Self>
    where
        R: Read + Send + 'static,
        W: Write + Send + 'static,
    {
        let channel = Channel::writing(writer, termination, traced.clone());
        let reading = Arc::clone(&channel);
        let started = std::thread::Builder::new()
            .name("mcp-input".to_string())
            .spawn(move || read_lines(reader, &reading.input, traced.as_ref()));
        if started.is_err() {
            errln!("manytalk mcp: cannot read standard input; the session ends");
            channel.input.end_of_input.store(true, Ordering::Release);
        }
        channel
    }

    /// A channel whose input is fed from outside, line by line, through the answered [`Feeder`]
    /// instead of a reader thread (slice WS-RJ2: a supervised child, whose standard input carries
    /// its parent's control lines beside the client's messages, and the supervisor's own output to
    /// its client; `crate::supervisor`), and whose output is `writer`'s, as
    /// `over` makes it (the tests'), `traced` the trace of what it writes.
    pub fn fed<W>(
        writer: W,
        termination: Option<&'static AtomicBool>,
        traced: Option<Arc<Trace>>,
    ) -> (Arc<Self>, Feeder)
    where
        W: Write + Send + 'static,
    {
        let channel = Channel::writing(writer, termination, traced);
        let feeder = Feeder {
            channel: Arc::clone(&channel),
        };
        (channel, feeder)
    }

    /// The channel with its writer thread started and no reader.
    fn writing<W>(
        writer: W,
        termination: Option<&'static AtomicBool>,
        traced: Option<Arc<Trace>>,
    ) -> Arc<Self>
    where
        W: Write + Send + 'static,
    {
        let broken = Arc::new(AtomicBool::new(false));
        let written = Arc::new(AtomicU64::new(0));
        let (sender, messages) = mpsc::channel::<Vec<u8>>();
        let (done, finished) = mpsc::channel::<()>();
        let channel = Arc::new(Channel {
            input: Inbox {
                lines: Mutex::new(VecDeque::new()),
                end_of_input: AtomicBool::new(false),
                output_broken: Arc::clone(&broken),
                termination,
                taken: AtomicU64::new(0),
                owed: Mutex::new((0, Instant::now())),
                hurried: AtomicBool::new(false),
                waker: Mutex::new(None),
            },
            output: Outbox {
                sender: Mutex::new(Some(sender)),
                finished: Mutex::new(Some(finished)),
                broken: Arc::clone(&broken),
                written: Arc::clone(&written),
            },
        });
        let started = std::thread::Builder::new()
            .name("mcp-output".to_string())
            .spawn(move || {
                write_lines(writer, &messages, &broken, &written, traced.as_ref());
                let _ = done.send(());
            });
        if started.is_err() {
            errln!("manytalk mcp: cannot write standard output; the session ends");
            channel.output.broken.store(true, Ordering::Release);
        }
        channel
    }
}

/// The input side of a [`Channel::fed`] channel: what its reader thread would queue, handed in by
/// the caller — a supervised child's demultiplexer of its standard input (slice WS-RJ2).
pub struct Feeder {
    channel: Arc<Channel>,
}

impl Feeder {
    /// Queues one line, its line end dropped; a blank line is skipped, as the reader skips it.
    pub fn line(&self, mut line: Vec<u8>) {
        while line.last().is_some_and(|b| *b == b'\n' || *b == b'\r') {
            line.pop();
        }
        if !line.iter().all(u8::is_ascii_whitespace) {
            self.channel.input.push(Queued::Line(line));
        }
    }

    /// Queues the place of a line longer than [`MAX_LINE`] that was dropped (its length).
    pub fn too_long(&self, length: usize) {
        self.channel.input.push(Queued::TooLong(length));
    }

    /// Ends the input: the reader's end.
    pub fn end(&self) {
        self.channel.input.end();
    }

    /// Evaluations and runs of tests are to end, and what writes goes on.
    pub fn hurry(&self) {
        self.channel.input.hurried.store(true, Ordering::Release);
        self.channel.input.wake();
    }
}

/// The reader thread's loop (the tests' `Channel::over`): every line queued, each without its line
/// end, blank lines skipped, an overlong one's place kept as [`Queued::TooLong`]; the end of the
/// input marked at the reader's end or at a read error.
#[cfg(test)]
fn read_lines<R: Read>(reader: R, inbox: &Inbox, traced: Option<&Arc<Trace>>) {
    let mut reader = BufReader::new(reader);
    loop {
        match read_line(&mut reader, MAX_LINE) {
            Ok(Some(Read1::Line(mut line))) => {
                while line.last().is_some_and(|b| *b == b'\n' || *b == b'\r') {
                    line.pop();
                }
                if !line.iter().all(u8::is_ascii_whitespace) {
                    trace(traced, '<', &line);
                    inbox.push(Queued::Line(line));
                }
            }
            Ok(Some(Read1::TooLong(length))) => {
                errln!(
                    "manytalk mcp: an input line of {length} bytes is longer than {MAX_LINE}; it is dropped and answered as a parse error"
                );
                trace(
                    traced,
                    '<',
                    format!("(a line of {length} bytes, dropped)").as_bytes(),
                );
                inbox.push(Queued::TooLong(length));
            }
            Ok(None) | Err(_) => break,
        }
    }
    inbox.end();
}

/// One read of [`read_line`].
pub(crate) enum Read1 {
    /// A line, its line feed included when it had one.
    Line(Vec<u8>),
    /// A line longer than the limit, read to its end and dropped: its length.
    TooLong(usize),
}

/// The next line of `reader`, at most `limit` bytes kept: `None` at the end of the input.
pub(crate) fn read_line<R: BufRead>(
    reader: &mut R,
    limit: usize,
) -> std::io::Result<Option<Read1>> {
    let mut line = Vec::new();
    let mut length = 0usize;
    loop {
        let buffer = match reader.fill_buf() {
            Ok(buffer) => buffer,
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(error),
        };
        if buffer.is_empty() {
            return Ok(match length {
                0 => None,
                _ if length > limit => Some(Read1::TooLong(length)),
                _ => Some(Read1::Line(line)),
            });
        }
        let (part, ends) = match buffer.iter().position(|b| *b == b'\n') {
            Some(at) => (&buffer[..=at], true),
            None => (buffer, false),
        };
        let taken = part.len();
        length += taken;
        if length <= limit + 1 {
            line.extend_from_slice(part);
        } else {
            line = Vec::new();
        }
        reader.consume(taken);
        if ends {
            return Ok(Some(if length > limit + 1 {
                Read1::TooLong(length - 1)
            } else {
                Read1::Line(line)
            }));
        }
    }
}

/// The writer thread's loop: each message written with a line feed and flushed; at a write error
/// the output is marked broken and the rest dropped.
fn write_lines<W: Write>(
    mut writer: W,
    messages: &Receiver<Vec<u8>>,
    broken: &AtomicBool,
    written: &AtomicU64,
    traced: Option<&Arc<Trace>>,
) {
    for message in messages {
        let done = writer
            .write_all(&message)
            .and_then(|()| writer.write_all(b"\n"))
            .and_then(|()| writer.flush());
        if done.is_err() {
            broken.store(true, Ordering::Release);
            return;
        }
        trace(traced, '>', &message);
        written.fetch_add(1, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;
    use std::time::Instant;

    /// A writer the tests read back.
    #[derive(Clone, Default)]
    struct Sink(Arc<Mutex<Vec<u8>>>);

    impl Write for Sink {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(bytes);
            Ok(bytes.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    /// A writer whose reader went away.
    struct Gone;

    impl Write for Gone {
        fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
            Err(std::io::ErrorKind::BrokenPipe.into())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    fn until_ended(inbox: &Inbox) -> Vec<Line> {
        let deadline = Instant::now() + Duration::from_secs(10);
        let mut lines = Vec::new();
        loop {
            let line = inbox.take();
            match line {
                Line::Waiting => {
                    assert!(Instant::now() < deadline, "the input never ended");
                    std::thread::yield_now();
                }
                Line::End => return lines,
                line => lines.push(line),
            }
        }
    }

    #[test]
    fn every_line_queued_and_the_inputs_end_run_the_waker_with_the_line_already_there() {
        // Slice WS-K89: the serving process waits for its input without polling; the feeder
        // signals it for every line, an overlong line's place and the end — a blank line, which
        // is never queued, signals nothing —, and a line is in the queue when its signal runs.
        let (channel, feeder) = Channel::fed(Sink::default(), None, None);
        let seen = Arc::new(Mutex::new(Vec::new()));
        let observed = Arc::clone(&seen);
        let input = Arc::clone(&channel);
        // The waker runs with the queue locked: what it records is the queue's length then.
        channel.input.set_waker(Some(Box::new(move || {
            let queued = input.input.lines.try_lock().map(|_| ()).is_err();
            observed.lock().unwrap().push(queued);
        })));
        feeder.line(b"{\"a\":1}\n".to_vec());
        feeder.line(b"   \n".to_vec());
        feeder.too_long(MAX_LINE + 1);
        feeder.end();
        assert_eq!(
            *seen.lock().unwrap(),
            [true, true, true],
            "a line, an overlong line's place and the end; each with the queue held"
        );
        assert_eq!(channel.input.take(), Line::Text(b"{\"a\":1}".to_vec()));
        channel.input.set_waker(None);
        feeder.line(b"{}".to_vec());
        assert_eq!(seen.lock().unwrap().len(), 3, "no waker, nothing runs");
    }

    #[test]
    fn the_lines_arrive_without_their_line_ends_and_the_end_follows_them() {
        let input = b"{\"a\":1}\r\n\n   \n{\"b\":2}\n{\"c\":3}".to_vec();
        let channel = Channel::over(Cursor::new(input), Sink::default(), None, None);
        assert_eq!(
            until_ended(&channel.input),
            vec![
                Line::Text(b"{\"a\":1}".to_vec()),
                Line::Text(b"{\"b\":2}".to_vec()),
                Line::Text(b"{\"c\":3}".to_vec()),
            ]
        );
        channel.input.owes(0);
        assert_eq!(channel.input.ended(), Some(Ended::Input));
        assert_eq!(channel.input.taken(), 3);
    }

    #[test]
    fn the_input_ends_once_what_the_image_took_is_done() {
        // The stop's time counts from the end: not while the last line's call goes on, nor while
        // lines wait in the image that it took from the queue beside a call.
        let (channel, feeder) = Channel::fed(Sink::default(), None, None);
        let input = &channel.input;
        feeder.line(b"{\"a\":1}".to_vec());
        feeder.line(b"{\"b\":2}".to_vec());
        feeder.end();
        assert_eq!(input.ended(), None, "two lines wait");
        assert!(matches!(input.take(), Line::Text(_)));
        assert!(matches!(input.take(), Line::Text(_)));
        assert_eq!(input.take(), Line::End);
        assert_eq!((input.in_hand(), input.ended()), (1, None), "at work");
        input.owes(2);
        assert!(input.ended().is_none(), "one is put aside");
        input.owes(0);
        assert_eq!(input.ended(), Some(Ended::Input));
        // An image that says nothing for so long is stuck.
        *input.owed.lock().unwrap() = (1, Instant::now() - SILENT_AT_WORK);
        assert_eq!(input.ended(), Some(Ended::Input));
        // Unless it could say nothing.
        input.excuse();
        assert_eq!((input.in_hand(), input.ended()), (1, None));
    }

    #[test]
    fn an_overlong_line_becomes_an_empty_text_and_the_next_one_arrives() {
        let mut reader = Cursor::new(b"0123456789\nabc\n0123456789".to_vec());
        assert!(matches!(
            read_line(&mut reader, 4),
            Ok(Some(Read1::TooLong(10)))
        ));
        assert!(matches!(read_line(&mut reader, 4), Ok(Some(Read1::Line(l))) if l == b"abc\n"));
        assert!(matches!(
            read_line(&mut reader, 4),
            Ok(Some(Read1::TooLong(10)))
        ));
        assert!(read_line(&mut reader, 4).unwrap().is_none());
        // Exactly the limit is kept.
        let mut reader = Cursor::new(b"abcd\nabcd".to_vec());
        assert!(matches!(read_line(&mut reader, 4), Ok(Some(Read1::Line(l))) if l == b"abcd\n"));
        assert!(matches!(read_line(&mut reader, 4), Ok(Some(Read1::Line(l))) if l == b"abcd"));
    }

    #[test]
    fn a_line_too_long_keeps_its_place_and_the_input_goes_on() {
        // M1 of the slice's review: a dropped line is never the end of the input.
        let mut input = vec![b'x'; MAX_LINE + 5];
        input.extend_from_slice(b"\n{\"after\":1}\n");
        let channel = Channel::over(Cursor::new(input), Sink::default(), None, None);
        assert_eq!(
            until_ended(&channel.input),
            vec![
                Line::TooLong(MAX_LINE + 5),
                Line::Text(b"{\"after\":1}".to_vec())
            ]
        );
    }

    #[test]
    fn a_signal_ends_the_input_at_once() {
        static FLAG: AtomicBool = AtomicBool::new(false);
        let (reader, _keep) = std::io::pipe().unwrap();
        let channel = Channel::over(reader, Sink::default(), Some(&FLAG), None);
        assert_eq!(channel.input.take(), Line::Waiting);
        assert_eq!(channel.input.ended(), None);
        FLAG.store(true, Ordering::Release);
        assert_eq!(channel.input.take(), Line::End);
        assert_eq!(channel.input.haste(), Haste::AtOnce);
        assert_eq!(channel.input.ended(), Some(Ended::Signal));
    }

    #[test]
    fn messages_are_written_one_a_line_and_a_line_end_is_refused() {
        let sink = Sink::default();
        let traced = mt_scratch::path("manytalk-trace");
        let trace_file = File::create(&traced).unwrap();
        let channel = Channel::over(
            Cursor::new(b"{\"in\":1}\n".to_vec()),
            sink.clone(),
            None,
            Some(Trace::into(trace_file)),
        );
        let deadline = Instant::now() + Duration::from_secs(10);
        while channel.input.take() != Line::Text(b"{\"in\":1}".to_vec()) {
            assert!(Instant::now() < deadline);
            std::thread::yield_now();
        }
        channel.output.write_line(b"{\"id\":1}").unwrap();
        channel.output.write_line(b"{\"id\":2}").unwrap();
        assert_eq!(
            channel.output.write_line(b"{\"id\":\n3}"),
            Err(Refused::LineEnd)
        );
        assert!(channel.output.close(Duration::from_secs(10)));
        assert_eq!(&*sink.0.lock().unwrap(), b"{\"id\":1}\n{\"id\":2}\n");
        assert_eq!(channel.output.written(), 2);
        assert_eq!(channel.output.write_line(b"{}"), Err(Refused::Closed));
        // The trace holds the line in and both messages out, each after its time and direction.
        let text = std::fs::read_to_string(&traced).unwrap();
        let lines: Vec<&str> = text
            .lines()
            .map(|line| line.split_once(' ').unwrap().1)
            .collect();
        assert_eq!(lines, ["< {\"in\":1}", "> {\"id\":1}", "> {\"id\":2}"]);
    }

    #[test]
    fn an_output_whose_reader_went_away_ends_the_input() {
        let (reader, _keep) = std::io::pipe().unwrap();
        let channel = Channel::over(reader, Gone, None, None);
        channel.output.write_line(b"{}").unwrap();
        let deadline = Instant::now() + Duration::from_secs(10);
        while !channel.output.is_broken() {
            assert!(Instant::now() < deadline);
            std::thread::yield_now();
        }
        assert_eq!(channel.input.take(), Line::End);
        assert_eq!(channel.input.haste(), Haste::AtOnce);
        assert_eq!(channel.input.ended(), Some(Ended::Output));
    }
}
