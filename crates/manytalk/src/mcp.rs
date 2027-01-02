//! `manytalk mcp`: the stdio host of the image's MCP endpoint (ADR-035 C.1, C.3, D.2, J.9; the
//! administrator's decisions D119, D122 and D127; slice WS-MC1b). Claude Code — or any MCP
//! client — starts the command, owns the image it serves and talks to the endpoint
//! (`corpus/Mcp-Server`, `McpEndpoint`) over standard input and standard output.
//!
//! # The two parts (J.9)
//!
//! The command is a **front** and a **body**, and since slice WS-RJ2 they are two processes: the
//! front is the supervisor's parent and the body runs unchanged as its child (ADR-035 J.6;
//! [`crate::supervisor`]):
//!
//! - *The front* ([`run`]) holds what outlives an image: the project's lock
//!   (`<dir>/build/mcp.lock`, [`ProjectLock`]), the removal of the temporary files an interrupted
//!   write left in the sources root ([`remove_leftover_temporaries`]), the termination signals
//!   ([`mt_platform::on_termination`], D127), `--trace-file` and the client's channel over standard
//!   input and standard output; it starts the child, watches it and restarts it when it crashes or
//!   hangs, answering the requests it left in flight.
//! - *The body* ([`body`]) builds the image afresh from both roots, loads it, grants the sources
//!   root and runs the endpoint over the channel until the channel's input ends, then stops it
//!   cleanly. It knows nothing of the lock, the signals or the process that started it: its stop
//!   is the end of its channel's input, which under the supervisor is the parent's word on the
//!   pipe. Its host loop reports its progress through [`HostProgress`] — the phase, the slices
//!   that ended and when the last one did, the collections so far, whether a safepoint round is
//!   open, the unit the journal recovered to —, which the child's reporter thread writes to its
//!   parent as health lines for the watchdog. The child (`MANYTALK_SUPERVISED=mcp`) runs the body
//!   over a channel its parent's pipe feeds ([`Channel::fed`]).
//!
//! # Start (C.3)
//!
//! With `--project <dir>` and a `project.st` there, the front takes the project's lock — a lock
//! whose holder is gone is taken over, since the operating system releases a lock with its
//! process, killed or not —, removes the leftover temporaries of processes that are gone, each
//! named on standard error, and the body builds the image into `<dir>/build/` (B.3), its messages
//! on standard error. Since slice WS-MV5 (ADR-035 K.7, K6 (b); the administrator's decisions D139
//! and D140) the lock is a marker that refuses no start: while another process holds it — a
//! second Claude Code session's `manytalk mcp`, a `manytalk serve --project` — this one serves
//! the project read-only, naming that process on standard error, in `image_info` and in the
//! refusal of every write: it keeps no journal, removes no temporary, and builds and loads an
//! image of its own ([`crate::project::readonly_image`]). Since slice WS-MV10 (K.7) such a front
//! takes writing over when the writer ends ([`crate::takeover`]): it tries the lock every two
//! seconds, and once it holds it its child opens the journal and then writes. Without a
//! `project.st` the command serves the kernel image with no write grant and takes no lock, and
//! `image_info` says so; it never fails for want of a project.
//!
//! # The channel and the image's side
//!
//! The body grants the channel to the image ([`crate::host::HostSettings::channel`]): the
//! endpoint's carrier, `McpStdio`, takes each line through the host primitive `stdioReadLine` and
//! writes each message through `stdioWriteLine` (`SystemStdio`, `corpus/Web-Server/PRIMITIVES.md`),
//! one per line; no other command grants either. The body first evaluates `McpStdio
//! sourcesDir:applicationPackages:webPort:host:` in a fresh process — the sources writer over the
//! grant, with `--web-port` the listener sharing it — and then re-arms that same process with the
//! carrier's `serve`, so that the endpoint and its workspaces are that process's; it drives the
//! executor in slices until the process settles. Transcript output goes to the endpoint's buffer
//! and to standard error ([`crate::host::HostSettings::transcript_to_stderr`]), never to standard
//! output, and so do the reports of unhandled errors (through the `Transcript` service, as under
//! `serve`, ADR-021 D.5). The page's token, which stdio does not need, is printed nowhere (D.2,
//! D.8).
//!
//! # Stop (C.3)
//!
//! The end of standard input, `SIGINT`, `SIGTERM` and, since slice WS-K38, `SIGHUP` (the terminal
//! closed; one the process started ignoring, under `nohup`, stays ignored: D139) are a clean
//! stop: the channel's input ends,
//! the endpoint closes every workspace — its evaluation cancelled — and withdraws its
//! subscriptions, the carrier stops the listener, the `Transcript` service is drained, the
//! messages handed to the output are written, the lock is released and the command exits 0. After
//! a signal the image has [`STOP_AFTER_SIGNAL`] for it — Claude Code sends `SIGTERM` 100 ms after
//! `SIGINT` and `SIGKILL` 400 ms after that —, after the end of the input [`STOP_AFTER_INPUT`]
//! (Windows ends the process tree 300 ms after closing the input; a stop it overtakes loses
//! nothing a clean stop would keep, F.5). A stop the image does not finish in time exits 1, the
//! lock released all the same; so does, since slice WS-K63, an image left idle after the end of
//! the input — every line answered, no host work or collection under way — that has not begun its
//! stop within the supervisor's limit `stop` (5 s), killed as a hung one ([`supervisor`], "The
//! stop"); a signal after the end of the input stops it once it makes no progress for the
//! supervisor's limit `progress` (5 s). A broken standard output (the client gone) is a stop too.
//!
//! # `--web-port` and `--token-file`
//!
//! `--web-port <n> --token-file <file>` also starts the browser tools' listener on 127.0.0.1, on
//! the agent's image: the URL with the page's token goes to the file alone (created afresh,
//! readable by its user alone, removed at a clean stop; D.3; after a kill or a crash removed by the
//! next start, its holder recorded, slice WS-K53, [`crate::token_holders`]), and standard error
//! names the file — or, with `--open` and no file, to the browser alone (below). A
//! tab's **Cancel…** of a workspace's evaluation reaches the endpoint through the listener
//! (`HttpServer >> cancelEvaluation:`; WS-MC1a's departure 12, m5 of its review).
//!
//! # `--open` and `--browser on|off` (slice WS-CC3)
//!
//! `--open` launches the default browser on the browser tools' URL once the listener serves, with
//! `serve --open`'s launcher ([`crate::serve::open_browser`]; ADR-021 G.4): the URL carries the
//! page's token, and the launcher's argument is visible to local `ps` for a moment (SECURITY.md),
//! so it is opt-in. With it `--token-file` is optional: the file's readers are a script that
//! connects to the page and the person after a restart, since the browser opens once per command
//! — in the first supervised child alone, before any `rewind_image` ([`OpenBrowser`]) —, while a
//! restarted child's or a rewound image's listener has a new token, and with port 0 a new port;
//! without the file standard error says that the new URL is in no file. `--browser on` is
//! `--web-port 0 --open` in one word, for the plugin's `browser` option, a string the plugin's
//! `.mcp.json` always passes: `off` — and a placeholder Claude Code left unexpanded — is neither
//! ([`parse_browser`]); a `--web-port` given beside it keeps its port.
//!
//! # `--mcp-tools` (D.5; slice WS-MC3)
//!
//! `--mcp-tools read` serves the read-only profile: browsing, the transcript, `image_info` and the
//! diagnostics alone. Over stdio it is a profile, not a boundary: the process that starts the image
//! owns it. Under `manytalk serve --mcp`, with the MCP token of its own, it is one
//! ([`crate::serve`]).
//!
//! # `manytalk mcp header` (D.3; slice WS-MC3)
//!
//! [`header`] prints `{"Authorization": "Bearer <token>"}` from the MCP token's file of a `manytalk
//! serve --mcp` — named, or the default file of a port ([`default_mcp_token_file`]) —, what
//! Claude Code's `headersHelper` runs on every connection: the token is in no configuration file,
//! and a restarted server, whose token is new, is reached without an edit. The token reaches its
//! standard output alone, never standard error. Since slice WS-K53 it first removes the token files
//! of servers that ended without their stop ([`crate::token_holders`]) and refuses a token whose
//! server is gone, as a `--web-port` start removes them before it writes its own.
//!
//! # `--list-tools`
//!
//! Prints the tool table of a fresh image — `tools/list`'s definitions, one JSON object a line in
//! the table's order — and exits, serving nothing: what `tools/plugin_check.py` (WS-CC1) renders
//! (H.5).

use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use mt_core::{Format, Oop};
use mt_interp::Step;
use mt_ledger::ActorState;
use mt_process::Termination;
use mt_sched::Clock;

use crate::channel::{Channel, Ended};
use crate::project::{ProjectArgs, ResolvedProject};
use crate::session::{Outcome, RuntimeOptions, Session, ensure_image};
#[cfg(doc)]
use crate::supervisor;

/// How long one slice of the executor runs before the host loop looks at the channel again: short,
/// since a signal's stop has [`STOP_AFTER_SIGNAL`] in all.
const SLICE: Duration = Duration::from_millis(20);

/// How long the image has to finish its stop after `SIGINT` or `SIGTERM` (C.3): within Claude
/// Code's 500 ms between `SIGINT` and `SIGKILL`, with a margin for the exit — 350 ms in a release
/// build. A debug build, which the tests run and Claude Code does not, has a second: its stop
/// takes 120 to 350 ms on the release machine under a test run's load (the review's n5).
pub const STOP_AFTER_SIGNAL: Duration = if cfg!(debug_assertions) {
    Duration::from_millis(1000)
} else {
    Duration::from_millis(350)
};

/// How long the setup — the sources writer, the listener — may take before the start fails.
const SETUP_LIMIT: Duration = Duration::from_secs(60);

/// How long the image has to finish its stop after the end of its input or a broken output.
pub const STOP_AFTER_INPUT: Duration = Duration::from_secs(5);

/// The project's lock file, under its build directory (C.3): it holds the holder's pid.
pub const LOCK_FILE: &str = "mcp.lock";

/// The file beside [`LOCK_FILE`] in which the holder says what it is and how to reach it —
/// `manytalk mcp` over stdio, or `manytalk serve` and its port —, for a second process that serves
/// the project read-only to name it (ADR-035 K.7, K6 (b); slice WS-MV5). Plain, never locked.
pub const WRITER_FILE: &str = "mcp.writer";

/// What a `manytalk mcp` that writes a project says of itself in [`WRITER_FILE`].
const STDIO_WRITER: &str =
    "manytalk mcp, over stdio (a Claude Code session): work in that session, or stop it, to write";

/// The file beside [`LOCK_FILE`] that the operating system's lock is held on, on Windows alone
/// (slice WS-K35): there `File::try_lock` is `LockFileEx`, a mandatory lock that keeps every other
/// open of the file from reading it, so a lock held on `mcp.lock` itself hid the pid from a second
/// start and from anyone who looked. On POSIX `flock` is advisory and the lock is held on
/// `mcp.lock`.
#[cfg(windows)]
pub const HELD_FILE: &str = "mcp.held";

/// Arguments of `manytalk mcp`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct McpArgs {
    /// `--project` and `--kernel` (ADR-035 B.2): the project served; without a `project.st` there,
    /// the kernel image with no write grant.
    pub project: ProjectArgs,
    /// `--image PATH`, without `--project`: the image served instead of the kernel image the
    /// command finds.
    pub image: Option<PathBuf>,
    /// `--list-tools`: print the tool table and exit.
    pub list_tools: bool,
    /// `--web-port N`: also serve the browser tools on 127.0.0.1 at N (0 picks a free port); 0
    /// under `--browser on` when no `--web-port` names a port (slice WS-CC3).
    pub web_port: Option<u16>,
    /// `--token-file FILE`: where the browser tools' URL with its token goes (with `--web-port`;
    /// optional with `--open`).
    pub token_file: Option<PathBuf>,
    /// `--open`, or `--browser on` (slice WS-CC3; ADR-021 G.4 as `serve --open`): launch the
    /// default browser on the browser tools once they serve, in the first image alone.
    pub open: bool,
    /// `--trace-file FILE`: every line in and out copied to the file ([`crate::channel::Trace`]).
    pub trace_file: Option<PathBuf>,
    /// `--mcp-tools all|read` (D.5): the endpoint's profile.
    pub tools: ToolProfile,
    /// `--watch on|off`, `--approval call|task` (ADR-035 K.4 items 5 and 6; slice WS-MV3),
    /// `--approve-in any|browser` (the administrator's decision D142; slice WS-MV3b) and
    /// `--writer NAME` (the administrator's decision D146; slice WS-MV8).
    pub notices: NoticeOptions,
    /// The runtime flags.
    pub runtime: RuntimeOptions,
}

/// How the endpoint tells a workspace of other writers' changes and asks the user (ADR-035 K.4;
/// the administrator's decision D140; slice WS-MV3), handed to the image as words of
/// `image_info`'s host pairs (`watch`, `approval`, since slice WS-MV3b `approveIn`, since slice
/// WS-MV8 `writer`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NoticeOptions {
    /// `--watch on|off` (K.4 item 5): whether `watch_changes` answers with an MCP task, where the
    /// request carries the tasks extension; off by default, the plugin's `watch` option.
    pub watch: bool,
    /// `--approval call|task` (K.4 item 6): a write that would replace another writer's version
    /// asks the user on the plain call (the default), or as a task awaiting the user — the
    /// fallback should the plain call show no dialog.
    pub approval_task: bool,
    /// `--approve-in any|browser` (K.4 item 6 as amended; the administrator's decision D142;
    /// slice WS-MV3b): whether the browser page's answer is the only yes — `browser`, which needs
    /// a page on the image (`mcp --web-port`, `serve --mcp`) — or the dialog's counts too, `any`.
    pub approve_in_browser: bool,
    /// `--writer NAME` (K.4 item 6 as amended; the administrator's decision D146; slice WS-MV8):
    /// the one writer every workspace a Claude Code session opens is — `Claude Code NAME` in the
    /// conflict check, whichever session passed its `client` —, so that the user's later sessions
    /// replace their earlier sessions' code unasked and D145's grant is the name's; `None` — the
    /// default, the word [`PER_SESSION`] or an empty value — keeps D144's writer per session. The
    /// plugin's `writer` option, `ClaudeMCP` by default ([`DEFAULT_WRITER`]).
    pub writer: Option<String>,
}

/// The plugin's default writer name (the administrator's decision D146: "an overridable setting
/// with a default name "e.g. just ClaudeMCP""; slice WS-MV8).
pub const DEFAULT_WRITER: &str = "ClaudeMCP";

/// The longest writer name `--writer` takes, in bytes (slice WS-MV8).
pub const WRITER_LIMIT: usize = 64;

/// The word `--writer` takes for a writer per Claude Code session (D144) instead of a name (the
/// review of slice WS-MV8, m1): Claude Code may resolve a plugin option the user cleared to its
/// default, so the plugin's settings need a word to say it; never a name.
pub const PER_SESSION: &str = "session";

impl NoticeOptions {
    /// `--watch`'s value: `on` or `off` (also `true`/`false`, as a plugin option may hand it); a
    /// placeholder Claude Code left unexpanded (`${user_config.watch}`, a plugin installed before
    /// the option) or an empty value is off, so that the server starts all the same.
    pub fn parse_watch(text: &str) -> Result<bool, String> {
        switch(text).ok_or_else(|| {
            // ADR-035 K.4.
            format!("`--watch {text}`: the watch task is on or off")
        })
    }

    /// `--approval`'s value: `call` or `task`.
    pub fn parse_approval(text: &str) -> Result<bool, String> {
        match text {
            "call" => Ok(false),
            "task" => Ok(true),
            other => Err(format!(
                // ADR-035 K.4.
                "`--approval {other}`: the user's approval is asked on the call or as a task"
            )),
        }
    }

    /// `--approve-in`'s value: `any` or `browser` (D142; slice WS-MV3b).
    pub fn parse_approve_in(text: &str) -> Result<bool, String> {
        match text {
            "any" => Ok(false),
            "browser" => Ok(true),
            other => Err(format!(
                // ADR-035 K.4.
                "`--approve-in {other}`: the user's approval is taken from the dialog or the browser page (any), or from the browser page alone (browser)"
            )),
        }
    }

    /// `--writer`'s value (the administrator's decision D146; slice WS-MV8): the name, visible
    /// ASCII — letters, digits and punctuation, no space —, at most [`WRITER_LIMIT`] bytes, and not
    /// in a Claude Code session id's shape (a UUID, which would name that session's writer); the
    /// word [`PER_SESSION`] and an empty value are `None`, D144's writer per session (the review's
    /// m1: Claude Code may hand a cleared option's default, so the word says it); a placeholder
    /// Claude Code left unexpanded (`${user_config.writer}`, a plugin installed before the option)
    /// is the plugin's default, [`DEFAULT_WRITER`], as `--browser`'s placeholder is off. Anything
    /// else is refused, so that the server does not start under a name the user did not mean.
    pub fn parse_writer(text: &str) -> Result<Option<String>, String> {
        if text.is_empty() || text == PER_SESSION {
            return Ok(None);
        }
        if text.starts_with("${") {
            return Ok(Some(DEFAULT_WRITER.to_string()));
        }
        if text.len() > WRITER_LIMIT || !text.bytes().all(|b| (33..=126).contains(&b)) {
            return Err(format!(
                // ADR-035 K.4.
                "`--writer {text:?}`: a writer name is visible ASCII — letters, digits and punctuation, no space — of at most {WRITER_LIMIT} bytes, or `{PER_SESSION}` for a writer per Claude Code session"
            ));
        }
        if is_session_id(text) {
            return Err(format!(
                // ADR-035 K.4.
                "`--writer {text}`: a name in a Claude Code session id's shape would be that session's writer: choose another name"
            ));
        }
        Ok(Some(text.to_string()))
    }

    /// The host pairs the endpoint reads (`McpEndpoint >> host:`); `writer` only where a name is
    /// set (slice WS-MV8).
    pub fn host_pairs(&self) -> Vec<(&'static str, String)> {
        let mut pairs = vec![
            ("watch", if self.watch { "on" } else { "off" }.to_string()),
            (
                "approval",
                if self.approval_task { "task" } else { "call" }.to_string(),
            ),
            (
                "approveIn",
                if self.approve_in_browser {
                    "browser"
                } else {
                    "any"
                }
                .to_string(),
            ),
        ];
        if let Some(writer) = &self.writer {
            pairs.push(("writer", writer.clone()));
        }
        pairs
    }
}

/// Whether `text` has a Claude Code session id's shape, a UUID: hexadecimal digits in groups of 8,
/// 4, 4, 4 and 12 between hyphens (`McpEndpoint class >> isSessionId:`).
fn is_session_id(text: &str) -> bool {
    text.len() == 36
        && text.bytes().enumerate().all(|(i, b)| {
            if matches!(i, 8 | 13 | 18 | 23) {
                b == b'-'
            } else {
                b.is_ascii_hexdigit()
            }
        })
}

/// A switch's value as a plugin option hands it (ADR-035's notes of slice WS-MV3, departure 9):
/// `on` or `true`, `off`, `false` or empty, and a placeholder Claude Code left unexpanded (`${…}`,
/// a plugin installed before its option) off; anything else `None`.
fn switch(text: &str) -> Option<bool> {
    match text {
        "on" | "true" => Some(true),
        "off" | "false" | "" => Some(false),
        placeholder if placeholder.starts_with("${") => Some(false),
        _ => None,
    }
}

/// `--browser`'s value (slice WS-CC3), read as `--watch`'s: `on` or `off`, `true` or `false`, and
/// a placeholder left unexpanded (`${user_config.browser}`, a plugin installed before the option)
/// or an empty value off, so that the server starts all the same.
pub fn parse_browser(text: &str) -> Result<bool, String> {
    switch(text).ok_or_else(|| {
        format!(
            "`--browser {text}`: the browser tools are on (served on a free port, the browser opened on them) or off"
        )
    })
}

/// The endpoint's tools (ADR-035 D.5): every tool, or the read-only profile.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ToolProfile {
    /// Every tool of the table (the default).
    #[default]
    All,
    /// The read-only profile: browsing, the transcript, `image_info`, the diagnostics and
    /// `checkpoint` (it writes the change journal, not code; slice WS-RJ1).
    Read,
}

impl ToolProfile {
    /// The profile `--mcp-tools` names.
    pub fn parse(text: &str) -> Result<ToolProfile, String> {
        match text {
            "all" => Ok(ToolProfile::All),
            "read" => Ok(ToolProfile::Read),
            other => Err(format!(
                "`--mcp-tools {other}`: the profiles are all and read"
            )),
        }
    }

    /// The profile as `McpEndpoint >> profile:` takes it, a Symbol literal.
    pub fn literal(self) -> &'static str {
        match self {
            ToolProfile::All => "#all",
            ToolProfile::Read => "#read",
        }
    }
}

/// Which MCP token's file `manytalk mcp header` reads (D.3).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HeaderSource {
    /// `--token-file FILE`.
    File(PathBuf),
    /// `--port N`: the default file of the server on port N.
    Port(u16),
}

/// The directory of the MCP tokens' default files, under the user's home and outside every
/// project (D.3: Claude Code reads files under its working directory without asking).
pub fn tokens_dir() -> Option<PathBuf> {
    std::env::home_dir().map(|home| home.join(".manytalk").join("tokens"))
}

/// The default file of the MCP token of the server on `port`:
/// `~/.manytalk/tokens/<port>.mcp.token`.
pub fn default_mcp_token_file(port: u16) -> Option<PathBuf> {
    tokens_dir().map(|dir| dir.join(format!("{port}.mcp.token")))
}

/// Whether `text` is a token as the server makes them: 32 hex digits (16 bytes of
/// operating-system entropy, D.3).
pub(crate) fn is_token(text: &str) -> bool {
    text.len() == 32 && text.bytes().all(|b| b.is_ascii_hexdigit())
}

/// `manytalk mcp header` (D.3): prints `{"Authorization": "Bearer <token>"}` from the MCP token's
/// file, exit 0; a file that cannot be read or holds no token is a message on standard error that
/// names the file, never a token, exit 1. Since slice WS-K53 it sweeps the default token directory
/// first, quietly ([`crate::token_holders`]): a file whose server ended without its stop — killed,
/// crashed — is removed, and when it is the file asked for, refused so, exit 1, rather than a
/// header no server accepts printed.
pub fn header(source: &HeaderSource) -> ExitCode {
    let path = match source {
        HeaderSource::File(path) => path.clone(),
        HeaderSource::Port(port) => match default_mcp_token_file(*port) {
            Some(path) => path,
            None => {
                errln!("manytalk mcp header: no home directory to find the MCP token's file in");
                return ExitCode::from(1);
            }
        },
    };
    if let Some(dir) = crate::token_holders::records_dir() {
        let swept = crate::token_holders::sweep(&dir);
        if let Some((_, pid)) = swept
            .removed
            .iter()
            .find(|(removed, _)| same_path(removed, &path))
        {
            let server = match source {
                HeaderSource::Port(port) => format!("the manytalk serve --mcp on port {port}"),
                HeaderSource::File(_) => "the manytalk serve --mcp".to_string(),
            };
            errln!(
                "manytalk mcp header: {server}{} that wrote {} ended without its stop (killed or crashed), so its token opens nothing; the file is removed: start the server again",
                pid.map_or_else(String::new, |pid| format!(" (process {pid})")),
                path.display()
            );
            return ExitCode::from(1);
        }
    }
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) => {
            errln!(
                "manytalk mcp header: cannot read the MCP token's file {}: {error} (is manytalk serve --mcp running?)",
                path.display()
            );
            return ExitCode::from(1);
        }
    };
    let token = text.lines().next().unwrap_or("").trim();
    if !is_token(token) {
        errln!(
            "manytalk mcp header: {} holds no MCP token (manytalk serve --mcp writes one line of 32 hex digits)",
            path.display()
        );
        return ExitCode::from(1);
    }
    outln!("{{\"Authorization\": \"Bearer {token}\"}}");
    ExitCode::SUCCESS
}

/// The body's phases, as [`HostProgress`] reports them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Phase {
    /// Before the build.
    Starting = 0,
    /// Building the image from both roots.
    Building = 1,
    /// Loading the image and starting the endpoint.
    Loading = 2,
    /// Serving: the host loop's slices run.
    Serving = 3,
    /// The channel's input ended; the image stops.
    Stopping = 4,
    /// The body returned.
    Stopped = 5,
}

impl Phase {
    fn of(value: u8) -> Phase {
        match value {
            1 => Phase::Building,
            2 => Phase::Loading,
            3 => Phase::Serving,
            4 => Phase::Stopping,
            5 => Phase::Stopped,
            _ => Phase::Starting,
        }
    }
}

/// The body's progress, which its host loop updates at every slice's end (ADR-035 J.6, J.9): what
/// a watchdog reads to tell a long evaluation — whose slices still end — from a hang below the
/// interpreter, whose slices stop ending; a build or a load is a phase of its own, which no slice
/// deadline applies to. Shared between the host loop and a reader on another thread.
#[derive(Debug)]
pub struct HostProgress {
    origin: Instant,
    phase: AtomicU8,
    slices: AtomicU64,
    last_slice_micros: AtomicU64,
    collections: AtomicU64,
    /// The heap whose safepoint round — a collection's — the reading reports open (slice WS-RJ2:
    /// the host loop's thread holds the heap through a collection, so another thread reads the
    /// shared heap's handshake instead, `mt_heap::SharedHeap::in_progress`).
    heap: std::sync::Mutex<Option<Arc<mt_heap::SharedHeap>>>,
    /// The unit the change journal recovered to at the body's start, `u64::MAX` for none (slice
    /// WS-RJ2: what a supervised child's `ready` line names).
    recovered: AtomicU64,
    /// Why the body ended, where it could not go on: the error that its standard error has.
    failure: std::sync::Mutex<Option<String>>,
}

/// One reading of [`HostProgress`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProgressReading {
    /// The body's phase.
    pub phase: Phase,
    /// How many slices of the executor ended.
    pub slices: u64,
    /// How long ago the last slice ended, `None` before the first.
    pub since_last_slice: Option<Duration>,
    /// The heap's collections when the last slice ended.
    pub collections: u64,
    /// Whether a safepoint round of the heap — a collection's — is open now (slice WS-RJ2).
    pub round_open: bool,
}

impl Default for HostProgress {
    fn default() -> Self {
        HostProgress {
            origin: Instant::now(),
            phase: AtomicU8::new(Phase::Starting as u8),
            slices: AtomicU64::new(0),
            last_slice_micros: AtomicU64::new(0),
            collections: AtomicU64::new(0),
            heap: std::sync::Mutex::new(None),
            recovered: AtomicU64::new(u64::MAX),
            failure: std::sync::Mutex::default(),
        }
    }
}

impl HostProgress {
    /// The body ends with this error: a supervised child's parent tells its client.
    pub fn fail(&self, message: &str) {
        *self
            .failure
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(message.to_string());
    }

    /// The error that the body ended with.
    pub fn failure(&self) -> Option<String> {
        self.failure
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    /// The progress now.
    pub fn reading(&self) -> ProgressReading {
        let slices = self.slices.load(Ordering::Acquire);
        let at = Duration::from_micros(self.last_slice_micros.load(Ordering::Acquire));
        ProgressReading {
            phase: Phase::of(self.phase.load(Ordering::Acquire)),
            slices,
            since_last_slice: (slices > 0).then(|| self.origin.elapsed().saturating_sub(at)),
            collections: self.collections.load(Ordering::Acquire),
            round_open: self
                .heap
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .as_ref()
                .is_some_and(|heap| heap.in_progress()),
        }
    }

    /// The heap's collections now, read from the shared heap (slice WS-RJ2: the reporter's
    /// collections' latch), or the last slice's count before the heap is watched.
    pub fn collections_now(&self) -> u64 {
        self.heap
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .as_ref()
            .map_or_else(
                || self.collections.load(Ordering::Acquire),
                |heap| heap.collections(),
            )
    }

    /// The unit the change journal recovered to at the start, if it recovered (slice WS-RJ2).
    pub fn recovered_unit(&self) -> Option<u64> {
        let unit = self.recovered.load(Ordering::Acquire);
        (unit != u64::MAX).then_some(unit)
    }

    /// Notes the unit the journal recovered to (slice WS-RJ2).
    pub(crate) fn recovered_to(&self, unit: Option<u64>) {
        self.recovered
            .store(unit.unwrap_or(u64::MAX), Ordering::Release);
    }

    /// Reads the safepoint rounds of `heap` from now on (slice WS-RJ2).
    pub(crate) fn watch_heap(&self, heap: &Arc<mt_heap::SharedHeap>) {
        *self
            .heap
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(Arc::clone(heap));
    }

    pub(crate) fn enter(&self, phase: Phase) {
        self.phase.store(phase as u8, Ordering::Release);
    }

    pub(crate) fn slice_ended(&self, collections: u64) {
        let micros = u64::try_from(self.origin.elapsed().as_micros()).unwrap_or(u64::MAX);
        self.last_slice_micros.store(micros, Ordering::Release);
        self.collections.store(collections, Ordering::Release);
        self.slices.fetch_add(1, Ordering::AcqRel);
    }
}

/// What the body serves: the image, the grant and the host's words for `image_info`.
#[derive(Clone, Debug)]
pub struct Body {
    /// The project to build and serve, or `None` for the kernel image.
    pub project: Option<ResolvedProject>,
    /// `--image`, without a project.
    pub image: Option<PathBuf>,
    /// The note `image_info` carries when `--project` named a directory without `project.st`.
    pub note: Option<String>,
    /// `--web-port`; since slice WS-MC5, after the first image, the port its browser tools bound,
    /// which every later image binds again (the start line's `pagePort` for a restarted child).
    pub web_port: Option<u16>,
    /// The page's token, the front's and held across every restart (the start line's
    /// `pageToken`; slice WS-MC5), so that a tab opened before reconnects to the next image by
    /// itself; `None` for one the image draws.
    pub page_token: Option<String>,
    /// `--token-file`.
    pub token_file: Option<PathBuf>,
    /// `--open` for this image (slice WS-CC3).
    pub open: OpenBrowser,
    /// Whether `web_port` is a port the host kept — an earlier child's (`pagePort`) or, after
    /// the first image, this child's own —, which may give way to a free one when another process
    /// took it; an explicit `--web-port` at the first start never does, and fails as it always
    /// did (slice WS-MC5's review, S1).
    pub port_kept: bool,
    /// Where the child tells its parent the port and the token the page is served under, after
    /// every bind (`{"page": …}`; slice WS-MC5's review, S2), so that a later child serves the
    /// page where the tab is.
    pub page: crate::supervisor::PageLine,
    /// `--mcp-tools` (D.5).
    pub tools: ToolProfile,
    /// `--watch`, `--approval`, `--approve-in` and `--writer` (K.4 items 5 and 6; D142, D146).
    pub notices: NoticeOptions,
    /// The process that writes the project, in words, when this one serves it read-only
    /// (ADR-035 K.7, K6 (b); slice WS-MV5): no journal is kept, the image is built and loaded
    /// from a file of its own ([`crate::project::readonly_image`]), every write into the sources
    /// root is refused, and `image_info`, the page and every refusal of a write say so.
    pub read_only: Option<String>,
    /// The supervisor's word on the floor while the body serves (ADR-035 K.7; slice WS-MV10): a
    /// read-only body that is told it writes opens the project's journal, then the host's floor;
    /// one told of a new writer names it.
    pub floor: crate::takeover::FloorFeed,
    /// The supervisor's word on the client's requests the image owes an answer (ADR-032 E.10;
    /// slice WS-K92): handed to the scheduler between two slices, the idle trigger's "request in
    /// progress". None owed without a supervisor.
    pub requests: Arc<std::sync::atomic::AtomicUsize>,
    /// The runtime flags.
    pub runtime: RuntimeOptions,
    /// Under a supervisor, after a restart: why the image restarted, the host's word `restarted`
    /// for `image_info`, which the endpoint also names when a workspace's handle is unknown
    /// (ADR-035 J.6; slice WS-RJ2).
    pub restarted: Option<String>,
}

/// What `--open` does for one image (slice WS-CC3): the browser opens once per command, on the
/// first image's browser tools — never again for a supervised child restarted after a crash or a
/// hang, nor for the image a `rewind_image` restarts (J.7), whose URL is new all the same.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum OpenBrowser {
    /// No `--open`.
    #[default]
    Never,
    /// Open the default browser once this image's browser tools serve.
    Now,
    /// `--open` was given and an earlier image had the browser opened: this one opens nothing,
    /// and without `--token-file` its new URL is in no file, which standard error says.
    Opened,
}

impl OpenBrowser {
    /// The value for a supervised child: [`OpenBrowser::Now`] for the first child alone, which
    /// a start line naming no restart marks; [`OpenBrowser::Opened`] for a restarted one.
    pub fn for_child(open: bool, restarted: bool) -> OpenBrowser {
        match (open, restarted) {
            (false, _) => OpenBrowser::Never,
            (true, false) => OpenBrowser::Now,
            (true, true) => OpenBrowser::Opened,
        }
    }

    /// The value for the image after this one in the same child (a `rewind_image`'s restart).
    pub fn after(self) -> OpenBrowser {
        match self {
            OpenBrowser::Never => OpenBrowser::Never,
            OpenBrowser::Now | OpenBrowser::Opened => OpenBrowser::Opened,
        }
    }
}

/// The termination flag `SIGINT` and `SIGTERM` set (D127), and `SIGHUP` (slice WS-K38).
static TERMINATION: AtomicBool = AtomicBool::new(false);

/// How much text standard error holds for its writer thread before it drops what comes (the
/// review's m2; [`crate::output::divert_stderr`]).
const STDERR_LIMIT: usize = 1 << 20;

/// Runs the command: the front.
pub fn run(args: &McpArgs) -> ExitCode {
    // The review's m2: the interpreter never waits on standard error, a client that does not read
    // it drops text, and one that closed it ends nothing.
    let stderr = crate::output::divert_stderr(STDERR_LIMIT);
    let code = run_diverted(args);
    let _ = stderr.close(Duration::from_millis(200));
    code
}

fn run_diverted(args: &McpArgs) -> ExitCode {
    // ADR-035 J.6 (slice WS-RJ2): a supervised child runs the body alone, over its parent's pipe.
    // It comes first: the files the front checks below are its parent's — `--trace-file` above
    // all, which the parent has opened and writes while the child starts, so that the child's
    // reading of it could meet a line half written and refuse it (WS-MV3b's finding) — and the
    // parent checked them before it started the child.
    if crate::supervisor::child_role() == Some(crate::supervisor::Role::Mcp) {
        return child(args);
    }
    // Slice WS-K53: the token files of servers that ended without their stop go first, so that a
    // dead one at this start's own path is gone before it is checked.
    if args.web_port.is_some() && !args.list_tools {
        crate::token_holders::sweep_at_start("mcp");
    }
    // The review's n4: a file the command would replace is one it wrote, or an empty one.
    for (path, flag, kind) in [
        (&args.token_file, "--token-file", Written::TokenFile),
        (&args.trace_file, "--trace-file", Written::Trace),
    ] {
        if let Some(path) = path
            && let Err(message) = replaceable(path, flag, kind)
        {
            errln!("manytalk mcp: {message}");
            return ExitCode::from(2);
        }
    }
    if args.list_tools {
        return match list_tools(args) {
            Ok(code) => code,
            Err(message) => {
                errln!("manytalk mcp: {message}");
                ExitCode::from(1)
            }
        };
    }
    match front(args) {
        Ok(code) => code,
        Err(message) => {
            errln!("manytalk mcp: {message}");
            ExitCode::from(1)
        }
    }
}

/// What a file the command writes holds, by which an old one is known as the command's own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Written {
    /// `--token-file`: one line, `http://127.0.0.1:<port>/?token=<hex digits>`.
    TokenFile,
    /// `--trace-file`: lines of milliseconds, `<` or `>` and a message.
    Trace,
    /// `serve --mcp`'s `--mcp-token-file`: one line, the MCP token (slice WS-MC3).
    McpToken,
}

/// Whether `text`, a file's first bytes, is what the command writes as `kind`.
pub(crate) fn is_written_as(text: &[u8], kind: Written) -> bool {
    let Ok(text) = std::str::from_utf8(text) else {
        return false;
    };
    let first = text.lines().next().unwrap_or("");
    match kind {
        Written::TokenFile => first
            .strip_prefix("http://127.0.0.1:")
            .and_then(|rest| rest.split_once("/?token="))
            .is_some_and(|(port, token)| {
                !port.is_empty()
                    && port.bytes().all(|b| b.is_ascii_digit())
                    && !token.is_empty()
                    && token.bytes().all(|b| b.is_ascii_hexdigit())
            }),
        Written::Trace => first.split_once(' ').is_some_and(|(millis, rest)| {
            !millis.is_empty()
                && millis.bytes().all(|b| b.is_ascii_digit())
                && (rest.starts_with("< ") || rest.starts_with("> "))
        }),
        Written::McpToken => is_token(first.trim_end()),
    }
}

/// Whether the command may replace what is at `path` for `flag` (the review's n4): nothing, an
/// empty regular file, or a regular file the command wrote as `kind` — never a link, a
/// directory or another file, which is a usage error.
pub(crate) fn replaceable(path: &Path, flag: &str, kind: Written) -> Result<(), String> {
    let meta = match std::fs::symlink_metadata(path) {
        Ok(meta) => meta,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(format!("cannot use {flag} {}: {error}", path.display())),
    };
    if !meta.file_type().is_file() {
        return Err(format!(
            "{flag} {} is not a regular file; refused (name a file the command may write)",
            path.display()
        ));
    }
    if meta.len() == 0 {
        return Ok(());
    }
    let mut head = vec![0u8; 512];
    let read = File::open(path)
        .and_then(|mut file| file.read(&mut head))
        .map_err(|error| format!("cannot read {flag} {}: {error}", path.display()))?;
    head.truncate(read);
    if is_written_as(&head, kind) {
        Ok(())
    } else {
        Err(format!(
            "{flag} {} holds a file manytalk did not write; refused (remove it, or name another)",
            path.display()
        ))
    }
}

/// The project `--project` names, when its directory holds a `project.st`; else the note that
/// the kernel image is served (C.3: the command never fails for want of a project).
fn resolve_project(
    args: &ProjectArgs,
) -> Result<(Option<ResolvedProject>, Option<String>), String> {
    let Some(dir) = &args.project else {
        return Ok((None, None));
    };
    if !dir.join(mt_syntax::tonel::PROJECT_FILE).is_file() {
        let note = format!(
            "{} has no {}: this is the kernel image, with no write grant and no project lock",
            dir.display(),
            mt_syntax::tonel::PROJECT_FILE
        );
        return Ok((None, Some(note)));
    }
    Ok((crate::project::resolve(args)?, None))
}

fn front(args: &McpArgs) -> Result<ExitCode, String> {
    // D127: SIGINT and SIGTERM, and since slice WS-K38 SIGHUP unless it is ignored (D139: `nohup`
    // keeps it ignored), end the channel's input instead of the process — and since slice WS-MC4 a
    // Windows console's Ctrl-C, Ctrl-Break and closed window (D139), where Claude Code closes
    // standard input — caught first, so that a signal during the start is a stop too (the
    // review's m4).
    if !mt_platform::on_termination(&TERMINATION) {
        errln!(
            "manytalk mcp: cannot catch {}; {} the process at once",
            crate::output::TERMINATIONS,
            if cfg!(windows) { "it ends" } else { "they end" }
        );
    }
    let (project, note) = resolve_project(&args.project)?;
    if let Some(note) = &note {
        errln!("manytalk mcp: {note}");
    }
    // ADR-035 K.7, K6 (b) (slice WS-MV5): C.3's lock is a marker that refuses no start — the
    // process that takes it writes the project; one that finds it held serves the project
    // read-only, naming the writer, and keeps no journal.
    let (lock, read_only) = match &project {
        Some(project) => {
            match ProjectLock::take_or_mark(&project.project.dir.join("build"), "mcp")? {
                Floor::Writer(lock) => {
                    lock.describe(STDIO_WRITER);
                    (Some(lock), None)
                }
                Floor::ReadOnly(writer) => {
                    errln!(
                        "manytalk mcp: {writer} writes this project; this process serves it read-only: it browses, evaluates and tests, and refuses every write"
                    );
                    (None, Some(writer))
                }
            }
        }
        None => (None, None),
    };
    if let Some(project) = project.as_ref().filter(|_| lock.is_some()) {
        for removed in remove_leftover_temporaries(&project.project.sources_root()) {
            errln!(
                "manytalk mcp: removed {}, a temporary file an interrupted write left",
                removed.display()
            );
        }
        remove_readonly_leftovers(&project.project.dir.join("build"), "mcp");
    }
    let trace = match &args.trace_file {
        Some(path) => Some(crate::channel::Trace::into(create_private_file(
            path,
            "--trace-file",
        )?)),
        None => None,
    };
    // ADR-035 K.7 (slice WS-MV10): a read-only front watches the marker, to take writing over
    // when the writer ends.
    let floor = project
        .as_ref()
        .zip(read_only.as_ref())
        .map(|(project, words)| {
            crate::takeover::FloorWatch::new(
                project.project.dir.join("build"),
                project.project.sources_root(),
                "mcp",
                words.clone(),
                STDIO_WRITER.to_string(),
            )
        });
    // ADR-035 J.6 (slice WS-RJ2): the front is the supervisor's parent; the body runs in a child
    // process of this binary (`child`), restarted when it crashes or hangs. The lock stays this
    // process's across every restart, and so does one it takes over (slice WS-MV10).
    let code = crate::supervisor::mcp(crate::supervisor::McpParent {
        termination: &TERMINATION,
        trace,
        build: project
            .as_ref()
            .map(|project| project.project.dir.join("build")),
        // The batch's seam with WS-MV5, fail-safe: the child writes only when this line says so
        // (`crate::supervisor::floor_fields`, `read_only_word`); since slice WS-MC5 the page's
        // token, drawn once here, so that every image serves the browser tools under it.
        start: crate::supervisor::floor_fields(read_only.as_deref())
            .into_iter()
            .chain(page_token_field(args.web_port)?)
            .collect(),
        floor,
    });
    if let Some(lock) = lock {
        lock.release();
    }
    Ok(code)
}

/// A supervised child's run (ADR-035 J.6; slice WS-RJ2): the body over the channel its parent's
/// pipe feeds, with neither the lock nor the signals, which are the parent's; the start line says
/// whether it writes — explicitly, else it serves read-only (the batch's seam with WS-MV5) — and
/// why the image restarted, if it did.
fn child(args: &McpArgs) -> ExitCode {
    crate::supervisor::mcp_child(|start| {
        let (project, note) = resolve_project(&args.project)?;
        // Fail-safe: read-only unless the start line says, explicitly, that this child writes
        // (the parent holds the marker; WS-MV5's K6 (b)).
        let read_only = project
            .as_ref()
            .and_then(|_| crate::supervisor::read_only_word(start));
        Ok(Body {
            project,
            image: args.image.clone(),
            note,
            // Slice WS-MC5: the port an earlier child's browser tools bound, and the page's token
            // the front drew, so that an open tab reconnects to this image.
            web_port: args
                .web_port
                .map(|port| crate::supervisor::page_port(start).unwrap_or(port)),
            page_token: crate::supervisor::page_token(start),
            port_kept: crate::supervisor::page_port(start).is_some(),
            page: crate::supervisor::PageLine::default(),
            token_file: args.token_file.clone(),
            // Slice WS-CC3: the browser opens for the first child alone; a restarted child's
            // start line names why it restarted.
            open: OpenBrowser::for_child(
                args.open,
                crate::supervisor::restarted_word(start).is_some(),
            ),
            tools: args.tools,
            notices: args.notices.clone(),
            read_only,
            floor: crate::takeover::FloorFeed::default(),
            requests: Arc::default(),
            runtime: args.runtime.clone(),
            restarted: crate::supervisor::restarted_word(start),
        })
    })
}

/// Who writes a project (ADR-035 K.7, K6 (b); slice WS-MV5): this process, holding C.3's lock,
/// or another process, which holds it — this one then serves the project read-only.
#[derive(Debug)]
pub enum Floor {
    /// This process took the lock: it writes the project.
    Writer(ProjectLock),
    /// Another process holds the lock: its pid and what it is, in words.
    ReadOnly(String),
}

/// The project's lock (C.3): `<dir>/build/mcp.lock`, locked by the operating system for this
/// process's life (`File::try_lock`: `flock` on POSIX) and holding its pid, and a lock whose holder
/// is gone — exited, crashed or killed: the system releases its lock — is taken over. Since slice
/// WS-MV5 (ADR-035 K.7, K6 (b); the administrator's decisions D139 and D140) it is a marker that
/// refuses no start: a second process for the project serves it read-only, naming the holder
/// ([`ProjectLock::take_or_mark`], [`Floor`]), and when the holder ends a read-only process takes
/// it over (slice WS-MV10, [`crate::takeover`]), else the next start writes.
/// On Windows, whose `LockFileEx` keeps every other open of a locked file from reading it, the
/// system's lock is held on `mcp.held` beside it (`HELD_FILE`) and `mcp.lock` holds the pid
/// unlocked, readable while the lock holds (slice WS-K35); only the holder writes it, through a
/// handle it closes at once, so that a reader that lets no writer share the file (.NET's
/// `File.ReadAllText`) reads it too (the slice review's m1). Every `manytalk serve --project` takes the same lock (slice WS-MC3b with
/// `--mcp`; since slice WS-MV5 a browser-only one too, the marker D140's K6 (b) re-instates).
#[derive(Debug)]
pub struct ProjectLock {
    /// The file the system's lock is held on: `mcp.lock` on POSIX, `mcp.held` on Windows.
    file: File,
    /// `mcp.lock`, which holds the pid.
    path: PathBuf,
    /// The command that holds it, `mcp` or `serve`, which its notes name.
    command: &'static str,
}

impl ProjectLock {
    /// Takes the lock of the project whose build directory is `build` for `command` — the
    /// writer's floor —, or, when another process holds it, answers the read-only floor naming that
    /// process (ADR-035 K6 (b); slice WS-MV5): its pid from `mcp.lock` and what it is from
    /// `mcp.writer` ([`describe`](Self::describe)). No start is refused for the lock.
    pub fn take_or_mark(build: &Path, command: &'static str) -> Result<Floor, String> {
        match Self::take(build, command) {
            Ok(lock) => Ok(Floor::Writer(lock)),
            Err(Taken::Held(holder)) => Ok(Floor::ReadOnly(holder)),
            Err(Taken::Failed(message)) => Err(message),
        }
    }

    /// Says what the holder is and how to reach it, in `mcp.writer` beside the lock, for a second
    /// process to name (ADR-035 K6 (b); slice WS-MV5): `manytalk mcp` over stdio, `manytalk serve`
    /// on its port. Written by the holder alone; a failure costs only the words.
    pub fn describe(&self, text: &str) {
        if let Some(build) = self.path.parent() {
            describe_writer(build, text);
        }
    }

    /// Takes the lock of the project whose build directory is `build` (created when missing) for
    /// `command` (`mcp` or `serve`), whose notes on standard error it names; when another process
    /// holds it, [`Taken::Held`] names that process.
    fn take(build: &Path, command: &'static str) -> Result<ProjectLock, Taken> {
        std::fs::create_dir_all(build).map_err(|error| {
            Taken::Failed(format!("cannot create {}: {error}", build.display()))
        })?;
        let path = build.join(LOCK_FILE);
        let open = |at: &Path| {
            File::options()
                .read(true)
                .write(true)
                .create(true)
                .truncate(false)
                .open(at)
                .map_err(|error| {
                    format!("cannot open the project's lock {}: {error}", at.display())
                })
        };
        #[cfg(windows)]
        let held = build.join(HELD_FILE);
        #[cfg(not(windows))]
        let held = path.clone();
        #[cfg_attr(windows, allow(unused_mut))]
        let mut file = open(&held).map_err(Taken::Failed)?;
        match file.try_lock() {
            Ok(()) => {}
            Err(std::fs::TryLockError::WouldBlock) => {
                let holder = std::fs::read_to_string(&path)
                    .ok()
                    .and_then(|text| text.trim().parse::<u32>().ok())
                    .map_or_else(
                        || "another process".to_string(),
                        |pid| format!("process {pid}"),
                    );
                let what = std::fs::read_to_string(build.join(WRITER_FILE))
                    .ok()
                    .map(|text| text.trim().to_string())
                    .filter(|text| !text.is_empty() && !text.contains(['\n', '\r']))
                    .unwrap_or_else(|| "another manytalk serving this project".to_string());
                return Err(Taken::Held(format!("{holder} — {what}")));
            }
            Err(std::fs::TryLockError::Error(error)) => {
                return Err(Taken::Failed(format!(
                    "cannot lock the project's lock {}: {error}",
                    held.display()
                )));
            }
        }
        // The pid's file: the locked file on POSIX; on Windows `mcp.lock`, opened once the lock on
        // `mcp.held` is this process's, so that no other start writes it, and closed at the end of
        // this block (the review's m1).
        {
            #[cfg(windows)]
            let mut pid_file = open(&path).map_err(Taken::Failed)?;
            #[cfg(windows)]
            let pid_file = &mut pid_file;
            #[cfg(not(windows))]
            let pid_file = &mut file;
            let mut previous = String::new();
            let _ = pid_file.read_to_string(&mut previous);
            if let Ok(pid) = previous.trim().parse::<u32>()
                && pid != std::process::id()
            {
                errln!(
                    "manytalk {command}: took over the project's lock {}, which process {pid} left (it is gone)",
                    path.display()
                );
            }
            pid_file
                .set_len(0)
                .and_then(|()| pid_file.seek(SeekFrom::Start(0)).map(|_| ()))
                .and_then(|()| writeln!(pid_file, "{}", std::process::id()))
                .and_then(|()| pid_file.flush())
                .map_err(|error| {
                    Taken::Failed(format!(
                        "cannot write the project's lock {}: {error}",
                        path.display()
                    ))
                })?;
        }
        // What the holder is, said once it is known (describe); a previous holder's words go.
        describe_writer(build, "");
        Ok(ProjectLock {
            file,
            path,
            command,
        })
    }

    /// The lock file's path.
    #[cfg(test)]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Releases the lock: its pid cleared, so the next start finds it free and names no holder,
    /// and the system's lock given up. The files stay: removing one while another start opens it
    /// could leave two holders of two files.
    pub fn release(self) {
        // On Windows `mcp.lock` is opened again to be cleared (the review's m1), before the lock
        // on `mcp.held` is given up; on POSIX it is the locked file.
        #[cfg(windows)]
        let cleared = File::options()
            .write(true)
            .open(&self.path)
            .and_then(|file| file.set_len(0));
        #[cfg(not(windows))]
        let cleared = self.file.set_len(0);
        if let Err(error) = cleared {
            errln!(
                "manytalk {}: cannot clear the project's lock {}: {error}",
                self.command,
                self.path.display()
            );
        }
        if let Some(build) = self.path.parent() {
            describe_writer(build, "");
        }
        let _ = self.file.unlock();
    }
}

/// Why the lock was not taken.
#[derive(Debug)]
enum Taken {
    /// Another process holds it: who, in words.
    Held(String),
    /// The lock could not be opened, locked or written.
    Failed(String),
}

/// Writes `text` — what the holder of the project's lock is, empty when none — to `mcp.writer`
/// under the build directory `build` (slice WS-MV5); a failure costs only the words.
pub(crate) fn describe_writer(build: &Path, text: &str) {
    let _ = std::fs::write(
        build.join(WRITER_FILE),
        if text.is_empty() {
            String::new()
        } else {
            format!("{text}\n")
        },
    );
}

/// The pid a temporary file of an interrupted write names, when `name` is one:
/// `.<name>.writing-<pid>-<n>` (`fileWrite`'s temporaries, `mt_net`; the build's,
/// `crate::build::write_atomically`).
fn temporary_pid(name: &str) -> Option<u32> {
    let rest = name.strip_prefix('.')?;
    let (_, tail) = rest.rsplit_once(".writing-")?;
    let (pid, serial) = tail.split_once('-')?;
    (!serial.is_empty() && serial.bytes().all(|b| b.is_ascii_digit()))
        .then(|| pid.parse().ok())
        .flatten()
}

/// Whether the process `pid` is gone, read without a foreign call: `/proc/<pid>` on Linux; `ps -p`
/// on macOS; `tasklist` on Windows. `None` when it cannot be told — a reading that fails, is
/// denied or says something else than "none" (the review's m3) —, which the caller takes for
/// alive: a temporary file is removed only when its writer is surely gone.
pub(crate) fn process_is_gone(pid: u32) -> Option<bool> {
    if pid == std::process::id() {
        return Some(false);
    }
    if cfg!(target_os = "linux") {
        if !Path::new("/proc/self").exists() {
            return None;
        }
        return Some(!Path::new(&format!("/proc/{pid}")).exists());
    }
    if cfg!(windows) {
        let system_root = std::env::var_os("SystemRoot")
            .map_or_else(|| PathBuf::from(r"C:\Windows"), PathBuf::from);
        let output = std::process::Command::new(system_root.join(r"System32\tasklist.exe"))
            .args(["/FI", &format!("PID eq {pid}"), "/NH", "/FO", "CSV"])
            .stdin(std::process::Stdio::null())
            .output()
            .ok()?;
        let text = String::from_utf8_lossy(&output.stdout);
        // A row names the pid quoted; "no task" is a line without quotes (its words localised).
        return match (output.status.success(), output.stderr.is_empty()) {
            (true, _) if text.contains(&format!("\"{pid}\"")) => Some(false),
            (true, true) if !text.trim().is_empty() && !text.contains('"') => Some(true),
            _ => None,
        };
    }
    let output = std::process::Command::new("/bin/ps")
        .args(["-p", &pid.to_string(), "-o", "pid="])
        .stdin(std::process::Stdio::null())
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&output.stdout);
    // `ps -p` answers the pid with status 0, nothing with status 1; anything else is unknown.
    match output.status.code() {
        Some(0) if text.trim() == pid.to_string() => Some(false),
        Some(1) if text.trim().is_empty() && output.stderr.is_empty() => Some(true),
        _ => None,
    }
}

/// Removes the images read-only processes that are gone left in the build directory `build`
/// (ADR-035 K.7; slice WS-MV5: a killed one leaves its own), each named on standard error.
pub(crate) fn remove_readonly_leftovers(build: &Path, command: &str) {
    for removed in
        crate::project::remove_gone_readonly_images(build, |pid| process_is_gone(pid) == Some(true))
    {
        errln!(
            "manytalk {command}: removed {}, the image of a read-only process that is gone",
            removed.display()
        );
    }
}

/// Removes the temporary files an interrupted write left in the sources root and its package
/// directories (C.3): `.<name>.writing-<pid>-<n>` of a process that is gone. One of a live
/// process — another command's write in progress — stays, and so does one whose process cannot be
/// told. Answers the files removed.
pub(crate) fn remove_leftover_temporaries(root: &Path) -> Vec<PathBuf> {
    let mut removed = Vec::new();
    let mut dirs = vec![root.to_path_buf()];
    if let Ok(entries) = std::fs::read_dir(root) {
        dirs.extend(
            entries
                .flatten()
                .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
                .map(|entry| entry.path()),
        );
    }
    for dir in dirs {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            if !entry.file_type().is_ok_and(|kind| kind.is_file()) {
                continue;
            }
            let Some(pid) = temporary_pid(&entry.file_name().to_string_lossy()) else {
                continue;
            };
            if process_is_gone(pid) == Some(true) && std::fs::remove_file(entry.path()).is_ok() {
                removed.push(entry.path());
            }
        }
    }
    removed.sort();
    removed
}

/// A Smalltalk string literal for `text` (quotes doubled).
fn literal(text: &str) -> String {
    format!("'{}'", text.replace('\'', "''"))
}

/// The setup doit (module documentation):
/// `McpStdio sourcesDir:applicationPackages:webPort:kept:token:profile:host:`, answering
/// `{ carrier. url or nil. listener or nil }`; `token` the page's (slice WS-MC5), `nil` for a fresh
/// one; `kept` whether the port is one the host kept, which alone may give way to a free one.
fn setup_source(
    sources: Option<&Path>,
    application: Option<&[String]>,
    web_port: Option<u16>,
    port_kept: bool,
    token: Option<&str>,
    profile: ToolProfile,
    host: &[(&str, String)],
) -> Result<String, String> {
    let sources = match sources {
        None => "nil".to_string(),
        Some(dir) => literal(
            dir.to_str()
                .ok_or_else(|| format!("{} is not valid UTF-8", dir.display()))?,
        ),
    };
    let application = packages_literal(application);
    let port = web_port.map_or_else(|| "nil".to_string(), |port| port.to_string());
    let token = token.map_or_else(|| "nil".to_string(), literal);
    Ok(format!(
        "McpStdio sourcesDir: {sources} applicationPackages: {application} webPort: {port} kept: {port_kept} token: {token} profile: {} host: {}",
        profile.literal(),
        host_literal(host)
    ))
}

/// The host's words for `image_info` as a literal Array of pairs: the format versions numbers,
/// every other value a String.
pub(crate) fn host_literal(host: &[(&str, String)]) -> String {
    let pairs = host
        .iter()
        .map(|(key, value)| {
            let number = matches!(*key, "imageFormat" | "bytecode");
            let value = if number && !value.is_empty() && value.bytes().all(|b| b.is_ascii_digit())
            {
                value.clone()
            } else {
                literal(value)
            };
            format!("#({} {value})", literal(key))
        })
        .collect::<Vec<_>>()
        .join(" ");
    format!("#({pairs})")
}

/// The application's package names as a literal Array of Symbols, or `nil`.
pub(crate) fn packages_literal(application: Option<&[String]>) -> String {
    match application {
        None => "nil".to_string(),
        Some(names) => format!(
            "#({})",
            names
                .iter()
                .map(|name| format!("#{}", literal(name)))
                .collect::<Vec<_>>()
                .join(" ")
        ),
    }
}

/// A file created afresh at `path` for `flag`, readable by its user alone (mode 0600 on POSIX; on
/// Windows the directory's ACL — under the profile owner-only, as slice WS-MC4 read it for the token
/// files; a file named elsewhere takes its directory's, ADR-035 D.3): an old file there is removed
/// first, a missing parent directory created.
pub(crate) fn create_private_file(path: &Path, flag: &str) -> Result<File, String> {
    let failed = |error: std::io::Error| format!("cannot write {flag} {}: {error}", path.display());
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
        && !parent.is_dir()
    {
        // A directory made here is its user's alone on POSIX (D.3); on Windows it inherits the
        // profile's owner-only ACL (read by slice WS-MC4 for the token files' directory).
        let mut builder = std::fs::DirBuilder::new();
        builder.recursive(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            builder.mode(0o700);
        }
        builder.create(parent).map_err(failed)?;
    }
    match std::fs::remove_file(path) {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(failed(error)),
    }
    let mut options = File::options();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options.open(path).map_err(failed)
}

/// Writes the browser tools' URL to `path` (D.3): created afresh, readable by its user alone, its
/// holder recorded in `records` (slice WS-K53; [`crate::token_holders`]).
fn write_token_file(path: &Path, url: &str, records: Option<&Path>) -> Result<OwnFile, String> {
    OwnFile::write_held(path, "--token-file", url, Written::TokenFile, records)
}

/// A private file the command wrote — a token file (D.3) —, removed at its stop only while it
/// still is the file the command wrote, holding what it wrote (the review of slice WS-MC3, m2): a
/// second server given the same path since keeps its own live file. Since slice WS-K53 a token
/// file's holder is recorded ([`crate::token_holders`]), so that a start after this process was
/// killed or crashed removes the file.
#[derive(Debug)]
pub(crate) struct OwnFile {
    path: PathBuf,
    line: String,
    identity: Option<(u64, u64)>,
    /// The record of this process as the file's holder (slice WS-K53), when one was made; its lock
    /// lives as long as this value.
    holder: Option<crate::token_holders::Holder>,
}

impl OwnFile {
    /// Writes `line` to a file created afresh at `path` for `flag` ([`write_private_line`]) and
    /// keeps what identifies it; no holder is recorded.
    pub(crate) fn write(path: &Path, flag: &str, line: &str) -> Result<OwnFile, String> {
        write_private_line(path, flag, line)?;
        Ok(OwnFile {
            path: path.to_path_buf(),
            line: line.to_string(),
            identity: file_identity(path),
            holder: None,
        })
    }

    /// [`write`](Self::write)s a token file of `kind` and records this process as its holder in
    /// the records directory `records` (slice WS-K53; [`crate::token_holders`]), with `None` none.
    /// The records of holders that are gone are swept first, quietly, so that none of them can name
    /// the file this writes — a file system may give it the inode of the file it replaces.
    pub(crate) fn write_held(
        path: &Path,
        flag: &str,
        line: &str,
        kind: Written,
        records: Option<&Path>,
    ) -> Result<OwnFile, String> {
        if let Some(dir) = records {
            crate::token_holders::sweep(dir);
        }
        let mut file = Self::write(path, flag, line)?;
        file.holder = records.and_then(|dir| crate::token_holders::Holder::record(dir, path, kind));
        Ok(file)
    }

    /// The holder's record, when one was made.
    #[cfg(test)]
    pub(crate) fn holder_record(&self) -> Option<&Path> {
        self.holder
            .as_ref()
            .map(crate::token_holders::Holder::record_path)
    }

    /// The file's path.
    pub(crate) fn path(&self) -> &Path {
        &self.path
    }

    /// Whether the file at the path is still this one: the same file (device and inode on POSIX)
    /// holding the line written.
    pub(crate) fn is_ours(&self) -> bool {
        std::fs::read_to_string(&self.path).is_ok_and(|text| text == format!("{}\n", self.line))
            && file_identity(&self.path) == self.identity
    }

    /// Removes the file when it is still this one, and then its holder's record (slice WS-K53);
    /// answers whether it removed the file.
    pub(crate) fn remove(self) -> bool {
        let removed = self.is_ours() && std::fs::remove_file(&self.path).is_ok();
        if let Some(holder) = self.holder {
            holder.remove();
        }
        removed
    }
}

/// A file's identity, its device and inode on POSIX; `None` elsewhere, where the content alone
/// tells.
fn file_identity(path: &Path) -> Option<(u64, u64)> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        std::fs::metadata(path)
            .ok()
            .map(|meta| (meta.dev(), meta.ino()))
    }
    #[cfg(not(unix))]
    {
        let _ = path;
        None
    }
}

/// Whether `a` and `b` name the same file: equal absolute paths, or, where both exist, the same
/// canonical one.
pub(crate) fn same_path(a: &Path, b: &Path) -> bool {
    if let (Ok(a), Ok(b)) = (std::path::absolute(a), std::path::absolute(b))
        && a == b
    {
        return true;
    }
    matches!((a.canonicalize(), b.canonicalize()), (Ok(a), Ok(b)) if a == b)
}

/// Writes one line to a file created afresh at `path` for `flag`, readable by its user alone: the
/// page's URL with its token (`--token-file`), the MCP token (`--mcp-token-file`; D.3).
pub(crate) fn write_private_line(path: &Path, flag: &str, line: &str) -> Result<(), String> {
    let mut file = create_private_file(path, flag)?;
    writeln!(file, "{line}")
        .and_then(|()| file.sync_all())
        .map_err(|error| format!("cannot write {flag} {}: {error}", path.display()))
}

/// The slots of the setup doit's answer: `{ carrier. url or nil. listener or nil }`.
fn setup_answer(
    session: &Session,
    pair: Oop,
) -> Result<(Oop, Option<String>, Option<Oop>), String> {
    let slot = |i: usize| {
        (pair.is_reference()
            && session.heap.format(pair) == Format::Pointers
            && session.heap.len(pair) > i)
            .then(|| session.heap.slot(pair, i))
    };
    let nil = session.interp.nil();
    let (Some(carrier), Some(url), Some(listener)) = (slot(0), slot(1), slot(2)) else {
        return Err("the endpoint could not start: no carrier".to_string());
    };
    let url = (url != nil)
        .then(|| {
            (url.is_reference() && session.heap.format(url) == Format::Bytes)
                .then(|| String::from_utf8_lossy(session.heap.bytes(url)).into_owned())
                .ok_or_else(|| "the endpoint could not start: the URL is not text".to_string())
        })
        .transpose()?;
    Ok((carrier, url, (listener != nil).then_some(listener)))
}

/// A read-only process's own image (ADR-035 K.7; slice WS-MV5), removed when the image it was
/// built for is done with: at the stop, at a restart, at a start that fails.
pub(crate) struct OwnImage(pub(crate) PathBuf);

impl Drop for OwnImage {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// How the body's serving loop ended.
enum Served {
    /// The carrier's `serve` returned: the endpoint stopped.
    Stopped,
    /// The carrier's `serve` answered a restart request (`rewind_image`, ADR-035 J.7): the image
    /// stopped for the body to recover and serve a new one over the same channel.
    Restart(String),
    /// The stop did not finish within its limit.
    Overtaken(Ended),
    /// The serving process failed.
    Failed(String),
}

/// How one image's service ended.
enum Service {
    /// The command's exit.
    Exit(ExitCode),
    /// A restart request of the image's (`rewind_image`, ADR-035 J.7), as JSON text.
    Restart(String),
}

/// The body: opens the project's change journal — recovering a session a crash left (ADR-035
/// J.4; [`crate::journal`]) —, builds and loads the image, starts the endpoint over `channel` and
/// serves until the channel's input ends, then stops cleanly (the module documentation). A
/// `rewind_image` stops the image, recovers its files to the unit it names and serves a new
/// image over the same channel, which answers the call (J.7). `progress` is updated as the host
/// loop goes.
pub fn body(config: &Body, channel: &Arc<Channel>, progress: &HostProgress) -> ExitCode {
    // A read-only process keeps no journal (ADR-035 K.7): the project's is the writer's — until
    // it takes writing over (slice WS-MV10), when `serve_body` opens it.
    let mut journal = config
        .project
        .as_ref()
        .filter(|_| config.read_only.is_none())
        .and_then(|project| crate::journal::open_for(project, "mcp"));
    progress.recovered_to(
        journal
            .as_ref()
            .and_then(|journal| journal.recovered_unit()),
    );
    let mut config = config.clone();
    let code = loop {
        match serve_body(&mut config, channel, progress, &mut journal) {
            Ok(Service::Exit(code)) => break code,
            Ok(Service::Restart(request)) => {
                let Some(journal) = &journal else {
                    errln!("manytalk mcp: a restart was asked without a change journal; stopping");
                    break ExitCode::from(1);
                };
                // The rewind's file work is a start's step: no slice deadline (slice WS-RJ2).
                progress.enter(Phase::Building);
                errln!("manytalk mcp: {}", restart(journal, &request));
                // The next image answers the call, though the input may have ended behind it.
                channel.input.owes(1);
                // Slice WS-CC3: the browser opened once; the next image opens nothing.
                config.open = config.open.after();
                if let Some(project) = &mut config.project
                    && let Ok(names) =
                        mt_syntax::tonel::package_names(&project.project.sources_root())
                {
                    // A rewind may take back or bring back an application package (B.4).
                    project.application = names;
                }
            }
            Err(message) => {
                errln!("manytalk mcp: {message}");
                progress.fail(&message);
                break ExitCode::from(1);
            }
        }
    };
    let _ = channel.output.close(Duration::from_millis(200));
    progress.enter(Phase::Stopped);
    code
}

/// A restart request's recovery (J.7): `{ unit, force, pending }`, the unit to rewind to (the
/// last closed one when null), whether hand edits are restored over, and the call the next image
/// answers. Answers a sentence for standard error.
fn restart(journal: &crate::journal::Journal, request: &str) -> String {
    let parsed = crate::journal::parse_restart(request);
    match parsed {
        Ok((unit, force, pending)) => match journal.rewind(unit, force, pending.clone()) {
            Ok(note) => format!("rewind_image: {note}"),
            Err(reason) => {
                journal.rewind_failed(&reason, pending);
                format!("rewind_image could not recover ({reason}); the files are as they were")
            }
        },
        Err(reason) => {
            journal.rewind_failed(&reason, crate::journal::Value::Null);
            format!("rewind_image's request did not read ({reason})")
        }
    }
}

/// The stop of a start the channel's end overtook (the review's m4): the clean stop's exit, with
/// nothing served.
fn stopped_before_serving(ended: Ended) -> ExitCode {
    let why = match ended {
        Ended::Signal => "a signal",
        Ended::Input => "the end of standard input",
        Ended::Output => "standard output's reader went away",
    };
    errln!("manytalk mcp: stopped before serving ({why})");
    ExitCode::SUCCESS
}

fn serve_body(
    config: &mut Body,
    channel: &Arc<Channel>,
    progress: &HostProgress,
    journal: &mut Option<Arc<crate::journal::Journal>>,
) -> Result<Service, String> {
    // The review's m4: the channel's end is read between the start's steps; the build and the
    // image's load are single steps of the host's and run to their end first (C.3). An image that
    // has a rewind's call to answer is no start that the end of the input overtakes.
    let owes_answer = channel.input.in_hand() > 0;
    let overtaken = || {
        channel
            .input
            .ended()
            .filter(|ended| !owes_answer || *ended != Ended::Input)
    };
    if let Some(ended) = overtaken() {
        return Ok(Service::Exit(stopped_before_serving(ended)));
    }
    progress.enter(Phase::Building);
    let sources_root = match &config.project {
        Some(project) => Some(
            project
                .project
                .sources_root()
                .canonicalize()
                .map_err(|error| format!("cannot use the project's sources root: {error}"))?,
        ),
        None => None,
    };
    // ADR-035 K.7, K.8 (slice WS-MV5): the files' bases, read right before the build reads them.
    let sources = sources_root
        .as_deref()
        .map(|root| crate::sources::Sources::take(root, config.read_only.clone()).map(Arc::new))
        .transpose()?;
    // What lies in a directory that no build reads is in no image, and nothing else says so.
    if let Some(sources) = sources.as_ref().filter(|_| config.read_only.is_none()) {
        for words in sources.words_of_unread() {
            errln!("manytalk mcp: {words}");
        }
    }
    // The floor's word may change while the image serves (slice WS-MV10): the host's bases kept.
    let floor_sources = sources.clone();
    let image = match (&config.project, &config.read_only) {
        (Some(project), None) => crate::project::build_for(project, "mcp")?,
        (Some(project), Some(_)) => {
            crate::project::build_for_at(project, "mcp", &crate::project::readonly_image(project))?
        }
        (None, _) => ensure_image(config.image.as_deref(), "mcp")?,
    };
    // A read-only process's own image goes with its stop (slice WS-MV5).
    let _own_image = config
        .read_only
        .as_ref()
        .and(config.project.as_ref())
        .map(|_| OwnImage(image.clone()));
    if let Some(ended) = overtaken() {
        return Ok(Service::Exit(stopped_before_serving(ended)));
    }
    progress.enter(Phase::Loading);
    // Sleeps in real time (ADR-011 notes "WS-K3"), as under `serve`, and the idle trigger on by
    // default (ADR-032 E.10; slice WS-K92).
    let options = RuntimeOptions {
        clock: Clock::Monotonic,
        idle_default: true,
        ..config.runtime.clone()
    };
    let mut session =
        Session::open_with(&image, false, &options).map_err(|error| error.to_string())?;
    progress.watch_heap(session.heap.shared());
    if let Some(ended) = overtaken() {
        return Ok(Service::Exit(stopped_before_serving(ended)));
    }
    session.warn_if_pre_boot("mcp");
    session.settings.discard_transcript.set(true);
    session.settings.transcript_to_stderr.set(true);
    *session.settings.sources_root.borrow_mut() = sources_root.clone();
    *session.settings.sources.borrow_mut() = sources;
    *session.settings.channel.borrow_mut() = Some(Arc::clone(channel));
    // ADR-035 J.3 (slice WS-RJ1): the project's journal, which the endpoint reads at its start.
    *session.settings.journal.borrow_mut() = journal.clone();

    let release = env!("CARGO_PKG_VERSION").to_string();
    let mut host: Vec<(&str, String)> = vec![
        ("release", release),
        ("imageFormat", mt_heap::FORMAT_VERSION.to_string()),
        ("bytecode", mt_bytecode::BYTECODE_VERSION.to_string()),
        ("transport", "stdio".to_string()),
        crate::supervisor::Limits::from_env().host_pair(),
    ];
    if let Some(project) = &config.project {
        host.push(("project", project.project.name().to_string()));
    }
    if let Some(root) = &sources_root {
        host.push(("sourcesRoot", root.display().to_string()));
    }
    if let Some(note) = &config.note {
        host.push(("note", note.clone()));
    }
    if let Some(writer) = &config.read_only {
        host.push(("readOnly", writer.clone()));
    }
    if let Some(restarted) = &config.restarted {
        host.push(("restarted", restarted.clone()));
    }
    host.extend(config.notices.host_pairs());
    let source = setup_source(
        sources_root.as_deref(),
        config.project.as_ref().map(|p| p.application.as_slice()),
        config.web_port,
        config.port_kept,
        config.page_token.as_deref(),
        config.tools,
        &host,
    )?;
    let method = session
        .compile(&source)
        .map_err(|error| format!("{error} (does the image contain the Mcp-Server package?)"))?;
    let process = session
        .eval_process(method)
        .map_err(|error| error.to_string())?;
    // Slice WS-RJ3 (ADR-035 C.5, D.3): `--web-port`'s listener, which the doit binds, answers a
    // connection only once it sent its request, as `manytalk serve`'s does; the page's token is
    // the image's here, so a whole head admits it (`mt_net::admission`). This and the two settings
    // after it stand before the doit is admitted: another worker of the parallel executor may run
    // it right after that.
    if config.web_port.is_some() {
        session.admit_listens(Some(mt_net::AdmissionRule::for_descriptors(
            mt_platform::descriptor_limit(),
        )));
    }
    // The channel is this process's alone (the review's m1): no other may read or write a line.
    *session.settings.channel_owner.borrow_mut() = Some(process.pid);
    session.settings.report_to_transcript.set(true);
    let pid = session.admit(process).map_err(|error| error.to_string())?;
    // The setup in slices, the channel's end read between them (the review's m4).
    let setup_started = Instant::now();
    let pair = loop {
        if let Some(ended) = overtaken() {
            session.stop_workers();
            return Ok(Service::Exit(stopped_before_serving(ended)));
        }
        let outcome = session.run(pid, None, Some(Instant::now() + SLICE));
        progress.slice_ended(session.heap.collections());
        match outcome {
            Outcome::Timeout if setup_started.elapsed() < SETUP_LIMIT => {}
            Outcome::Step(Step::Done(pair)) => {
                crate::serve::port_refused_in_setup(&session, None);
                break pair;
            }
            other => {
                if crate::serve::port_refused_in_setup(&session, config.web_port) {
                    let port = config.web_port.unwrap_or_default();
                    return Err(crate::serve::port_refusal(port, "--web-port"));
                }
                return Err(format!(
                    "the endpoint could not start: {}",
                    describe(&other)
                ));
            }
        }
    };
    session.admit_listens(None);
    let (carrier, url, listener) = setup_answer(&session, pair)?;
    // The listener's reference is pinned, so that the collections of the following slices
    // update it in place; the host reads its actor's state at the stop.
    let listener = listener.map(|reference| {
        let pin = session.interp.pinned().len();
        session.interp.pinned().push(reference);
        pin
    });
    let token_file = match (&url, &config.token_file) {
        (Some(url), Some(path)) => {
            let file = write_token_file(path, url, tokens_dir().as_deref())?;
            errln!(
                "manytalk mcp: the browser tools serve this image; their URL, with its token, is in {}",
                path.display()
            );
            Some(file)
        }
        _ => None,
    };
    if let Some(url) = &url {
        // Slice WS-MC5: the port and the token this image serves the page on, which every later
        // image of the command binds again (a rewind's here, a restarted child's through the
        // parent), so that a tab opened before reconnects by itself.
        let (port, token) = url_parts(url)
            .ok_or_else(|| "the endpoint could not start: the URL is not the page's".to_string())?;
        let kept = config.port_kept && config.web_port == Some(port);
        open_once(config.open, url, token_file.is_some(), kept);
        config.web_port = Some(port);
        config.port_kept = true;
        config.page_token = Some(token.to_string());
        // After every bind, a rewind's too (slice WS-MC5's review, S2): a port taken meanwhile
        // gave way to a free one under a fresh token (`McpStdio browserToolsOn:token:writer:
        // fallBack:`), which every later child must serve the page under. The pipe to the parent
        // is the children's alone, as the start line's.
        config.page.tell(port, token);
    }
    // The same process, re-armed with the carrier's `serve`: the endpoint and its workspaces are
    // the process's that made the carrier.
    let selector = session
        .symbol("serve")
        .ok_or_else(|| "the image has no selector serve".to_string())?;
    let mut process = session
        .sched
        .take_terminal(pid)
        .ok_or_else(|| "the setup process cannot be re-armed".to_string())?;
    session
        .interp
        .start_send(&mut session.heap, &mut process, carrier, selector, &[])
        .map_err(|error| error.to_string())?;
    // Slice WS-K89 (ADR-035's amendment): the endpoint waits for its input without polling; every
    // line the channel queues, and the input's end, signals its process (weakly: a rewind's next
    // image has a scheduler of its own, and the waker goes at the end of serving). Set before the
    // process is admitted, which another worker of the parallel executor may run right after that: a
    // line that came between its first look and the waker would signal nobody.
    let waker_sched = Arc::downgrade(&session.sched);
    channel.input.set_waker(Some(Box::new(move || {
        if let Some(sched) = waker_sched.upgrade() {
            sched.signal_event(pid);
        }
    })));
    session
        .executor()
        .readmit(process)
        .map_err(|error| error.to_string())?;
    // What it has in hand from a rewind it says itself from here on.
    channel.input.excuse();
    progress.enter(Phase::Serving);
    // ADR-021 D.5: from now on an unhandled error's report goes to the Transcript, which the
    // endpoint keeps and standard error shows.
    session.settings.report_to_transcript.set(true);

    let mut deliveries = Vec::new();
    let mut stop: Option<(Ended, Instant)> = None;
    let served = loop {
        if stop.is_none()
            && let Some(ended) = channel.input.ended()
        {
            progress.enter(Phase::Stopping);
            let limit = match ended {
                Ended::Signal => STOP_AFTER_SIGNAL,
                Ended::Input | Ended::Output => STOP_AFTER_INPUT,
            };
            stop = Some((ended, Instant::now() + limit));
            // Slice WS-K89: a signal and a broken output end the input without a line, so no
            // waker ran; the waiting endpoint is told here, at the slice that saw it.
            session.sched.signal_event(pid);
        }
        let now = Instant::now();
        let until = match stop {
            Some((ended, deadline)) if now >= deadline => break Served::Overtaken(ended),
            Some((_, deadline)) => deadline.min(now + SLICE),
            None => now + SLICE,
        };
        // ADR-032 E.10 (slice WS-K92): the supervisor's word on the requests in progress, the
        // idle trigger's, between two slices.
        session
            .sched
            .set_requests_in_progress(config.requests.load(std::sync::atomic::Ordering::Acquire));
        let outcome = session.run(pid, None, Some(until));
        // The host's own work, or a collection, and no word of the image's meanwhile.
        if now.elapsed() > SLICE * 10 {
            channel.input.excuse();
        }
        progress.slice_ended(session.heap.collections());
        // ADR-035 K.7 (slice WS-MV10): the supervisor's word on the floor, between two slices.
        if stop.is_none()
            && let Some(word) = config.floor.take()
        {
            take_floor(config, word, floor_sources.as_ref(), &session, journal);
        }
        match outcome {
            Outcome::Timeout => {}
            // A String answered is the endpoint's restart request (`rewind_image`, J.7).
            Outcome::Step(Step::Done(answer)) => {
                break match restart_request(&session, answer) {
                    Some(request) => Served::Restart(request),
                    None => Served::Stopped,
                };
            }
            other => break Served::Failed(describe(&other)),
        }
        crate::serve::deliver_reports(&mut session, &mut deliveries);
    };

    channel.input.set_waker(None);
    let deadline = stop.map_or_else(|| Instant::now() + STOP_AFTER_INPUT, |(_, at)| at);
    // The listener, sent #stop by the carrier, closes its connections and terminates; it is
    // waited for within the stop's limit alone, since nothing of it is kept.
    if let Some(pin) = listener {
        let reference = session.interp.pinned_roots()[pin];
        if let Some(actor) = session.interp.actor_of_reference(&session.heap, reference) {
            while Instant::now() < deadline
                && session
                    .interp
                    .ledger
                    .with_actor(actor, |record| record.state != ActorState::Terminated)
                    .unwrap_or(false)
            {
                let _ = session
                    .executor()
                    .run_all_until(None, Some(deadline.min(Instant::now() + SLICE)));
                progress.slice_ended(session.heap.collections());
            }
        }
    }
    session.drain_transcript(Some(deadline.max(Instant::now() + SLICE)));
    crate::serve::flush_reports(&session);
    if let Served::Restart(request) = served {
        // The channel stays: the next image serves it (J.7).
        if let Some(file) = token_file {
            file.remove();
        }
        session.stop_workers();
        return Ok(Service::Restart(request));
    }
    let written = channel.output.close(
        deadline
            .saturating_duration_since(Instant::now())
            .max(SLICE),
    );
    if let Some(file) = token_file {
        file.remove();
    }
    session.stop_workers();
    let slices = progress.reading().slices;
    let code = match served {
        Served::Stopped if written && !channel.output.is_broken() => {
            errln!("manytalk mcp: stopped (after {slices} slices)");
            ExitCode::SUCCESS
        }
        Served::Stopped => {
            errln!(
                "manytalk mcp: stopped (after {slices} slices); the last replies could not be written"
            );
            ExitCode::SUCCESS
        }
        Served::Overtaken(ended) => {
            let limit = match ended {
                Ended::Signal => STOP_AFTER_SIGNAL,
                Ended::Input | Ended::Output => STOP_AFTER_INPUT,
            };
            errln!(
                "manytalk mcp: the image did not finish its stop within {} ms",
                limit.as_millis()
            );
            ExitCode::from(1)
        }
        Served::Failed(report) => {
            errln!("manytalk mcp: the endpoint stopped serving: {report}");
            ExitCode::from(1)
        }
        Served::Restart(_) => unreachable!("a restart returned above"),
    };
    Ok(Service::Exit(code))
}

/// The supervisor's word on the floor applied by a serving body (ADR-035 K.7; slice WS-MV10):
/// told that it writes, a read-only body opens the project's change journal as a take-over opens
/// it — kept for a later rewind — and then the host's floor, and builds a later image as the
/// writer's; told of a new writer, it names it. A word that changes nothing is ignored.
fn take_floor(
    config: &mut Body,
    word: Option<String>,
    sources: Option<&Arc<crate::sources::Sources>>,
    session: &Session,
    journal: &mut Option<Arc<crate::journal::Journal>>,
) {
    let Some(project) = config.project.clone() else {
        return;
    };
    match &word {
        None if config.read_only.is_none() => return,
        None => errln!(
            "manytalk mcp: this process writes the project now; its change journal opens first"
        ),
        Some(_) => {}
    }
    let opened = crate::takeover::apply(word.clone(), sources, &session.settings, || {
        crate::journal::open_taking_over(&project, "mcp")
    });
    if word.is_none() {
        *journal = opened;
    }
    config.read_only = word;
}

/// `--open` for one image (slice WS-CC3; ADR-021 G.4 as `serve --open`): with
/// [`OpenBrowser::Now`] the default browser launched on the browser tools' `url`, which the setup
/// answered once the listener serves; with [`OpenBrowser::Opened`] — a restarted child, a rewound
/// image — nothing opened when the image serves the page on the port and under the token of the
/// image before (`kept`, slice WS-MC5), since a tab opened before reconnects to it by itself, and
/// the browser opened on the new URL, a fresh token in it, when the port could not be bound
/// again. Standard error names
/// the port alone, never the token; the launcher's argument carries it, visible to local `ps` for
/// a moment (SECURITY.md). A launch that fails is a note, not an error.
fn open_once(open: OpenBrowser, url: &str, with_file: bool, kept: bool) {
    let port = url
        .strip_prefix("http://127.0.0.1:")
        .and_then(|rest| rest.split('/').next())
        .unwrap_or("?");
    match open {
        OpenBrowser::Never => {}
        OpenBrowser::Now => launch(url, port, with_file, ""),
        OpenBrowser::Opened if kept => errln!(
            "manytalk mcp: the image restarted, and its browser tools serve the page on port {port} again, under the same token: a tab opened before reconnects to it by itself"
        ),
        OpenBrowser::Opened => launch(
            url,
            port,
            with_file,
            "the image restarted, and the port before was taken: ",
        ),
    }
}

/// The default browser launched on the browser tools' `url` (slice WS-CC3), standard error naming
/// the port, after `why`.
fn launch(url: &str, port: &str, with_file: bool, why: &str) {
    match crate::serve::open_browser(url) {
        Ok(()) => errln!(
            "manytalk mcp: {why}the browser tools serve this image on port {port}; the default browser was opened on them"
        ),
        Err(error) => errln!(
            "manytalk mcp: {why}the browser tools serve this image on port {port}, but the browser could not be opened ({error}){}",
            if with_file {
                "; open the URL in the token file yourself"
            } else {
                "; give --token-file to have their URL in a file"
            }
        ),
    }
}

/// The port and the token of the browser tools' URL, `http://127.0.0.1:<port>/?token=<hex>`.
fn url_parts(url: &str) -> Option<(u16, &str)> {
    let (port, token) = url
        .strip_prefix("http://127.0.0.1:")?
        .split_once("/?token=")?;
    let token = token.split('&').next()?;
    (!token.is_empty() && token.bytes().all(|b| b.is_ascii_hexdigit()))
        .then_some(())
        .and(port.parse().ok().map(|port| (port, token)))
}

/// The start line's `pageToken` (slice WS-MC5): with `--web-port` (or `--browser on`) the page's
/// token, drawn once by the front — 16 bytes of operating-system entropy, as `serve`'s page token
/// (D.3) — and handed to every child through the pipe, never on a command line.
fn page_token_field(
    web_port: Option<u16>,
) -> Result<Option<(String, crate::journal::Value)>, String> {
    if web_port.is_none() {
        return Ok(None);
    }
    let token = mt_net::entropy::session_token()
        .map_err(|error| format!("cannot draw the page's token: {error}"))?;
    Ok(Some((
        "pageToken".to_string(),
        crate::journal::Value::str(token),
    )))
}

/// The serving process's answer as a restart request: a String (`McpStdio >> serve` answers the
/// endpoint's `rewind_image` request so, `nil` at an ordinary stop).
fn restart_request(session: &Session, answer: Oop) -> Option<String> {
    (answer.is_reference() && session.heap.format(answer) == Format::Bytes)
        .then(|| String::from_utf8_lossy(session.heap.bytes(answer)).into_owned())
}

/// `--list-tools` (H.5): the tool table of a fresh image, one definition a line.
fn list_tools(args: &McpArgs) -> Result<ExitCode, String> {
    let (project, _) = resolve_project(&args.project)?;
    // The review's n4: a project's image is built into its build directory under its lock; since
    // slice WS-MV5 one another process holds builds an image of its own (K.7).
    let floor = match &project {
        Some(project) => Some(ProjectLock::take_or_mark(
            &project.project.dir.join("build"),
            "mcp",
        )?),
        None => None,
    };
    let image = match (&project, &floor) {
        (Some(project), Some(Floor::ReadOnly(_))) => {
            crate::project::build_for_at(project, "mcp", &crate::project::readonly_image(project))?
        }
        (Some(project), _) => crate::project::build_for(project, "mcp")?,
        (None, _) => ensure_image(args.image.as_deref(), "mcp")?,
    };
    let _own_image = matches!(floor, Some(Floor::ReadOnly(_))).then(|| OwnImage(image.clone()));
    let lock = match floor {
        Some(Floor::Writer(lock)) => Some(lock),
        _ => None,
    };
    let mut session =
        Session::open_with(&image, false, &args.runtime).map_err(|error| error.to_string())?;
    session.settings.discard_transcript.set(true);
    let method = session
        .compile("McpStdio toolListing")
        .map_err(|error| format!("{error} (does the image contain the Mcp-Server package?)"))?;
    let pid = session
        .spawn_eval(method)
        .map_err(|error| error.to_string())?;
    let text = match session.run_bounded(pid) {
        Outcome::Step(Step::Done(text))
            if text.is_reference() && session.heap.format(text) == Format::Bytes =>
        {
            String::from_utf8_lossy(session.heap.bytes(text)).into_owned()
        }
        other => {
            return Err(format!(
                "the tool table could not be read: {}",
                describe(&other)
            ));
        }
    };
    session.forget(pid);
    session.stop_workers();
    if let Some(lock) = lock {
        lock.release();
    }
    out!("{text}");
    Ok(ExitCode::SUCCESS)
}

/// A short description of an outcome that was not the expected `Done`.
fn describe(outcome: &Outcome) -> String {
    match outcome {
        Outcome::Step(Step::Terminated(Termination::Unhandled(_))) => {
            "an unhandled exception (reported above)".to_string()
        }
        Outcome::Step(Step::Terminated(Termination::Cancelled)) => "cancelled".to_string(),
        Outcome::Step(Step::Error(error)) => format!("fatal interpreter error: {error}"),
        Outcome::Looped => "the step budget was exhausted".to_string(),
        Outcome::Deadlock(report) => report.clone(),
        Outcome::Timeout => "timeout".to_string(),
        Outcome::Step(step) => format!("{step:?}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        mt_scratch::directory(&format!("manytalk-mcp-{name}"))
    }

    #[test]
    fn the_setup_doit_quotes_its_literals() {
        assert_eq!(
            setup_source(
                None,
                None,
                None,
                false,
                None,
                ToolProfile::All,
                &[
                    ("transport", "stdio".to_string()),
                    ("bytecode", "2".to_string())
                ]
            )
            .unwrap(),
            "McpStdio sourcesDir: nil applicationPackages: nil webPort: nil kept: false token: nil profile: #all host: #(#('transport' 'stdio') #('bytecode' 2))"
        );
        assert_eq!(
            setup_source(
                Some(Path::new("/p/it's/src")),
                Some(&["Shapes".to_string(), "Shapes-Tests".to_string()]),
                Some(0),
                true,
                Some("00ff"),
                ToolProfile::Read,
                &[
                    ("project", "Shapes".to_string()),
                    ("note", "a 'note'".to_string())
                ],
            )
            .unwrap(),
            "McpStdio sourcesDir: '/p/it''s/src' applicationPackages: #(#'Shapes' #'Shapes-Tests') webPort: 0 kept: true token: '00ff' profile: #read host: #(#('project' 'Shapes') #('note' 'a ''note'''))"
        );
    }

    #[test]
    fn a_temporary_file_names_its_writer() {
        assert_eq!(temporary_pid(".Point.class.st.writing-4242-0"), Some(4242));
        assert_eq!(temporary_pid(".package.st.writing-7-12"), Some(7));
        assert_eq!(temporary_pid(".Shapes.mtimage.writing-9-3"), Some(9));
        assert_eq!(temporary_pid("Point.class.st"), None);
        assert_eq!(temporary_pid(".Point.class.st.writing-x-0"), None);
        assert_eq!(temporary_pid(".Point.class.st.writing-4242-"), None);
        assert_eq!(temporary_pid(".Point.class.st.writing-4242"), None);
        assert_eq!(temporary_pid("Point.class.st.writing-4242-0"), None);
        assert_eq!(process_is_gone(std::process::id()), Some(false));
    }

    #[test]
    fn the_leftovers_of_a_gone_writer_are_removed_and_a_live_ones_kept() {
        let root = scratch("leftovers");
        let package = root.join("Shapes");
        std::fs::create_dir_all(&package).unwrap();
        // A process that has exited: its pid is gone (a pid reused since would only keep the file).
        let gone = std::process::Command::new(std::env::current_exe().unwrap())
            .arg("--list")
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        let gone_pid = gone.id();
        let mut gone = gone;
        gone.wait().unwrap();
        let own = std::process::id();
        let left = package.join(format!(".Shape.class.st.writing-{gone_pid}-0"));
        let at_root = root.join(format!(".x.writing-{gone_pid}-1"));
        let live = package.join(format!(".Shape.class.st.writing-{own}-0"));
        let source = package.join("Shape.class.st");
        for file in [&left, &at_root, &live, &source] {
            std::fs::write(file, b"x").unwrap();
        }
        if process_is_gone(gone_pid) == Some(true) {
            let mut expected = vec![at_root.clone(), left.clone()];
            expected.sort();
            assert_eq!(remove_leftover_temporaries(&root), expected);
            assert!(!left.exists() && !at_root.exists());
        }
        assert!(live.exists() && source.exists());
    }

    #[test]
    fn the_lock_is_held_once_and_marks_a_second_process_read_only() {
        let build = scratch("lock").join("build");
        let Floor::Writer(lock) = ProjectLock::take_or_mark(&build, "mcp").unwrap() else {
            panic!("the first take writes");
        };
        assert_eq!(
            std::fs::read_to_string(lock.path()).unwrap().trim(),
            std::process::id().to_string()
        );
        // A second take — another open file description, as a second process has — is refused
        // no start: it serves read-only, naming the holder and what it said it is (slice WS-MV5).
        let Floor::ReadOnly(writer) = ProjectLock::take_or_mark(&build, "mcp").unwrap() else {
            panic!("the second take reads only");
        };
        assert_eq!(
            writer,
            format!(
                "process {} — another manytalk serving this project",
                std::process::id()
            )
        );
        lock.describe("manytalk serve on port 8796, the browser tools");
        let Floor::ReadOnly(writer) = ProjectLock::take_or_mark(&build, "mcp").unwrap() else {
            panic!("the third take reads only");
        };
        assert!(
            writer.ends_with("— manytalk serve on port 8796, the browser tools"),
            "{writer}"
        );
        lock.release();
        assert_eq!(std::fs::read_to_string(build.join(LOCK_FILE)).unwrap(), "");
        assert_eq!(
            std::fs::read_to_string(build.join(WRITER_FILE)).unwrap(),
            ""
        );
        let Floor::Writer(again) = ProjectLock::take_or_mark(&build, "mcp").unwrap() else {
            panic!("the lock released, the next start writes");
        };
        again.release();
    }

    /// Slice WS-K35 on Windows (the review's n4 and m1): the system's lock is on `mcp.held` — a
    /// second open of it cannot lock it —, and `mcp.lock`, which holds the pid, is neither locked
    /// nor held open: a reader that shares reading alone, as .NET's `File.ReadAllText` opens a file
    /// (`FILE_SHARE_READ`, which fails while another handle may write), reads the pid, and
    /// another handle locks and unlocks it.
    #[cfg(windows)]
    #[test]
    fn on_windows_the_lock_is_on_mcp_held_and_the_pid_file_is_closed() {
        use std::os::windows::fs::OpenOptionsExt;
        const FILE_SHARE_READ: u32 = 0x1;
        let build = scratch("held").join("build");
        let lock = ProjectLock::take(&build, "mcp").unwrap();
        let held = File::options()
            .read(true)
            .write(true)
            .open(build.join(HELD_FILE))
            .unwrap();
        assert!(
            matches!(held.try_lock(), Err(std::fs::TryLockError::WouldBlock)),
            "the lock is held on mcp.held"
        );
        let mut pid = String::new();
        File::options()
            .read(true)
            .share_mode(FILE_SHARE_READ)
            .open(build.join(LOCK_FILE))
            .expect("no other handle may write mcp.lock")
            .read_to_string(&mut pid)
            .unwrap();
        assert_eq!(pid.trim(), std::process::id().to_string());
        let other = File::open(build.join(LOCK_FILE)).unwrap();
        other.try_lock().expect("mcp.lock is not the locked file");
        other.unlock().unwrap();
        drop((held, other));
        lock.release();
        let mut cleared = String::new();
        File::options()
            .read(true)
            .share_mode(FILE_SHARE_READ)
            .open(build.join(LOCK_FILE))
            .unwrap()
            .read_to_string(&mut cleared)
            .unwrap();
        assert_eq!(cleared, "", "the clean stop clears the pid");
    }

    #[test]
    fn the_progress_counts_the_slices_and_the_phase() {
        let progress = HostProgress::default();
        let first = progress.reading();
        assert_eq!(first.phase, Phase::Starting);
        assert_eq!((first.slices, first.since_last_slice), (0, None));
        progress.enter(Phase::Serving);
        progress.slice_ended(3);
        progress.slice_ended(4);
        let reading = progress.reading();
        assert_eq!(reading.phase, Phase::Serving);
        assert_eq!((reading.slices, reading.collections), (2, 4));
        assert!(reading.since_last_slice.is_some());
        for phase in [
            Phase::Starting,
            Phase::Building,
            Phase::Loading,
            Phase::Serving,
            Phase::Stopping,
            Phase::Stopped,
        ] {
            assert_eq!(Phase::of(phase as u8), phase);
        }
    }

    #[test]
    fn only_a_file_the_command_wrote_is_replaced() {
        let dir = scratch("replace");
        let token = dir.join("page.token");
        let trace = dir.join("trace.log");
        assert!(replaceable(&token, "--token-file", Written::TokenFile).is_ok());
        std::fs::write(&token, "").unwrap();
        assert!(replaceable(&token, "--token-file", Written::TokenFile).is_ok());
        std::fs::write(&token, "http://127.0.0.1:8796/?token=00ff\n").unwrap();
        assert!(replaceable(&token, "--token-file", Written::TokenFile).is_ok());
        std::fs::write(&trace, "12 < {\"jsonrpc\":\"2.0\"}\n13 > {}\n").unwrap();
        assert!(replaceable(&trace, "--trace-file", Written::Trace).is_ok());
        for (path, kind) in [(&token, Written::Trace), (&trace, Written::TokenFile)] {
            let error = replaceable(path, "--x", kind).unwrap_err();
            assert!(error.contains("did not write"), "{error}");
        }
        std::fs::write(&token, "my notes\n").unwrap();
        assert!(replaceable(&token, "--token-file", Written::TokenFile).is_err());
        let error = replaceable(&dir, "--trace-file", Written::Trace).unwrap_err();
        assert!(error.contains("not a regular file"), "{error}");
        #[cfg(unix)]
        {
            let link = dir.join("link.token");
            std::os::unix::fs::symlink(&trace, &link).unwrap();
            let error = replaceable(&link, "--token-file", Written::Trace).unwrap_err();
            assert!(error.contains("not a regular file"), "{error}");
        }
    }

    #[test]
    fn a_token_file_is_removed_only_while_it_is_the_one_written() {
        // The review of slice WS-MC3, m2: a second server given the same path keeps its file.
        let dir = scratch("own-file");
        let path = dir.join("tokens").join("8796.mcp.token");
        let first = OwnFile::write(&path, "--mcp-token-file", &"a".repeat(32)).unwrap();
        assert!(first.is_ours());
        let second = OwnFile::write(&path, "--mcp-token-file", &"b".repeat(32)).unwrap();
        assert!(!first.is_ours());
        assert!(
            !first.remove(),
            "the first server's stop leaves the second's file"
        );
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            format!("{}\n", "b".repeat(32))
        );
        assert!(second.remove());
        assert!(!path.exists());
        assert!(same_path(&dir, &dir.join(".")));
        assert!(!same_path(&dir.join("x"), &dir.join("y")));
    }

    #[test]
    fn the_token_file_is_made_afresh_for_its_user_alone() {
        let dir = scratch("token");
        let file = dir.join("tokens").join("page.token");
        write_token_file(&file, "http://127.0.0.1:1/?token=00", None).unwrap();
        write_token_file(&file, "http://127.0.0.1:2/?token=11", None).unwrap();
        assert_eq!(
            std::fs::read_to_string(&file).unwrap(),
            "http://127.0.0.1:2/?token=11\n"
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&file).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600);
        }
    }

    /// Slice WS-MC5: the page's URL read back as its port and token, nothing else taken for one.
    #[test]
    fn the_pages_url_reads_as_its_port_and_token() {
        assert_eq!(
            url_parts("http://127.0.0.1:8797/?token=00ff"),
            Some((8797, "00ff"))
        );
        assert_eq!(
            url_parts("http://127.0.0.1:8797/?token=00ff&session=1"),
            Some((8797, "00ff"))
        );
        for url in [
            "http://127.0.0.1:x/?token=00ff",
            "http://127.0.0.1:8797/?token=",
            "http://127.0.0.1:8797/?token=zz",
            "http://localhost:8797/?token=00ff",
        ] {
            assert_eq!(url_parts(url), None, "{url}");
        }
        assert_eq!(page_token_field(None), Ok(None));
        let (key, value) = page_token_field(Some(0)).unwrap().unwrap();
        assert_eq!(key, "pageToken");
        let token = value.as_str().unwrap();
        assert!(
            token.len() == 32 && token.bytes().all(|b| b.is_ascii_hexdigit()),
            "{token}"
        );
    }

    /// Slice WS-CC3: the browser opens for the first child alone and for its first image alone —
    /// a restarted child (its start line names the restart) and a rewound image open nothing —,
    /// and `--browser` reads as `--watch`, a placeholder off.
    #[test]
    fn the_browser_opens_for_the_first_image_alone() {
        assert_eq!(OpenBrowser::default(), OpenBrowser::Never);
        assert_eq!(OpenBrowser::for_child(false, false), OpenBrowser::Never);
        assert_eq!(OpenBrowser::for_child(false, true), OpenBrowser::Never);
        assert_eq!(OpenBrowser::for_child(true, false), OpenBrowser::Now);
        assert_eq!(OpenBrowser::for_child(true, true), OpenBrowser::Opened);
        assert_eq!(OpenBrowser::Now.after(), OpenBrowser::Opened);
        assert_eq!(OpenBrowser::Opened.after(), OpenBrowser::Opened);
        assert_eq!(OpenBrowser::Never.after(), OpenBrowser::Never);
        for (text, on) in [
            ("on", true),
            ("true", true),
            ("off", false),
            ("false", false),
            ("", false),
            ("${user_config.browser}", false),
        ] {
            assert_eq!(parse_browser(text), Ok(on), "{text:?}");
        }
        assert!(
            parse_browser("yes")
                .unwrap_err()
                .contains("`--browser yes`")
        );
        assert_eq!(
            NoticeOptions::parse_watch("${user_config.watch}"),
            Ok(false)
        );
        assert!(
            NoticeOptions::parse_watch("maybe")
                .unwrap_err()
                .contains("on or off")
        );
    }
}
