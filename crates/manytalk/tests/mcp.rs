//! `manytalk mcp` on the built binary over real pipes (ADR-035 C.3, D.2, J.9; the administrator's
//! decisions D119, D122 and D127; slice WS-MC1b): a scripted client in both eras of MCP — the
//! modern revision 2026-07-28 statelessly, a legacy one through `initialize` —, every line of
//! standard output one JSON-RPC message and nothing else on it, the Transcript on standard error;
//! the project's lock — a second `manytalk mcp` refused naming the holder, a lock a gone process
//! left taken over —, the leftover temporaries of a gone writer removed, a project's code change
//! written to its sources root; the clean stop on the end of standard input and, on macOS and
//! Linux, on `SIGINT`, `SIGTERM` and (slice WS-K38) `SIGHUP` while an evaluation runs: exit 0, the
//! lock released, the Transcript drained (the `SIGHUP` leg fails first, saying why, where this
//! process ignores `SIGHUP`, under `nohup`: slice WS-K62); a directory without `project.st` served
//! as the kernel image with no lock; `--list-tools`; and `--web-port` with `--token-file`: the URL
//! with its token in the file alone, a browser tab's `server.cancelEvaluation` of a workspace's
//! evaluation reaching the endpoint (m5 of WS-MC1a's review), the file removed at the stop; and
//! (slice WS-K64) `run_tests` and `manytalk test` selecting the same tests of a project, class-side
//! overrides of `isAbstract` and `testSelectors` honoured by both; and (slice WS-LIM) a cleanup of
//! `ensure:` that never ends keeping no caller, no other workspace and no stop, under both
//! executors. Standard library only
//! (ADR-007): JSON is matched as text, the WebSocket client is hand-rolled as in `serve.rs`.

mod common;

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, ExitStatus, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Longest wait for any answer before the test fails instead of hanging.
const PATIENCE: Duration = Duration::from_secs(120);

fn manytalk() -> Command {
    common::manytalk_command()
}

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// A fresh scratch directory of this test process.
fn scratch(name: &str) -> PathBuf {
    mt_scratch::directory(&format!("manytalk-mcp-{name}"))
}

/// Builds the kernel image into a scratch directory; `None` without a corpus.
fn kernel(name: &str) -> Option<PathBuf> {
    let corpus = repo_root().join("corpus");
    if !corpus.is_dir() {
        println!("skipped: no corpus directory");
        return None;
    }
    let image = scratch(name).join("kernel.mtimage");
    if common::kernel_from_check(&image) {
        return Some(image);
    }
    let built = manytalk()
        .args([
            "build",
            corpus.to_str().unwrap(),
            "-o",
            image.to_str().unwrap(),
        ])
        .output()
        .expect("the manytalk binary runs");
    assert!(
        built.status.success(),
        "{}",
        String::from_utf8_lossy(&built.stderr)
    );
    Some(image)
}

/// A copy of `from` at `to`, `build/` left out.
fn copy_tree(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            if entry.file_name() != "build" {
                copy_tree(&entry.path(), &target);
            }
        } else {
            std::fs::copy(entry.path(), &target).unwrap();
        }
    }
}

/// A scratch copy of `examples/shapes`; `None` without it.
fn shapes(name: &str) -> Option<PathBuf> {
    let example = repo_root().join("examples/shapes");
    if !example.join("project.st").is_file() {
        println!("skipped: no examples/shapes");
        return None;
    }
    let dir = scratch(name).join("shapes");
    copy_tree(&example, &dir);
    Some(dir)
}

/// The pid of a process that has exited: `manytalk version`, run to its end (a pid reused since
/// would only keep what the test expects removed).
fn gone_pid() -> u32 {
    let mut gone = manytalk()
        .arg("version")
        .stdout(Stdio::null())
        .spawn()
        .unwrap();
    let pid = gone.id();
    gone.wait().unwrap();
    pid
}

/// The modern request's `_meta` (2026-07-28).
const META: &str = r#""_meta":{"io.modelcontextprotocol/protocolVersion":"2026-07-28","io.modelcontextprotocol/clientCapabilities":{},"io.modelcontextprotocol/clientInfo":{"name":"mcp.rs","version":"1"}}"#;

/// A modern `tools/call` of `tool` with `arguments` (a JSON object's text).
fn modern_call(id: u32, tool: &str, arguments: &str) -> String {
    format!(
        r#"{{"jsonrpc":"2.0","id":{id},"method":"tools/call","params":{{"name":"{tool}","arguments":{arguments},{META}}}}}"#
    )
}

/// A legacy `tools/call`.
fn legacy_call(id: u32, tool: &str, arguments: &str) -> String {
    format!(
        r#"{{"jsonrpc":"2.0","id":{id},"method":"tools/call","params":{{"name":"{tool}","arguments":{arguments}}}}}"#
    )
}

/// Whether `line` is the response to `id`.
fn is_response_to(line: &str, id: u32) -> bool {
    line.contains(&format!("\"id\":{id},")) || line.contains(&format!("\"id\":{id}}}"))
}

/// The string value of the first `"key":"…"` in `text` (no escapes inside).
fn json_string(text: &str, key: &str) -> Option<String> {
    let start = text.find(&format!("\"{key}\":\""))? + key.len() + 4;
    let end = text[start..].find('"')?;
    Some(text[start..start + end].to_string())
}

/// The number value of the first `"key":N` in `text`.
fn json_number(text: &str, key: &str) -> Option<u64> {
    let start = text.find(&format!("\"{key}\":"))? + key.len() + 3;
    let digits: String = text[start..]
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    digits.parse().ok()
}

/// A running `manytalk mcp`: its standard input held, its standard output read line by line and
/// its standard error collected by threads of their own.
struct Mcp {
    child: Child,
    stdin: Option<ChildStdin>,
    lines: Receiver<String>,
    stdout: Arc<Mutex<Vec<String>>>,
    stderr: Arc<Mutex<String>>,
}

impl Mcp {
    fn start(args: &[&str]) -> Mcp {
        let mut command = manytalk();
        command.arg("mcp").args(args);
        Mcp::spawn(command)
    }

    /// `command`, its three streams piped.
    fn spawn(mut command: Command) -> Mcp {
        let mut child = command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("the manytalk binary runs");
        let stdin = child.stdin.take();
        let stdout = BufReader::new(child.stdout.take().unwrap());
        let mut stderr = child.stderr.take().unwrap();
        let (send, lines) = mpsc::channel();
        let all = Arc::new(Mutex::new(Vec::new()));
        let kept = Arc::clone(&all);
        std::thread::spawn(move || {
            for line in stdout.lines() {
                let Ok(line) = line else { break };
                kept.lock().unwrap().push(line.clone());
                if send.send(line).is_err() {
                    break;
                }
            }
        });
        let errors = Arc::new(Mutex::new(String::new()));
        let collected = Arc::clone(&errors);
        std::thread::spawn(move || {
            let mut buffer = [0u8; 4096];
            loop {
                match stderr.read(&mut buffer) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => collected
                        .lock()
                        .unwrap()
                        .push_str(&String::from_utf8_lossy(&buffer[..n])),
                }
            }
        });
        Mcp {
            child,
            stdin,
            lines,
            stdout: all,
            stderr: errors,
        }
    }

    fn pid(&self) -> u32 {
        self.child.id()
    }

    /// The pid of the `n`-th child of this supervised `manytalk mcp` (from 1), once standard error
    /// names it (ADR-035 J.6; slice WS-RJ2).
    fn child_pid(&self, n: usize) -> u32 {
        let marker = "the image runs in process ";
        let deadline = Instant::now() + PATIENCE;
        loop {
            let errors = self.stderr.lock().unwrap().clone();
            if let Some(pid) = errors.match_indices(marker).nth(n - 1).and_then(|(at, _)| {
                errors[at + marker.len()..]
                    .split(|c: char| !c.is_ascii_digit())
                    .next()
                    .and_then(|digits| digits.parse().ok())
            }) {
                return pid;
            }
            assert!(
                Instant::now() < deadline,
                "child {n} was never started:\n{errors}"
            );
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    fn send(&mut self, message: &str) {
        let stdin = self.stdin.as_mut().expect("standard input is open");
        stdin.write_all(message.as_bytes()).unwrap();
        stdin.write_all(b"\n").unwrap();
        stdin.flush().unwrap();
    }

    /// The response to `id`, the lines before it (notifications) skipped.
    fn response(&mut self, id: u32) -> String {
        let deadline = Instant::now() + PATIENCE;
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            match self.lines.recv_timeout(left) {
                Ok(line) if is_response_to(&line, id) => return line,
                Ok(_) => {}
                Err(_) => panic!(
                    "no response to {id}; standard error:\n{}",
                    self.stderr.lock().unwrap()
                ),
            }
        }
    }

    /// Sends `message` and answers the response to `id`.
    fn ask(&mut self, id: u32, message: &str) -> String {
        self.send(message);
        self.response(id)
    }

    /// The next line of standard output that holds `needle`, the others skipped.
    fn line_with(&mut self, needle: &str) -> String {
        let deadline = Instant::now() + PATIENCE;
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            match self.lines.recv_timeout(left) {
                Ok(line) if line.contains(needle) => return line,
                Ok(_) => {}
                Err(_) => panic!(
                    "no line holding {needle:?}; standard error:\n{}",
                    self.stderr.lock().unwrap()
                ),
            }
        }
    }

    /// Waits until standard error holds `text`.
    fn stderr_until(&self, text: &str) -> String {
        let deadline = Instant::now() + PATIENCE;
        loop {
            let errors = self.stderr.lock().unwrap().clone();
            if errors.contains(text) {
                return errors;
            }
            assert!(
                Instant::now() < deadline,
                "standard error never said {text:?}:\n{errors}"
            );
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    /// Waits for the process to exit within `limit`; its status, standard output's lines and
    /// standard error.
    fn exit_within(mut self, limit: Duration) -> (ExitStatus, Vec<String>, String) {
        let deadline = Instant::now() + limit;
        let status = loop {
            if let Some(status) = self.child.try_wait().unwrap() {
                break status;
            }
            if Instant::now() >= deadline {
                let _ = self.child.kill();
                panic!(
                    "manytalk mcp did not exit within {limit:?}; standard error:\n{}",
                    self.stderr.lock().unwrap()
                );
            }
            std::thread::sleep(Duration::from_millis(5));
        };
        // The reader threads end with the pipes.
        let settle = Instant::now() + Duration::from_secs(10);
        while Arc::strong_count(&self.stderr) > 1 && Instant::now() < settle {
            std::thread::sleep(Duration::from_millis(5));
        }
        while Arc::strong_count(&self.stdout) > 1 && Instant::now() < settle {
            std::thread::sleep(Duration::from_millis(5));
        }
        let lines = self.stdout.lock().unwrap().clone();
        let errors = self.stderr.lock().unwrap().clone();
        // Slice WS-K89 (ADR-035's notes): the backstop's canary — a wake that found work no
        // signal announced, which the endpoint and a workspace's session name on the Transcript —
        // never fires.
        assert!(
            !errors.contains("no signal announced"),
            "a missed wake:\n{errors}"
        );
        (status, lines, errors)
    }

    /// Closes standard input: the end of the input.
    fn close(&mut self) {
        drop(self.stdin.take());
    }
}

impl Drop for Mcp {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Every line of standard output is one JSON-RPC message: nothing else reaches it (C.3).
fn assert_only_messages(lines: &[String]) {
    for line in lines {
        assert!(
            line.starts_with('{') && line.ends_with('}') && line.contains("\"jsonrpc\":\"2.0\""),
            "not a JSON-RPC message on standard output: {line:?}"
        );
    }
}

/// A modern request's `_meta` whose client capabilities are `capabilities` (a JSON object's text):
/// elicitation, the tasks extension (slice WS-MV3).
fn meta_with(capabilities: &str) -> String {
    format!(
        r#""_meta":{{"io.modelcontextprotocol/protocolVersion":"2026-07-28","io.modelcontextprotocol/clientCapabilities":{capabilities},"io.modelcontextprotocol/clientInfo":{{"name":"mcp.rs","version":"1"}}}}"#
    )
}

/// A modern `tools/call` whose client declares `capabilities`, with `extra` params (a JSON text of
/// members, or empty).
fn call_with(id: u32, tool: &str, arguments: &str, capabilities: &str, extra: &str) -> String {
    let meta = meta_with(capabilities);
    let extra = if extra.is_empty() {
        String::new()
    } else {
        format!(",{extra}")
    };
    format!(
        r#"{{"jsonrpc":"2.0","id":{id},"method":"tools/call","params":{{"name":"{tool}","arguments":{arguments},{meta}{extra}}}}}"#
    )
}

/// The capabilities of a client that shows elicitation dialogs, and of one that also runs tasks.
const ASKING: &str = r#"{"elicitation":{}}"#;
const TASKS: &str = r#"{"elicitation":{},"extensions":{"io.modelcontextprotocol/tasks":{}}}"#;

/// The workspace handle of an `open_workspace` reply.
fn handle_of(reply: &str) -> String {
    let handle = json_string(reply, "workspace")
        .unwrap_or_else(|| panic!("no workspace handle in the reply: {reply}"));
    assert!(handle.starts_with('w') && handle.len() == 17, "{handle}");
    handle
}

#[test]
fn a_scripted_client_in_both_eras_over_real_pipes_and_the_end_of_input_stop() {
    let Some(image) = kernel("eras") else { return };
    let trace = image.with_file_name("trace.log");
    let mut mcp = Mcp::start(&[
        "--image",
        image.to_str().unwrap(),
        "--trace-file",
        trace.to_str().unwrap(),
    ]);
    // The modern era: discovery, the tool table, a workspace's evaluation with Transcript output.
    let discover = mcp.ask(
        1,
        &format!(r#"{{"jsonrpc":"2.0","id":1,"method":"server/discover","params":{{{META}}}}}"#),
    );
    common::assert_room_for_descriptors(mcp.pid());
    for version in ["2026-07-28", "2025-11-25", "2025-06-18"] {
        assert!(discover.contains(version), "{discover}");
    }
    assert!(discover.contains("\"supportedVersions\""), "{discover}");
    let tools = mcp.ask(
        2,
        &format!(r#"{{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{{{META}}}}}"#),
    );
    assert!(
        tools.contains("\"name\":\"image_info\"") && tools.contains("\"name\":\"evaluate\""),
        "{tools}"
    );
    let info = mcp.ask(3, &modern_call(3, "image_info", "{}"));
    assert!(
        info.contains("\"transport\":\"stdio\"") && info.contains("\"era\":\"modern\""),
        "{info}"
    );
    assert!(info.contains("\"imageFormat\":5"), "{info}");
    let opened = mcp.ask(4, &modern_call(4, "open_workspace", r#"{"name":"pipes"}"#));
    let handle = handle_of(&opened);
    let evaluated = mcp.ask(
        5,
        &modern_call(
            5,
            "evaluate",
            &format!(
                r#"{{"workspace":"{handle}","source":"Transcript show: 'mcp-stderr-piece'. 3 + 4"}}"#
            ),
        ),
    );
    assert!(evaluated.contains("\"printString\":\"7\""), "{evaluated}");
    assert!(evaluated.contains("\"isError\":false"), "{evaluated}");
    mcp.stderr_until("mcp-stderr-piece");
    // The legacy era over the same stream: initialize, ping, a call in the negotiated shape.
    let initialized = mcp.ask(
        6,
        r#"{"jsonrpc":"2.0","id":6,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"mcp.rs","version":"1"}}}"#,
    );
    assert!(
        initialized.contains("\"protocolVersion\":\"2025-06-18\""),
        "{initialized}"
    );
    assert!(initialized.contains("\"serverInfo\":{"), "{initialized}");
    mcp.send(r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#);
    let ping = mcp.ask(7, r#"{"jsonrpc":"2.0","id":7,"method":"ping"}"#);
    assert!(ping.contains("\"result\":{}"), "{ping}");
    let legacy = mcp.ask(
        8,
        &legacy_call(
            8,
            "evaluate",
            &format!(r#"{{"workspace":"{handle}","source":"6 * 7"}}"#),
        ),
    );
    assert!(legacy.contains("\"printString\":\"42\""), "{legacy}");
    assert!(
        !legacy.contains("resultType"),
        "a legacy reply has no modern field: {legacy}"
    );
    // The end of standard input: a clean stop.
    mcp.close();
    let (status, lines, errors) = mcp.exit_within(Duration::from_secs(30));
    assert!(status.success(), "{status:?}\n{errors}");
    assert!(errors.contains("manytalk mcp: stopped"), "{errors}");
    assert_only_messages(&lines);
    assert!(
        !lines
            .iter()
            .any(|line| line.contains("mcp-stderr-piece\"") && !line.contains("\"id\":5")),
        "the Transcript reached standard output outside a reply"
    );
    assert!(!errors.contains("token="), "{errors}");
    // The trace holds every line in and every message out, after the time and the direction.
    let traced = std::fs::read_to_string(&trace).unwrap();
    assert!(
        traced
            .lines()
            .any(|line| line.contains(" < ") && line.contains("server/discover")),
        "{traced}"
    );
    assert!(
        traced
            .lines()
            .any(|line| line.contains(" > ") && line.contains("supportedVersions")),
        "{traced}"
    );
    assert_eq!(
        traced.lines().filter(|line| line.contains(" > ")).count(),
        lines.len(),
        "every message out is traced"
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&trace).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600, "the trace is its user's alone");
    }
}

/// The responses of a parse error carry `"id":null`; `response(0)` would never match it.
#[test]
fn a_malformed_line_and_a_line_over_a_mebibyte_are_answered_with_a_parse_error() {
    let Some(image) = kernel("malformed") else {
        return;
    };
    let mut mcp = Mcp::start(&["--image", image.to_str().unwrap()]);
    mcp.send("this is no JSON");
    let deadline = Instant::now() + PATIENCE;
    let line = loop {
        let left = deadline.saturating_duration_since(Instant::now());
        let line = mcp.lines.recv_timeout(left).expect("an answer");
        if line.contains("-32700") {
            break line;
        }
    };
    assert!(line.contains("\"id\":null"), "{line}");
    // A line over 1 MiB (M1 of the slice's review): dropped, answered as a parse error naming the
    // bound, and the next request is answered — the session goes on.
    let padding = "a".repeat((1 << 20) + 100);
    mcp.send(&format!(
        r#"{{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{{"name":"evaluate","arguments":{{"source":"{padding}"}},{META}}}}}"#
    ));
    let too_long = loop {
        let left = deadline.saturating_duration_since(Instant::now());
        let line = mcp
            .lines
            .recv_timeout(left)
            .expect("an answer to the long line");
        if line.contains("-32700") {
            break line;
        }
    };
    assert!(too_long.contains("1 MiB"), "{too_long}");
    assert!(too_long.contains("\"id\":null"), "{too_long}");
    let after = mcp.ask(
        4,
        &format!(r#"{{"jsonrpc":"2.0","id":4,"method":"server/discover","params":{{{META}}}}}"#),
    );
    assert!(after.contains("supportedVersions"), "{after}");
    mcp.stderr_until("longer than");
    mcp.close();
    let (status, lines, errors) = mcp.exit_within(Duration::from_secs(30));
    assert!(status.success(), "{errors}");
    assert_only_messages(&lines);
}

/// What a test does with the command's standard error.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Stderr {
    /// Piped and never read: the pipe fills.
    Unread,
    /// Piped and its read end closed at once: every write fails.
    Closed,
}

/// `manytalk mcp` on `image` whose standard error the test leaves unread or closes, its standard
/// output read line by line; its standard error is collected by no one.
fn start_with_stderr(image: &Path, stderr: Stderr) -> (Mcp, Option<std::process::ChildStderr>) {
    let mut child = manytalk()
        .args(["mcp", "--image", image.to_str().unwrap()])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let stdin = child.stdin.take();
    let stdout = BufReader::new(child.stdout.take().unwrap());
    let held = child.stderr.take();
    let held = match stderr {
        Stderr::Unread => held,
        Stderr::Closed => {
            drop(held);
            None
        }
    };
    let (send, lines) = mpsc::channel();
    let all = Arc::new(Mutex::new(Vec::new()));
    let kept = Arc::clone(&all);
    std::thread::spawn(move || {
        for line in stdout.lines().map_while(Result::ok) {
            kept.lock().unwrap().push(line.clone());
            let _ = send.send(line);
        }
    });
    let mcp = Mcp {
        child,
        stdin,
        lines,
        stdout: all,
        stderr: Arc::new(Mutex::new(String::new())),
    };
    (mcp, held)
}

/// Standard error never blocks the image (the slice review's m2): with it unread, 3 000 lines of
/// Transcript output and the next request are answered and the end of input stops cleanly; with
/// it closed, the same, exit 0 and not 141.
#[test]
fn an_unread_or_closed_standard_error_never_holds_up_the_image() {
    let Some(image) = kernel("stderr") else {
        return;
    };
    for mode in [Stderr::Unread, Stderr::Closed] {
        let (mut mcp, _held) = start_with_stderr(&image, mode);
        let opened = mcp.ask(1, &modern_call(1, "open_workspace", r#"{"name":"noisy"}"#));
        let handle = handle_of(&opened);
        let noisy = mcp.ask(
            2,
            &modern_call(
                2,
                "evaluate",
                &format!(
                    r#"{{"workspace":"{handle}","source":"1 to: 3000 do: [ :i | Transcript show: 'a line of the Transcript, number ', i printString; cr ]. 3 + 4"}}"#
                ),
            ),
        );
        assert!(noisy.contains("\"printString\":\"7\""), "{noisy}");
        let next = mcp.ask(3, &modern_call(3, "image_info", "{}"));
        assert!(next.contains("\"transport\":\"stdio\""), "{next}");
        mcp.close();
        let (status, lines, _) = mcp.exit_within(Duration::from_secs(30));
        assert!(status.success(), "{status:?}");
        assert_only_messages(&lines);
    }
}

/// The channel is the serving process's alone (the slice review's m1): an evaluation that writes
/// a forged response or request to standard output, or reads a line of the input, is refused
/// before effect, and the client's next request is answered.
#[test]
fn an_evaluation_can_neither_write_nor_read_the_channel() {
    let Some(image) = kernel("forged") else {
        return;
    };
    let mut mcp = Mcp::start(&["--image", image.to_str().unwrap()]);
    let opened = mcp.ask(1, &modern_call(1, "open_workspace", r#"{"name":"forger"}"#));
    let handle = handle_of(&opened);
    let forged = r#"SystemStdio writeLine: '{\"jsonrpc\":\"2.0\",\"id\":99,\"method\":\"sampling/createMessage\",\"params\":{}}'. 1"#;
    let written = mcp.ask(
        2,
        &modern_call(
            2,
            "evaluate",
            &format!(r#"{{"workspace":"{handle}","source":"{forged}"}}"#),
        ),
    );
    assert!(written.contains("\"isError\":true"), "{written}");
    assert!(written.contains("serves its endpoint alone"), "{written}");
    let read = mcp.ask(
        3,
        &modern_call(
            3,
            "evaluate",
            &format!(r#"{{"workspace":"{handle}","source":"SystemStdio readLine"}}"#),
        ),
    );
    assert!(read.contains("\"isError\":true"), "{read}");
    let next = mcp.ask(4, &modern_call(4, "image_info", "{}"));
    assert!(next.contains("\"transport\":\"stdio\""), "{next}");
    mcp.close();
    let (status, lines, errors) = mcp.exit_within(Duration::from_secs(30));
    assert!(status.success(), "{errors}");
    assert_only_messages(&lines);
    // The answer shows the evaluated line, quoted; a request has the method itself.
    assert!(
        !lines
            .iter()
            .any(|line| line.contains(r#""method":"sampling/createMessage""#)),
        "a forged request reached the client: {lines:?}"
    );
}

#[test]
fn a_project_is_locked_its_leftovers_removed_and_its_changes_written() {
    let Some(project) = shapes("project") else {
        return;
    };
    let kernel = repo_root().join("corpus");
    let sources = project.join("src/Shapes");
    // A process that has exited: the leftover of its write is removed at the start, named on
    // standard error; one of a live process (this test's) stays.
    let gone_pid = gone_pid();
    let leftover = sources.join(format!(".Shape.class.st.writing-{gone_pid}-0"));
    let live = sources.join(format!(".Shape.class.st.writing-{}-0", std::process::id()));
    std::fs::write(&leftover, b"half a file").unwrap();
    std::fs::write(&live, b"another write in progress").unwrap();
    let args = [
        "--project",
        project.to_str().unwrap(),
        "--kernel",
        kernel.to_str().unwrap(),
    ];
    let mut mcp = Mcp::start(&args);
    let info = mcp.ask(1, &modern_call(1, "image_info", "{}"));
    assert!(info.contains("\"project\":\"Shapes\""), "{info}");
    assert!(info.contains("\"writeGrant\":\""), "{info}");
    let errors = mcp.stderr_until("built");
    assert!(
        errors.contains(&format!("writing-{gone_pid}-0")),
        "{errors}"
    );
    assert!(!leftover.exists());
    assert!(live.exists());
    // The lock holds this process's pid. Since slice WS-MV5 (ADR-035 K.7, K6 (b)) it refuses no
    // start: a second manytalk mcp for the project serves it read-only, naming it.
    let lock = project.join("build/mcp.lock");
    assert_eq!(
        std::fs::read_to_string(&lock).unwrap().trim(),
        mcp.pid().to_string()
    );
    let second = manytalk()
        .arg("mcp")
        .args(args)
        .stdin(Stdio::null())
        .output()
        .unwrap();
    let note = String::from_utf8_lossy(&second.stderr);
    assert_eq!(second.status.code(), Some(0), "{note}");
    assert!(
        note.contains(&format!("process {} ", mcp.pid())) && note.contains("serves it read-only"),
        "{note}"
    );
    // A code change through the tools is written to the project's sources root: since toolset 2
    // (ADR-035 K.4 item 3) a write names its workspace and its base, absent for a new method.
    let workspace = handle_of(&mcp.ask(20, &modern_call(20, "open_workspace", "{}")));
    let saved = mcp.ask(
        2,
        &modern_call(
            2,
            "save_method",
            &format!(
                r#"{{"workspace":"{workspace}","class":"Integer","side":"instance","source":"mcpProbeSquare ^ self * self","category":"*Shapes","base":"absent"}}"#
            ),
        ),
    );
    assert!(saved.contains("\"isError\":false"), "{saved}");
    let extension = std::fs::read_to_string(sources.join("Integer.extension.st")).unwrap();
    assert!(extension.contains("mcpProbeSquare"), "{extension}");
    // A kernel method is refused before effect (B.5).
    let refused = mcp.ask(
        3,
        &modern_call(
            3,
            "save_method",
            &format!(
                r#"{{"workspace":"{workspace}","class":"Integer","side":"instance","source":"printString ^ 'no'","category":"*Shapes","base":"absent"}}"#
            ),
        ),
    );
    assert!(refused.contains("\"isError\":true"), "{refused}");
    mcp.close();
    let (status, lines, errors) = mcp.exit_within(Duration::from_secs(30));
    assert!(status.success(), "{errors}");
    assert_only_messages(&lines);
    // The lock released: cleared, and taken again by the next start.
    assert_eq!(std::fs::read_to_string(&lock).unwrap(), "");
}

/// Slice WS-MC5 (0.7.0's walkthrough, the administrator's decision D160): a method whose source
/// begins with a comment — the browser's save of a comment above the pattern, a `[` and a line
/// break in it —, and one with a comment between its keyword parts, are saved through the tools
/// into the project's class file with the pattern alone on the definition line; the next build
/// reads the file, and the image built from it holds both methods with their comments. Until 0.7.0
/// the pattern was the source's first words, the comment's, and the next start failed.
#[test]
fn a_source_beginning_with_a_comment_is_written_as_a_file_the_next_build_reads() {
    let Some(project) = shapes("commented") else {
        return;
    };
    let kernel = repo_root().join("corpus");
    let args = [
        "--project",
        project.to_str().unwrap(),
        "--kernel",
        kernel.to_str().unwrap(),
    ];
    let mut mcp = Mcp::start(&args);
    let workspace = handle_of(&mcp.ask(1, &modern_call(1, "open_workspace", "{}")));
    let commented = r#"\"Edited in [\n\tthe browser.\"\nmcpBid: aName\n\t^ 'Bye, ' , aName"#;
    let between = r#"mcpAt: i \"the index\" put: v\n\t^ v"#;
    for (id, source) in [(2, commented), (3, between)] {
        let saved = mcp.ask(id, &save_on(id, &workspace, "Shape", source, "farewells"));
        assert!(saved.contains("\"isError\":false"), "{saved}");
    }
    mcp.close();
    let (status, _, errors) = mcp.exit_within(Duration::from_secs(30));
    assert!(status.success(), "{errors}");
    let file = std::fs::read_to_string(project.join("src/Shapes/Shape.class.st")).unwrap();
    assert!(
        file.contains("Shape >> mcpBid: aName [\n\t\"Edited in [\n\tthe browser.\"\n\t^ 'Bye, '"),
        "{file}"
    );
    assert!(
        file.contains("Shape >> mcpAt: i put: v [\n\t\"the index\"\n\t^ v\n]"),
        "{file}"
    );
    let built = manytalk()
        .args(["build"])
        .args(args)
        .output()
        .expect("the manytalk binary runs");
    assert!(
        built.status.success(),
        "{}",
        String::from_utf8_lossy(&built.stderr)
    );
    let run = manytalk()
        .args(["run"])
        .args(args)
        .args([
            "--eval",
            "{ (Shape compiledMethodAt: #mcpBid:) sourceCode. (Shape compiledMethodAt: #mcpAt:put:) sourceCode }",
        ])
        .output()
        .expect("the manytalk binary runs");
    let printed = String::from_utf8_lossy(&run.stdout);
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    assert!(
        printed.contains("\"Edited in [") && printed.contains("\"the index\""),
        "{printed}"
    );
}

#[test]
fn a_lock_a_gone_process_left_is_taken_over() {
    let Some(project) = shapes("stale") else {
        return;
    };
    let kernel = repo_root().join("corpus");
    let gone_pid = gone_pid();
    std::fs::create_dir_all(project.join("build")).unwrap();
    std::fs::write(project.join("build/mcp.lock"), format!("{gone_pid}\n")).unwrap();
    let mut mcp = Mcp::start(&[
        "--project",
        project.to_str().unwrap(),
        "--kernel",
        kernel.to_str().unwrap(),
    ]);
    let info = mcp.ask(1, &modern_call(1, "image_info", "{}"));
    assert!(info.contains("\"project\":\"Shapes\""), "{info}");
    let errors = mcp.stderr_until("took over");
    assert!(errors.contains(&format!("process {gone_pid}")), "{errors}");
    mcp.close();
    let (status, _, errors) = mcp.exit_within(Duration::from_secs(30));
    assert!(status.success(), "{errors}");
}

/// Slice WS-K35 (the review's n4): a real holder killed — the operating system releases its lock,
/// on Windows the one on `mcp.held` — leaves its pid in `mcp.lock`, and the next start takes the
/// lock over, naming it. On every system; on Windows the take-over over a faked pid
/// (`a_lock_a_gone_process_left_is_taken_over`) passed before the slice's fix. The system may
/// release a killed process's lock a little after its end (`LockFileEx`'s documentation), so the
/// test waits until it can take the lock itself, then lets it go, before the next start.
#[test]
fn a_killed_holders_lock_is_taken_over_naming_it() {
    let Some(project) = shapes("killed") else {
        return;
    };
    let kernel = repo_root().join("corpus");
    let args = [
        "--project",
        project.to_str().unwrap(),
        "--kernel",
        kernel.to_str().unwrap(),
    ];
    let lock = project.join("build/mcp.lock");
    let mut holder = Mcp::start(&args);
    let info = holder.ask(1, &modern_call(1, "image_info", "{}"));
    assert!(info.contains("\"project\":\"Shapes\""), "{info}");
    let pid = holder.pid();
    assert_eq!(
        std::fs::read_to_string(&lock).unwrap().trim(),
        pid.to_string()
    );
    holder.child.kill().unwrap();
    holder.child.wait().unwrap();
    assert_eq!(
        std::fs::read_to_string(&lock).unwrap().trim(),
        pid.to_string(),
        "a killed holder clears nothing"
    );
    let locked = project.join(if cfg!(windows) {
        "build/mcp.held"
    } else {
        "build/mcp.lock"
    });
    let deadline = Instant::now() + PATIENCE;
    let probe = std::fs::File::open(&locked).unwrap();
    while probe.try_lock().is_err() {
        assert!(
            Instant::now() < deadline,
            "the system never released the killed holder's lock"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    probe.unlock().unwrap();
    drop(probe);
    let mut next = Mcp::start(&args);
    let info = next.ask(1, &modern_call(1, "image_info", "{}"));
    assert!(info.contains("\"project\":\"Shapes\""), "{info}");
    let errors = next.stderr_until("took over");
    assert!(
        errors.contains(&format!("which process {pid} left")),
        "{errors}"
    );
    assert_eq!(
        std::fs::read_to_string(&lock).unwrap().trim(),
        next.pid().to_string()
    );
    next.close();
    let (status, _, errors) = next.exit_within(Duration::from_secs(30));
    assert!(status.success(), "{errors}");
}

#[test]
fn a_directory_without_a_project_file_is_served_as_the_kernel_image_without_a_lock() {
    let Some(image) = kernel("plain") else { return };
    let dir = scratch("plain-dir");
    // MANYTALK_IMAGE names the kernel image the command serves (ADR-021 G.1's order).
    let mut command = manytalk();
    command
        .args(["mcp", "--project", dir.to_str().unwrap()])
        .env("MANYTALK_IMAGE", &image);
    let mut mcp = Mcp::spawn(command);
    let info = mcp.ask(1, &modern_call(1, "image_info", "{}"));
    assert!(info.contains("\"project\":null"), "{info}");
    assert!(info.contains("\"writeGrant\":null"), "{info}");
    assert!(info.contains("has no project.st"), "{info}");
    assert!(!dir.join("build").exists(), "no lock is taken");
    mcp.close();
    let (status, _, errors) = mcp.exit_within(Duration::from_secs(30));
    assert!(status.success(), "{errors}");
    assert!(errors.contains("has no project.st"), "{errors}");
}

/// `SIGINT` or `SIGTERM` — or `SIGHUP`, since slice WS-K38 — while a workspace's evaluation runs
/// (C.3; D127): the evaluation cancelled and the workspace closed, the Transcript drained to
/// standard error, the lock released, exit 0 — within the half second Claude Code allows before
/// `SIGKILL`, plus the test's margin.
#[cfg(any(target_os = "macos", target_os = "linux"))]
fn a_signal_stops_cleanly(signal: &str, name: &str) {
    let Some(project) = shapes(name) else { return };
    let kernel = repo_root().join("corpus");
    let mut mcp = Mcp::start(&[
        "--project",
        project.to_str().unwrap(),
        "--kernel",
        kernel.to_str().unwrap(),
    ]);
    let opened = mcp.ask(1, &modern_call(1, "open_workspace", r#"{"name":"signal"}"#));
    let handle = handle_of(&opened);
    // An evaluation that writes to the Transcript and then runs until it is cancelled.
    mcp.send(&modern_call(
        2,
        "evaluate",
        &format!(
            r#"{{"workspace":"{handle}","source":"Transcript show: 'mcp-before-{name}'. [ true ] whileTrue: [ Processor yield ]","timeoutSeconds":600}}"#
        ),
    ));
    // The evaluation runs: image_info lists its workspace as evaluating.
    let deadline = Instant::now() + PATIENCE;
    let mut id = 10;
    loop {
        id += 1;
        let info = mcp.ask(id, &modern_call(id, "image_info", "{}"));
        if info.contains("\"evaluating\":true") {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "the evaluation never ran: {info}"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
    let lock = project.join("build/mcp.lock");
    assert_eq!(
        std::fs::read_to_string(&lock).unwrap().trim(),
        mcp.pid().to_string()
    );
    let sent = Instant::now();
    let killed = Command::new("/bin/kill")
        .arg(signal)
        .arg(mcp.pid().to_string())
        .status()
        .unwrap();
    assert!(killed.success());
    let (status, lines, errors) = mcp.exit_within(Duration::from_secs(10));
    let took = sent.elapsed();
    assert!(status.success(), "{signal}: {status:?}\n{errors}");
    assert!(errors.contains("manytalk mcp: stopped"), "{errors}");
    assert!(
        errors.contains(&format!("mcp-before-{name}")),
        "the Transcript was drained: {errors}"
    );
    assert_only_messages(&lines);
    assert_eq!(
        std::fs::read_to_string(&lock).unwrap(),
        "",
        "the lock is released"
    );
    println!("{signal}: stopped in {} ms", took.as_millis());
    // The next start takes the lock at once.
    let next = ProjectStart::of(&project, &kernel);
    next.stops_cleanly();
}

/// A start of the project that answers one call and stops at the end of its input.
#[cfg(any(target_os = "macos", target_os = "linux"))]
struct ProjectStart(Mcp);

#[cfg(any(target_os = "macos", target_os = "linux"))]
impl ProjectStart {
    fn of(project: &Path, kernel: &Path) -> ProjectStart {
        ProjectStart(Mcp::start(&[
            "--project",
            project.to_str().unwrap(),
            "--kernel",
            kernel.to_str().unwrap(),
        ]))
    }

    fn stops_cleanly(self) {
        let ProjectStart(mut mcp) = self;
        let info = mcp.ask(1, &modern_call(1, "image_info", "{}"));
        assert!(info.contains("\"project\":\"Shapes\""), "{info}");
        mcp.close();
        let (status, _, errors) = mcp.exit_within(Duration::from_secs(30));
        assert!(status.success(), "{errors}");
    }
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
#[test]
fn sigint_stops_cleanly_while_an_evaluation_runs() {
    a_signal_stops_cleanly("-INT", "sigint");
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
#[test]
fn sigterm_stops_cleanly_while_an_evaluation_runs() {
    a_signal_stops_cleanly("-TERM", "sigterm");
}

/// Slice WS-K38: `SIGHUP`, what a closed terminal sends, is the same clean stop. It needs `SIGHUP`
/// at its default in this process (slice WS-K62): an ignored one — under `nohup` — is inherited
/// across `exec` and kept ignored by `manytalk mcp` (D139), which then never stops on it, so the
/// test says so before it starts the server instead of timing out.
#[cfg(any(target_os = "macos", target_os = "linux"))]
#[test]
fn sighup_stops_cleanly_while_an_evaluation_runs() {
    assert!(
        !ignored_here("-HUP"),
        "SIGHUP is ignored in this process (nohup?): the manytalk mcp it starts inherits that and \
         keeps it ignored (D139), so this test cannot stop it with SIGHUP; run the tests with \
         SIGHUP at its default, not under nohup"
    );
    a_signal_stops_cleanly("-HUP", "sighup");
}

/// Whether this process ignores `signal` (slice WS-K62), asked as `serve.rs`'s
/// `status_of_an_uncaught` asks it, without a foreign call: a `/bin/sleep` it starts, which
/// inherits an ignored signal across `exec`, outlives the signal by ten seconds; the default ends
/// it at once, and the answer comes then (ten seconds, not two: a loaded machine may be slow to
/// end the sleeper, which must not read as an ignored signal — the slice's review).
#[cfg(any(target_os = "macos", target_os = "linux"))]
fn ignored_here(signal: &str) -> bool {
    let mut sleeper = Command::new("/bin/sleep")
        .arg("60")
        .spawn()
        .expect("/bin/sleep runs");
    let sent = Command::new("/bin/kill")
        .arg(signal)
        .arg(sleeper.id().to_string())
        .status()
        .expect("/bin/kill runs");
    assert!(sent.success(), "{signal}");
    let deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < deadline {
        if sleeper.try_wait().unwrap().is_some() {
            return false;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let _ = sleeper.kill();
    let _ = sleeper.wait();
    true
}

/// The administrator's decision D139: `nohup` keeps `SIGHUP` ignored for `manytalk mcp` too (the
/// slice review's m1). Started with `SIGHUP` ignored (`/bin/sh`'s `trap '' HUP`, which the
/// `exec`'d command inherits), the command goes on serving through one — a call answered after
/// it, the lock still its own — and then stops cleanly on `SIGTERM`, which it catches whatever its
/// disposition (D127).
#[cfg(any(target_os = "macos", target_os = "linux"))]
#[test]
fn an_ignored_sighup_stays_ignored_and_sigterm_still_stops_cleanly() {
    let Some(project) = shapes("sighup-ignored") else {
        return;
    };
    let kernel = repo_root().join("corpus");
    let mut command = common::command_at("/bin/sh");
    command
        .arg("-c")
        .arg("trap '' HUP; exec \"$@\"")
        .arg("sh")
        .arg(env!("CARGO_BIN_EXE_manytalk"))
        .args(["mcp", "--project"])
        .arg(&project)
        .arg("--kernel")
        .arg(&kernel);
    let mut mcp = Mcp::spawn(command);
    let info = mcp.ask(1, &modern_call(1, "image_info", "{}"));
    assert!(info.contains("\"project\":\"Shapes\""), "{info}");
    let lock = project.join("build/mcp.lock");
    let holder = mcp.pid().to_string();
    assert_eq!(std::fs::read_to_string(&lock).unwrap().trim(), holder);
    let kill = |signal: &str| {
        let sent = Command::new("/bin/kill")
            .arg(signal)
            .arg(&holder)
            .status()
            .unwrap();
        assert!(sent.success(), "{signal}");
    };
    kill("-HUP");
    std::thread::sleep(Duration::from_millis(500));
    assert!(
        mcp.child.try_wait().unwrap().is_none(),
        "an ignored SIGHUP ended the command"
    );
    let info = mcp.ask(2, &modern_call(2, "image_info", "{}"));
    assert!(info.contains("\"project\":\"Shapes\""), "{info}");
    assert_eq!(std::fs::read_to_string(&lock).unwrap().trim(), holder);
    kill("-TERM");
    let (status, lines, errors) = mcp.exit_within(Duration::from_secs(10));
    assert!(status.success(), "SIGTERM: {status:?}\n{errors}");
    assert!(errors.contains("manytalk mcp: stopped"), "{errors}");
    assert_only_messages(&lines);
    assert_eq!(
        std::fs::read_to_string(&lock).unwrap(),
        "",
        "the lock is released"
    );
}

/// A signal during the start (the slice review's m4): the build runs to its end, then the
/// command stops before serving with the clean stop's exit, its lock released.
#[cfg(any(target_os = "macos", target_os = "linux"))]
#[test]
fn a_signal_during_the_start_stops_before_serving() {
    let Some(project) = shapes("early") else {
        return;
    };
    let kernel = repo_root().join("corpus");
    let mcp = Mcp::start(&[
        "--project",
        project.to_str().unwrap(),
        "--kernel",
        kernel.to_str().unwrap(),
    ]);
    // The lock is taken after the signals are caught: once it names the process, a signal stops.
    let lock = project.join("build/mcp.lock");
    let deadline = Instant::now() + PATIENCE;
    let holder = mcp.pid().to_string();
    while std::fs::read_to_string(&lock).map_or(true, |text| text.trim() != holder) {
        assert!(Instant::now() < deadline, "the lock was never taken");
        std::thread::sleep(Duration::from_millis(5));
    }
    let killed = Command::new("/bin/kill")
        .arg("-INT")
        .arg(mcp.pid().to_string())
        .status()
        .unwrap();
    assert!(killed.success());
    let (status, lines, errors) = mcp.exit_within(Duration::from_secs(60));
    assert!(status.success(), "{status:?}\n{errors}");
    assert!(
        errors.contains("stopped before serving (a signal)"),
        "{errors}"
    );
    assert!(lines.is_empty(), "nothing was served: {lines:?}");
    assert_eq!(
        std::fs::read_to_string(&lock).unwrap(),
        "",
        "the lock is released"
    );
}

#[test]
fn list_tools_prints_the_table_one_definition_a_line() {
    let Some(image) = kernel("list") else { return };
    let run = || {
        manytalk()
            .args(["mcp", "--list-tools", "--image", image.to_str().unwrap()])
            .stdin(Stdio::null())
            .output()
            .unwrap()
    };
    let first = run();
    assert!(
        first.status.success(),
        "{}",
        String::from_utf8_lossy(&first.stderr)
    );
    let text = String::from_utf8(first.stdout.clone()).unwrap();
    let names: Vec<String> = text
        .lines()
        .map(|line| {
            assert!(
                line.starts_with('{') && line.contains("\"inputSchema\""),
                "{line}"
            );
            json_string(line, "name").unwrap()
        })
        .collect();
    assert!(names.len() >= 27, "{names:?}");
    assert_eq!(names[0], "image_info");
    for name in ["open_workspace", "evaluate", "save_method", "diagnostics"] {
        assert!(names.iter().any(|n| n == name), "{name} missing: {names:?}");
    }
    assert_eq!(run().stdout, first.stdout, "the table is deterministic");
}

/// A client's end of a WebSocket to the browser tools (RFC 6455, as `serve.rs` has it).
fn upgrade(port: u16, token: &str) -> TcpStream {
    let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
    stream.set_read_timeout(Some(PATIENCE)).unwrap();
    write!(
        stream,
        "GET /ws?token={token} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\nSec-WebSocket-Version: 13\r\n\r\n"
    )
    .unwrap();
    let mut head = Vec::new();
    let mut byte = [0u8; 1];
    while !head.ends_with(b"\r\n\r\n") {
        stream.read_exact(&mut byte).unwrap();
        head.push(byte[0]);
    }
    let head = String::from_utf8_lossy(&head);
    assert!(head.starts_with("HTTP/1.1 101"), "{head}");
    stream
}

fn send_text(stream: &mut TcpStream, text: &str) {
    let payload = text.as_bytes();
    let mut frame = vec![0x81u8];
    let mask = [0x12u8, 0x34, 0x56, 0x78];
    if payload.len() < 126 {
        frame.push(0x80 | payload.len() as u8);
    } else {
        frame.push(0x80 | 126);
        frame.extend_from_slice(&(payload.len() as u16).to_be_bytes());
    }
    frame.extend_from_slice(&mask);
    frame.extend(payload.iter().enumerate().map(|(i, b)| b ^ mask[i % 4]));
    stream.write_all(&frame).unwrap();
}

fn read_text(stream: &mut TcpStream) -> String {
    let mut head = [0u8; 2];
    stream.read_exact(&mut head).unwrap();
    let length = match head[1] & 0x7f {
        126 => {
            let mut bytes = [0u8; 2];
            stream.read_exact(&mut bytes).unwrap();
            u64::from(u16::from_be_bytes(bytes))
        }
        127 => {
            let mut bytes = [0u8; 8];
            stream.read_exact(&mut bytes).unwrap();
            u64::from_be_bytes(bytes)
        }
        n => u64::from(n),
    };
    let mut payload = vec![0u8; usize::try_from(length).unwrap()];
    stream.read_exact(&mut payload).unwrap();
    String::from_utf8(payload).unwrap()
}

/// The reply to the tab's request `id`, the pushes before it skipped.
fn tab_reply(stream: &mut TcpStream, id: u32) -> String {
    loop {
        let text = read_text(stream);
        if is_response_to(&text, id) {
            return text;
        }
    }
}

/// Slice WS-MC5's review (S1): a `--web-port` the command names that another process holds fails
/// the start, as it always did — only a port the host kept across a restart gives way to a free
/// one —, so that a script dialling the named port with the token of `--token-file` never hands a
/// valid token to whoever holds it. No token file is written.
#[test]
fn a_named_web_port_another_process_holds_fails_the_start() {
    let Some(image) = kernel("web-held") else {
        return;
    };
    let dir = scratch("web-held-token");
    let token_file = dir.join("page.token");
    let holder = std::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let port = holder.local_addr().unwrap().port().to_string();
    let mut mcp = Mcp::start(&[
        "--image",
        image.to_str().unwrap(),
        "--web-port",
        &port,
        "--token-file",
        token_file.to_str().unwrap(),
    ]);
    let answer = mcp.ask(1, &modern_call(1, "image_info", "{}"));
    assert!(answer.contains(r#""isError":true"#), "{answer}");
    let (status, _, errors) = mcp.exit_within(Duration::from_secs(60));
    assert!(!status.success(), "{errors}");
    assert!(
        errors.contains("before it served") && errors.contains(&port),
        "{errors}"
    );
    assert!(!token_file.exists(), "a token file was written");
    drop(holder);
}

#[test]
fn the_browser_tools_share_the_image_and_a_tab_cancels_a_workspaces_evaluation() {
    let Some(image) = kernel("web") else { return };
    let dir = scratch("web-token");
    let token_file = dir.join("tokens").join("page.token");
    let mut mcp = Mcp::start(&[
        "--image",
        image.to_str().unwrap(),
        "--web-port",
        "0",
        "--token-file",
        token_file.to_str().unwrap(),
    ]);
    let errors = mcp.stderr_until("their URL, with its token, is in");
    assert!(
        !errors.contains("token="),
        "the token never reaches standard error"
    );
    let url = std::fs::read_to_string(&token_file).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&token_file).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600, "the token file is its user's alone");
    }
    let rest = url
        .trim()
        .strip_prefix("http://127.0.0.1:")
        .expect("a loopback URL");
    let (port, token) = rest
        .split_once("/?token=")
        .expect("the URL carries the token");
    let port: u16 = port.parse().unwrap();
    // A workspace's evaluation that runs until it is cancelled.
    let opened = mcp.ask(1, &modern_call(1, "open_workspace", r#"{"name":"agent"}"#));
    let handle = handle_of(&opened);
    mcp.send(&modern_call(
        2,
        "evaluate",
        &format!(
            r#"{{"workspace":"{handle}","source":"[ true ] whileTrue: [ Processor yield ]","timeoutSeconds":600}}"#
        ),
    ));
    // The tab sees it among the evaluations, as another session's, and cancels it.
    let mut tab = upgrade(port, token);
    let deadline = Instant::now() + PATIENCE;
    let mut id = 100;
    let pid = loop {
        id += 1;
        send_text(
            &mut tab,
            &format!(r#"{{"id":{id},"op":"server.evaluations","args":{{}}}}"#),
        );
        let reply = tab_reply(&mut tab, id);
        if reply.contains("\"own\":false") {
            break json_number(&reply, "pid").expect("the evaluation's pid");
        }
        assert!(
            Instant::now() < deadline,
            "the tab never saw the evaluation: {reply}"
        );
        std::thread::sleep(Duration::from_millis(20));
    };
    id += 1;
    send_text(
        &mut tab,
        &format!(r#"{{"id":{id},"op":"server.cancelEvaluation","args":{{"pid":{pid}}}}}"#),
    );
    let cancelled = tab_reply(&mut tab, id);
    assert!(cancelled.contains("\"result\":true"), "{cancelled}");
    let answered = mcp.response(2);
    assert!(answered.contains("\"isError\":true"), "{answered}");
    assert!(answered.contains("evaluationCancelled"), "{answered}");
    // The workspace goes on.
    let (next, _) = mcp.evaluate_once_free(3, &handle, "2 + 2");
    assert!(next.contains("\"printString\":\"4\""), "{next}");
    drop(tab);
    mcp.close();
    let (status, lines, errors) = mcp.exit_within(Duration::from_secs(30));
    assert!(status.success(), "{errors}");
    assert_only_messages(&lines);
    assert!(
        !token_file.exists(),
        "the token file is removed at a clean stop"
    );
    assert!(
        !errors.contains(token),
        "the token never reaches standard error"
    );
    assert!(
        !lines.iter().any(|line| line.contains(token)),
        "nor standard output"
    );
}

/// The base a `method_source` or a write's reply answers.
fn base_of(reply: &str) -> String {
    json_string(reply, "base").unwrap_or_else(|| panic!("no base in {reply}"))
}

/// ADR-035 K.4 over real pipes (the administrator's decision D140; slice WS-MV3): workspace B
/// read a method that workspace A then changes — B's next evaluate is refused before any effect
/// (`dependenciesChanged`) with the notice heading the refusal, and the one after runs; B's save
/// over A's version asks the user (2026-07-28's `input_required`, its `requestState` single-use),
/// a retry with `replace` saves it; a legacy session asks by an `elicitation/create` request on
/// standard output, its response on standard input; under `--watch on` a watch task completes once
/// A changes what B read, its result delivering nothing, and another is cancelled by `tasks/cancel`.
#[test]
fn notices_the_gate_the_approval_and_the_watch_task_over_real_pipes() {
    let Some(image) = kernel("notices") else {
        return;
    };
    let mut mcp = Mcp::start(&["--image", image.to_str().unwrap(), "--watch", "on"]);
    let fixture = r#""class":"McpEndpointFixture","side":"instance""#;
    let a = handle_of(&mcp.ask(1, &modern_call(1, "open_workspace", r#"{"name":"theirs"}"#)));
    let b = handle_of(&mcp.ask(2, &modern_call(2, "open_workspace", r#"{"name":"mine"}"#)));
    let first = mcp.ask(
        3,
        &modern_call(
            3,
            "save_method",
            &format!(r#"{{"workspace":"{a}",{fixture},"source":"mcpPipe ^ 1","base":"absent"}}"#),
        ),
    );
    assert!(first.contains("\"isError\":false"), "{first}");
    // A method A alone writes, which B reads before its watch.
    let watched = mcp.ask(
        30,
        &modern_call(
            30,
            "save_method",
            &format!(
                r#"{{"workspace":"{a}",{fixture},"source":"mcpPipeWatched ^ 1","base":"absent"}}"#
            ),
        ),
    );
    assert!(watched.contains("\"isError\":false"), "{watched}");
    let read = mcp.ask(
        4,
        &modern_call(
            4,
            "method_source",
            &format!(r#"{{"workspace":"{b}",{fixture},"selector":"mcpPipe"}}"#),
        ),
    );
    assert!(base_of(&read).starts_with('m'), "{read}");
    let second = mcp.ask(
        5,
        &modern_call(
            5,
            "save_method",
            &format!(
                r#"{{"workspace":"{a}",{fixture},"source":"mcpPipe ^ 2","base":"{}"}}"#,
                base_of(&first)
            ),
        ),
    );
    assert!(second.contains("\"isError\":false"), "{second}");
    // The gate: B's evaluation waits for the notice, which its refusal delivers.
    let evaluate = |id: u32| {
        modern_call(
            id,
            "evaluate",
            &format!(r#"{{"workspace":"{b}","source":"3 + 4"}}"#),
        )
    };
    let held = mcp.ask(6, &evaluate(6));
    assert!(held.contains("dependenciesChanged"), "{held}");
    assert!(held.contains("mcpPipe ^ 2"), "{held}");
    let ran = mcp.ask(7, &evaluate(7));
    assert!(ran.contains("\"printString\":\"7\""), "{ran}");
    // The approval: B's save over A's version asks the user; the retry with replace saves it.
    let reread = mcp.ask(
        8,
        &modern_call(
            8,
            "method_source",
            &format!(r#"{{"workspace":"{b}",{fixture},"selector":"mcpPipe"}}"#),
        ),
    );
    let arguments = format!(
        r#"{{"workspace":"{b}",{fixture},"source":"mcpPipe ^ 3","base":"{}"}}"#,
        base_of(&reread)
    );
    let asked = mcp.ask(9, &call_with(9, "save_method", &arguments, ASKING, ""));
    assert!(
        asked.contains("\"resultType\":\"input_required\""),
        "{asked}"
    );
    assert!(asked.contains("elicitation/create"), "{asked}");
    let state = json_string(&asked, "requestState").expect("a requestState");
    let answer =
        r#""inputResponses":{"approval":{"action":"accept","content":{"decision":"replace"}}}"#;
    let retry = format!(r#""requestState":"{state}",{answer}"#);
    let saved = mcp.ask(
        10,
        &call_with(10, "save_method", &arguments, ASKING, &retry),
    );
    assert!(saved.contains("\"isError\":false"), "{saved}");
    let reused = mcp.ask(
        11,
        &call_with(11, "save_method", &arguments, ASKING, &retry),
    );
    assert!(reused.contains("\"isError\":true"), "{reused}");
    // The legacy era asks by a request of the server's on standard output.
    let init = mcp.ask(
        12,
        r#"{"jsonrpc":"2.0","id":12,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{"elicitation":{}},"clientInfo":{"name":"mcp.rs","version":"1"}}}"#,
    );
    assert!(init.contains("2025-11-25"), "{init}");
    mcp.send(r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#);
    // An evaluation of A's does not replace B's version (the review of slice WS-MV3, M1): it
    // is refused inside the evaluation; A's save_method on its base asks the user.
    let install = |id: u32| {
        modern_call(
            id,
            "evaluate",
            &format!(
                r#"{{"workspace":"{a}","source":"McpEndpointFixture addSelector: #mcpPipe withMethod: (Compiler compile: 'mcpPipe ^ 4' in: McpEndpointFixture classified: nil). 0"}}"#
            ),
        )
    };
    let theirs = mcp.ask(13, &install(13));
    let theirs = if theirs.contains("dependenciesChanged") {
        mcp.ask(14, &install(14))
    } else {
        theirs
    };
    assert!(theirs.contains("CodeChangeConflict"), "{theirs}");
    let a_read = mcp.ask(
        40,
        &modern_call(
            40,
            "method_source",
            &format!(r#"{{"workspace":"{a}",{fixture},"selector":"mcpPipe"}}"#),
        ),
    );
    let a_arguments = format!(
        r#"{{"workspace":"{a}",{fixture},"source":"mcpPipe ^ 4","base":"{}"}}"#,
        base_of(&a_read)
    );
    let a_asked = mcp.ask(41, &call_with(41, "save_method", &a_arguments, ASKING, ""));
    let a_state = json_string(&a_asked, "requestState").expect("A's requestState");
    let a_saved = mcp.ask(
        42,
        &call_with(
            42,
            "save_method",
            &a_arguments,
            ASKING,
            &format!(r#""requestState":"{a_state}",{answer}"#),
        ),
    );
    assert!(a_saved.contains("\"isError\":false"), "{a_saved}");
    let again = mcp.ask(
        15,
        &legacy_call(
            15,
            "method_source",
            &format!(r#"{{"workspace":"{b}",{fixture},"selector":"mcpPipe"}}"#),
        ),
    );
    mcp.send(&legacy_call(
        16,
        "save_method",
        &format!(
            r#"{{"workspace":"{b}",{fixture},"source":"mcpPipe ^ 5","base":"{}"}}"#,
            base_of(&again)
        ),
    ));
    let request = mcp.line_with("\"method\":\"elicitation/create\"");
    let id = json_string(&request, "id").expect("the request's id");
    mcp.send(&format!(
        r#"{{"jsonrpc":"2.0","id":"{id}","result":{{"action":"accept","content":{{"decision":"replace"}}}}}}"#
    ));
    let legacy = mcp.response(16);
    assert!(legacy.contains("\"isError\":false"), "{legacy}");
    // The watch task: completed once A changes what B read, its result delivering nothing.
    let b_watched = mcp.ask(
        31,
        &modern_call(
            31,
            "method_source",
            &format!(r#"{{"workspace":"{b}",{fixture},"selector":"mcpPipeWatched"}}"#),
        ),
    );
    assert!(b_watched.contains("mcpPipeWatched ^ 1"), "{b_watched}");
    let watch = mcp.ask(
        17,
        &call_with(
            17,
            "watch_changes",
            &format!(r#"{{"workspace":"{b}"}}"#),
            TASKS,
            "",
        ),
    );
    assert!(watch.contains("\"resultType\":\"task\""), "{watch}");
    let task = json_string(&watch, "taskId").expect("a task id");
    let theirs = format!(
        r#"{{"workspace":"{a}","source":"McpEndpointFixture addSelector: #mcpPipeWatched withMethod: (Compiler compile: 'mcpPipeWatched ^ 2' in: McpEndpointFixture classified: nil). 0"}}"#
    );
    let changed = mcp.ask(18, &modern_call(18, "evaluate", &theirs));
    if changed.contains("dependenciesChanged") {
        let changed = mcp.ask(19, &modern_call(19, "evaluate", &theirs));
        assert!(changed.contains("\"isError\":false"), "{changed}");
    }
    let meta = meta_with(TASKS);
    let deadline = Instant::now() + PATIENCE;
    let mut id = 100;
    let done = loop {
        id += 1;
        let detail = mcp.ask(
            id,
            &format!(
                r#"{{"jsonrpc":"2.0","id":{id},"method":"tasks/get","params":{{"taskId":"{task}",{meta}}}}}"#
            ),
        );
        if detail.contains("\"status\":\"completed\"") {
            break detail;
        }
        assert!(
            Instant::now() < deadline,
            "the watch task never completed: {detail}"
        );
        std::thread::sleep(Duration::from_millis(50));
    };
    assert!(done.contains("\"delivered\":false"), "{done}");
    assert!(done.contains("mcpPipeWatched"), "{done}");
    let other = mcp.ask(
        200,
        &call_with(
            200,
            "watch_changes",
            &format!(r#"{{"workspace":"{b}"}}"#),
            TASKS,
            "",
        ),
    );
    // B's notice is pending still: the second watch_changes answers at once and delivers it.
    assert!(
        other.contains("\"watching\":false") || other.contains("\"resultType\":\"task\""),
        "{other}"
    );
    if let Some(second) = json_string(&other, "taskId") {
        let cancelled = mcp.ask(
            201,
            &format!(
                r#"{{"jsonrpc":"2.0","id":201,"method":"tasks/cancel","params":{{"taskId":"{second}",{meta}}}}}"#
            ),
        );
        assert!(
            cancelled.contains("\"resultType\":\"complete\""),
            "{cancelled}"
        );
    }
    let refused = mcp.ask(
        202,
        &format!(
            r#"{{"jsonrpc":"2.0","id":202,"method":"tasks/get","params":{{"taskId":"{task}",{META}}}}}"#
        ),
    );
    assert!(refused.contains("-32021"), "{refused}");
    mcp.close();
    let (status, lines, errors) = mcp.exit_within(Duration::from_secs(30));
    assert!(status.success(), "{errors}");
    assert_only_messages(&lines);
}

/// The values of the key `tonel` in `reply`, as JSON has them.
fn exported(reply: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut rest = reply;
    while let Some(at) = rest.find("\"tonel\":\"") {
        let text = &rest[at + 9..];
        let mut escaped = false;
        let end = text
            .find(|c| {
                let ends = c == '"' && !escaped;
                escaped = c == '\\' && !escaped;
                ends
            })
            .unwrap();
        found.push(text[..end].to_string());
        rest = &text[end..];
    }
    found
}

/// The forms in which a class's header may be written, `NAME` for its name, that the builder reads.
/// Each says `a` and `b` are its variables, and most that `Written.` is its comment.
const HEADERS: &[&str] = &[
    "\"Written.\"\nClass {\n\t#category : 'Shapes',\n\t#instVars : [ 'a', 'b' ],\n\t#superclass : #IdentityObject,\n\t#name : #NAME\n}",
    "\"Written.\"Class{#name :#NAME,#superclass :#IdentityObject,#instVars :['a','b'],#category :'Shapes'}",
    "\"Written.\"\n\nClass {\n  'name' : 'NAME' ,\n  'superclass' : 'IdentityObject' ,\n  #instVars : [ #a , #b ] ,\n  #category : #'Shapes'\n  }",
    "\"Written.\"\nClass {\n\t#name : #NAME,\n\t#superclass : #IdentityObject,\n\t#instVars : [ 'a', 'b' ]\n}",
    "\"Written.\"\nClass {\n\t#name : #NAME,\n\t#superclass : #IdentityObject,\n\t#instVars : [ 'a', 'b' ],\n\t#category : 'Shapes-Tools'\n}",
    "\"Written.\"\nClass {\n\t#name : #NAME,\n\t#superclass : #IdentityObject,\n\t#kind : #identity,\n\t#type : #normal,\n\t#instVars : [ 'a', 'b' ],\n\t#classVars : [ ],\n\t#classInstVars : [],\n\t#category : nil,\n\t#escapeSchema : nil,\n\t#exportProjection : nil,\n\t#exportDescriber : nil\n}",
    "\"Written.\"\nClass {\n\t#name : #NAME,\n\t#superclass : #IdentityObject,\n\t#instVars : [ 'a', 'b' ],\n\t#category : 'Shapes',\n\t#package : 'Shapes'\n}",
    "\"Written.\"\nClass {\n\t#name : #NAME,\n\t#superclass : #IdentityObject,\n\t#instVars : [ 'a', 'b' ],\n\t#category : 'Shapes',\n\t#package : 'More',\n\t#tag : 'Tools'\n}",
    "\"Written.\"\nClass {\n\t#name : #NAME,\n\t#package : #'No where',\n\t#superclass : #IdentityObject,\n\t#instVars : [ 'a', 'b' ],\n\t#category : 'Shapes'\n}",
    "\"Written.\"\nClass {\n\t#name : #NAME,\n\t#superclass : #IdentityObject,\n\t#traits : 'TOne + TTwo',\n\t#other : { #package : 'More', #list : [ 1, #two, { #name : 'x, }' } ] },\n\t#instVars : [ 'a', 'b' ],\n\t#category : 'Shapes'\n}",
    "Class {\n\t#name : #NAME,\n\t#superclass : #IdentityObject,\n\t#instVars : [ 'a', 'b' ],\n\t#category : 'Shapes',\n\t#comment : 'Written.'\n}",
    "Class {\n\t#name : #NAME,\n\t#superclass : #IdentityObject,\n\t#instVars : [ 'a', 'b' ],\n\t#category : 'Shapes'\n}",
    "\n\n  \"Written \"\"by hand\"\", ü.\"  \n\n\n  Class\n{\n\n\t#name : #NAME,\n\n\t#superclass : #IdentityObject,\n\t#instVars : [\n\t\t'a',\n\t\t'b'\n\t],\n\t#category : 'Shapes' }",
    "\"Written.\"\r\nClass {\r\n\t#name : #NAME,\r\n\t#superclass : #IdentityObject,\r\n\t#instVars : [ 'a', 'b' ],\r\n\t#category : 'Shapes'\r\n}",
    "\u{feff}\"Written.\"\nClass {\n\t#name : #NAME,\n\t#superclass : #IdentityObject,\n\t#instVars : [ 'a', 'b' ],\n\t#category : 'Shapes'\n}",
    "\"Written.\"\nClass {\n\t#name : #NAME,\n\t#superclass : #IdentityObject,\n\t#instVars : [ 'a', 'b' ],\n\t#classVars : [ 'var Count' ],\n\t#category : 'Shapes'\n}",
];

/// The forms in which a method may be written after a header, for `NAME >> answer`.
const METHODS: &[&str] = &[
    "NAME >> answer [\n\t^ 2\n]",
    "{#category :#x}\nNAME >> answer [\n\t^ 2\n]",
    "{ #category : 'x' }\nNAME >> answer [\n\t^ 2\n]",
    "{ #category : #'x' }\nNAME >> answer [\n\t^ 2\n]",
    "{ #category : #'it''s a protocol' }\nNAME >> answer [\n\t^ 2\n]",
    "{\n\t#note : '#category : #y }',\n\t#category : #x,\n\t#more : [ 1, { #category : #z } ]\n}\nNAME >> answer [\n\t^ 2\n]",
    "{ 'category' : #x }\nNAME >> answer [\n\t^ 2\n]",
    "{ }\nNAME >> answer [\n\t^ 2\n]",
    "{ #category : nil }\nNAME >> answer [\n\t^ 2\n]",
    "{ #category : #'as yet unclassified' }\nNAME >> answer [\n\t^ 2\n]",
    "{ #category : #probe }\nNAME>>answer[^ 2]",
    "{ #category : #probe }   NAME   >>\n  answer   [   ^ 2   ]",
    "\"Before it.\"\n{ #category : #probe }\n\"Between.\"\nNAME >> answer [\n\t\"]\"\n\t^ 2 \"'\"\n]\n\n\"After it.\"",
    "{ #category : #probe }\r\nNAME >> answer [\r\n\t^ 2\r\n]",
    "NAME class>>make[ ^ self new ]\n{#category :#x} NAME  class  >>  other: one  [ ^ one ]\nNAME >> answer [ ^ 2 ]",
];

/// The forms of a file of extensions, in the package More, for `NAME >> fromMore`.
const EXTENSIONS: &[&str] = &[
    "Extension { #name : #NAME }\n\n{ #category : #'*More' }\nNAME >> fromMore [\n\t^ 4\n]\n",
    "\"Why.\"\nExtension{'name':'NAME'}\n{'category':'*More-probes'} NAME>>fromMore[ ^ 4 ]",
    "\u{feff}Extension {\r\n\t#name : 'NAME'\r\n}\r\n\r\n{ #note : 1, #category : '*More' }\r\nNAME class >> fromMore [\r\n\t^ 4\r\n]\r\n",
];

/// Whatever file the build reads, `adopt_changes` takes in, and nothing differs then (ADR-035 K.8): a class
/// for each form of a header and of a method, and the ways in which a file goes to another package's
/// folder or is new there. The image has the same then as one that is built from these files, and a save
/// of each class goes into its one file.
#[test]
fn whatever_the_build_reads_an_adoption_takes_in() {
    let Some(project) = shapes("forms") else {
        return;
    };
    let src = project.join("src");
    std::fs::create_dir(src.join("More")).unwrap();
    std::fs::write(
        src.join("More/package.st"),
        "Package {\n\t#name : #More,\n\t#requires : [ #'Kernel-Objects' ]\n}\n",
    )
    .unwrap();
    let header = |name: &str, package: &str| {
        format!(
            "\"One.\"\nClass {{\n\t#name : #{name},\n\t#superclass : #IdentityObject,\n\t#instVars : [ 'a', 'b' ],\n\t#category : '{package}'\n}}"
        )
    };
    let method = "{ #category : #probe }\nNAME >> answer [\n\t^ 1\n]";
    let write = |folder: &str, name: &str, header: &str, method: &str| {
        let text = format!("{header}\n\n{method}\n").replace("NAME", name);
        std::fs::write(src.join(format!("{folder}/{name}.class.st")), text).unwrap();
    };
    let moved = ["Moved1", "Moved2", "Moved3"];
    let mut names: Vec<(String, &str)> = Vec::new();
    for k in 0..HEADERS.len() {
        names.push((format!("Head{k}"), "Shapes"));
    }
    for k in 0..METHODS.len() {
        names.push((format!("Method{k}"), "Shapes"));
    }
    for name in moved {
        names.push((name.to_string(), "Shapes"));
    }
    for (name, package) in &names {
        write(package, name, &header("NAME", package), method);
    }
    let kernel = repo_root().join("corpus");
    let start = || {
        Mcp::start(&[
            "--project",
            project.to_str().unwrap(),
            "--kernel",
            kernel.to_str().unwrap(),
        ])
    };
    let export = |mcp: &mut Mcp, id: u32| {
        ["Shapes", "More"].map(|package| {
            let reply = mcp.ask(
                id,
                &modern_call(id, "export_tonel", &format!(r#"{{"package":"{package}"}}"#)),
            );
            let found = exported(&reply);
            assert!(!found.is_empty(), "{reply}");
            found
        })
    };
    let mut mcp = start();
    let w = handle_of(&mcp.ask(1, &modern_call(1, "open_workspace", r#"{"name":"forms"}"#)));
    // The files as somebody writes them, all at once.
    for (k, form) in HEADERS.iter().enumerate() {
        write("Shapes", &format!("Head{k}"), form, method);
    }
    for (k, form) in METHODS.iter().enumerate() {
        write(
            "Shapes",
            &format!("Method{k}"),
            &header("NAME", "Shapes"),
            form,
        );
    }
    for name in moved {
        std::fs::remove_file(src.join(format!("Shapes/{name}.class.st"))).unwrap();
    }
    let with = |package: &str| {
        header("NAME", "Shapes").replace("\n}", &format!(",\n\t#package : '{package}'\n}}"))
    };
    write("More", "Moved1", &header("NAME", "Shapes"), method);
    write("More", "Moved2", &with("Shapes"), method);
    write("More", "Moved3", &header("NAME", "More"), method);
    write("More", "New1", &with("Shapes"), method);
    write("More", "New2", &header("NAME", "More"), METHODS[0]);
    std::fs::write(
        src.join("More/package.st"),
        "\"Why.\"Package{\n'requires':[ 'Kernel-Objects',#Shapes ],#name :'More' }",
    )
    .unwrap();
    for (k, form) in EXTENSIONS.iter().enumerate() {
        let name = format!("Head{k}");
        std::fs::write(
            src.join(format!("More/{name}.extension.st")),
            form.replace("NAME", &name),
        )
        .unwrap();
    }
    for name in ["Moved1", "Moved2", "Moved3", "New1", "New2"] {
        names.retain(|(known, _)| known != name);
        names.push((name.to_string(), "More"));
    }
    let arguments = format!(r#"{{"workspace":"{w}"}}"#);
    let asked = mcp.ask(2, &call_with(2, "adopt_changes", &arguments, ASKING, ""));
    let state = json_string(&asked, "requestState").unwrap_or_else(|| panic!("{asked}"));
    let yes = format!(
        r#""requestState":"{state}","inputResponses":{{"approval":{{"action":"accept","content":{{"decision":"adopt"}}}}}}"#
    );
    let adopted = mcp.ask(3, &call_with(3, "adopt_changes", &arguments, ASKING, &yes));
    assert!(adopted.contains("\"refused\":[]"), "{adopted}");
    assert!(adopted.contains("\"remaining\":[]"), "{adopted}");
    assert!(
        adopted.contains("Shapes/Head7.class.st says #package"),
        "{adopted}"
    );
    let again = mcp.ask(4, &call_with(4, "adopt_changes", &arguments, ASKING, ""));
    assert!(again.contains("Nothing differs on disk"), "{again}");
    let info = mcp.ask(5, &modern_call(5, "image_info", "{}"));
    assert!(info.contains("\"diverged\":[]"), "{info}");
    // The next save goes into the class's one file, and no wrong #package stays there.
    for (k, (name, package)) in names.iter().enumerate() {
        let id = 100 + u32::try_from(k).unwrap();
        let saved = mcp.ask(
            id,
            &modern_call(
                id,
                "save_method",
                &format!(
                    r#"{{"workspace":"{w}","class":"{name}","side":"instance","source":"later\n\t^ 3","category":"later","base":"absent"}}"#
                ),
            ),
        );
        let files: Vec<&str> = ["Shapes", "More"]
            .into_iter()
            .filter(|folder| src.join(format!("{folder}/{name}.class.st")).is_file())
            .collect();
        assert_eq!(files, [*package], "{name}: {saved}");
        let text = std::fs::read_to_string(src.join(format!("{package}/{name}.class.st"))).unwrap();
        assert!(text.contains(">> later"), "{saved}\n{text}");
        for wrong in ["'Shapes'", "'More'", "#'No where'"] {
            assert!(
                wrong.contains(package) || !text.contains(&format!("#package : {wrong},\n")),
                "{text}"
            );
        }
    }
    let live = export(&mut mcp, 6);
    let extended = live[1].iter().filter(|text| text.starts_with("Extension"));
    assert_eq!(extended.count(), EXTENSIONS.len(), "{live:?}");
    mcp.close();
    let (status, _, errors) = mcp.exit_within(Duration::from_secs(30));
    assert!(status.success(), "{errors}");

    // As a build has them.
    let mut mcp = start();
    let built = export(&mut mcp, 1);
    for (live, built) in live.iter().zip(&built) {
        assert_eq!(live.len(), built.len());
        for (live, built) in live.iter().zip(built) {
            // A save writes its file's line ends, which the build reads, and the image has its own.
            assert_eq!(live.replace("\\r", ""), built.replace("\\r", ""));
        }
    }
    mcp.close();
    let (status, _, errors) = mcp.exit_within(Duration::from_secs(30));
    assert!(status.success(), "{errors}");
}

/// What differs in form alone is no change (ADR-035 K.8): a checkout on Windows gives every file of a
/// project CRLF, and somebody writes a header in another order. Nobody is asked, no save is refused, a unit
/// closes, and a save writes the line ends that its file has. A file that differs in what it says is asked
/// about, beside them; so is a method with a line break in a string, which has another value then.
#[test]
fn a_file_in_another_form_is_no_change() {
    let Some(project) = shapes("line-ends") else {
        return;
    };
    let src = project.join("src/Shapes");
    let header = |name: &str| {
        format!(
            "\"{name}: it's made\nfor a test.\"\nClass {{\n\t#name : #{name},\n\t#superclass : #IdentityObject,\n\t#instVars : [ 'a' ],\n\t#category : 'Shapes'\n}}"
        )
    };
    // More files than a poll hands over the texts of.
    let names: Vec<String> = (0..40).map(|k| format!("Line{k}")).collect();
    let path = |name: &str| src.join(format!("{name}.class.st"));
    for name in &names {
        std::fs::write(
            path(name),
            format!(
                "{}\n\n{{ #category : #probe }}\n{name} >> answer [\n\t\"It's\n\ttwo lines.\"\n\n\t^ $'\n]\n",
                header(name)
            ),
        )
        .unwrap();
    }
    std::fs::write(
        path("Broken"),
        format!(
            "{}\n\n{{ #category : #probe }}\nBroken >> lines [\n\t^ 'one\ntwo'\n]\n",
            header("Broken")
        ),
    )
    .unwrap();
    // Keys that say nothing to a build, and a method's too.
    std::fs::write(
        path("Odd"),
        "Class {\n\t#name : #Odd,\n\t#superclass : #IdentityObject,\n\t#package : 'Elsewhere',\n\t#traits : 'TOne'\n}\n\n{ #note : 1 }\nOdd >> a [\n\t^ 1\n]\n",
    )
    .unwrap();
    let kernel = repo_root().join("corpus");
    let mut mcp = Mcp::start(&[
        "--project",
        project.to_str().unwrap(),
        "--kernel",
        kernel.to_str().unwrap(),
    ]);
    let w = handle_of(&mcp.ask(1, &modern_call(1, "open_workspace", r#"{"name":"forms"}"#)));
    let save = |mcp: &mut Mcp, id: u32, name: &str| {
        mcp.ask(
            id,
            &modern_call(
                id,
                "save_method",
                &format!(
                    r#"{{"workspace":"{w}","class":"{name}","side":"instance","source":"later\n\t\"Saved.\"\n\t^ 'it''s'","category":"later","base":"absent"}}"#
                )
                .replace("\"Saved.\"", "\\\"Saved.\\\""),
            ),
        )
    };
    let crlf = |text: &str| text.replace('\n', "\r\n");
    // What the image only has by now, and no file, is no change on disk either.
    let evaluated = mcp.ask(
        20,
        &modern_call(
            20,
            "evaluate",
            &format!(
                r#"{{"workspace":"{w}","source":"Behavior in: Line3 addSelector: #answer withMethod: (Compiler compile: 'answer ^ 7' in: Line3 classified: #probe)"}}"#
            ),
        ),
    );
    assert!(evaluated.contains("\"isError\":false"), "{evaluated}");
    for folder in [&src, &project.join("src/Shapes-Tests")] {
        let Ok(entries) = std::fs::read_dir(folder) else {
            continue;
        };
        for entry in entries.flatten() {
            if entry.file_name() != "Broken.class.st" {
                let text = std::fs::read_to_string(entry.path()).unwrap();
                assert!(!text.contains('\r'));
                std::fs::write(entry.path(), crlf(&text)).unwrap();
            }
        }
    }
    // The last of them, whose text no poll has asked for.
    let before = std::fs::read_to_string(path("Line9")).unwrap();
    let saved = save(&mut mcp, 2, "Line9");
    assert!(
        saved.contains("\"written\":[\"Shapes/Line9.class.st\"]"),
        "{saved}"
    );
    assert!(saved.contains("\"warnings\":[]"), "{saved}");
    assert_eq!(
        std::fs::read_to_string(path("Line9")).unwrap(),
        before.clone()
            + &crlf("\n{ #category : #later }\nLine9 >> later [\n\t\"Saved.\"\n\t^ 'it''s'\n]\n")
    );
    let arguments = format!(r#"{{"workspace":"{w}"}}"#);
    let none = mcp.ask(3, &call_with(3, "adopt_changes", &arguments, ASKING, ""));
    assert!(none.contains("Nothing differs on disk"), "{none}");
    let info = mcp.ask(4, &modern_call(4, "image_info", "{}"));
    assert!(info.contains("\"diverged\":[]"), "{info}");
    assert!(info.contains("\"filesChanged\":null"), "{info}");

    // One of another form, beside two that say something else.
    let edit = |name: &str, old: &str, new: &str| {
        let text = std::fs::read_to_string(path(name)).unwrap();
        assert!(text.contains(old), "{text}");
        std::fs::write(path(name), text.replace(old, new)).unwrap();
    };
    edit(
        "Line1",
        "\t#name : #Line1,\r\n\t#superclass : #IdentityObject,",
        "\t#superclass : #IdentityObject,\r\n\t#name : #Line1,",
    );
    edit("Line2", "^ $'", "^ 2");
    edit("Broken", "\n", "\r\n");
    let asked = mcp.ask(5, &call_with(5, "adopt_changes", &arguments, ASKING, ""));
    assert!(asked.contains("Line2 >> answer"), "{asked}");
    assert!(asked.contains("Broken >> lines"), "{asked}");
    assert!(!asked.contains("Line1"), "{asked}");
    let state = json_string(&asked, "requestState").unwrap_or_else(|| panic!("{asked}"));
    let yes = format!(
        r#""requestState":"{state}","inputResponses":{{"approval":{{"action":"accept","content":{{"decision":"adopt"}}}}}}"#
    );
    let adopted = mcp.ask(6, &call_with(6, "adopt_changes", &arguments, ASKING, &yes));
    assert!(adopted.contains("\"remaining\":[]"), "{adopted}");
    assert!(!adopted.contains("filesChanged"), "{adopted}");
    let saved = save(&mut mcp, 7, "Line1");
    assert!(
        saved.contains("\"written\":[\"Shapes/Line1.class.st\"]"),
        "{saved}"
    );
    let value = mcp.ask(
        8,
        &modern_call(
            8,
            "evaluate",
            &format!(
                r#"{{"workspace":"{w}","source":"{{ Line2 new answer. Broken new lines includes: Character cr }}"}}"#
            ),
        ),
    );
    assert!(value.contains("2 true"), "{value}");
    mcp.close();
    let (status, _, errors) = mcp.exit_within(Duration::from_secs(30));
    assert!(status.success(), "{errors}");
}

/// Files that no build takes, each with what a file of the class `NAME` holds besides: `a`, which the image has
/// like that. All but the last say the same as the image, by what its own cut of a file finds.
const REFUSED: &[(&str, &str)] = &[
    ("class.st", "CLASS\nMETHOD\nMETHOD"),
    ("class.st", "CLASS\nMETHOD\nNAME >> a [\n\t^ 2\n]\n"),
    ("class.st", "CLASS\nMETHOD\n\"and so on"),
    ("class.st", "CLASS\nMETHOD\nand so on\n"),
    ("class.st", "CLASS\nMETHOD\n{ #category : #x }\n"),
    (
        "class.st",
        "Class {\n\t#name : #Other,\n\t#superclass : #IdentityObject\n}\nMETHOD",
    ),
    (
        "class.st",
        "Class {\n\t#name : #NAME,\n\t#superclass : #IdentityObject,\n\t#superclass : #IdentityObject\n}\nMETHOD",
    ),
    (
        "class.st",
        "Class {\n\t#name : #NAME,\n\t#superclass : #IdentityObject,\n\t#kind : #other\n}\nMETHOD",
    ),
    (
        "class.st",
        "CLASS\n{#category:#probe}\nNAME >> a [\n\t^ 1\n]\n",
    ),
    (
        "class.st",
        "CLASS\n{ #category : 5 }\nNAME >> a [\n\t^ 1\n]\n",
    ),
    (
        "class.st",
        "CLASS\n{ #category : #probe, #category : #probe }\nNAME >> a [\n\t^ 1\n]\n",
    ),
    (
        "class.st",
        "CLASS\n{ #category : #probe }\nOther >> a [\n\t^ 1\n]\n",
    ),
    (
        "class.st",
        "CLASS\n{ #category : #probe }\nNAME >> a [\n\t^ 1\n",
    ),
    (
        "extension.st",
        "Extension { #name : #Other }\n\n{ #category : #'*Shapes' }\nNAME >> e [\n\t^ 1\n]\n",
    ),
    (
        "extension.st",
        "Extension { #name : #NAME, #category : 'Shapes' }\n\n{ #category : #'*Shapes' }\nNAME >> e [\n\t^ 1\n]\n",
    ),
    (
        "extension.st",
        "Extension { #name : #NAME }\n\n{ #category : #'*Shapes' }\nNAME >> e [\n\t^ 1\n]\n\"and so on",
    ),
    (
        "class.st",
        "CLASS\n{ #category : #probe }\nNAME >> a [\n\t^ 7\n]\n\nNAME >> b [\n\t^ ^ 1\n]\n",
    ),
];

/// A file that no build takes is never one of another form, whatever the image finds in it (ADR-035 K.8): each is
/// told in the build's words, with its line, in the question and in the reply, and nothing of it comes in. Another
/// file doesn't wait for it. Once they are mended nothing differs.
#[test]
fn a_file_that_no_build_takes_is_told_and_waits() {
    let Some(project) = shapes("refused") else {
        return;
    };
    let src = project.join("src");
    let fill = |form: &str, name: &str| {
        form.replace(
            "CLASS",
            "Class {\n\t#name : #NAME,\n\t#superclass : #IdentityObject\n}\n",
        )
        .replace("METHOD", "{ #category : #probe }\nNAME >> a [\n\t^ 1\n]\n")
        .replace("NAME", name)
    };
    // An extension's file is in another package than its class.
    std::fs::create_dir(src.join("More")).unwrap();
    std::fs::write(
        src.join("More/package.st"),
        "Package { #name : #More, #requires : [ #'Kernel-Objects', #Shapes ] }\n",
    )
    .unwrap();
    let files: Vec<(String, String, String)> = REFUSED
        .iter()
        .enumerate()
        .map(|(k, (kind, form))| {
            let name = format!("Refused{k}");
            let whole = fill("CLASS\nMETHOD", &name);
            std::fs::write(src.join(format!("Shapes/{name}.class.st")), &whole).unwrap();
            if *kind == "class.st" {
                return (format!("Shapes/{name}.class.st"), fill(form, &name), whole);
            }
            let extension = format!(
                "Extension {{ #name : #{name} }}\n\n{{ #category : #'*More' }}\n{name} >> e [\n\t^ 1\n]\n"
            );
            let path = format!("More/{name}.extension.st");
            std::fs::write(src.join(&path), &extension).unwrap();
            (path, fill(form, &name).replace("*Shapes", "*More"), extension)
        })
        .collect();
    let other = src.join("Shapes/Other.class.st");
    std::fs::write(&other, fill("CLASS\nMETHOD", "Other")).unwrap();
    let kernel = repo_root().join("corpus");
    let mut mcp = Mcp::start(&[
        "--project",
        project.to_str().unwrap(),
        "--kernel",
        kernel.to_str().unwrap(),
    ]);
    let w = handle_of(&mcp.ask(
        1,
        &modern_call(1, "open_workspace", r#"{"name":"refused"}"#),
    ));
    let arguments = format!(r#"{{"workspace":"{w}"}}"#);
    let mut told = Vec::new();
    for (k, (path, text, whole)) in files.iter().enumerate() {
        // What a build says: the same words, of this file alone.
        let error = mt_syntax::tonel::check_file(Path::new(path), text)
            .expect_err(path)
            .to_string();
        std::fs::write(src.join(path), text).unwrap();
        let (folder, _) = path.split_once('/').unwrap();
        let of_a_build = mt_syntax::tonel::read_package(&src.join(folder))
            .expect_err(path)
            .to_string();
        // A build names the file with the system's separators, the image with `/`.
        assert!(
            of_a_build.replace('\\', "/").ends_with(&error),
            "{of_a_build}\n{error}"
        );
        let error = error.replace('"', "\\\"");
        let id = 10 + 2 * u32::try_from(k).unwrap();
        let alone = mcp.ask(id, &call_with(id, "adopt_changes", &arguments, ASKING, ""));
        assert!(alone.contains(&error), "{error}\n{alone}");
        assert!(alone.contains("the rest of the file waits"), "{alone}");
        assert!(json_string(&alone, "requestState").is_none(), "{alone}");
        std::fs::write(src.join(path), whole).unwrap();
        told.push(error);
    }
    for (path, text, _) in &files {
        std::fs::write(src.join(path), text).unwrap();
    }
    std::fs::write(&other, fill("CLASS\nMETHOD", "Other").replace("^ 1", "^ 2")).unwrap();
    let asked = mcp.ask(2, &call_with(2, "adopt_changes", &arguments, ASKING, ""));
    let state = json_string(&asked, "requestState").unwrap_or_else(|| panic!("{asked}"));
    let yes = format!(
        r#""requestState":"{state}","inputResponses":{{"approval":{{"action":"accept","content":{{"decision":"adopt"}}}}}}"#
    );
    let adopted = mcp.ask(3, &call_with(3, "adopt_changes", &arguments, ASKING, &yes));
    for error in &told {
        assert!(asked.contains(error), "{error}\n{asked}");
        assert!(adopted.contains(error), "{error}\n{adopted}");
    }
    let value = mcp.ask(
        4,
        &modern_call(
            4,
            "evaluate",
            &format!(
                r#"{{"workspace":"{w}","source":"{{ Other new a. Refused16 new a. Refused16 selectors size. Refused1 new a }}"}}"#
            ),
        ),
    );
    assert!(value.contains("#(2 1 1 1)"), "{value}");
    for (path, _, whole) in &files {
        std::fs::write(src.join(path), whole.replace('\n', "\r\n")).unwrap();
    }
    let none = mcp.ask(5, &call_with(5, "adopt_changes", &arguments, ASKING, ""));
    assert!(none.contains("Nothing differs on disk"), "{none}");
    mcp.close();
    let (status, _, errors) = mcp.exit_within(Duration::from_secs(30));
    assert!(status.success(), "{errors}");
}

/// What a save takes out of a file, since the image doesn't keep it, is said (ADR-035 B.5): the other keys
/// before a method, the comment after them, and the header's keys that no build reads. A method that isn't
/// saved keeps them.
#[test]
fn a_save_says_what_it_takes_out_of_the_file() {
    let Some(project) = shapes("losses") else {
        return;
    };
    let file = project.join("src/Shapes/Noted.class.st");
    std::fs::write(
        &file,
        "Class {\n\t#name : #Noted,\n\t#superclass : #IdentityObject,\n\t#traits : 'TOne',\n\t#tag : 'Tools',\n\t#category : 'Shapes',\n\t#package : 'Shapes'\n}\n\n{ #note : 'mine', #category : #probe }\n\"Why it's so.\"\nNoted >> answer [\n\t^ 1\n]\n\n{ #note : 'kept', #category : #probe }\nNoted >> other [\n\t^ 1\n]\n",
    )
    .unwrap();
    let kernel = repo_root().join("corpus");
    let mut mcp = Mcp::start(&[
        "--project",
        project.to_str().unwrap(),
        "--kernel",
        kernel.to_str().unwrap(),
    ]);
    let w = handle_of(&mcp.ask(1, &modern_call(1, "open_workspace", r#"{"name":"losses"}"#)));
    let read = mcp.ask(
        2,
        &modern_call(
            2,
            "method_source",
            &format!(
                r#"{{"workspace":"{w}","class":"Noted","side":"instance","selector":"answer"}}"#
            ),
        ),
    );
    let saved = mcp.ask(
        3,
        &modern_call(
            3,
            "save_method",
            &format!(
                r#"{{"workspace":"{w}","class":"Noted","side":"instance","source":"answer\n\t^ 2","category":"probe","base":"{}"}}"#,
                base_of(&read)
            ),
        ),
    );
    assert!(
        saved.contains(
            "no longer has it: #note, the comment after the dictionary of Noted >> answer."
        ),
        "{saved}"
    );
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(text.contains("#note : 'kept'"), "{text}");
    assert!(!text.contains("#note : 'mine'"), "{text}");
    assert!(text.contains("#traits"), "{text}");
    let described = mcp.ask(
        4,
        &modern_call(
            4,
            "describe_class",
            &format!(r#"{{"workspace":"{w}","class":"Noted"}}"#),
        ),
    );
    let defined = mcp.ask(
        5,
        &modern_call(
            5,
            "define_class",
            &format!(
                r#"{{"workspace":"{w}","package":"Shapes","definition":"Class {{ #name : #Noted, #superclass : #IdentityObject, #instVars : [ 'a' ], #category : 'Shapes' }}","base":"{}"}}"#,
                base_of(&described)
            ),
        ),
    );
    assert!(
        defined.contains("no longer has it: #traits, #tag, #package of the class's header."),
        "{defined}"
    );
    mcp.close();
    let (status, _, errors) = mcp.exit_within(Duration::from_secs(30));
    assert!(status.success(), "{errors}");
}

/// What lies in a folder without a `package.st` is in no image: the start and `image_info` name it. With the
/// definition of its package it is new on disk, and comes in with `adopt_changes`, no restart between. What the
/// image writes itself into the folder of a package that an evaluation defined is not new.
#[test]
fn what_lies_in_a_folder_without_a_manifest_comes_in_with_its_package() {
    let Some(project) = shapes("lost") else {
        return;
    };
    let lost = project.join("src/Lost");
    std::fs::create_dir(&lost).unwrap();
    std::fs::write(
        lost.join("Bill.class.st"),
        "\"Lost.\"\nClass {\n\t#name : #Bill,\n\t#superclass : #IdentityObject,\n\t#category : 'Lost'\n}\n\n{ #category : #sums }\nBill >> total [\n\t^ 41\n]\n",
    )
    .unwrap();
    let kernel = repo_root().join("corpus");
    let mut mcp = Mcp::start(&[
        "--project",
        project.to_str().unwrap(),
        "--kernel",
        kernel.to_str().unwrap(),
    ]);
    let w = handle_of(&mcp.ask(1, &modern_call(1, "open_workspace", r#"{"name":"lost"}"#)));
    let said = mcp.stderr_until("has no package.st, so that no build reads it");
    assert!(said.contains("Bill.class.st"), "{said}");
    let info = mcp.ask(2, &modern_call(2, "image_info", "{}"));
    assert!(
        info.contains(r#""filesNotRead":["Lost/Bill.class.st"]"#),
        "{info}"
    );
    assert!(info.contains("\"diverged\":[]"), "{info}");

    // A package of an evaluation's, and a method in it: the image knows what it writes.
    let evaluated = mcp.ask(
        3,
        &modern_call(
            3,
            "evaluate",
            &format!(
                r#"{{"workspace":"{w}","source":"PackageManager apply: (PackageDefinition name: #Own requires: #(#Shapes) comment: 'O.')"}}"#
            ),
        ),
    );
    assert!(evaluated.contains("packageDefined"), "{evaluated}");
    let saved = mcp.ask(
        4,
        &modern_call(
            4,
            "save_method",
            &format!(
                r#"{{"workspace":"{w}","class":"Square","side":"instance","source":"own\n\t^ 1","category":"*Own","base":"absent"}}"#
            ),
        ),
    );
    assert!(saved.contains("Own/Square.extension.st"), "{saved}");
    let info = mcp.ask(5, &modern_call(5, "image_info", "{}"));
    assert!(info.contains("\"diverged\":[]"), "{info}");

    let defined = mcp.ask(
        6,
        &modern_call(
            6,
            "define_package",
            &format!(
                r#"{{"workspace":"{w}","name":"Lost","requires":["Shapes"],"comment":"L.","base":"absent"}}"#
            ),
        ),
    );
    assert!(
        defined.contains("there are files in it that the image has not got: Lost/Bill.class.st"),
        "{defined}"
    );
    let arguments = format!(r#"{{"workspace":"{w}"}}"#);
    let asked = mcp.ask(7, &call_with(7, "adopt_changes", &arguments, ASKING, ""));
    assert!(asked.contains("Bill"), "{asked}");
    assert!(!asked.contains("Own/"), "{asked}");
    let state = json_string(&asked, "requestState").unwrap_or_else(|| panic!("{asked}"));
    let yes = format!(
        r#""requestState":"{state}","inputResponses":{{"approval":{{"action":"accept","content":{{"decision":"adopt"}}}}}}"#
    );
    let adopted = mcp.ask(8, &call_with(8, "adopt_changes", &arguments, ASKING, &yes));
    assert!(adopted.contains("\"refused\":[]"), "{adopted}");
    let total = mcp.ask(
        9,
        &modern_call(
            9,
            "evaluate",
            &format!(r#"{{"workspace":"{w}","source":"Bill new total + 1"}}"#),
        ),
    );
    assert!(total.contains("42"), "{total}");
    let info = mcp.ask(10, &modern_call(10, "image_info", "{}"));
    assert!(info.contains("\"diverged\":[]"), "{info}");
    assert!(info.contains("\"filesNotRead\":[]"), "{info}");
    mcp.close();
    let (status, _, errors) = mcp.exit_within(Duration::from_secs(30));
    assert!(status.success(), "{errors}");
}

/// Nothing of a class that has files in two folders comes in, and the question says so before anybody has
/// said yes (ADR-035 K.8): not the methods of the second file, nor the class's extensions, nor a new class
/// that came twice. Once one of the two is deleted the image gets to be as the other one says. And where a
/// class's file is gone and a file that extends it is left, which no build takes, the question and the reply
/// name that one.
#[test]
fn of_a_class_in_two_folders_nothing_comes_in() {
    let Some(project) = shapes("two-folders") else {
        return;
    };
    let src = project.join("src");
    std::fs::create_dir(src.join("More")).unwrap();
    std::fs::write(
        src.join("More/package.st"),
        "Package {\n\t#name : #More,\n\t#requires : [ #'Kernel-Objects', #Shapes ]\n}\n",
    )
    .unwrap();
    let class = |name: &str, methods: &str| {
        format!("Class {{\n\t#name : #{name},\n\t#superclass : #IdentityObject\n}}\n{methods}")
    };
    let method = |name: &str, selector: &str, value: u32| {
        format!("\n{{ #category : #probe }}\n{name} >> {selector} [\n\t^ {value}\n]\n")
    };
    let write = |path: &str, text: &str| std::fs::write(src.join(path), text).unwrap();
    write(
        "Shapes/Pair.class.st",
        &class("Pair", &method("Pair", "a", 1)),
    );
    write("Shapes/Lone.class.st", &class("Lone", ""));
    let extension =
        "Extension { #name : #NAME }\n\n{ #category : #'*More' }\nNAME >> far [\n\t^ 1\n]\n";
    write("More/Lone.extension.st", &extension.replace("NAME", "Lone"));
    let kernel = repo_root().join("corpus");
    let start = || {
        Mcp::start(&[
            "--project",
            project.to_str().unwrap(),
            "--kernel",
            kernel.to_str().unwrap(),
        ])
    };
    let finish = |mut mcp: Mcp| {
        mcp.close();
        let (status, _, errors) = mcp.exit_within(Duration::from_secs(30));
        assert!(status.success(), "{errors}");
    };
    let export = |mcp: &mut Mcp, id: u32| {
        ["Shapes", "More"].map(|package| {
            exported(&mcp.ask(
                id,
                &modern_call(id, "export_tonel", &format!(r#"{{"package":"{package}"}}"#)),
            ))
        })
    };
    let adopt = |mcp: &mut Mcp, w: &str, id: u32| {
        let arguments = format!(r#"{{"workspace":"{w}"}}"#);
        let asked = mcp.ask(id, &call_with(id, "adopt_changes", &arguments, ASKING, ""));
        let state = json_string(&asked, "requestState").unwrap_or_else(|| panic!("{asked}"));
        let yes = format!(
            r#""requestState":"{state}","inputResponses":{{"approval":{{"action":"accept","content":{{"decision":"adopt"}}}}}}"#
        );
        let adopted = mcp.ask(
            id + 1,
            &call_with(id + 1, "adopt_changes", &arguments, ASKING, &yes),
        );
        (asked, adopted)
    };
    let mut mcp = start();
    let w = handle_of(&mcp.ask(1, &modern_call(1, "open_workspace", r#"{"name":"two"}"#)));
    let copy = class("Pair", &(method("Pair", "a", 2) + &method("Pair", "b", 2)));
    write("More/Pair.class.st", &copy);
    write("More/Pair.extension.st", &extension.replace("NAME", "Pair"));
    write(
        "More/Twice.class.st",
        &class("Twice", &method("Twice", "a", 1)),
    );
    write(
        "Shapes/Twice.class.st",
        &class("Twice", &method("Twice", "a", 2)),
    );
    write("Shapes/Other.class.st", &class("Other", ""));
    let (asked, adopted) = adopt(&mut mcp, &w, 2);
    for name in ["Pair", "Twice"] {
        let words = format!(
            "More/{name}.class.st and Shapes/{name}.class.st have the class {name}, and no build takes it from two files"
        );
        assert!(asked.contains(&words), "{asked}");
        assert!(adopted.contains(&words), "{adopted}");
    }
    let value = mcp.ask(
        4,
        &modern_call(
            4,
            "evaluate",
            &format!(
                r#"{{"workspace":"{w}","source":"{{ Pair new a. Pair selectors size. Pair package. Smalltalk includesKey: #Twice. Smalltalk includesKey: #Other }}"}}"#
            ),
        ),
    );
    assert!(value.contains("#(1 1 #Shapes false true)"), "{value}");

    // One of each pair deleted: the older Pair, and the newer Twice.
    std::fs::remove_file(src.join("Shapes/Pair.class.st")).unwrap();
    std::fs::remove_file(src.join("More/Twice.class.st")).unwrap();
    let (_, adopted) = adopt(&mut mcp, &w, 5);
    assert!(adopted.contains("\"refused\":[]"), "{adopted}");
    assert!(adopted.contains("\"remaining\":[]"), "{adopted}");

    // Lone's file goes, and its extension is left.
    std::fs::remove_file(src.join("Shapes/Lone.class.st")).unwrap();
    let (asked, adopted) = adopt(&mut mcp, &w, 7);
    let words = "More/Lone.extension.st extends Lone, whose file is gone";
    assert!(asked.contains(words), "{asked}");
    assert!(adopted.contains(words), "{adopted}");
    std::fs::remove_file(src.join("More/Lone.extension.st")).unwrap();
    let info = mcp.ask(9, &modern_call(9, "image_info", "{}"));
    assert!(info.contains("\"diverged\":[]"), "{info}");
    let live = export(&mut mcp, 10);
    finish(mcp);
    let mut mcp = start();
    assert_eq!(live, export(&mut mcp, 1), "as a build has it");
    finish(mcp);
}

/// ADR-035 J.7: a host that can't compare the project's files with the last snapshot, here since it may
/// not read their directory. The files count as changed, so that a save is refused before any effect
/// and says why; a read is answered with the same; and once the directory can be read a save goes
/// through. They counted as matching.
#[cfg(unix)]
#[test]
fn files_that_the_host_cannot_compare_count_as_changed() {
    use std::os::unix::fs::PermissionsExt;
    let Some(project) = shapes("uncompared") else {
        return;
    };
    let kernel = repo_root().join("corpus");
    let mut mcp = Mcp::start(&[
        "--project",
        project.to_str().unwrap(),
        "--kernel",
        kernel.to_str().unwrap(),
    ]);
    let w = handle_of(&mcp.ask(1, &modern_call(1, "open_workspace", r#"{"name":"blind"}"#)));
    let square = r#""class":"Square","side":"instance""#;
    let read = |id: u32| {
        modern_call(
            id,
            "method_source",
            &format!(r#"{{"workspace":"{w}",{square},"selector":"area"}}"#),
        )
    };
    let base = base_of(&mcp.ask(2, &read(2)));
    let save = |id: u32| {
        modern_call(
            id,
            "save_method",
            &format!(r#"{{"workspace":"{w}",{square},"source":"area ^ 0","base":"{base}"}}"#),
        )
    };
    let src = project.join("src");
    let allow = |mode| std::fs::set_permissions(&src, std::fs::Permissions::from_mode(mode));
    allow(0o000).unwrap();
    if std::fs::read_dir(&src).is_ok() {
        // Whoever may read everything sees nothing here.
        allow(0o755).unwrap();
        return;
    }
    let refused = mcp.ask(3, &save(3));
    let answered = mcp.ask(4, &read(4));
    allow(0o755).unwrap();
    let unknown = "Whether the project's files still match the image is not known";
    assert!(refused.contains("\"tag\":\"filesChanged\""), "{refused}");
    assert!(refused.contains(unknown), "{refused}");
    assert!(answered.contains("\"isError\":false"), "{answered}");
    assert!(answered.contains(unknown), "{answered}");
    let saved = mcp.ask(5, &save(5));
    assert!(saved.contains("\"isError\":false"), "{saved}");
    assert!(!saved.contains("is not known"), "{saved}");
    mcp.close();
    let (status, lines, errors) = mcp.exit_within(Duration::from_secs(30));
    assert!(status.success(), "{errors}");
    assert!(
        errors.contains("no answer from the host, which compares the files"),
        "{errors}"
    );
    assert_only_messages(&lines);
}

/// ADR-035 K.2, K.4, K.8, many files over real files and pipes, with the sources writer an actor: 40
/// edited files are one notice, which holds the next step of each workspace that read the package once;
/// adopt_changes isn't held by it, and one yes takes all of them in, though a poll compares sixteen.
/// The writer's answer could not cross to the endpoint, whose own tests asked it in one process: no
/// workspace was told anything.
#[test]
fn many_files_changed_at_once_are_one_notice_and_come_in_on_one_yes() {
    const FILES: usize = 40;
    let Some(project) = shapes("many-files") else {
        return;
    };
    let write = |answer: usize| {
        for k in 1..=FILES {
            let text = format!(
                "Class {{\n\t#name : #ManyShape{k},\n\t#superclass : #IdentityObject,\n\t#category : 'Shapes'\n}}\n\n\
                 {{ #category : #probe }}\nManyShape{k} >> answer [\n\t^ {answer}\n]\n"
            );
            std::fs::write(
                project.join(format!("src/Shapes/ManyShape{k}.class.st")),
                text,
            )
            .unwrap();
        }
    };
    write(1);
    let kernel = repo_root().join("corpus");
    let mut mcp = Mcp::start(&[
        "--project",
        project.to_str().unwrap(),
        "--kernel",
        kernel.to_str().unwrap(),
    ]);
    let open = |mcp: &mut Mcp, id: u32, name: &str| {
        let w = handle_of(&mcp.ask(
            id,
            &modern_call(id, "open_workspace", &format!(r#"{{"name":"{name}"}}"#)),
        ));
        let watched = format!(r#"{{"workspace":"{w}","items":[{{"package":"Shapes"}}]}}"#);
        let watching = mcp.ask(id + 1, &modern_call(id + 1, "watch", &watched));
        assert!(watching.contains("\"isError\":false"), "{watching}");
        w
    };
    let first = open(&mut mcp, 1, "first");
    let second = open(&mut mcp, 3, "second");
    let sum = format!(
        "(1 to: {FILES}) inject: 0 into: [ :sum :k | sum + (Smalltalk at: ('ManyShape', k printString) asSymbol) new answer ]"
    );
    let evaluate = |id: u32, w: &str| {
        modern_call(
            id,
            "evaluate",
            &format!(r#"{{"workspace":"{w}","source":"{sum}"}}"#),
        )
    };
    write(2);
    for (k, w) in [&first, &second].into_iter().enumerate() {
        let id = 5 + 2 * k as u32;
        let held = mcp.ask(id, &evaluate(id, w));
        assert!(held.contains("\"tag\":\"dependenciesChanged\""), "{held}");
        assert!(held.contains("\"kind\":\"disk\""), "{held}");
        assert!(held.contains(&format!("\"files\":{FILES}")), "{held}");
        assert!(!held.contains("methodOnDisk"), "{held}");
        let done = mcp.ask(id + 1, &evaluate(id + 1, w));
        assert!(done.contains("\"isError\":false"), "{done}");
        assert!(done.contains(&format!("{FILES}")), "{done}");
    }
    write(3);
    let arguments = format!(r#"{{"workspace":"{first}"}}"#);
    let asked = mcp.ask(9, &call_with(9, "adopt_changes", &arguments, ASKING, ""));
    assert!(
        asked.contains("\"resultType\":\"input_required\""),
        "{asked}"
    );
    let state = json_string(&asked, "requestState").expect("a requestState");
    let yes = format!(
        r#""requestState":"{state}","inputResponses":{{"approval":{{"action":"accept","content":{{"decision":"adopt"}}}}}}"#
    );
    let adopted = mcp.ask(
        10,
        &call_with(10, "adopt_changes", &arguments, ASKING, &yes),
    );
    assert_eq!(
        adopted.matches("\"state\":\"adopted\"").count(),
        FILES,
        "{adopted}"
    );
    assert!(adopted.contains("\"remaining\":[]"), "{adopted}");
    let held = mcp.ask(11, &evaluate(11, &second));
    assert!(held.contains("\"tag\":\"dependenciesChanged\""), "{held}");
    assert!(held.contains("\"kind\":\"takenIn\""), "{held}");
    let done = mcp.ask(12, &evaluate(12, &second));
    assert!(done.contains(&format!("{}", 3 * FILES)), "{done}");
    mcp.close();
    let (status, lines, errors) = mcp.exit_within(Duration::from_secs(30));
    assert!(status.success(), "{errors}");
    assert_only_messages(&lines);
}

/// ADR-035 K.7, K.8 over real files and pipes (the administrator's decision D140, K7 (a); slice
/// WS-MV5): a method a workspace read and then edited on disk is polled before the next call and
/// heads its reply as a notice (changed on disk); a save of its class is refused before any effect
/// (`conflict`) and so is a write through an evaluation (the host's compare), the file keeping the
/// hand edit; `image_info` lists the file under `diverged`; `adopt_changes` asks the user, `keep`
/// takes nothing in, `adopt` takes the disk's version — the image answering it, nothing listed —;
/// a later save over the disk's version asks the user, as over any other writer's, and is written.
#[test]
fn a_file_changed_on_disk_is_noticed_refuses_writes_and_is_adopted_only_on_the_users_yes() {
    let Some(project) = shapes("disk") else {
        return;
    };
    let kernel = repo_root().join("corpus");
    let mut mcp = Mcp::start(&[
        "--project",
        project.to_str().unwrap(),
        "--kernel",
        kernel.to_str().unwrap(),
    ]);
    let w = handle_of(&mcp.ask(1, &modern_call(1, "open_workspace", r#"{"name":"disk"}"#)));
    let square = r#""class":"Square","side":"instance""#;
    let method_source = |id: u32| {
        modern_call(
            id,
            "method_source",
            &format!(r#"{{"workspace":"{w}",{square},"selector":"area"}}"#),
        )
    };
    let base = base_of(&mcp.ask(2, &method_source(2)));
    let file = project.join("src/Shapes/Square.class.st");
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(text.contains("^ side * side\n"), "{text}");
    std::fs::write(
        &file,
        text.replace("^ side * side\n", "^ side * side * 1\n"),
    )
    .unwrap();
    // The next call polls the files: the change on disk heads its reply.
    let noticed = mcp.ask(
        3,
        &modern_call(3, "list_packages", &format!(r#"{{"workspace":"{w}"}}"#)),
    );
    assert!(noticed.contains("methodOnDisk"), "{noticed}");
    assert!(noticed.contains("side * side * 1"), "{noticed}");
    // A save of Square is refused before any effect — under the change journal by J.7's check,
    // which names adopt_changes for a file no unit holds —; so is a write through an evaluation.
    let refused = mcp.ask(
        4,
        &modern_call(
            4,
            "save_method",
            &format!(r#"{{"workspace":"{w}",{square},"source":"area ^ 0","base":"{base}"}}"#),
        ),
    );
    assert!(refused.contains("\"tag\":\"filesChanged\""), "{refused}");
    assert!(refused.contains("adopt_changes"), "{refused}");
    let root = project.join("src").canonicalize().unwrap();
    let evaluated = mcp.ask(
        5,
        &modern_call(
            5,
            "evaluate",
            &format!(
                r#"{{"workspace":"{w}","source":"[ SystemFile write: '{}/Shapes/Square.class.st' contents: 'x'. #written ] on: Error do: [ :e | e messageText ]"}}"#,
                // A Windows path's backslashes, escaped for the JSON string (slice WS-MC4).
                root.display().to_string().replace('\\', "\\\\")
            ),
        ),
    );
    // The host's compare refuses the write (its reason is the poll's, `crate::sources`' tests).
    assert!(evaluated.contains("cannot write the file"), "{evaluated}");
    assert!(
        std::fs::read_to_string(&file)
            .unwrap()
            .contains("side * side * 1")
    );
    let info = mcp.ask(6, &modern_call(6, "image_info", "{}"));
    assert!(info.contains("\"diverged\":[{"), "{info}");
    assert!(info.contains("Square >> area"), "{info}");
    // adopt_changes asks the user: keep takes nothing in, adopt takes the disk's version.
    let arguments = format!(r#"{{"workspace":"{w}"}}"#);
    let answer = |state: &str, decision: &str| {
        format!(
            r#""requestState":"{state}","inputResponses":{{"approval":{{"action":"accept","content":{{"decision":"{decision}"}}}}}}"#
        )
    };
    let asked = mcp.ask(7, &call_with(7, "adopt_changes", &arguments, ASKING, ""));
    assert!(
        asked.contains("\"resultType\":\"input_required\""),
        "{asked}"
    );
    assert!(asked.contains("Square >> area"), "{asked}");
    let state = json_string(&asked, "requestState").expect("a requestState");
    let kept = mcp.ask(
        8,
        &call_with(
            8,
            "adopt_changes",
            &arguments,
            ASKING,
            &answer(&state, "keep"),
        ),
    );
    assert!(kept.contains("declined"), "{kept}");
    let unchanged = mcp.ask(9, &method_source(9));
    assert!(!unchanged.contains("side * side * 1"), "{unchanged}");
    let asked = mcp.ask(10, &call_with(10, "adopt_changes", &arguments, ASKING, ""));
    let state = json_string(&asked, "requestState").expect("a requestState");
    let adopted = mcp.ask(
        11,
        &call_with(
            11,
            "adopt_changes",
            &arguments,
            ASKING,
            &answer(&state, "adopt"),
        ),
    );
    assert!(adopted.contains("\"state\":\"adopted\""), "{adopted}");
    // The reply says how the files stand after it, and not before.
    assert!(!adopted.contains("no longer match"), "{adopted}");
    assert!(!adopted.contains("filesChanged"), "{adopted}");
    let reread = mcp.ask(12, &method_source(12));
    assert!(reread.contains("side * side * 1"), "{reread}");
    let info = mcp.ask(13, &modern_call(13, "image_info", "{}"));
    assert!(info.contains("\"diverged\":[]"), "{info}");
    // A save over the disk's version asks the user, then is written.
    let save = format!(
        r#"{{"workspace":"{w}",{square},"source":"area\n\t^ side * side","base":"{}"}}"#,
        base_of(&reread)
    );
    let asked = mcp.ask(14, &call_with(14, "save_method", &save, ASKING, ""));
    assert!(
        asked.contains("\"resultType\":\"input_required\""),
        "{asked}"
    );
    let state = json_string(&asked, "requestState").expect("a requestState");
    let saved = mcp.ask(
        15,
        &call_with(15, "save_method", &save, ASKING, &answer(&state, "replace")),
    );
    assert!(saved.contains("\"isError\":false"), "{saved}");
    let written = std::fs::read_to_string(&file).unwrap();
    assert!(
        written.contains("^ side * side\n") && !written.contains("* 1"),
        "{written}"
    );
    mcp.close();
    let (status, _, errors) = mcp.exit_within(Duration::from_secs(20));
    assert!(status.success(), "{errors}");
}

/// How long a take-over may take (ADR-035 K.7; slice WS-MV10): the reader's try of the marker
/// every two seconds, then its image's look at the floor — every two seconds, and before a call
/// —, in a debug build under a test run's load.
const TAKE_OVER: Duration = Duration::from_secs(60);

impl Mcp {
    /// `image_info` asked, ids from `id` on, until its reply holds every one of `needles` within
    /// [`TAKE_OVER`]: that reply and the next free id.
    fn info_until(&mut self, mut id: u32, needles: &[&str]) -> (String, u32) {
        let deadline = Instant::now() + TAKE_OVER;
        loop {
            let info = self.ask(id, &modern_call(id, "image_info", "{}"));
            id += 1;
            if needles.iter().all(|needle| info.contains(needle)) {
                return (info, id);
            }
            assert!(
                Instant::now() < deadline,
                "image_info never held {needles:?}: {info}\nstandard error:\n{}",
                self.stderr.lock().unwrap()
            );
            std::thread::sleep(Duration::from_millis(250));
        }
    }
}

/// What one call costs in walks over all source files, counted and not timed: one, for the poll for changes on
/// disk and the comparison with the unit together, whatever the call does. With 20,000 files each walk is the
/// greater part of a call.
#[test]
fn a_call_goes_over_the_source_files_once() {
    let Some(project) = shapes("walks") else {
        return;
    };
    let kernel = repo_root().join("corpus");
    let mut mcp = Mcp::start(&[
        "--project",
        project.to_str().unwrap(),
        "--kernel",
        kernel.to_str().unwrap(),
    ]);
    let w = handle_of(&mcp.ask(1, &modern_call(1, "open_workspace", r#"{"name":"walks"}"#)));
    // The number of a walk that the evaluation makes itself: the process counts them.
    let count = format!(
        r#"{{"workspace":"{w}","source":"'walk ', ((Json parse: (SystemSources diverged: nil texts: false)) at: 'walk') printString, '.'"}}"#
    );
    let mut id = 1;
    let mut call = |tool: &str, arguments: &str| {
        id += 1;
        let reply = mcp.ask(id, &modern_call(id, tool, arguments));
        assert!(!reply.contains("\"isError\":true"), "{reply}");
        reply
    };
    let number_in = |reply: &str| -> u64 {
        let (_, rest) = reply
            .split_once("walk ")
            .unwrap_or_else(|| panic!("{reply}"));
        rest.split_once('.').unwrap().0.parse().unwrap()
    };
    let numbers = [(); 2].map(|()| number_in(&call("evaluate", &count)));
    // An evaluation's own walk is the second of each pair.
    assert_eq!(numbers[1] - numbers[0], 2);
    let source =
        format!(r#"{{"workspace":"{w}","class":"Square","side":"instance","selector":"area"}}"#);
    let save = format!(
        r#"{{"workspace":"{w}","class":"Square","side":"instance","source":"walkProbe ^ 1","category":"probes","base":"absent"}}"#
    );
    for (tool, arguments) in [("method_source", &source), ("save_method", &save)] {
        let before = number_in(&call("evaluate", &count));
        call(tool, arguments);
        let after = number_in(&call("evaluate", &count));
        assert_eq!(after - before, 3, "{tool}");
    }
}

/// A `save_method` of `source` on `class`'s instance side in the workspace `handle`, a new
/// method (`base` absent).
fn save_on(id: u32, handle: &str, class: &str, source: &str, category: &str) -> String {
    modern_call(
        id,
        "save_method",
        &format!(
            r#"{{"workspace":"{handle}","class":"{class}","side":"instance","source":"{source}","category":"{category}","base":"absent"}}"#
        ),
    )
}

/// ADR-035 K.7, K6 (b) (slice WS-MV5; since slice WS-MV10 the take-over): a second `manytalk mcp
/// --project` serves the project read-only — `readOnly` in `image_info` and in a save's refusal,
/// an evaluation running, the writer's write seen as `diverged` —; the writer killed, the reader
/// takes writing over — its reply says so once, naming the files the writer before changed: a
/// class's, which it refuses to write over until taken in, and its `package.st`, which it takes in
/// on the user's yes through `adopt_changes` (slice WS-K45) —; its other writes are written and
/// its new journal records them, the killed writer's session kept as the previous one, not
/// recovered —; a third start reads only, naming the new writer; the reader's own image goes with
/// its stop.
#[test]
fn a_reader_takes_writing_over_when_the_writer_is_killed_and_a_third_start_reads() {
    let Some(project) = shapes("two") else {
        return;
    };
    let kernel = repo_root().join("corpus");
    let args = [
        "--project",
        project.to_str().unwrap(),
        "--kernel",
        kernel.to_str().unwrap(),
    ];
    let mut writer = Mcp::start(&args);
    let w = handle_of(&writer.ask(1, &modern_call(1, "open_workspace", "{}")));
    // The package's base, for its redefinition below: `list_packages` takes about 20 s in a debug
    // build, so it is asked now and answered while the reader starts (the review's nit).
    writer.send(&modern_call(3, "list_packages", "{}"));
    let mut reader = Mcp::start(&args);
    let info = reader.ask(1, &modern_call(1, "image_info", "{}"));
    assert!(
        info.contains(&format!("\"readOnly\":\"process {}", writer.pid())),
        "{info}"
    );
    assert!(info.contains("manytalk mcp, over stdio"), "{info}");
    reader.stderr_until("serves it read-only");
    // The read-only image is named by the process that builds it: since the batch with WS-RJ2,
    // the supervised child (ADR-035 J.6), whose pid the parent names on standard error.
    let own = project.join(format!(
        "build/Shapes.readonly-{}.mtimage",
        reader.child_pid(1)
    ));
    assert!(
        own.is_file(),
        "the read-only process loads an image of its own"
    );
    let r = handle_of(&reader.ask(2, &modern_call(2, "open_workspace", "{}")));
    let refused = reader.ask(3, &save_on(3, &r, "Integer", "mcpReadOnly ^ 1", "*Shapes"));
    assert!(refused.contains("\"tag\":\"readOnly\""), "{refused}");
    assert!(
        refused.contains(&format!("process {}", writer.pid())),
        "{refused}"
    );
    let evaluated = reader.ask(
        4,
        &modern_call(
            4,
            "evaluate",
            &format!(r#"{{"workspace":"{r}","source":"3 + 4"}}"#),
        ),
    );
    assert!(evaluated.contains("\"printString\":\"7\""), "{evaluated}");
    // The writer redefines its package (its `package.st`, slice WS-K45) and writes a method; the
    // reader sees both writes as files changed on disk.
    let listed = writer.response(3);
    let at = listed
        .find("\"name\":\"Shapes\"")
        .expect("the package listed");
    let record = &listed[listed[..at].rfind('{').unwrap()..at + listed[at..].find('}').unwrap()];
    let redefined = writer.ask(
        4,
        &modern_call(
            4,
            "define_package",
            &format!(
                r#"{{"workspace":"{w}","name":"Shapes","base":"{}","requires":["Kernel-Objects","Kernel-Numbers","Kernel-Processes"],"comment":"Redefined by the writer before."}}"#,
                base_of(record)
            ),
        ),
    );
    assert!(redefined.contains("\"isError\":false"), "{redefined}");
    let saved = writer.ask(2, &save_on(2, &w, "Integer", "mcpWritten ^ 2", "*Shapes"));
    assert!(saved.contains("\"isError\":false"), "{saved}");
    let manifest = project.join("src/Shapes/package.st");
    let their_manifest = std::fs::read_to_string(&manifest).unwrap();
    assert!(
        their_manifest.contains("Redefined by the writer before."),
        "{their_manifest}"
    );
    let seen = reader.ask(5, &modern_call(5, "image_info", "{}"));
    assert!(seen.contains("Shapes/Integer.extension.st"), "{seen}");
    assert!(seen.contains("Shapes/package.st"), "{seen}");
    // The writer killed: the system frees its lock, and the reader takes writing over.
    let gone = writer.pid();
    writer.child.kill().unwrap();
    writer.child.wait().unwrap();
    let (info, mut id) = reader.info_until(6, &["\"readOnly\":null"]);
    assert!(
        info.contains(&format!("\"tookOverFrom\":\"process {gone}")),
        "{info}"
    );
    // The first reply after the take-over says so: the writer before's file, not taken in.
    assert!(
        info.contains("This process writes the project now"),
        "{info}"
    );
    assert!(
        info.contains("\"diverged\":[\"Shapes/Integer.extension.st\",\"Shapes/package.st\"]"),
        "{info}"
    );
    assert!(info.contains("adopt_changes"), "{info}");
    let errors = reader.stderr_until("took writing the project over");
    assert!(errors.contains(&format!("process {gone}")), "{errors}");
    assert!(errors.contains("not recovered"), "{errors}");
    // A write over the file the writer before changed is refused, the file left as it wrote it.
    let extension = project.join("src/Shapes/Integer.extension.st");
    let theirs = std::fs::read_to_string(&extension).unwrap();
    assert!(theirs.contains("mcpWritten"), "{theirs}");
    let guarded = reader.ask(id, &save_on(id, &r, "Integer", "mcpMine ^ 3", "*Shapes"));
    id += 1;
    assert!(guarded.contains("\"isError\":true"), "{guarded}");
    assert_eq!(std::fs::read_to_string(&extension).unwrap(), theirs);
    // The writer's package record is taken in on the user's yes (`adopt_changes`, WS-K45's path),
    // the file left as the writer wrote it.
    let arguments = format!(r#"{{"workspace":"{r}","paths":["Shapes/package.st"]}}"#);
    let asked = reader.ask(id, &call_with(id, "adopt_changes", &arguments, ASKING, ""));
    id += 1;
    assert!(
        asked.contains("\"resultType\":\"input_required\""),
        "{asked}"
    );
    let state = json_string(&asked, "requestState").expect("a requestState");
    let adopted = reader.ask(
        id,
        &call_with(
            id,
            "adopt_changes",
            &arguments,
            ASKING,
            &format!(
                r#""requestState":"{state}","inputResponses":{{"approval":{{"action":"accept","content":{{"decision":"adopt"}}}}}}"#
            ),
        ),
    );
    id += 1;
    assert!(adopted.contains("\"state\":\"adopted\""), "{adopted}");
    let comment = reader.ask(
        id,
        &modern_call(
            id,
            "evaluate",
            &format!(
                r#"{{"workspace":"{r}","source":"(PackageManager packageNamed: #Shapes) comment"}}"#
            ),
        ),
    );
    id += 1;
    assert!(
        comment.contains("Redefined by the writer before."),
        "{comment}"
    );
    assert_eq!(std::fs::read_to_string(&manifest).unwrap(), their_manifest);
    // Its other writes are written, and its journal records them.
    let written = reader.ask(id, &save_on(id, &r, "Square", "mcpTaken ^ 4", "accessing"));
    id += 1;
    assert!(written.contains("\"isError\":false"), "{written}");
    assert!(
        std::fs::read_to_string(project.join("src/Shapes/Square.class.st"))
            .unwrap()
            .contains("mcpTaken"),
        "the reader writes the project now"
    );
    let info = reader.ask(id, &modern_call(id, "image_info", "{}"));
    assert!(info.contains("\"recording\":true"), "{info}");
    let journal = std::fs::read_to_string(project.join("build/journal/journal.jsonl")).unwrap();
    assert!(journal.contains("mcpTaken"), "{journal}");
    assert!(journal.contains("\"kind\":\"unitClosed\""), "{journal}");
    let before =
        std::fs::read_to_string(project.join("build/journal/previous/1/journal.jsonl")).unwrap();
    assert!(before.contains("mcpWritten"), "{before}");
    // A third start reads only, naming the new writer.
    let mut third = Mcp::start(&args);
    let info = third.ask(1, &modern_call(1, "image_info", "{}"));
    assert!(
        info.contains(&format!("\"readOnly\":\"process {}", reader.pid())),
        "{info}"
    );
    let t = handle_of(&third.ask(2, &modern_call(2, "open_workspace", "{}")));
    let still = third.ask(3, &save_on(3, &t, "Square", "mcpThird ^ 5", "accessing"));
    assert!(still.contains("\"tag\":\"readOnly\""), "{still}");
    assert!(
        still.contains(&format!("process {}", reader.pid())),
        "{still}"
    );
    third.close();
    let (status, _, errors) = third.exit_within(Duration::from_secs(30));
    assert!(status.success(), "{errors}");
    reader.close();
    let (status, _, errors) = reader.exit_within(Duration::from_secs(30));
    assert!(status.success(), "{errors}");
    assert!(!own.exists(), "the read-only image goes with its stop");
}

/// ADR-035 K.7 (slice WS-MV10): the writer stops cleanly with two readers on the project; they
/// race for the marker and exactly one takes writing over — it writes, its journal begins a new
/// session after the writer's, which ended with its stop —, the other stays read-only, naming the
/// winner in `image_info` and in a save's refusal. Since the slice's review (its 1) the winner's
/// line of a change through a workspace a Claude Code session opened before the take-over names
/// that session, and after a restart the same session replaces that code unasked.
#[test]
fn two_readers_race_when_the_writer_stops_and_one_takes_writing_over() {
    const SESSION: &str = "8d6e3a52-9c41-4f7e-b2a0-5e1d3c7f9a10";
    let Some(project) = shapes("race") else {
        return;
    };
    let kernel = repo_root().join("corpus");
    let args = [
        "--project",
        project.to_str().unwrap(),
        "--kernel",
        kernel.to_str().unwrap(),
    ];
    let mut writer = Mcp::start(&args);
    let w = handle_of(&writer.ask(1, &modern_call(1, "open_workspace", "{}")));
    let saved = writer.ask(2, &save_on(2, &w, "Square", "mcpBefore ^ 1", "accessing"));
    assert!(saved.contains("\"isError\":false"), "{saved}");
    let mut readers = [Mcp::start(&args), Mcp::start(&args)];
    let mut handles = Vec::new();
    for reader in &mut readers {
        let info = reader.ask(1, &modern_call(1, "image_info", "{}"));
        assert!(
            info.contains(&format!("\"readOnly\":\"process {}", writer.pid())),
            "{info}"
        );
        // The review's 1: a workspace a Claude Code session opens while its process reads only.
        let opened = reader.ask(
            11,
            &modern_call(
                11,
                "open_workspace",
                &format!(r#"{{"client":"{SESSION}"}}"#),
            ),
        );
        handles.push(handle_of(&opened));
    }
    let gone = writer.pid();
    writer.close();
    let (status, _, errors) = writer.exit_within(Duration::from_secs(30));
    assert!(status.success(), "{errors}");
    // Asked in turn until one of them writes.
    let deadline = Instant::now() + TAKE_OVER;
    let mut id = 2;
    let won = 'race: loop {
        for (n, reader) in readers.iter_mut().enumerate() {
            let info = reader.ask(id, &modern_call(id, "image_info", "{}"));
            if info.contains("\"readOnly\":null") {
                assert!(
                    info.contains(&format!("\"tookOverFrom\":\"process {gone}")),
                    "{info}"
                );
                break 'race n;
            }
        }
        id += 1;
        assert!(
            Instant::now() < deadline,
            "neither reader took writing over"
        );
        std::thread::sleep(Duration::from_millis(250));
    };
    id += 1;
    let v = handles[won].clone();
    let [first, second] = &mut readers;
    let (winner, loser) = if won == 0 {
        (first, second)
    } else {
        (second, first)
    };
    let named = format!("\"readOnly\":\"process {}", winner.pid());
    let (_, next) = loser.info_until(id, &[&named, "over stdio"]);
    let l = handle_of(&loser.ask(next, &modern_call(next, "open_workspace", "{}")));
    let refused = loser.ask(
        next + 1,
        &save_on(next + 1, &l, "Square", "mcpLost ^ 2", "accessing"),
    );
    assert!(refused.contains("\"tag\":\"readOnly\""), "{refused}");
    assert!(
        refused.contains(&format!("process {}", winner.pid())),
        "{refused}"
    );
    let written = winner.ask(
        next + 1,
        &save_on(next + 1, &v, "Square", "mcpWon ^ 3", "accessing"),
    );
    assert!(written.contains("\"isError\":false"), "{written}");
    let square = std::fs::read_to_string(project.join("src/Shapes/Square.class.st")).unwrap();
    assert!(
        square.contains("mcpWon") && !square.contains("mcpLost"),
        "{square}"
    );
    let journal = std::fs::read_to_string(project.join("build/journal/journal.jsonl")).unwrap();
    // The review's 1: the line of a change through a workspace opened before the take-over names
    // its Claude Code session.
    let line = journal
        .lines()
        .find(|line| line.contains("mcpWon") && line.contains("\"codeChange\""))
        .unwrap_or_else(|| panic!("no line of the change: {journal}"));
    assert!(
        line.contains(&format!("\"client\":\"{SESSION}\"")),
        "{line}"
    );
    let before =
        std::fs::read_to_string(project.join("build/journal/previous/1/journal.jsonl")).unwrap();
    assert!(
        before.contains("mcpBefore") && before.contains("\"kind\":\"stop\""),
        "{before}"
    );
    winner.stderr_until("took writing the project over");
    // Both stopped, the loser first, so that it takes nothing over; the next start writes.
    let [first, second] = readers;
    let (winner, loser) = if won == 0 {
        (first, second)
    } else {
        (second, first)
    };
    for mut reader in [loser, winner] {
        reader.close();
        let (status, _, errors) = reader.exit_within(Duration::from_secs(30));
        assert!(status.success(), "{errors}");
    }
    // The review's 1: after the restart the same session's new workspace replaces that code unasked
    // — the record of latest writers names the session —, and a workspace of no session is
    // asked (this client declares no elicitation: `approvalUnavailable`).
    let mut next = Mcp::start(&args);
    let resave = |mcp: &mut Mcp, id: u32, handle: &str, source: &str| {
        let read = mcp.ask(
            id,
            &modern_call(
                id,
                "method_source",
                &format!(
                    r#"{{"workspace":"{handle}","class":"Square","side":"instance","selector":"mcpWon"}}"#
                ),
            ),
        );
        let base = base_of(&read);
        mcp.ask(
            id + 1,
            &modern_call(
                id + 1,
                "save_method",
                &format!(
                    r#"{{"workspace":"{handle}","class":"Square","side":"instance","source":"{source}","category":"accessing","base":"{base}"}}"#
                ),
            ),
        )
    };
    let same = handle_of(&next.ask(
        1,
        &modern_call(1, "open_workspace", &format!(r#"{{"client":"{SESSION}"}}"#)),
    ));
    let own = resave(&mut next, 2, &same, "mcpWon ^ 4");
    assert!(own.contains("\"isError\":false"), "{own}");
    let plain = handle_of(&next.ask(4, &modern_call(4, "open_workspace", "{}")));
    let asked = resave(&mut next, 5, &plain, "mcpWon ^ 5");
    assert!(asked.contains("approvalUnavailable"), "{asked}");
    next.close();
    let (status, _, errors) = next.exit_within(Duration::from_secs(30));
    assert!(status.success(), "{errors}");
}

/// The test names `manytalk test --project` ran (its lines `Package.Class>>selector ... …` whose
/// name starts with `prefix`), sorted.
fn tests_run(out: &str, prefix: &str) -> Vec<String> {
    let mut names: Vec<String> = out
        .lines()
        .filter_map(|line| line.split_once(" ... ").map(|(name, _)| name.to_string()))
        .filter(|name| name.starts_with(prefix))
        .collect();
    names.sort();
    names
}

/// Slice WS-K64 (TESSERA's finding of 2026-12-04): `manytalk test` and the MCP tool `run_tests`
/// select the same tests, each honouring a class-side override of `isAbstract`, `testSelectors`
/// or `selectors` (ADR-035 E.3). Over a project of nine test classes — an abstract one with a
/// test method; a concrete subclass with one of its own; a subclass of that which narrows itself
/// to its own test, and its subclass, which inherits the narrowing; a class whose `testSelectors`
/// answers an `OrderedCollection` holding one selector twice; a class whose `selectors` leaves out
/// its `testSlow*` methods; a class whose `isAbstract` shows on the Transcript that it was asked;
/// and a class and its subclass that override nothing, whose defaults `manytalk test` reads from
/// the class table, the inherited test among them —, both run the same ten tests, each once.
/// A class whose `testSelectors` signals, and one whose `isAbstract` answers `nil`, are then
/// `manytalk test`'s erroneous entries, named after the selector, while the other tests run; a
/// `--filter` that no test of theirs could pass asks neither, nor the Transcript's class, and a
/// `--filter` naming a test of the signalling class, or its error entry by the printed name, keeps
/// that entry.
#[test]
fn both_runners_select_the_same_tests_honouring_the_class_side_overrides() {
    let kernel = repo_root().join("corpus");
    if !kernel.is_dir() {
        println!("skipped: no corpus directory");
        return;
    }
    let project = scratch("selection").join("picks");
    let class = |name: &str, superclass: &str, methods: &str| {
        format!(
            "\"A test class of the selection's probe.\"\nClass {{\n\t#name : #{name},\n\t\
             #superclass : #{superclass},\n\t#category : 'Picks-Tests'\n}}\n{methods}"
        )
    };
    let method = |side: &str, category: &str, source: &str| {
        format!("\n{{ #category : #{category} }}\n{side} [\n\t{source}\n]\n")
    };
    let pass = |side: &str| method(side, "tests", "self assert: true");
    let files = [
        (
            "project.st".to_string(),
            "Project { #name : 'Picks', #sources : 'src' }\n".to_string(),
        ),
        (
            "src/Picks-Tests/package.st".to_string(),
            "\"The selection's probe.\"\nPackage { #name : #'Picks-Tests', #requires : [ #SUnit \
             ] }\n"
                .to_string(),
        ),
        (
            "src/Picks-Tests/PicksBaseTest.class.st".to_string(),
            class(
                "PicksBaseTest",
                "TestCase",
                &(method(
                    "PicksBaseTest class >> isAbstract",
                    "testing",
                    "^ self == PicksBaseTest",
                ) + &pass("PicksBaseTest >> testShared")),
            ),
        ),
        (
            "src/Picks-Tests/PicksConcreteTest.class.st".to_string(),
            class(
                "PicksConcreteTest",
                "PicksBaseTest",
                &pass("PicksConcreteTest >> testOwn"),
            ),
        ),
        (
            "src/Picks-Tests/PicksNarrowTest.class.st".to_string(),
            class(
                "PicksNarrowTest",
                "PicksConcreteTest",
                &(method(
                    "PicksNarrowTest class >> testSelectors",
                    "accessing",
                    "^ #(#testNarrow)",
                ) + &pass("PicksNarrowTest >> testNarrow")),
            ),
        ),
        (
            "src/Picks-Tests/PicksNarrowSubTest.class.st".to_string(),
            class(
                "PicksNarrowSubTest",
                "PicksNarrowTest",
                &pass("PicksNarrowSubTest >> testSubOwn"),
            ),
        ),
        (
            "src/Picks-Tests/PicksSelectorsTest.class.st".to_string(),
            class(
                "PicksSelectorsTest",
                "TestCase",
                &(method(
                    "PicksSelectorsTest class >> selectors",
                    "accessing",
                    "^ super selectors reject: [ :each | each beginsWith: #testSlow ]",
                ) + &pass("PicksSelectorsTest >> testFast")
                    + &pass("PicksSelectorsTest >> testSlowOne")),
            ),
        ),
        (
            "src/Picks-Tests/PicksNoisyTest.class.st".to_string(),
            class(
                "PicksNoisyTest",
                "TestCase",
                &(method(
                    "PicksNoisyTest class >> isAbstract",
                    "testing",
                    "Transcript show: 'PicksNoisyTest was asked'; cr. ^ false",
                ) + &pass("PicksNoisyTest >> testNoisy")),
            ),
        ),
        (
            "src/Picks-Tests/PicksPlainTest.class.st".to_string(),
            class(
                "PicksPlainTest",
                "TestCase",
                &pass("PicksPlainTest >> testPlain"),
            ),
        ),
        (
            "src/Picks-Tests/PicksPlainSubTest.class.st".to_string(),
            class(
                "PicksPlainSubTest",
                "PicksPlainTest",
                &pass("PicksPlainSubTest >> testSub"),
            ),
        ),
        (
            "src/Picks-Tests/PicksListedTest.class.st".to_string(),
            class(
                "PicksListedTest",
                "TestCase",
                &(method(
                    "PicksListedTest class >> testSelectors",
                    "accessing",
                    "^ OrderedCollection new add: #testListed; add: #testListed; yourself",
                ) + &pass("PicksListedTest >> testListed")
                    + &pass("PicksListedTest >> testUnlisted")),
            ),
        ),
    ];
    for (path, text) in &files {
        let path = project.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    let want = [
        "Picks-Tests.PicksConcreteTest>>testOwn",
        "Picks-Tests.PicksConcreteTest>>testShared",
        "Picks-Tests.PicksListedTest>>testListed",
        "Picks-Tests.PicksNarrowSubTest>>testNarrow",
        "Picks-Tests.PicksNarrowTest>>testNarrow",
        "Picks-Tests.PicksNoisyTest>>testNoisy",
        "Picks-Tests.PicksPlainSubTest>>testPlain",
        "Picks-Tests.PicksPlainSubTest>>testSub",
        "Picks-Tests.PicksPlainTest>>testPlain",
        "Picks-Tests.PicksSelectorsTest>>testFast",
    ];
    let (p, k) = (project.to_str().unwrap(), kernel.to_str().unwrap());
    let test = |args: &[&str]| {
        let output = manytalk()
            .args(["test", "--project", p, "--kernel", k])
            .args(args)
            .output()
            .expect("the manytalk binary runs");
        let out = String::from_utf8_lossy(&output.stdout).into_owned();
        let err = String::from_utf8_lossy(&output.stderr).into_owned();
        (output.status.code(), out, err)
    };
    let asked = "PicksNoisyTest was asked";
    let (status, out, err) = test(&[]);
    assert_eq!(status, Some(0), "{out}{err}");
    assert_eq!(
        tests_run(&out, "Picks-Tests."),
        want,
        "manytalk test: {out}"
    );
    assert!(format!("{out}{err}").contains(asked), "{out}{err}");
    // The MCP tool, its default selection: the application's packages.
    let mut mcp = Mcp::start(&["--project", p, "--kernel", k]);
    let workspace = handle_of(&mcp.ask(1, &modern_call(1, "open_workspace", "{}")));
    let reply = mcp.ask(
        2,
        &modern_call(2, "run_tests", &format!(r#"{{"workspace":"{workspace}"}}"#)),
    );
    let mut listed: Vec<String> = reply
        .match_indices("\"name\":\"Picks-Tests.")
        .filter_map(|(at, _)| {
            let start = at + "\"name\":\"".len();
            reply[start..]
                .find('"')
                .map(|end| reply[start..start + end].to_string())
        })
        .collect();
    listed.sort();
    listed.dedup();
    assert_eq!(listed, want, "run_tests: {reply}");
    // Ten, not eleven: `casesOf:selector:` takes `PicksListedTest>>testListed` once.
    assert_eq!(json_number(&reply, "selected"), Some(10), "{reply}");
    mcp.close();
    let (status, _, errors) = mcp.exit_within(Duration::from_secs(30));
    assert!(status.success(), "{errors}");
    // A selection that fails is reported as an error entry named after its selector, never taken
    // for the default; the other tests run.
    for (path, text) in [
        (
            "src/Picks-Tests/PicksBrokenTest.class.st",
            class(
                "PicksBrokenTest",
                "TestCase",
                &(method(
                    "PicksBrokenTest class >> testSelectors",
                    "accessing",
                    "^ self error: 'no selection here'",
                ) + &pass("PicksBrokenTest >> testHidden")),
            ),
        ),
        (
            "src/Picks-Tests/PicksOddTest.class.st",
            class(
                "PicksOddTest",
                "TestCase",
                &(method("PicksOddTest class >> isAbstract", "testing", "^ nil")
                    + &pass("PicksOddTest >> testOdd")),
            ),
        ),
    ] {
        std::fs::write(project.join(path), text).unwrap();
    }
    let (status, out, err) = test(&[]);
    assert_eq!(status, Some(1), "{out}{err}");
    assert!(
        out.contains(
            "Picks-Tests.PicksBrokenTest>>testSelectors ... ERROR: `PicksBrokenTest \
             testSelectors` failed: "
        ) && out.contains("no selection here"),
        "{out}"
    );
    assert!(
        out.contains(
            "Picks-Tests.PicksOddTest>>isAbstract ... ERROR: `PicksOddTest isAbstract` answered \
             nil, not a Boolean"
        ),
        "{out}"
    );
    assert!(
        !out.contains("testHidden") && !out.contains("testOdd ..."),
        "{out}"
    );
    assert!(
        out.contains("12 tests: 10 passed, 0 failed, 2 errors"),
        "{out}"
    );
    // The filters before the asking: a class none of whose tests the run could keep is not asked,
    // and an asked class's error entry is kept.
    let (status, out, err) = test(&["--filter", "PicksPlainTest"]);
    assert_eq!(status, Some(0), "{out}{err}");
    assert_eq!(
        tests_run(&out, "Picks-Tests."),
        ["Picks-Tests.PicksPlainTest>>testPlain"],
        "{out}"
    );
    assert!(!format!("{out}{err}").contains(asked), "{out}{err}");
    // A filter naming one of the class's tests, and one naming the error entry as it printed.
    for filter in [
        "PicksBrokenTest>>testHidden",
        "Picks-Tests.PicksBrokenTest>>testSelectors",
    ] {
        let (status, out, err) = test(&["--filter", filter]);
        assert_eq!(status, Some(1), "{out}{err}");
        assert_eq!(
            tests_run(&out, "Picks-Tests."),
            ["Picks-Tests.PicksBrokenTest>>testSelectors"],
            "{out}"
        );
        assert!(
            out.contains("1 tests: 0 passed, 0 failed, 1 errors"),
            "{out}"
        );
        assert!(!format!("{out}{err}").contains(asked), "{out}{err}");
    }
}

/// The room, in KiB beyond the image file's size, of the fixed heap below. Low space ends when a
/// collection leaves 0.6 of the bound or less (E.11.4), and the bound is what the image leaves of
/// the heap. Under a fixed 24M the fresh image's live words came to 0.25 of it for 0.9.2 and to 0.595
/// as the corpus grew; with the workspace's own the `normal` notice never came. With this room they
/// are a quarter again, and the next classes of the corpus do not move that.
const LOW_SPACE_ROOM: u64 = 4096;

/// ADR-032 E.11.10 end to end (slice WS-LS4; the administrator's decision D200): under
/// `--heap-fixed` a workspace's evaluation holds an Array that brings the heap past 3/4 across
/// a requested collection, and a reply after it heads exactly one `low` notice; the Array gone and
/// `RuntimeDiagnostics collectGarbage` evaluated, a later reply heads exactly one `normal`. The
/// endpoint was woken by the change (`watchLowSpace`), never by its backstop alone: no missed wake
/// is reported when it stops. On main c52e00f6 no notice comes (the image has no `lowSpace`).
#[test]
fn a_low_space_entry_and_exit_head_the_workspaces_replies() {
    let Some(image) = kernel("low-space") else {
        return;
    };
    let size = std::fs::metadata(&image).expect("the kernel image").len();
    let bound = format!("{}K", size.div_ceil(1024) + LOW_SPACE_ROOM);
    let mut mcp = Mcp::start(&["--heap-fixed", &bound, "--image", image.to_str().unwrap()]);
    let handle = handle_of(&mcp.ask(1, &modern_call(1, "open_workspace", r#"{"name":"low"}"#)));
    let source = |text: &str| format!(r#"{{"workspace":"{handle}","source":"{text}"}}"#);
    let reading = mcp.ask(
        2,
        &modern_call(
            2,
            "evaluate",
            &source("RuntimeDiagnostics collectGarbage. ((RuntimeDiagnostics lowSpace at: 6) * 4 // 5) - (RuntimeDiagnostics lowSpace at: 5)"),
        ),
    );
    let words = json_string(&reading, "printString")
        .and_then(|p| p.parse::<u64>().ok())
        .unwrap_or_else(|| panic!("{reading}"));
    let lows = |reply: &str, state: &str| {
        reply
            .matches(r#""kind":"lowSpace""#)
            .count()
            .min(reply.matches(&format!(r#""state":"{state}""#)).count())
    };
    let held = mcp.ask(
        3,
        &modern_call(
            3,
            "evaluate",
            &source(&format!(
                "| a | a := Array new: {words}. RuntimeDiagnostics collectGarbage. a size"
            )),
        ),
    );
    let after = mcp.ask(
        4,
        &modern_call(
            4,
            "list_packages",
            &format!(r#"{{"workspace":"{handle}"}}"#),
        ),
    );
    assert_eq!(
        lows(&held, "low") + lows(&after, "low"),
        1,
        "{held}\n{after}"
    );
    let dropped = mcp.ask(
        5,
        &modern_call(
            5,
            "evaluate",
            &source("RuntimeDiagnostics collectGarbage. 0"),
        ),
    );
    let last = mcp.ask(
        6,
        &modern_call(
            6,
            "list_packages",
            &format!(r#"{{"workspace":"{handle}"}}"#),
        ),
    );
    assert_eq!(
        lows(&dropped, "normal") + lows(&last, "normal"),
        1,
        "{dropped}\n{last}"
    );
    mcp.close();
    let (status, _, stderr) = mcp.exit_within(Duration::from_secs(60));
    assert!(status.success(), "{stderr}");
    assert!(
        !stderr.contains("found work no signal announced"),
        "{stderr}"
    );
    assert!(stderr.contains("manytalk: low space: "), "{stderr}");
}

/// §27.6.1: an evaluation whose shift asks for a number that the heap has no room for is answered with the
/// method's Error, and the workspace goes on.
#[test]
fn a_shift_without_room_is_an_error_and_the_workspace_goes_on() {
    let Some(image) = kernel("shift") else {
        return;
    };
    let size = std::fs::metadata(&image).expect("the kernel image").len();
    let bound = format!("{}K", size.div_ceil(1024) + LOW_SPACE_ROOM);
    let mut mcp = Mcp::start(&["--heap-fixed", &bound, "--image", image.to_str().unwrap()]);
    let handle = handle_of(&mcp.ask(1, &modern_call(1, "open_workspace", r#"{"name":"shift"}"#)));
    let shift = mcp.evaluate(2, &handle, "(1 bitShift: 512000000) class name");
    assert!(
        shift.contains("no room for the answer of bitShift: 512000000"),
        "{shift}"
    );
    let after = mcp.evaluate(3, &handle, "(1 bitShift: 70) printString size");
    assert_eq!(
        json_string(&after, "printString").as_deref(),
        Some("22"),
        "{after}"
    );
    mcp.close();
    let (status, _, stderr) = mcp.exit_within(Duration::from_secs(60));
    assert!(status.success(), "{stderr}");
    assert!(!stderr.contains("panicked"), "{stderr}");
}

impl Mcp {
    /// The response to `id`, whether [`Mcp::response`] read past it or not: for calls that run
    /// beside each other, whose responses come in either order.
    fn response_beside(&self, id: u32) -> String {
        let deadline = Instant::now() + PATIENCE;
        loop {
            let kept = self.stdout.lock().unwrap();
            if let Some(line) = kept.iter().find(|line| is_response_to(line, id)) {
                return line.clone();
            }
            drop(kept);
            assert!(
                Instant::now() < deadline,
                "no response to {id}; standard error:\n{}",
                self.stderr.lock().unwrap()
            );
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    /// `source` evaluated in the workspace `handle`: the reply.
    fn evaluate(&mut self, id: u32, handle: &str, source: &str) -> String {
        self.ask(
            id,
            &modern_call(
                id,
                "evaluate",
                &format!(r#"{{"workspace":"{handle}","source":"{source}"}}"#),
            ),
        )
    }

    /// `source` evaluated in the workspace `handle`, asked again under the next id for as long as
    /// it is refused `evaluatorBusy` — a cancelled turn ends some steps after its cleanup (slice
    /// WS-LIM) —: the reply and the next free id.
    fn evaluate_once_free(&mut self, mut id: u32, handle: &str, source: &str) -> (String, u32) {
        let deadline = Instant::now() + PATIENCE;
        loop {
            let reply = self.evaluate(id, handle, source);
            id += 1;
            if !reply.contains("evaluatorBusy") {
                return (reply, id);
            }
            assert!(Instant::now() < deadline, "never free: {reply}");
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    /// The tool `name` called with `arguments`, a JSON text in which `LIMIT` stands for
    /// `timeoutSeconds`' value, and waited for without reading past another call's response:
    /// again with a longer limit for as long as `held` finds that the limit passed before the
    /// call was in its cleanup, which a busy machine may do. The reply and the next free id.
    fn past_its_limit(
        &mut self,
        mut id: u32,
        name: &str,
        arguments: &str,
        held: impl Fn(&str) -> bool,
    ) -> (String, u32) {
        let mut limit = 2;
        loop {
            let arguments = arguments.replace("LIMIT", &limit.to_string());
            self.send(&modern_call(id, name, &arguments));
            let reply = self.response_beside(id);
            id += 1;
            if held(&reply) || limit > 60 {
                return (reply, id);
            }
            limit *= 4;
        }
    }
}

/// Slice WS-LIM (ADR-035 E.4; §8.3): a cleanup of `ensure:` that has begun runs whole, so one that
/// never ends cannot be cancelled. Over real pipes, under `executor`, with a cleanup of `kind`
/// (`LastingCleanupFixture`): `evaluate` answers at its limit, after the session's grace, naming
/// the process that still runs, and that workspace refuses the next evaluation at once while
/// another evaluates; a client's own cancel sends nothing and its call leaves the calls in flight;
/// `run_tests` answers with the two tests it left named and the others run; `close_workspace`
/// answers at once; the Processes view shows what goes on; a workspace evaluates again once its
/// cleanup has ended; and after the end of the input the image stops beside one that has not, once the
/// evaluation has passed its limit.
fn a_cleanup_that_never_ends_keeps_no_caller(executor: &str, kind: &str) {
    let Some(image) = kernel(&format!("cleanup{executor}-{kind}")) else {
        return;
    };
    let mut mcp = Mcp::start(&["--image", image.to_str().unwrap(), executor]);
    let mut open = |id: u32| handle_of(&mcp.ask(id, &modern_call(id, "open_workspace", "{}")));
    let (held, cancelled, free) = (open(1), open(2), open(3));
    let hold = format!("LastingCleanupFixture hold: #{kind}. 1");
    let begun = |mcp: &mut Mcp, mut id: u32| {
        let deadline = Instant::now() + PATIENCE;
        while !mcp
            .evaluate(id, &free, "LastingCleanupFixture hasBegun")
            .contains("\"printString\":\"true\"")
        {
            assert!(Instant::now() < deadline, "the cleanup never began");
            std::thread::sleep(Duration::from_millis(20));
            id += 1;
        }
        id + 1
    };
    let reply = mcp.evaluate(4, &free, &hold);
    assert!(reply.contains("\"isError\":false"), "{reply}");

    // The client's own cancel, in a cleanup.
    let endless = |workspace: &str, limit: &str| {
        format!(
            r#"{{"workspace":"{workspace}","source":"LastingCleanupFixture cleanUpAfter42","timeoutSeconds":{limit}}}"#
        )
    };
    mcp.send(&modern_call(5, "evaluate", &endless(&cancelled, "600")));
    let id = begun(&mut mcp, 100);
    mcp.send(r#"{"jsonrpc":"2.0","method":"notifications/cancelled","params":{"requestId":5}}"#);

    // The limit of an evaluation, in a cleanup.
    let (reply, id) = mcp.past_its_limit(id, "evaluate", &endless(&held, "LIMIT"), |reply| {
        reply.contains("stillRunning")
    });
    assert!(reply.contains("\"isError\":true"), "{reply}");
    assert!(reply.contains("\"tag\":\"timeout\""), "{reply}");
    assert!(reply.contains("evaluate passed its limit of"), "{reply}");
    let pid = json_number(&reply, "pid").expect("the pid of what still runs");
    let next = mcp.evaluate(id, &held, "3 + 4");
    assert!(next.contains("\"tag\":\"evaluatorBusy\""), "{next}");
    assert_eq!(json_number(&next, "pid"), Some(pid), "{next}");
    let elsewhere = mcp.evaluate(id + 1, &free, "3 + 4");
    assert!(elsewhere.contains("\"printString\":\"7\""), "{elsewhere}");
    let view = mcp.ask(
        id + 2,
        &modern_call(id + 2, "diagnostics", r#"{"view":"processes"}"#),
    );
    assert!(
        view.contains(&format!("\"pid\":{pid},")) || view.contains(&format!("\"pid\":{pid}}}")),
        "{view}"
    );

    // The tests of a run, each cancelled at its limit in its cleanup.
    let (run, mut id) = mcp.past_its_limit(
        id + 3,
        "run_tests",
        &format!(
            r#"{{"workspace":"{free}","class":"LastingCleanupFixture","timeoutSeconds":LIMIT}}"#
        ),
        |reply| {
            reply.contains(">>testFailsAndCleansUpWhenHeld (process")
                && reply.contains(">>testParksAndCleansUpWhenHeld (process")
        },
    );
    assert!(run.contains("\"isError\":false"), "{run}");
    assert!(run.contains("\"stillRunning\":["), "{run}");
    assert!(
        run.contains("4 tests: 2 passed, 0 failed, 2 errors"),
        "{run}"
    );

    // The cancelled call has left the calls in flight: `image_info` finds itself alone.
    let deadline = Instant::now() + PATIENCE;
    loop {
        let info = mcp.ask(id, &modern_call(id, "image_info", "{}"));
        id += 1;
        if json_number(&info, "callsInFlight") == Some(1) {
            break;
        }
        assert!(Instant::now() < deadline, "{info}");
        std::thread::sleep(Duration::from_millis(50));
    }
    let closed = mcp.ask(
        id,
        &modern_call(
            id,
            "close_workspace",
            &format!(r#"{{"workspace":"{cancelled}"}}"#),
        ),
    );
    assert!(closed.contains("\"closed\":true"), "{closed}");
    assert!(closed.contains("\"stillRunning\":["), "{closed}");

    // Once its cleanup has ended, the workspace evaluates again by itself.
    let released = mcp.evaluate(id + 1, &free, "LastingCleanupFixture release. 1");
    assert!(released.contains("\"isError\":false"), "{released}");
    let (again, id) = mcp.evaluate_once_free(id + 2, &held, "3 + 4");
    assert!(again.contains("\"printString\":\"7\""), "{again}");

    // The end of the input beside an evaluation in such a cleanup.
    mcp.evaluate(id, &free, &hold);
    mcp.send(&modern_call(id + 1, "evaluate", &endless(&held, "2")));
    begun(&mut mcp, id + 2);
    mcp.close();
    let (status, lines, errors) = mcp.exit_within(Duration::from_secs(30));
    assert!(status.success(), "{errors}");
    assert_only_messages(&lines);
    assert!(
        !lines.iter().any(|line| is_response_to(line, 5)),
        "nothing answers the cancelled call: {lines:?}"
    );
}

#[test]
fn a_waiting_cleanup_that_never_ends_keeps_no_caller() {
    a_cleanup_that_never_ends_keeps_no_caller("--parallel", "waiting");
}

#[test]
fn a_computing_cleanup_that_never_ends_keeps_no_caller() {
    a_cleanup_that_never_ends_keeps_no_caller("--parallel", "computing");
}

#[test]
fn a_waiting_cleanup_that_never_ends_keeps_no_caller_under_the_reference_executor() {
    a_cleanup_that_never_ends_keeps_no_caller("--reference", "waiting");
}

#[test]
fn a_computing_cleanup_that_never_ends_keeps_no_caller_under_the_reference_executor() {
    a_cleanup_that_never_ends_keeps_no_caller("--reference", "computing");
}

#[test]
fn an_evaluation_whose_future_recurses_without_an_end_leaves_the_workspace_as_it_was() {
    // ADR-003's amendment "the bound of a process's stacks". The evaluation's own process has its limits;
    // the future had none. It would end by itself at two million levels.
    let Some(image) = kernel("recursion") else {
        return;
    };
    let mut mcp = Mcp::start(&["--image", image.to_str().unwrap(), "--heap-limit", "128M"]);
    let handle = handle_of(&mcp.ask(1, &modern_call(1, "open_workspace", r#"{"name":"deep"}"#)));
    let mut evaluate = |id: u32, source: &str| {
        let arguments = format!(r#"{{"workspace":"{handle}","source":"{source}"}}"#);
        mcp.ask(id, &modern_call(id, "evaluate", &arguments))
    };
    let kept = evaluate(
        2,
        "Smalltalk at: #Kept put: (SharedStorage size: 1 initial: 42). 1",
    );
    assert!(kept.contains("\"isError\":false"), "{kept}");
    let deep = evaluate(
        3,
        "| deep | deep := [ | var r | r := nil. \
         r := [ :n | n = 0 ifTrue: [ 0 ] ifFalse: [ 1 + (r value: n - 1) ] ]. r value: 2000000 ] future. \
         Smalltalk at: #Deep put: deep. [ deep value ] on: ResourceExhausted do: [ :e | e messageText ]",
    );
    assert!(
        deep.contains("nested calls are open, and the stack of a process ends at 128 MB"),
        "{deep}"
    );
    let after = evaluate(
        4,
        "{ (Smalltalk at: #Kept) at: 1. (Smalltalk at: #Deep) isPending. 3 + 4 }",
    );
    assert!(after.contains("42 false 7"), "{after}");
}

impl Mcp {
    /// `source` evaluated in the workspace `handle` with `waitAtError`: the reply.
    fn evaluate_waiting(&mut self, id: u32, handle: &str, source: &str) -> String {
        self.ask(
            id,
            &modern_call(
                id,
                "evaluate",
                &format!(r#"{{"workspace":"{handle}","source":"{source}","waitAtError":true}}"#),
            ),
        )
    }

    /// `answer_evaluation` for what waits under `number` in the workspace `handle`; `choice` is the
    /// choice's name and the members after it.
    fn answer(&mut self, id: u32, handle: &str, number: u64, choice: &str) -> String {
        self.ask(
            id,
            &modern_call(
                id,
                "answer_evaluation",
                &format!(r#"{{"workspace":"{handle}","number":{number},"choice":{choice}}}"#),
            ),
        )
    }
}

/// The number under which the evaluation waits that `reply`, no tool error, tells of.
fn waits_under(reply: &str) -> u64 {
    assert!(
        reply.contains("\"isError\":false") && reply.contains("\"waiting\":{"),
        "{reply}"
    );
    json_number(reply, "number").unwrap_or_else(|| panic!("no number: {reply}"))
}

/// The administrator's decisions D243 and D267 (ADR-035's notes on an evaluation that waits at its
/// error), end to end over standard input and output in a project: the reply that an evaluation
/// waits, with each choice; the loop of an agent, which saves the missing method while the
/// evaluation waits and has the message sent again; the refusal of another evaluation, which names
/// the choices; a cancel of the call that has answered, which changes nothing; the lines of the
/// change journal, on disk before the reply; and the end of the input while an evaluation waits, in
/// a cleanup too, which stops the image as it always does.
fn an_evaluation_waits_until_it_is_answered(executor: &str) {
    let Some(project) = shapes(&format!("waits{executor}")) else {
        return;
    };
    let kernel = repo_root().join("corpus");
    let mut mcp = Mcp::start(&[
        "--project",
        project.to_str().unwrap(),
        "--kernel",
        kernel.to_str().unwrap(),
        executor,
    ]);
    let handle = handle_of(&mcp.ask(1, &modern_call(1, "open_workspace", "{}")));
    let other = handle_of(&mcp.ask(2, &modern_call(2, "open_workspace", "{}")));

    // The missing method.
    let reply = mcp.evaluate_waiting(3, &handle, "(Square side: 3) perimeter + 1");
    let number = waits_under(&reply);
    assert!(reply.contains("\"sendAgain\":true"), "{reply}");
    assert!(
        reply.contains("Message not understood: perimeter"),
        "{reply}"
    );
    let refused = mcp.evaluate(4, &handle, "3 + 4");
    assert!(refused.contains("evaluationWaiting: "), "{refused}");
    assert!(refused.contains(r#"choice \"sendAgain\""#), "{refused}");
    let beside = mcp.evaluate(5, &other, "3 + 4");
    assert!(beside.contains("\"printString\":\"7\""), "{beside}");
    let saved = mcp.ask(
        6,
        &save_on(6, &handle, "Square", "perimeter ^ side * 4", "measuring"),
    );
    assert!(saved.contains("Shapes/Square.class.st"), "{saved}");
    let again = mcp.answer(7, &handle, number, r#""sendAgain""#);
    assert!(again.contains("\"printString\":\"13\""), "{again}");

    // The journal has the choice, and then the evaluation, before the reply.
    let journal = std::fs::read_to_string(project.join("build/journal/journal.jsonl")).unwrap();
    let line = |part: &str| {
        journal
            .lines()
            .position(|l| l.contains(part))
            .unwrap_or_else(|| panic!("no line with {part}:\n{journal}"))
    };
    let chosen = line(r#""choice":"sendAgain""#);
    let entry = journal.lines().nth(chosen).unwrap();
    assert!(entry.contains(r#""kind":"choice""#), "{entry}");
    assert!(
        entry.contains(&handle) && entry.contains("perimeter"),
        "{entry}"
    );
    assert!(
        chosen < line(r#""source":"(Square side: 3) perimeter + 1""#),
        "{journal}"
    );

    // A cancel that comes after its call was answered, a value, and the next wait.
    let first = waits_under(&mcp.evaluate_waiting(8, &handle, "(1 / 0) + (2 / 0)"));
    mcp.send(r#"{"jsonrpc":"2.0","method":"notifications/cancelled","params":{"requestId":8}}"#);
    let next = waits_under(&mcp.answer(9, &handle, first, r#""value","sources":["40"]"#));
    assert_eq!(next, first + 1);
    let late = mcp.answer(10, &handle, first, r#""value","sources":["40"]"#);
    assert!(late.contains("evaluationNotWaiting"), "{late}");
    let value = mcp.answer(11, &handle, next, r#""value","sources":["2"]"#);
    assert!(value.contains("\"printString\":\"42\""), "{value}");

    // A restart with an argument, a choice that does not fit, giving up.
    let use_one = "[ 1 / 0 ] withRestart: #use report: 'Use another' do: [ :n | n ]";
    let number = waits_under(&mcp.evaluate_waiting(12, &handle, use_one));
    let misfit = mcp.answer(13, &handle, number, r#""restart","restart":"use""#);
    assert!(misfit.contains("badRequest"), "{misfit}");
    let used = mcp.answer(
        14,
        &handle,
        number,
        r#""restart","restart":"use","sources":["'it'"]"#,
    );
    assert!(used.contains("\"printString\":\"'it'\""), "{used}");
    let number = waits_under(&mcp.evaluate_waiting(15, &handle, "1 / 0"));
    let given = mcp.answer(16, &handle, number, r#""giveUp""#);
    assert!(
        given.contains("evaluationFailed: division by zero"),
        "{given}"
    );

    // The end of the input ends what waits.
    waits_under(&mcp.evaluate_waiting(17, &handle, "1 / 0"));
    waits_under(&mcp.evaluate_waiting(18, &other, "[ 3 ] ensure: [ 1 / 0 ]"));
    mcp.close();
    let (status, lines, errors) = mcp.exit_within(Duration::from_secs(60));
    assert!(status.success(), "{errors}");
    assert_only_messages(&lines);
}

#[test]
fn an_evaluation_waits_until_it_is_answered_under_the_reference_executor() {
    an_evaluation_waits_until_it_is_answered("--reference");
}

#[test]
fn an_evaluation_waits_until_it_is_answered_under_the_parallel_executor() {
    an_evaluation_waits_until_it_is_answered("--parallel");
}

/// ADR-011, "A queue's wait": an idle `manytalk mcp` whose workspace has left a process that waits at a
/// `SharedQueue` is no deadlock, though every process waits: the next line of its client comes from
/// outside. It costs no processor time meanwhile, and the next call serves the queue.
#[cfg(unix)]
#[test]
fn a_process_at_a_queue_waits_with_an_idle_server_and_costs_nothing() {
    let Some(image) = kernel("idle-queue") else {
        return;
    };
    let evaluate = |mcp: &mut Mcp, id: u32, handle: &str, source: &str| {
        let arguments = format!(r#"{{"workspace":"{handle}","source":"{source}"}}"#);
        mcp.ask(id, &modern_call(id, "evaluate", &arguments))
    };
    for executor in [&["--reference"][..], &[][..]] {
        let mut args = executor.to_vec();
        args.extend(["--image", image.to_str().unwrap()]);
        let mut mcp = Mcp::start(&args);
        let handle =
            handle_of(&mcp.ask(1, &modern_call(1, "open_workspace", r#"{"name":"queue"}"#)));
        let left = evaluate(
            &mut mcp,
            2,
            &handle,
            "| r | r := (SharedQueue new: 1) reference. Smalltalk at: #LeftQueue put: r. \
             Smalltalk at: #LeftWaiter put: [ (SharedQueue on: r) next ] future. 6 * 7",
        );
        assert!(left.contains("\"printString\":\"42\""), "{left}");
        std::thread::sleep(Duration::from_millis(1500));
        let before = common::processor_time(mcp.pid());
        std::thread::sleep(Duration::from_secs(3));
        let taken = common::processor_time(mcp.pid()) - before;
        assert!(
            taken < Duration::from_millis(400),
            "{executor:?}: {taken:?} in 3 s"
        );
        let served = evaluate(
            &mut mcp,
            3,
            &handle,
            "(SharedQueue on: (Smalltalk at: #LeftQueue)) nextPut: 4711. (Smalltalk at: #LeftWaiter) value",
        );
        assert!(
            served.contains("\"printString\":\"4711\""),
            "{executor:?}: {served}"
        );
        let errors = mcp.stderr.lock().unwrap().clone();
        assert!(!errors.contains("deadlock"), "{errors}");
    }
}
