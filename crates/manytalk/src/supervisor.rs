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
//! standard error is the parent's. Since slice WS-MV10 a read-only parent that took writing over
//! when the writer ended — or that names a new writer — tells its child `c {"floor":…}`, the
//! start line's floor fields, read as fail-safe as the start line ([`crate::takeover`]).
//!
//! # The watchdog (J.6)
//!
//! The child's reporter thread writes a health line every [`HEALTH_EVERY`] from its first moment:
//! the body's phase, its slices, how long ago the last ended ([`crate::mcp::HostProgress`]),
//! whether a collection is under way and whether the host does work of its own ([`host_work`]).
//! The parent takes the child for hung ([`Watch::verdict`]) when no line came for
//! [`Limits::silence`]; while it serves, when no slice ended for [`Limits::slice`] with nothing
//! under way ([`Limits::round`] with something). The host's own work counts its steps, a source file each
//! ([`host_step`]), and the line says how many: while they go on it is at work, however large the project,
//! and `round` counts from the last one, up to [`Limits::work`] in all. And ([`Tracker::check`]) when a request passed its
//! own deadline — [`Limits::call`] for a browsing call, `evaluate`'s and `answer_evaluation`'s
//! `timeoutSeconds` and [`Limits::margin`], `run_tests`' cap and the margin, a call naming a workspace counted from the
//! moment the workspace begins it (C.4), every deadline held while the child builds or loads,
//! while a collection or the host's own work is under way ([`Watch::answers`]) and while a request
//! of the server's to the client is unanswered — **and** the endpoint then answered
//! no ping within [`Limits::probe`]: a passed deadline is a question to the endpoint, which answers
//! whatever a call waits for. A cancelled request leaves the tracker. The limits are
//! [`LIMITS_ENV`]'s.
//!
//! # The stop
//!
//! The parent's signal (`SIGHUP`, `SIGINT`, `SIGTERM`) or the client's end — its input's end, its
//! output gone — is a `stop` control line to the child, its input closed after it. A signal's
//! stop has `crate::mcp::STOP_AFTER_SIGNAL` once the child serves. The end of the input lets the
//! child take what was queued before it and then begin its stop (its phase `stopping`), whose own
//! `crate::mcp::STOP_AFTER_INPUT` counts from there. A child working through what was queued —
//! a request of the client's still unanswered, host work under way — is waited for as long as its
//! health lines say it is alive, however long the queue; so is one still starting, or building and
//! loading again for a rewind, the build and the load run to their end (C.3). Since slice WS-K63
//! an idle child — serving, every line answered, no host work and no collection under way — that
//! has not begun its stop within [`Limits::stop`] is killed as a hung one, and the command exits
//! 1, its lock released, so that no idle image outlives its client holding the project. One that
//! falls silent is hung whenever. A signal during that stop bounds only the time without progress
//! (slice WS-K63's third review): the parent keeps the child's input open after the end's `stop`
//! line, and once a serving child has gone [`Limits::progress`] (5 s) without an answer, host work
//! or a collection, it sends a signal's `stop` line, and the child has the signal's limit from
//! then. Queued calls finish as long as each answers within that limit, as MCP's shutdown over
//! stdio expects of a server whose input was closed; a single call that runs longer without one is
//! killed when the signal's limit has passed too: no file is left half-written, and the next start
//! recovers as after a crash, offering its write again.
//!
//! # A crash or a hang
//!
//! A child that exits without its clean `stopped` line, or a hung one, is killed
//! ([`Child::kill`]: `SIGKILL`, `TerminateProcess` on Windows; the signal before its input is
//! closed) and waited for, and a new child starts: its body opens the change journal, which
//! recovers the session to the last closed unit (J.4), and serves. The requests the old child had
//! in flight are answered by the parent once the new child is ready ([`answer_line`]): a
//! `tools/call` with a tool error, tag `restarted`, any other request with JSON-RPC's internal
//! error. A legacy client's `initialize` and `notifications/initialized` reach the new child
//! first, the response to the parent's copy swallowed, so that its session goes on.
//! [`Limits::restarts`] restarts within [`Limits::window`] stop the restarting: the requests in
//! flight are answered so, and the parent exits 1. A first child that never got ready is no
//! restart: its status is the command's. A child whose parent vanished without a word — killed,
//! crashed — ends at once, with no clean stop, as a killed `manytalk mcp` always ended, also where the
//! client's input had ended before; every orderly stop is a control line.
//!
//! # The held port (`serve --project --mcp`, J5 (b))
//!
//! The parent binds 127.0.0.1:`<port>` once and keeps it, with both tokens, across every restart
//! ([`serve_http`]). Each child binds a private listener on 127.0.0.1 at a free port, which its
//! host adopts into `mt-net` with a [`mt_net::Handshake`] of two secrets of 16 bytes of entropy,
//! fresh for each child and handed to it in the start line: every connection must first send the
//! parent's, which `mt-net` reads before it writes the child's greeting, and any other connection
//! is closed unanswered (`mt_net::ServicePool::adopt_listener`). The parent accepts each connection
//! on the held port, waits for a child that serves, connects to its private port, sends its secret
//! and forwards nothing before it read the greeting and compared it in constant time — so no
//! process that connects to the private port learns the greeting, and none that takes a dead
//! child's port receives a request; the parent stops routing to a child before it kills or stops
//! it. Then it copies the bytes both ways, a half-close passed on, so that a closed stream still
//! cancels its request. A connection waits for its greeting as long as its child is the route, and
//! a connection that waited [`Limits::accept`] while the child accepted none is a hang
//! ([`Watch::refusal`]), the time of a collection or of the host's own work not counted, up to
//! [`Limits::round`]: the image accepts nothing meanwhile. A `POST
//! /mcp` the endpoint would take (its `Host`, `Origin` and MCP token checked as D.3 has it) is
//! tracked for its deadline and, when its child died before its answer was whole, answered by the
//! parent once the next child serves, or the restarting stopped: a JSON response, or the last event
//! of its event stream. Standard library alone: no foreign function, the same code on every system.
//!
//! Since slice WS-RJ3 the held port forwards only a connection that has sent its request
//! ([`mt_net::Admission`]; ADR-035 C.5, D.3): the others wait in the acceptor, without a thread
//! or a hop, under the descriptor limit's bounds, and an accept that finds no descriptor free
//! closes one of them or waits, never spinning.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::ffi::OsString;
use std::io::{BufReader, Read, Write};
use std::process::{Child, ChildStdin, Command, ExitCode, ExitStatus, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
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

/// The environment variable that sets the watchdog's limits ([`Limits`]).
pub const LIMITS_ENV: &str = "MANYTALK_SUPERVISOR_LIMITS";

/// How often the child writes a health line.
pub const HEALTH_EVERY: Duration = Duration::from_millis(200);
/// The limit of an `evaluate` or `answer_evaluation` that names none (E.4: 60 seconds).
const EVALUATE_DEFAULT: Duration = Duration::from_secs(60);

/// How long a request of the image's to the client holds the deadlines at most (slice WS-MV9,
/// the review's m2): an approval's question lives ten minutes (`McpApproval lifetimeMillis`) and is
/// withdrawn then, so one still open a minute later is one nobody will answer or withdraw. Since
/// slice WS-K47 the parent withdraws such a question itself ([`Tracker::hold`]), and the limit
/// `hold` ([`Limits::hold`]) shortens the bound for the tests.
const SERVER_REQUEST_HOLD: Duration = Duration::from_secs(600 + 60);

/// The watchdog's limits (J.6, J.11: judgements, each default with its reason), set by
/// [`LIMITS_ENV`] as `name=seconds` pairs separated by commas — `silence`, `slice`, `round`, `work`, `still`,
/// `call`, `margin`, `probe`, `accept`, `stop`, `progress`, `window`, `hold` (for the tests), and
/// `restarts` a count —, the defaults otherwise; a debug build, which the tests run under load and
/// Claude Code does not, triples every default time but `hold`'s, never a time the variable sets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Limits {
    /// No line at all from the child for this long: hung (5 s: the reporter writes five lines a
    /// second from a thread of its own, so 25 lines went missing).
    pub silence: Duration,
    /// While it serves, no slice of its host loop ended for this long with no collection and no
    /// host work under way: hung (10 s: a slice is 20 ms under `mcp`, 100 ms under `serve`).
    pub slice: Duration,
    /// As `slice` while a collection or the host's own work — a unit's snapshot, the rewind's
    /// comparison, the poll of the sources root — runs inside the slice (120 s: a full collection
    /// of a large heap; hashing a large sources root). Host work that counts steps ([`host_step`]) has
    /// this long for each step.
    pub round: Duration,
    /// How long one stretch of the host's own work may take in all, while it counts steps (1,800 s). Work
    /// that goes round in circles counts them too, and is to be found one day; a source file takes well
    /// below a millisecond, so that a million of them end far before.
    pub work: Duration,
    /// How long a work that the endpoint waits for may stand still before the endpoint answers no ping
    /// (60 s): nothing of the image runs but the endpoint. The image counts it, and [`Limits::work`] for
    /// such a work in all ([`Limits::host_pair`]).
    pub still: Duration,
    /// A browsing call's deadline before the parent asks the endpoint whether it is alive (30 s,
    /// J.6).
    pub call: Duration,
    /// What the deadlines of `evaluate`, `answer_evaluation` and `run_tests` add to their own limits
    /// (30 s).
    pub margin: Duration,
    /// How long the endpoint has to answer the parent's ping once a deadline passed (30 s: a
    /// browsing call's).
    pub probe: Duration,
    /// How long a connection waits for the image to accept it, while no other connection is
    /// accepted either, before the server is hung (30 s). A collection or the host's own work inside
    /// a slice does not count, up to `round`, or up to `work` while it counts steps: the start's snapshot
    /// of a large project takes longer.
    pub accept: Duration,
    /// After the end of the client's input (or its gone output), how long an idle child — serving,
    /// every line of the client's it was sent answered, no host work or collection under way — may
    /// go without beginning its stop (its phase `stopping`) before it is killed as a hung one and
    /// the command exits 1 (5 s, C.3's limit after the end of the input: slice WS-K63). Only idle
    /// time counts, from its latest start: a child still answering, starting, or building and
    /// loading again (a rewind) is never ended by it, and one that began its stop has the stop's
    /// own limit from then.
    pub stop: Duration,
    /// After a termination signal that came after the end of the input, how long a serving child
    /// may go without progress — an answer, host work, a collection — before it is told the
    /// signal's stop (slice WS-K63's third review; its default since the fourth): 5 s, the stop's
    /// limit after the end of the input (`crate::mcp::STOP_AFTER_INPUT`), as `stop` has it. Each
    /// progress restarts it, so queued calls finish as long as each answers within it; a single
    /// call that runs longer without an answer, host work or a collection — a save into a large
    /// class takes seconds in an optimised build and sends no frame meanwhile — is killed when the
    /// signal's limit has passed too: no file is left half-written, and the next start recovers as
    /// after a crash, offering its write again.
    pub progress: Duration,
    /// How many restarts within `window` stop the restarting (3, J.6).
    pub restarts: usize,
    /// The window `restarts` counts in (600 s, J.6's ten minutes).
    pub window: Duration,
    /// How long a request of the image's to the client holds the deadlines at most before the
    /// parent withdraws it ([`SERVER_REQUEST_HOLD`], never tripled: an approval's question lives
    /// its ten minutes in every build). For the tests (slice WS-K47), which set it short; nothing
    /// else should.
    pub hold: Duration,
}

impl Default for Limits {
    fn default() -> Limits {
        let scale = if cfg!(debug_assertions) { 3 } else { 1 };
        let seconds = |n: u64| Duration::from_secs(n * scale);
        Limits {
            silence: seconds(5),
            slice: seconds(10),
            round: seconds(120),
            work: seconds(1800),
            still: seconds(60),
            call: seconds(30),
            margin: seconds(30),
            probe: seconds(30),
            accept: seconds(30),
            stop: seconds(crate::mcp::STOP_AFTER_INPUT.as_secs()),
            progress: seconds(crate::mcp::STOP_AFTER_INPUT.as_secs()),
            restarts: 3,
            window: Duration::from_secs(600),
            hold: SERVER_REQUEST_HOLD,
        }
    }
}

impl Limits {
    /// The limits [`LIMITS_ENV`] sets over the defaults; a malformed value is reported on standard
    /// error and the defaults kept.
    pub(crate) fn from_env() -> Limits {
        match std::env::var(LIMITS_ENV) {
            Ok(text) if !text.trim().is_empty() => Limits::parse(&text).unwrap_or_else(|error| {
                errln!("manytalk: {LIMITS_ENV}: {error}; the defaults stay");
                Limits::default()
            }),
            _ => Limits::default(),
        }
    }

    /// The limits that the endpoint itself counts, in milliseconds, as a word of the host's:
    /// `still` and `work` (`McpEndpoint >> start`).
    pub(crate) fn host_pair(&self) -> (&'static str, String) {
        (
            "workLimits",
            format!("{} {}", self.still.as_millis(), self.work.as_millis()),
        )
    }

    /// Reads `name=seconds,…` over the defaults.
    pub(crate) fn parse(text: &str) -> Result<Limits, String> {
        let mut limits = Limits::default();
        for pair in text.split(',').map(str::trim).filter(|p| !p.is_empty()) {
            let (name, value) = pair
                .split_once('=')
                .ok_or_else(|| format!("`{pair}` is no name=value"))?;
            let number: f64 = value
                .trim()
                .parse()
                .ok()
                .filter(|n: &f64| n.is_finite() && *n > 0.0)
                .ok_or_else(|| format!("`{value}` is no positive number"))?;
            let time = Duration::from_secs_f64(number);
            match name.trim() {
                "silence" => limits.silence = time,
                "slice" => limits.slice = time,
                "round" => limits.round = time,
                "work" => limits.work = time,
                "still" => limits.still = time,
                "call" => limits.call = time,
                "margin" => limits.margin = time,
                "probe" => limits.probe = time,
                "accept" => limits.accept = time,
                "stop" => limits.stop = time,
                "progress" => limits.progress = time,
                "window" => limits.window = time,
                "hold" => limits.hold = time,
                "restarts" if number.fract() == 0.0 => limits.restarts = number as usize,
                other => return Err(format!("`{other}` names no limit")),
            }
        }
        Ok(limits)
    }
}

/// Work of the host's own inside a slice — a unit's snapshot, the rewind's comparison of the
/// sources root (and WS-MV5's poll) —, which the child's reporter tells its parent, so that a
/// slice spent hashing a large sources root is not taken for a stuck host loop ([`host_work`]).
static HOST_WORK: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// The steps of that work, a source file each, since the process began ([`host_step`]).
static HOST_STEPS: AtomicU64 = AtomicU64::new(0);

/// One step of the host's own work is done: what goes over all source files calls it for each, so that the
/// parent sees work that gets on and not only that there is some.
pub(crate) fn host_step() {
    HOST_STEPS.fetch_add(1, Ordering::Relaxed);
}

/// A debug build's test knob (never read by a shipped binary): it names a file, and while the file
/// is there the host's work goes on, two minutes at most, which standard error says once. So a test
/// holds a slice up for as long as it needs, whatever the machine's load.
#[cfg(debug_assertions)]
pub(crate) const HOST_WORK_ENV: &str = "MANYTALK_SUPERVISED_HOST_WORK";

/// Waits while the file is there that [`HOST_WORK_ENV`] names.
#[cfg(debug_assertions)]
fn held_host_work() {
    let Some(file) = std::env::var_os(HOST_WORK_ENV).map(std::path::PathBuf::from) else {
        return;
    };
    let until = Instant::now() + IGNORED_STOP_LIFE;
    if file.exists() {
        errln!("manytalk: the host's work goes on while the test's file is there");
    }
    while file.exists() && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Runs `f` as host work ([`HOST_WORK`]).
pub(crate) fn host_work<T>(f: impl FnOnce() -> T) -> T {
    struct Done;
    impl Drop for Done {
        fn drop(&mut self) {
            HOST_WORK.fetch_sub(1, Ordering::AcqRel);
        }
    }
    HOST_WORK.fetch_add(1, Ordering::AcqRel);
    let _done = Done;
    #[cfg(debug_assertions)]
    held_host_work();
    f()
}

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
    /// The parent's word on the floor, `{"floor":…}` (ADR-035 K.7; slice WS-MV10): the writer
    /// ended and this child writes now, or another process writes, named so.
    pub floor: crate::takeover::FloorFeed,
    /// The parent's word on the client's requests the image owes an answer, `{"requests": n}`
    /// (ADR-032 E.10; slice WS-K92): the idle trigger's "request in progress", which the body
    /// hands to its scheduler between two slices.
    pub requests: Arc<AtomicUsize>,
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
    // On Windows too (slice WS-MC4): the child is a process group of its own, so a console's
    // Ctrl-C does not reach it, but its Ctrl-Break and a closed window do, which would end it
    // before its parent decided — a crash the parent would restart.
    if !mt_platform::on_termination(&IGNORED) {
        errln!(
            "manytalk: the supervised child cannot ignore {}",
            crate::output::TERMINATIONS
        );
    }
    let out = FramedOut::stdout();
    let control = ChildControl::default();
    let (started, start) = mpsc::channel::<Value>();
    let controls = control.clone();
    let spawned = std::thread::Builder::new()
        .name("supervised-input".to_string())
        .spawn(move || {
            if demultiplex(std::io::stdin(), feeder.as_ref(), &started, &controls) {
                // The parent is gone without a word — killed or crashed —: the image ends at once, as
                // its parent did, with no clean stop, as a killed `manytalk mcp` or `serve` always
                // ended (the journal keeps no stop line, so the next start recovers the session, J.4);
                // a child left working would write on while the next start takes the project.
                errln!("manytalk: the supervising process is gone; the image ends at once");
                // The sentence is another thread's to write, and the image works on meanwhile.
                crate::output::end_stderr(Duration::from_millis(50));
                std::process::exit(1);
            }
        });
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

/// A debug build's test knob (slice WS-K63's test; never read by a shipped binary): set to `1`, a
/// supervised child takes no stop from its parent's `stop` line, which it says on standard error,
/// and no death from the end of its pipe after it — it serves on, its health lines going, an image
/// whose stop never comes —, so that a test sees its parent stop it within [`Limits::stop`] and
/// release the lock. Such a child ends by itself [`IGNORED_STOP_LIFE`] after its pipe ended, should
/// nobody kill it.
#[cfg(debug_assertions)]
pub(crate) const IGNORES_STOP_ENV: &str = "MANYTALK_SUPERVISED_IGNORES_STOP";

/// How long a child under [`IGNORES_STOP_ENV`] serves on after its pipe ended (two minutes: past
/// the test's patience of a minute for its parent's exit).
const IGNORED_STOP_LIFE: Duration = Duration::from_secs(120);

/// Whether this child ignores its parent's stop line ([`IGNORES_STOP_ENV`]).
#[cfg(debug_assertions)]
fn ignores_stop() -> bool {
    std::env::var_os(IGNORES_STOP_ENV).is_some_and(|value| value == "1")
}

/// Whether this child ignores its parent's stop line: never, in a build without debug assertions.
#[cfg(not(debug_assertions))]
fn ignores_stop() -> bool {
    false
}

/// The child's demultiplexer: every line of its standard input read, its frame handed on. Answers
/// whether the parent is gone. It closes the pipe after a signal's stop line alone: after the line for
/// the end of the client's input it keeps it open until the child has ended, which may take as long as the
/// calls that came before it. So any other end of the pipe is the parent's own.
fn demultiplex<R: Read>(
    reader: R,
    feeder: Option<&Feeder>,
    started: &Sender<Value>,
    control: &ChildControl,
) -> bool {
    let stop = &control.stop;
    let mut reader = BufReader::new(reader);
    let mut told = false;
    let mut signalled = false;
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
                        // of the client's input after what was queued, and after that one the
                        // evaluations may be told to end, which is no stop of its own.
                        told = true;
                        if ignores_stop() {
                            // The test's sign that the parent took what it stops for.
                            errln!("manytalk: the stop line is ignored");
                            continue;
                        }
                        if how.as_str() == Some("evaluations") {
                            if let Some(feeder) = feeder {
                                feeder.hurry();
                            }
                            continue;
                        }
                        if how.as_str() == Some("signal") {
                            signalled = true;
                            CHILD_STOP.store(true, Ordering::Release);
                        }
                        stop.store(true, Ordering::Release);
                        if let Some(feeder) = feeder {
                            feeder.end();
                        }
                    } else if let Some(floor) = value.get("floor") {
                        // ADR-035 K.7 (slice WS-MV10): the parent took writing over, or names a
                        // new writer; read as fail-safe as the start line.
                        control.floor.put(read_only_word(floor));
                    } else if let Some(requests) = value.get("requests") {
                        // ADR-032 E.10 (slice WS-K92): the requests the image owes an answer.
                        let n = requests
                            .as_int()
                            .and_then(|n| usize::try_from(n).ok())
                            .unwrap_or(0);
                        control.requests.store(n, Ordering::Release);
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
    if told && ignores_stop() {
        // The test knob: told to stop, the child serves on, its input never ending — for
        // `IGNORED_STOP_LIFE` at most, so that a parent that never kills it (a failed test, the
        // parent killed) leaves nothing running.
        std::thread::sleep(IGNORED_STOP_LIFE);
        errln!("manytalk: the ignored stop's time is up; the image ends");
        std::process::exit(1);
    }
    !signalled
}

/// What a child's `ready` line carries beside its unit — `serve`'s private port —, set by the body
/// before it serves.
pub(crate) type ReadyExtra = Arc<Mutex<Vec<(String, Value)>>>;

/// Starts the child's reporter thread, from the child's first moment: a health line every
/// [`HEALTH_EVERY`] from `progress`, and the `ready` line once the body serves; it ends when the
/// body stopped or the parent is gone.
pub(crate) fn report_health(
    out: &FramedOut,
    progress: &Arc<HostProgress>,
    ready_extra: ReadyExtra,
) {
    let out = out.clone();
    let progress = Arc::clone(progress);
    let _ = std::thread::Builder::new()
        .name("supervised-health".to_string())
        .spawn(move || {
            let mut ready = false;
            // A collection seen in the last two seconds counts as one under way: the 200 ms
            // sampling never reads the gap between two collections of one slice as a stuck loop.
            let mut last_round: Option<Instant> = None;
            loop {
                let reading = progress.reading();
                if reading.round_open || progress.collections_now() != reading.collections {
                    last_round = Some(Instant::now());
                }
                let round = last_round.is_some_and(|at| at.elapsed() < Duration::from_secs(2));
                let host = HOST_WORK.load(Ordering::Acquire) > 0;
                if !ready && reading.phase == Phase::Serving {
                    ready = true;
                    let mut fields = vec![(
                        "unit".to_string(),
                        progress.recovered_unit().map_or(Value::Null, Value::count),
                    )];
                    fields.extend(
                        ready_extra
                            .lock()
                            .unwrap_or_else(PoisonError::into_inner)
                            .iter()
                            .cloned(),
                    );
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
                    ("round", Value::Bool(round)),
                    ("hostWork", Value::Bool(host)),
                    (
                        "hostSteps",
                        Value::count(HOST_STEPS.load(Ordering::Relaxed)),
                    ),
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
    let mut body = match config(&link.start) {
        Ok(body) => body,
        Err(message) => {
            errln!("manytalk mcp: {message}");
            return ExitCode::from(1);
        }
    };
    // The parent's word on the floor while the body serves (ADR-035 K.7; slice WS-MV10).
    body.floor = link.control.floor.clone();
    // ADR-032 E.10 (slice WS-K92): the parent's word on the requests in progress.
    body.requests = Arc::clone(&link.control.requests);
    body.page = PageLine(Some(link.out.clone()));
    let progress = Arc::new(HostProgress::default());
    report_health(&link.out, &progress, ReadyExtra::default());
    let code = crate::mcp::body(&body, &channel, &progress);
    link.out.control(&stopped_line(
        code == ExitCode::SUCCESS,
        progress.failure().as_deref(),
    ));
    code
}

/// The characters of an error that a client is told: a build's errors can be many.
const FAILURE_TOLD: usize = 800;

/// The last control line of a child: whether its body ended cleanly, and else the error it ended with, which
/// its standard error has too. The client reads the answers and not that.
pub(crate) fn stopped_line(clean: bool, why: Option<&str>) -> Value {
    let why = why.map_or(Value::Null, |why| {
        let mut told: String = why.trim().chars().take(FAILURE_TOLD).collect();
        if told.len() < why.trim().len() {
            told.push('…');
        }
        Value::str(&told)
    });
    Value::object([(
        "stopped",
        Value::object([("clean", Value::Bool(clean)), ("why", why)]),
    )])
}

/// The error that a child's `stopped` line names.
fn failure_of(stopped: &Value) -> Option<String> {
    stopped
        .get("why")
        .and_then(Value::as_str)
        .map(str::to_string)
}

/// The start line's floor (the batch's seam with WS-MV5; ADR-035 K.7, K6 (b)): the parent took the
/// project's marker and says whether its child writes — `"writes": true` when it holds the marker,
/// else `"writes": false` and `"readOnly"`, the writer in words.
pub(crate) fn floor_fields(read_only: Option<&str>) -> Vec<(String, Value)> {
    match read_only {
        None => vec![("writes".to_string(), Value::Bool(true))],
        Some(writer) => vec![
            ("writes".to_string(), Value::Bool(false)),
            ("readOnly".to_string(), Value::str(writer)),
        ],
    }
}

/// Fail-safe (the batch's re-check): a child writes only when its start line says, explicitly,
/// `"writes": true` and names no writer; anything else — the field missing, another value, a
/// `readOnly` beside it — serves read-only, naming the writer the line names, or saying that the
/// line named none. Answers the read-only words, `None` for a child that writes.
pub(crate) fn read_only_word(start: &Value) -> Option<String> {
    let writes = matches!(start.get("writes"), Some(Value::Bool(true)));
    if writes && start.get("readOnly").is_none() {
        return None;
    }
    Some(start.get("readOnly").and_then(Value::as_str).map_or_else(
        || "the supervisor did not say that this process writes the project".to_string(),
        str::to_string,
    ))
}

/// The port the browser tools of an earlier child bound, which a start line carries as `pagePort`
/// once a child's `ready` line named it (slice WS-MC5): the next child binds it again, so that a
/// tab opened before reconnects to it.
pub(crate) fn page_port(start: &Value) -> Option<u16> {
    start
        .get("pagePort")
        .and_then(Value::as_int)
        .and_then(|port| u16::try_from(port).ok())
        .filter(|&port| port != 0)
}

/// Where a supervised child tells its parent the port and the token the browser tools' page is
/// served under, after every bind (slice WS-MC5's review, S2): `c {"page": {"port": …, "token":
/// …}}` on the pipe to the parent, the children's alone. The first image's line and a rewind's
/// alike, so that the parent's start line for a later child names the page where the tab is —
/// after a rewind that gave way to a free port too. Silent outside a supervised child.
#[derive(Clone, Default)]
pub(crate) struct PageLine(Option<FramedOut>);

impl std::fmt::Debug for PageLine {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(if self.0.is_some() {
            "PageLine(to the parent)"
        } else {
            "PageLine(none)"
        })
    }
}

impl PageLine {
    /// Tells the parent the page's port and token.
    pub(crate) fn tell(&self, port: u16, token: &str) {
        if let Some(out) = &self.0 {
            out.control(&Value::object([(
                "page",
                Value::object([("port", Value::count(port)), ("token", Value::str(token))]),
            )]));
        }
    }
}

/// The page's token a start line carries as `pageToken` (slice WS-MC5): the front's, or the one an
/// earlier child's page line named, so that a tab opened before is admitted by the next image.
pub(crate) fn page_token(start: &Value) -> Option<String> {
    start
        .get("pageToken")
        .and_then(Value::as_str)
        .filter(|token| !token.is_empty() && token.bytes().all(|b| b.is_ascii_hexdigit()))
        .map(str::to_string)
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
    /// Child `generation`'s endpoint answered the parent's ping `key` over HTTP (`serve`).
    Pong(u64, String),
}

/// A child the parent started.
struct Running {
    generation: u64,
    child: Child,
    /// The queue of its standard input's writer thread; dropping it closes the pipe.
    input: Option<Sender<Vec<u8>>>,
    ready: bool,
    stopped_cleanly: bool,
    /// What the parent sends first on a connection to its private listener (`serve`; empty for
    /// `mcp`).
    secret: Vec<u8>,
    /// What its private listener answers it with (`serve`; empty for `mcp`).
    greeting: Vec<u8>,
    /// Whether the child was last told that it owes the client answers (`{"requests": n}`;
    /// ADR-032 E.10, slice WS-K92): a child starts owing none.
    told_requests: bool,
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

    /// Tells the child how many of the client's requests it owes an answer (`{"requests": n}`;
    /// ADR-032 E.10, slice WS-K92) when that changes between none and some: its idle trigger's
    /// "request in progress", which includes a request that waits for nothing its scheduler sees
    /// (an approval in the client's dialog, the browser page's answer). Sent before the line that
    /// makes a request, so that the child reads it first.
    fn tell_requests(&mut self, tracker: &Tracker) {
        if let Some((owes, word)) = requests_word(tracker, self.told_requests) {
            self.told_requests = owes;
            self.control(&word);
        }
    }

    /// Closes the child's standard input: its stop.
    fn close_input(&mut self) {
        self.input = None;
    }

    /// Kills the child and waits for it: the signal first, then its input closed, so that the
    /// child never reads the end of its input as its parent's death and says so (the review's
    /// n10).
    fn kill(&mut self) -> Option<ExitStatus> {
        let _ = self.child.kill();
        self.input = None;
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
        secret: start
            .get("expect")
            .and_then(Value::as_str)
            .map(|g| g.as_bytes().to_vec())
            .unwrap_or_default(),
        greeting: start
            .get("greeting")
            .and_then(Value::as_str)
            .map(|g| g.as_bytes().to_vec())
            .unwrap_or_default(),
        told_requests: false,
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
            Ok(Some(Read1::TooLong(length))) => {
                errln!(
                    "manytalk: a line of {length} bytes from the image's process is longer than {CHILD_LINE}; it is dropped"
                );
            }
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
    limits: Limits,
    last_line: Instant,
    phase: Phase,
    since_slice: Option<Duration>,
    round: bool,
    host_work: bool,
    /// When a line last said that a collection or the host's own work was under way.
    busy_at: Option<Instant>,
    /// Since when every line has said so; `None` after one that did not.
    busy_since: Option<Instant>,
    /// How many steps of the host's work the last line told, and when a line last told of more.
    steps: Option<i64>,
    stepped_at: Option<Instant>,
    /// When the last stretch ended that took longer than a connection waits ([`Limits::accept`]).
    long_until: Option<Instant>,
}

impl Watch {
    fn new(limits: Limits, now: Instant) -> Watch {
        Watch {
            limits,
            last_line: now,
            phase: Phase::Starting,
            since_slice: None,
            round: false,
            host_work: false,
            busy_at: None,
            busy_since: None,
            steps: None,
            stepped_at: None,
            long_until: None,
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
        self.host_work = matches!(line.get("hostWork"), Some(Value::Bool(true)));
        let steps = line.get("hostSteps").and_then(Value::as_int);
        if self.host_work && self.steps.is_some() && steps != self.steps {
            self.stepped_at = Some(now);
        }
        self.steps = steps;
        if self.busy() {
            self.busy_at = Some(now);
            self.busy_since.get_or_insert(now);
        } else if let Some(since) = self.busy_since.take()
            && now.saturating_duration_since(since) > self.limits.accept
        {
            self.long_until = Some(now);
        }
    }

    /// How long what is under way has got no further: since it began, or since its last step.
    fn stuck(&self, since: Instant, now: Instant) -> Duration {
        let from = self.stepped_at.map_or(since, |at| at.max(since));
        now.saturating_duration_since(from)
    }

    /// Whether a collection or the host's own work is under way, which may hold a slice up.
    fn busy(&self) -> bool {
        self.round || self.host_work
    }

    /// Whether the child serves: the deadlines of the requests run.
    fn serving(&self) -> bool {
        self.phase == Phase::Serving
    }

    /// Whether the child can answer now, so that the deadlines of requests and of a ping run: it
    /// serves, and neither a collection nor the host's own work holds its slice up. One stretch of
    /// such work holds the deadlines for [`Limits::round`] at most, and for [`Limits::work`] while it
    /// counts steps, as it may hold a slice.
    fn answers(&self, now: Instant) -> bool {
        self.serving()
            && self.busy_since.is_none_or(|since| {
                self.stuck(since, now) > self.limits.round
                    || now.saturating_duration_since(since) > self.limits.work
            })
    }

    /// Why the child is hung, if it is (the module documentation).
    pub(crate) fn verdict(&self, now: Instant) -> Option<String> {
        let silent = now.saturating_duration_since(self.last_line);
        if silent > self.limits.silence {
            return Some(format!(
                "no line came from its process for {} s",
                silent.as_secs()
            ));
        }
        if self.phase == Phase::Serving
            && let Some(since) = self.since_slice
        {
            let is_hung = if let Some(busy) = self.busy_since {
                since > self.limits.work
                    || since > self.limits.round && self.stuck(busy, now) > self.limits.round
            } else {
                since > self.limits.slice
            };
            if is_hung {
                return Some(format!(
                    "no slice of its host loop ended for {} s{}",
                    since.as_secs(),
                    if self.round {
                        " (a collection's pause included)"
                    } else if self.host_work {
                        " (the host's own work included)"
                    } else {
                        ""
                    }
                ));
            }
        }
        None
    }

    /// Why a serving child is hung that accepts no connection, if it is (m8): `oldest` is since when
    /// the oldest one waits, `last_accept` when the child last took one.
    ///
    /// Inside a slice that a collection or the host's own work holds up the image accepts nothing,
    /// so [`Limits::accept`] counts from the last line that named such work — not from its end,
    /// which the next line tells before the image has taken the connections that wait. All of it
    /// together is bounded by [`Limits::round`], as a slice is. Of a stretch that counts steps only
    /// the time since the last one goes into that bound, and afterwards none of a long one's; then
    /// [`Limits::work`] is the bound. Short stretches again and again go into it, steps or not.
    fn refusal(
        &self,
        oldest: Option<Instant>,
        last_accept: Option<Instant>,
        now: Instant,
    ) -> Option<String> {
        if !self.serving() {
            return None;
        }
        let waits = oldest?.max(last_accept.unwrap_or(oldest?));
        let idle = self.busy_at.map_or(waits, |at| at.max(waits));
        let longest = self.limits.round.max(self.limits.accept);
        let passed = |since: Instant, limit: Duration| {
            (now.saturating_duration_since(since) > limit).then_some(limit)
        };
        let counted = self.long_until.map_or(waits, |at| at.max(waits));
        let in_all = match self.busy_since.map(|since| since.max(counted).min(now)) {
            Some(since) => since.saturating_duration_since(counted) + self.stuck(since, now),
            None => now.saturating_duration_since(counted),
        };
        let limit = passed(waits, self.limits.work.max(longest))
            .or_else(|| (in_all > longest).then_some(longest))
            .or_else(|| passed(idle, self.limits.accept))?;
        Some(format!(
            "it accepted no connection for {} s while one waited",
            limit.as_secs()
        ))
    }
}

// ----------------------------------------------------------------------------------------------
// The requests in flight.

/// A request of the client's that the parent forwarded and no response answered yet.
#[derive(Clone, Debug)]
pub(crate) struct Request {
    /// What names the request: its id as JSON text over stdio, its connection over HTTP.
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
    /// When its deadline started counting; `None` while a call before it in its workspace waits
    /// (C.4: one call at a time is in a workspace's session).
    started: Option<Instant>,
    /// Whether its answer began (an event stream over HTTP): alive, its deadline no longer runs,
    /// and it holds its workspace until its answer ends.
    answering: bool,
}

impl Request {
    /// A request's line read: `None` for a notification, a response or what does not read.
    fn of(line: &[u8], generation: u64, limits: &Limits, cap: Duration) -> Option<Request> {
        let value = json::parse_message(line).ok()?;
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
            // Both run an evaluation under the call's own limit. One that waits at its error
            // (D243) has answered its call: no request is open, and nothing here counts.
            Some("evaluate" | "answer_evaluation") => {
                arguments
                    .and_then(|a| a.get("timeoutSeconds"))
                    .and_then(Value::as_int)
                    .and_then(|s| u64::try_from(s).ok())
                    .map_or(EVALUATE_DEFAULT, Duration::from_secs)
                    + limits.margin
            }
            Some("run_tests") => cap + limits.margin,
            _ => limits.call,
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
            answering: false,
        })
    }

    fn describe(&self) -> String {
        match &self.tool {
            Some(tool) => format!("tools/call {tool}"),
            None => self.method.clone(),
        }
    }
}

/// What the deadlines say ([`Tracker::check`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Check {
    /// Nothing is overdue, or the endpoint was asked and may still answer.
    Fine,
    /// A request is past its deadline: ask the endpoint whether it is alive (a ping), for this
    /// reason.
    Probe(String),
    /// The endpoint answered no ping within its limit: hung, for this reason.
    Hung(String),
}

/// What becomes of a line of the client's ([`Tracker::client_line`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ClientLine {
    /// It goes on to the child.
    Child,
    /// The client's answer to a request of the image's that the parent withdrew (its id, as JSON
    /// text; slice WS-K47): taken for no question, kept from the child.
    Withdrawn(String),
}

/// The requests in flight and what the client's session needs carried to a new child (the
/// module documentation). A request past its deadline does not kill the image by itself: the
/// parent asks the endpoint whether it is alive — a `ping` it answers whatever a call waits for,
/// a workspace's earlier call, an approval in Claude Code's dialog or the browser page, a long
/// evaluation —, and only an endpoint that does not answer within [`Limits::probe`] is hung;
/// one that answers starts the overdue deadlines again.
#[derive(Debug, Default)]
pub(crate) struct Tracker {
    limits: Limits,
    requests: Vec<Request>,
    /// The requests a dead child left, answered once a new one is ready.
    held: Vec<Request>,
    /// The ids, as JSON text, of the server's requests to the client not yet answered — nor
    /// withdrawn by the image's `notifications/cancelled` (an approval's question that expired or
    /// was answered elsewhere; slice WS-MV9).
    /// Each with when it was sent: one open for [`Limits::hold`] leaves for `withdrawn`, the
    /// parent withdrawing it from the client and answering it to the image ([`Tracker::hold`]).
    server_requests: BTreeMap<String, Instant>,
    /// The ids, as JSON text, of the server's requests the bound withdrew (slice WS-K47): every
    /// answer of the client's to one is taken for no question, never handed to the child that
    /// asked, until that child sends a request of the id again or is gone.
    withdrawn: BTreeSet<String>,
    /// The client's `initialize` line, and its `notifications/initialized`.
    initialize: Option<Vec<u8>>,
    initialized: Option<Vec<u8>>,
    /// The ids of responses to swallow: those to the parent's copies of `initialize` and its
    /// pings.
    swallow: BTreeSet<String>,
    /// Since when the deadlines are held.
    held_since: Option<Instant>,
    /// `run_tests`' cap of a whole run (E.4).
    cap: Duration,
    /// The parent's ping in flight: its key, when it was sent, and why.
    probe: Option<(String, Instant, String)>,
    /// How many lines of the client's the endpoint answers under an id the tracker does not key
    /// (slice WS-K63's re-review): one that is no JSON text, too long, a batch, one whose `id` is
    /// no string and no integer that fits an `i64` (`null`, `true`, `{}`, `[]`, `1.5`, a bigger
    /// integer), one whose `method` is no string, one whose `jsonrpc` is not `"2.0"` and that is
    /// no keyed request ([`answered_unkeyed`]). Each is owed until an answer comes that no tracked
    /// request takes: the endpoint answers every such line once, under `id` null or an id that
    /// the tracker does not keep for want of a method (`McpEndpoint>>receive:exchange:session:`).
    unkeyed: usize,
    /// The pings sent so far.
    probes: u64,
}

impl Tracker {
    fn new(limits: Limits, cap: Duration) -> Tracker {
        Tracker {
            limits,
            cap,
            ..Tracker::default()
        }
    }

    /// A request goes in at `now`: its deadline counts from now unless an earlier call of its
    /// workspace is still in flight.
    fn add(&mut self, mut request: Request, now: Instant) {
        let waits = request.workspace.is_some()
            && self
                .requests
                .iter()
                .any(|r| r.workspace == request.workspace);
        request.started = (!waits).then_some(now);
        self.requests.retain(|r| r.key != request.key);
        self.requests.push(request);
    }

    /// The request `key` ended — answered, cancelled, its connection gone —: it leaves, and the
    /// next call of its workspace starts counting now (C.4).
    /// Answers whether a request in flight had the key.
    fn finish(&mut self, key: &str, now: Instant) -> bool {
        let found = self.requests.iter().position(|r| r.key == key);
        if let Some(at) = found {
            let finished = self.requests.remove(at);
            if finished.workspace.is_some()
                && let Some(next) = self
                    .requests
                    .iter_mut()
                    .find(|r| r.workspace == finished.workspace && r.started.is_none())
            {
                next.started = Some(now);
            }
        }
        self.held.retain(|r| r.key != key);
        found.is_some()
    }

    /// The answer of request `key` began: alive; it keeps its workspace until it ends.
    fn answering(&mut self, key: &str) {
        if let Some(request) = self.requests.iter_mut().find(|r| r.key == key) {
            request.answering = true;
        }
    }

    /// A line of the client's for child `generation`, and whether it goes on to the child: an
    /// answer to a question the parent withdrew does not (slice WS-K47).
    fn client_line(&mut self, line: &[u8], generation: u64, now: Instant) -> ClientLine {
        let Ok(value) = json::parse_message(line) else {
            // No JSON text: the endpoint answers it with JSON-RPC's parse error, `id` null.
            self.unkeyed += 1;
            return ClientLine::Child;
        };
        if answered_unkeyed(&value) {
            self.unkeyed += 1;
            return ClientLine::Child;
        }
        match (value.get("method").and_then(Value::as_str), value.get("id")) {
            (Some("initialize"), Some(_)) => self.initialize = Some(line.to_vec()),
            (Some("notifications/initialized"), None) => self.initialized = Some(line.to_vec()),
            (Some("notifications/cancelled"), None) => {
                // The client gave the request up: nothing more is sent for it, by the image (E.4)
                // or by the parent at a crash, and its deadline is gone (the review's M2).
                if let Some(id) = value.get("params").and_then(|p| p.get("requestId")) {
                    let _ = self.finish(&json::render(id), now);
                }
                return ClientLine::Child;
            }
            (None, Some(id)) => {
                // The client's answer to a request of the server's (an elicitation). Every one to
                // a question the parent withdrew is taken for none: whoever cancels a request
                // ignores its later response (the cancellation page of revision 2025-11-25), and
                // the image may still hold the approval it asked for.
                let key = json::render(id);
                if self.withdrawn.contains(&key) {
                    return ClientLine::Withdrawn(key);
                }
                self.server_requests.remove(&key);
                return ClientLine::Child;
            }
            _ => {}
        }
        if let Some(request) = Request::of(line, generation, &self.limits, self.cap) {
            self.add(request, now);
        }
        ClientLine::Child
    }

    /// A message of the child's for the client: whether it goes on to the client (a response to the
    /// parent's own `initialize` or ping does not).
    fn child_message(&mut self, line: &[u8], now: Instant) -> bool {
        let Ok(value) = json::parse_message(line) else {
            return true;
        };
        match (value.get("method").and_then(Value::as_str), value.get("id")) {
            (None, Some(id)) => {
                let key = json::render(id);
                if self.probe.as_ref().is_some_and(|(probe, ..)| *probe == key) {
                    self.probe_answered(now);
                    return false;
                }
                if self.swallow.remove(&key) {
                    return false;
                }
                if !self.finish(&key, now) {
                    // An answer no tracked request takes: one unkeyed line answered (slice
                    // WS-K63's re-review).
                    self.unkeyed = self.unkeyed.saturating_sub(1);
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
                let key = json::render(id);
                // An id asked again is the new request's, whose answer the child takes.
                self.withdrawn.remove(&key);
                self.server_requests.insert(key, now);
            }
            (Some("notifications/cancelled"), None) => {
                // The image withdrew a request of its own (an elicitation whose approval expired,
                // was answered in the browser page, or whose call or workspace ended; slice
                // WS-MV9): it waits for the client no longer, so it holds no deadline.
                if let Some(id) = value.get("params").and_then(|p| p.get("requestId")) {
                    self.server_requests.remove(&json::render(id));
                }
            }
            _ => {}
        }
        true
    }

    /// Holds or releases the deadlines, a ping's among them: held while the child cannot answer
    /// ([`Watch::answers`]) or a request of the server's waits for the client, the time held added
    /// back when they run again. A request of
    /// the server's open for [`Limits::hold`], neither answered nor withdrawn by the image, holds
    /// nothing from then on: answers the ids, as JSON text, of those it dropped now, which the
    /// parent withdraws toward the client as at a restart ([`withdrawal_line`]) and answers to the
    /// image with the supervisor's mark ([`withdrawn_answer_line`]; slice WS-K47, WS-MV9's
    /// re-check n3); the client's every later answer to one is taken for no question
    /// ([`Tracker::client_line`]).
    fn hold(&mut self, answers: bool, now: Instant) -> Vec<String> {
        let bound = self.limits.hold;
        let dropped: Vec<String> = self
            .server_requests
            .iter()
            .filter(|(_, sent)| now.saturating_duration_since(**sent) >= bound)
            .map(|(id, _)| id.clone())
            .collect();
        for id in &dropped {
            self.server_requests.remove(id);
            self.withdrawn.insert(id.clone());
        }
        let held = !answers || !self.server_requests.is_empty();
        match (held, self.held_since) {
            (true, None) => self.held_since = Some(now),
            (false, Some(since)) => {
                // What began during the hold was held only from then on. With the whole of it added, its
                // deadline began in the future, as long after now as the hold had stood before.
                let resume = |began: &mut Instant| {
                    *began += now.saturating_duration_since(since.max(*began));
                };
                for request in &mut self.requests {
                    if let Some(started) = &mut request.started {
                        resume(started);
                    }
                }
                if let Some((_, sent, _)) = &mut self.probe {
                    resume(sent);
                }
                self.held_since = None;
            }
            _ => {}
        }
        dropped
    }

    /// The request past its deadline, if one is.
    pub(crate) fn overdue(&self, now: Instant) -> Option<String> {
        if self.held_since.is_some() {
            return None;
        }
        self.requests.iter().find_map(|request| {
            let started = request.started.filter(|_| !request.answering)?;
            (now.saturating_duration_since(started) > request.limit).then(|| {
                format!(
                    "{} got no answer within {} s",
                    request.describe(),
                    request.limit.as_secs()
                )
            })
        })
    }

    /// What the deadlines say at `now`: a ping wanted, the endpoint hung, or nothing.
    pub(crate) fn check(&mut self, now: Instant) -> Check {
        if let Some((_, sent, why)) = &self.probe {
            if self.held_since.is_none() && now.saturating_duration_since(*sent) > self.limits.probe
            {
                return Check::Hung(format!(
                    "{why}, and the endpoint answered no ping within {} s",
                    self.limits.probe.as_secs()
                ));
            }
            return Check::Fine;
        }
        match self.overdue(now) {
            Some(why) => Check::Probe(why),
            None => Check::Fine,
        }
    }

    /// The parent's ping went out at `now` for `why`: its key, whose answer is swallowed.
    fn probe_sent(&mut self, key: String, now: Instant, why: String) {
        self.probes += 1;
        self.probe = Some((key, now, why));
    }

    /// The next ping's key.
    fn probe_key(&self, generation: u64) -> String {
        format!("manytalk-supervisor-ping-{generation}-{}", self.probes + 1)
    }

    /// The endpoint answered the ping: alive; every deadline that passed counts again from now.
    fn probe_answered(&mut self, now: Instant) {
        self.probe = None;
        for request in &mut self.requests {
            if let Some(started) = &mut request.started
                && now.saturating_duration_since(*started) > request.limit
            {
                *started = now;
            }
        }
    }

    /// Child `generation` is gone: its requests are held for the answer. Answers the ids, as JSON
    /// text, of its requests to the client still open — an approval's question —, which the parent
    /// withdraws toward the client (slice WS-MV9, the review's m1): nobody else will.
    fn child_gone(&mut self, generation: u64) -> Vec<String> {
        let (gone, kept): (Vec<Request>, Vec<Request>) = self
            .requests
            .drain(..)
            .partition(|r| r.generation <= generation);
        self.held.extend(gone);
        self.requests = kept;
        let open = std::mem::take(&mut self.server_requests)
            .into_keys()
            .collect();
        // A new child's requests are its own, whatever their ids; the dead child's unkeyed lines
        // are answered by nobody.
        self.withdrawn.clear();
        self.unkeyed = 0;
        self.swallow.clear();
        self.held_since = None;
        self.probe = None;
        open
    }

    /// The lines a new child is sent first, so that a legacy client's session goes on: its
    /// `initialize` under an id of the parent's (whose response is swallowed) and its
    /// `notifications/initialized`.
    fn replay(&mut self, generation: u64) -> Vec<Vec<u8>> {
        let mut lines = Vec::new();
        if let Some(initialize) = &self.initialize
            && let Ok(Value::Object(mut members)) = json::parse_message(initialize)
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

    /// A line of the client's too long to hand on: the endpoint answers it with JSON-RPC's parse
    /// error, `id` null (`McpEndpoint>>refuseOversizeLine:`), so it is owed as an unkeyed one.
    fn client_too_long(&mut self) {
        self.unkeyed += 1;
    }

    /// Whether the child owes the client an answer: a request it was sent that neither a response
    /// nor the client's cancellation ended yet, or a line it answers under an id the tracker does
    /// not key (slice WS-K63: the bound on the stop's beginning counts only while it owes none).
    fn owes_answers(&self) -> bool {
        !self.requests.is_empty() || self.unkeyed > 0
    }

    /// The requests of the client that got no answer, taken: what a stop cut off.
    fn take_unanswered(&mut self) -> Vec<Request> {
        let mut unanswered = self.take_held();
        unanswered.append(&mut self.requests);
        unanswered
    }

    /// The held requests, taken.
    fn take_held(&mut self) -> Vec<Request> {
        std::mem::take(&mut self.held)
    }
}

/// Whether a message of the child's is an answer — a response, with an `id` and no `method` —:
/// progress after a signal past the end of the input (slice WS-K63's third review).
fn is_answer(message: &[u8]) -> bool {
    json::parse_message(message)
        .is_ok_and(|value| value.get("id").is_some() && value.get("method").is_none())
}

/// Whether the endpoint answers the client's `message` under an id the tracker does not key (slice
/// WS-K63's re-review), as `McpEndpoint>>receive:exchange:session:` answers: a batch or a scalar
/// with `id` null; a `jsonrpc` other than `"2.0"`, a `method` that is no string and a request
/// under the message's id when that is a string or an integer that fits an `i64`, by which it is
/// keyed here, and else under `id` null (`McpEndpoint class>>isRequestId:`). A notification
/// and a response of the client's are answered by nothing.
fn answered_unkeyed(message: &Value) -> bool {
    if !matches!(message, Value::Object(_)) {
        return true;
    }
    let keyed = |id: &Value| matches!(id, Value::Str(_) | Value::Int(_));
    let id = message.get("id");
    let method = message.get("method");
    let keyed_request = method.and_then(Value::as_str).is_some() && id.is_some_and(keyed);
    if message.get("jsonrpc").and_then(Value::as_str) != Some("2.0") {
        return !keyed_request;
    }
    match (method, id) {
        (None, _) | (Some(Value::Str(_)), None) => false,
        (Some(Value::Str(_)), Some(id)) => !keyed(id),
        (Some(_), _) => true,
    }
}

/// The parent's `notifications/cancelled` toward the client of a request of the image's that is
/// left open (`id` its JSON text), the reason "the image `what`: nothing was written": one a dead
/// child sent (slice WS-MV9, the review's m1), whose dialog answers no image now and whose late
/// answer reaches the new child, which numbers its questions afresh and takes it for none; or one
/// open past [`Limits::hold`] (slice WS-K47), whose late answers the parent keeps from the child
/// ([`Tracker::client_line`]) and which it answers to the image itself ([`withdrawn_answer_line`]).
pub(crate) fn withdrawal_line(id: &str, what: &str) -> Vec<u8> {
    let id = json::parse_message(id.as_bytes()).unwrap_or(Value::Null);
    let message = Value::object([
        ("jsonrpc", Value::str("2.0")),
        ("method", Value::str("notifications/cancelled")),
        (
            "params",
            Value::object([
                ("requestId", id),
                (
                    "reason",
                    Value::str(format!("the image {what}: nothing was written")),
                ),
            ]),
        ),
    ]);
    json::render(&message).into_bytes()
}

/// The parent's answer to the image for a request of its own that the parent withdrew from the
/// client past [`Limits::hold`] (`id` its JSON text; slice WS-K47): a JSON-RPC error response
/// marked as the supervisor's — code [`WITHDRAWN_CODE`] (implementation-defined) and data
/// `{"withdrawnBy":"supervisor"}` —, message `text`. The image tells it from a client's own error
/// (`McpEndpoint >> isSupervisorWithdrawal:`, any other error response a no, declined): the
/// approval is forgotten as unanswered and the call it held answered `approvalTimedOut`, as an
/// expired approval's call is, rather than waiting for the client's own limit
/// (`McpEndpoint >> timeOut:for:`).
pub(crate) fn withdrawn_answer_line(id: &str, text: &str) -> Vec<u8> {
    let id = json::parse_message(id.as_bytes()).unwrap_or(Value::Null);
    let message = Value::object([
        ("jsonrpc", Value::str("2.0")),
        ("id", id),
        (
            "error",
            Value::object([
                ("code", Value::Int(WITHDRAWN_CODE)),
                ("message", Value::str(text)),
                (
                    "data",
                    Value::object([("withdrawnBy", Value::str("supervisor"))]),
                ),
            ]),
        ),
    ]);
    json::render(&message).into_bytes()
}

/// The error code of the parent's answer for a request it withdrew ([`withdrawn_answer_line`]),
/// which the image reads with its data's mark (`McpEndpoint >> isSupervisorWithdrawal:`).
const WITHDRAWN_CODE: i64 = -32099;

/// The answer to `request`, which a dead child left in flight: a tool error for a `tools/call`
/// (tag `restarted`), JSON-RPC's internal error for any other request (J.6).
pub(crate) fn answer_line(request: &Request, text: &str) -> Vec<u8> {
    tagged_answer_line(request, "restarted", text)
}

/// [`answer_line`] under another tag: `stopped` for a call that a stop cut off.
fn tagged_answer_line(request: &Request, tag: &str, text: &str) -> Vec<u8> {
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
                    Value::object([("tag", Value::str(tag)), ("text", Value::str(text))]),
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
fn given_up_text(what: &str, limits: &Limits, why: Option<&str>) -> String {
    format!(
        // ADR-035 J.6.
        "The image {what} and was not restarted: {} restarts within {} s stop the restarting.{} Reconnect the server (in Claude Code, /mcp) to start it afresh; its start \
         recovers the session from the change journal.",
        limits.restarts,
        limits.window.as_secs(),
        why.map_or(String::new(), |why| format!(
            " Its last start failed: {why}. Fix that first."
        ))
    )
}

/// A restart's count within the window, and whether the restarting stops: [`Limits::restarts`]
/// restarts within [`Limits::window`].
#[derive(Debug, Default)]
pub(crate) struct Restarts(VecDeque<Instant>);

impl Restarts {
    /// Asks for one more restart at `now`: `true` when it may be made (and counts it).
    pub(crate) fn allow(&mut self, limits: &Limits, now: Instant) -> bool {
        while self
            .0
            .front()
            .is_some_and(|at| now.saturating_duration_since(*at) >= limits.window)
        {
            self.0.pop_front();
        }
        if self.0.len() >= limits.restarts {
            return false;
        }
        self.0.push_back(now);
        true
    }

    fn count(&self) -> usize {
        self.0.len()
    }
}

/// Removes what a gone child left under the project's build directory: a read-only process's
/// image, which WS-MV5 names by its process's pid (`<name>.readonly-<pid>.mtimage`) and which a
/// child that was killed never removed (the review's seam with WS-MV5).
fn remove_child_leftovers(build: Option<&std::path::Path>, pid: u32) {
    let Some(build) = build else {
        return;
    };
    let suffix = format!(".readonly-{pid}.mtimage");
    if let Ok(entries) = std::fs::read_dir(build) {
        for entry in entries.flatten() {
            if entry.file_name().to_string_lossy().ends_with(&suffix) {
                let _ = std::fs::remove_file(entry.path());
            }
        }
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
    /// The project's build directory, when a project is served (its journal recovers).
    pub build: Option<std::path::PathBuf>,
    /// What the start line carries beside the restart — WS-MV5's `readOnly`, the parent's word on
    /// whether the child writes.
    pub start: Vec<(String, Value)>,
    /// A read-only parent's watch on the project's marker (ADR-035 K.7; slice WS-MV10), to take
    /// writing over when the writer ends.
    pub floor: Option<crate::takeover::FloorWatch>,
}

/// How the parent's loop ends.
enum Ending {
    /// With this code.
    Code(ExitCode),
}

/// The parent of `manytalk mcp` (the module documentation): the client's channel over standard
/// input and output, the child started and restarted. Answers the command's exit code.
pub(crate) fn mcp(parent: McpParent) -> ExitCode {
    let limits = Limits::from_env();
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
        limits,
        tracker: Tracker::new(limits, Duration::from_secs(1500)),
        restarts: Restarts::default(),
        generation: 0,
        project: parent.build.is_some(),
        build: parent.build.clone(),
        start: parent.start.clone(),
        ever_ready: false,
        watch: Watch::new(limits, Instant::now()),
        late: Vec::new(),
        restarting: None,
        failure: None,
        floor: parent.floor,
        taken: None,
    };
    let mut running = match state.spawn(None) {
        Ok(running) => running,
        Err(message) => {
            errln!("manytalk mcp: {message}");
            return ExitCode::from(1);
        }
    };
    let Ending::Code(code) = state.serve(&mut running, &inbox, &client, parent.termination);
    // What the reader still hands on, which a signal overtook: a moment, and no longer than it comes.
    let until = Instant::now() + Duration::from_millis(50);
    while Instant::now() < until
        && let Ok(event) = inbox.recv_timeout(Duration::from_millis(5))
    {
        if let Event::Client(Read1::Line(line)) = event {
            state.late.push(line);
        }
    }
    for line in std::mem::take(&mut state.late) {
        // Under no child's number: a request that no image was handed.
        let _ = state.tracker.client_line(&line, UNBEGUN, Instant::now());
    }
    tell_unanswered(&mut state.tracker, &client);
    let _ = client.output.close(Duration::from_millis(500));
    code
}

/// How often the supervisor looks, after the end of the input, whether anybody reads the answers still.
const LOOK_FOR_READER: Duration = Duration::from_secs(1);

/// Whether nobody reads any more what the command writes to its standard output.
fn reader_gone(client: &Channel) -> bool {
    #[cfg(unix)]
    return client.output.is_broken() || mt_platform::reader_gone(&std::io::stdout());
    // There a write alone says so: MCP's `ping`, which each side may send at any time. Its answer can't
    // come, for the input has ended, and the next look finds what became of it.
    #[cfg(not(unix))]
    {
        const PING: &[u8] = br#"{"jsonrpc":"2.0","id":"manytalk-is-read","method":"ping"}"#;
        client.output.write_line(PING).is_err() || client.output.is_broken()
    }
}

/// The number of the child that a request went to which came too late for any.
const UNBEGUN: u64 = u64::MAX;

/// What a stop cut off is no silent loss: each call that the client sent and the image did not answer
/// is answered, and standard error names them.
fn tell_unanswered(tracker: &mut Tracker, client: &Channel) {
    let unanswered = tracker.take_unanswered();
    if unanswered.is_empty() {
        return;
    }
    for request in &unanswered {
        let _ = client.output.write_line(&tagged_answer_line(
            request,
            "stopped",
            if request.generation == UNBEGUN {
                NOT_BEGUN
            } else {
                CUT_OFF
            },
        ));
    }
    const NAMED: usize = 10;
    let mut names: Vec<String> = unanswered
        .iter()
        .take(NAMED)
        .map(|request| format!("{} (id {})", request.describe(), json::render(&request.id)))
        .collect();
    if unanswered.len() > NAMED {
        names.push(format!("and {} more", unanswered.len() - NAMED));
    }
    errln!(
        "manytalk mcp: {} without an answer when the image stopped, and answered as such: {}",
        match unanswered.len() {
            1 => "1 request was".to_string(),
            n => format!("{n} requests were"),
        },
        names.join(", ")
    );
}

/// What a request is answered that a stop cut off.
const CUT_OFF: &str = "The server stopped before it answered this call, and can't say how far it \
                       came: it may be done, or a part of it, or nothing. Start the server again \
                       and look what is there before you make the call again.";

/// And one that came when the image was stopping already.
const NOT_BEGUN: &str = "The server stopped before it took this call: nothing of it was done.";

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
    limits: Limits,
    tracker: Tracker,
    restarts: Restarts,
    generation: u64,
    project: bool,
    build: Option<std::path::PathBuf>,
    start: Vec<(String, Value)>,
    ever_ready: bool,
    watch: Watch,
    /// The client's lines that came once the image was told to stop: nothing took them.
    late: Vec<Vec<u8>>,
    /// What the last restart was for, until its child is ready.
    restarting: Option<String>,
    /// The error that the last child ended with, until another one is ready.
    failure: Option<String>,
    /// While the parent serves the project read-only, its watch on the marker (ADR-035 K.7; slice
    /// WS-MV10).
    floor: Option<crate::takeover::FloorWatch>,
    /// The marker this parent took over when the writer ended, held across every restart as a
    /// writer's start holds it, and released when the parent ends.
    taken: Option<crate::mcp::ProjectLock>,
}

impl Drop for Parent {
    /// The marker a take-over took is released with the parent, after its child ended — as the
    /// front releases the one it took at the start.
    fn drop(&mut self) {
        if let Some(lock) = self.taken.take() {
            lock.release();
        }
    }
}

/// How long the parent waits for its child's stop after the client went away: the child's own
/// limit and a margin, from the moment its stop began (the beginning itself bounded, for an idle
/// child, by [`Limits::stop`] after the end of the input; slice WS-K63).
fn stop_wait(signal: bool) -> Duration {
    if signal {
        crate::mcp::STOP_AFTER_SIGNAL + Duration::from_millis(150)
    } else {
        crate::mcp::STOP_AFTER_INPUT + Duration::from_secs(1)
    }
}

/// A fresh secret of 16 bytes of operating-system entropy, as hex.
fn fresh_secret() -> Result<String, String> {
    mt_net::entropy::session_token().map_err(|error| format!("cannot draw a secret: {error}"))
}

impl Parent {
    /// While the project is served read-only: the marker tried, at most every
    /// [`crate::takeover::POLL`] (ADR-035 K.7; slice WS-MV10). Taken — the writer ended —, this
    /// parent writes: it says so in `mcp.writer`, removes what a writer's start removes, holds the
    /// marker, starts every later child writing and tells this one (`{"floor": …}`), whose body
    /// opens the journal before its floor. Held under new words — another reader won, or a new
    /// start —, the floor names the new writer, in the start line and to the child.
    fn poll_floor(&mut self, running: &Running, now: Instant) {
        let Some(watch) = self.floor.as_mut() else {
            return;
        };
        let read_only = match watch.poll(now) {
            None => return,
            Some(crate::takeover::FloorChange::Took(lock)) => {
                watch.took(&lock);
                self.taken = Some(lock);
                self.floor = None;
                None
            }
            Some(crate::takeover::FloorChange::Writer(words, changed)) => {
                if changed {
                    errln!(
                        "manytalk {}: {words} writes this project now; this process still serves it read-only",
                        self.role.name()
                    );
                }
                Some(words)
            }
        };
        self.start
            .retain(|(key, _)| key != "writes" && key != "readOnly");
        self.start.extend(floor_fields(read_only.as_deref()));
        running.control(&crate::takeover::floor_line(read_only.as_deref()));
    }

    /// The port a child's browser tools bound and the page's token, as its `{"page": …}` line
    /// names them after every bind — its first image's and every rewind's (slice WS-MC5 and its
    /// review, S2) —, kept in the start line of every later child (`pagePort`, `pageToken`),
    /// which serves the page under them again: a token fresh when the port before was taken.
    fn keep_page(&mut self, page: &Value) {
        let port = page
            .get("port")
            .and_then(Value::as_int)
            .and_then(|port| u16::try_from(port).ok())
            .filter(|&port| port != 0);
        let token = page
            .get("token")
            .and_then(Value::as_str)
            .filter(|token| !token.is_empty() && token.bytes().all(|b| b.is_ascii_hexdigit()));
        if let (Some(port), Some(token)) = (port, token) {
            self.start
                .retain(|(key, _)| key != "pagePort" && key != "pageToken");
            self.start
                .push(("pagePort".to_string(), Value::count(port)));
            self.start
                .push(("pageToken".to_string(), Value::str(token)));
        }
    }

    /// Starts the next child, after `restarted` (why) for a restart.
    fn spawn(&mut self, restarted: Option<&str>) -> Result<Running, String> {
        self.generation += 1;
        let mut start: Vec<(String, Value)> = self.start.clone();
        if self.role == Role::Serve {
            // Two secrets of this child's alone (the module documentation, "The held port"): the
            // parent's, which proves the parent to the child's listener, and the child's
            // greeting, which proves the child to the parent.
            start.push(("expect".to_string(), Value::str(fresh_secret()?)));
            start.push(("greeting".to_string(), Value::str(fresh_secret()?)));
        }
        if let Some(why) = restarted {
            start.push((
                "restarted".to_string(),
                Value::str(format!(
                    "after the image {why} (restart {} of at most {} within {} s)",
                    self.restarts.count(),
                    self.limits.restarts,
                    self.limits.window.as_secs()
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
        self.watch = Watch::new(self.limits, Instant::now());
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
        // Slice WS-K63: after the end of the input, since when the child has been idle without
        // beginning its stop — the moment from which `Limits::stop` bounds that time.
        let mut idle_since: Option<Instant> = None;
        // Slice WS-K63's third review: whether evaluations were told to end after the end of the input,
        // for a signal or because nobody reads any more, how many signals came, and the deadline that
        // the limit sets for the child's next progress from then on.
        let mut hurried = false;
        let mut signals = 0;
        // When to look next whether anybody reads the answers still, after the end of the input.
        let mut look: Option<Instant> = None;
        let mut no_progress_until: Option<Instant> = None;
        loop {
            let event = inbox.recv_timeout(Duration::from_millis(100));
            let now = Instant::now();
            // An answer of the child's came in this turn: progress (slice WS-K63's third review).
            let mut answered = false;
            if termination.swap(false, Ordering::AcqRel) {
                signals += 1;
                match &stopping {
                    None => {
                        running.control(&Value::object([("stop", Value::str("signal"))]));
                        running.close_input();
                        stopping = Some((now + stop_wait(true), true));
                    }
                    Some((_, false)) if signals == 1 => {
                        // Slice WS-K63's third review: after the end of the input a signal bounds
                        // only the time without progress (below), so that a child working through
                        // its queue finishes and stops cleanly, as MCP's shutdown over stdio
                        // expects of a server whose input was closed. Evaluations and runs of tests
                        // end at once: they have no end that anybody could wait for.
                        errln!(
                            "manytalk mcp: a signal after the end of the input; evaluations end, the image finishes what writes, and is told to stop at once after {} ms without progress",
                            self.limits.progress.as_millis()
                        );
                        if !hurried {
                            hurried = true;
                            running.control(&Value::object([("stop", Value::str("evaluations"))]));
                        }
                    }
                    Some((_, false)) => {
                        errln!("manytalk mcp: a second signal; the image stops at once");
                        running.control(&Value::object([("stop", Value::str("signal"))]));
                        running.close_input();
                        stopping = Some((now + stop_wait(true), true));
                        idle_since = None;
                    }
                    Some((_, true)) => {}
                }
            }
            // After the end of the input nobody may be there any more: a client that died, or that
            // went without a signal. Nothing else says so until something is written.
            if matches!(stopping, Some((_, false)))
                && !hurried
                && now >= *look.get_or_insert(now + LOOK_FOR_READER)
            {
                look = Some(now + LOOK_FOR_READER);
                if reader_gone(client) {
                    errln!(
                        "manytalk mcp: nobody reads the answers any more; evaluations end, and the image finishes what writes"
                    );
                    hurried = true;
                    running.control(&Value::object([("stop", Value::str("evaluations"))]));
                }
            }
            // The client's reader of standard output went away: a stop, as the end of the input.
            // The child's input stays open after the stop line, so that a signal can still reach it
            // (slice WS-K63's re-review).
            if stopping.is_none() && client.output.is_broken() {
                running.control(&Value::object([("stop", Value::str("input"))]));
                stopping = Some((now + stop_wait(false), false));
            }
            match event {
                Ok(Event::Client(Read1::Line(line))) => {
                    if stopping.is_some() {
                        self.late.push(line);
                    } else {
                        match self.tracker.client_line(&line, running.generation, now) {
                            ClientLine::Child => {
                                running.tell_requests(&self.tracker);
                                running.send(MESSAGE, &line);
                            }
                            ClientLine::Withdrawn(id) => errln!(
                                "manytalk mcp: the client's answer to the image's request {id}, which was withdrawn, is taken for no question"
                            ),
                        }
                    }
                }
                Ok(Event::Client(Read1::TooLong(length))) => {
                    if stopping.is_none() {
                        self.tracker.client_too_long();
                        running.tell_requests(&self.tracker);
                        running.send(TOO_LONG, length.to_string().as_bytes());
                    }
                }
                Ok(Event::ClientEnd) => {
                    if stopping.is_none() {
                        // The child's input stays open after the stop line (above).
                        running.control(&Value::object([("stop", Value::str("input"))]));
                        stopping = Some((now + stop_wait(false), false));
                    }
                }
                Ok(Event::Child(generation, frame)) if generation == running.generation => {
                    self.watch.heard(now);
                    match frame {
                        Frame::Message(message) => {
                            // An image that answered its client serves, whether or not its ready
                            // line came yet: from now on its death is a crash, restarted (the
                            // re-check's n).
                            self.ever_ready = true;
                            answered |= hurried && is_answer(&message);
                            if self.tracker.child_message(&message, now) {
                                let _ = client.output.write_line(&message);
                            }
                            running.tell_requests(&self.tracker);
                        }
                        Frame::Health(line) => self.watch.health(&line, now),
                        Frame::Control(control) => {
                            if let Some(ready) = control.get("ready") {
                                running.ready = true;
                                self.ever_ready = true;
                                self.failure = None;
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
                            } else if let Some(page) = control.get("page") {
                                self.keep_page(page);
                            } else if let Some(stopped) = control.get("stopped") {
                                // A body that failed (its endpoint stopped serving) is a crash.
                                running.stopped_cleanly =
                                    matches!(stopped.get("clean"), Some(Value::Bool(true)));
                                self.failure = failure_of(stopped);
                            }
                        }
                        Frame::TooLong(_) => {}
                    }
                }
                Ok(Event::Child(..)) => {}
                Ok(Event::ChildEnd(generation)) if generation == running.generation => {
                    let status = running.child.wait().ok();
                    if stopping.is_some() || running.stopped_cleanly {
                        // The client's stop, or the image stopped on its own cleanly.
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
                Ok(Event::ChildEnd(_) | Event::Pong(..)) => {}
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return Ending::Code(ExitCode::from(1)),
            }
            if let Some((deadline, signal)) = &mut stopping {
                // Slice WS-K63's third review: a signal after the end of the input. While the
                // child serves, each answer, host work or collection is progress and restarts
                // `Limits::progress`; once that passes without any, the child is told the signal's
                // stop and has the signal's limit, as a signal's stop before the end has. A child
                // still starting, building and loading again, or in its own stop is waited for
                // under its own limits.
                if hurried && !*signal {
                    if running.ready && self.watch.serving() {
                        if answered
                            || self.watch.host_work
                            || self.watch.round
                            || no_progress_until.is_none()
                        {
                            no_progress_until = Some(now + self.limits.progress);
                        }
                        if no_progress_until.is_some_and(|until| now >= until) {
                            errln!(
                                "manytalk mcp: no progress for {} ms after the {}; the image stops at once",
                                self.limits.progress.as_millis(),
                                if signals > 0 {
                                    "signal"
                                } else {
                                    "last reader went"
                                }
                            );
                            running.control(&Value::object([("stop", Value::str("signal"))]));
                            running.close_input();
                            *signal = true;
                            *deadline = now + stop_wait(true);
                            idle_since = None;
                        }
                    } else {
                        no_progress_until = None;
                    }
                }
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
                // Slice WS-K63: an idle child's wait for the end of the input's stop to begin is
                // bounded. Idle: serving, every line of the client's it was sent answered
                // (`Tracker::owes_answers`), no host work and no collection under way — nothing
                // left for it to do but begin its stop. One idle for `Limits::stop` without
                // beginning it is killed as a hung one, so that it never outlives its client with
                // the project's lock. The count starts afresh whenever the child is not idle: a
                // child working through the lines queued before the end (a script's calls, piped),
                // in a long call or in host work is never ended by the bound (the review of WS-K63:
                // a kill writes no `stop` line, so the next start would recover as after a crash
                // and take back answered writes); one still starting, or building and loading again
                // (a rewind, whose call stays unanswered until the next image answers it), is not
                // counted; one that began its stop keeps its own limit from then.
                let idle = running.ready
                    && !*signal
                    && self.watch.serving()
                    && !self.watch.host_work
                    && !self.watch.round
                    && !self.tracker.owes_answers();
                if !idle {
                    idle_since = None;
                }
                let begun_late = idle
                    && now.saturating_duration_since(*idle_since.get_or_insert(now))
                        >= self.limits.stop;
                let (deadline, signal) = (*deadline, *signal);
                if let Some(why) = hung {
                    running.kill();
                    errln!("manytalk mcp: the image hung during its stop ({why})");
                    return Ending::Code(ExitCode::from(1));
                }
                if begun_late {
                    running.kill();
                    errln!(
                        "manytalk mcp: the image hung during its stop (idle after the end of the input, it did not begin its stop within {} s)",
                        self.limits.stop.as_secs_f64()
                    );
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
            self.poll_floor(running, now);
            let bound = self.limits.hold.as_secs_f64();
            for id in self.tracker.hold(self.watch.answers(now), now) {
                // Slice WS-K47 (WS-MV9's re-check, n3): a question of the image's that nobody
                // answered or withdrew within the bound is withdrawn toward the client, as at a
                // restart, so that the client's dialog for it may close, and answered to the image
                // with the supervisor's mark, so that a call it holds ends approvalTimedOut.
                errln!(
                    "manytalk mcp: the image's request {id} to the client got no answer and no withdrawal within {bound} s; withdrawing it toward the client"
                );
                let what = format!("kept this question open for {bound} s");
                let _ = client.output.write_line(&withdrawal_line(&id, &what));
                let text = format!(
                    "the client gave no answer within {bound} s: the supervisor withdrew the request"
                );
                running.send(MESSAGE, &withdrawn_answer_line(&id, &text));
            }
            let hung = match self.watch.verdict(now) {
                Some(why) => Some(why),
                None => match self.tracker.check(now) {
                    Check::Fine => None,
                    Check::Probe(why) => {
                        // A deadline passed: is the endpoint alive? Its answer is swallowed.
                        errln!("manytalk mcp: {why}; asking the endpoint whether it is alive");
                        let key = self.tracker.probe_key(running.generation);
                        let ping = Value::object([
                            ("jsonrpc", Value::str("2.0")),
                            ("id", Value::str(&key)),
                            ("method", Value::str("ping")),
                        ]);
                        running.send(MESSAGE, json::render(&ping).as_bytes());
                        self.tracker
                            .probe_sent(json::render(&Value::str(&key)), now, why);
                        None
                    }
                    Check::Hung(why) => Some(why),
                },
            };
            if let Some(why) = hung {
                let what = format!("hung ({why})");
                if let Some(ending) = self.restart(running, &what, client) {
                    return ending;
                }
            }
        }
    }

    /// After child `running` crashed or hung: killed — a crashed one is gone already —, and a new
    /// child, or the end when the restarting stops or the first start failed.
    fn restart(&mut self, running: &mut Running, what: &str, client: &Channel) -> Option<Ending> {
        let status = running.kill();
        remove_child_leftovers(self.build.as_deref(), running.child.id());
        if !self.ever_ready {
            // A first start that failed (a build error, a project that does not load): no restart,
            // but the calls the client made meanwhile are answered and the reason said (the
            // re-check's n).
            for id in self.tracker.child_gone(running.generation) {
                let _ = client.output.write_line(&withdrawal_line(&id, what));
            }
            errln!(
                "manytalk {}: the image {what} before it served; a first start is not restarted (its messages above say why)",
                self.role.name()
            );
            let text = match &self.failure {
                Some(why) => format!(
                    "The image did not start: {why}. Fix that, and reconnect the server (in Claude Code, /mcp)."
                ),
                None => format!(
                    "The image did not start: it {what} before it served. The server's standard error says why; fix the cause and reconnect the server (in Claude Code, /mcp)."
                ),
            };
            for request in self.tracker.take_held() {
                let _ = client.output.write_line(&answer_line(&request, &text));
            }
            return Some(Ending::Code(match exit_code_of(status) {
                code if code == ExitCode::SUCCESS => ExitCode::from(1),
                code => code,
            }));
        }
        for id in self.tracker.child_gone(running.generation) {
            let _ = client.output.write_line(&withdrawal_line(&id, what));
        }
        errln!("manytalk {}: the image {what}", self.role.name());
        if !self.restarts.allow(&self.limits, Instant::now()) {
            errln!(
                "manytalk {}: {} restarts within {} s: the restarting stops",
                self.role.name(),
                self.limits.restarts,
                self.limits.window.as_secs()
            );
            let text = given_up_text(what, &self.limits, self.failure.as_deref());
            for request in self.tracker.take_held() {
                let _ = client.output.write_line(&answer_line(&request, &text));
            }
            return Some(Ending::Code(ExitCode::from(1)));
        }
        match self.spawn(Some(what)) {
            Ok(next) => {
                errln!(
                    "manytalk {}: restarting it (restart {} of at most {} within {} s)",
                    self.role.name(),
                    self.restarts.count(),
                    self.limits.restarts,
                    self.limits.window.as_secs()
                );
                *running = next;
                // The held requests are answered once this child is ready, naming the latest
                // cause.
                self.restarting = Some(what.to_string());
                None
            }
            Err(message) => {
                errln!("manytalk {}: {message}", self.role.name());
                let text = given_up_text(what, &self.limits, self.failure.as_deref());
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
/// How long one attempt to connect to, or to read the greeting of, the private port lasts before
/// the parent looks at its route again.
const HOP_STEP: Duration = Duration::from_secs(1);
/// The most of a `POST /mcp` the proxy keeps to answer it should its child die: a head and the
/// 1 MiB body bound (D.3).
const CAPTURE: usize = (1 << 20) + (16 << 10);

/// The child a connection goes to.
#[derive(Clone, Debug)]
struct Route {
    port: u16,
    /// What the parent sends first.
    secret: Vec<u8>,
    /// What the child's listener answers with.
    greeting: Vec<u8>,
    generation: u64,
    unit: Option<u64>,
}

/// What the proxy's connections share with the parent's loop.
#[derive(Debug, Default)]
struct ProxyState {
    /// The child that serves, once ready; cleared before a kill and at a stop (the review's M1).
    route: Option<Route>,
    /// Whether it serves now (its deadlines run).
    serving: bool,
    /// What happened to each child that is gone.
    gone: std::collections::BTreeMap<u64, String>,
    /// Why the restarting stopped, once it did.
    given_up: Option<String>,
    /// The error that the last child ended with, until another one is ready.
    failure: Option<String>,
    /// The parent stops: no connection waits any more.
    closed: bool,
    /// The `POST /mcp` requests in flight, by connection: their deadlines, one call at a time per
    /// workspace (C.4; the review's M4).
    tracker: Tracker,
    /// The connections waiting for the child to accept them, by number, since when (m8).
    waiting: std::collections::BTreeMap<u64, Instant>,
    /// When the child last accepted a connection (its greeting read).
    last_accept: Option<Instant>,
    /// The connections' numbers.
    connections: u64,
}

#[derive(Debug, Default)]
struct Proxy {
    state: Mutex<ProxyState>,
    changed: std::sync::Condvar,
}

impl Proxy {
    fn update<T>(&self, change: impl FnOnce(&mut ProxyState) -> T) -> T {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        let answer = change(&mut state);
        self.changed.notify_all();
        answer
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

    /// Whether `route` is still the one connections go to.
    fn current(&self, route: &Route) -> bool {
        let state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        !state.closed
            && state
                .route
                .as_ref()
                .is_some_and(|now| now.generation == route.generation)
    }
}

/// What the held port checks of a request (D.3) before the parent tracks or answers it: its port,
/// for `Host` and `Origin`, and the MCP token.
#[derive(Clone, Debug)]
struct Gate {
    port: u16,
    token: Option<String>,
}

/// The parent of `manytalk serve --project --mcp` (J5 (b); the module documentation): `listener`
/// the port it holds, `start` what every child's start line carries (the port, the tokens), each
/// child given two secrets of its own; `announce` called once, when the first child is ready —
/// the token files, the serving line —, answers how the command goes on. Answers the exit code.
pub(crate) fn serve_http(
    listener: std::net::TcpListener,
    start: Vec<(String, Value)>,
    build: Option<std::path::PathBuf>,
    token: Option<String>,
    rule: mt_net::AdmissionRule,
    floor: Option<crate::takeover::FloorWatch>,
    mut announce: impl FnMut() -> Result<Announced, String>,
) -> Result<ExitCode, String> {
    let limits = Limits::from_env();
    let gate = Gate {
        port: listener
            .local_addr()
            .map_err(|error| error.to_string())?
            .port(),
        token,
    };
    let (events, inbox) = mpsc::channel::<Event>();
    let proxy = Arc::new(Proxy::default());
    proxy.update(|state| state.tracker = Tracker::new(limits, Duration::from_secs(240)));
    let mut parent = Parent {
        role: Role::Serve,
        events: events.clone(),
        limits,
        tracker: Tracker::new(limits, Duration::from_secs(240)),
        restarts: Restarts::default(),
        generation: 0,
        project: build.is_some(),
        build,
        start,
        ever_ready: false,
        watch: Watch::new(limits, Instant::now()),
        late: Vec::new(),
        restarting: None,
        failure: None,
        floor,
        taken: None,
    };
    let mut running = parent.spawn(None)?;
    {
        let proxy = Arc::clone(&proxy);
        let gate = gate.clone();
        let project = parent.project;
        let admission = Arc::new(mt_net::Admission::new(rule));
        std::thread::Builder::new()
            .name("supervisor-accept".to_string())
            .spawn(move || accept(&listener, &admission, &proxy, &gate, project, limits))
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
            // No new connection goes to a child that stops (the review's M1).
            proxy.update(|state| state.route = None);
            running.control(&Value::object([("stop", Value::str("input"))]));
            stop_sent = true;
        }
        let mut hung: Option<String> = None;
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
                            errln!(
                                "manytalk serve: the image's process {} serves on its private port {port}",
                                running.child.id()
                            );
                            let route = Route {
                                port,
                                secret: running.secret.clone(),
                                greeting: running.greeting.clone(),
                                generation: running.generation,
                                unit: ready
                                    .get("unit")
                                    .and_then(Value::as_int)
                                    .and_then(|u| u64::try_from(u).ok()),
                            };
                            proxy.update(|state| {
                                if !stop_sent {
                                    state.route = Some(route);
                                }
                                state.serving = true;
                                state.failure = None;
                                state.last_accept = Some(now);
                            });
                            parent.restarting = None;
                            if !parent.ever_ready {
                                parent.ever_ready = true;
                                match announce() {
                                    Ok(Announced::Serving(flag)) => stop = flag,
                                    Ok(Announced::End(code)) => {
                                        running.control(&Value::object([(
                                            "stop",
                                            Value::str("input"),
                                        )]));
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
                            let why = failure_of(stopped);
                            proxy.update(|state| state.failure = why);
                        }
                    }
                    Frame::Message(_) | Frame::TooLong(_) => {}
                }
            }
            Ok(Event::ChildEnd(generation)) if generation == running.generation => {
                let status = running.child.wait().ok();
                proxy.update(|state| state.route = None);
                if stop_sent || running.stopped_cleanly {
                    // A clean stop — the stop line, Stop server… —: the command ends so.
                    break Ok(exit_code_of(status));
                }
                if !parent.ever_ready {
                    // A first start that failed: no restart, the reason said (the re-check's n).
                    errln!(
                        "manytalk serve: the image's process ended before it served ({}); a first start is not restarted (its messages above say why)",
                        status.map_or_else(|| "its status unknown".to_string(), |s| s.to_string())
                    );
                    proxy.update(|state| state.given_up = Some("did not start".to_string()));
                    break Ok(match exit_code_of(status) {
                        code if code == ExitCode::SUCCESS => ExitCode::from(1),
                        code => code,
                    });
                }
                let what = match status {
                    Some(status) => format!("crashed (its process ended: {status})"),
                    None => "crashed".to_string(),
                };
                if let Some(code) = parent.restart_http(&mut running, &what, &proxy)? {
                    break Ok(code);
                }
                continue;
            }
            Ok(Event::Pong(generation, key)) if generation == running.generation => {
                proxy.update(|state| {
                    if state
                        .tracker
                        .probe
                        .as_ref()
                        .is_some_and(|(probe, ..)| *probe == key)
                    {
                        state.tracker.probe_answered(now);
                    }
                });
            }
            Ok(_) | Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break Ok(ExitCode::from(1)),
        }
        if let Some(why) = parent.watch.verdict(now) {
            if !parent.ever_ready || stop_sent {
                // Hung at its start or in its stop: the command ends.
                proxy.update(|state| state.route = None);
                running.kill();
                errln!("manytalk serve: the image hung ({why})");
                break Ok(ExitCode::from(1));
            }
            hung = Some(why);
        }
        if hung.is_none() && !stop_sent && running.ready {
            let answers = parent.watch.answers(now);
            let check = proxy.update(|state| {
                // m8: a connection waited for the child to accept it while it accepted none.
                let oldest = state.waiting.values().min().copied();
                if let Some(why) = parent.watch.refusal(oldest, state.last_accept, now) {
                    return Check::Hung(why);
                }
                // Over HTTP the questions travel on their calls' streams, which the tracker does
                // not read (`restart_http`): it holds none, and drops none to withdraw.
                let _ = state.tracker.hold(answers, now);
                state.tracker.check(now)
            });
            // ADR-032 E.10 (slice WS-K92): the `POST /mcp` requests the child owes an answer.
            if let Some((owes, word)) =
                proxy.update(|state| requests_word(&state.tracker, running.told_requests))
            {
                running.told_requests = owes;
                running.control(&word);
            }
            match check {
                Check::Fine => {}
                Check::Probe(why) => {
                    errln!("manytalk serve: {why}; asking the endpoint whether it is alive");
                    let key = proxy.update(|state| {
                        let key = state.tracker.probe_key(running.generation);
                        state.tracker.probe_sent(key.clone(), now, why);
                        key
                    });
                    let route = proxy.update(|state| state.route.clone());
                    if let Some(route) = route {
                        let (gate, events) = (gate.clone(), events.clone());
                        let _ = std::thread::Builder::new()
                            .name("supervisor-ping".to_string())
                            .spawn(move || ping(&route, &gate, &key, limits, &events));
                    }
                }
                Check::Hung(why) => hung = Some(why),
            }
        }
        if let Some(why) = hung {
            let what = format!("hung ({why})");
            if let Some(code) = parent.restart_http(&mut running, &what, &proxy)? {
                break Ok(code);
            }
        } else if !stop_sent {
            parent.poll_floor(&running, now);
        }
    };
    proxy.update(|state| {
        state.closed = true;
        state.route = None;
    });
    result
}

impl Parent {
    /// After the `serve` child `running` crashed or hung: the route cleared before the kill — no
    /// new connection goes to its port, which another process could take once it is free (the
    /// review's M1) —, killed, and a new child, or the end when the restarting stops (`Some` exit
    /// code). The requests its connections held are answered by those connections once the next
    /// child is ready, or the restarting stopped.
    fn restart_http(
        &mut self,
        running: &mut Running,
        what: &str,
        proxy: &Proxy,
    ) -> Result<Option<ExitCode>, String> {
        proxy.update(|state| {
            state.route = None;
            state.serving = false;
        });
        running.kill();
        remove_child_leftovers(self.build.as_deref(), running.child.id());
        let gone = running.generation;
        proxy.update(|state| {
            state.gone.insert(gone, what.to_string());
            // Over HTTP the questions travel on their calls' streams, which the tracker does not
            // read: it knows none to withdraw.
            let _ = state.tracker.child_gone(gone);
            let _ = state.tracker.take_held();
            state.last_accept = None;
        });
        errln!("manytalk serve: the image {what}");
        if !self.restarts.allow(&self.limits, Instant::now()) {
            errln!(
                "manytalk serve: {} restarts within {} s: the restarting stops",
                self.limits.restarts,
                self.limits.window.as_secs()
            );
            proxy.update(|state| state.given_up = Some(what.to_string()));
            return Ok(Some(ExitCode::from(1)));
        }
        *running = self.spawn(Some(what))?;
        errln!(
            "manytalk serve: restarting it (restart {} of at most {} within {} s); the port and both tokens stay",
            self.restarts.count(),
            self.limits.restarts,
            self.limits.window.as_secs()
        );
        Ok(None)
    }
}

/// How often the held port's acceptor tells standard error that no descriptor was free for a
/// connection, at most (slice WS-RJ3).
const EXHAUSTED_NOTE: Duration = Duration::from_secs(10);

/// The held port's acceptor (slice WS-RJ3; ADR-035 C.5, D.3): a connection is admitted once it
/// sent its request ([`mt_net::Admission`]: a whole head, or a line that presents a token), and
/// only then handed to a thread of its own, which connects to the child; the connections that sent
/// none wait without a thread or a hop, at most the rule's number at once, each at most its wait,
/// the oldest closed first. The listener blocks while none waits, so an idle server costs nothing,
/// and is looked at every [`mt_net::ACCEPT_POLL`] while some do. Before each accept it looks for a
/// free descriptor ([`mt_net::descriptor_free`]: macOS's accept drops a connection it finds none
/// for); when there is none, or the accept failed for lack of one, it closes the oldest waiting
/// connection for it and tries again, or with none to close backs off — up to
/// [`mt_net::EXHAUSTED_BACKOFF`] —, never spinning or ending, with a line on standard error at most
/// every [`EXHAUSTED_NOTE`].
fn accept(
    listener: &std::net::TcpListener,
    admission: &Arc<mt_net::Admission>,
    proxy: &Arc<Proxy>,
    gate: &Gate,
    project: bool,
    limits: Limits,
) {
    let mut blocking = None;
    let mut backoff = Duration::ZERO;
    let mut noted: Option<Instant> = None;
    let hand_on = |admitted: mt_net::Admitted| {
        let number = proxy.update(|state| {
            state.connections += 1;
            state.connections
        });
        let (proxy, admission) = (Arc::clone(proxy), Arc::clone(admission));
        let gate = gate.clone();
        let _ = std::thread::Builder::new()
            .name("supervisor-connection".to_string())
            .spawn(move || {
                forward(admitted, number, &proxy, &admission, &gate, project, limits);
            });
    };
    loop {
        if proxy_closed(proxy) {
            return;
        }
        let idle = admission.waiting() == 0;
        if blocking != Some(idle) && listener.set_nonblocking(!idle).is_ok() {
            blocking = Some(idle);
        }
        let mut wait = None;
        let mut exhausted = || {
            let shed = admission.shed_oldest();
            if noted.is_none_or(|at| at.elapsed() >= EXHAUSTED_NOTE) {
                noted = Some(Instant::now());
                errln!(
                    "manytalk serve: no file descriptor was free for a connection on the held port ({}); the oldest connection that sent no request is closed and the accept waits",
                    admission.rule().descriptor_limit().map_or_else(
                        || "the limit unknown".to_string(),
                        |limit| format!("the limit is {limit}")
                    )
                );
            }
            // A descriptor freed: the accept tries again at once; else it waits, longer while
            // descriptors stay short.
            if shed {
                return None;
            }
            backoff = (backoff * 2).clamp(mt_net::ACCEPT_POLL, mt_net::EXHAUSTED_BACKOFF);
            Some(backoff)
        };
        if !admission.has_room() {
            wait = Some(mt_net::ACCEPT_POLL);
        } else if !mt_net::descriptor_free(listener) {
            // macOS's accept drops a connection it finds no descriptor for: look first.
            wait = exhausted();
        } else {
            match listener.accept() {
                Ok((client, peer)) => {
                    backoff = Duration::ZERO;
                    if let Some(admitted) = admission.admit(client, peer) {
                        hand_on(admitted);
                    }
                }
                // Another thread took the descriptor since the look.
                Err(error) if mt_net::descriptors_exhausted(&error) => wait = exhausted(),
                Err(_) => wait = Some(mt_net::ACCEPT_POLL),
            }
        }
        while let Some(admitted) = admission.ready() {
            hand_on(admitted);
        }
        if let Some(wait) = wait {
            std::thread::sleep(wait);
        }
    }
}

fn proxy_closed(proxy: &Proxy) -> bool {
    proxy
        .state
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .closed
}

/// How many times a connection that sent its request tries again for a descriptor it needs — for
/// the hop, or a clone of a socket for its second thread —, each time a waiting connection closed
/// for it ([`with_descriptor`]).
const DESCRIPTOR_TRIES: u32 = 40;

/// `make`'s socket, and when no descriptor is free, the oldest connection that sent no request
/// closed for it and `make` tried again, [`DESCRIPTOR_TRIES`] times at most, [`mt_net::ACCEPT_POLL`]
/// apart (slice WS-RJ3): a connection that sent its request goes before one that did not.
fn with_descriptor<T>(
    admission: &mt_net::Admission,
    mut make: impl FnMut() -> std::io::Result<T>,
) -> std::io::Result<T> {
    let mut tries = 1;
    loop {
        match make() {
            Err(error) if mt_net::descriptors_exhausted(&error) && tries < DESCRIPTOR_TRIES => {
                tries += 1;
                admission.shed_oldest();
                std::thread::sleep(mt_net::ACCEPT_POLL);
            }
            made => return made,
        }
    }
}

/// Whether two byte strings are equal, compared in time that does not depend on where they differ.
fn same_secret(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

/// The hop's handshake with `route`'s private listener: connected, the parent's secret sent, the
/// child's greeting read and compared — or `None` once `route` is no longer current. A connection
/// that fails is made again while the route holds, so that no genuine connection is dropped under
/// load (the review's m8): the child closes a connection whose secret it did not read within its
/// limit, and the backlog may refuse one for a moment.
fn handshake(
    route: &Route,
    proxy: &Proxy,
    admission: &mt_net::Admission,
) -> Option<std::net::TcpStream> {
    let address = std::net::SocketAddr::from((std::net::Ipv4Addr::LOCALHOST, route.port));
    while proxy.current(route) {
        let connected = with_descriptor(admission, || {
            std::net::TcpStream::connect_timeout(&address, HOP_STEP)
        });
        let Ok(mut upstream) = connected else {
            std::thread::sleep(Duration::from_millis(50));
            continue;
        };
        if upstream.write_all(&route.secret).is_err() {
            std::thread::sleep(Duration::from_millis(50));
            continue;
        }
        let _ = upstream.set_read_timeout(Some(HOP_STEP));
        let mut greeting = Vec::with_capacity(route.greeting.len());
        let mut buffer = vec![0u8; route.greeting.len()];
        let greeted = loop {
            let want = route.greeting.len() - greeting.len();
            match upstream.read(&mut buffer[..want]) {
                Ok(0) => break false,
                Ok(n) => {
                    greeting.extend_from_slice(&buffer[..n]);
                    if greeting.len() == route.greeting.len() {
                        break true;
                    }
                }
                Err(error)
                    if matches!(
                        error.kind(),
                        std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                    ) =>
                {
                    // The image has not accepted it yet: wait while this child is the route.
                    if !proxy.current(route) {
                        return None;
                    }
                }
                Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
                Err(_) => break false,
            }
        };
        if greeted && same_secret(&greeting, &route.greeting) {
            let _ = upstream.set_read_timeout(None);
            return Some(upstream);
        }
        if greeted {
            errln!(
                "manytalk serve: the image's private port {} answered a wrong greeting; the connection is refused",
                route.port
            );
            return None;
        }
        // Closed before its greeting: made again while the route holds.
        std::thread::sleep(Duration::from_millis(50));
    }
    None
}

/// The parent's ping over the hop (`serve`): a modern `server/discover` to `/mcp` with the MCP
/// token, which the endpoint answers whatever a call waits for; its answer told as
/// [`Event::Pong`].
fn ping(route: &Route, gate: &Gate, key: &str, limits: Limits, events: &Sender<Event>) {
    let Some(token) = &gate.token else {
        return;
    };
    let deadline = Instant::now() + limits.probe;
    let address = std::net::SocketAddr::from((std::net::Ipv4Addr::LOCALHOST, route.port));
    let Ok(mut upstream) = std::net::TcpStream::connect_timeout(&address, limits.probe) else {
        return;
    };
    let mut greeting = vec![0u8; route.greeting.len()];
    let greeted = upstream.write_all(&route.secret).is_ok()
        && upstream.set_read_timeout(Some(limits.probe)).is_ok()
        && upstream.read_exact(&mut greeting).is_ok()
        && same_secret(&greeting, &route.greeting);
    if !greeted {
        return;
    }
    let body = json::render(&Value::object([
        ("jsonrpc", Value::str("2.0")),
        ("id", Value::str(key)),
        ("method", Value::str("server/discover")),
        (
            "params",
            Value::object([(
                "_meta",
                Value::object([
                    (
                        "io.modelcontextprotocol/protocolVersion",
                        Value::str("2026-07-28"),
                    ),
                    (
                        "io.modelcontextprotocol/clientCapabilities",
                        Value::object([]),
                    ),
                ]),
            )]),
        ),
    ]));
    let request = format!(
        "POST /mcp HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nAuthorization: Bearer {token}\r\nContent-Type: application/json\r\nAccept: application/json\r\nMCP-Protocol-Version: 2026-07-28\r\nMcp-Method: server/discover\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        gate.port,
        body.len()
    );
    if upstream.write_all(request.as_bytes()).is_err() {
        return;
    }
    let left = deadline.saturating_duration_since(Instant::now());
    let _ = upstream.set_read_timeout(Some(left.max(Duration::from_millis(1))));
    let mut head = [0u8; 12];
    if upstream.read_exact(&mut head).is_ok() && head.starts_with(b"HTTP/1.1 200") {
        let _ = events.send(Event::Pong(
            route.generation,
            json::render(&Value::str(key)),
        ));
    }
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
        if self.whole().is_some() {
            self.complete = Some(Instant::now());
        }
    }

    /// The head and the JSON-RPC body, once the head and its `Content-Length` of body are in.
    fn whole(&self) -> Option<(&str, &[u8])> {
        if self.mcp != Some(true) {
            return None;
        }
        let end = self.bytes.windows(4).position(|w| w == b"\r\n\r\n")? + 4;
        let head = std::str::from_utf8(&self.bytes[..end]).ok()?;
        let length: usize = header(head, "content-length")?.parse().ok()?;
        Some((head, self.bytes.get(end..end + length)?))
    }

    /// The JSON-RPC body of a request the endpoint would take (D.3, the review's m9): `Host` names
    /// the held port, `Origin` is absent or the server's own, and the MCP token is presented —
    /// what the image refuses (403, 401) the parent neither tracks nor answers.
    fn request(&self, gate: &Gate) -> Option<&[u8]> {
        let (head, body) = self.whole()?;
        let own = |value: &str| {
            let value = value.to_ascii_lowercase();
            value == format!("127.0.0.1:{}", gate.port)
                || value == format!("localhost:{}", gate.port)
        };
        if !header(head, "host").is_some_and(own) {
            return None;
        }
        if let Some(origin) = header(head, "origin") {
            let origin = origin.to_ascii_lowercase();
            let rest = origin.strip_prefix("http://")?;
            if !own(rest) {
                return None;
            }
        }
        let presented = header(head, "authorization")?.strip_prefix("Bearer ")?;
        let token = gate.token.as_deref()?;
        same_secret(presented.trim().as_bytes(), token.as_bytes()).then_some(body)
    }
}

/// The value of header `name` (in any case) in `head`.
fn header<'h>(head: &'h str, name: &str) -> Option<&'h str> {
    head.lines().skip(1).find_map(|line| {
        let (key, value) = line.split_once(':')?;
        key.trim().eq_ignore_ascii_case(name).then(|| value.trim())
    })
}

/// What the parent saw of a response going back to a client: whether it began, whether it is an
/// event stream, and whether the stream carried its final response (m5).
#[derive(Debug, Default)]
struct Response {
    began: bool,
    head: Vec<u8>,
    head_done: bool,
    stream: bool,
    line: Vec<u8>,
    final_seen: bool,
    lost: bool,
}

impl Response {
    fn take(&mut self, chunk: &[u8]) {
        self.began = true;
        let mut rest = chunk;
        if !self.head_done {
            self.head.extend_from_slice(chunk);
            let Some(end) = self.head.windows(4).position(|w| w == b"\r\n\r\n") else {
                return;
            };
            let head = String::from_utf8_lossy(&self.head[..end]).to_ascii_lowercase();
            self.stream = head.contains("content-type: text/event-stream");
            self.head_done = true;
            let body_start = end + 4;
            let already = self.head.len() - chunk.len();
            rest = &chunk[body_start.saturating_sub(already).min(chunk.len())..];
            self.head = Vec::new();
        }
        if !self.stream || self.lost {
            return;
        }
        for byte in rest {
            if *byte == b'\n' {
                let line = std::mem::take(&mut self.line);
                if let Some(data) = line.strip_prefix(b"data: ")
                    && let Ok(message) = json::parse_message(trimmed(data.to_vec()).as_slice())
                    && message.get("id").is_some()
                    && message.get("method").is_none()
                {
                    self.final_seen = true;
                }
            } else if self.line.len() < CHILD_LINE {
                self.line.push(*byte);
            } else {
                self.lost = true;
                return;
            }
        }
    }
}

/// One connection on the held port, admitted once it sent its request (slice WS-RJ3): a child that
/// serves waited for, the hop's handshake made — nothing forwarded before —, then the bytes the
/// admission read and the rest copied both ways, a half-close passed on, each descriptor it needs
/// taken before a waiting connection's ([`with_descriptor`]); a `POST
/// /mcp` the endpoint would take is tracked for its deadline (one call at a time per workspace)
/// and, should its child die before its answer was complete, answered by the parent: a JSON
/// response when nothing of the answer was sent, a last event when an event stream was (J.6).
fn forward(
    admitted: mt_net::Admitted,
    number: u64,
    proxy: &Arc<Proxy>,
    admission: &mt_net::Admission,
    gate: &Gate,
    project: bool,
    limits: Limits,
) {
    use std::net::Shutdown;
    let mt_net::Admitted {
        stream: client,
        prefix,
        ..
    } = admitted;
    let key = format!("connection {number}");
    let opened = Instant::now();
    let (route, mut upstream) = loop {
        let Some(route) = proxy
            .wait(ROUTE_WAIT, |state| {
                if state.closed || state.given_up.is_some() {
                    return Some(None);
                }
                state.route.clone().map(Some)
            })
            .flatten()
        else {
            proxy.update(|state| state.waiting.remove(&number));
            return;
        };
        proxy.update(|state| {
            state.waiting.entry(number).or_insert(opened);
        });
        if let Some(upstream) = handshake(&route, proxy, admission) {
            break (route, upstream);
        }
        if opened.elapsed() > ROUTE_WAIT {
            proxy.update(|state| state.waiting.remove(&number));
            return;
        }
    };
    proxy.update(|state| {
        state.waiting.remove(&number);
        state.last_accept = Some(Instant::now());
    });
    let _ = client.set_nodelay(true);
    let _ = upstream.set_nodelay(true);
    let capture = Arc::new(Mutex::new(Capture::default()));
    let (Ok(mut from_client), Ok(to_upstream)) = (
        with_descriptor(admission, || client.try_clone()),
        with_descriptor(admission, || upstream.try_clone()),
    ) else {
        return;
    };
    let inbound = {
        let captured = Arc::clone(&capture);
        let (proxy, gate, key) = (Arc::clone(proxy), gate.clone(), key.clone());
        let generation = route.generation;
        std::thread::spawn(move || {
            let mut buffer = vec![0u8; 64 << 10];
            let mut tracked = false;
            // One chunk of the client's: captured, tracked once its request is whole, passed on.
            let mut pass = |chunk: &[u8]| {
                let request = {
                    let mut capture = captured.lock().unwrap_or_else(PoisonError::into_inner);
                    capture.take(chunk);
                    if tracked {
                        None
                    } else {
                        capture.request(&gate).and_then(|body| {
                            Request::of(body, generation, &limits, Duration::from_secs(240))
                        })
                    }
                };
                if let Some(mut request) = request {
                    tracked = true;
                    request.key = key.clone();
                    proxy.update(|state| state.tracker.add(request, Instant::now()));
                }
                (&to_upstream).write_all(chunk).is_ok()
            };
            // What the admission read while the connection waited for its request comes first
            // (slice WS-RJ3).
            let mut open = prefix.is_empty() || pass(&prefix);
            while open {
                match from_client.read(&mut buffer) {
                    Ok(0) => {
                        let _ = to_upstream.shutdown(Shutdown::Write);
                        open = false;
                    }
                    Ok(n) => open = pass(&buffer[..n]),
                    Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
                    Err(_) => {
                        let _ = to_upstream.shutdown(Shutdown::Both);
                        open = false;
                    }
                }
            }
            // The client's side ended: a closed stream cancels its request (C.5), and no deadline
            // runs for it any more.
            proxy.update(|state| state.tracker.finish(&key, Instant::now()));
        })
    };
    let mut to_client = client;
    let mut response = Response::default();
    let mut buffer = vec![0u8; 64 << 10];
    loop {
        match upstream.read(&mut buffer) {
            Ok(0) => break,
            Ok(n) => {
                if !response.began {
                    proxy.update(|state| state.tracker.answering(&key));
                }
                response.take(&buffer[..n]);
                if to_client.write_all(&buffer[..n]).is_err() {
                    break;
                }
            }
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
            Err(_) => break,
        }
    }
    proxy.update(|state| state.tracker.finish(&key, Instant::now()));
    let unanswered = !response.began || (response.stream && !response.final_seen && !response.lost);
    if unanswered {
        let request = {
            let capture = capture.lock().unwrap_or_else(PoisonError::into_inner);
            capture
                .request(gate)
                .and_then(|body| Request::of(body, route.generation, &limits, Duration::ZERO))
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
                        return Some(given_up_text(&what, &limits, state.failure.as_deref()));
                    }
                    state
                        .route
                        .as_ref()
                        .filter(|next| next.generation > route.generation)
                        .map(|next| restart_text(&what, next.unit, project))
                })
                .unwrap_or_else(|| given_up_text(&what, &limits, None));
            let body = answer_line(&request, &text);
            let written = if response.began {
                // The event stream goes on with the answer as its last event (m5).
                let mut event = b"event: message\ndata: ".to_vec();
                event.extend_from_slice(&body);
                event.extend_from_slice(b"\n\n");
                to_client.write_all(&event)
            } else {
                let head = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                to_client
                    .write_all(head.as_bytes())
                    .and_then(|()| to_client.write_all(&body))
            };
            let _ = written.and_then(|()| to_client.flush());
        }
    }
    let _ = to_client.shutdown(Shutdown::Both);
    let _ = upstream.shutdown(Shutdown::Both);
    let _ = inbound.join();
}

/// The `{"requests": n}` control line due to a child last told `told` (whether it owes answers;
/// ADR-032 E.10, slice WS-K92), `None` while that stays: n the requests in flight and the lines
/// answered unkeyed ([`Tracker::owes_answers`]), and whether it owes any.
fn requests_word(tracker: &Tracker, told: bool) -> Option<(bool, Value)> {
    let owes = tracker.owes_answers();
    (owes != told).then(|| {
        let n = tracker.requests.len() + tracker.unkeyed;
        (owes, Value::object([("requests", Value::count(n))]))
    })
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

    /// ADR-035 K.7 (slice WS-MV10): the parent's `{"floor": …}` reaches the body through the
    /// child's demultiplexer, read as fail-safe as the start line — writes only on an explicit
    /// `"writes": true` with no writer named.
    #[test]
    fn a_floor_line_reaches_the_body_read_as_the_start_line_is() {
        let (started, _start) = mpsc::channel();
        let word = |lines: &[u8]| {
            let control = ChildControl::default();
            demultiplex(lines, None, &started, &control);
            control.floor.take()
        };
        assert_eq!(
            word(b"c {\"floor\":{\"writes\":true}}\nc {\"stop\":\"input\"}\n"),
            Some(None)
        );
        assert_eq!(
            word(b"c {\"floor\":{\"writes\":false,\"readOnly\":\"process 9\"}}\nc {\"stop\":\"input\"}\n"),
            Some(Some("process 9".to_string()))
        );
        let failsafe = word(
            b"c {\"floor\":{\"writes\":true,\"readOnly\":\"process 9\"}}\nc {\"stop\":\"input\"}\n",
        );
        assert_eq!(failsafe, Some(Some("process 9".to_string())));
        let unsaid = word(b"c {\"floor\":{}}\nc {\"stop\":\"input\"}\n");
        assert!(
            unsaid.is_some_and(|word| word.is_some_and(|w| w.contains("did not say"))),
            "a floor line that does not say it writes is read-only"
        );
        assert_eq!(word(b"c {\"stop\":\"input\"}\n"), None);
        assert_eq!(
            crate::takeover::floor_line(None),
            Value::object([("floor", Value::object([("writes", Value::Bool(true))]))])
        );
    }

    /// ADR-032 E.10 (slice WS-K92): the child is told when it comes to owe the client answers and
    /// when it owes none, not at every request, and its demultiplexer keeps the count for the
    /// body; a notification and a cancelled request owe nothing.
    #[test]
    fn the_child_is_told_the_requests_in_progress() {
        let t0 = Instant::now();
        let mut tracker = Tracker::new(limits(), Duration::from_secs(1500));
        let mut told = false;
        let mut tell = |tracker: &Tracker| {
            requests_word(tracker, told).map(|(owes, word)| {
                told = owes;
                json::render(&word)
            })
        };
        assert_eq!(tell(&tracker), None, "a child starts owing none");
        tracker.client_line(
            &line(r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#),
            1,
            t0,
        );
        assert_eq!(tell(&tracker), None, "a notification is answered by nobody");
        tracker.client_line(&line(r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"evaluate","arguments":{"workspace":"w1","source":"1"}}}"#), 1, t0);
        assert_eq!(tell(&tracker).as_deref(), Some(r#"{"requests":1}"#));
        tracker.client_line(
            &line(r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#),
            1,
            t0,
        );
        assert_eq!(tell(&tracker), None, "still owing");
        assert!(tracker.child_message(&line(r#"{"jsonrpc":"2.0","id":2,"result":{}}"#), t0));
        assert_eq!(tell(&tracker), None, "one still owed");
        assert!(tracker.child_message(&line(r#"{"jsonrpc":"2.0","id":1,"result":{}}"#), t0));
        assert_eq!(tell(&tracker).as_deref(), Some(r#"{"requests":0}"#));
        tracker.client_line(&line(r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"evaluate","arguments":{"workspace":"w1","source":"1"}}}"#), 1, t0);
        assert_eq!(tell(&tracker).as_deref(), Some(r#"{"requests":1}"#));
        tracker.client_line(
            &line(
                r#"{"jsonrpc":"2.0","method":"notifications/cancelled","params":{"requestId":3}}"#,
            ),
            1,
            t0,
        );
        assert_eq!(
            tell(&tracker).as_deref(),
            Some(r#"{"requests":0}"#),
            "cancelled"
        );
        // The child's side: the demultiplexer keeps the parent's count.
        let (started, _start) = mpsc::channel();
        let control = ChildControl::default();
        demultiplex(
            &b"c {\"requests\":2}\nc {\"stop\":\"input\"}\n"[..],
            None,
            &started,
            &control,
        );
        assert_eq!(control.requests.load(Ordering::Acquire), 2);
    }

    /// The end of the pipe is the parent's own end, but for a signal's stop, after which it closes it.
    #[test]
    fn the_end_of_the_pipe_is_the_parents_unless_a_signal_came() {
        let (started, _start) = mpsc::channel();
        let gone = |lines: &[u8]| {
            let control = ChildControl::default();
            let gone = demultiplex(lines, None, &started, &control);
            (gone, control.stop.load(Ordering::Acquire))
        };
        assert_eq!(gone(b""), (true, false));
        assert_eq!(gone(b"c {\"stop\":\"input\"}\n"), (true, true));
        assert_eq!(gone(b"c {\"stop\":\"signal\"}\n"), (false, true));
        assert_eq!(
            gone(b"c {\"stop\":\"input\"}\nc {\"stop\":\"signal\"}\n"),
            (false, true)
        );
    }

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

    fn limits() -> Limits {
        Limits::default()
    }

    #[test]
    fn the_tracker_follows_requests_their_workspaces_and_deadlines() {
        let t0 = Instant::now();
        let limits = limits();
        let mut tracker = Tracker::new(limits, Duration::from_secs(1500));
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
                .overdue(t0 + limits.call + Duration::from_secs(1))
                .is_some_and(|why| why.contains("tools/list"))
        );
        // The browsing call answered; the first evaluation's own limit and the margin.
        assert!(tracker.child_message(&line(r#"{"jsonrpc":"2.0","id":"b","result":{}}"#), t0));
        let limit = Duration::from_secs(5) + limits.margin;
        assert_eq!(tracker.overdue(t0 + limit - Duration::from_secs(1)), None);
        assert!(
            tracker
                .overdue(t0 + limit + Duration::from_secs(1))
                .is_some_and(|why| why.contains("evaluate"))
        );
        // The first evaluation answered: the second starts now.
        let t1 = t0 + Duration::from_secs(2);
        assert!(tracker.child_message(&line(r#"{"jsonrpc":"2.0","id":1,"result":{}}"#), t1));
        let second = EVALUATE_DEFAULT + limits.margin;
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

    /// A call that came while the deadlines were held, by a long start or a collection, is due its limit
    /// after the hold's end, and one from before it has the time back that the hold took. The whole hold
    /// was added to both, so that the parent asked about the first as much later as the hold had lasted
    /// when it came: after a start of minutes a hung call was found minutes late.
    #[test]
    fn a_call_that_comes_during_a_hold_is_due_its_limit_after_the_holds_end() {
        let t0 = Instant::now();
        let limits = limits();
        let second = Duration::from_secs(1);
        let mut tracker = Tracker::new(limits, Duration::from_secs(1500));
        let list = |id: u32| {
            line(&format!(
                r#"{{"jsonrpc":"2.0","id":{id},"method":"tools/list"}}"#
            ))
        };
        tracker.client_line(&list(1), 1, t0);
        let held = t0 + second;
        tracker.hold(false, held);
        let came = held + second * 600;
        tracker.client_line(&list(2), 1, came);
        let end = came + second * 3;
        tracker.hold(false, end);
        assert_eq!(tracker.overdue(end), None);
        tracker.hold(true, end);
        // The first had waited a second before the hold.
        let first = end + limits.call - second;
        assert_eq!(tracker.overdue(first - second / 2), None);
        assert!(tracker.overdue(first + second / 2).is_some());
        assert!(tracker.child_message(&line(r#"{"jsonrpc":"2.0","id":1,"result":{}}"#), first));
        assert_eq!(tracker.overdue(end + limits.call - second / 2), None);
        assert!(
            tracker
                .overdue(end + limits.call + second / 2)
                .is_some_and(|why| why.contains("tools/list"))
        );
    }

    /// D243: `answer_evaluation` runs an evaluation as `evaluate` does, so it has its own limit and
    /// the margin, not a browsing call's; between the answer that an evaluation waits and that call
    /// no request is open, however long the wait.
    #[test]
    fn an_answer_to_a_waiting_evaluation_has_an_evaluations_deadline() {
        let t0 = Instant::now();
        let limits = limits();
        let mut tracker = Tracker::new(limits, Duration::from_secs(1500));
        tracker.client_line(&line(r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"evaluate","arguments":{"workspace":"w1","source":"1 / 0","waitAtError":true}}}"#), 1, t0);
        assert!(tracker.child_message(&line(r#"{"jsonrpc":"2.0","id":1,"result":{}}"#), t0));
        let t1 = t0 + Duration::from_secs(600);
        tracker.hold(true, t1);
        assert_eq!(tracker.overdue(t1), None);
        for (id, seconds, limit) in [
            (2, r#","timeoutSeconds":240"#, Duration::from_secs(240)),
            (3, "", EVALUATE_DEFAULT),
        ] {
            tracker.client_line(&line(&format!(r#"{{"jsonrpc":"2.0","id":{id},"method":"tools/call","params":{{"name":"answer_evaluation","arguments":{{"workspace":"w1","number":1,"choice":"giveUp"{seconds}}}}}}}"#)), 1, t1);
            let due = t1 + limit + limits.margin;
            assert_eq!(tracker.overdue(due - Duration::from_secs(1)), None);
            assert!(
                tracker
                    .overdue(due + Duration::from_secs(1))
                    .is_some_and(|why| why.contains("answer_evaluation"))
            );
            assert!(tracker.child_message(
                &line(&format!(r#"{{"jsonrpc":"2.0","id":{id},"result":{{}}}}"#)),
                t1
            ));
        }
    }

    /// Slice WS-MV9: an elicitation the client never answers holds the deadlines only until the
    /// image withdraws it — its approval expired and its call answered `approvalTimedOut` —; before,
    /// its id stayed among the server's requests and every later deadline was held for the
    /// child's life, so that a hung image was never asked.
    #[test]
    fn an_elicitation_the_image_withdraws_holds_the_deadlines_no_longer() {
        let t0 = Instant::now();
        let limits = limits();
        let mut tracker = Tracker::new(limits, Duration::from_secs(1500));
        tracker.client_line(&line(r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"save_method","arguments":{"workspace":"w1","source":"x"}}}"#), 1, t0);
        assert!(tracker.child_message(
            &line(r#"{"jsonrpc":"2.0","id":"manytalk-approval-1","method":"elicitation/create","params":{}}"#),
            t0
        ));
        tracker.hold(true, t0);
        let expiry = t0 + Duration::from_secs(600);
        assert_eq!(tracker.overdue(expiry), None);
        // Ten minutes on: the image cancels its request and answers the call.
        assert!(tracker.child_message(
            &line(r#"{"jsonrpc":"2.0","method":"notifications/cancelled","params":{"requestId":"manytalk-approval-1","reason":"the approval expired"}}"#),
            expiry
        ));
        assert!(tracker.child_message(
            &line(r#"{"jsonrpc":"2.0","id":3,"result":{"isError":true}}"#),
            expiry
        ));
        tracker.hold(true, expiry);
        // A later browsing call is watched again.
        tracker.client_line(
            &line(r#"{"jsonrpc":"2.0","id":4,"method":"tools/list"}"#),
            1,
            expiry,
        );
        assert!(
            tracker
                .overdue(expiry + limits.call + Duration::from_secs(1))
                .is_some_and(|why| why.contains("tools/list"))
        );
    }

    /// Slice WS-MV9, the review's m2: a request of the image's that nobody answers or withdraws
    /// holds the deadlines no longer than the approval's lifetime and a minute; and m1: the
    /// questions a dead child left open are answered for the parent to withdraw.
    #[test]
    fn an_open_question_holds_the_deadlines_for_a_bounded_time_and_a_dead_childs_are_withdrawn() {
        let t0 = Instant::now();
        let limits = limits();
        let mut tracker = Tracker::new(limits, Duration::from_secs(1500));
        tracker.client_line(
            &line(r#"{"jsonrpc":"2.0","id":3,"method":"tools/list"}"#),
            1,
            t0,
        );
        assert!(tracker.child_message(
            &line(r#"{"jsonrpc":"2.0","id":"manytalk-approval-ab-1","method":"elicitation/create","params":{}}"#),
            t0
        ));
        tracker.hold(true, t0);
        let late = t0 + SERVER_REQUEST_HOLD - Duration::from_secs(1);
        tracker.hold(true, late);
        assert_eq!(tracker.overdue(late), None);
        let past = t0 + SERVER_REQUEST_HOLD + Duration::from_secs(1);
        tracker.hold(true, past);
        assert!(
            tracker
                .overdue(past + limits.call + Duration::from_secs(1))
                .is_some_and(|why| why.contains("tools/list"))
        );
        // A dead child's open question: answered once, withdrawn by the parent's line.
        assert!(tracker.child_message(
            &line(r#"{"jsonrpc":"2.0","id":"manytalk-approval-ab-2","method":"elicitation/create","params":{}}"#),
            past
        ));
        assert_eq!(
            tracker.child_gone(1),
            vec![r#""manytalk-approval-ab-2""#.to_string()]
        );
        assert!(tracker.child_gone(1).is_empty());
        let text =
            String::from_utf8(withdrawal_line(r#""manytalk-approval-ab-2""#, "crashed")).unwrap();
        let value = json::parse(text.as_bytes()).unwrap();
        assert_eq!(
            value.get("method").and_then(Value::as_str),
            Some("notifications/cancelled")
        );
        assert_eq!(
            value
                .get("params")
                .and_then(|p| p.get("requestId"))
                .and_then(Value::as_str),
            Some("manytalk-approval-ab-2")
        );
    }

    /// Slice WS-K47 (WS-MV9's re-check, n3): a question the bound drops is answered once, for the
    /// parent to withdraw toward the client as at a restart and to answer to the image, and every
    /// later answer of the client's to it is taken for no question — never handed to the child
    /// —; before, the bound forgot it without a word and the late answer reached the image. The
    /// bound is made short here (`hold=2`): no real wait. `tests/supervisor.rs` runs the parent's
    /// side through the binary.
    #[test]
    fn a_question_past_the_bound_is_withdrawn_and_its_late_answer_taken_for_none() {
        let t0 = Instant::now();
        assert_eq!(Limits::default().hold, SERVER_REQUEST_HOLD);
        let limits = Limits::parse("hold=2").unwrap();
        assert_eq!(limits.hold, Duration::from_secs(2));
        let mut tracker = Tracker::new(limits, Duration::from_secs(1500));
        let second = Duration::from_secs(1);
        assert_eq!(
            tracker.client_line(
                &line(r#"{"jsonrpc":"2.0","id":3,"method":"tools/list"}"#),
                1,
                t0
            ),
            ClientLine::Child
        );
        let first = r#""manytalk-approval-ab-1""#;
        let other = r#""manytalk-approval-ab-2""#;
        assert!(tracker.child_message(
            &line(r#"{"jsonrpc":"2.0","id":"manytalk-approval-ab-1","method":"elicitation/create","params":{}}"#),
            t0
        ));
        assert!(tracker.child_message(
            &line(r#"{"jsonrpc":"2.0","id":"manytalk-approval-ab-2","method":"elicitation/create","params":{}}"#),
            t0 + second
        ));
        // Within the bound: both hold the deadlines, none is dropped.
        assert!(tracker.hold(true, t0).is_empty());
        assert!(tracker.hold(true, t0 + second).is_empty());
        assert_eq!(tracker.overdue(t0 + second), None);
        // At the bound the first is dropped, once; the second still holds.
        assert_eq!(tracker.hold(true, t0 + second * 2), vec![first.to_string()]);
        assert!(tracker.hold(true, t0 + second * 2).is_empty());
        assert_eq!(tracker.overdue(t0 + second * 2 + limits.call * 2), None);
        // Then the second: the deadlines run again, the 3 s held added back to the browsing call.
        let past = t0 + second * 3;
        assert_eq!(tracker.hold(true, past), vec![other.to_string()]);
        assert_eq!(tracker.overdue(past + limits.call - second), None);
        assert!(
            tracker
                .overdue(past + limits.call + second)
                .is_some_and(|why| why.contains("tools/list"))
        );
        // The parent's withdrawal names the question and why; its answer to the image is an
        // error response to the question's id.
        let text =
            String::from_utf8(withdrawal_line(first, "kept this question open for 2 s")).unwrap();
        let value = json::parse(text.as_bytes()).unwrap();
        assert_eq!(
            value.get("method").and_then(Value::as_str),
            Some("notifications/cancelled")
        );
        let params = value.get("params").unwrap();
        assert_eq!(
            params.get("requestId").and_then(Value::as_str),
            Some("manytalk-approval-ab-1")
        );
        assert_eq!(
            params.get("reason").and_then(Value::as_str),
            Some("the image kept this question open for 2 s: nothing was written")
        );
        let answer = String::from_utf8(withdrawn_answer_line(first, "withdrawn")).unwrap();
        let value = json::parse(answer.as_bytes()).unwrap();
        assert_eq!(
            value.get("id").and_then(Value::as_str),
            Some("manytalk-approval-ab-1")
        );
        assert_eq!(value.get("method"), None);
        assert_eq!(value.get("result"), None);
        let error = value.get("error").unwrap();
        assert_eq!(error.get("code").and_then(Value::as_int), Some(-32099));
        assert_eq!(
            error.get("message").and_then(Value::as_str),
            Some("withdrawn")
        );
        assert_eq!(
            error
                .get("data")
                .and_then(|d| d.get("withdrawnBy"))
                .and_then(Value::as_str),
            Some("supervisor")
        );
        // Every answer of the client's to the first is taken for none, a copy as well (the
        // review's n2); an answer to an id never withdrawn goes on to the child, which ignores
        // one it did not ask.
        let late = r#"{"jsonrpc":"2.0","id":"manytalk-approval-ab-1","result":{"action":"accept","content":{"decision":"replace"}}}"#;
        for _ in 0..2 {
            assert_eq!(
                tracker.client_line(&line(late), 1, past + second),
                ClientLine::Withdrawn(first.to_string())
            );
        }
        assert_eq!(
            tracker.client_line(
                &line(r#"{"jsonrpc":"2.0","id":"manytalk-approval-ab-9","result":{}}"#),
                1,
                past + second
            ),
            ClientLine::Child
        );
        // An id the child asks again is the new request's: its answer reaches the child.
        assert!(tracker.child_message(
            &line(r#"{"jsonrpc":"2.0","id":"manytalk-approval-ab-2","method":"elicitation/create","params":{}}"#),
            past + second
        ));
        assert_eq!(
            tracker.client_line(
                &line(r#"{"jsonrpc":"2.0","id":"manytalk-approval-ab-2","result":{}}"#),
                1,
                past + second
            ),
            ClientLine::Child
        );
        // A dead child's withdrawn ids are forgotten: the next child's requests are its own.
        assert!(tracker.child_message(
            &line(r#"{"jsonrpc":"2.0","id":7,"method":"elicitation/create","params":{}}"#),
            past + second
        ));
        assert_eq!(tracker.hold(true, past + second * 3), vec!["7".to_string()]);
        assert_eq!(
            tracker.client_line(
                &line(r#"{"jsonrpc":"2.0","id":7,"result":{}}"#),
                1,
                past + second * 3
            ),
            ClientLine::Withdrawn("7".to_string())
        );
        assert_eq!(tracker.child_gone(1), Vec::<String>::new());
        assert_eq!(
            tracker.client_line(
                &line(r#"{"jsonrpc":"2.0","id":7,"result":{}}"#),
                2,
                past + second * 4
            ),
            ClientLine::Child
        );
    }

    /// The review's M2: a cancelled request leaves the tracker — no deadline, no answer at a crash.
    #[test]
    fn a_cancelled_request_is_forgotten() {
        let t0 = Instant::now();
        let limits = limits();
        let mut tracker = Tracker::new(limits, Duration::from_secs(1500));
        tracker.client_line(&line(r#"{"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"evaluate","arguments":{"workspace":"w1","source":"x"}}}"#), 1, t0);
        tracker.client_line(&line(r#"{"jsonrpc":"2.0","id":6,"method":"tools/call","params":{"name":"inspect","arguments":{"workspace":"w1"}}}"#), 1, t0);
        tracker.client_line(
            &line(
                r#"{"jsonrpc":"2.0","method":"notifications/cancelled","params":{"requestId":5}}"#,
            ),
            1,
            t0,
        );
        tracker.hold(true, t0);
        // The queued call starts once the cancelled one left.
        assert_eq!(
            tracker.overdue(t0 + limits.call - Duration::from_secs(1)),
            None
        );
        assert!(
            tracker
                .overdue(t0 + limits.call + Duration::from_secs(1))
                .is_some_and(|why| why.contains("inspect"))
        );
        tracker.child_gone(1);
        let held: Vec<String> = tracker.take_held().into_iter().map(|r| r.key).collect();
        assert_eq!(held, vec!["6".to_string()]);
    }

    /// The review's m6 and M4: a deadline passed is a question to the endpoint, not a kill; an
    /// endpoint that answers starts the deadlines again, one that does not is hung.
    #[test]
    fn a_passed_deadline_asks_the_endpoint_first() {
        let t0 = Instant::now();
        let limits = Limits::parse("call=2,probe=3").unwrap();
        let mut tracker = Tracker::new(limits, Duration::from_secs(1500));
        tracker.client_line(&line(r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"save_method","arguments":{"workspace":"w1"}}}"#), 1, t0);
        tracker.hold(true, t0);
        assert_eq!(tracker.check(t0 + Duration::from_secs(1)), Check::Fine);
        let Check::Probe(why) = tracker.check(t0 + Duration::from_secs(3)) else {
            panic!("a probe is wanted");
        };
        assert!(why.contains("save_method"), "{why}");
        let key = tracker.probe_key(1);
        tracker.probe_sent(
            json::render(&Value::str(&key)),
            t0 + Duration::from_secs(3),
            why,
        );
        assert_eq!(
            tracker.check(t0 + Duration::from_secs(5)),
            Check::Fine,
            "waiting for it"
        );
        // The endpoint answers (its answer swallowed): the call waits on, its deadline again.
        let pong = format!(r#"{{"jsonrpc":"2.0","id":"{key}","result":{{}}}}"#);
        assert!(!tracker.child_message(pong.as_bytes(), t0 + Duration::from_secs(5)));
        assert_eq!(tracker.check(t0 + Duration::from_secs(6)), Check::Fine);
        let Check::Probe(why) = tracker.check(t0 + Duration::from_secs(8)) else {
            panic!("a second probe is wanted");
        };
        tracker.probe_sent("other".to_string(), t0 + Duration::from_secs(8), why);
        assert!(matches!(
            tracker.check(t0 + Duration::from_secs(12)),
            Check::Hung(why) if why.contains("answered no ping")
        ));
    }

    /// Slice WS-K63's re-review and third review: the bound on an idle child's stop reads every
    /// line the child owes an answer for. A request with a fraction anywhere is tracked by its id
    /// (the journal's strict reader refused it, and it went untracked); a line the endpoint answers
    /// under `id` null — no JSON text, a batch, an id that is `true`, `{}`, `[]`, `null` or a
    /// fraction, a `method` that is no string, one too long — or under an id the tracker does not
    /// keep (an integer beyond an `i64`) is owed until an answer no tracked request takes, never
    /// for good; notifications — one with a byte that is not UTF-8 in a string too — and the
    /// client's responses are owed nothing.
    #[test]
    fn every_line_the_endpoint_answers_is_owed_until_its_answer() {
        let t0 = Instant::now();
        let mut tracker = Tracker::new(limits(), Duration::from_secs(1500));
        assert!(!tracker.owes_answers());
        tracker.client_line(&line(r#"{"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"save_method","arguments":{},"_meta":{"k63":1.5}}}"#), 1, t0);
        assert!(tracker.owes_answers(), "a fraction in _meta");
        assert!(tracker.child_message(
            &line(r#"{"jsonrpc":"2.0","id":5,"result":{"took":0.25}}"#),
            t0
        ));
        assert!(
            !tracker.owes_answers(),
            "answered, a fraction in the result"
        );
        let unkeyed = [
            &b"{not json"[..],
            br#"[{"jsonrpc":"2.0","id":1,"method":"ping"}]"#,
            br#"{"jsonrpc":"2.0","id":true,"method":"ping"}"#,
            br#"{"jsonrpc":"2.0","id":{},"method":"ping"}"#,
            br#"{"jsonrpc":"2.0","id":[],"method":"ping"}"#,
            br#"{"jsonrpc":"2.0","id":null,"method":"ping"}"#,
            br#"{"jsonrpc":"2.0","id":1.5,"method":"ping"}"#,
            br#"{"jsonrpc":"2.0","id":7,"method":3}"#,
            br#"{"jsonrpc":"1.0","id":8}"#,
        ];
        for text in unkeyed {
            tracker.client_line(&line(std::str::from_utf8(text).unwrap()), 1, t0);
        }
        tracker.client_too_long();
        tracker.client_line(
            &line(r#"{"jsonrpc":"2.0","id":99999999999999999999,"method":"ping"}"#),
            1,
            t0,
        );
        // Owed nothing: a notification — one with a byte that is not UTF-8 in a string too, which
        // the image reads as U+FFFD (slice WS-K63's third review) —, a response of the client's.
        tracker.client_line(
            b"{\"jsonrpc\":\"2.0\",\"method\":\"notifications/x\",\"params\":{\"s\":\"\xff\"}}",
            1,
            t0,
        );
        tracker.client_line(
            &line(r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#),
            1,
            t0,
        );
        tracker.client_line(
            &line(r#"{"jsonrpc":"2.0","id":"manytalk-approval-1","result":{}}"#),
            1,
            t0,
        );
        let owed = unkeyed.len() + 2;
        let null_error =
            r#"{"jsonrpc":"2.0","id":null,"error":{"code":-32600,"message":"Invalid Request"}}"#;
        for answered in 1..owed {
            assert!(tracker.owes_answers(), "{answered} of {owed} answered");
            let answer = if answered == 7 || answered == 8 {
                // `method` 3 and `jsonrpc` 1.0: answered under their own ids.
                format!(
                    r#"{{"jsonrpc":"2.0","id":{},"error":{{"code":-32600,"message":"Invalid Request"}}}}"#,
                    answered
                )
            } else {
                null_error.to_string()
            };
            assert!(tracker.child_message(&line(&answer), t0));
        }
        assert!(
            tracker.owes_answers(),
            "the bigger integer's answer still owed"
        );
        // Refused under `id` null, as the endpoint does it (`McpEndpoint class>>isRequestId:`).
        assert!(tracker.child_message(&line(null_error), t0));
        assert!(!tracker.owes_answers(), "every line answered");
        // A notification of the child's takes nothing; a stray answer never goes below none.
        assert!(tracker.child_message(
            &line(r#"{"jsonrpc":"2.0","method":"notifications/message","params":{}}"#),
            t0
        ));
        assert!(tracker.child_message(&line(null_error), t0));
        tracker.client_line(&line("{not json"), 1, t0);
        assert!(tracker.owes_answers(), "a stray answer before is no credit");
        // A dead child's unkeyed lines are answered by nobody.
        let _ = tracker.child_gone(1);
        assert!(!tracker.owes_answers());
    }

    #[test]
    fn the_limits_read_from_their_variable() {
        let limits = Limits::parse("silence=1.5, call=7,restarts=5").unwrap();
        assert_eq!(limits.silence, Duration::from_millis(1500));
        assert_eq!(limits.call, Duration::from_secs(7));
        assert_eq!(limits.restarts, 5);
        assert_eq!(limits.window, Limits::default().window);
        // Slice WS-K63: the bound on the stop's beginning, C.3's five seconds after the end of the
        // input (tripled in a debug build, as every default time but `hold`'s).
        let scale = if cfg!(debug_assertions) { 3 } else { 1 };
        assert_eq!(Limits::default().stop, crate::mcp::STOP_AFTER_INPUT * scale);
        assert_eq!(
            Limits::parse("stop=2").unwrap().stop,
            Duration::from_secs(2)
        );
        // Slice WS-K63's fourth review: the time without progress after a late signal, the stop's
        // limit after the end of the input, as `stop`'s default.
        assert_eq!(Limits::default().progress, Limits::default().stop);
        assert_eq!(
            Limits::parse("progress=10").unwrap().progress,
            Duration::from_secs(10)
        );
        assert!(Limits::parse("nothing=1").is_err());
        assert!(Limits::parse("call=-1").is_err());
        assert!(Limits::parse("restarts=1.5").is_err());
        assert!(Limits::parse("call").is_err());
    }

    #[test]
    fn answers_are_tool_errors_for_calls_and_errors_for_the_rest() {
        let limits = limits();
        let call = Request::of(br#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"evaluate","arguments":{}}}"#, 1, &limits, limits.margin).unwrap();
        let text = String::from_utf8(answer_line(&call, "gone")).unwrap();
        assert!(
            text.contains(r#""isError":true"#)
                && text.contains(r#""tag":"restarted""#)
                && text.contains(r#""id":3"#),
            "{text}"
        );
        assert!(!text.contains("resultType"));
        let modern = Request::of(br#"{"jsonrpc":"2.0","id":"x","method":"tools/call","params":{"name":"image_info","arguments":{},"_meta":{"io.modelcontextprotocol/protocolVersion":"2026-07-28"}}}"#, 1, &limits, limits.margin).unwrap();
        let text = String::from_utf8(answer_line(&modern, "gone")).unwrap();
        assert!(text.contains(r#""resultType":"complete""#), "{text}");
        let list = Request::of(
            br#"{"jsonrpc":"2.0","id":4,"method":"tools/list"}"#,
            1,
            &limits,
            limits.margin,
        )
        .unwrap();
        let text = String::from_utf8(answer_line(&list, "gone")).unwrap();
        assert!(text.contains(r#""code":-32603"#), "{text}");
    }

    #[test]
    fn the_watchdog_tells_silence_and_a_stuck_host_loop() {
        let t0 = Instant::now();
        let limits = limits();
        let mut watch = Watch::new(limits, t0);
        assert_eq!(watch.verdict(t0 + limits.silence / 2), None);
        assert!(
            watch
                .verdict(t0 + limits.silence + Duration::from_secs(1))
                .is_some()
        );
        let serving = |since: u64, round: bool, host: bool| {
            Value::object([
                ("phase", Value::str("serving")),
                ("slices", Value::Int(10)),
                ("sinceSlice", Value::count(since)),
                ("round", Value::Bool(round)),
                ("hostWork", Value::Bool(host)),
            ])
        };
        let stuck = u64::try_from((limits.slice + Duration::from_secs(1)).as_millis()).unwrap();
        watch.health(&serving(stuck, false, false), t0);
        assert!(
            watch
                .verdict(t0)
                .is_some_and(|why| why.contains("host loop"))
        );
        watch.health(&serving(stuck, true, false), t0);
        assert_eq!(watch.verdict(t0), None, "a collection's pause extends it");
        watch.health(&serving(stuck, false, true), t0);
        assert_eq!(watch.verdict(t0), None, "the host's own work extends it");
        watch.health(
            &Value::object([
                ("phase", Value::str("building")),
                ("sinceSlice", Value::count(stuck)),
            ]),
            t0,
        );
        assert_eq!(watch.verdict(t0), None, "no slice deadline while it builds");
    }

    /// Work that gets on is no hang, however long it takes, up to the one limit that is far above; work that
    /// says it is under way and counts no step is one, as before.
    #[test]
    fn the_hosts_work_has_its_limit_for_each_step_and_one_far_above_for_all() {
        let limits =
            Limits::parse("silence=5,slice=10,round=120,call=30,accept=30,work=1800").unwrap();
        let t0 = Instant::now();
        let at = |seconds: u64| t0 + Duration::from_secs(seconds);
        // `last` is the second from which the work counts no more steps.
        let found = |last: u64| {
            let mut watch = Watch::new(limits, t0);
            for second in 0..4000 {
                let now = at(second);
                watch.health(
                    &Value::object([
                        ("phase", Value::str("serving")),
                        ("sinceSlice", Value::count(second * 1000)),
                        ("round", Value::Bool(false)),
                        ("hostWork", Value::Bool(true)),
                        ("hostSteps", Value::count(second.min(last))),
                    ]),
                    now,
                );
                let hung = watch.verdict(now).is_some();
                // The three that can end an image say the same, within a second.
                assert_eq!(watch.answers(now), hung, "{second}");
                assert_eq!(
                    watch.refusal(Some(t0), None, now).is_some(),
                    hung,
                    "{second}"
                );
                if hung {
                    return second;
                }
            }
            0
        };
        assert_eq!(found(0), 121, "no step at all");
        assert_eq!(found(500), 621, "the last step, and then none");
        assert_eq!(found(4000), 1801, "a step every second, without an end");

        // Who waited through long work has the usual time after it.
        let line = |watch: &mut Watch, host: bool, steps: u64, now: Instant| {
            watch.health(
                &Value::object([
                    ("phase", Value::str("serving")),
                    ("hostWork", Value::Bool(host)),
                    ("hostSteps", Value::count(steps)),
                ]),
                now,
            );
        };
        let mut watch = Watch::new(limits, t0);
        for second in 0..=300 {
            line(&mut watch, true, second, at(second));
        }
        line(&mut watch, false, 300, at(301));
        assert_eq!(watch.refusal(Some(t0), None, at(301)), None);
        line(&mut watch, false, 300, at(332));
        assert!(watch.refusal(Some(t0), None, at(332)).is_some());
        // A short work every other second, as the poll of the files, excuses nothing for longer than before.
        let mut watch = Watch::new(limits, t0);
        for second in 0..=121 {
            line(&mut watch, second % 2 == 1, second, at(second));
        }
        assert!(watch.refusal(Some(t0), None, at(121)).is_some());
    }

    #[test]
    fn a_waiting_connection_does_not_count_the_hosts_work_against_the_image() {
        let t0 = Instant::now();
        let limits = limits();
        let second = Duration::from_secs(1);
        let line = |watch: &mut Watch, round: bool, host: bool, at: Instant| {
            watch.health(
                &Value::object([
                    ("phase", Value::str("serving")),
                    ("round", Value::Bool(round)),
                    ("hostWork", Value::Bool(host)),
                ]),
                at,
            );
        };
        let late = t0 + limits.accept + second;
        let mut watch = Watch::new(limits, t0);
        line(&mut watch, false, false, t0);
        assert_eq!(watch.refusal(None, None, late), None, "nobody waits");
        assert_eq!(watch.refusal(Some(t0), None, t0 + limits.accept), None);
        assert!(watch.refusal(Some(t0), None, late).is_some());
        assert!(watch.refusal(Some(t0), Some(t0), late).is_some());
        assert_eq!(
            watch.refusal(Some(t0), Some(t0 + second * 2), late),
            None,
            "it took another one since"
        );
        for (round, host) in [(true, false), (false, true)] {
            let mut watch = Watch::new(limits, t0);
            line(&mut watch, round, host, late);
            assert_eq!(watch.refusal(Some(t0), None, late), None, "work under way");
            // The work has ended, and the image has not yet taken the connection.
            line(&mut watch, false, false, late + second);
            assert_eq!(watch.refusal(Some(t0), None, late + second), None);
            assert!(
                watch
                    .refusal(Some(t0), None, late + limits.accept + second)
                    .is_some(),
                "it has had its time after the work"
            );
            // Work without an end, or again and again, is bounded.
            let bound = t0 + limits.round;
            line(&mut watch, round, host, bound + second);
            assert_eq!(watch.refusal(Some(t0), None, bound), None);
            assert!(watch.refusal(Some(t0), None, bound + second).is_some());
        }
    }

    #[test]
    fn a_collection_and_the_hosts_work_hold_the_deadlines_of_a_call_and_of_a_ping() {
        let limits = Limits::parse("call=2,probe=3,round=10").unwrap();
        for (round, host) in [(true, false), (false, true)] {
            let t0 = Instant::now();
            let at = |seconds: f64| t0 + Duration::from_secs_f64(seconds);
            let mut watch = Watch::new(limits, t0);
            let mut tracker = Tracker::new(limits, Duration::from_secs(1500));
            tracker.client_line(
                &line(r#"{"jsonrpc":"2.0","id":0,"method":"initialize","params":{}}"#),
                1,
                t0,
            );
            let mut says = |tracker: &mut Tracker, busy: bool, now: Instant| {
                watch.health(
                    &Value::object([
                        ("phase", Value::str("serving")),
                        ("round", Value::Bool(round && busy)),
                        ("hostWork", Value::Bool(host && busy)),
                    ]),
                    now,
                );
                tracker.hold(watch.answers(now), now);
            };
            says(&mut tracker, false, t0);
            // Eight seconds of work: the call's two seconds do not run.
            says(&mut tracker, true, at(1.0));
            says(&mut tracker, true, at(8.0));
            assert_eq!(tracker.check(at(8.0)), Check::Fine);
            says(&mut tracker, false, at(9.0));
            assert_eq!(tracker.check(at(9.0)), Check::Fine);
            let Check::Probe(why) = tracker.check(at(10.5)) else {
                panic!("the call has had its time beside the work");
            };
            // Seven more, begun while the ping waits: its three seconds do not run either.
            tracker.probe_sent("ping".to_string(), at(10.5), why);
            says(&mut tracker, true, at(11.0));
            assert_eq!(tracker.check(at(17.0)), Check::Fine);
            says(&mut tracker, false, at(18.0));
            assert_eq!(tracker.check(at(18.0)), Check::Fine);
            // Work without an end holds nothing for longer than `round`.
            says(&mut tracker, true, at(19.0));
            says(&mut tracker, true, at(28.0));
            assert_eq!(tracker.check(at(28.0)), Check::Fine);
            says(&mut tracker, true, at(30.0));
            assert!(matches!(tracker.check(at(33.0)), Check::Hung(_)));
        }
    }

    #[test]
    fn a_post_to_mcp_is_kept_whole_and_tracked_only_when_the_endpoint_would_take_it() {
        let gate = Gate {
            port: 1,
            token: Some("t0k3n".to_string()),
        };
        let body = r#"{"jsonrpc":"2.0","id":9,"method":"tools/list"}"#;
        let post = |headers: &str| {
            format!(
                "POST /mcp HTTP/1.1\r\n{headers}content-length: {}\r\n\r\n{body}",
                body.len()
            )
        };
        let request = post("Host: 127.0.0.1:1\r\nAuthorization: Bearer t0k3n\r\n");
        let mut capture = Capture::default();
        let (head, tail) = request.as_bytes().split_at(30);
        capture.take(head);
        assert_eq!(capture.request(&gate), None, "not whole yet");
        capture.take(tail);
        assert_eq!(capture.request(&gate), Some(body.as_bytes()));
        assert!(capture.complete.is_some());
        // The review's m9: what the image refuses is neither tracked nor answered.
        for refused in [
            "Host: 127.0.0.1:1\r\nAuthorization: Bearer wrong\r\n",
            "Host: 127.0.0.1:1\r\n",
            "Host: evil.example:1\r\nAuthorization: Bearer t0k3n\r\n",
            "Host: 127.0.0.1:1\r\nOrigin: http://evil.example\r\nAuthorization: Bearer t0k3n\r\n",
        ] {
            let mut capture = Capture::default();
            capture.take(post(refused).as_bytes());
            assert_eq!(capture.request(&gate), None, "{refused:?}");
        }
        let mut page = Capture::default();
        page.take(b"GET /?token=aa HTTP/1.1\r\nHost: 127.0.0.1:1\r\n\r\n");
        assert_eq!(page.request(&gate), None);
        assert_eq!(page.mcp, Some(false));
        assert!(same_secret(b"0123", b"0123"));
        assert!(!same_secret(b"0123", b"0124") && !same_secret(b"0123", b"012"));
    }

    /// The review's m5: an event stream's final response is seen, so that the parent answers only
    /// a stream its child left without one.
    #[test]
    fn an_event_streams_final_response_is_seen() {
        let mut response = Response::default();
        response.take(b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\n\r\nevent: message\ndata: {\"jsonrpc\":\"2.0\",\"method\":\"notifications/progress\",\"params\":{}}\n\n");
        assert!(response.began && response.stream && !response.final_seen);
        response.take(b"event: message\ndata: {\"jsonrpc\":\"2.0\",\"id\":2,\"res");
        assert!(!response.final_seen);
        response.take(b"ult\":{}}\n\n");
        assert!(response.final_seen);
        let mut json = Response::default();
        json.take(b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\n\r\n{\"id\":1}");
        assert!(json.began && !json.stream);
    }

    /// The batch's seam, fail-safe: only an explicit `"writes": true` writes.
    #[test]
    fn a_child_writes_only_when_its_start_line_says_so() {
        let line = |fields: Vec<(String, Value)>| Value::Object(fields);
        assert_eq!(read_only_word(&line(floor_fields(None))), None);
        assert_eq!(
            read_only_word(&line(floor_fields(Some("process 7 — manytalk mcp")))).as_deref(),
            Some("process 7 — manytalk mcp")
        );
        for fields in [
            vec![],
            vec![("writes".to_string(), Value::str("true"))],
            vec![("writes".to_string(), Value::Int(1))],
            vec![("writes".to_string(), Value::Bool(false))],
            vec![
                ("writes".to_string(), Value::Bool(true)),
                ("readOnly".to_string(), Value::str("process 8")),
            ],
        ] {
            assert!(
                read_only_word(&line(fields.clone())).is_some(),
                "{fields:?}"
            );
        }
    }

    #[test]
    fn three_restarts_within_ten_minutes_stop_the_restarting() {
        let t0 = Instant::now();
        let limits = limits();
        let mut restarts = Restarts::default();
        assert!(restarts.allow(&limits, t0));
        assert!(restarts.allow(&limits, t0 + Duration::from_secs(60)));
        assert!(restarts.allow(&limits, t0 + Duration::from_secs(120)));
        assert!(!restarts.allow(&limits, t0 + Duration::from_secs(180)));
        assert!(restarts.allow(&limits, t0 + limits.window + Duration::from_secs(1)));
    }
}
