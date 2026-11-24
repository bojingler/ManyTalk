//! Supervision (ADR-035 J.6, J.9; the administrator's decision D122: J4 (a), J5 (b); slice
//! WS-RJ2): `manytalk mcp` runs its image in a child process of the same binary and restarts it
//! when it crashes or hangs, and `manytalk serve --project --mcp` does the same while it holds the
//! listening socket and both tokens across the restart.
//!
//! # Two processes of one binary
//!
//! The process the client or the person starts is the **parent**. It re-executes its own binary
//! ([`std::env::current_exe`]) with the same arguments and [`ENV`] set to `mcp` or `serve`, and
//! that **child** runs the body (`crate::mcp::body`, WS-MC1b's seam; `serve`'s body likewise). The
//! parent holds what outlives an image: the client's channel, the project's lock, the signals,
//! `--trace-file`, and under `serve` the listening socket, the tokens and their files. The child
//! takes none of them, ignores `SIGHUP`, `SIGINT` and `SIGTERM` — D127's handler, its flag unread:
//! a terminal's Ctrl-C reaches the whole process group, and the parent decides — and stops when
//! its standard input ends, so that a parent's death leaves no image behind.
//!
//! # The pipe pair
//!
//! The child's standard input and output carry lines with a two-byte prefix ([`Frame`]): `m ` a
//! message (the client's, or one for it), `t ` the length of a client's line that was too long
//! and dropped, `c ` a control line (JSON), `h ` a health line (JSON). The first line to a child
//! is `c {"start":…}` — under `serve` with the tokens, the port and the greeting, through the pipe
//! and never on a command line —; the child answers `c {"ready":…}` once it serves, naming the
//! unit its change journal recovered to, and `c {"stopped":…}` at a clean stop. The child's
//! standard error is the parent's.
//!
//! # The watchdog (J.6)
//!
//! The child's reporter thread writes a health line every [`HEALTH_EVERY`]: the body's phase, its
//! slices, how long ago the last ended ([`crate::mcp::HostProgress`]) and whether a safepoint round
//! — a collection — is open. The parent takes the child for hung ([`Watch::verdict`]) when no
//! line came for [`SILENCE_LIMIT`]; while it serves, when no slice ended for [`SLICE_LIMIT`] and
//! no round is open ([`ROUND_LIMIT`] while one is); and when a request got no answer within its own
//! deadline ([`Tracker`]): [`BROWSING_LIMIT`] for a browsing call, `evaluate`'s `timeoutSeconds`
//! and [`MARGIN`], `run_tests`' cap and [`MARGIN`], a call naming a workspace counted from the
//! answer to the call before it in that workspace; every deadline held while the child builds or
//! loads and while a request of the server's to the client is unanswered, and extended by a
//! progress notification for its call.
//!
//! # A crash or a hang
//!
//! A child that exits without its `stopped` line, or a hung one, is killed ([`Child::kill`]:
//! `SIGKILL`, `TerminateProcess` on Windows) and waited for, and a new child starts: its body
//! opens the change journal, which recovers the session to the last closed unit (J.4), and
//! serves. The requests the old child had in flight are answered by the parent once the new child
//! is ready ([`answer_line`]): a `tools/call` with a tool error, tag `restarted`, any other request
//! with JSON-RPC's internal error. A legacy client's `initialize` and `notifications/initialized`
//! reach the new child first, the response to the parent's copy swallowed, so that its session
//! goes on. [`RESTARTS`] restarts within [`RESTART_WINDOW`] stop the restarting: the requests in
//! flight are answered so, and the parent exits 1. A first child that never got ready is no
//! restart: its status is the command's. A child whose parent vanished without a word — killed,
//! crashed — ends at once, with no clean stop, as a killed `manytalk mcp` always ended; every
//! orderly stop is a control line.
//!
//! # The held port (`serve --project --mcp`, J5 (b))
//!
//! The parent binds 127.0.0.1:`<port>` once and keeps it, with both tokens, across every restart
//! ([`serve_http`]). Each child binds a private listener on 127.0.0.1 at a free port, which its
//! host adopts into `mt-net` with a **greeting** — a secret of 16 bytes of entropy, fresh for each
//! child, handed to it in the start line —, written on every connection it accepts before the image
//! reads anything (`mt_net::ServicePool::adopt_listener`). The parent accepts each connection on
//! the held port, waits for a child that serves, connects to its private port and forwards nothing
//! before it read the greeting and compared it in constant time; then it copies the bytes both
//! ways, a half-close passed on, so that a closed stream still cancels its request. A `POST /mcp`
//! whose child died before a byte of its response came back is answered by the parent once the next
//! child serves, or the restarting stopped; its own deadline is watched there. Standard library
//! alone: no foreign function, the same code on every system.

use std::collections::{BTreeSet, VecDeque};
use std::ffi::OsString;
use std::io::{BufReader, Read, Write};
use std::process::{Child, ChildStdin, Command, ExitCode, ExitStatus, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use crate::channel::{self, Channel, Feeder, MAX_LINE, Read1, Trace};
use crate::journal::Value;
use crate::journal::json;
use crate::mcp::{HostProgress, Phase};

/// The environment variable that makes a process a supervised child: `mcp` or `serve`, the
/// command whose body it runs. The parent sets it; nothing else should.
pub const ENV: &str = "MANYTALK_SUPERVISED";

/// Debug builds — the tests run them under load, Claude Code does not — have three times as long
/// for every limit of the watchdog.
const SCALE: u32 = if cfg!(debug_assertions) { 3 } else { 1 };

/// How often the child writes a health line.
pub const HEALTH_EVERY: Duration = Duration::from_millis(200);
/// No line at all from the child for this long: hung.
pub const SILENCE_LIMIT: Duration = Duration::from_secs(5 * SCALE as u64);
/// While it serves, no slice of its host loop ended for this long, and no round open: hung.
pub const SLICE_LIMIT: Duration = Duration::from_secs(10 * SCALE as u64);
/// As [`SLICE_LIMIT`] while a safepoint round — a collection's pause — is open.
pub const ROUND_LIMIT: Duration = Duration::from_secs(120 * SCALE as u64);
/// A browsing call's deadline (J.6: 30 seconds).
pub const BROWSING_LIMIT: Duration = Duration::from_secs(30 * SCALE as u64);
/// What `evaluate`'s and `run_tests`' deadlines add to their own limits.
pub const MARGIN: Duration = Duration::from_secs(30 * SCALE as u64);
/// `evaluate`'s limit when the call names none (E.4: 60 seconds).
const EVALUATE_DEFAULT: Duration = Duration::from_secs(60);
/// How many restarts within [`RESTART_WINDOW`] stop the restarting (J.6).
pub const RESTARTS: usize = 3;
/// The window [`RESTARTS`] counts in: ten minutes.
pub const RESTART_WINDOW: Duration = Duration::from_secs(600);
/// How long a child waits for its start line.
const START_LIMIT: Duration = Duration::from_secs(30);
/// The longest line from a child: the image's replies are bounded (E.6), far below it.
const CHILD_LINE: usize = 64 << 20;

/// Which command's body a child runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// `manytalk mcp`'s.
    Mcp,
    /// `manytalk serve --project --mcp`'s.
    Serve,
}

impl Role {
    /// The value of [`ENV`].
    pub fn name(self) -> &'static str {
        match self {
            Role::Mcp => "mcp",
            Role::Serve => "serve",
        }
    }
}

/// The role this process plays as a supervised child, read from [`ENV`]; `None` for the process
/// a person or a client started.
pub fn child_role() -> Option<Role> {
    match std::env::var(ENV).ok().as_deref() {
        Some("mcp") => Some(Role::Mcp),
        Some("serve") => Some(Role::Serve),
        _ => None,
    }
}

// ----------------------------------------------------------------------------------------------
// The frames of the pipe pair.

const MESSAGE: &[u8] = b"m ";
const TOO_LONG: &[u8] = b"t ";
const CONTROL: &[u8] = b"c ";
const HEALTH: &[u8] = b"h ";

/// One line of the pipe pair, its prefix read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Frame {
    /// `m `: a message.
    Message(Vec<u8>),
    /// `t `: the length of a client's line too long, which the parent dropped.
    TooLong(usize),
    /// `c `: a control line.
    Control(Value),
    /// `h `: a health line.
    Health(Value),
}

impl Frame {
    /// Reads one line (its line end dropped); `None` for a line no frame starts.
    pub(crate) fn read(line: &[u8]) -> Option<Frame> {
        let (prefix, rest) = (line.get(..2)?, &line[2..]);
        match prefix {
            MESSAGE => Some(Frame::Message(rest.to_vec())),
            TOO_LONG => std::str::from_utf8(rest)
                .ok()?
                .trim()
                .parse()
                .ok()
                .map(Frame::TooLong),
            CONTROL => json::parse(rest).ok().map(Frame::Control),
            HEALTH => json::parse(rest).ok().map(Frame::Health),
            _ => None,
        }
    }
}

/// Drops a line's line end.
fn trimmed(mut line: Vec<u8>) -> Vec<u8> {
    while line.last().is_some_and(|b| *b == b'\n' || *b == b'\r') {
        line.pop();
    }
    line
}

/// A child's standard output, shared by its channel's writer thread, its reporter and its control
/// lines: each frame written whole under the lock.
#[derive(Clone)]
pub(crate) struct FramedOut {
    out: Arc<Mutex<Box<dyn Write + Send>>>,
    broken: Arc<AtomicBool>,
}

impl FramedOut {
    /// Over this process's standard output.
    pub(crate) fn stdout() -> FramedOut {
        FramedOut::over(Box::new(std::io::stdout()))
    }

    fn over(out: Box<dyn Write + Send>) -> FramedOut {
        FramedOut {
            out: Arc::new(Mutex::new(out)),
            broken: Arc::new(AtomicBool::new(false)),
        }
    }

    fn frame(&self, prefix: &[u8], line: &[u8]) -> std::io::Result<()> {
        let mut out = self.out.lock().unwrap_or_else(PoisonError::into_inner);
        let written = out
            .write_all(prefix)
            .and_then(|()| out.write_all(line))
            .and_then(|()| out.write_all(b"\n"))
            .and_then(|()| out.flush());
        if written.is_err() {
            self.broken.store(true, Ordering::Release);
        }
        written
    }

    /// Writes a control line.
    pub(crate) fn control(&self, value: &Value) {
        let _ = self.frame(CONTROL, json::render(value).as_bytes());
    }

    fn health(&self, value: &Value) -> std::io::Result<()> {
        self.frame(HEALTH, json::render(value).as_bytes())
    }

    /// A writer for the child's channel: each line written becomes a message frame.
    pub(crate) fn messages(&self) -> MessageWriter {
        MessageWriter {
            out: self.clone(),
            buffer: Vec::new(),
        }
    }
}

/// The child channel's writer ([`FramedOut::messages`]): what the channel's writer thread writes —
/// a message, its line feed, a flush — sent as one message frame per line.
pub(crate) struct MessageWriter {
    out: FramedOut,
    buffer: Vec<u8>,
}

impl Write for MessageWriter {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.buffer.extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        while let Some(at) = self.buffer.iter().position(|b| *b == b'\n') {
            let line: Vec<u8> = self.buffer.drain(..=at).collect();
            self.out.frame(MESSAGE, &line[..line.len() - 1])?;
        }
        Ok(())
    }
}

// ----------------------------------------------------------------------------------------------
// The child's side.

/// The flag D127's handler sets in a child; nothing reads it (the parent decides).
static IGNORED: AtomicBool = AtomicBool::new(false);

/// The flag the parent's `stop` control line sets in a child: its channel's input ends at once,
/// as a signal ends it (the signal's limit for the stop, `crate::mcp::STOP_AFTER_SIGNAL`).
pub(crate) static CHILD_STOP: AtomicBool = AtomicBool::new(false);

/// What a child's control lines from its parent do, besides the start.
#[derive(Clone, Default)]
pub(crate) struct ChildControl {
    /// Set by `{"stop":…}`.
    pub stop: Arc<AtomicBool>,
}

/// A child's link to its parent: its framed standard output, the start line, its controls.
pub(crate) struct ChildLink {
    /// The start line's object.
    pub start: Value,
    /// The child's standard output.
    pub out: FramedOut,
    /// What the control lines set.
    pub control: ChildControl,
}

/// The child's start: D127's handler installed with its flag unread, its standard input read by
/// a demultiplexer thread — messages to `feeder` when there is one (an `mcp` child), control lines
/// to [`ChildControl`] — and the start line waited for.
pub(crate) fn child_start(feeder: Option<Feeder>) -> Result<ChildLink, String> {
    if cfg!(unix) && !mt_platform::on_termination(&IGNORED) {
        errln!("manytalk: the supervised child cannot ignore SIGHUP, SIGINT and SIGTERM");
    }
    let out = FramedOut::stdout();
    let control = ChildControl::default();
    let (started, start) = mpsc::channel::<Value>();
    let stop = Arc::clone(&control.stop);
    let spawned = std::thread::Builder::new()
        .name("supervised-input".to_string())
        .spawn(move || demultiplex(std::io::stdin(), feeder.as_ref(), &started, &stop));
    if spawned.is_err() {
        return Err("cannot read the parent's pipe".to_string());
    }
    let start = start
        .recv_timeout(START_LIMIT)
        .map_err(|_| "no start line came from the supervisor".to_string())?;
    Ok(ChildLink {
        start,
        out,
        control,
    })
}

/// The child's demultiplexer: every line of its standard input read, its frame handed on; the end
/// of the input (the parent closed the pipe, or died) ends the channel's input and stops.
fn demultiplex<R: Read>(
    reader: R,
    feeder: Option<&Feeder>,
    started: &Sender<Value>,
    stop: &AtomicBool,
) {
    let mut reader = BufReader::new(reader);
    let mut told = false;
    loop {
        match channel::read_line(&mut reader, MAX_LINE + MESSAGE.len()) {
            Ok(Some(Read1::Line(line))) => match Frame::read(&trimmed(line)) {
                Some(Frame::Message(message)) => {
                    if let Some(feeder) = feeder {
                        feeder.line(message);
                    }
                }
                Some(Frame::TooLong(length)) => {
                    if let Some(feeder) = feeder {
                        feeder.too_long(length);
                    }
                }
                Some(Frame::Control(value)) => {
                    if let Some(start) = value.get("start") {
                        let _ = started.send(start.clone());
                    } else if let Some(how) = value.get("stop") {
                        // The parent's word: a signal's stop ends the input at once, the end
                        // of the client's input after what was queued.
                        told = true;
                        if how.as_str() == Some("signal") {
                            CHILD_STOP.store(true, Ordering::Release);
                        }
                        stop.store(true, Ordering::Release);
                        if let Some(feeder) = feeder {
                            feeder.end();
                        }
                    }
                }
                Some(Frame::Health(_)) | None => {}
            },
            Ok(Some(Read1::TooLong(length))) => {
                if let Some(feeder) = feeder {
                    feeder.too_long(length.saturating_sub(MESSAGE.len()));
                }
            }
            Ok(None) | Err(_) => break,
        }
    }
    if !told {
        // The parent is gone without a word — killed or crashed —: the image ends at once, as its
        // parent did, with no clean stop, as a killed `manytalk mcp` or `serve` always ended (the
        // journal keeps no stop line, so the next start recovers the session, J.4); a child left
        // stopping would write on while the next start takes the project.
        errln!("manytalk: the supervising process is gone; the image ends at once");
        std::process::exit(1);
    }
    stop.store(true, Ordering::Release);
    if let Some(feeder) = feeder {
        feeder.end();
    }
}

/// Starts the child's reporter thread: a health line every [`HEALTH_EVERY`] from `progress`, and
/// the `ready` line once the body serves; it ends when the body stopped or the parent is gone.
pub(crate) fn report_health(
    out: &FramedOut,
    progress: &Arc<HostProgress>,
    ready_extra: Vec<(String, Value)>,
) {
    let out = out.clone();
    let progress = Arc::clone(progress);
    let _ = std::thread::Builder::new()
        .name("supervised-health".to_string())
        .spawn(move || {
            let mut ready = false;
            loop {
                let reading = progress.reading();
                if !ready && reading.phase == Phase::Serving {
                    ready = true;
                    let mut fields = vec![(
                        "unit".to_string(),
                        progress.recovered_unit().map_or(Value::Null, Value::count),
                    )];
                    fields.extend(ready_extra.iter().cloned());
                    out.control(&Value::object([("ready", Value::Object(fields))]));
                }
                let line = Value::object([
                    ("phase", Value::str(phase_name(reading.phase))),
                    ("slices", Value::count(reading.slices)),
                    (
                        "sinceSlice",
                        reading
                            .since_last_slice
                            .map_or(Value::Null, |d| Value::count(d.as_millis())),
                    ),
                    ("round", Value::Bool(reading.round_open)),
                ]);
                if out.health(&line).is_err() || reading.phase == Phase::Stopped {
                    return;
                }
                std::thread::sleep(HEALTH_EVERY);
            }
        });
}

fn phase_name(phase: Phase) -> &'static str {
    match phase {
        Phase::Starting => "starting",
        Phase::Building => "building",
        Phase::Loading => "loading",
        Phase::Serving => "serving",
        Phase::Stopping => "stopping",
        Phase::Stopped => "stopped",
    }
}

fn phase_of(name: &str) -> Phase {
    match name {
        "building" => Phase::Building,
        "loading" => Phase::Loading,
        "serving" => Phase::Serving,
        "stopping" => Phase::Stopping,
        "stopped" => Phase::Stopped,
        _ => Phase::Starting,
    }
}

/// The `manytalk mcp` child: the body over a channel fed from the parent's pipe (WS-MC1b's seam),
/// its health reported, its stop told.
pub(crate) fn mcp_child(
    config: impl FnOnce(&Value) -> Result<crate::mcp::Body, String>,
) -> ExitCode {
    let out = FramedOut::stdout();
    let (channel, feeder) = Channel::fed(out.messages(), Some(&CHILD_STOP), None);
    let link = match child_start(Some(feeder)) {
        Ok(link) => link,
        Err(message) => {
            errln!("manytalk mcp: {message}");
            return ExitCode::from(1);
        }
    };
    let body = match config(&link.start) {
        Ok(body) => body,
        Err(message) => {
            errln!("manytalk mcp: {message}");
            return ExitCode::from(1);
        }
    };
    let progress = Arc::new(HostProgress::default());
    report_health(&link.out, &progress, Vec::new());
    let code = crate::mcp::body(&body, &channel, &progress);
    link.out.control(&Value::object([(
        "stopped",
        Value::object([("clean", Value::Bool(code == ExitCode::SUCCESS))]),
    )]));
    code
}

/// The `restarted` word a start line carries for the host's words (`image_info`), if any.
pub(crate) fn restarted_word(start: &Value) -> Option<String> {
    start
        .get("restarted")
        .and_then(Value::as_str)
        .map(str::to_string)
}

// ----------------------------------------------------------------------------------------------
// The parent's side: the children.

/// What the threads of the parent tell its loop.
enum Event {
    /// A line of the client's (`mcp`).
    Client(Read1),
    /// The client's input ended (or broke).
    ClientEnd,
    /// A frame of child `generation`.
    Child(u64, Frame),
    /// Child `generation`'s standard output ended.
    ChildEnd(u64),
    /// A request through the held port got no answer from child `generation` within its
    /// deadline (`serve`).
    Overdue(u64, String),
}

/// A child the parent started.
struct Running {
    generation: u64,
    child: Child,
    /// The queue of its standard input's writer thread; dropping it closes the pipe.
    input: Option<Sender<Vec<u8>>>,
    ready: bool,
    stopped_cleanly: bool,
    /// What its private listener sends first (`serve`; empty for `mcp`).
    greeting: Vec<u8>,
}

impl Running {
    /// Sends one frame to the child's standard input (through its writer thread, so that a hung
    /// child never holds the parent up).
    fn send(&self, prefix: &[u8], line: &[u8]) {
        if let Some(input) = &self.input {
            let mut framed = Vec::with_capacity(prefix.len() + line.len() + 1);
            framed.extend_from_slice(prefix);
            framed.extend_from_slice(line);
            framed.push(b'\n');
            let _ = input.send(framed);
        }
    }

    fn control(&self, value: &Value) {
        self.send(CONTROL, json::render(value).as_bytes());
    }

    /// Closes the child's standard input: its stop.
    fn close_input(&mut self) {
        self.input = None;
    }

    /// Kills the child and waits for it.
    fn kill(&mut self) -> Option<ExitStatus> {
        self.input = None;
        let _ = self.child.kill();
        self.child.wait().ok()
    }
}

/// Starts child `generation` of `role` with `start`: the same binary and arguments, [`ENV`] set,
/// its standard input and output piped to two threads of the parent's, its standard error the
/// parent's.
fn spawn_child(
    role: Role,
    generation: u64,
    start: &Value,
    events: &Sender<Event>,
) -> Result<Running, String> {
    let exe = std::env::current_exe()
        .map_err(|error| format!("cannot find this program to start its child: {error}"))?;
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    let mut command = Command::new(exe);
    command
        .args(args)
        .env(ENV, role.name())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit());
    // On Windows the child is a process group of its own (`CREATE_NEW_PROCESS_GROUP`, std's
    // `creation_flags`), so that a console's Ctrl-C, which reaches every process attached to the
    // console, reaches the parent alone, as the child's ignored `SIGINT` does elsewhere; untested
    // until slice WS-MC4's visit.
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
        command.creation_flags(CREATE_NEW_PROCESS_GROUP);
    }
    let mut child = command
        .spawn()
        .map_err(|error| format!("cannot start the image's process: {error}"))?;
    let stdin = child.stdin.take().expect("piped");
    let stdout = child.stdout.take().expect("piped");
    let (input, lines) = mpsc::channel::<Vec<u8>>();
    let _ = std::thread::Builder::new()
        .name("supervisor-to-child".to_string())
        .spawn(move || write_child(stdin, &lines));
    let sender = events.clone();
    let _ = std::thread::Builder::new()
        .name("supervisor-from-child".to_string())
        .spawn(move || read_child(stdout, generation, &sender));
    let running = Running {
        generation,
        child,
        input: Some(input),
        ready: false,
        stopped_cleanly: false,
        greeting: start
            .get("greeting")
            .and_then(Value::as_str)
            .map(|g| g.as_bytes().to_vec())
            .unwrap_or_default(),
    };
    running.control(&Value::object([("start", start.clone())]));
    Ok(running)
}

fn write_child(mut stdin: ChildStdin, lines: &Receiver<Vec<u8>>) {
    for line in lines {
        if stdin.write_all(&line).and_then(|()| stdin.flush()).is_err() {
            return;
        }
    }
}

fn read_child<R: Read>(stdout: R, generation: u64, events: &Sender<Event>) {
    let mut reader = BufReader::new(stdout);
    loop {
        match channel::read_line(&mut reader, CHILD_LINE) {
            Ok(Some(Read1::Line(line))) => {
                if let Some(frame) = Frame::read(&trimmed(line))
                    && events.send(Event::Child(generation, frame)).is_err()
                {
                    return;
                }
            }
            Ok(Some(Read1::TooLong(_))) => {}
            Ok(None) | Err(_) => break,
        }
    }
    let _ = events.send(Event::ChildEnd(generation));
}

// ----------------------------------------------------------------------------------------------
// The watchdog.

/// What the parent knows of a child's health.
#[derive(Debug)]
pub(crate) struct Watch {
    last_line: Instant,
    phase: Phase,
    since_slice: Option<Duration>,
    round: bool,
}

impl Watch {
    fn new(now: Instant) -> Watch {
        Watch {
            last_line: now,
            phase: Phase::Starting,
            since_slice: None,
            round: false,
        }
    }

    /// Any line from the child: it is alive.
    fn heard(&mut self, now: Instant) {
        self.last_line = now;
    }

    /// A health line.
    fn health(&mut self, line: &Value, now: Instant) {
        self.last_line = now;
        self.phase = phase_of(line.get("phase").and_then(Value::as_str).unwrap_or(""));
        self.since_slice = line
            .get("sinceSlice")
            .and_then(Value::as_int)
            .and_then(|ms| u64::try_from(ms).ok())
            .map(Duration::from_millis);
        self.round = matches!(line.get("round"), Some(Value::Bool(true)));
    }

    /// Whether the child serves: the deadlines of the requests run.
    fn serving(&self) -> bool {
        self.phase == Phase::Serving
    }

    /// Why the child is hung, if it is (the module documentation).
    pub(crate) fn verdict(&self, now: Instant) -> Option<String> {
        let silent = now.saturating_duration_since(self.last_line);
        if silent > SILENCE_LIMIT {
            return Some(format!(
                "no line came from its process for {} s",
                silent.as_secs()
            ));
        }
        if self.phase == Phase::Serving
            && let Some(since) = self.since_slice
        {
            let limit = if self.round { ROUND_LIMIT } else { SLICE_LIMIT };
            if since > limit {
                return Some(format!(
                    "no slice of its host loop ended for {} s{}",
                    since.as_secs(),
                    if self.round {
                        " (a collection's pause included)"
                    } else {
                        ""
                    }
                ));
            }
        }
        None
    }
}

// ----------------------------------------------------------------------------------------------
// The requests in flight.

/// A request of the client's that the parent forwarded and no response answered yet.
#[derive(Clone, Debug)]
pub(crate) struct Request {
    /// The id as JSON text, which names the request.
    key: String,
    /// The id.
    id: Value,
    /// The method.
    method: String,
    /// A `tools/call`'s tool.
    tool: Option<String>,
    /// The workspace a `tools/call` names.
    workspace: Option<String>,
    /// Whether the request is of the modern revision (its `_meta` names one).
    modern: bool,
    /// Its progress token as JSON text.
    progress: Option<String>,
    /// How long it may take once started.
    limit: Duration,
    /// The child it went to.
    generation: u64,
    /// When its deadline started counting; `None` while a call before it in its workspace waits.
    started: Option<Instant>,
}

impl Request {
    /// A request's line read: `None` for a notification, a response or what does not read.
    fn of(line: &[u8], generation: u64, cap: Duration) -> Option<Request> {
        let value = json::parse(line).ok()?;
        let id = value.get("id")?.clone();
        let method = value.get("method")?.as_str()?.to_string();
        let params = value.get("params");
        let arguments = params.and_then(|p| p.get("arguments"));
        let tool = (method == "tools/call")
            .then(|| params.and_then(|p| p.get("name")).and_then(Value::as_str))
            .flatten()
            .map(str::to_string);
        let workspace = arguments
            .and_then(|a| a.get("workspace"))
            .and_then(Value::as_str)
            .map(str::to_string);
        let meta = params.and_then(|p| p.get("_meta"));
        let modern = meta
            .and_then(|m| m.get("io.modelcontextprotocol/protocolVersion"))
            .is_some();
        let progress = meta.and_then(|m| m.get("progressToken")).map(json::render);
        let limit = match tool.as_deref() {
            Some("evaluate") => {
                arguments
                    .and_then(|a| a.get("timeoutSeconds"))
                    .and_then(Value::as_int)
                    .and_then(|s| u64::try_from(s).ok())
                    .map_or(EVALUATE_DEFAULT, Duration::from_secs)
                    + MARGIN
            }
            Some("run_tests") => cap + MARGIN,
            _ => BROWSING_LIMIT,
        };
        Some(Request {
            key: json::render(&id),
            id,
            method,
            tool,
            workspace,
            modern,
            progress,
            limit,
            generation,
            started: None,
        })
    }

    fn describe(&self) -> String {
        match &self.tool {
            Some(tool) => format!("tools/call {tool}"),
            None => self.method.clone(),
        }
    }
}

/// The requests in flight and what the client's session needs carried to a new child (the
/// module documentation).
#[derive(Debug, Default)]
pub(crate) struct Tracker {
    requests: Vec<Request>,
    /// The requests a dead child left, answered once a new one is ready.
    held: Vec<Request>,
    /// The ids, as JSON text, of the server's requests to the client not yet answered.
    server_requests: BTreeSet<String>,
    /// The client's `initialize` line, and its `notifications/initialized`.
    initialize: Option<Vec<u8>>,
    initialized: Option<Vec<u8>>,
    /// The ids of responses to swallow: those to the parent's copies of `initialize`.
    swallow: BTreeSet<String>,
    /// Since when the deadlines are held.
    held_since: Option<Instant>,
    /// `run_tests`' cap of a whole run (E.4).
    cap: Duration,
}

impl Tracker {
    fn new(cap: Duration) -> Tracker {
        Tracker {
            cap,
            ..Tracker::default()
        }
    }

    /// A line of the client's, about to go to child `generation`.
    fn client_line(&mut self, line: &[u8], generation: u64, now: Instant) {
        let Ok(value) = json::parse(line) else {
            return;
        };
        match (value.get("method").and_then(Value::as_str), value.get("id")) {
            (Some("initialize"), Some(_)) => self.initialize = Some(line.to_vec()),
            (Some("notifications/initialized"), None) => self.initialized = Some(line.to_vec()),
            (None, Some(id)) => {
                // The client's answer to a request of the server's (an elicitation).
                self.server_requests.remove(&json::render(id));
                return;
            }
            _ => {}
        }
        if let Some(mut request) = Request::of(line, generation, self.cap) {
            let waits = request.workspace.is_some()
                && self
                    .requests
                    .iter()
                    .any(|r| r.workspace == request.workspace);
            request.started = (!waits).then_some(now);
            self.requests.retain(|r| r.key != request.key);
            self.requests.push(request);
        }
    }

    /// A message of the child's for the client: whether it goes on to the client (a response to the
    /// parent's own `initialize` does not).
    fn child_message(&mut self, line: &[u8], now: Instant) -> bool {
        let Ok(value) = json::parse(line) else {
            return true;
        };
        match (value.get("method").and_then(Value::as_str), value.get("id")) {
            (None, Some(id)) => {
                let key = json::render(id);
                if self.swallow.remove(&key) {
                    return false;
                }
                if let Some(at) = self.requests.iter().position(|r| r.key == key) {
                    let answered = self.requests.remove(at);
                    // The next call of its workspace starts counting now (C.4).
                    if answered.workspace.is_some()
                        && let Some(next) = self
                            .requests
                            .iter_mut()
                            .find(|r| r.workspace == answered.workspace && r.started.is_none())
                    {
                        next.started = Some(now);
                    }
                }
            }
            (Some("notifications/progress"), None) => {
                let token = value
                    .get("params")
                    .and_then(|p| p.get("progressToken"))
                    .map(json::render);
                if let Some(request) = self
                    .requests
                    .iter_mut()
                    .find(|r| r.progress.is_some() && r.progress == token)
                    && let Some(started) = &mut request.started
                {
                    // A progress notification: the call is alive; its deadline counts from now.
                    *started = (*started).max(now);
                }
            }
            (Some(_), Some(id)) => {
                self.server_requests.insert(json::render(id));
            }
            _ => {}
        }
        true
    }

    /// Holds or releases the deadlines: held while the child does not serve or a request of the
    /// server's waits for the client, the time held added back when they run again.
    fn hold(&mut self, serving: bool, now: Instant) {
        let held = !serving || !self.server_requests.is_empty();
        match (held, self.held_since) {
            (true, None) => self.held_since = Some(now),
            (false, Some(since)) => {
                let paused = now.saturating_duration_since(since);
                for request in &mut self.requests {
                    if let Some(started) = &mut request.started {
                        *started += paused;
                    }
                }
                self.held_since = None;
            }
            _ => {}
        }
    }

    /// The request past its deadline, if one is.
    pub(crate) fn overdue(&self, now: Instant) -> Option<String> {
        if self.held_since.is_some() {
            return None;
        }
        self.requests.iter().find_map(|request| {
            let started = request.started?;
            (now.saturating_duration_since(started) > request.limit).then(|| {
                format!(
                    "{} got no answer within {} s",
                    request.describe(),
                    request.limit.as_secs()
                )
            })
        })
    }

    /// Child `generation` is gone: its requests are held for the answer.
    fn child_gone(&mut self, generation: u64) {
        let (gone, kept): (Vec<Request>, Vec<Request>) = self
            .requests
            .drain(..)
            .partition(|r| r.generation <= generation);
        self.held.extend(gone);
        self.requests = kept;
        self.server_requests.clear();
        self.swallow.clear();
        self.held_since = None;
    }

    /// The lines a new child is sent first, so that a legacy client's session goes on: its
    /// `initialize` under an id of the parent's (whose response is swallowed) and its
    /// `notifications/initialized`.
    fn replay(&mut self, generation: u64) -> Vec<Vec<u8>> {
        let mut lines = Vec::new();
        if let Some(initialize) = &self.initialize
            && let Ok(Value::Object(mut members)) = json::parse(initialize)
        {
            let id = Value::str(format!("manytalk-supervisor-initialize-{generation}"));
            for (key, value) in &mut members {
                if key == "id" {
                    *value = id.clone();
                }
            }
            self.swallow.insert(json::render(&id));
            lines.push(json::render(&Value::Object(members)).into_bytes());
            if let Some(initialized) = &self.initialized {
                lines.push(initialized.clone());
            }
        }
        lines
    }

    /// The held requests, taken.
    fn take_held(&mut self) -> Vec<Request> {
        std::mem::take(&mut self.held)
    }
}

/// The answer to `request`, which a dead child left in flight: a tool error for a `tools/call`
/// (tag `restarted`), JSON-RPC's internal error for any other request (J.6).
pub(crate) fn answer_line(request: &Request, text: &str) -> Vec<u8> {
    let message = if request.method == "tools/call" {
        let mut result = vec![
            (
                "content".to_string(),
                Value::Array(vec![Value::object([
                    ("type", Value::str("text")),
                    ("text", Value::str(text)),
                ])]),
            ),
            (
                "structuredContent".to_string(),
                Value::object([(
                    "error",
                    Value::object([("tag", Value::str("restarted")), ("text", Value::str(text))]),
                )]),
            ),
            ("isError".to_string(), Value::Bool(true)),
        ];
        if request.modern {
            result.push(("resultType".to_string(), Value::str("complete")));
            result.push((
                "_meta".to_string(),
                Value::object([(
                    "io.modelcontextprotocol/serverInfo",
                    Value::object([
                        ("name", Value::str("manytalk")),
                        ("version", Value::str(env!("CARGO_PKG_VERSION"))),
                    ]),
                )]),
            ));
        }
        Value::object([
            ("jsonrpc", Value::str("2.0")),
            ("id", request.id.clone()),
            ("result", Value::Object(result)),
        ])
    } else {
        Value::object([
            ("jsonrpc", Value::str("2.0")),
            ("id", request.id.clone()),
            (
                "error",
                Value::object([("code", Value::Int(-32603)), ("message", Value::str(text))]),
            ),
        ])
    };
    json::render(&message).into_bytes()
}

/// What the answers to the held requests say: what happened, and how the image came back.
fn restart_text(what: &str, unit: Option<u64>, project: bool) -> String {
    let recovery = match (unit, project) {
        (Some(unit), _) => format!(
            "its session was recovered to unit {unit} of the change journal — the files as they \
             were then, the methods evaluations installed installed again, what followed offered \
             (replay_entry, replay_unit); the next reply carries the recovery's report"
        ),
        (None, true) => "it was built afresh from the project's files".to_string(),
        (None, false) => "it was started afresh: what lived only in the image is gone".to_string(),
    };
    format!(
        "The image {what}; it was restarted and {recovery}. Every workspace was closed: open a \
         workspace (open_workspace). This call was not completed: make it again if it is still \
         wanted."
    )
}

/// What the answers say when the restarting stopped.
fn given_up_text(what: &str) -> String {
    format!(
        "The image {what} and was not restarted: {RESTARTS} restarts within ten minutes stop the \
         restarting (ADR-035 J.6). Reconnect the server (in Claude Code, /mcp) to start it \
         afresh; its start recovers the session from the change journal."
    )
}

/// A restart's count within the window, and whether the restarting stops: [`RESTARTS`] restarts
/// within [`RESTART_WINDOW`].
#[derive(Debug, Default)]
pub(crate) struct Restarts(VecDeque<Instant>);

impl Restarts {
    /// Asks for one more restart at `now`: `true` when it may be made (and counts it).
    pub(crate) fn allow(&mut self, now: Instant) -> bool {
        while self
            .0
            .front()
            .is_some_and(|at| now.saturating_duration_since(*at) >= RESTART_WINDOW)
        {
            self.0.pop_front();
        }
        if self.0.len() >= RESTARTS {
            return false;
        }
        self.0.push_back(now);
        true
    }

    fn count(&self) -> usize {
        self.0.len()
    }
}

// ----------------------------------------------------------------------------------------------
// `manytalk mcp`'s parent.

/// What the parent of `manytalk mcp` serves with.
pub(crate) struct McpParent {
    /// The flag `SIGHUP`, `SIGINT` and `SIGTERM` set (D127).
    pub termination: &'static AtomicBool,
    /// `--trace-file`'s trace.
    pub trace: Option<Arc<Trace>>,
    /// Whether a project is served (its journal recovers).
    pub project: bool,
    /// What the start line carries beside the restart (WS-MV5's decision, say).
    pub start: Vec<(String, Value)>,
}

/// How the parent's loop ends.
enum Ending {
    /// With this code.
    Code(ExitCode),
}

/// The parent of `manytalk mcp` (the module documentation): the client's channel over standard
/// input and output, the child started and restarted. Answers the command's exit code.
pub(crate) fn mcp(parent: &McpParent) -> ExitCode {
    let (events, inbox) = mpsc::channel::<Event>();
    // The client's output: a writer thread, as the unsupervised command's.
    let (client, _) = Channel::fed(std::io::stdout(), None, parent.trace.clone());
    {
        let events = events.clone();
        let trace = parent.trace.clone();
        let spawned = std::thread::Builder::new()
            .name("mcp-input".to_string())
            .spawn(move || read_client(std::io::stdin(), &events, trace.as_ref()));
        if spawned.is_err() {
            errln!("manytalk mcp: cannot read standard input");
            return ExitCode::from(1);
        }
    }
    let mut state = Parent {
        role: Role::Mcp,
        events,
        tracker: Tracker::new(Duration::from_secs(1500)),
        restarts: Restarts::default(),
        generation: 0,
        project: parent.project,
        start: parent.start.clone(),
        ever_ready: false,
        watch: Watch::new(Instant::now()),
        restarting: None,
    };
    let mut running = match state.spawn(None) {
        Ok(running) => running,
        Err(message) => {
            errln!("manytalk mcp: {message}");
            return ExitCode::from(1);
        }
    };
    let Ending::Code(code) = state.serve(&mut running, &inbox, &client, parent.termination);
    let _ = client.output.close(Duration::from_millis(500));
    code
}

/// The parent's reader of the client's standard input: each line, at most [`MAX_LINE`] kept, as an
/// event, traced; the end as one.
fn read_client<R: Read>(reader: R, events: &Sender<Event>, trace: Option<&Arc<Trace>>) {
    let mut reader = BufReader::new(reader);
    loop {
        match channel::read_line(&mut reader, MAX_LINE) {
            Ok(Some(Read1::Line(line))) => {
                let line = trimmed(line);
                if line.iter().all(u8::is_ascii_whitespace) {
                    continue;
                }
                if let Some(trace) = trace {
                    trace.note('<', &line);
                }
                if events.send(Event::Client(Read1::Line(line))).is_err() {
                    return;
                }
            }
            Ok(Some(Read1::TooLong(length))) => {
                errln!(
                    "manytalk mcp: an input line of {length} bytes is longer than {MAX_LINE}; it is dropped and answered as a parse error"
                );
                if events.send(Event::Client(Read1::TooLong(length))).is_err() {
                    return;
                }
            }
            Ok(None) | Err(_) => break,
        }
    }
    let _ = events.send(Event::ClientEnd);
}

/// The parent's state across its children.
struct Parent {
    role: Role,
    events: Sender<Event>,
    tracker: Tracker,
    restarts: Restarts,
    generation: u64,
    project: bool,
    start: Vec<(String, Value)>,
    ever_ready: bool,
    watch: Watch,
    /// What the last restart was for, until its child is ready.
    restarting: Option<String>,
}

/// How long the parent waits for its child's stop after the client went away: the child's own
/// limit and a margin.
fn stop_wait(signal: bool) -> Duration {
    if signal {
        crate::mcp::STOP_AFTER_SIGNAL + Duration::from_millis(150)
    } else {
        crate::mcp::STOP_AFTER_INPUT + Duration::from_secs(1)
    }
}

impl Parent {
    /// Starts the next child, after `restarted` (why) for a restart.
    fn spawn(&mut self, restarted: Option<&str>) -> Result<Running, String> {
        self.generation += 1;
        let mut start: Vec<(String, Value)> = self.start.clone();
        if self.role == Role::Serve {
            // A secret of this child's alone (the module documentation, "The held port").
            let greeting = mt_net::entropy::session_token()
                .map_err(|error| format!("cannot draw the child's greeting: {error}"))?;
            start.push(("greeting".to_string(), Value::str(greeting)));
        }
        if let Some(why) = restarted {
            start.push((
                "restarted".to_string(),
                Value::str(format!(
                    "after the image {why} (restart {} of at most {RESTARTS} within ten minutes)",
                    self.restarts.count()
                )),
            ));
        }
        let running = spawn_child(
            self.role,
            self.generation,
            &Value::Object(start),
            &self.events,
        )?;
        for line in self.tracker.replay(self.generation) {
            running.send(MESSAGE, &line);
        }
        errln!(
            "manytalk {}: the image runs in process {} (supervised by process {})",
            self.role.name(),
            running.child.id(),
            std::process::id()
        );
        self.watch = Watch::new(Instant::now());
        Ok(running)
    }

    fn serve(
        &mut self,
        running: &mut Running,
        inbox: &Receiver<Event>,
        client: &Channel,
        termination: &AtomicBool,
    ) -> Ending {
        // `Some((deadline, signal))` once the client went away and the child was told to stop.
        let mut stopping: Option<(Instant, bool)> = None;
        loop {
            let event = inbox.recv_timeout(Duration::from_millis(100));
            let now = Instant::now();
            if stopping.is_none() && termination.load(Ordering::Acquire) {
                running.control(&Value::object([("stop", Value::str("signal"))]));
                running.close_input();
                stopping = Some((now + stop_wait(true), true));
            }
            // The client's reader of standard output went away: a stop, as the end of the input.
            if stopping.is_none() && client.output.is_broken() {
                running.control(&Value::object([("stop", Value::str("input"))]));
                running.close_input();
                stopping = Some((now + stop_wait(false), false));
            }
            match event {
                Ok(Event::Client(Read1::Line(line))) => {
                    if stopping.is_none() {
                        self.tracker.client_line(&line, running.generation, now);
                        running.send(MESSAGE, &line);
                    }
                }
                Ok(Event::Client(Read1::TooLong(length))) => {
                    if stopping.is_none() {
                        running.send(TOO_LONG, length.to_string().as_bytes());
                    }
                }
                Ok(Event::ClientEnd) => {
                    if stopping.is_none() {
                        running.control(&Value::object([("stop", Value::str("input"))]));
                        running.close_input();
                        stopping = Some((now + stop_wait(false), false));
                    }
                }
                Ok(Event::Child(generation, frame)) if generation == running.generation => {
                    self.watch.heard(now);
                    match frame {
                        Frame::Message(message) => {
                            if self.tracker.child_message(&message, now) {
                                let _ = client.output.write_line(&message);
                            }
                        }
                        Frame::Health(line) => self.watch.health(&line, now),
                        Frame::Control(control) => {
                            if let Some(ready) = control.get("ready") {
                                running.ready = true;
                                self.ever_ready = true;
                                let unit = ready
                                    .get("unit")
                                    .and_then(Value::as_int)
                                    .and_then(|u| u64::try_from(u).ok());
                                if let Some(why) = self.restarting.take() {
                                    let text = restart_text(&why, unit, self.project);
                                    for request in self.tracker.take_held() {
                                        let _ =
                                            client.output.write_line(&answer_line(&request, &text));
                                    }
                                }
                            } else if let Some(stopped) = control.get("stopped") {
                                // A body that failed (its endpoint stopped serving) is a crash.
                                running.stopped_cleanly =
                                    matches!(stopped.get("clean"), Some(Value::Bool(true)));
                            }
                        }
                        Frame::TooLong(_) => {}
                    }
                }
                Ok(Event::Child(..)) => {}
                Ok(Event::ChildEnd(generation)) if generation == running.generation => {
                    let status = running.child.wait().ok();
                    if let Some((_, _)) = stopping {
                        return Ending::Code(exit_code_of(status));
                    }
                    if running.stopped_cleanly {
                        // The image stopped on its own (its endpoint ended): the command ends so.
                        return Ending::Code(exit_code_of(status));
                    }
                    let what = match status {
                        Some(status) => format!("crashed (its process ended: {status})"),
                        None => "crashed".to_string(),
                    };
                    match self.restart(running, &what, client) {
                        Some(ending) => return ending,
                        None => continue,
                    }
                }
                Ok(Event::ChildEnd(_) | Event::Overdue(..)) => {}
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return Ending::Code(ExitCode::from(1)),
            }
            if let Some((deadline, signal)) = &mut stopping {
                // C.3: a stop during the start acts between its steps — the build and the load
                // run to their end first —, so the signal's limit counts once the child serves.
                // The end of the input lets the child answer what was queued before it: its own
                // limit counts from its input's end, which the parent sees as its phase
                // `stopping`. A child that falls silent meanwhile is hung all the same.
                let hung = self.watch.verdict(now);
                let started_stop = matches!(self.watch.phase, Phase::Stopping | Phase::Stopped);
                if hung.is_none() && (!running.ready || (!*signal && !started_stop)) {
                    *deadline = (*deadline).max(now + stop_wait(*signal));
                }
                let (deadline, signal) = (*deadline, *signal);
                if let Some(why) = hung {
                    running.kill();
                    errln!("manytalk mcp: the image hung during its stop ({why})");
                    return Ending::Code(ExitCode::from(1));
                }
                if now >= deadline {
                    running.kill();
                    errln!(
                        "manytalk mcp: the image did not finish its stop within {} ms",
                        stop_wait(signal).as_millis()
                    );
                    return Ending::Code(ExitCode::from(1));
                }
                continue;
            }
            self.tracker.hold(self.watch.serving(), now);
            let hung = self
                .watch
                .verdict(now)
                .or_else(|| self.tracker.overdue(now));
            if let Some(why) = hung {
                running.kill();
                let what = format!("hung ({why})");
                if let Some(ending) = self.restart(running, &what, client) {
                    return ending;
                }
            }
        }
    }

    /// After child `running` crashed or hung (it is gone): a new child, or the end when the
    /// restarting stops or the first start failed.
    fn restart(&mut self, running: &mut Running, what: &str, client: &Channel) -> Option<Ending> {
        let status = running.kill();
        if !self.ever_ready {
            // A first start that failed (a build error, a project that does not load): no restart.
            return Some(Ending::Code(exit_code_of(status)));
        }
        self.tracker.child_gone(running.generation);
        errln!("manytalk {}: the image {what}", self.role.name());
        if !self.restarts.allow(Instant::now()) {
            errln!(
                "manytalk {}: {RESTARTS} restarts within ten minutes: the restarting stops",
                self.role.name()
            );
            let text = given_up_text(what);
            for request in self.tracker.take_held() {
                let _ = client.output.write_line(&answer_line(&request, &text));
            }
            return Some(Ending::Code(ExitCode::from(1)));
        }
        match self.spawn(Some(what)) {
            Ok(next) => {
                errln!(
                    "manytalk {}: restarting it (restart {} of at most {RESTARTS} within ten minutes)",
                    self.role.name(),
                    self.restarts.count()
                );
                *running = next;
                // The held requests are answered once this child is ready, naming the latest
                // cause.
                self.restarting = Some(what.to_string());
                None
            }
            Err(message) => {
                errln!("manytalk {}: {message}", self.role.name());
                let text = given_up_text(what);
                for request in self.tracker.take_held() {
                    let _ = client.output.write_line(&answer_line(&request, &text));
                }
                Some(Ending::Code(ExitCode::from(1)))
            }
        }
    }
}

// ----------------------------------------------------------------------------------------------
// `manytalk serve --project --mcp`'s parent: the held port.

/// What the caller announced once the first child was ready ([`serve_http`]).
pub(crate) enum Announced {
    /// Serving: the flag a watched standard input sets for a clean stop, if one is watched.
    Serving(Option<Arc<AtomicBool>>),
    /// The command ends with this code (the serving line's reader went away).
    End(ExitCode),
}

/// How long a connection on the held port waits for a child that serves.
const ROUTE_WAIT: Duration = Duration::from_secs(300);
/// How long an answer to a request a dead child left waits for the next child.
const ANSWER_WAIT: Duration = Duration::from_secs(600);
/// How long the parent waits for a child's greeting.
const GREETING_WAIT: Duration = Duration::from_secs(10);
/// The most of a `POST /mcp` the proxy keeps to answer it should its child die: a head and the
/// 1 MiB body bound (D.3).
const CAPTURE: usize = (1 << 20) + (16 << 10);

/// The child a connection goes to.
#[derive(Clone, Debug)]
struct Route {
    port: u16,
    greeting: Vec<u8>,
    generation: u64,
    unit: Option<u64>,
}

/// What the proxy's connections share with the parent's loop.
#[derive(Debug, Default)]
struct ProxyState {
    /// The child that serves, once ready.
    route: Option<Route>,
    /// Whether it serves now (its deadlines run).
    serving: bool,
    /// What happened to each child that is gone.
    gone: std::collections::BTreeMap<u64, String>,
    /// Why the restarting stopped, once it did.
    given_up: Option<String>,
    /// The parent stops: no connection waits any more.
    closed: bool,
}

#[derive(Debug, Default)]
struct Proxy {
    state: Mutex<ProxyState>,
    changed: std::sync::Condvar,
}

impl Proxy {
    fn update(&self, change: impl FnOnce(&mut ProxyState)) {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        change(&mut state);
        self.changed.notify_all();
    }

    /// Waits up to `limit` for a state `pick` answers something for.
    fn wait<T>(
        &self,
        limit: Duration,
        mut pick: impl FnMut(&ProxyState) -> Option<T>,
    ) -> Option<T> {
        let deadline = Instant::now() + limit;
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        loop {
            if let Some(found) = pick(&state) {
                return Some(found);
            }
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return None;
            }
            state = self
                .changed
                .wait_timeout(state, left)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
    }

    fn serving(&self) -> bool {
        self.state
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .serving
    }
}

/// The parent of `manytalk serve --project --mcp` (J5 (b); the module documentation): `listener`
/// the port it holds, `start` what every child's start line carries (the port, the tokens), each
/// child given a greeting of its own; `announce` called once, when the first child is ready —
/// the token files, the serving line —, answers how the command goes on. Answers the exit code.
pub(crate) fn serve_http(
    listener: std::net::TcpListener,
    start: Vec<(String, Value)>,
    project: bool,
    mut announce: impl FnMut() -> Result<Announced, String>,
) -> Result<ExitCode, String> {
    let (events, inbox) = mpsc::channel::<Event>();
    let proxy = Arc::new(Proxy::default());
    let mut parent = Parent {
        role: Role::Serve,
        events: events.clone(),
        tracker: Tracker::new(Duration::from_secs(240)),
        restarts: Restarts::default(),
        generation: 0,
        project,
        start,
        ever_ready: false,
        watch: Watch::new(Instant::now()),
        restarting: None,
    };
    let mut running = parent.spawn(None)?;
    {
        let proxy = Arc::clone(&proxy);
        let events = events.clone();
        std::thread::Builder::new()
            .name("supervisor-accept".to_string())
            .spawn(move || accept(&listener, &proxy, &events, project))
            .map_err(|error| format!("cannot accept on the held port: {error}"))?;
    }
    let mut stop: Option<Arc<AtomicBool>> = None;
    let mut stop_sent = false;
    let result = loop {
        let event = inbox.recv_timeout(Duration::from_millis(100));
        let now = Instant::now();
        if !stop_sent
            && stop
                .as_ref()
                .is_some_and(|flag| flag.load(Ordering::Acquire))
        {
            running.control(&Value::object([("stop", Value::str("input"))]));
            stop_sent = true;
        }
        match event {
            Ok(Event::Child(generation, frame)) if generation == running.generation => {
                parent.watch.heard(now);
                match frame {
                    Frame::Health(line) => {
                        parent.watch.health(&line, now);
                        let serving = parent.watch.serving();
                        proxy.update(|state| state.serving = serving);
                    }
                    Frame::Control(control) => {
                        if let Some(ready) = control.get("ready") {
                            running.ready = true;
                            let port = ready
                                .get("privatePort")
                                .and_then(Value::as_int)
                                .and_then(|p| u16::try_from(p).ok());
                            let Some(port) = port else {
                                break Err("the image's child named no private port".to_string());
                            };
                            let route = Route {
                                port,
                                greeting: running.greeting.clone(),
                                generation: running.generation,
                                unit: ready
                                    .get("unit")
                                    .and_then(Value::as_int)
                                    .and_then(|u| u64::try_from(u).ok()),
                            };
                            proxy.update(|state| {
                                state.route = Some(route);
                                state.serving = true;
                            });
                            parent.restarting = None;
                            if !parent.ever_ready {
                                parent.ever_ready = true;
                                match announce() {
                                    Ok(Announced::Serving(flag)) => stop = flag,
                                    Ok(Announced::End(code)) => {
                                        running.close_input();
                                        let _ = running.child.wait();
                                        break Ok(code);
                                    }
                                    Err(message) => {
                                        running.kill();
                                        break Err(message);
                                    }
                                }
                            }
                        } else if let Some(stopped) = control.get("stopped") {
                            // A server that failed (its listener's serving chain ended) is a
                            // crash; a clean stop — the stop line, Stop server… — ends the command.
                            running.stopped_cleanly =
                                matches!(stopped.get("clean"), Some(Value::Bool(true)));
                        }
                    }
                    Frame::Message(_) | Frame::TooLong(_) => {}
                }
            }
            Ok(Event::ChildEnd(generation)) if generation == running.generation => {
                let status = running.child.wait().ok();
                let what = match status {
                    Some(status) => format!("crashed (its process ended: {status})"),
                    None => "crashed".to_string(),
                };
                if stop_sent || running.stopped_cleanly || !parent.ever_ready {
                    // A clean stop — the stop line, Stop server… —, or a first start that failed.
                    break Ok(exit_code_of(status));
                }
                if let Some(code) = parent.restart_http(&mut running, &what, &proxy)? {
                    break Ok(code);
                }
            }
            Ok(Event::Overdue(generation, why))
                if generation == running.generation && running.ready && !stop_sent =>
            {
                let what = format!("hung ({why})");
                if let Some(code) = parent.restart_http(&mut running, &what, &proxy)? {
                    break Ok(code);
                }
            }
            Ok(_) | Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break Ok(ExitCode::from(1)),
        }
        if let Some(why) = parent.watch.verdict(Instant::now()) {
            if !parent.ever_ready || stop_sent {
                // Hung at its start or in its stop: the command ends.
                running.kill();
                errln!("manytalk serve: the image hung ({why})");
                break Ok(ExitCode::from(1));
            }
            let what = format!("hung ({why})");
            if let Some(code) = parent.restart_http(&mut running, &what, &proxy)? {
                break Ok(code);
            }
        }
    };
    proxy.update(|state| {
        state.closed = true;
        state.route = None;
    });
    result
}

impl Parent {
    /// After the `serve` child `running` crashed or hung: killed, and a new child, or the end when
    /// the restarting stops (`Some` exit code). The requests its connections held are answered by
    /// those connections once the next child is ready, or the restarting stopped.
    fn restart_http(
        &mut self,
        running: &mut Running,
        what: &str,
        proxy: &Proxy,
    ) -> Result<Option<ExitCode>, String> {
        running.kill();
        let gone = running.generation;
        proxy.update(|state| {
            state.route = None;
            state.serving = false;
            state.gone.insert(gone, what.to_string());
        });
        errln!("manytalk serve: the image {what}");
        if !self.restarts.allow(Instant::now()) {
            errln!("manytalk serve: {RESTARTS} restarts within ten minutes: the restarting stops");
            proxy.update(|state| state.given_up = Some(what.to_string()));
            return Ok(Some(ExitCode::from(1)));
        }
        *running = self.spawn(Some(what))?;
        errln!(
            "manytalk serve: restarting it (restart {} of at most {RESTARTS} within ten minutes); the port and both tokens stay",
            self.restarts.count()
        );
        Ok(None)
    }
}

/// The held port's acceptor: each connection handed to a thread of its own.
fn accept(
    listener: &std::net::TcpListener,
    proxy: &Arc<Proxy>,
    events: &Sender<Event>,
    project: bool,
) {
    for connection in listener.incoming() {
        let Ok(client) = connection else {
            continue;
        };
        if proxy_closed(proxy) {
            return;
        }
        let proxy = Arc::clone(proxy);
        let events = events.clone();
        let _ = std::thread::Builder::new()
            .name("supervisor-connection".to_string())
            .spawn(move || forward(client, &proxy, &events, project));
    }
}

fn proxy_closed(proxy: &Proxy) -> bool {
    proxy
        .state
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .closed
}

/// Whether two byte strings are equal, compared in time that does not depend on where they differ.
fn same_secret(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

/// What a connection's client sent of a `POST /mcp`: its head and body, kept to answer it should
/// the child die before it answered.
#[derive(Debug, Default)]
struct Capture {
    bytes: Vec<u8>,
    /// `Some(false)` once the request is known not to be a `POST /mcp`.
    mcp: Option<bool>,
    /// When the request was whole.
    complete: Option<Instant>,
}

impl Capture {
    fn take(&mut self, chunk: &[u8]) {
        if self.mcp == Some(false) || self.complete.is_some() {
            return;
        }
        if self.bytes.len() + chunk.len() > CAPTURE {
            self.mcp = Some(false);
            self.bytes = Vec::new();
            return;
        }
        self.bytes.extend_from_slice(chunk);
        if self.mcp.is_none() && self.bytes.len() >= 10 {
            self.mcp = Some(
                self.bytes.starts_with(b"POST /mcp ") || self.bytes.starts_with(b"POST /mcp?"),
            );
        }
        if self.request().is_some() {
            self.complete = Some(Instant::now());
        }
    }

    /// The JSON-RPC body, once the head and its `Content-Length` of body are in.
    fn request(&self) -> Option<&[u8]> {
        if self.mcp != Some(true) {
            return None;
        }
        let end = self.bytes.windows(4).position(|w| w == b"\r\n\r\n")? + 4;
        let head = std::str::from_utf8(&self.bytes[..end]).ok()?;
        let length: usize = head.lines().find_map(|line| {
            let (name, value) = line.split_once(':')?;
            name.trim()
                .eq_ignore_ascii_case("content-length")
                .then(|| value.trim().parse().ok())?
        })?;
        self.bytes.get(end..end + length)
    }
}

/// One connection on the held port: a child that serves waited for, its private port connected
/// to and its greeting read — nothing forwarded before —, then the bytes copied both ways, a
/// half-close passed on; a `POST /mcp` whose child died before a byte of its response came back
/// answered by the parent (J.6).
fn forward(client: std::net::TcpStream, proxy: &Arc<Proxy>, events: &Sender<Event>, project: bool) {
    use std::net::Shutdown;
    let Some(route) = proxy
        .wait(ROUTE_WAIT, |state| {
            if state.closed || state.given_up.is_some() {
                return Some(None);
            }
            state.route.clone().map(Some)
        })
        .flatten()
    else {
        return;
    };
    let Ok(mut upstream) = std::net::TcpStream::connect_timeout(
        &std::net::SocketAddr::from((std::net::Ipv4Addr::LOCALHOST, route.port)),
        GREETING_WAIT,
    ) else {
        return;
    };
    let mut greeting = vec![0u8; route.greeting.len()];
    let greeted = upstream
        .set_read_timeout(Some(GREETING_WAIT))
        .and_then(|()| upstream.read_exact(&mut greeting))
        .is_ok()
        && same_secret(&greeting, &route.greeting);
    if !greeted {
        errln!(
            "manytalk serve: the image's private port {} did not greet; the connection is refused",
            route.port
        );
        return;
    }
    let _ = client.set_nodelay(true);
    let _ = upstream.set_nodelay(true);
    let capture = Arc::new(Mutex::new(Capture::default()));
    let (Ok(mut from_client), Ok(mut to_upstream)) = (client.try_clone(), upstream.try_clone())
    else {
        return;
    };
    let captured = Arc::clone(&capture);
    let inbound = std::thread::spawn(move || {
        let mut buffer = vec![0u8; 64 << 10];
        loop {
            match from_client.read(&mut buffer) {
                Ok(0) => {
                    let _ = to_upstream.shutdown(Shutdown::Write);
                    return;
                }
                Ok(n) => {
                    captured
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .take(&buffer[..n]);
                    if to_upstream.write_all(&buffer[..n]).is_err() {
                        return;
                    }
                }
                Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
                Err(_) => {
                    let _ = to_upstream.shutdown(Shutdown::Both);
                    return;
                }
            }
        }
    });
    let mut to_client = client;
    let mut responded = false;
    let mut waited_since: Option<Instant> = None;
    let mut told = false;
    let _ = upstream.set_read_timeout(Some(Duration::from_millis(500)));
    let mut buffer = vec![0u8; 64 << 10];
    loop {
        match upstream.read(&mut buffer) {
            Ok(0) => break,
            Ok(n) => {
                responded = true;
                if to_client.write_all(&buffer[..n]).is_err() {
                    break;
                }
            }
            Err(error)
                if matches!(
                    error.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) =>
            {
                if responded || told {
                    continue;
                }
                // The request's own deadline (J.6), held while the child does not serve.
                let request = {
                    let capture = capture.lock().unwrap_or_else(PoisonError::into_inner);
                    capture.request().and_then(|body| {
                        Request::of(body, route.generation, Duration::from_secs(240))
                    })
                };
                let Some(request) = request else {
                    continue;
                };
                if !proxy.serving() {
                    waited_since = None;
                    continue;
                }
                let since = *waited_since.get_or_insert_with(Instant::now);
                if since.elapsed() > request.limit {
                    told = true;
                    let _ = events.send(Event::Overdue(
                        route.generation,
                        format!(
                            "{} got no answer within {} s",
                            request.describe(),
                            request.limit.as_secs()
                        ),
                    ));
                }
            }
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
            Err(_) => break,
        }
    }
    if !responded {
        let request = {
            let capture = capture.lock().unwrap_or_else(PoisonError::into_inner);
            capture
                .request()
                .and_then(|body| Request::of(body, route.generation, Duration::from_secs(240)))
        };
        // Answered by the parent only when this connection's child is gone (J.6); the parent's
        // loop learns of it within moments of the connection's end.
        let gone = request.as_ref().and_then(|_| {
            proxy.wait(Duration::from_secs(5), |state| {
                state.gone.get(&route.generation).cloned()
            })
        });
        if let (Some(request), Some(what)) = (request, gone) {
            let text = proxy
                .wait(ANSWER_WAIT, |state| {
                    if state.given_up.is_some() || state.closed {
                        return Some(given_up_text(&what));
                    }
                    state
                        .route
                        .as_ref()
                        .filter(|next| next.generation > route.generation)
                        .map(|next| restart_text(&what, next.unit, project))
                })
                .unwrap_or_else(|| given_up_text(&what));
            let body = answer_line(&request, &text);
            let head = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = to_client
                .write_all(head.as_bytes())
                .and_then(|()| to_client.write_all(&body))
                .and_then(|()| to_client.flush());
        }
    }
    let _ = to_client.shutdown(Shutdown::Both);
    let _ = upstream.shutdown(Shutdown::Both);
    let _ = inbound.join();
}

/// A child's status as the command's exit code: its code, or 1 for one a signal ended.
fn exit_code_of(status: Option<ExitStatus>) -> ExitCode {
    match status.and_then(|status| status.code()) {
        Some(code) => ExitCode::from(u8::try_from(code).unwrap_or(1)),
        None => ExitCode::from(1),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_read_their_prefixes() {
        assert_eq!(
            Frame::read(b"m {\"a\":1}"),
            Some(Frame::Message(b"{\"a\":1}".to_vec()))
        );
        assert_eq!(Frame::read(b"t 2000000"), Some(Frame::TooLong(2_000_000)));
        assert_eq!(
            Frame::read(b"c {\"stop\":\"signal\"}"),
            Some(Frame::Control(Value::object([(
                "stop",
                Value::str("signal")
            )])))
        );
        assert!(matches!(
            Frame::read(b"h {\"phase\":\"serving\"}"),
            Some(Frame::Health(_))
        ));
        assert_eq!(Frame::read(b"x what"), None);
        assert_eq!(Frame::read(b"c not json"), None);
        assert_eq!(Frame::read(b"m"), None);
    }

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

    #[test]
    fn a_message_writer_frames_each_line_and_control_lines_interleave_whole() {
        let sink = Sink::default();
        let out = FramedOut::over(Box::new(sink.clone()));
        let mut writer = out.messages();
        writer.write_all(br#"{"id":1}"#).unwrap();
        writer.write_all(b"\n").unwrap();
        writer.flush().unwrap();
        out.control(&Value::object([("ready", Value::Null)]));
        writer.write_all(b"{\"id\":2}\n{\"id\":3}\n").unwrap();
        writer.flush().unwrap();
        let text = String::from_utf8(sink.0.lock().unwrap().clone()).unwrap();
        assert_eq!(
            text,
            "m {\"id\":1}\nc {\"ready\":null}\nm {\"id\":2}\nm {\"id\":3}\n"
        );
    }

    fn line(text: &str) -> Vec<u8> {
        text.as_bytes().to_vec()
    }

    #[test]
    fn the_tracker_follows_requests_their_workspaces_and_deadlines() {
        let t0 = Instant::now();
        let mut tracker = Tracker::new(Duration::from_secs(1500));
        tracker.client_line(&line(r#"{"jsonrpc":"2.0","id":0,"method":"initialize","params":{"protocolVersion":"2025-11-25"}}"#), 1, t0);
        assert!(tracker.child_message(&line(r#"{"jsonrpc":"2.0","id":0,"result":{}}"#), t0));
        tracker.client_line(
            &line(r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#),
            1,
            t0,
        );
        // Two evaluations in one workspace: the second counts from the first's answer.
        tracker.client_line(&line(r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"evaluate","arguments":{"workspace":"w1","source":"1","timeoutSeconds":5}}}"#), 1, t0);
        tracker.client_line(&line(r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"evaluate","arguments":{"workspace":"w1","source":"2"}}}"#), 1, t0);
        tracker.client_line(
            &line(r#"{"jsonrpc":"2.0","id":"b","method":"tools/list"}"#),
            1,
            t0,
        );
        tracker.hold(true, t0);
        assert!(
            tracker
                .overdue(t0 + BROWSING_LIMIT + Duration::from_secs(1))
                .is_some_and(|why| why.contains("tools/list"))
        );
        // The browsing call answered; the first evaluation's own limit and the margin.
        assert!(tracker.child_message(&line(r#"{"jsonrpc":"2.0","id":"b","result":{}}"#), t0));
        let limit = Duration::from_secs(5) + MARGIN;
        assert_eq!(tracker.overdue(t0 + limit - Duration::from_secs(1)), None);
        assert!(
            tracker
                .overdue(t0 + limit + Duration::from_secs(1))
                .is_some_and(|why| why.contains("evaluate"))
        );
        // The first evaluation answered: the second starts now.
        let t1 = t0 + Duration::from_secs(2);
        assert!(tracker.child_message(&line(r#"{"jsonrpc":"2.0","id":1,"result":{}}"#), t1));
        let second = EVALUATE_DEFAULT + MARGIN;
        assert_eq!(tracker.overdue(t1 + second - Duration::from_secs(1)), None);
        assert!(
            tracker
                .overdue(t1 + second + Duration::from_secs(1))
                .is_some()
        );
        // An elicitation of the server's holds every deadline until the client answers it.
        assert!(tracker.child_message(
            &line(r#"{"jsonrpc":"2.0","id":7,"method":"elicitation/create","params":{}}"#),
            t1
        ));
        tracker.hold(true, t1);
        assert_eq!(tracker.overdue(t1 + second * 3), None);
        tracker.client_line(
            &line(r#"{"jsonrpc":"2.0","id":7,"result":{"action":"accept"}}"#),
            1,
            t1 + second * 3,
        );
        tracker.hold(true, t1 + second * 3);
        assert_eq!(
            tracker.overdue(t1 + second * 3 + Duration::from_secs(1)),
            None
        );
        // The child is gone: the request is held, and a new child is sent the session's start
        // under an id of the parent's, whose response is swallowed.
        tracker.child_gone(1);
        let held = tracker.take_held();
        assert_eq!(held.len(), 1);
        assert_eq!(held[0].key, "2");
        let replay = tracker.replay(2);
        assert_eq!(replay.len(), 2);
        assert!(
            String::from_utf8_lossy(&replay[0]).contains("\"manytalk-supervisor-initialize-2\"")
        );
        assert!(!tracker.child_message(
            &line(r#"{"jsonrpc":"2.0","id":"manytalk-supervisor-initialize-2","result":{}}"#),
            t1
        ));
    }

    #[test]
    fn answers_are_tool_errors_for_calls_and_errors_for_the_rest() {
        let call = Request::of(br#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"evaluate","arguments":{}}}"#, 1, MARGIN).unwrap();
        let text = String::from_utf8(answer_line(&call, "gone")).unwrap();
        assert!(
            text.contains(r#""isError":true"#)
                && text.contains(r#""tag":"restarted""#)
                && text.contains(r#""id":3"#),
            "{text}"
        );
        assert!(!text.contains("resultType"));
        let modern = Request::of(br#"{"jsonrpc":"2.0","id":"x","method":"tools/call","params":{"name":"image_info","arguments":{},"_meta":{"io.modelcontextprotocol/protocolVersion":"2026-07-28"}}}"#, 1, MARGIN).unwrap();
        let text = String::from_utf8(answer_line(&modern, "gone")).unwrap();
        assert!(text.contains(r#""resultType":"complete""#), "{text}");
        let list = Request::of(
            br#"{"jsonrpc":"2.0","id":4,"method":"tools/list"}"#,
            1,
            MARGIN,
        )
        .unwrap();
        let text = String::from_utf8(answer_line(&list, "gone")).unwrap();
        assert!(text.contains(r#""code":-32603"#), "{text}");
    }

    #[test]
    fn the_watchdog_tells_silence_and_a_stuck_host_loop() {
        let t0 = Instant::now();
        let mut watch = Watch::new(t0);
        assert_eq!(watch.verdict(t0 + SILENCE_LIMIT / 2), None);
        assert!(
            watch
                .verdict(t0 + SILENCE_LIMIT + Duration::from_secs(1))
                .is_some()
        );
        let serving = |since: u64, round: bool| {
            Value::object([
                ("phase", Value::str("serving")),
                ("slices", Value::Int(10)),
                ("sinceSlice", Value::count(since)),
                ("round", Value::Bool(round)),
            ])
        };
        let stuck = (SLICE_LIMIT + Duration::from_secs(1)).as_millis();
        watch.health(&serving(u64::try_from(stuck).unwrap(), false), t0);
        assert!(
            watch
                .verdict(t0)
                .is_some_and(|why| why.contains("host loop"))
        );
        watch.health(&serving(u64::try_from(stuck).unwrap(), true), t0);
        assert_eq!(watch.verdict(t0), None, "a collection's pause extends it");
        watch.health(
            &Value::object([
                ("phase", Value::str("building")),
                ("sinceSlice", Value::count(stuck)),
            ]),
            t0,
        );
        assert_eq!(watch.verdict(t0), None, "no slice deadline while it builds");
    }

    #[test]
    fn a_post_to_mcp_is_kept_whole_and_nothing_else_is() {
        let body = r#"{"jsonrpc":"2.0","id":9,"method":"tools/list"}"#;
        let request = format!(
            "POST /mcp HTTP/1.1\r\nHost: 127.0.0.1:1\r\ncontent-length: {}\r\n\r\n{body}",
            body.len()
        );
        let mut capture = Capture::default();
        let (head, tail) = request.as_bytes().split_at(30);
        capture.take(head);
        assert_eq!(capture.request(), None, "not whole yet");
        capture.take(tail);
        assert_eq!(capture.request(), Some(body.as_bytes()));
        assert!(capture.complete.is_some());
        let mut page = Capture::default();
        page.take(b"GET /?token=aa HTTP/1.1\r\nHost: 127.0.0.1:1\r\n\r\n");
        assert_eq!(page.request(), None);
        assert_eq!(page.mcp, Some(false));
        assert!(same_secret(b"0123", b"0123"));
        assert!(!same_secret(b"0123", b"0124") && !same_secret(b"0123", b"012"));
    }

    #[test]
    fn three_restarts_within_ten_minutes_stop_the_restarting() {
        let t0 = Instant::now();
        let mut restarts = Restarts::default();
        assert!(restarts.allow(t0));
        assert!(restarts.allow(t0 + Duration::from_secs(60)));
        assert!(restarts.allow(t0 + Duration::from_secs(120)));
        assert!(!restarts.allow(t0 + Duration::from_secs(180)));
        assert!(restarts.allow(t0 + RESTART_WINDOW + Duration::from_secs(1)));
    }
}
