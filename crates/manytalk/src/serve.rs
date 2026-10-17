//! `manytalk serve`: start the in-image web server (`corpus/Web-Tools`, ADR-008) and serve the
//! browser tools on 127.0.0.1 until the process is ended.
//!
//! The server is corpus code; this module only drives it. It opens (or builds) the image,
//! compiles `WebTools serverOn: <port> assetsDir: <dir>` as a doit, runs it in a fresh process,
//! sends `start` (which binds the listener; port 0 picks a free one) and `url` to the server
//! inside that process, prints `serving <url>` once together with a hint how to stop, and
//! finally re-arms the process with `run`, which it drives without a step budget
//! ([`Session::send_with`]) until the server returns or fails.
//!
//! # Process model (ADR-011 H.5, ADR-008)
//!
//! The server process is the acceptor: `HttpServer run` parks on `netAccept` (ADR-011 B.3)
//! and spawns one `Task` per accepted connection (`ConnectionTask`), which reads the request,
//! checks the token, serves the asset or upgrades to a WebSocket and runs the `ToolSession`;
//! the executor interleaves the acceptor and every connection task, so an evaluation that does
//! not return blocks its own connection only. Transcript output reaches this host's device
//! through `transcriptWrite` and goes back to the acceptor through `transcriptTake`
//! ([`crate::host::ReportSink::untaken`]), which fans it out to the subscribed sessions over
//! per-connection `SharedQueue`s. Nothing about connections or sessions lives in Rust: the oop
//! of the server object is pinned ([`mt_interp::Interpreter::pinned`]) only so that it survives
//! collections between the sends that read its URL and the send that runs it. Ctrl-C ends the
//! process; the operating system closes the listener and the connections with it, and the
//! image on disk is untouched.
//!
//! # Output policy (SECURITY.md)
//!
//! Standard output carries the URL line, which is the one place the token appears, and the
//! hint; everything else goes to standard error. Transcript output is not echoed: browser
//! sessions receive it through the take buffer, and the host keeps no other copy
//! ([`crate::host::HostSettings::discard_transcript`]), so the server never accumulates it.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use mt_core::Format;
use mt_interp::Step;
use mt_process::Termination;

use crate::session::{Outcome, RuntimeOptions, Session, ensure_image};

/// The port `manytalk serve` binds without `--port` (ADR-008).
pub const DEFAULT_PORT: u16 = 8765;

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
    /// The runtime flags.
    pub runtime: RuntimeOptions,
}

impl Default for ServeArgs {
    fn default() -> Self {
        ServeArgs {
            image: None,
            port: DEFAULT_PORT,
            assets_dir: None,
            runtime: RuntimeOptions::default(),
        }
    }
}

/// A Smalltalk string literal for `text` (quotes doubled).
fn smalltalk_string(text: &str) -> String {
    format!("'{}'", text.replace('\'', "''"))
}

/// The doit that creates the configured, not yet started server.
fn server_source(port: u16, assets_dir: Option<&Path>) -> Result<String, String> {
    let dir = match assets_dir {
        None => "nil".to_string(),
        Some(dir) => {
            let text = dir
                .to_str()
                .ok_or_else(|| format!("{} is not valid UTF-8", dir.display()))?;
            smalltalk_string(text)
        }
    };
    Ok(format!("WebTools serverOn: {port} assetsDir: {dir}"))
}

/// The canonical assets directory, which must exist and be a directory; the host grants the
/// image read access to it alone ([`crate::host::HostSettings::file_root`]).
fn assets_root(dir: &Path) -> Result<PathBuf, String> {
    let root = dir
        .canonicalize()
        .map_err(|error| format!("cannot use --assets-dir {}: {error}", dir.display()))?;
    if !root.is_dir() {
        return Err(format!(
            "cannot use --assets-dir {}: not a directory",
            dir.display()
        ));
    }
    Ok(root)
}

/// Runs the command.
pub fn run(args: &ServeArgs) -> ExitCode {
    match serve(args) {
        Ok(code) => code,
        Err(message) => {
            eprintln!("manytalk serve: {message}");
            ExitCode::from(1)
        }
    }
}

fn serve(args: &ServeArgs) -> Result<ExitCode, String> {
    let assets_root = args.assets_dir.as_deref().map(assets_root).transpose()?;
    let image = ensure_image(args.image.as_deref(), "serve")?;
    let mut session = Session::open_with(&image, false, &args.runtime)?;
    session.warn_if_pre_boot("serve");
    session.settings.discard_transcript.set(true);
    *session.settings.file_root.borrow_mut() = assets_root.clone();

    let source = server_source(args.port, assets_root.as_deref())?;
    let method = session
        .compile(&source)
        .map_err(|error| format!("{error} (does the image contain the Web-Tools package?)"))?;
    let pid = session
        .spawn_eval(method)
        .map_err(|error| error.to_string())?;
    let server = match session.run_bounded(pid) {
        Outcome::Step(Step::Done(server)) => server,
        other => return Err(format!("cannot create the server: {}", describe(&other))),
    };
    // The oop is pinned so that the collections of the following sends update it in place.
    let pin = session.interp.pinned().len();
    session.interp.pinned().push(server);

    match session.send(pid, server, "start", &[]) {
        Ok(Outcome::Step(Step::Done(_))) => {}
        Ok(other) => return Err(format!("the server could not start: {}", describe(&other))),
        Err(error) => return Err(format!("the server could not start: {error}")),
    }
    let server = session.interp.pinned_roots()[pin];
    let url = match session.send(pid, server, "url", &[]) {
        Ok(Outcome::Step(Step::Done(text)))
            if text.is_reference() && session.heap.format(text) == Format::Bytes =>
        {
            String::from_utf8_lossy(session.heap.bytes(text)).into_owned()
        }
        Ok(other) => return Err(format!("the server has no URL: {}", describe(&other))),
        Err(error) => return Err(format!("the server has no URL: {error}")),
    };
    let server = session.interp.pinned_roots()[pin];

    {
        let mut out = std::io::stdout().lock();
        writeln!(out, "serving {url}").map_err(|error| error.to_string())?;
        writeln!(out, "press Ctrl-C to stop").map_err(|error| error.to_string())?;
        out.flush().map_err(|error| error.to_string())?;
    }

    let outcome = session
        .send_with(pid, server, "run", &[], None, None)
        .map_err(|error| format!("cannot start the server loop: {error}"))?;
    let code = match outcome {
        Outcome::Step(Step::Done(_)) => ExitCode::SUCCESS,
        Outcome::Step(Step::Terminated(Termination::Unhandled(exception))) => {
            if !session.reports.reported.get() {
                eprintln!("{}", session.describe_exception(pid, exception));
            }
            eprintln!("manytalk serve: the server stopped with an unhandled exception");
            ExitCode::from(1)
        }
        Outcome::Step(Step::Terminated(Termination::Cancelled)) => {
            eprintln!("manytalk serve: the server process was cancelled");
            ExitCode::from(1)
        }
        Outcome::Step(Step::Error(error)) => {
            eprintln!("manytalk serve: fatal interpreter error: {error}");
            ExitCode::from(1)
        }
        Outcome::Deadlock(report) => {
            eprintln!("manytalk serve: {report}");
            ExitCode::from(1)
        }
        Outcome::Looped | Outcome::Timeout => {
            eprintln!("manytalk serve: the server loop was stopped");
            ExitCode::from(1)
        }
        Outcome::Step(Step::Continue | Step::Yield | Step::Parked(_)) => {
            unreachable!("the executor runs through these")
        }
    };
    Ok(code)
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
    fn the_server_doit_quotes_the_assets_directory() {
        assert_eq!(
            server_source(8765, None).unwrap(),
            "WebTools serverOn: 8765 assetsDir: nil"
        );
        assert_eq!(
            server_source(0, Some(Path::new("/tmp/it's web"))).unwrap(),
            "WebTools serverOn: 0 assetsDir: '/tmp/it''s web'"
        );
        assert_eq!(smalltalk_string("plain"), "'plain'");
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
}
