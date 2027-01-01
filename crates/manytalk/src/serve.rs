//! `manytalk serve`: start the in-image web server (`corpus/Web-Tools`, ADR-008) and serve the
//! browser tools on 127.0.0.1 until the listener actor stops — cleanly, on a `stop` line or the
//! end of standard input or the page's `server.stop` operation — or the process is ended.
//!
//! The server is corpus code; this module only drives it. It opens (or builds) the image,
//! compiles `WebTools spawnListenerOn: <port> assetsDir: <dir> sourcesDir: <dir>` as a doit and
//! runs it in a fresh process: the doit binds the port (port 0 picks a free one; a port that
//! cannot be bound fails the doit, and the command exits 1) and spawns the **listener actor**
//! (ADR-017 J) — and, with `--sources-dir`, the **sources writer** actor —, answering
//! `{ reference. url }`. The command prints `serving <url>` once together with a hint how to
//! stop, then drives the executor in slices ([`mt_interp::Executor::run_all_until`]) until the
//! listener actor has terminated.
//!
//! # Process model (ADR-017 J, ADR-011 H.5, ADR-008)
//!
//! The listener is an actor whose behaviour is the `HttpServer`: every turn is one serving
//! slice — accept a connection within a short wait (`netAccept` parks the turn, ADR-011 B.3)
//! and spawn its `ConnectionTask`, forget the finished tasks — and ends by sending `serveNext`
//! to the actor itself (§15.9.4), so a `#stop` is served between two slices. Connection tasks
//! stay `Task`s; the executor interleaves the listener's turns and every connection task, so an
//! evaluation that does not return blocks its own connection only. Transcript output reaches
//! the browser sessions through the `Transcript` service actor, with which each session
//! subscribes its own `SharedQueue`; nothing about connections, sessions or the transcript lives
//! in Rust. The listener's reference is pinned ([`mt_interp::Interpreter::pinned`]) so that it
//! survives collections between the slices.
//!
//! # Sleeps (ADR-011 notes "WS-K3")
//!
//! The executor measures sleeps on the monotonic clock ([`Clock::Monotonic`]), so
//! `SystemClock sleepMillis:` evaluated from the workspace, or in a child it forks, lasts its
//! duration. On the virtual clock of `manytalk test` a sleep ends only when nothing is runnable
//! and no service operation is pending — and a served image nearly always has one, the
//! listener's accept or a connection's read poll, so its sleeps did not end until the server
//! stopped.
//!
//! # Clean stop (ADR-008, decided in M3)
//!
//! Between two slices the command looks at a flag a watcher thread of standard input sets, and
//! at the listener actor's state in the ledger. When standard input is **watched**, a line
//! `stop` or the end of the input sets the flag, and the command sends `#stop` to the listener
//! actor (a host-side one-way send, [`mt_interp::Executor::send_to_actor`]): `stop` cancels the
//! connection tasks and closes the listener, the next slice closes the actor, and once it has
//! terminated the command lets the cancelled tasks settle (at most [`GRACE`]), drains the
//! `Transcript` service and exits 0. The page's `server.stop` operation takes the same path
//! from inside the image. Standard input is watched when it is a terminal (type `stop`, or
//! Ctrl-D) or a pipe or a socket (a supervising program writes `stop` or closes it); it is
//! **not** watched when it is `/dev/null`, another character device or a regular file — which
//! is what a background job of a script or of a non-interactive shell gets — so `nohup
//! manytalk serve … &` keeps serving whatever happens to its input. A background job of an
//! interactive shell still has the terminal as its input: reading it would suspend the process
//! (`SIGTTIN`), so such a job is started with `< /dev/null` (`docs/use/web-tools.md`). Ctrl-C
//! (or any signal) still ends the process at once, with the status it always had — `SIGHUP`,
//! `SIGINT` and `SIGTERM` now remove the token files first ([below](#signals-d134-slice-ws-mc3b))
//! —; the image on disk is never touched. On Windows
//! (ADR-024 B.2) the same rule holds through `GetFileType` (the platform crate's `file_type`): a
//! console or Git Bash's pseudo-terminal is a terminal, a pipe or a socket is watched, the `NUL`
//! device — Windows' `/dev/null` — and a file are not; the hint leaves out the end-of-input key,
//! which differs between consoles (Ctrl-Z and Enter in a Windows console, Ctrl-D in Git Bash).
//!
//! # The sources directory (ADR-021 D.6, D.8; slice WS-E8.4)
//!
//! `--sources-dir <dir>` is, like `--assets-dir`, an explicit grant of one directory: the command
//! canonicalises it (it must exist and be a directory) and the host lets the image write — and
//! read back — exactly the Tonel files of its package directories, `<Package>/<Class>.class.st`,
//! `<Package>/<Class>.extension.st` and `<Package>/package.st`, under `mt_net::sources`' rules
//! ([`crate::host::HostSettings::sources_root`]; the `fileWrite` primitive, an external effect
//! refused inside a transaction). The doit spawns a `SourcesWriter` actor over the directory,
//! whose reference every connection task hands its session: after each successful `code.save` and
//! `code.removeMethod` the session asks it to rewrite the class's files, so that `manytalk build`
//! and `manytalk verify` from the directory see the browser's edits. Point it at a working copy
//! of `corpus/`, never at files you do not mean the browser to change.
//!
//! # Unhandled errors on the Transcript (ADR-021 D.5)
//!
//! Once the listener serves, the host queues every unhandled-exception report — the error of a
//! callback, a future or a task an evaluation started — instead of printing it on standard
//! error ([`crate::host::HostSettings::report_to_transcript`]), and between two slices the
//! command hands the queued reports to the `Transcript` service in a doit of its own
//! (`Transcript show:`), so they appear in the browser's Transcript tool, where the user is. The
//! reports still queued when the server stops go to standard error. `run` and `test` keep
//! standard error.
//!
//! # Opening the browser (ADR-021 G.4)
//!
//! `--open` launches the platform's default browser on the printed URL (macOS `/usr/bin/open`;
//! Windows `cmd.exe /d /c start "" <url>` from the system directory, ADR-024 B.3), after the
//! `serving …` line so the token is on standard output first. It is off by default: the URL
//! carries the session token and `open`'s argument is visible to local `ps` for a moment
//! (SECURITY.md), the same trust domain as the terminal. A launch failure is a note on standard
//! error, not a command failure — the URL is opened by hand as it is without the flag. Supervised
//! (`--project --mcp`) the parent opens it once, when its first child serves: a restarted child
//! serves the same URL. `manytalk mcp --open` shares the launcher ([`open_browser`]; slice
//! WS-CC3), and `MANYTALK_OPEN_STUB` ([`OPEN_STUB_ENV`]) stands in for it in the tests.
//!
//! # The MCP endpoint (ADR-035 C.5, D.3; slice WS-MC3)
//!
//! `--mcp` also serves the image's MCP endpoint at `POST /mcp` beside the page and `/ws`, over
//! Streamable HTTP. The doit is then `McpHttp serveOn:…` (`corpus/Mcp-Server`): the listener with
//! the route of `/mcp`, the sources writer, and the endpoint's carrier, answering `{ carrier.
//! reference. url }`; the command re-arms the doit's process with the carrier's `serve`, so that
//! the endpoint and its workspaces are that process's, as `manytalk mcp` does. Each `POST` is a
//! connection task that hands its message to the endpoint and waits for the reply — a JSON object,
//! or an event stream of its progress and then the response —; both eras are served, the legacy
//! one in sessions named by `Mcp-Session-Id`. A clean stop ends the endpoint with the listener:
//! every workspace is closed. `--mcp-tools read` serves the read-only profile (D.5), a boundary
//! here, since the MCP token opens nothing else.
//!
//! **The tokens** (D.3; the administrator's decision D119, question 9) are two, each made afresh
//! at every start from 16 bytes of operating-system entropy, here in the command and apart from
//! the image's body (J.9: a supervisor holds them across children), and handed to the doit: the
//! page's, printed once on the serving line as before and, with `--token-file`, written with the
//! URL to that file; and under `--mcp` the MCP token, presented only as `Authorization: Bearer`
//! on `/mcp` and written alone to `--mcp-token-file` (by default
//! `~/.manytalk/tokens/<port>.mcp.token`, outside every project). Each opens its own routes
//! alone. Both files are created afresh, readable by their user alone (mode 0600 on POSIX; a
//! directory made for them 0700), written before the serving line, so that a script that read the
//! line finds them, and removed at a clean stop and at `SIGHUP`, `SIGINT` and `SIGTERM` (below),
//! and before a reader of standard output or standard error that went away ends the process with
//! 141, at whichever write meets it (`crate::output::before_broken_pipe_exit`, which releases the
//! project's lock too; slice WS-K38); standard error names the MCP token's file, never the token.
//! `Host` is checked on every route and `Origin` on `/ws` and `/mcp` (`HttpRequestHandler`).
//!
//! **Supervised under `--project`** (ADR-035 J.6, the administrator's decision D122, J5 (b); slice
//! WS-RJ2): `serve --project --mcp` is a supervisor ([`crate::supervisor::serve_http`]). This
//! process binds the port once and keeps it, with both tokens, their files and the lock, writes the
//! files and prints the serving line once its first child serves, and forwards every connection to
//! the child's private listener — bound by the child's host on 127.0.0.1 at a free port and adopted
//! into the image (`McpHttp serveOn:listenerHandle:…`), each connection greeted first with a secret
//! of the child's, which the parent checks before it forwards a byte. A child that crashes or hangs
//! is killed and a new one recovers the session; the tabs and Claude Code reconnect on the same URL
//! with the same tokens. The child (`MANYTALK_SUPERVISED=serve`, `child`) takes the tokens and the
//! port from its parent's start line, never a command line, and its stop from the parent's word.
//!
//! **The project's lock** (C.3; slice WS-MC3b, n6 of WS-MC3's review; since slice WS-MV5 a marker,
//! ADR-035 K.7, K6 (b)): under every `--project`, `--mcp` or not, the command takes
//! `<dir>/build/mcp.lock` before it builds, as `manytalk mcp --project` does
//! ([`crate::mcp::ProjectLock::take_or_mark`]), so that one process writes a project's sources: a
//! second Claude Code session attaches to this server over HTTP. The lock refuses no start (the
//! administrator's decision D139: "There should be no project lock"): a second `serve --project`
//! or a `manytalk mcp --project` for the project serves it read-only, naming this process — what
//! it is and its port, from `<dir>/build/mcp.writer` — in its banner, `image_info` and every
//! refusal of a write; when this process ends, a read-only process takes writing over (slice
//! WS-MV10, [`crate::takeover`]), else the next start writes. The clean stop releases
//! it, and so do a start that fails and a standard output whose reader went away at the serving
//! line (slice WS-K38); a process that ends otherwise leaves its pid, and the system's lock goes
//! with it.
//!
//! # Connections that send no request (ADR-035 C.5, D.3; slice WS-RJ3)
//!
//! The listener the setup doit binds is held to an admission rule ([`admission_rule`],
//! `mt_net::ServicePool::admit_listens`, set around the doit and cleared after it): its accept
//! answers a connection only once it has sent its request's head, or a line presenting the page's
//! or the MCP token; at most a quarter of what the descriptor limit leaves once 64 are set aside
//! wait for theirs, ten seconds each, the oldest closed first, outside the image — so a local
//! process that opens connections and sends nothing takes neither the descriptors nor the accept.
//! An accept that finds no descriptor free closes a waiting connection for the next one or waits.
//! Under `--project --mcp` the supervisor admits the same way on its held port
//! ([`crate::supervisor::serve_http`]), and its child's private listener needs no rule.
//!
//! # Signals (D134; slice WS-MC3b)
//!
//! The administrator's decision D134: once a token file is to be written, `SIGINT` and `SIGTERM` —
//! and since slice WS-K38 `SIGHUP`, the terminal closed — make the command remove the token files
//! it wrote and still holds — each only while it is still
//! this process's file, holding its token (`mcp::OwnFile`) —, and then end as the signal ended it
//! before: no clean stop, no message, the same status for its parent. Before the first file is
//! written the command starts a watcher thread and installs, with
//! [`mt_platform::on_termination_unless_ignored`], the handler that only sets a flag (D127's
//! `signal`); the watcher looks at the flag every [`TERMINATION_POLL`], removes the files under
//! their list's lock, which it holds to the end so that no file is written after, and calls
//! [`mt_platform::end_by`] — the signal's default disposition put back and the signal sent again by
//! `/bin/kill`, a process; where that cannot run, an exit with 129, 130 or 143, an exit code a
//! parent tells from the signal —, so the process ends at once wherever its main thread is. A
//! signal the process started ignoring stays ignored (a background job of a script has `SIGINT`
//! ignored, and `serve … &` went on serving through it; `nohup manytalk serve …` has `SIGHUP`
//! ignored and goes on serving after its terminal closed). Without a token file — no `--mcp`, no
//! `--token-file` — nothing is caught. On Windows (D139, built by slice WS-MC4) a console's Ctrl-C
//! and Ctrl-Break and its window closed do the same through `SetConsoleCtrlHandler`, and the
//! process ends with `0xC000013A`, the status the console's default handler gave it; a Ctrl-C the
//! process inherited ignored stays ignored, Ctrl-Break never is. `SIGKILL` and a crash still end
//! the process at once and leave the files; since slice WS-K53 each file's holder is recorded in
//! the default token directory, and every start first removes the files of holders that are gone
//! ([`crate::token_holders`]).
//!
//! # Output policy (SECURITY.md)
//!
//! Standard output carries the URL line, which is the one place the token appears, and the
//! hint; everything else goes to standard error. Transcript output is not echoed: browser
//! sessions receive it from the `Transcript` service, and the host keeps no copy
//! ([`crate::host::HostSettings::discard_transcript`]).

use std::io::{BufRead, Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use mt_core::{Format, Pid};
use mt_interp::actors::Undelivered;
use mt_interp::{Run, Step};
use mt_ledger::ActorState;
use mt_process::Termination;
use mt_sched::Clock;

use crate::session::{Outcome, RuntimeOptions, Session, ensure_image};

/// The port `manytalk serve` binds without `--port` (ADR-008).
pub const DEFAULT_PORT: u16 = 8765;

/// How long one slice of the executor runs before the command looks at standard input and the
/// listener actor again.
const SLICE: Duration = Duration::from_millis(100);

/// How long the cancelled connection tasks may take to settle after the listener stopped.
pub const GRACE: Duration = Duration::from_secs(5);

/// Arguments of `manytalk serve`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ServeArgs {
    /// `--image PATH`.
    pub image: Option<PathBuf>,
    /// `--port N`; 0 asks the operating system for a free port.
    pub port: u16,
    /// `--assets-dir DIR`: serve the browser assets from this directory instead of the ones
    /// embedded in the image.
    pub assets_dir: Option<PathBuf>,
    /// `--sources-dir DIR` (ADR-021 D.6): let the image rewrite the Tonel files of this
    /// directory's package directories after the browser's edits.
    pub sources_dir: Option<PathBuf>,
    /// `--open` (ADR-021 G.4): launch the default browser on the printed URL. Off by default; the
    /// URL carries the session token (SECURITY.md), so opening it is opt-in.
    pub open: bool,
    /// The runtime flags; by default [`RuntimeOptions::on_all_cores`] (D269).
    pub runtime: RuntimeOptions,
    /// `--project` and `--kernel` (ADR-035 B): the project's image built afresh and served, the
    /// browser's write-back granted the project's sources root and confined to the application's
    /// packages (B.4, B.5).
    pub project: crate::project::ProjectArgs,
    /// `--token-file FILE` (ADR-035 D.3): the page's URL with its token also written to the file.
    pub token_file: Option<PathBuf>,
    /// `--mcp` (ADR-035 C.5): the MCP endpoint at `/mcp`.
    pub mcp: bool,
    /// `--mcp-token-file FILE` (D.3): where the MCP token goes; by default
    /// [`crate::mcp::default_mcp_token_file`] of the bound port.
    pub mcp_token_file: Option<PathBuf>,
    /// `--mcp-tools all|read` (D.5); `None` when not given (all).
    pub mcp_tools: Option<crate::mcp::ToolProfile>,
    /// `--watch on|off`, `--approval call|task` (ADR-035 K.4 items 5 and 6; slice WS-MV3),
    /// `--approve-in any|browser` (D142; slice WS-MV3b) and `--writer NAME` (D146; slice WS-MV8)
    /// with `--mcp`; `None` when none is given.
    pub mcp_notices: Option<crate::mcp::NoticeOptions>,
}

impl Default for ServeArgs {
    fn default() -> Self {
        ServeArgs {
            image: None,
            port: DEFAULT_PORT,
            assets_dir: None,
            sources_dir: None,
            open: false,
            runtime: RuntimeOptions::on_all_cores(),
            project: crate::project::ProjectArgs::default(),
            token_file: None,
            mcp: false,
            mcp_token_file: None,
            mcp_tools: None,
            mcp_notices: None,
        }
    }
}

/// Launches the platform's default browser on `url` (ADR-021 G.4): on macOS `/usr/bin/open <url>`
/// (`open` detaches the browser and returns at once). The child's standard output and error are
/// discarded so nothing of the browser reaches the serving terminal.
#[cfg(not(windows))]
fn open_in_browser(url: &str) -> std::io::Result<()> {
    let status = std::process::Command::new("/usr/bin/open")
        .arg(url)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()?;
    if status.success() {
        Ok(())
    } else {
        Err(std::io::Error::other(format!(
            "/usr/bin/open exited {status}"
        )))
    }
}

/// Whether `url` is the browser tools' page URL, the one shape `--open` launches (ADR-024 B.3;
/// since slice WS-CC3, its review's m3, on every platform): `http://127.0.0.1:<port>/?token=<32
/// hex digits>`, the port 1 to 65535 in decimal — the URL the image's setup answers, which
/// application code runs before (ADR-035 B.7), so it is checked before any launcher sees it. The
/// shape holds no character outside `[A-Za-z0-9:/?=.]`, so none of `cmd`'s metacharacters can
/// reach `start` on Windows, and no option or other scheme reaches `/usr/bin/open` on macOS.
fn launchable_url(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("http://127.0.0.1:") else {
        return false;
    };
    let Some((port, token)) = rest.split_once("/?token=") else {
        return false;
    };
    (1..=5).contains(&port.len())
        && port.bytes().all(|b| b.is_ascii_digit())
        && port.parse::<u16>().is_ok_and(|port| port != 0)
        && crate::mcp::is_token(token)
}

/// Launches the platform's default browser on `url` (ADR-021 G.4; ADR-024 B.3): on Windows
/// `%SystemRoot%\System32\cmd.exe /d /c start "" <url>` — the absolute path, as macOS names
/// `/usr/bin/open`, so that no `cmd.exe` in the working directory or on `PATH` stands in; `/d`
/// skips the AutoRun commands; `start` hands the URL to the default browser through the shell. A
/// URL [`launchable_url`] refuses is not launched ([`open_browser`] refuses it first). The
/// child's standard output and error are
/// discarded so nothing of the browser reaches the serving terminal.
#[cfg(windows)]
fn open_in_browser(url: &str) -> std::io::Result<()> {
    use std::os::windows::process::CommandExt;
    if !launchable_url(url) {
        return Err(std::io::Error::other(
            "the URL holds a character the browser launch refuses",
        ));
    }
    let system_root =
        std::env::var_os("SystemRoot").map_or_else(|| PathBuf::from(r"C:\Windows"), PathBuf::from);
    let status = std::process::Command::new(system_root.join(r"System32\cmd.exe"))
        .raw_arg(format!("/d /c start \"\" {url}"))
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()?;
    if status.success() {
        Ok(())
    } else {
        Err(std::io::Error::other(format!("cmd.exe exited {status}")))
    }
}

/// The test knob that stands in for the browser (slice WS-CC3): set to a file, `--open` — of
/// `serve` and of `manytalk mcp`, `--browser on` among them — launches nothing and appends the
/// URL it would have opened, one line, to that file (created readable by its user alone; a link
/// or anything but a regular file there is refused), so that a test counts the opens without
/// opening a browser. Read by a debug build alone (`debug_assertions`, the tests' build; the
/// review's m2): the shipped binary has no such knob. Empty is unset.
#[cfg(debug_assertions)]
pub const OPEN_STUB_ENV: &str = "MANYTALK_OPEN_STUB";

/// Launches the default browser on `url` for `--open` (ADR-021 G.4; `serve`'s and, since slice
/// WS-CC3, `manytalk mcp`'s): a URL of any other shape than the page's ([`launchable_url`]) is
/// refused before anything runs, on every platform; then the platform's launcher
/// ([`open_in_browser`]), or in a debug build under [`OPEN_STUB_ENV`] the line appended to the
/// stub's file instead. The URL carries the page's token, and the launcher's argument is visible
/// to local `ps` for a moment (SECURITY.md).
pub(crate) fn open_browser(url: &str) -> std::io::Result<()> {
    if !launchable_url(url) {
        return Err(std::io::Error::other(
            "the URL is not the browser tools' page, http://127.0.0.1:<port>/?token=<32 hex digits>, so nothing was launched",
        ));
    }
    #[cfg(debug_assertions)]
    if let Some(stub) = std::env::var_os(OPEN_STUB_ENV).filter(|value| !value.is_empty()) {
        return record_open(Path::new(&stub), url);
    }
    open_in_browser(url)
}

/// [`OPEN_STUB_ENV`]'s line: `url` appended to `stub`, a file created readable by its user alone;
/// a link or anything but a regular file at the path is refused.
#[cfg(debug_assertions)]
fn record_open(stub: &Path, url: &str) -> std::io::Result<()> {
    if let Ok(meta) = std::fs::symlink_metadata(stub)
        && !meta.file_type().is_file()
    {
        return Err(std::io::Error::other(format!(
            "{OPEN_STUB_ENV} names {}, which is not a regular file",
            stub.display()
        )));
    }
    let mut options = std::fs::File::options();
    options.append(true).create(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(stub)?;
    writeln!(file, "{url}")?;
    file.sync_all()
}

/// Whether `manytalk serve` launches the browser for these arguments (ADR-021 G.4): only with
/// `--open`. Factored out so the decision is unit-tested without launching anything.
fn should_open(args: &ServeArgs) -> bool {
    args.open
}

/// What standard input is, which decides whether it can stop the server (see the module
/// documentation).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StdinKind {
    /// A terminal: a `stop` line or Ctrl-D (end of file) stops the server.
    Terminal,
    /// A pipe or a socket: a `stop` line or the end of the input stops the server.
    Pipe,
    /// `/dev/null`, another character device, a regular file, or no standard input at all:
    /// not watched.
    Ignored,
}

impl StdinKind {
    /// Whether the server watches standard input.
    pub fn is_watched(self) -> bool {
        !matches!(self, StdinKind::Ignored)
    }

    /// The hint printed under the URL.
    pub fn hint(self) -> &'static str {
        match self {
            // ADR-024 B.2: the end-of-input key differs between Windows' consoles.
            StdinKind::Terminal if cfg!(windows) => {
                "type stop to stop the server cleanly; Ctrl-C ends it at once"
            }
            StdinKind::Terminal => {
                "type stop (or press Ctrl-D) to stop the server cleanly; Ctrl-C ends it at once"
            }
            StdinKind::Pipe => {
                "send a line stop (or close standard input) to stop the server cleanly; Ctrl-C ends it at once"
            }
            StdinKind::Ignored => "press Ctrl-C to stop",
        }
    }
}

/// Classifies this process's standard input: a terminal (the standard library's `IsTerminal`,
/// which takes Git Bash's pseudo-terminal for one on Windows), a pipe or socket (Unix file types;
/// on Windows `GetFileType` through the platform crate, ADR-024 B.2), or anything else.
pub fn stdin_kind() -> StdinKind {
    use std::io::IsTerminal;
    let stdin = std::io::stdin();
    if stdin.is_terminal() {
        return StdinKind::Terminal;
    }
    #[cfg(unix)]
    {
        use std::os::fd::AsFd;
        use std::os::unix::fs::FileTypeExt;
        // A duplicate of descriptor 0, closed again when the file is dropped.
        if let Ok(fd) = stdin.as_fd().try_clone_to_owned()
            && let Ok(meta) = std::fs::File::from(fd).metadata()
        {
            let kind = meta.file_type();
            if kind.is_fifo() || kind.is_socket() {
                return StdinKind::Pipe;
            }
        }
    }
    // ADR-024 B.2: a pipe or a socket is FILE_TYPE_PIPE; the `NUL` device (a character device)
    // and a file are ignored, as `/dev/null` and a file are on Unix.
    #[cfg(windows)]
    {
        use std::os::windows::io::AsHandle;
        if mt_platform::file_type(stdin.as_handle()) == mt_platform::FileType::Pipe {
            return StdinKind::Pipe;
        }
    }
    StdinKind::Ignored
}

/// Whether `line` asks the server to stop.
fn is_stop_line(line: &str) -> bool {
    line.trim() == "stop"
}

/// Starts the watcher thread of standard input: the answered flag is set at the first `stop`
/// line or at the end of the input. The thread blocks in its read; it ends with the process.
fn watch_stdin() -> Arc<AtomicBool> {
    let flag = Arc::new(AtomicBool::new(false));
    let set = Arc::clone(&flag);
    let spawned = std::thread::Builder::new()
        .name("serve-stdin".to_string())
        .spawn(move || {
            let stdin = std::io::stdin();
            let mut line = String::new();
            loop {
                line.clear();
                match stdin.lock().read_line(&mut line) {
                    Ok(0) | Err(_) => break,
                    Ok(_) if is_stop_line(&line) => break,
                    Ok(_) if line.trim().is_empty() => {}
                    Ok(_) => {
                        errln!("manytalk serve: type stop (or end the input) to stop the server")
                    }
                }
            }
            set.store(true, Ordering::Release);
        });
    if spawned.is_err() {
        errln!("manytalk serve: cannot watch standard input; press Ctrl-C to stop");
    }
    flag
}

/// A Smalltalk string literal for `text` (quotes doubled).
fn smalltalk_string(text: &str) -> String {
    format!("'{}'", text.replace('\'', "''"))
}

/// A directory as a Smalltalk string literal, or `nil`.
fn directory_literal(dir: Option<&Path>) -> Result<String, String> {
    match dir {
        None => Ok("nil".to_string()),
        Some(dir) => dir
            .to_str()
            .map(smalltalk_string)
            .ok_or_else(|| format!("{} is not valid UTF-8", dir.display())),
    }
}

/// The doit that binds the port and spawns the listener actor — and, with a sources directory,
/// the sources writer actor —, answering `{ reference. url }`. Under a project (ADR-035 B.4) the
/// application's package names follow as a literal Array of Symbols, which confines the writer
/// and the browser's changes to them (B.5). With `token` the page's token is the command's
/// (slice WS-MC3, J.9), a literal of the doit: a compile error names a line and a column, never
/// the source.
fn listener_source(
    port: u16,
    assets_dir: Option<&Path>,
    sources_dir: Option<&Path>,
    application: Option<&[String]>,
    token: Option<&str>,
) -> Result<String, String> {
    let assets = directory_literal(assets_dir)?;
    let sources = directory_literal(sources_dir)?;
    let base =
        format!("WebTools spawnListenerOn: {port} assetsDir: {assets} sourcesDir: {sources}");
    Ok(match (application, token) {
        (None, None) => base,
        (application, None) => format!(
            "{base} applicationPackages: {}",
            crate::mcp::packages_literal(application)
        ),
        (application, Some(token)) => format!(
            "{base} applicationPackages: {} token: {}",
            crate::mcp::packages_literal(application),
            smalltalk_string(token)
        ),
    })
}

/// The doit of `--mcp` (ADR-035 C.5): `McpHttp serveOn:…`, the listener with the route of `/mcp`,
/// the sources writer and the endpoint's carrier, answering `{ carrier. reference. url }`. The
/// port is the one the URL and the `Host` and `Origin` rules name; with a handle, the listener
/// the host bound and adopted, which the image serves instead of binding the port (a supervised
/// child's private listener, `listenerHandle:`; ADR-035 J.6, slice WS-RJ2).
fn mcp_setup_source(
    (port, listener): (u16, Option<u64>),
    assets_dir: Option<&Path>,
    sources_dir: Option<&Path>,
    application: Option<&[String]>,
    tokens: &Tokens,
    profile: crate::mcp::ToolProfile,
    host: &[(&str, String)],
) -> Result<String, String> {
    let assets = directory_literal(assets_dir)?;
    let sources = directory_literal(sources_dir)?;
    let mcp = tokens.mcp.as_deref().unwrap_or("");
    let listener = listener.map_or_else(String::new, |handle| format!(" listenerHandle: {handle}"));
    Ok(format!(
        "McpHttp serveOn: {port}{listener} assetsDir: {assets} sourcesDir: {sources} applicationPackages: {} pageToken: {} mcpToken: {} profile: {} host: {}",
        crate::mcp::packages_literal(application),
        smalltalk_string(&tokens.page),
        smalltalk_string(mcp),
        profile.literal(),
        crate::mcp::host_literal(host)
    ))
}

/// What a served port holds a connection to before it reaches the image (slice WS-RJ3; ADR-035
/// C.5, D.3; `mt_net::admission`): the connections that have sent no request bounded by this
/// process's descriptor limit, read now, and a head that presents the page's or the MCP token
/// admitted at once.
pub(crate) fn admission_rule(tokens: &Tokens) -> mt_net::AdmissionRule {
    mt_net::AdmissionRule::for_descriptors(mt_platform::descriptor_limit()).with_tokens(
        [Some(tokens.page.as_str()), tokens.mcp.as_deref()]
            .into_iter()
            .flatten(),
    )
}

/// The two tokens of ADR-035 D.3, made by the command — apart from the image's body (J.9) — at
/// every start: the page's, and under `--mcp` the MCP token, each 16 bytes of operating-system
/// entropy as 32 hex digits, neither derived from the other. Never printed: [`Tokens`]' `Debug`
/// shows neither.
pub(crate) struct Tokens {
    /// The page's token (ADR-008): the `token` query parameter of the page and `/ws`.
    pub page: String,
    /// The MCP token, presented as `Authorization: Bearer` on `/mcp` alone; `None` without
    /// `--mcp`.
    pub mcp: Option<String>,
}

impl std::fmt::Debug for Tokens {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Tokens { .. }")
    }
}

impl Tokens {
    /// Two fresh tokens, the MCP one with `mcp`.
    pub fn make(mcp: bool) -> Result<Tokens, String> {
        let fresh = || {
            mt_net::entropy::session_token()
                .map_err(|error| format!("cannot draw a token from the operating system: {error}"))
        };
        Ok(Tokens {
            page: fresh()?,
            mcp: if mcp { Some(fresh()?) } else { None },
        })
    }
}

/// The termination flag `SIGHUP`, `SIGINT` and `SIGTERM` set once the handler of
/// [`mt_platform::on_termination_unless_ignored`] is installed, before the first token file is
/// written (the administrator's decision D134; `SIGHUP` since slice WS-K38).
static TERMINATION: AtomicBool = AtomicBool::new(false);

/// How often the termination watcher looks at [`TERMINATION`] (D134): a signal ends the process
/// at most this much later than it did when nothing caught it.
const TERMINATION_POLL: Duration = Duration::from_millis(10);

/// The files' list under its lock, even after a thread that held it panicked.
fn lock_files(files: &Mutex<Vec<crate::mcp::OwnFile>>) -> MutexGuard<'_, Vec<crate::mcp::OwnFile>> {
    files.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The token files of a start (D.3), removed at a clean stop and at a start that fails — and, since
/// the administrator's decision D134, at `SIGINT` and `SIGTERM`, since slice WS-K38 at `SIGHUP` —
/// each only while it is still the
/// file this process wrote, holding its token (the review of slice WS-MC3, m2): a second server
/// given the same path since keeps its own live file. The list is shared with the termination
/// watcher ([`watch_termination`]), which removes the files under the list's lock and ends the
/// process holding it, so that no file is written after the removal.
#[derive(Debug, Default)]
struct TokenFiles {
    files: Arc<Mutex<Vec<crate::mcp::OwnFile>>>,
    /// Whether the first write catches `SIGHUP`, `SIGINT` and `SIGTERM` (D134): the command's files
    /// do; a unit test's do not, so that its process keeps the signals' default.
    catch_signals: bool,
    /// Whether the signals are caught already.
    caught: bool,
    /// Where each file's holder is recorded (slice WS-K53; [`crate::token_holders`]): the default
    /// token directory for the command's files, none for a unit test's.
    records: Option<PathBuf>,
}

impl TokenFiles {
    /// The command's files, whose first write catches `SIGHUP`, `SIGINT` and `SIGTERM` (D134), and
    /// whose holder is recorded in the default token directory (slice WS-K53).
    fn catching_signals() -> TokenFiles {
        TokenFiles {
            catch_signals: true,
            records: crate::token_holders::records_dir(),
            ..TokenFiles::default()
        }
    }

    /// Writes `line` to `path` for `flag` as `kind` and keeps the file for its removal, its holder
    /// recorded (slice WS-K53); a path one of the files written already names is refused, so that
    /// the two tokens never share a file. Before the first file is written the signals are caught,
    /// so that a signal at any moment after it finds the file in the list (D134).
    fn write(
        &mut self,
        path: &Path,
        flag: &str,
        line: &str,
        kind: crate::mcp::Written,
    ) -> Result<(), String> {
        if self.catch_signals && !self.caught {
            self.caught = true;
            self.catch_signals();
        }
        let mut files = lock_files(&self.files);
        if let Some(other) = files
            .iter()
            .find(|file| crate::mcp::same_path(file.path(), path))
        {
            return Err(format!(
                // ADR-035 D.3.
                "{flag} {} is the file of the page's token too ({}): each token has a file of its own",
                path.display(),
                other.path().display()
            ));
        }
        files.push(crate::mcp::OwnFile::write_held(
            path,
            flag,
            line,
            kind,
            self.records.as_deref(),
        )?);
        Ok(())
    }

    /// Removes the files written that are still this process's.
    fn remove(&mut self) {
        for file in lock_files(&self.files).drain(..) {
            file.remove();
        }
    }

    /// D134: on macOS and Linux starts the termination watcher and then installs the handler of
    /// `SIGHUP`, `SIGINT` and `SIGTERM`, which only sets [`TERMINATION`]; the watcher removes the
    /// files and ends the process. A signal the process ignores stays ignored — `manytalk serve …
    /// &` in a script starts with `SIGINT` ignored, `nohup manytalk serve …` with `SIGHUP`, and it
    /// does not end there, as before. The watcher
    /// comes first, so that no signal is caught without one to act on it: a watcher that cannot
    /// start leaves the signals' default. On Windows since slice WS-MC4 (D139) a console's Ctrl-C
    /// and Ctrl-Break and its closed window do the same through `SetConsoleCtrlHandler` — a Ctrl-C
    /// the process inherited ignored stays ignored, Ctrl-Break never is —, and the process ends
    /// with `0xC000013A`, the status the console's default handler gave it.
    fn catch_signals(&self) {
        if !cfg!(any(target_os = "macos", target_os = "linux", windows)) {
            return;
        }
        let files = Arc::clone(&self.files);
        let watcher = std::thread::Builder::new()
            .name("serve-signals".to_string())
            .spawn(move || watch_termination(&files));
        if watcher.is_err() || !mt_platform::on_termination_unless_ignored(&TERMINATION) {
            errln!(
                "manytalk serve: cannot catch {}; {} the process at once and leave the token files",
                crate::output::TERMINATIONS,
                if cfg!(windows) { "it ends" } else { "they end" }
            );
        }
    }
}

/// The termination watcher (the administrator's decision D134): once `SIGHUP`, `SIGINT` or
/// `SIGTERM` has set [`TERMINATION`], removes the token files this process wrote and still holds —
/// under the list's lock, held to the end, so that no file is written after it — and ends the
/// process as the signal ends one that does not catch it ([`mt_platform::end_by`]): the status its
/// parent reads is the one it read before D134, and nothing else is done — no stop, no message.
fn watch_termination(files: &Mutex<Vec<crate::mcp::OwnFile>>) {
    while !TERMINATION.load(Ordering::Acquire) {
        std::thread::sleep(TERMINATION_POLL);
    }
    let mut files = lock_files(files);
    for file in files.drain(..) {
        file.remove();
    }
    let signal =
        mt_platform::last_termination_signal().unwrap_or(mt_platform::TerminationSignal::Interrupt);
    mt_platform::end_by(signal)
}

/// The port of the URL the doit answered, `http://127.0.0.1:<port>/?token=…`.
fn port_of(url: &str) -> Option<u16> {
    url.strip_prefix("http://127.0.0.1:")?
        .split_once('/')?
        .0
        .parse()
        .ok()
}

/// The canonical directory a `flag` grants, which must exist and be a directory.
fn granted_root(flag: &str, dir: &Path) -> Result<PathBuf, String> {
    let root = dir
        .canonicalize()
        .map_err(|error| format!("cannot use {flag} {}: {error}", dir.display()))?;
    if !root.is_dir() {
        return Err(format!(
            "cannot use {flag} {}: not a directory",
            dir.display()
        ));
    }
    Ok(root)
}

/// The canonical assets directory, which must exist and be a directory; the host grants the
/// image read access to it alone ([`crate::host::HostSettings::file_root`]).
fn assets_root(dir: &Path) -> Result<PathBuf, String> {
    granted_root("--assets-dir", dir)
}

/// The canonical sources directory (ADR-021 D.6), which must exist and be a directory; the host
/// grants the image writes of the Tonel files of its package directories and reads of them back
/// ([`crate::host::HostSettings::sources_root`]).
fn sources_root(dir: &Path) -> Result<PathBuf, String> {
    granted_root("--sources-dir", dir)
}

/// The doit that hands the queued unhandled-error reports to the `Transcript` service (ADR-021
/// D.5): one `Transcript show:` of their text, which an `Error` cannot turn into a report of its
/// own.
fn report_source(text: &str) -> String {
    format!(
        "[ Transcript show: {} ] on: Error do: [ :e | e return: nil ]",
        smalltalk_string(text)
    )
}

/// ADR-021 D.5: hands the unhandled-error reports the host queued since the last slice to the
/// `Transcript` service, in a doit process of its own, and forgets the earlier deliveries that
/// have settled. A report that cannot be delivered goes to standard error.
pub(crate) fn deliver_reports(session: &mut Session, deliveries: &mut Vec<Pid>) {
    deliveries.retain(|pid| {
        session.forget(*pid);
        session.sched.slot(*pid).is_some()
    });
    let Some(text) = session.reports.pending.borrow_mut().take() else {
        return;
    };
    let spawned = session
        .compile(&report_source(&text))
        .map_err(|error| error.to_string())
        .and_then(|method| {
            session
                .spawn_eval(method)
                .map_err(|error| error.to_string())
        });
    match spawned {
        Ok(pid) => deliveries.push(pid),
        Err(error) => {
            err!("{text}");
            errln!("manytalk serve: the report above could not reach the Transcript ({error})");
        }
    }
}

/// The reports still queued when the server stops go to standard error: no Transcript tool is
/// left to show them.
pub(crate) fn flush_reports(session: &Session) {
    session.settings.report_to_transcript.set(false);
    if let Some(text) = session.reports.pending.borrow_mut().take() {
        err!("{text}");
    }
}

/// Runs the command.
pub fn run(args: &ServeArgs) -> ExitCode {
    // ADR-035 J.6 (slice WS-RJ2): a supervised child serves the body alone, behind its parent's
    // held port.
    if crate::supervisor::child_role() == Some(crate::supervisor::Role::Serve) {
        return child(args);
    }
    match serve(args) {
        Ok(code) => code,
        Err(message) => {
            errln!("manytalk serve: {message}");
            ExitCode::from(1)
        }
    }
}

/// How the serving loop ended.
enum Ended {
    /// The listener actor terminated (a clean stop).
    Stopped,
    /// The listener actor is still accepting but has nothing to do: its serving chain ended.
    Broken,
    /// The executor reported a deadlock, a fatal error or quiescence with the listener alive.
    Failed(String),
}

fn serve(args: &ServeArgs) -> Result<ExitCode, String> {
    // Slice WS-K53: the token files of servers that ended without their stop — killed, crashed —
    // go first, so that a dead one at this start's own path is gone before it is checked.
    crate::token_holders::sweep_at_start("serve");
    // A file the command would replace is one it wrote there, or an empty one (as `manytalk
    // mcp`'s, its review's n4).
    if let Some(path) = &args.token_file {
        crate::mcp::replaceable(path, "--token-file", crate::mcp::Written::TokenFile)?;
    }
    if let Some(path) = &args.mcp_token_file {
        crate::mcp::replaceable(path, "--mcp-token-file", crate::mcp::Written::McpToken)?;
        if args
            .token_file
            .as_deref()
            .is_some_and(|page| crate::mcp::same_path(page, path))
        {
            return Err(format!(
                // ADR-035 D.3.
                "--token-file and --mcp-token-file name the same file, {}: each token has a file of its own",
                path.display()
            ));
        }
    }
    // The front (ADR-035 J.9): what a supervisor would hold across the image's restarts — both
    // tokens (D.3), made here, apart from the image's body, the files they are written to and,
    // under `--project --mcp`, the project's lock.
    let tokens = Tokens::make(args.mcp)?;
    let project = crate::project::resolve(&args.project)?;
    // C.3's lock (slice WS-MC3b; n6 of WS-MC3's review), since slice WS-MV5 a marker taken under
    // every `--project`, a browser-only server's included, that refuses no start (ADR-035 K.7,
    // K6 (b); the administrator's decisions D139 and D140): the process that takes it writes the
    // project — a second Claude Code session attaches to it —, one that finds it held serves the
    // project read-only, naming the writer, and keeps no journal.
    let (lock, read_only) = match &project {
        Some(project) => match crate::mcp::ProjectLock::take_or_mark(
            &project.project.dir.join("build"),
            "serve",
        )? {
            crate::mcp::Floor::Writer(lock) => {
                lock.describe(if args.mcp {
                    "manytalk serve --mcp, starting"
                } else {
                    "manytalk serve, the browser tools, starting"
                });
                (Some(lock), None)
            }
            crate::mcp::Floor::ReadOnly(writer) => {
                errln!(
                    "manytalk serve: {writer} writes this project; this process serves it read-only: it browses, evaluates and tests, and refuses every write"
                );
                (None, Some(writer))
            }
        },
        None => (None, None),
    };
    if let Some(project) = &project {
        // The writer removes the temporaries an interrupted write left (C.3) and the images of
        // read-only processes that are gone, as `manytalk mcp` does; a read-only process removes
        // no file but its own image (the review of slice WS-MV5, n3).
        if lock.is_some() {
            crate::mcp::remove_readonly_leftovers(&project.project.dir.join("build"), "serve");
            for removed in crate::mcp::remove_leftover_temporaries(&project.project.sources_root())
            {
                errln!(
                    "manytalk serve: removed {}, a temporary file an interrupted write left",
                    removed.display()
                );
            }
        }
    }
    let mut files = TokenFiles::catching_signals();
    // A reader of standard output or standard error that goes away from here on ends the process
    // only after the token files are removed and the lock released (slice WS-K38, its review's
    // n1): any `errln!` of the serving path may meet it — the MCP token's note, the `stopped` line,
    // a report the Transcript could not take —, on any thread.
    let lock = Arc::new(Mutex::new(lock));
    {
        let (files, lock) = (Arc::clone(&files.files), Arc::clone(&lock));
        crate::output::before_broken_pipe_exit(Some(Box::new(move || {
            for file in lock_files(&files).drain(..) {
                file.remove();
            }
            release(&lock);
        })));
    }
    // ADR-035 J.6 (J5 (b); slice WS-RJ2): `--project --mcp` is supervised — this process holds the
    // port, both tokens, their files and the marker, and its child serves the image, told by its
    // start line whether it writes (the batch's seam with WS-MV5, fail-safe).
    let result = if project.is_some() && args.mcp {
        supervised(
            args,
            project.as_ref(),
            read_only.as_deref(),
            &tokens,
            &mut files,
        )
    } else {
        serve_with(
            args,
            project.as_ref(),
            read_only.as_deref(),
            &tokens,
            &mut files,
            Serving::Alone(&lock),
        )
    };
    // A start that failed leaves no token file behind; a clean stop removes them too, and so does
    // a serving line whose reader went away (slice WS-K38); each releases the lock when there is
    // one.
    files.remove();
    release(&lock);
    crate::output::before_broken_pipe_exit(None);
    result
}

/// Releases the project's lock once, when there is one: taken out of its cell first, so that a
/// message of the release that meets a broken standard error finds the cell free.
fn release(lock: &Mutex<Option<crate::mcp::ProjectLock>>) {
    let held = lock.lock().unwrap_or_else(PoisonError::into_inner).take();
    if let Some(held) = held {
        held.release();
    }
}

/// What a `manytalk serve` that writes a project on `port` says of itself in `mcp.writer` (slice
/// WS-MV5), for a read-only process to name: with `mcp`, how to attach to its server.
fn writer_description(mcp: bool, port: u16) -> String {
    if mcp {
        format!(
            "manytalk serve --mcp on port {port}: attach to its server to write (http://127.0.0.1:{port}/mcp; manytalk mcp header --port {port} gives its MCP token)"
        )
    } else {
        format!("manytalk serve on port {port}, the browser tools: write in its page, or stop it")
    }
}

/// The writer's description for a read-only second process, under `writer`'s build directory
/// (WS-MV5), the token files of `tokens` for `port` and `url`, written into `files` (D.3), the MCP
/// token's file named on standard error, then the serving line with `stdin`'s hint and, with `--open`, the
/// browser: what the command announces once the image serves — by the body itself, or under
/// supervision by the parent once its child is ready (ADR-035 J.6, slice WS-RJ2). Answers the
/// exit code of a standard output whose reader went away at the serving line.
fn announce(
    args: &ServeArgs,
    tokens: &Tokens,
    port: u16,
    url: &str,
    stdin: StdinKind,
    files: &mut TokenFiles,
    writer: Option<&Path>,
) -> Result<Option<ExitCode>, String> {
    // The writer says how to reach it, in `<build>/mcp.writer`, for a second process that serves
    // the project read-only (ADR-035 K6 (b); slice WS-MV5): attach to this server.
    if let Some(build) = writer {
        crate::mcp::describe_writer(build, &writer_description(args.mcp, port));
    }
    if let Some(path) = &args.token_file {
        files.write(path, "--token-file", url, crate::mcp::Written::TokenFile)?;
    }
    if let Some(token) = &tokens.mcp {
        let path = match &args.mcp_token_file {
            Some(path) => path.clone(),
            None => {
                let path = crate::mcp::default_mcp_token_file(port).ok_or_else(|| {
                    "no home directory for the MCP token's file: name one with --mcp-token-file"
                        .to_string()
                })?;
                crate::mcp::replaceable(&path, "--mcp-token-file", crate::mcp::Written::McpToken)?;
                path
            }
        };
        files.write(
            &path,
            "--mcp-token-file",
            token,
            crate::mcp::Written::McpToken,
        )?;
        errln!(
            "manytalk serve: the MCP endpoint serves http://127.0.0.1:{port}/mcp; its token is in {}",
            path.display()
        );
    }
    {
        // A reader of standard output that went away ends the server quietly with the status of
        // slice WS-K7 (`crate::output`), here through the command's own return, so that the token
        // files are removed and, under `--project --mcp`, the project's lock released (slice
        // WS-K38); any other failure is the start's error, as before.
        let mut out = std::io::stdout().lock();
        let written = writeln!(out, "serving {url}")
            .and_then(|()| writeln!(out, "{}", stdin.hint()))
            .and_then(|()| out.flush());
        drop(out);
        match written {
            Err(error) if crate::output::reader_gone(&error) => {
                return Ok(Some(ExitCode::from(
                    crate::output::BROKEN_PIPE_STATUS as u8,
                )));
            }
            written => written.map_err(|error| error.to_string())?,
        }
    }
    // `--open` (ADR-021 G.4; off by default): launch the default browser on the printed URL, after
    // the `serving …` line so the token is on standard output first. The URL carries the token and
    // `open`'s argument is visible to local `ps` for a moment — the terminal's trust domain
    // (SECURITY.md) — so it is opt-in. A launch failure is a note on standard error, not an error:
    // the printed URL is opened by hand as without the flag. Under supervision (`serve --project
    // --mcp`) this runs once, for the first child that serves: a restarted child keeps the URL.
    if should_open(args)
        && let Err(error) = open_browser(url)
    {
        errln!("manytalk serve: could not open the browser ({error}); open the URL above yourself");
    }
    Ok(None)
}

/// `serve --project --mcp` supervised (ADR-035 J.6, J5 (b); slice WS-RJ2): this process binds the
/// port once and holds it, with both tokens, their files and the lock, across every restart of the
/// child that serves the image ([`crate::supervisor::serve_http`]); it announces the URL once the
/// first child is ready, and a `stop` line or the end of a watched standard input stops the child.
fn supervised(
    args: &ServeArgs,
    project: Option<&crate::project::ResolvedProject>,
    read_only: Option<&str>,
    tokens: &Tokens,
    files: &mut TokenFiles,
) -> Result<ExitCode, String> {
    let build = project.map(|p| p.project.dir.join("build"));
    let listener = std::net::TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, args.port))
        .map_err(|_| port_refusal(args.port, "--port"))?;
    let port = listener
        .local_addr()
        .map_err(|error| error.to_string())?
        .port();
    let url = format!("http://127.0.0.1:{port}/?token={}", tokens.page);
    let stdin = stdin_kind();
    // The batch's seam with WS-MV5, fail-safe: the parent took the marker and decided; its child
    // writes only when the start line says so (`crate::supervisor::floor_fields`).
    let mut start = vec![
        ("port".to_string(), crate::journal::Value::count(port)),
        (
            "tokens".to_string(),
            crate::journal::Value::object([
                ("page", crate::journal::Value::str(&tokens.page)),
                (
                    "mcp",
                    tokens
                        .mcp
                        .as_deref()
                        .map_or(crate::journal::Value::Null, crate::journal::Value::str),
                ),
            ]),
        ),
    ];
    start.extend(crate::supervisor::floor_fields(read_only));
    let writer = build.clone().filter(|_| read_only.is_none());
    // ADR-035 K.7 (slice WS-MV10): a read-only parent watches the marker, to take writing over
    // when the writer ends; its child opens the journal as the take-over's.
    let floor = project.zip(read_only).map(|(project, words)| {
        crate::takeover::FloorWatch::new(
            project.project.dir.join("build"),
            project.project.sources_root(),
            "serve",
            words.to_string(),
            writer_description(true, port),
        )
    });
    crate::supervisor::serve_http(
        listener,
        start,
        build,
        tokens.mcp.clone(),
        admission_rule(tokens),
        floor,
        || {
            Ok(
                match announce(args, tokens, port, &url, stdin, files, writer.as_deref())? {
                    Some(code) => crate::supervisor::Announced::End(code),
                    None => {
                        crate::supervisor::Announced::Serving(stdin.is_watched().then(watch_stdin))
                    }
                },
            )
        },
    )
}

/// A supervised child's run (ADR-035 J.6; slice WS-RJ2): the body behind its parent's held port —
/// the tokens and the port from the start line, never a command line —, no lock, no token file,
/// no serving line, its stop the parent's.
fn child(args: &ServeArgs) -> ExitCode {
    let link = match crate::supervisor::child_start(None) {
        Ok(link) => link,
        Err(message) => {
            errln!("manytalk serve: {message}");
            return ExitCode::from(1);
        }
    };
    let start = &link.start;
    let text = |value: Option<&crate::journal::Value>| {
        value
            .and_then(crate::journal::Value::as_str)
            .map(str::to_string)
    };
    let tokens = start.get("tokens");
    let (Some(page), Some(port), Some(expect), Some(greeting)) = (
        text(tokens.and_then(|t| t.get("page"))),
        start
            .get("port")
            .and_then(crate::journal::Value::as_int)
            .and_then(|port| u16::try_from(port).ok()),
        text(start.get("expect")),
        text(start.get("greeting")),
    ) else {
        errln!("manytalk serve: the supervisor's start line is incomplete");
        return ExitCode::from(1);
    };
    let tokens = Tokens {
        page,
        mcp: text(tokens.and_then(|t| t.get("mcp"))),
    };
    let project = match crate::project::resolve(&args.project) {
        Ok(project) => project,
        Err(message) => {
            errln!("manytalk serve: {message}");
            return ExitCode::from(1);
        }
    };
    let context = ServeChild {
        port,
        expect: expect.into_bytes(),
        greeting: greeting.into_bytes(),
        ready: crate::supervisor::ReadyExtra::default(),
        stop: Arc::clone(&link.control.stop),
        out: link.out.clone(),
        progress: Arc::new(crate::mcp::HostProgress::default()),
        restarted: crate::supervisor::restarted_word(start),
        floor: link.control.floor.clone(),
        requests: Arc::clone(&link.control.requests),
    };
    // Health from the child's first moment — the journal's recovery, the build and the load
    // included —, as `manytalk mcp`'s child reports it (the review's M3).
    crate::supervisor::report_health(&context.out, &context.progress, Arc::clone(&context.ready));
    // Fail-safe: read-only unless the start line says, explicitly, that this child writes (the
    // parent holds the marker; WS-MV5's K6 (b)).
    let read_only = project
        .as_ref()
        .and_then(|_| crate::supervisor::read_only_word(start));
    let result = serve_with(
        args,
        project.as_ref(),
        read_only.as_deref(),
        &tokens,
        &mut TokenFiles::default(),
        Serving::Child(&context),
    );
    context.progress.enter(crate::mcp::Phase::Stopped);
    let code = match result {
        Ok(code) => code,
        Err(message) => {
            errln!("manytalk serve: {message}");
            ExitCode::from(1)
        }
    };
    link.out.control(&crate::journal::Value::object([(
        "stopped",
        crate::journal::Value::object([(
            "clean",
            crate::journal::Value::Bool(code == ExitCode::SUCCESS),
        )]),
    )]));
    code
}

/// A supervised child's part of [`serve_with`] (ADR-035 J.6; slice WS-RJ2): the private
/// listener's greeting and the port its parent holds, the stop its parent tells, its progress for
/// the parent's watchdog, why it restarted.
struct ServeChild {
    /// The parent's port, which the URL and the `Host` and `Origin` rules name.
    port: u16,
    /// What a connection to the private listener must send first: the parent's secret.
    expect: Vec<u8>,
    /// What the private listener then sends it: the child's greeting.
    greeting: Vec<u8>,
    /// What the `ready` line carries beside the unit: the private port, set before it serves.
    ready: crate::supervisor::ReadyExtra,
    /// Set by the parent's `stop` line, or the end of the pipe.
    stop: Arc<AtomicBool>,
    /// The child's standard output, framed.
    out: crate::supervisor::FramedOut,
    /// The body's progress.
    progress: Arc<crate::mcp::HostProgress>,
    /// The host's word `restarted`, after a restart.
    restarted: Option<String>,
    /// The parent's word on the floor (ADR-035 K.7; slice WS-MV10).
    floor: crate::takeover::FloorFeed,
    /// The parent's word on the `POST /mcp` requests the image owes an answer (ADR-032 E.10;
    /// slice WS-K92): the idle trigger's "request in progress".
    requests: Arc<std::sync::atomic::AtomicUsize>,
}

/// How [`serve_with`] serves: alone — the command's own process, holding the project's lock in
/// the cell it shares with the command's stop, into which a take-over puts the lock it took
/// (slice WS-MV10) —, or as a supervised child.
#[derive(Clone, Copy)]
enum Serving<'a> {
    /// The command's own process.
    Alone(&'a Mutex<Option<crate::mcp::ProjectLock>>),
    /// A supervised child.
    Child(&'a ServeChild),
}

/// Why nothing can listen on `port` of 127.0.0.1, in one line that says what to do; `option` is the one
/// that chooses the port. The image's own error has no more than the port, so the system is asked again.
/// A `ManyTalk` that has the port is told from another program by its answer to a request without a token.
pub(crate) fn port_refusal(port: u16, option: &str) -> String {
    let address = crate::host::loopback(port);
    let step = Duration::from_millis(300);
    let begin = format!("cannot listen on port {port}");
    if let Ok(mut stream) = std::net::TcpStream::connect_timeout(&address, step) {
        let ask = format!("GET / HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n");
        let mut answer = Vec::new();
        if stream.set_read_timeout(Some(step)).is_ok()
            && stream.set_write_timeout(Some(step)).is_ok()
            && stream.write_all(ask.as_bytes()).is_ok()
        {
            // Whatever has come when the server ends its answer, or stops sending: a page has more.
            let _ = stream.take(4096).read_to_end(&mut answer);
        }
        return if String::from_utf8_lossy(&answer).contains(TOKEN_REQUIRED) {
            format!(
                "{begin}: another ManyTalk has it already. Go on in its page, whose address is in the terminal where it runs, or add `{option} 0` to start a second one"
            )
        } else {
            format!("{begin}: another program has it. Add `{option} 0` to take a free port")
        };
    }
    match std::net::TcpListener::bind(address) {
        Err(error) if error.kind() == std::io::ErrorKind::PermissionDenied => format!(
            "{begin}: the system keeps this port for itself. Add `{option} 0` to take a free one"
        ),
        Err(error) => format!("{begin}: {error}. Add `{option} 0` to take a free one"),
        Ok(_) => format!("{begin}. Try again, or add `{option} 0` to take a free one"),
    }
}

/// What the image's server answers to a request for its page without a token (`WebTools`).
const TOKEN_REQUIRED: &str = "a valid session token is required";

/// The setup doit has ended, whose reports waited for this ([`HostSettings::report_to_transcript`]):
/// writes them to standard error and answers whether the port was what failed, `port` of 127.0.0.1.
/// That report has a stack the user can do nothing with, so it is left out ([`port_refusal`]).
///
/// [`HostSettings::report_to_transcript`]: crate::host::HostSettings::report_to_transcript
pub(crate) fn port_refused_in_setup(session: &Session, port: Option<u16>) -> bool {
    session.settings.report_to_transcript.set(false);
    let mut pending = session.reports.pending.borrow_mut();
    let waiting = pending.reports.len();
    if let Some(port) = port {
        let refused = format!("Unhandled NetError: cannot listen on 127.0.0.1 port {port}\n");
        (pending.reports).retain(|report| !report.starts_with(&refused));
    }
    let left_out = pending.reports.len() < waiting;
    if let Some(text) = pending.take() {
        err!("{text}");
    }
    left_out
}

/// The body: builds or finds the image, loads it, runs the setup doit with `tokens`, writes the
/// token files into `files` once the port is known, and serves until the listener stops. With
/// `read_only`, the process that writes the project in words (ADR-035 K.7, K6 (b); slice
/// WS-MV5), it serves the project read-only: no journal, an image of its own, every write into
/// the sources root refused, and `image_info` and the page say so. As a supervised child
/// (`child`) it binds a private listener instead, writes no file and prints no line: its parent
/// holds the port and announces it.
fn serve_with(
    args: &ServeArgs,
    project: Option<&crate::project::ResolvedProject>,
    read_only: Option<&str>,
    tokens: &Tokens,
    files: &mut TokenFiles,
    serving: Serving<'_>,
) -> Result<ExitCode, String> {
    let (child, lock_cell) = match serving {
        Serving::Alone(cell) => (None, Some(cell)),
        Serving::Child(child) => (Some(child), None),
    };
    let progress = child.map(|child| Arc::clone(&child.progress));
    let phase = |phase: crate::mcp::Phase| {
        if let Some(progress) = &progress {
            progress.enter(phase);
        }
    };
    let assets_root = args.assets_dir.as_deref().map(assets_root).transpose()?;
    // ADR-035 B.5: under a project the grant is the project's sources root, confined by the host
    // as `--sources-dir` is, and the image is told the application's packages (B.4).
    let sources_root = match project {
        Some(project) => Some(sources_root(&project.project.sources_root())?),
        None => args.sources_dir.as_deref().map(sources_root).transpose()?,
    };
    // ADR-035 J.3, J.4 (slice WS-RJ1): under `--project --mcp` the project's change journal,
    // opened — a session a crash left recovered — before the build (`crate::journal`).
    let journal = match (project, args.mcp, read_only) {
        (Some(project), true, None) => crate::journal::open_for(project, "serve"),
        _ => None,
    };
    if let Some(progress) = &progress {
        progress.recovered_to(
            journal
                .as_ref()
                .and_then(|journal| journal.recovered_unit()),
        );
    }
    phase(crate::mcp::Phase::Building);
    // ADR-035 K.7, K.8 (slice WS-MV5): the files' bases, read right before the build reads them
    // (under `--sources-dir`, before the image is loaded): every write of the image's is compared
    // with them, and the poll lists the files that differ.
    let sources = sources_root
        .as_deref()
        .map(|root| {
            crate::sources::Sources::take(root, read_only.map(str::to_string)).map(Arc::new)
        })
        .transpose()?;
    let image = match (project, read_only) {
        (Some(project), None) => crate::project::build_for(project, "serve")?,
        (Some(project), Some(_)) => crate::project::build_for_at(
            project,
            "serve",
            &crate::project::readonly_image(project),
        )?,
        (None, _) => ensure_image(args.image.as_deref(), "serve")?,
    };
    // A read-only process's own image goes with its stop (slice WS-MV5).
    let _own_image = read_only
        .and(project)
        .map(|_| crate::mcp::OwnImage(image.clone()));
    // Sleeps in real time (ADR-011 notes "WS-K3"): the listener's accept is always pending,
    // and the virtual clock advances only when no service operation is.
    // ADR-032 E.10 (slice WS-K92): the idle trigger on by default, the image waiting for its
    // requests in real time.
    let options = RuntimeOptions {
        clock: Clock::Monotonic,
        idle_default: true,
        ..args.runtime.clone()
    };
    // Whoever watches a supervised child starts the next one.
    let _word = child.is_none().then(|| {
        crate::session::WordAtAPanic::new(
            "manytalk serve: start it again. The project's files, a saved image and the change journal are as the \
             last save left them; what was in this process alone is gone",
        )
    });
    phase(crate::mcp::Phase::Loading);
    let mut session = match Session::open_with(&image, false, &options) {
        Ok(session) => session,
        Err(error) => {
            errln!("manytalk serve: {error}");
            return Ok(error.exit_code());
        }
    };
    if let Some(progress) = &progress {
        progress.watch_heap(session.heap.shared());
    }
    session.warn_if_pre_boot("serve");
    session.settings.discard_transcript.set(true);
    *session.settings.file_root.borrow_mut() = assets_root.clone();
    *session.settings.sources_root.borrow_mut() = sources_root.clone();
    // The floor's word may change while the image serves (slice WS-MV10): the host's bases kept.
    let floor_sources = sources.clone();
    *session.settings.sources.borrow_mut() = sources;
    *session.settings.journal.borrow_mut() = journal;

    let application = project.map(|p| p.application.as_slice());
    let source = if args.mcp {
        let mut host: Vec<(&str, String)> = vec![
            ("release", env!("CARGO_PKG_VERSION").to_string()),
            ("imageFormat", mt_heap::FORMAT_VERSION.to_string()),
            ("bytecode", mt_bytecode::BYTECODE_VERSION.to_string()),
            ("transport", "http".to_string()),
        ];
        if let Some(project) = project {
            host.push(("project", project.project.name().to_string()));
        }
        if let Some(root) = &sources_root {
            host.push(("sourcesRoot", root.display().to_string()));
        }
        if let Some(writer) = read_only {
            host.push(("readOnly", writer.to_string()));
        }
        host.extend(args.mcp_notices.clone().unwrap_or_default().host_pairs());
        // A supervised child: the private listener bound here and adopted, its port the parent's
        // (ADR-035 J.6; slice WS-RJ2).
        let adopted = match child {
            Some(child) => {
                if let Some(restarted) = &child.restarted {
                    host.push(("restarted", restarted.clone()));
                }
                let private = std::net::TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0))
                    .map_err(|error| {
                        format!("cannot bind the image's private listener: {error}")
                    })?;
                let (handle, private_port) = session.adopt_listener(
                    private,
                    Some(mt_net::Handshake::new(
                        child.expect.clone(),
                        child.greeting.clone(),
                    )),
                )?;
                child
                    .ready
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .push((
                        "privatePort".to_string(),
                        crate::journal::Value::count(private_port),
                    ));
                Some((handle, child.port))
            }
            None => None,
        };
        mcp_setup_source(
            (
                adopted.map_or(args.port, |(_, port)| port),
                adopted.map(|(handle, _)| handle),
            ),
            assets_root.as_deref(),
            sources_root.as_deref(),
            application,
            tokens,
            args.mcp_tools.unwrap_or_default(),
            &host,
        )?
    } else {
        listener_source(
            args.port,
            assets_root.as_deref(),
            sources_root.as_deref(),
            application,
            Some(&tokens.page),
        )?
    };
    let package = if args.mcp { "Mcp-Server" } else { "Web-Tools" };
    let method = session
        .compile(&source)
        .map_err(|error| format!("{error} (does the image contain the {package} package?)"))?;
    // Slice WS-RJ3 (ADR-035 C.5, D.3): the port the doit binds answers a connection only once it
    // sent its request, and the connections that have not are bounded by the descriptor limit
    // (`mt_net::admission`); the listeners the image binds later are left as they were. A
    // supervised child's private listener takes only its parent's connections, which the parent
    // admitted (`crate::supervisor::serve_http`). Set before the doit is admitted: another worker
    // of the parallel executor may bind the port right after that.
    if child.is_none() {
        session.admit_listens(Some(admission_rule(tokens)));
    }
    session.settings.report_to_transcript.set(true);
    let pid = session
        .spawn_eval(method)
        .map_err(|error| error.to_string())?;
    let ran = session.run_bounded(pid);
    session.admit_listens(None);
    let port_refused = port_refused_in_setup(&session, Some(args.port));
    let pair = match ran {
        Outcome::Step(Step::Done(pair)) => pair,
        _ if port_refused => return Err(port_refusal(args.port, "--port")),
        other => return Err(format!("the server could not start: {}", describe(&other))),
    };
    let slots = |i: usize| {
        (pair.is_reference()
            && session.heap.format(pair) == Format::Pointers
            && session.heap.len(pair) > i)
            .then(|| session.heap.slot(pair, i))
    };
    // `{ reference. url }`, or under --mcp `{ carrier. reference. url }`.
    let first = usize::from(args.mcp);
    let carrier = if args.mcp { slots(0) } else { None };
    let (Some(reference), Some(url)) = (slots(first), slots(first + 1)) else {
        return Err("the server could not start: no listener reference and URL".to_string());
    };
    if !(url.is_reference() && session.heap.format(url) == Format::Bytes) {
        return Err("the server could not start: the URL is not text".to_string());
    }
    let url = String::from_utf8_lossy(session.heap.bytes(url)).into_owned();
    let Some(listener) = session.interp.actor_of_reference(&session.heap, reference) else {
        return Err("the server could not start: no listener actor".to_string());
    };
    // The reference is pinned so that the collections of the following slices update it in
    // place; the ActorId (slot and generation) names the listener until its record is
    // reclaimed, after which it names nobody — the loop below then sees no record: stopped.
    let pin = session.interp.pinned().len();
    session.interp.pinned().push(reference);
    // Under --mcp the doit's process, re-armed with the carrier's `serve`, is the endpoint's: the
    // endpoint and its workspaces are that process's (ADR-035 C.5, as `manytalk mcp` does).
    let endpoint = match carrier {
        Some(carrier) => {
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
            session
                .executor()
                .readmit(process)
                .map_err(|error| error.to_string())?;
            Some(pid)
        }
        None => None,
    };
    // The token files (D.3), before the serving line, so that a script that read it finds them;
    // a supervised child's parent writes them and prints the line (ADR-035 J.6, slice WS-RJ2).
    // A supervised child never asks what its standard input is: its demultiplexer reads the
    // parent's pipe, and on Windows a query of a pipe's handle waits behind the synchronous read
    // pending on it — the child hung there before it served (slice WS-MC4).
    let stdin = child.is_none().then(stdin_kind);
    // ADR-035 K.7 (slice WS-MV10): a read-only server of its own process watches the marker, to
    // take writing over when the writer ends (a supervised child's parent watches it instead).
    let mut floor_watch = None;
    if let Some(stdin) = stdin {
        let port = port_of(&url)
            .ok_or_else(|| "the server could not start: no port in its URL".to_string())?;
        floor_watch = project.zip(read_only).map(|(project, words)| {
            crate::takeover::FloorWatch::new(
                project.project.dir.join("build"),
                project.project.sources_root(),
                "serve",
                words.to_string(),
                writer_description(args.mcp, port),
            )
        });
        // The writer says how to reach it, for a second process that serves the project
        // read-only (ADR-035 K6 (b); slice WS-MV5): attach to this server.
        let writes = project
            .filter(|_| read_only.is_none())
            .map(|project| project.project.dir.join("build"));
        if let Some(code) = announce(args, tokens, port, &url, stdin, files, writes.as_deref())? {
            return Ok(code);
        }
    }
    let stop = match child {
        // The parent's `stop` line, or the end of its pipe.
        Some(child) => Some(Arc::clone(&child.stop)),
        None => stdin.is_some_and(StdinKind::is_watched).then(watch_stdin),
    };
    phase(crate::mcp::Phase::Serving);
    // ADR-021 D.5: from now on an unhandled error's report goes to the Transcript tool.
    session.settings.report_to_transcript.set(true);

    let mut stop_sent = false;
    let mut deliveries = Vec::new();
    let mut writes = read_only.is_none();
    let ended = loop {
        let state = session.interp.ledger.with_actor(listener, |record| {
            (
                record.state,
                record.active.is_none() && record.queue.is_empty(),
            )
        });
        match state {
            None | Some((ActorState::Terminated, _)) => break Ended::Stopped,
            Some((ActorState::Accepting, true)) => break Ended::Broken,
            Some(_) => {}
        }
        if !stop_sent
            && stop
                .as_ref()
                .is_some_and(|flag| flag.load(Ordering::Acquire))
        {
            let reference = session.interp.pinned_roots()[pin];
            match session.executor().send_to_actor(reference, "stop", &[]) {
                // Accepted, or the actor is closing already and its own turns finish the stop.
                Ok(Ok(())) | Ok(Err(Undelivered::Unavailable)) => {
                    stop_sent = true;
                    // What the stop says of the files that it could not write (`HttpServer >> writeOwed`):
                    // no page is left to show the Transcript.
                    session.settings.transcript_to_stderr.set(true);
                    phase(crate::mcp::Phase::Stopping);
                }
                // The ledger had no record left: try again after the next slice.
                Ok(Err(_)) => {}
                Err(error) => break Ended::Failed(format!("cannot send #stop: {error}")),
            }
        }
        // ADR-032 E.10 (slice WS-K92): a supervised child's requests in progress, the parent's
        // word, for the idle trigger, between two slices.
        if let Some(child) = child {
            session
                .sched
                .set_requests_in_progress(child.requests.load(Ordering::Acquire));
        }
        let ran = session
            .executor()
            .run_all_until(None, Some(Instant::now() + SLICE));
        if let Some(progress) = &progress {
            progress.slice_ended(session.heap.collections());
        }
        // ADR-035 K.7 (slice WS-MV10): the floor's word, between two slices — the parent's, or
        // this process's own try of the marker.
        if !stop_sent {
            take_floor(
                args,
                project,
                &mut writes,
                floor_sources.as_ref(),
                &session,
                child,
                lock_cell,
                &mut floor_watch,
            );
        }
        match ran {
            Run::Timeout | Run::Done(_) => {}
            // While the listener serves, its turn waits on a service, so nothing is reported;
            // once it has terminated, work an evaluation left parked for good (a request cycle
            // between actors, say) is reported as a deadlock. That is not the server's end.
            Run::Deadlock(report) => {
                let terminated = session
                    .interp
                    .ledger
                    .with_actor(listener, |record| record.state == ActorState::Terminated)
                    .unwrap_or(true);
                if terminated {
                    break Ended::Stopped;
                }
                break Ended::Failed(report);
            }
            Run::Error(error) => break Ended::Failed(format!("fatal interpreter error: {error}")),
            other => break Ended::Failed(format!("the server loop ended: {other:?}")),
        }
        deliver_reports(&mut session, &mut deliveries);
    };

    // The stop's grace from here on: no slice deadline for a supervised child's watchdog.
    phase(crate::mcp::Phase::Stopping);
    // Under --mcp the listener's stop put the end of serving on the endpoint's inbox: the endpoint
    // closes every workspace and its process ends (C.5), within the grace.
    let endpoint_failed = match (endpoint, &ended) {
        (Some(pid), Ended::Stopped) => match session.run(pid, None, Some(Instant::now() + GRACE)) {
            Outcome::Step(Step::Done(_)) => None,
            other => Some(describe(&other)),
        },
        _ => None,
    };
    let code = match ended {
        Ended::Stopped if endpoint_failed.is_some() => {
            let _ = session
                .executor()
                .run_all_until(None, Some(Instant::now() + GRACE));
            session.drain_transcript(Some(Instant::now() + GRACE));
            flush_reports(&session);
            errln!(
                "manytalk serve: the MCP endpoint did not stop cleanly ({})",
                endpoint_failed.unwrap_or_default()
            );
            ExitCode::from(1)
        }
        Ended::Stopped => {
            // The cancelled connection tasks unwind and close their sockets; whatever an
            // evaluation left running beyond them is abandoned with the process.
            let _ = session
                .executor()
                .run_all_until(None, Some(Instant::now() + GRACE));
            session.drain_transcript(Some(Instant::now() + GRACE));
            flush_reports(&session);
            errln!("manytalk serve: stopped");
            ExitCode::SUCCESS
        }
        Ended::Broken => {
            flush_reports(&session);
            errln!("manytalk serve: the listener actor stopped serving (its serving chain ended)");
            ExitCode::from(1)
        }
        Ended::Failed(report) => {
            flush_reports(&session);
            errln!("manytalk serve: {report}");
            ExitCode::from(1)
        }
    };
    session.stop_workers();
    Ok(code)
}

/// The floor's word applied by a serving body (ADR-035 K.7; slice WS-MV10): a supervised child's
/// from its parent, or a process of its own's try of the marker (`floor_watch`), whose lock goes
/// into `lock_cell`, released at the command's stop. Told that it writes, a read-only body opens
/// the project's journal under `--mcp` as a take-over opens it (a browser-only server keeps none,
/// as at its start) and then the host's floor; told of a new writer, it names it.
#[allow(clippy::too_many_arguments)]
fn take_floor(
    args: &ServeArgs,
    project: Option<&crate::project::ResolvedProject>,
    writes: &mut bool,
    sources: Option<&Arc<crate::sources::Sources>>,
    session: &Session,
    child: Option<&ServeChild>,
    lock_cell: Option<&Mutex<Option<crate::mcp::ProjectLock>>>,
    floor_watch: &mut Option<crate::takeover::FloorWatch>,
) {
    let Some(project) = project else {
        return;
    };
    let word = match (child, floor_watch.as_mut()) {
        (Some(child), _) => child.floor.take(),
        (None, Some(watch)) => match watch.poll(Instant::now()) {
            None => None,
            Some(crate::takeover::FloorChange::Took(lock)) => {
                watch.took(&lock);
                if let Some(cell) = lock_cell {
                    *cell.lock().unwrap_or_else(PoisonError::into_inner) = Some(lock);
                }
                *floor_watch = None;
                Some(None)
            }
            Some(crate::takeover::FloorChange::Writer(words, changed)) => {
                if changed {
                    errln!(
                        "manytalk serve: {words} writes this project now; this process still serves it read-only"
                    );
                }
                Some(Some(words))
            }
        },
        (None, None) => None,
    };
    let Some(word) = word else {
        return;
    };
    if word.is_none() {
        if *writes {
            return;
        }
        *writes = true;
        errln!(
            // ADR-035 K.7.
            "manytalk serve: this process writes the project now{}",
            if args.mcp {
                "; its change journal opens first"
            } else {
                ""
            }
        );
    }
    // Under `--mcp` the journal opens as the take-over's; a browser-only server keeps none, as at
    // its start, but sets aside the session a killed writer left (the review's 2), so that no
    // later start recovers it over what this process took in and built on.
    let mcp = args.mcp;
    crate::takeover::apply(word, sources, &session.settings, || {
        if mcp {
            crate::journal::open_taking_over(project, "serve")
        } else {
            (None, crate::journal::set_aside_for(project, "serve"))
        }
    });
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
    use crate::host::HostSettings;

    #[test]
    fn the_listener_doit_quotes_the_assets_and_sources_directories() {
        assert_eq!(
            listener_source(8765, None, None, None, None).unwrap(),
            "WebTools spawnListenerOn: 8765 assetsDir: nil sourcesDir: nil"
        );
        assert_eq!(
            listener_source(0, Some(Path::new("/tmp/it's web")), None, None, None).unwrap(),
            "WebTools spawnListenerOn: 0 assetsDir: '/tmp/it''s web' sourcesDir: nil"
        );
        assert_eq!(
            listener_source(0, None, Some(Path::new("/tmp/corpus copy")), None, None).unwrap(),
            "WebTools spawnListenerOn: 0 assetsDir: nil sourcesDir: '/tmp/corpus copy'"
        );
        // Slice WS-MC3 (ADR-035 J.9): the page's token is the command's.
        assert_eq!(
            listener_source(0, None, None, None, Some("00ff")).unwrap(),
            "WebTools spawnListenerOn: 0 assetsDir: nil sourcesDir: nil applicationPackages: nil token: '00ff'"
        );
        // ADR-035 B.4 (slice WS-AP1): under a project the application's packages follow.
        assert_eq!(
            listener_source(
                0,
                None,
                Some(Path::new("/p/src")),
                Some(&["Shapes".to_string(), "Shape's-Tests".to_string()]),
                None
            )
            .unwrap(),
            "WebTools spawnListenerOn: 0 assetsDir: nil sourcesDir: '/p/src' applicationPackages: #(#'Shapes' #'Shape''s-Tests')"
        );
        assert_eq!(smalltalk_string("plain"), "'plain'");
    }

    #[test]
    fn the_two_tokens_never_share_a_file() {
        // The review of slice WS-MC3, m2.
        let dir = std::env::temp_dir().join(format!("manytalk-serve-files-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        // Slice WS-K53: each file's holder recorded in a records directory of the test's own, and
        // the record removed with the file.
        let records = dir.join("records");
        let mut files = TokenFiles {
            records: Some(records.clone()),
            ..TokenFiles::default()
        };
        files
            .write(
                &dir.join("page.token"),
                "--token-file",
                "http://127.0.0.1:1/?token=00",
                crate::mcp::Written::TokenFile,
            )
            .unwrap();
        assert_eq!(std::fs::read_dir(&records).unwrap().count(), 2);
        let error = files
            .write(
                &dir.join(".").join("page.token"),
                "--mcp-token-file",
                &"c".repeat(32),
                crate::mcp::Written::McpToken,
            )
            .unwrap_err();
        assert!(error.contains("a file of its own"), "{error}");
        files.remove();
        assert!(!dir.join("page.token").exists());
        assert_eq!(std::fs::read_dir(&records).unwrap().count(), 0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_mcp_doit_carries_both_tokens_the_profile_and_the_host_words() {
        // ADR-035 C.5, D.3, D.5 (slice WS-MC3).
        let tokens = Tokens {
            page: "aa".to_string(),
            mcp: Some("bb".to_string()),
        };
        assert_eq!(
            mcp_setup_source(
                (0, None),
                None,
                Some(Path::new("/p/src")),
                Some(&["Shapes".to_string()]),
                &tokens,
                crate::mcp::ToolProfile::Read,
                &[("transport", "http".to_string())],
            )
            .unwrap(),
            "McpHttp serveOn: 0 assetsDir: nil sourcesDir: '/p/src' applicationPackages: #(#'Shapes') pageToken: 'aa' mcpToken: 'bb' profile: #read host: #(#('transport' 'http'))"
        );
        // A supervised child's: the listener its host bound, the parent's port (slice WS-RJ2).
        assert!(
            mcp_setup_source(
                (8796, Some(7)),
                None,
                None,
                None,
                &tokens,
                crate::mcp::ToolProfile::All,
                &[],
            )
            .unwrap()
            .starts_with("McpHttp serveOn: 8796 listenerHandle: 7 assetsDir: nil ")
        );
        assert_eq!(format!("{tokens:?}"), "Tokens { .. }");
        let fresh = Tokens::make(true).unwrap();
        let mcp = fresh.mcp.clone().unwrap();
        assert!(crate::mcp::is_token(&fresh.page) && crate::mcp::is_token(&mcp));
        assert_ne!(fresh.page, mcp);
        assert!(Tokens::make(false).unwrap().mcp.is_none());
        assert_eq!(port_of("http://127.0.0.1:8796/?token=00ff"), Some(8796));
        assert_eq!(port_of("http://localhost:1/"), None);
    }

    #[test]
    fn only_the_page_url_shape_is_launched() {
        // ADR-024 B.3: none of `cmd`'s metacharacters can reach `start`; since slice WS-CC3 (its
        // review's m3) the page's own shape alone, on every platform, refused before any launcher.
        let token = "0123456789abcdef0123456789ABCDEF";
        assert!(launchable_url(&format!(
            "http://127.0.0.1:8765/?token={token}"
        )));
        assert!(launchable_url(&format!(
            "http://127.0.0.1:1/?token={token}"
        )));
        assert!(launchable_url(&format!(
            "http://127.0.0.1:65535/?token={token}"
        )));
        for refused in [
            String::new(),
            "http://x/?a=1&b=2".to_string(),
            "http://x/|calc".to_string(),
            "http://x/\"q\"".to_string(),
            "http://x/%PATH%".to_string(),
            "http://x/ ^".to_string(),
            "http://x/(y)".to_string(),
            format!("https://127.0.0.1:8765/?token={token}"),
            format!("http://localhost:8765/?token={token}"),
            format!("http://127.0.0.1.evil:8765/?token={token}"),
            format!("http://127.0.0.1/?token={token}"),
            format!("http://127.0.0.1:0/?token={token}"),
            format!("http://127.0.0.1:65536/?token={token}"),
            format!("http://127.0.0.1:-1/?token={token}"),
            format!("http://127.0.0.1:8765/x?token={token}"),
            format!("http://127.0.0.1:8765/?token={token}&x=1"),
            format!("http://127.0.0.1:8765/?token={token}0"),
            "http://127.0.0.1:8765/?token=0123".to_string(),
            "http://127.0.0.1:8765/?token=0123456789abcdef0123456789abcdeg".to_string(),
            format!("file:///etc/passwd#http://127.0.0.1:8765/?token={token}"),
            format!("-a Calculator http://127.0.0.1:8765/?token={token}"),
            format!("http://127.0.0.1:8765/?token={token}\n"),
        ] {
            assert!(!launchable_url(&refused), "{refused:?}");
            // Refused before any launcher (or the stub) runs: nothing is launched here.
            let error = open_browser(&refused).unwrap_err().to_string();
            assert!(error.contains("not the browser tools' page"), "{error}");
        }
    }

    #[test]
    fn the_reports_reach_the_transcript_in_a_doit_of_their_own() {
        // ADR-021 D.5: the queued reports are one literal, quotes doubled, shown on the Transcript
        // in a doit whose own failure is no report.
        assert_eq!(
            report_source("Unhandled Error: it's\n  Foo>>bar\n"),
            "[ Transcript show: 'Unhandled Error: it''s\n  Foo>>bar\n' ] on: Error do: [ :e | e return: nil ]"
        );
    }

    #[test]
    fn the_sources_directory_must_exist() {
        let dir =
            std::env::temp_dir().join(format!("manytalk-serve-sources-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert!(sources_root(&dir).unwrap().is_absolute());
        let file = dir.join("file");
        std::fs::write(&file, b"x").unwrap();
        let error = sources_root(&file).unwrap_err();
        assert!(
            error.contains("--sources-dir") && error.contains("not a directory"),
            "{error}"
        );
        assert!(sources_root(&dir.join("absent")).is_err());
        let _ = std::fs::remove_dir_all(&dir);
        let settings = crate::host::HostSettings::default();
        assert!(settings.sources_root.borrow().is_none());
        assert!(!settings.report_to_transcript.get());
    }

    #[test]
    fn the_assets_directory_must_exist() {
        let dir = std::env::temp_dir().join(format!("manytalk-serve-args-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert!(assets_root(&dir).unwrap().is_absolute());
        let file = dir.join("file");
        std::fs::write(&file, b"x").unwrap();
        assert!(assets_root(&file).unwrap_err().contains("not a directory"));
        assert!(assets_root(&dir.join("absent")).is_err());
        let _ = std::fs::remove_dir_all(&dir);
        let settings = HostSettings::default();
        assert!(settings.file_root.borrow().is_none());
        assert!(!settings.discard_transcript.get());
    }

    /// Slice WS-CC3: the stub opener's file — each URL a line, appended, readable by its user
    /// alone, a link refused; nothing launched. A debug build's alone, as the knob is.
    #[cfg(debug_assertions)]
    #[test]
    fn the_stub_opener_appends_each_url_to_a_private_file() {
        let dir = std::env::temp_dir().join(format!("manytalk-open-stub-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let stub = dir.join("opened");
        record_open(&stub, "http://127.0.0.1:1/?token=00").unwrap();
        record_open(&stub, "http://127.0.0.1:2/?token=11").unwrap();
        assert_eq!(
            std::fs::read_to_string(&stub).unwrap(),
            "http://127.0.0.1:1/?token=00\nhttp://127.0.0.1:2/?token=11\n"
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&stub).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600);
            // A link at the path is refused, its target left as it was.
            let target = dir.join("target");
            std::fs::write(&target, "kept\n").unwrap();
            let link = dir.join("link");
            std::os::unix::fs::symlink(&target, &link).unwrap();
            assert!(record_open(&link, "http://127.0.0.1:3/?token=22").is_err());
            assert_eq!(std::fs::read_to_string(&target).unwrap(), "kept\n");
        }
        assert!(record_open(&dir, "http://127.0.0.1:4/?token=33").is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn serve_opens_the_browser_only_with_open() {
        // ADR-021 G.4: `--open` is off by default, so the browser is never launched without it;
        // never launches anything in a test (`should_open` is the whole decision).
        assert!(!should_open(&ServeArgs::default()));
        assert!(should_open(&ServeArgs {
            open: true,
            ..ServeArgs::default()
        }));
    }

    #[test]
    fn only_a_terminal_or_a_pipe_stops_the_server() {
        assert!(StdinKind::Terminal.is_watched());
        assert!(StdinKind::Pipe.is_watched());
        assert!(!StdinKind::Ignored.is_watched());
        for kind in [StdinKind::Terminal, StdinKind::Pipe, StdinKind::Ignored] {
            assert!(kind.hint().contains("Ctrl-C"), "{kind:?}");
        }
        assert!(is_stop_line("stop\n"));
        assert!(is_stop_line("  stop \r\n"));
        assert!(!is_stop_line("stopp\n"));
        assert!(!is_stop_line("STOP\n"));
        assert!(!is_stop_line("\n"));
    }
}
