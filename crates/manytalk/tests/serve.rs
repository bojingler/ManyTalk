//! `manytalk serve` on the built binary: the printed URL, the token-gated page, the public
//! assets, serving from `--assets-dir`, one `eval.evaluate` round trip with transcript output
//! (from the `Transcript` service actor into the session's `SharedQueue`, ADR-017 J), one
//! `code.source` round trip (the browser's read-only reflection), two tabs evaluating
//! concurrently — one task per connection — with `diag.processes` listing both connection tasks
//! and the listener actor's turn, `diag.actors` and `diag.waitChains`, the region and lease
//! inspector of ADR-018 K (`lifecycle.regions` over a region one tab's evaluation answered, and
//! over shared regions — ADR-019 J.9 —, `diag.grants` listing that tab's task scope from another
//! tab), the provisional-attempts view of
//! ADR-019 N (`diag.attempts` listing a transaction one tab's evaluation holds, from another tab,
//! and `diag.processes` marking it), the browser's method editing (ADR-021 D.1: a save, a stale
//! save refused, the `code.changed` events), the inspector (ADR-021 D.3: `eval.evaluate`'s handle
//! and one `inspect.object` round trip, the handle unknown to another tab's session), sleeps in
//! real time while the listener waits (ADR-011 notes "WS-K3"), an actor cycle an evaluation leaves parked for good
//! not ending the server under either executor (ADR-011 notes "WS-K4"), and the clean stop of
//! ADR-008 (decided in M3): a `stop` line or the end of standard input when it is a pipe, the
//! `server.stop` operation from a WebSocket, and standard input at `/dev/null` stopping nothing.
//! Since slice WS-E8.4 (ADR-021 D.5, D.6): `server.cancelConnection` ending another tab's long
//! evaluation and that tab connecting again, a callback's unhandled error reaching the
//! Transcript instead of standard error, and `--sources-dir` over a scratch copy of `corpus/` — a
//! save rewriting the class's file, the export of a class only its file describes exactly read
//! back through the Rust Tonel reader, writes outside the directory refused, `manytalk build` and
//! `manytalk verify` from the copy seeing the change. Since slice WS-E8.2 (ADR-021 D.1, D.6,
//! C.3–C.7): a package and a value class defined, the class's header classified and refused in
//! place, a new version created and a second class removed over a real socket under
//! `--sources-dir`, the change events in order, the package's and the class's files read back by
//! the Rust Tonel reader, and `manytalk build` and `manytalk verify` from the copy passing.
//! Since slice WS-E9.0 (the owner's decision D42): every connection's first frame is
//! `session.attached`, a tab's session runs in a front process named `session <n>` and its
//! evaluations in the turns of its evaluator actor `session <n> evaluations`, and durable
//! sessions over real sockets — a reload presenting the session's id reattaching while an
//! evaluation runs, its outcome as `eval.completed` afterwards, the inspector's handles kept, a
//! request answered while the evaluation runs, the evaluation cancelled through
//! `server.cancelEvaluation` with the session going on, a newer connection presenting the id
//! taking the session over, an unknown id starting a new session, and the id never printed.
//! Over a hand-rolled RFC 6455 client. Standard library only (ADR-007).

mod common;

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};

/// Longest wait for any byte from the server before the test fails instead of hanging.
const PATIENCE: Duration = Duration::from_secs(60);

fn manytalk() -> Command {
    common::manytalk_command()
}

/// [`manytalk`] with its home at `home`, so that what the command writes under the user's home —
/// the MCP tokens' default files (ADR-035 D.3) — stays in the test's directory on every system:
/// `std::env::home_dir` reads `HOME` on POSIX and `USERPROFILE` on Windows, where a test that set
/// `HOME` alone had the server write into the real profile (slice WS-K35, found by slice WS-W1).
fn manytalk_at_home(home: &Path) -> Command {
    let mut command = manytalk();
    command.env("HOME", home).env("USERPROFILE", home);
    command
}

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Builds the kernel image into a temporary directory; `None` without a corpus.
fn kernel(name: &str) -> Option<PathBuf> {
    let corpus = repo_root().join("corpus");
    if !corpus.is_dir() {
        println!("skipped: no corpus directory");
        return None;
    }
    let dir = std::env::temp_dir().join(format!("manytalk-serve-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let image = dir.join("kernel.mtimage");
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

/// A `manytalk mcp --project` driven over its standard input and output — a writer a test then
/// kills (ADR-035 K.7; slice WS-MV10) —, killed when dropped.
struct StdioWriter {
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
}

impl StdioWriter {
    fn start(project: &str, kernel: &str) -> StdioWriter {
        let mut child = manytalk()
            .args(["mcp", "--project", project, "--kernel", kernel])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let stdin = child.stdin.take().unwrap();
        let stdout = BufReader::new(child.stdout.take().unwrap());
        StdioWriter {
            child,
            stdin,
            stdout,
        }
    }

    /// A modern `tools/call` of `tool` with `arguments`, answered.
    fn call(&mut self, id: u32, tool: &str, arguments: &str) -> String {
        writeln!(
            self.stdin,
            r#"{{"jsonrpc":"2.0","id":{id},"method":"tools/call","params":{{"name":"{tool}","arguments":{arguments},"_meta":{{"io.modelcontextprotocol/protocolVersion":"2026-07-28","io.modelcontextprotocol/clientCapabilities":{{}},"io.modelcontextprotocol/clientInfo":{{"name":"serve.rs","version":"1"}}}}}}}}"#
        )
        .unwrap();
        self.stdin.flush().unwrap();
        loop {
            let mut line = String::new();
            assert!(
                self.stdout.read_line(&mut line).unwrap() > 0,
                "the writer ended before answering {id}"
            );
            if line.contains(&format!("\"id\":{id},")) || line.contains(&format!("\"id\":{id}}}")) {
                return line;
            }
        }
    }

    /// The writer saves `Rect >> <selector>` through a workspace of its own, written into the
    /// project in the unit its start left open.
    fn save_on_rect(&mut self, selector: &str) {
        let opened = self.call(1, "open_workspace", "{}");
        let w = json_string(&opened, "workspace").expect("a workspace");
        let saved = self.call(
            2,
            "save_method",
            &format!(
                r#"{{"workspace":"{w}","class":"Rect","side":"instance","source":"{selector} ^ 10","category":"accessing","base":"absent"}}"#
            ),
        );
        assert!(saved.contains("\"isError\":false"), "{saved}");
    }

    /// Killed (`SIGKILL`, `TerminateProcess` on Windows) and waited for; answers its pid.
    fn kill(mut self) -> u32 {
        let pid = self.child.id();
        self.child.kill().unwrap();
        self.child.wait().unwrap();
        pid
    }
}

impl Drop for StdioWriter {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// A scratch copy of `examples/shapes` under the temporary directory, `name` its own; `None`
/// when the checkout has no corpus. Answers the directory, the project and the kernel's paths.
fn takeover_project(name: &str) -> Option<(PathBuf, PathBuf, PathBuf)> {
    let corpus = repo_root().join("corpus");
    if !corpus.is_dir() {
        println!("skipped: no corpus directory");
        return None;
    }
    let corpus = corpus.canonicalize().unwrap();
    let dir = std::env::temp_dir().join(format!("manytalk-serve-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let project = dir.join("shapes");
    copy_tree(&repo_root().join("examples/shapes"), &project);
    let _ = std::fs::remove_dir_all(project.join("build"));
    let project = project.canonicalize().unwrap();
    Some((dir, project, corpus))
}

/// ADR-035 K.7 (slice WS-MV10): a browser-only `serve --project` that serves the project read-only
/// takes writing over when the writer — a `manytalk mcp --project`, which wrote `Rect >> mvTen`
/// in the unit its start left open — is killed: its tab is told (`session.floor`, no writer named
/// any more, the writer before named, the writer's session set aside), its save is written, the
/// server says what it is in `build/mcp.writer`, and a later start reads only, naming it. Since the
/// slice's review (its 2) the killed writer's journal is set aside, so that a start after the
/// server is gone recovers nothing: the writer's method stays in the files.
#[test]
fn a_browser_only_reader_takes_writing_over_when_the_writer_is_killed() {
    let Some((dir, project, corpus)) = takeover_project("takeover") else {
        return;
    };
    let (p, k) = (project.to_str().unwrap(), corpus.to_str().unwrap());
    let mut writer = StdioWriter::start(p, k);
    writer.save_on_rect("mvTen");
    let rect = project.join("src/Shapes/Rect.class.st");
    assert!(std::fs::read_to_string(&rect).unwrap().contains("mvTen"));
    let lock = project.join("build/mcp.lock");
    let reader = Server::start_args(&["--project", p, "--kernel", k], false);
    let (mut socket, attached) = upgrade_presenting(reader.port, &reader.token, None);
    let gone = writer.kill();
    assert!(
        attached.contains(&format!("\"readOnly\":\"process {gone}")),
        "{attached}"
    );
    // The tab is told within the take-over's polls.
    let deadline = Instant::now() + Duration::from_secs(60);
    let floor = loop {
        match read_text_by(&mut socket, deadline) {
            Some(frame) if frame.contains("\"session.floor\"") => break frame,
            Some(_) => {}
            None => panic!("the tab was never told of the take-over"),
        }
    };
    assert!(floor.contains("\"readOnly\":null"), "{floor}");
    assert!(
        floor.contains(&format!("\"before\":\"process {gone}")),
        "{floor}"
    );
    assert!(
        floor.contains("\"setAside\":\"build/journal/previous/1\""),
        "{floor}"
    );
    let journal = project.join("build/journal");
    assert!(!journal.join("journal.jsonl").exists(), "set aside");
    assert!(
        std::fs::read_to_string(journal.join("previous/1/journal.jsonl"))
            .unwrap()
            .contains("mvTen")
    );
    send_text(
        &mut socket,
        r#"{"id": 1, "op": "code.save", "args": {"class": "Square", "side": "instance", "source": "takenOver\n\t^ true", "category": "testing"}}"#,
    );
    let saved = reply_to(&mut socket, 1);
    assert!(saved.contains("\"result\""), "{saved}");
    assert!(
        std::fs::read_to_string(project.join("src/Shapes/Square.class.st"))
            .unwrap()
            .contains("takenOver"),
        "the reader writes the project now"
    );
    let holder = reader.child.id().to_string();
    assert_eq!(std::fs::read_to_string(&lock).unwrap().trim(), holder);
    let described = std::fs::read_to_string(project.join("build/mcp.writer")).unwrap();
    assert!(
        described.contains(&format!("manytalk serve on port {}", reader.port)),
        "{described}"
    );
    // A later start reads only, naming the new writer (standard input empty: it stops).
    let mut stdio = manytalk();
    stdio.args(["mcp", "--project", p, "--kernel", k]);
    let output = output_within(stdio, PATIENCE);
    let err = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{err}");
    assert!(
        err.contains(&format!("process {holder} ")) && err.contains("serves it read-only"),
        "{err}"
    );
    drop(socket);
    let (_, err) = reader.finish();
    assert!(err.contains("took writing the project over"), "{err}");
    assert!(err.contains("not recovered"), "{err}");
    // The server gone, the next start writes and recovers nothing: the killed writer's method,
    // which a recovery to its start unit would have taken back, stays in the files.
    let mut stdio = manytalk();
    stdio.args(["mcp", "--project", p, "--kernel", k]);
    let output = output_within(stdio, PATIENCE);
    let err = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{err}");
    assert!(!err.contains("recovered to unit"), "{err}");
    assert!(std::fs::read_to_string(&rect).unwrap().contains("mvTen"));
    assert!(
        std::fs::read_to_string(project.join("src/Shapes/Square.class.st"))
            .unwrap()
            .contains("takenOver")
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// ADR-035 K.7 (slice WS-MV10; the review's 4): a supervised `serve --project --mcp` that serves
/// the project read-only takes writing over when the writer — a `manytalk mcp --project` — is
/// killed: the parent takes the marker and tells its child, which opens the journal (the killed
/// writer's session set aside) before its floor; over the held port `image_info` then answers
/// `readOnly` null and `tookOverFrom`, the first reply saying so with the session set aside, a save
/// is written and journaled, and the parent holds the lock.
#[test]
fn a_supervised_serve_mcp_reader_takes_writing_over_when_the_writer_is_killed() {
    let Some((dir, project, corpus)) = takeover_project("takeover-mcp") else {
        return;
    };
    let (p, k) = (project.to_str().unwrap(), corpus.to_str().unwrap());
    let mut writer = StdioWriter::start(p, k);
    writer.save_on_rect("mvTen");
    let token_file = dir.join("mcp.token");
    let mut reader = Server::start_args(
        &[
            "--project",
            p,
            "--kernel",
            k,
            "--mcp",
            "--mcp-token-file",
            token_file.to_str().unwrap(),
        ],
        true,
    );
    let token = std::fs::read_to_string(&token_file)
        .unwrap()
        .trim()
        .to_string();
    let info = modern_call(reader.port, &token, 1, "image_info", "{}").body;
    let gone = writer.kill();
    assert!(
        info.contains(&format!("\"readOnly\":\"process {gone}")),
        "{info}"
    );
    let deadline = Instant::now() + Duration::from_secs(60);
    let mut id = 2;
    let info = loop {
        let info = modern_call(reader.port, &token, id, "image_info", "{}").body;
        id += 1;
        if info.contains("\"readOnly\":null") {
            break info;
        }
        assert!(Instant::now() < deadline, "no take-over: {info}");
        std::thread::sleep(Duration::from_millis(250));
    };
    assert!(
        info.contains(&format!("\"tookOverFrom\":\"process {gone}")),
        "{info}"
    );
    assert!(
        info.contains("This process writes the project now"),
        "{info}"
    );
    assert!(info.contains("was not recovered"), "{info}");
    assert!(info.contains("build/journal/previous/1"), "{info}");
    let opened = modern_call(reader.port, &token, id, "open_workspace", "{}").body;
    let w = json_string(&opened, "workspace").expect("a workspace");
    let saved = modern_call(
        reader.port,
        &token,
        id + 1,
        "save_method",
        &format!(
            r#"{{"workspace":"{w}","class":"Square","side":"instance","source":"mvServed ^ 11","category":"testing","base":"absent"}}"#
        ),
    )
    .body;
    assert!(saved.contains("\"isError\":false"), "{saved}");
    assert!(
        std::fs::read_to_string(project.join("src/Shapes/Square.class.st"))
            .unwrap()
            .contains("mvServed")
    );
    let journal = project.join("build/journal");
    assert!(
        std::fs::read_to_string(journal.join("journal.jsonl"))
            .unwrap()
            .contains("mvServed")
    );
    assert!(
        std::fs::read_to_string(journal.join("previous/1/journal.jsonl"))
            .unwrap()
            .contains("mvTen")
    );
    assert_eq!(
        std::fs::read_to_string(project.join("build/mcp.lock"))
            .unwrap()
            .trim(),
        reader.child.id().to_string(),
        "the parent holds the lock"
    );
    let mut stdin = reader.stdin.take().unwrap();
    writeln!(stdin, "stop").unwrap();
    stdin.flush().unwrap();
    let (status, _, err) = reader.wait_for_exit();
    drop(stdin);
    assert_eq!(status.code(), Some(0), "{err}");
    assert!(err.contains("took writing the project over"), "{err}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A running `manytalk serve`, killed when dropped.
struct Server {
    child: Child,
    stdin: Option<ChildStdin>,
    stdout: BufReader<ChildStdout>,
    port: u16,
    token: String,
}

impl Server {
    /// Starts `manytalk serve --port 0` on `image` with `extra` arguments and standard input at
    /// `/dev/null` (which never stops it), and reads the URL line.
    fn start(image: &Path, extra: &[&str]) -> Server {
        Server::start_with(image, extra, false)
    }

    /// [`start`](Self::start) with standard input a pipe the test holds when `piped`.
    fn start_with(image: &Path, extra: &[&str], piped: bool) -> Server {
        let mut args = vec!["--image", image.to_str().unwrap()];
        args.extend_from_slice(extra);
        Server::start_args(&args, piped)
    }

    /// `manytalk serve --port 0` with `args` (ADR-035 B: `--project` and `--kernel` instead of
    /// `--image`), standard input as [`start_with`](Self::start_with) has it.
    fn start_args(args: &[&str], piped: bool) -> Server {
        Server::start_from(manytalk(), args, piped)
    }

    /// [`start_args`](Self::start_args) from `command`, the binary's command line so far (slice
    /// WS-RJ3: `common::manytalk_with_descriptors`).
    fn start_from(mut command: Command, args: &[&str], piped: bool) -> Server {
        let mut child = command
            .args(["serve", "--port", "0"])
            .args(args)
            .stdin(if piped { Stdio::piped() } else { Stdio::null() })
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("the manytalk binary runs");
        let stdin = child.stdin.take();
        let mut stdout = BufReader::new(child.stdout.take().unwrap());
        let mut line = String::new();
        stdout.read_line(&mut line).unwrap();
        if line.is_empty() {
            let output = child.wait_with_output().unwrap();
            panic!(
                "serve exited with {:?} before printing its URL:\n{}",
                output.status.code(),
                String::from_utf8_lossy(&output.stderr)
            );
        }
        let rest = line
            .trim_end()
            .strip_prefix("serving http://127.0.0.1:")
            .unwrap_or_else(|| panic!("unexpected first line {line:?}"));
        let (port, token) = rest
            .split_once("/?token=")
            .unwrap_or_else(|| panic!("unexpected URL {rest:?}"));
        let port: u16 = port
            .parse()
            .unwrap_or_else(|_| panic!("bad port in {line:?}"));
        assert_ne!(port, 0);
        assert_eq!(token.len(), 32, "{line:?}");
        assert!(token.chars().all(|c| c.is_ascii_hexdigit()), "{line:?}");
        let mut hint = String::new();
        stdout.read_line(&mut hint).unwrap();
        assert!(hint.contains("Ctrl-C"), "hint line: {hint:?}");
        if piped {
            assert!(hint.contains("stop"), "hint line: {hint:?}");
        } else {
            assert_eq!(hint.trim_end(), "press Ctrl-C to stop");
        }
        Server {
            child,
            stdin,
            stdout,
            port,
            token: token.to_string(),
        }
    }

    /// Waits until the server exits on its own (at most `PATIENCE`); answers its status, the
    /// rest of its standard output and its standard error.
    fn wait_for_exit(mut self) -> (ExitStatus, String, String) {
        let deadline = Instant::now() + PATIENCE;
        let status = loop {
            if let Some(status) = self.child.try_wait().unwrap() {
                break status;
            }
            assert!(
                Instant::now() < deadline,
                "the server did not stop within {PATIENCE:?}"
            );
            std::thread::sleep(Duration::from_millis(20));
        };
        let mut rest = String::new();
        self.stdout.read_to_string(&mut rest).unwrap();
        let mut err = String::new();
        if let Some(mut stderr) = self.child.stderr.take() {
            stderr.read_to_string(&mut err).unwrap();
        }
        (status, rest, err)
    }

    /// Kills the server and answers whatever else it printed to standard output and error.
    fn finish(mut self) -> (String, String) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let mut rest = String::new();
        self.stdout.read_to_string(&mut rest).unwrap();
        let mut err = String::new();
        if let Some(mut stderr) = self.child.stderr.take() {
            stderr.read_to_string(&mut err).unwrap();
        }
        (rest, err)
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Whether `haystack` contains `needle`.
fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.windows(needle.len()).any(|w| w == needle)
}

fn connect(port: u16) -> TcpStream {
    let stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).expect("the server accepts");
    stream.set_read_timeout(Some(PATIENCE)).unwrap();
    stream.set_write_timeout(Some(PATIENCE)).unwrap();
    stream
}

/// One HTTP request; answers the status code, the head and the body.
fn get(port: u16, target: &str) -> (u16, String, Vec<u8>) {
    let mut stream = connect(port);
    write!(
        stream,
        "GET {target} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n\r\n"
    )
    .unwrap();
    stream.flush().unwrap();
    let mut response = Vec::new();
    stream.read_to_end(&mut response).unwrap();
    let split = response
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .unwrap_or_else(|| panic!("no head in {:?}", String::from_utf8_lossy(&response)));
    let head = String::from_utf8_lossy(&response[..split]).into_owned();
    let status: u16 = head
        .split(' ')
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or_else(|| panic!("no status in {head:?}"));
    (status, head, response[split + 4..].to_vec())
}

/// The status code of one HTTP request, or `None` when the server refuses the connection or closes
/// it without an answer.
fn status_of(port: u16, target: &str) -> Option<u16> {
    let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).ok()?;
    stream.set_read_timeout(Some(PATIENCE)).ok()?;
    write!(
        stream,
        "GET {target} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n\r\n"
    )
    .ok()?;
    let mut response = Vec::new();
    stream.read_to_end(&mut response).ok()?;
    let head = String::from_utf8_lossy(&response);
    head.split(' ').nth(1)?.parse().ok()
}

/// Reads until the end of the HTTP head and answers it.
fn read_head(stream: &mut TcpStream) -> String {
    let mut head = Vec::new();
    let mut byte = [0u8; 1];
    while !head.ends_with(b"\r\n\r\n") {
        let n = stream.read(&mut byte).unwrap();
        assert_ne!(n, 0, "connection closed inside the head: {head:?}");
        head.push(byte[0]);
    }
    String::from_utf8_lossy(&head).into_owned()
}

/// Opens a WebSocket on `/ws` with the token (RFC 6455 opening handshake with the key of
/// section 1.3) and reads its first frame, the push `session.attached` of a new session (slice
/// WS-E9.0).
fn upgrade(port: u16, token: &str) -> TcpStream {
    let (stream, attached) = upgrade_presenting(port, token, None);
    assert!(attached.contains("\"resumed\":false"), "{attached}");
    stream
}

/// Opens a WebSocket on `/ws` with the token and, when given, a session id as the `session`
/// query parameter (slice WS-E9.0); answers the stream and its first frame, the push
/// `session.attached`.
fn upgrade_presenting(port: u16, token: &str, session: Option<&str>) -> (TcpStream, String) {
    let mut stream = connect(port);
    let presented = session.map_or(String::new(), |id| format!("&session={id}"));
    write!(
        stream,
        "GET /ws?token={token}{presented} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\nSec-WebSocket-Version: 13\r\n\r\n"
    )
    .unwrap();
    stream.flush().unwrap();
    let head = read_head(&mut stream);
    assert!(
        head.starts_with("HTTP/1.1 101 Switching Protocols"),
        "{head}"
    );
    assert!(
        head.contains("Sec-WebSocket-Accept: s3pPLMBiTxaQ9kYGzzhZRbK+xOo="),
        "{head}"
    );
    let attached = read_text(&mut stream);
    assert!(
        attached.contains("\"event\":\"session.attached\""),
        "the first frame is not session.attached"
    );
    (stream, attached)
}

/// How many rows of a `diag.processes` reply are sessions' front processes: named `session <n>`,
/// a number and nothing after it (an evaluator's turn is `session <n> evaluations`).
fn session_rows(reply: &str) -> usize {
    process_rows(reply)
        .iter()
        .filter(|(_, name, _, _)| {
            name.as_deref().is_some_and(|n| {
                n.strip_prefix("session ").is_some_and(|rest| {
                    !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit())
                })
            })
        })
        .count()
}

/// Sends one masked client frame (clients must mask, section 5.1).
fn send_frame(stream: &mut TcpStream, opcode: u8, payload: &[u8]) {
    let mask = [0x37, 0xfa, 0x21, 0x3d];
    let mut frame = vec![0x80 | opcode];
    match payload.len() {
        n if n < 126 => frame.push(0x80 | n as u8),
        n if n < 65_536 => {
            frame.push(0x80 | 126);
            frame.extend_from_slice(&(n as u16).to_be_bytes());
        }
        n => {
            frame.push(0x80 | 127);
            frame.extend_from_slice(&(n as u64).to_be_bytes());
        }
    }
    frame.extend_from_slice(&mask);
    frame.extend(
        payload
            .iter()
            .enumerate()
            .map(|(i, byte)| byte ^ mask[i % 4]),
    );
    stream.write_all(&frame).unwrap();
    stream.flush().unwrap();
}

fn send_text(stream: &mut TcpStream, text: &str) {
    send_frame(stream, 1, text.as_bytes());
}

/// Reads one unmasked server frame; answers its opcode and payload.
fn read_frame(stream: &mut TcpStream) -> (u8, Vec<u8>) {
    let mut header = [0u8; 2];
    stream.read_exact(&mut header).unwrap();
    assert_eq!(header[0] & 0x80, 0x80, "server frames are final here");
    assert_eq!(header[1] & 0x80, 0, "server frames are not masked");
    let length = match header[1] & 0x7f {
        126 => {
            let mut extended = [0u8; 2];
            stream.read_exact(&mut extended).unwrap();
            usize::from(u16::from_be_bytes(extended))
        }
        127 => {
            let mut extended = [0u8; 8];
            stream.read_exact(&mut extended).unwrap();
            usize::try_from(u64::from_be_bytes(extended)).unwrap()
        }
        short => usize::from(short),
    };
    let mut payload = vec![0u8; length];
    stream.read_exact(&mut payload).unwrap();
    (header[0] & 0x0f, payload)
}

fn read_text(stream: &mut TcpStream) -> String {
    let (opcode, payload) = read_frame(stream);
    assert_eq!(opcode, 1, "expected a text frame, got {payload:?}");
    String::from_utf8(payload).unwrap()
}

/// Whether the server ended the WebSocket without another reply: an orderly close frame (status
/// 1000) and then the end of the stream, or the end at once. Since slice WS-E9.0 a session that
/// ends — the server stopped, the session's task cancelled — closes its connection with a close
/// frame (`ToolSession >> finish`). A text or binary frame is a reply: `false`.
fn ends_without_a_reply(stream: &mut TcpStream) -> bool {
    let mut first = [0u8; 1];
    match stream.read(&mut first) {
        Ok(0) | Err(_) => return true,
        Ok(_) => {}
    }
    if first[0] & 0x0f != 8 {
        return false;
    }
    let mut length = [0u8; 1];
    if stream.read_exact(&mut length).is_err() {
        return true;
    }
    let mut payload = vec![0u8; usize::from(length[0] & 0x7f)];
    if stream.read_exact(&mut payload).is_err() {
        return true;
    }
    assert!(
        payload.len() < 2 || payload[..2] == 1000u16.to_be_bytes(),
        "a close frame with another status: {payload:?}"
    );
    let mut byte = [0u8; 1];
    matches!(stream.read(&mut byte), Ok(0) | Err(_))
}

/// Reads text frames until `done` holds for the frames read so far, or `most` frames arrived
/// (server push and replies come in no fixed order); answers the frames.
fn read_texts_until(
    stream: &mut TcpStream,
    most: usize,
    done: impl Fn(&[String]) -> bool,
) -> Vec<String> {
    let mut frames = Vec::new();
    while frames.len() < most && !done(&frames) {
        frames.push(read_text(stream));
    }
    frames
}

/// [`read_text`] with a deadline: `None` when no frame has started by `deadline` (a frame that
/// has started is read whole).
fn read_text_by(stream: &mut TcpStream, deadline: Instant) -> Option<String> {
    let wait = deadline.saturating_duration_since(Instant::now());
    stream
        .set_read_timeout(Some(wait.max(Duration::from_millis(1))))
        .unwrap();
    let mut first = [0u8; 1];
    let started = match stream.peek(&mut first) {
        Ok(n) => n > 0,
        Err(error)
            if matches!(
                error.kind(),
                std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
            ) =>
        {
            false
        }
        Err(error) => panic!("reading a frame: {error}"),
    };
    stream.set_read_timeout(Some(PATIENCE)).unwrap();
    started.then(|| read_text(stream))
}

#[test]
fn serves_the_page_with_the_token_and_evaluates_over_the_websocket() {
    let Some(image) = kernel("roundtrip") else {
        return;
    };
    let server = Server::start(&image, &[]);
    let (port, token) = (server.port, server.token.clone());

    // The page opens only with the token; the assets are public; the rest is refused.
    let (status, head, _) = get(port, "/");
    assert_eq!(status, 403, "{head}");
    let (status, head, body) = get(port, &format!("/?token={token}"));
    assert_eq!(status, 200, "{head}");
    assert!(
        head.contains("Content-Type: text/html; charset=utf-8"),
        "{head}"
    );
    assert!(
        head.contains("Content-Security-Policy: default-src 'self'"),
        "{head}"
    );
    assert!(head.contains("Cache-Control: no-store"), "{head}");
    assert!(head.contains("X-Content-Type-Options: nosniff"), "{head}");
    assert!(
        body.starts_with(b"<!doctype html>"),
        "{:?}",
        String::from_utf8_lossy(&body)
    );
    assert!(body.windows(14).any(|w| w == b"<mt-transcript"));
    assert!(contains(&body, b"<mt-browser"));
    assert!(contains(&body, b"class=\"mt-menu\" role=\"tablist\""));
    let (status, head, _) = get(port, "/web/mt-browser.js");
    assert_eq!(status, 200, "{head}");
    assert!(
        head.contains("Content-Type: text/javascript; charset=utf-8"),
        "{head}"
    );
    let (status, head, body) = get(port, "/web/app.js");
    assert_eq!(status, 200, "{head}");
    assert!(
        head.contains("Content-Type: text/javascript; charset=utf-8"),
        "{head}"
    );
    assert_eq!(body, std::fs::read(repo_root().join("web/app.js")).unwrap());
    let (status, _, _) = get(port, "/web/style.css");
    assert_eq!(status, 200);
    let (status, _, _) = get(port, "/nope");
    assert_eq!(status, 404);
    let (status, _, _) = get(port, "/ws");
    assert_eq!(status, 403);
    let (status, _, _) = get(port, &format!("/ws?token={token}"));
    assert_eq!(status, 400);

    // One WebSocket: subscribe to the transcript, evaluate, see the output and the result.
    let mut socket = upgrade(port, &token);
    send_text(
        &mut socket,
        r#"{"id": 1, "op": "transcript.subscribe", "args": {}}"#,
    );
    let reply = read_text(&mut socket);
    assert!(reply.contains("\"id\":1"), "{reply}");
    assert!(reply.contains("\"result\":true"), "{reply}");
    send_text(
        &mut socket,
        r#"{"id": 2, "op": "eval.evaluate", "args": {"source": "Transcript show: 'hi'. 3 + 4"}}"#,
    );
    // The reply comes from the session's task at once; the transcript text is a one-way message
    // to the `Transcript` service actor, whose turn puts it on the session's `SharedQueue`
    // (ADR-017 J), so the `transcript.output` event follows within a poll slice, in either order.
    let frames = read_texts_until(&mut socket, 4, |frames| {
        frames.iter().any(|f| f.contains("\"id\":2"))
            && frames
                .iter()
                .any(|f| f.contains("\"event\":\"transcript.output\""))
    });
    let reply = frames
        .iter()
        .find(|f| f.contains("\"id\":2"))
        .unwrap_or_else(|| panic!("no reply to the evaluation in {frames:?}"));
    assert!(reply.contains("\"printString\":\"7\""), "{reply}");
    assert!(reply.contains("\"className\":\"SmallInteger\""), "{reply}");
    let event = frames
        .iter()
        .find(|f| f.contains("\"event\":\"transcript.output\""))
        .unwrap_or_else(|| panic!("no transcript event in {frames:?}"));
    assert!(event.contains("\"text\":\"hi\""), "{event}");
    send_text(
        &mut socket,
        r#"{"id": 3, "op": "eval.evaluate", "args": {"source": "1 / 0"}}"#,
    );
    let reply = read_text(&mut socket);
    assert!(reply.contains("\"id\":3"), "{reply}");
    assert!(reply.contains("\"tag\":\"evaluationFailed\""), "{reply}");
    send_text(
        &mut socket,
        r#"{"id": 4, "op": "session.ping", "args": {}}"#,
    );
    assert!(read_text(&mut socket).contains("\"result\":\"pong\""));

    // The browser's reflection: one method source with its category and primitive.
    send_text(
        &mut socket,
        r#"{"id": 5, "op": "code.source", "args": {"class": "Integer", "side": "instance", "selector": "+"}}"#,
    );
    let reply = read_text(&mut socket);
    assert!(reply.contains("\"id\":5"), "{reply}");
    assert!(reply.contains("\"source\":\"+ aNumber"), "{reply}");
    assert!(reply.contains("\"category\":\"arithmetic\""), "{reply}");
    assert!(
        reply.contains("\"primitive\":\"integerArithmetic\""),
        "{reply}"
    );
    send_text(
        &mut socket,
        r#"{"id": 6, "op": "code.class", "args": {"name": "NoSuchClassAnywhere"}}"#,
    );
    let reply = read_text(&mut socket);
    assert!(reply.contains("\"tag\":\"notFound\""), "{reply}");

    // A second tab works while the first is open: the server serves connections in turn.
    let (status, _, _) = get(port, &format!("/?token={token}"));
    assert_eq!(status, 200);
    let mut second = upgrade(port, &token);
    send_text(
        &mut second,
        r#"{"id": 1, "op": "eval.evaluate", "args": {"source": "6 * 7"}}"#,
    );
    assert!(read_text(&mut second).contains("\"printString\":\"42\""));

    // An orderly close is answered with a close frame.
    send_frame(&mut socket, 8, &1000u16.to_be_bytes());
    let (opcode, payload) = read_frame(&mut socket);
    assert_eq!(opcode, 8);
    assert_eq!(payload, 1000u16.to_be_bytes());
    drop(second);

    // Nothing but the URL and the hint reached standard output: the transcript went to the
    // browser session only, and the token was printed once.
    let (rest, err) = server.finish();
    assert_eq!(rest, "", "unexpected standard output: {rest}");
    assert!(
        !err.contains(&token),
        "the token leaked to standard error: {err}"
    );
    let _ = std::fs::remove_dir_all(image.parent().unwrap());
}

/// The exit criterion of ADR-011 I (WS-E): two tabs evaluate concurrently — a long evaluation
/// blocks its own connection only — and `diag.processes` lists both connection tasks while the
/// long one runs.
#[test]
fn serves_two_tabs_concurrently_and_lists_both_connection_tasks() {
    let Some(image) = kernel("two-tabs") else {
        return;
    };
    let server = Server::start(&image, &[]);
    let (port, token) = (server.port, server.token.clone());
    let mut long = upgrade(port, &token);
    let mut short = upgrade(port, &token);

    // A long evaluation in the first tab: a plain busy loop with no yield point of its own, so
    // only the scheduler's quantum lets the other connection run.
    send_text(
        &mut long,
        r#"{"id": 1, "op": "eval.evaluate", "args": {"source": "[ 1 to: 500000 do: [:i | i * i ] ] value. 'long done'"}}"#,
    );
    let started = Instant::now();
    // A short one in the second tab is answered meanwhile.
    send_text(
        &mut short,
        r#"{"id": 1, "op": "eval.evaluate", "args": {"source": "6 * 7"}}"#,
    );
    let reply = read_text(&mut short);
    assert!(reply.contains("\"printString\":\"42\""), "{reply}");
    let short_answered = started.elapsed();

    // The processes tool, asked from the second tab while the first computes, lists both
    // sessions' front processes (`session <n>`, slice WS-E9.0), the listener actor's turn (`web
    // server`, ADR-017 J) and the ledger counts.
    send_text(
        &mut short,
        r#"{"id": 2, "op": "diag.processes", "args": {}}"#,
    );
    let reply = read_text(&mut short);
    assert!(reply.contains("\"id\":2"), "{reply}");
    assert!(reply.contains("\"processes\":["), "{reply}");
    assert!(reply.contains("\"name\":\"web server\""), "{reply}");
    assert!(
        session_rows(&reply) >= 2,
        "expected both sessions' front processes in {reply}"
    );
    assert!(reply.contains("\"state\":\"running\""), "{reply}");
    assert!(reply.contains("\"ledger\":{"), "{reply}");
    assert!(reply.contains("\"children\":"), "{reply}");
    assert!(reply.contains("\"sharedStorages\":"), "{reply}");
    send_text(
        &mut short,
        r#"{"id": 3, "op": "lifecycle.self", "args": {}}"#,
    );
    let reply = read_text(&mut short);
    assert!(reply.contains("\"name\":\"session "), "{reply}");
    assert!(reply.contains("\"priority\":"), "{reply}");

    // The long evaluation finishes afterwards, on its own connection.
    let reply = read_text(&mut long);
    assert!(reply.contains("\"id\":1"), "{reply}");
    assert!(reply.contains("'long done'"), "{reply}");
    let long_answered = started.elapsed();
    assert!(
        short_answered < long_answered,
        "the short evaluation ({short_answered:?}) was not answered before the long one ({long_answered:?})"
    );

    // Closing one tab leaves the other serving.
    drop(long);
    send_text(&mut short, r#"{"id": 4, "op": "session.ping", "args": {}}"#);
    assert!(read_text(&mut short).contains("\"result\":\"pong\""));
    let (rest, err) = server.finish();
    assert_eq!(rest, "", "unexpected standard output: {rest}");
    assert!(
        !err.contains(&token),
        "the token leaked to standard error: {err}"
    );
    let _ = std::fs::remove_dir_all(image.parent().unwrap());
}

#[test]
fn serves_the_assets_from_a_directory() {
    let Some(image) = kernel("assets-dir") else {
        return;
    };
    let web = repo_root().join("web");
    let dir = image.with_file_name("web");
    std::fs::create_dir_all(&dir).unwrap();
    for name in [
        "index.html",
        "app.js",
        "mt-transcript.js",
        "mt-workspace.js",
        "mt-browser.js",
        "mt-changes.js",
        "mt-processes.js",
        "mt-regions.js",
        "mt-inspector.js",
        "mt-system.js",
        "mt-approvals.js",
        "style.css",
    ] {
        std::fs::copy(web.join(name), dir.join(name)).unwrap();
    }
    let marker = "/* served from disk */";
    let mut style = std::fs::read_to_string(dir.join("style.css")).unwrap();
    style.push_str(marker);
    std::fs::write(dir.join("style.css"), &style).unwrap();
    // A file outside the asset table is never served, whatever the directory holds.
    std::fs::write(dir.join("secret.txt"), b"not an asset").unwrap();

    let server = Server::start(&image, &["--assets-dir", dir.to_str().unwrap()]);
    let (port, token) = (server.port, server.token.clone());
    let (status, _, body) = get(port, "/web/style.css");
    assert_eq!(status, 200);
    assert_eq!(body, style.as_bytes());
    let (status, _, body) = get(port, &format!("/?token={token}"));
    assert_eq!(status, 200);
    assert_eq!(body, std::fs::read(web.join("index.html")).unwrap());
    let (status, _, _) = get(port, "/web/secret.txt");
    assert_eq!(status, 404);
    let (status, _, _) = get(port, "/secret.txt");
    assert_eq!(status, 404);
    // Edits are picked up on the next request: no rebuild, no restart.
    std::fs::write(dir.join("style.css"), b"body { color: red }").unwrap();
    let (status, _, body) = get(port, "/web/style.css");
    assert_eq!(status, 200);
    assert_eq!(body, b"body { color: red }");
    // A missing file is this connection's error, not the server's end.
    std::fs::remove_file(dir.join("style.css")).unwrap();
    let (status, _, _) = get(port, "/web/style.css");
    assert_eq!(status, 500);
    let (status, _, _) = get(port, "/web/app.js");
    assert_eq!(status, 200);
    let (rest, _) = server.finish();
    assert_eq!(rest, "");

    let missing = manytalk()
        .args([
            "serve",
            "--image",
            image.to_str().unwrap(),
            "--assets-dir",
            dir.join("absent").to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert_eq!(missing.status.code(), Some(1));
    assert!(
        String::from_utf8_lossy(&missing.stderr).contains("cannot use --assets-dir"),
        "{}",
        String::from_utf8_lossy(&missing.stderr)
    );
    let _ = std::fs::remove_dir_all(image.parent().unwrap());
}

/// Whether nothing accepts connections on `port` any more.
fn refuses_connections(port: u16) -> bool {
    TcpStream::connect_timeout(
        &(Ipv4Addr::LOCALHOST, port).into(),
        Duration::from_millis(500),
    )
    .is_err()
}

/// The clean stop of ADR-008 (decided in M3, ADR-017 J): with standard input a pipe, a line
/// `stop` sends `#stop` to the listener actor; the connection tasks are cancelled, the listener
/// closed, the actor terminates and the command exits 0 — and an open WebSocket is closed.
#[test]
fn a_stop_line_on_standard_input_stops_the_server_cleanly() {
    let Some(image) = kernel("stop-line") else {
        return;
    };
    let mut server = Server::start_with(&image, &[], true);
    let (port, token) = (server.port, server.token.clone());
    let mut socket = upgrade(port, &token);
    send_text(
        &mut socket,
        r#"{"id": 1, "op": "session.ping", "args": {}}"#,
    );
    assert!(read_text(&mut socket).contains("\"result\":\"pong\""));
    let mut stdin = server.stdin.take().unwrap();
    writeln!(stdin, "something else").unwrap();
    writeln!(stdin, "stop").unwrap();
    stdin.flush().unwrap();
    let (status, rest, err) = server.wait_for_exit();
    assert_eq!(status.code(), Some(0), "stderr: {err}");
    assert_eq!(rest, "", "unexpected standard output: {rest}");
    assert!(err.contains("manytalk serve: stopped"), "{err}");
    assert!(
        err.contains("type stop"),
        "the hint for another line: {err}"
    );
    assert!(
        !err.contains(&token),
        "the token leaked to standard error: {err}"
    );
    // The session's task was cancelled with the others: its socket is closed, with a close
    // frame since slice WS-E9.0.
    assert!(ends_without_a_reply(&mut socket));
    assert!(refuses_connections(port));
    drop(stdin);
    let _ = std::fs::remove_dir_all(image.parent().unwrap());
}

/// The end of standard input (a pipe closed by the supervising program) stops the server the
/// same way.
#[test]
fn the_end_of_standard_input_stops_the_server_cleanly() {
    let Some(image) = kernel("stop-eof") else {
        return;
    };
    let mut server = Server::start_with(&image, &[], true);
    let port = server.port;
    let (status, _, _) = get(port, "/web/style.css");
    assert_eq!(status, 200);
    drop(server.stdin.take());
    let (status, rest, err) = server.wait_for_exit();
    assert_eq!(status.code(), Some(0), "stderr: {err}");
    assert_eq!(rest, "");
    assert!(err.contains("manytalk serve: stopped"), "{err}");
    assert!(refuses_connections(port));
    let _ = std::fs::remove_dir_all(image.parent().unwrap());
}

/// The `server.stop` operation stops the server from the page (ADR-008, ADR-017 J): it answers
/// first, then the connection closes and the command exits 0. Standard input at `/dev/null`
/// would never have stopped it.
#[test]
fn the_server_stop_operation_stops_the_server_cleanly() {
    let Some(image) = kernel("stop-op") else {
        return;
    };
    let server = Server::start(&image, &[]);
    let (port, token) = (server.port, server.token.clone());
    // A server whose standard input is /dev/null keeps serving.
    std::thread::sleep(Duration::from_millis(500));
    let (status, _, _) = get(port, &format!("/?token={token}"));
    assert_eq!(status, 200);
    let mut socket = upgrade(port, &token);
    // Work an evaluation leaves parked for good — two actors in a request cycle (§15.9.1) — does
    // not keep the server from stopping cleanly, although it is a deadlock once the listener is
    // gone.
    send_text(
        &mut socket,
        r#"{"id": 8, "op": "eval.evaluate", "args": {"source": "| a b | a := (Actor spawn: ActorTestRecorder with: (ActorSpec named: 'cycleA')) reference. b := (Actor spawn: ActorTestRecorder with: (ActorSpec named: 'cycleB')) reference. a send: #relayTo: with: b. 'cycle'"}}"#,
    );
    assert!(read_text(&mut socket).contains("'cycle'"));
    send_text(&mut socket, r#"{"id": 9, "op": "server.stop", "args": {}}"#);
    let reply = read_text(&mut socket);
    assert!(reply.contains("\"id\":9"), "{reply}");
    assert!(reply.contains("\"result\":true"), "{reply}");
    let (status, rest, err) = server.wait_for_exit();
    assert_eq!(status.code(), Some(0), "stderr: {err}");
    assert_eq!(rest, "");
    assert!(err.contains("manytalk serve: stopped"), "{err}");
    assert!(ends_without_a_reply(&mut socket));
    assert!(refuses_connections(port));
    let _ = std::fs::remove_dir_all(image.parent().unwrap());
}

/// Work an evaluation leaves parked for good — two actors in a request cycle (§15.9.1) — is not a
/// deadlock while the listener serves, under either executor: the server keeps serving, beside a
/// process that waits at a `SharedQueue` that nobody serves, too (ADR-011, "A queue's wait"; ADR-017
/// J; ADR-011 A.1–A.2). WS-K4: the reference executor could report one while the listener's
/// accept was being handed over from the blocking-service pool (§27.1), and the server exited.
/// That window lasts about a microsecond, so this test only watches the server for a while; the
/// regression tests that hold it open are `mt-sched`'s
/// (`a_completion_handed_over_to_its_process_is_never_a_deadlock` and its stress form).
#[test]
fn an_actor_cycle_an_evaluation_leaves_does_not_end_the_server() {
    let Some(image) = kernel("cycle-watch") else {
        return;
    };
    for extra in [&["--reference"][..], &["--workers", "2"][..]] {
        let mut server = Server::start(&image, extra);
        let (port, token) = (server.port, server.token.clone());
        let mut socket = upgrade(port, &token);
        send_text(
            &mut socket,
            r#"{"id": 1, "op": "eval.evaluate", "args": {"source": "| a b | a := (Actor spawn: ActorTestRecorder with: (ActorSpec named: 'cycleA')) reference. b := (Actor spawn: ActorTestRecorder with: (ActorSpec named: 'cycleB')) reference. a send: #relayTo: with: b. [ (SharedQueue new: 1) next ] future. 'cycle'"}}"#,
        );
        assert!(read_text(&mut socket).contains("'cycle'"));
        // Its connection task ends with the socket: the listener's accept is then the only
        // service operation left, completing every 250 ms or at each connection.
        drop(socket);
        let watched = Instant::now() + Duration::from_secs(3);
        let mut served = 0;
        while Instant::now() < watched {
            // A request the server does not answer: it exited, or is about to.
            let status = status_of(port, "/web/style.css");
            if status != Some(200) {
                let deadline = Instant::now() + Duration::from_secs(5);
                while server.child.try_wait().unwrap().is_none() && Instant::now() < deadline {
                    std::thread::sleep(Duration::from_millis(20));
                }
                let exited = server.child.try_wait().unwrap();
                let (_, err) = server.finish();
                panic!(
                    "{extra:?}: request {} answered {status:?}; the server's exit status: \
                     {exited:?}; standard error: {err}",
                    served + 1
                );
            }
            served += 1;
            std::thread::sleep(Duration::from_millis(200));
        }
        let (rest, err) = server.finish();
        assert_eq!(rest, "", "{extra:?}");
        assert!(!err.contains("deadlock"), "{extra:?}: {err}");
    }
    let _ = std::fs::remove_dir_all(image.parent().unwrap());
}

/// The actor inspector's operations (ADR-017 J, §31.1): `diag.actors` lists the system services
/// and the listener actor, `diag.waitChains` the known wait chains — the listener's turn waits
/// on its accept, an unknown edge.
#[test]
fn the_actor_diagnostics_list_the_services_and_the_listener() {
    let Some(image) = kernel("diag-actors") else {
        return;
    };
    let server = Server::start(&image, &[]);
    let (port, token) = (server.port, server.token.clone());
    let mut socket = upgrade(port, &token);
    send_text(&mut socket, r#"{"id": 1, "op": "diag.actors", "args": {}}"#);
    let reply = read_text(&mut socket);
    assert!(reply.contains("\"id\":1"), "{reply}");
    for name in ["Transcript", "SystemChangeNotifier", "web server"] {
        assert!(
            reply.contains(&format!("\"name\":\"{name}\"")),
            "{name} missing in {reply}"
        );
    }
    assert!(reply.contains("\"state\":\"accepting\""), "{reply}");
    assert!(reply.contains("\"capacity\":1024"), "{reply}");
    assert!(reply.contains("\"referenceHash\":"), "{reply}");
    // Bounded, with the totals: the actors that exist, the terminated ones among them, the
    // reclaimed ones (counted, not listed) and the table's capacity (ADR-017, M4 slice 0).
    assert!(reply.contains("\"total\":"), "{reply}");
    assert!(reply.contains("\"terminated\":"), "{reply}");
    assert!(reply.contains("\"reclaimed\":"), "{reply}");
    assert!(reply.contains("\"capacity\":4096"), "{reply}");
    // The listener's turn parks on its next accept only after it has handed this connection to a
    // connection task, which may answer before the turn is back in `accept`: ask until the
    // listener's chain is listed (a chain that never appears still fails the test).
    let mut seen = None;
    for attempt in 0..50 {
        send_text(
            &mut socket,
            &format!(
                r#"{{"id": {}, "op": "diag.waitChains", "args": {{"limit": 10}}}}"#,
                10 + attempt
            ),
        );
        let reply = read_text(&mut socket);
        assert!(
            reply.contains(&format!("\"id\":{}", 10 + attempt)),
            "{reply}"
        );
        if reply.contains("\"actor\":\"web server\"") {
            seen = Some(reply);
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let reply = seen.unwrap_or_else(|| panic!("the listener's wait chain never appeared"));
    assert!(reply.contains("\"cycles\":0"), "{reply}");
    assert!(reply.contains("\"cycle\":false"), "{reply}");
    assert!(reply.contains("\"actor\":\"web server\""), "{reply}");
    assert!(reply.contains("\"known\":false"), "{reply}");
    // The listener's turn is a process named after the actor (ADR-017 A4.1).
    send_text(
        &mut socket,
        r#"{"id": 3, "op": "diag.processes", "args": {}}"#,
    );
    let reply = read_text(&mut socket);
    assert!(reply.contains("\"name\":\"web server\""), "{reply}");
    let (rest, err) = server.finish();
    assert_eq!(rest, "");
    assert!(
        !err.contains(&token),
        "the token leaked to standard error: {err}"
    );
    let _ = std::fs::remove_dir_all(image.parent().unwrap());
}

/// The region and lease inspector (ADR-018 K): `lifecycle.regions` describes the region a tab's
/// evaluation answered — its kind, its registrations, nothing lent —, and since M5 a shared region
/// (ADR-019 J.9) as its manager sees it in that tab and as any holder sees it in a second tab;
/// `diag.grants`, asked from the second tab while the first tab's evaluation holds a task scope
/// open, lists that scope with its owner, the turn of the first tab's evaluator actor (slice
/// WS-E9.0); once the evaluation has answered, it is gone.
#[test]
fn the_region_inspector_shows_regions_and_structured_diagnostics() {
    let Some(image) = kernel("regions") else {
        return;
    };
    let server = Server::start(&image, &[]);
    let (port, token) = (server.port, server.token.clone());
    let (mut owner, attached) = upgrade_presenting(port, &token, None);
    let evaluator = json_string(&attached, "evaluator").expect("the owner's evaluator");
    let mut observer = upgrade(port, &token);

    send_text(
        &mut owner,
        r#"{"id": 1, "op": "eval.evaluate", "args": {"source": "| region box items | region := OwnedRegion create. box := region allocateDuring: [ Array new: 4 ]. items := region allocateDuring: [ Array new: 8 ]. region registerSubregionContaining: { box }. region registerRangeOf: items from: 1 length: 4. region"}}"#,
    );
    let reply = read_text(&mut owner);
    assert!(reply.contains("\"className\":\"OwnedRegion\""), "{reply}");
    send_text(
        &mut owner,
        r#"{"id": 2, "op": "lifecycle.regions", "args": {}}"#,
    );
    let reply = read_text(&mut owner);
    assert!(reply.contains("\"kept\":1"), "{reply}");
    assert!(reply.contains("\"owner\":true"), "{reply}");
    assert!(reply.contains("\"kind\":\"owned\""), "{reply}");
    assert!(reply.contains("\"kind\":\"subregion\""), "{reply}");
    assert!(reply.contains("\"kind\":\"range\""), "{reply}");
    assert!(reply.contains("\"target\":\"Array\""), "{reply}");
    assert!(reply.contains("\"grants\":[]"), "{reply}");

    // Shared regions (ADR-019 J.9): the one the owner's task creates is kept beside the owned one
    // and described as its manager sees it; one another process created — a future's — is kept by
    // the observer's session as any holder sees it, without id, registrations or grants.
    send_text(
        &mut owner,
        r#"{"id": 5, "op": "eval.evaluate", "args": {"source": "| shared | shared := SharedRegion create. shared registerSubregionContaining: { shared allocateDuring: [ Array new: 2 ] }. shared"}}"#,
    );
    let reply = read_text(&mut owner);
    assert!(reply.contains("\"className\":\"SharedRegion\""), "{reply}");
    send_text(
        &mut owner,
        r#"{"id": 6, "op": "lifecycle.regions", "args": {}}"#,
    );
    let reply = read_text(&mut owner);
    assert!(reply.contains("\"kept\":2"), "{reply}");
    assert!(reply.contains("\"kind\":\"shared\""), "{reply}");
    assert!(reply.contains("\"managed\":true"), "{reply}");
    send_text(
        &mut observer,
        r#"{"id": 7, "op": "eval.evaluate", "args": {"source": "[ SharedRegion create ] future value"}}"#,
    );
    let reply = read_text(&mut observer);
    assert!(reply.contains("\"className\":\"SharedRegion\""), "{reply}");
    send_text(
        &mut observer,
        r#"{"id": 8, "op": "lifecycle.regions", "args": {}}"#,
    );
    let reply = read_text(&mut observer);
    assert!(reply.contains("\"kept\":1"), "{reply}");
    assert!(reply.contains("\"managed\":false"), "{reply}");
    assert!(reply.contains("\"id\":null"), "{reply}");
    assert!(reply.contains("\"registrations\":null"), "{reply}");
    send_text(
        &mut owner,
        r#"{"id": 3, "op": "lifecycle.self", "args": {}}"#,
    );
    let reply = read_text(&mut owner);
    let name = reply
        .split("\"name\":\"")
        .nth(1)
        .and_then(|rest| rest.split('"').next())
        .unwrap_or_else(|| panic!("no name in {reply}"))
        .to_string();
    assert!(name.starts_with("session "), "{reply}");
    assert_eq!(evaluator, format!("{name} evaluations"));

    // The owner's evaluation holds a task scope open while its child waits three seconds on the
    // monotonic clock (a loop written while a sleep in a served image ended only on the virtual
    // clock; since WS-K3 `SystemClock sleepMillis:` would do, see the last test); the observer
    // finds the scope under diagnostics, owned by the turn of the owner's evaluator actor.
    send_text(
        &mut owner,
        r#"{"id": 4, "op": "eval.evaluate", "args": {"source": "TaskScope run: [ :scope | scope fork: [ | until | until := SystemClock monotonicMillis + 3000. [ SystemClock monotonicMillis < until ] whileTrue: [ Processor yield ] ]. scope join ]. 'scope held'"}}"#,
    );
    let owned = format!("\"ownerName\":\"{evaluator}\"");
    let mut seen = None;
    for attempt in 0..50 {
        send_text(
            &mut observer,
            &format!(
                r#"{{"id": {}, "op": "diag.grants", "args": {{}}}}"#,
                10 + attempt
            ),
        );
        let reply = read_text(&mut observer);
        if reply.contains(&owned) {
            seen = Some(reply);
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let reply =
        seen.unwrap_or_else(|| panic!("the owner's scope never appeared under diag.grants"));
    assert!(reply.contains("\"kind\":\"scope\""), "{reply}");
    assert!(reply.contains("\"unsettled\":1"), "{reply}");
    assert!(reply.contains("\"leases\":{"), "{reply}");
    assert!(reply.contains("\"leasesCapacity\":16384"), "{reply}");
    assert!(reply.contains("\"aggregatesCapacity\":4096"), "{reply}");
    send_text(
        &mut observer,
        r#"{"id": 99, "op": "diag.grants", "args": {"limit": 0}}"#,
    );
    let reply = read_text(&mut observer);
    assert!(reply.contains("\"tag\":\"badRequest\""), "{reply}");

    // Once the evaluation has answered, the scope is gone.
    let reply = read_text(&mut owner);
    assert!(reply.contains("'scope held'"), "{reply}");
    send_text(
        &mut observer,
        r#"{"id": 100, "op": "diag.grants", "args": {}}"#,
    );
    let reply = read_text(&mut observer);
    assert!(!reply.contains(&owned), "{reply}");
    let (rest, err) = server.finish();
    assert_eq!(rest, "");
    assert!(
        !err.contains(&token),
        "the token leaked to standard error: {err}"
    );
    let _ = std::fs::remove_dir_all(image.parent().unwrap());
}

/// The provisional-attempts view (ADR-019 N; Foundation §31, §4.16.7): while one tab's evaluation
/// holds a transaction at a checkpoint inside its body — a `ScheduleScript` orders a second
/// checkpoint before it —, `diag.attempts` from a second tab lists the attempt parked there, with
/// two reads (the cell, and the state of the grants over the storage it wrote: ADR-019) and its
/// buffered write, `diag.processes` marks its process `inTransaction` and
/// `lifecycle.self` shows nothing of it; the second tab releases the hold by arriving at the
/// second checkpoint, the evaluation answers once the transaction has committed, and the attempt
/// is gone.
#[test]
fn the_provisional_attempts_view_lists_a_held_attempt_from_another_tab() {
    let Some(image) = kernel("attempts") else {
        return;
    };
    let server = Server::start(&image, &[]);
    let (port, token) = (server.port, server.token.clone());
    let mut owner = upgrade(port, &token);
    let mut observer = upgrade(port, &token);

    // The evaluation gives up after 30 s by uninstalling the script, which releases the hold.
    send_text(
        &mut owner,
        r#"{"id": 1, "op": "eval.evaluate", "args": {"source": "| cell script task until waited | cell := SharedStorage size: 1 initial: 0. script := ScheduleScript named: #servedAttempt. script checkpoint: #servedHeld for: 'servedAttempt'. script checkpoint: #servedReleased. script order: #servedReleased before: #servedHeld. script install. task := [ Processor activeProcess name: 'servedAttempt'. Transaction atomic: [ cell at: 1 put: (cell at: 1) + 1. Checkpoint reach: #servedHeld. cell at: 1 ] ] future. until := SystemClock monotonicMillis + 30000. waited := [ [ task isPending and: [ SystemClock monotonicMillis < until ] ] whileTrue: [ SystemClock sleepMillis: 20 ]. task isPending ] ensure: [ script uninstall ]. (waited ifTrue: [ 'timed out, ' ] ifFalse: [ '' ]), 'committed ', task value printString"}}"#,
    );
    let mut seen = None;
    let mut last = String::new();
    for attempt in 0..100 {
        send_text(
            &mut observer,
            &format!(
                r#"{{"id": {}, "op": "diag.attempts", "args": {{}}}}"#,
                10 + attempt
            ),
        );
        let reply = read_text(&mut observer);
        // The attempt is listed from its first read, a moment before it parks at the checkpoint:
        // wait for the parked state, not only for its name.
        if reply.contains("\"name\":\"servedAttempt\"") && reply.contains("\"state\":\"parked\"") {
            seen = Some(reply);
            break;
        }
        last = reply;
        std::thread::sleep(Duration::from_millis(50));
    }
    let reply = seen.unwrap_or_else(|| {
        panic!("the held attempt never appeared parked under diag.attempts: {last}")
    });
    for field in [
        "\"total\":1",
        "\"state\":\"parked\"",
        "\"waitKind\":\"checkpoint\"",
        "\"retries\":0",
        "\"reads\":2",
        "\"redo\":1",
        "\"undo\":0",
        "\"byState\":{\"parked\":1}",
    ] {
        assert!(reply.contains(field), "{field} missing in {reply}");
    }
    send_text(
        &mut observer,
        r#"{"id": 200, "op": "diag.processes", "args": {}}"#,
    );
    let reply = read_text(&mut observer);
    assert!(reply.contains("\"inTransaction\":true"), "{reply}");
    assert!(reply.contains("\"inTransaction\":false"), "{reply}");
    send_text(
        &mut observer,
        r#"{"id": 201, "op": "lifecycle.self", "args": {}}"#,
    );
    let reply = read_text(&mut observer);
    assert!(!reply.contains("ttempt"), "{reply}");
    send_text(
        &mut observer,
        r#"{"id": 202, "op": "diag.attempts", "args": {"limit": 0}}"#,
    );
    let reply = read_text(&mut observer);
    assert!(reply.contains("\"tag\":\"badRequest\""), "{reply}");

    // The release: the observer's own evaluation arrives at the checkpoint ordered first.
    send_text(
        &mut observer,
        r#"{"id": 203, "op": "eval.evaluate", "args": {"source": "Checkpoint reach: #servedReleased. 'released'"}}"#,
    );
    let reply = read_text(&mut observer);
    assert!(reply.contains("'released'"), "{reply}");
    let reply = read_text(&mut owner);
    assert!(reply.contains("'committed 1'"), "{reply}");
    send_text(
        &mut observer,
        r#"{"id": 204, "op": "diag.attempts", "args": {}}"#,
    );
    let reply = read_text(&mut observer);
    assert!(reply.contains("\"total\":0"), "{reply}");
    assert!(!reply.contains("servedAttempt"), "{reply}");
    let (rest, err) = server.finish();
    assert_eq!(rest, "");
    assert!(
        !err.contains(&token),
        "the token leaked to standard error: {err}"
    );
    let _ = std::fs::remove_dir_all(image.parent().unwrap());
}

/// Sleeps in a served image last their duration (ADR-011 notes "WS-K3"). `manytalk serve` runs
/// the reference executor on the monotonic clock: a task forked from the workspace that sleeps
/// 200 ms writes to the Transcript about 200 ms later, while the listener waits for a connection
/// and this tab's connection task for its next frame — on the virtual clock of `manytalk test`,
/// which advances only while no service operation is pending, it stayed parked until the server
/// stopped — and an evaluation that sleeps 200 ms answers after its sleep.
#[test]
fn a_forked_sleep_ends_in_real_time_while_the_listener_waits() {
    let Some(image) = kernel("sleep") else {
        return;
    };
    let server = Server::start(&image, &[]);
    let (port, token) = (server.port, server.token.clone());
    let mut socket = upgrade(port, &token);
    send_text(
        &mut socket,
        r#"{"id": 1, "op": "transcript.subscribe", "args": {}}"#,
    );
    assert!(read_text(&mut socket).contains("\"result\":true"));

    // The evaluation answers at once; its child writes after its sleep. Frames come in no fixed
    // order, and the virtual clock would never end the sleep: wait at most 20 s for both.
    let sent = Instant::now();
    send_text(
        &mut socket,
        r#"{"id": 2, "op": "eval.evaluate", "args": {"source": "| t | t := SystemClock monotonicMillis. Task execute: [ SystemClock sleepMillis: 200. Transcript show: 'slept ', (SystemClock monotonicMillis - t) printString ]. 'forked'"}}"#,
    );
    let deadline = sent + Duration::from_secs(20);
    let (mut reply, mut event) = (None, None);
    while reply.is_none() || event.is_none() {
        let frame = read_text_by(&mut socket, deadline).unwrap_or_else(|| {
            panic!("within 20 s: the reply {reply:?}, the forked task's output {event:?}")
        });
        if frame.contains("\"id\":2") {
            reply = Some(frame);
        } else if frame.contains("slept ") {
            event = Some((frame, sent.elapsed()));
        }
    }
    let reply = reply.unwrap();
    assert!(reply.contains("'forked'"), "{reply}");
    let (event, after) = event.unwrap();
    assert!(event.contains("\"event\":\"transcript.output\""), "{event}");
    let slept: u64 = event
        .split("slept ")
        .nth(1)
        .and_then(|rest| rest.split('"').next())
        .and_then(|millis| millis.parse().ok())
        .unwrap_or_else(|| panic!("no duration in {event}"));
    assert!(
        (200..5000).contains(&slept),
        "the child slept {slept} ms of 200: {event}"
    );
    assert!(after >= Duration::from_millis(200), "{after:?}");

    // An evaluation that sleeps answers after its sleep, and the listener goes on serving.
    let sent = Instant::now();
    send_text(
        &mut socket,
        r#"{"id": 3, "op": "eval.evaluate", "args": {"source": "| t | t := SystemClock monotonicMillis. SystemClock sleepMillis: 200. SystemClock monotonicMillis - t"}}"#,
    );
    let reply = read_text_by(&mut socket, sent + Duration::from_secs(20))
        .unwrap_or_else(|| panic!("the sleeping evaluation did not answer within 20 s"));
    let after = sent.elapsed();
    assert!(reply.contains("\"id\":3"), "{reply}");
    let slept: u64 = reply
        .split("\"printString\":\"")
        .nth(1)
        .and_then(|rest| rest.split('"').next())
        .and_then(|millis| millis.parse().ok())
        .unwrap_or_else(|| panic!("no duration in {reply}"));
    assert!(
        (200..5000).contains(&slept),
        "slept {slept} ms of 200: {reply}"
    );
    assert!(after >= Duration::from_millis(200), "{after:?}");
    let (status, _, _) = get(port, "/web/style.css");
    assert_eq!(status, 200);

    let (rest, err) = server.finish();
    assert_eq!(rest, "", "unexpected standard output: {rest}");
    assert!(
        !err.contains(&token),
        "the token leaked to standard error: {err}"
    );
    let _ = std::fs::remove_dir_all(image.parent().unwrap());
}

/// The number after the first `"epoch":` of a reply.
fn epoch_in(reply: &str) -> u64 {
    number_after(reply, "\"epoch\":")
}

/// The number after the first occurrence of `key` (a JSON key with its colon) in a reply.
fn number_after(reply: &str, key: &str) -> u64 {
    reply
        .split(key)
        .nth(1)
        .and_then(|rest| {
            rest.chars()
                .take_while(|c| c.is_ascii_digit())
                .collect::<String>()
                .parse()
                .ok()
        })
        .unwrap_or_else(|| panic!("no {key} in {reply}"))
}

/// The inspector over a real socket (ADR-021 D.3; slice WS-E8.3): the module is served,
/// `eval.evaluate` answers the handle of a value with state under `object`, `inspect.object`
/// describes the value on the same connection — its kind, class, hashes and descriptor, no object
/// ID unasked (§2.5) —, and a second connection, a session of its own, keeps nothing under that
/// handle (`notFound`). The protocol's other operations and refusals are `ToolSessionTest`'s.
#[test]
fn the_inspector_describes_an_evaluated_object_over_the_websocket() {
    let Some(image) = kernel("inspect") else {
        return;
    };
    let server = Server::start(&image, &[]);
    let (port, token) = (server.port, server.token.clone());
    let (status, head, body) = get(port, "/web/mt-inspector.js");
    assert_eq!(status, 200, "{head}");
    assert!(
        head.contains("Content-Type: text/javascript; charset=utf-8"),
        "{head}"
    );
    assert_eq!(
        body,
        std::fs::read(repo_root().join("web/mt-inspector.js")).unwrap()
    );

    let mut tab = upgrade(port, &token);
    send_text(
        &mut tab,
        r#"{"id": 1, "op": "eval.evaluate", "args": {"source": "3/4"}}"#,
    );
    let reply = read_text(&mut tab);
    assert!(reply.contains("\"className\":\"Fraction\""), "{reply}");
    let handle = number_after(&reply, "\"object\":");
    send_text(
        &mut tab,
        &format!(r#"{{"id": 2, "op": "inspect.object", "args": {{"ref": {handle}}}}}"#),
    );
    let reply = read_text(&mut tab);
    for field in [
        "\"id\":2",
        "\"kind\":\"value\"",
        "\"className\":\"Fraction\"",
        "\"isValue\":true",
        "\"retired\":false",
        "\"identityHash\":",
        "\"hash\":",
        "\"domain\":\"numeric\"",
        "\"fields\":[\"numerator\",\"denominator\"]",
    ] {
        assert!(reply.contains(field), "{field} missing in {reply}");
    }
    assert!(
        reply.contains(&format!("\"ref\":{handle}")),
        "the answer names its handle: {reply}"
    );
    assert_eq!(
        reply.matches("\"id\":").count(),
        1,
        "no object ID unasked: {reply}"
    );

    // Another tab is a session of its own: the handle names nothing there.
    let mut other = upgrade(port, &token);
    send_text(
        &mut other,
        &format!(r#"{{"id": 3, "op": "inspect.object", "args": {{"ref": {handle}}}}}"#),
    );
    let reply = read_text(&mut other);
    assert!(reply.contains("\"tag\":\"notFound\""), "{reply}");

    let (rest, err) = server.finish();
    assert_eq!(rest, "", "unexpected standard output: {rest}");
    assert!(
        !err.contains(&token),
        "the token leaked to standard error: {err}"
    );
    let _ = std::fs::remove_dir_all(image.parent().unwrap());
}

/// The browser's editing half for methods over real sockets (ADR-021 D.1, C.2, C.7; slice
/// WS-E8.1): a watcher subscribed to `code.changed`, a save round trip (the reply's shape, the
/// `#methodAdded` event, the source re-read with its epoch), a `#methodChanged` from the watcher's
/// own save, a stale save refused after that change and the deliberate overwrite with the epoch the
/// refusal answers (its `#methodChanged`), and the removal with its `#methodRemoved`. The
/// `compileFailed` reply, the `notFound` removal and the Tonel export are exercised over
/// `RecordingConnection` in `ToolSessionTest`. WS-E8.1 first saw this test's replies end their
/// connection with a 1002 close and suspected the string send path; the cause was
/// `WebSocketFrame class >> readFrom:timeout:` reading a client frame whose 16-bit extended
/// length is exactly 127 as a 64-bit one (fixed at the merge, 2026-10-24; the request sizes vary
/// with the epochs' digits, which made it look intermittent).
#[test]
fn the_browser_saves_a_method_and_refuses_a_stale_save_over_the_websocket() {
    let Some(image) = kernel("edit") else {
        return;
    };
    let server = Server::start(&image, &[]);
    let (port, token) = (server.port, server.token.clone());
    let mut editor = upgrade(port, &token);
    let mut watcher = upgrade(port, &token);
    send_text(
        &mut watcher,
        r#"{"id": 1, "op": "code.subscribe", "args": {}}"#,
    );
    assert!(read_text(&mut watcher).contains("\"result\":true"));

    // The save: compiled in the class's scope, installed, announced to the watcher.
    send_text(
        &mut editor,
        r#"{"id": 1, "op": "code.save", "args": {"class": "ToolSessionEditFixture", "side": "instance", "source": "servedSave\n\t^ #served", "category": "checks"}}"#,
    );
    let reply = read_text(&mut editor);
    for field in [
        "\"id\":1",
        "\"selector\":\"servedSave\"",
        "\"category\":\"checks\"",
        "\"epoch\":",
        "\"warnings\":[]",
    ] {
        assert!(reply.contains(field), "{field} missing in {reply}");
    }
    let event = read_text(&mut watcher);
    for field in [
        "\"event\":\"code.changed\"",
        "\"kind\":\"methodAdded\"",
        "\"class\":\"ToolSessionEditFixture\"",
        "\"side\":\"instance\"",
        "\"selector\":\"servedSave\"",
        "\"epoch\":",
    ] {
        assert!(event.contains(field), "{field} missing in {event}");
    }

    // The source re-read, with the epoch the page sends back on its save.
    send_text(
        &mut editor,
        r#"{"id": 2, "op": "code.source", "args": {"class": "ToolSessionEditFixture", "side": "instance", "selector": "servedSave"}}"#,
    );
    let reply = read_text(&mut editor);
    assert!(
        reply.contains("\"source\":\"servedSave\\n\\t^ #served\""),
        "{reply}"
    );
    assert!(reply.contains("\"category\":\"checks\""), "{reply}");
    let loaded = epoch_in(&reply);

    // The watcher changes the method meanwhile (and sees its own change announced to it).
    send_text(
        &mut watcher,
        r#"{"id": 2, "op": "code.save", "args": {"class": "ToolSessionEditFixture", "side": "instance", "source": "servedSave\n\t^ #changed", "category": "checks"}}"#,
    );
    assert!(read_text(&mut watcher).contains("\"id\":2"));
    assert!(
        read_text(&mut watcher).contains("\"kind\":\"methodChanged\""),
        "the watcher's own change is announced to it"
    );

    // The editor's save with the epoch it loaded is stale; with the epoch the refusal answers it
    // overwrites deliberately, and the watcher sees that change too.
    send_text(
        &mut editor,
        &format!(
            r#"{{"id": 3, "op": "code.save", "args": {{"class": "ToolSessionEditFixture", "side": "instance", "source": "servedSave\n\t^ #mine", "category": "checks", "epoch": {loaded}}}}}"#
        ),
    );
    let reply = read_text(&mut editor);
    assert!(reply.contains("\"tag\":\"stale\""), "{reply}");
    let now = epoch_in(&reply);
    assert!(now > loaded, "{reply}");
    send_text(
        &mut editor,
        &format!(
            r#"{{"id": 4, "op": "code.save", "args": {{"class": "ToolSessionEditFixture", "side": "instance", "source": "servedSave\n\t^ #mine", "category": "checks", "epoch": {now}}}}}"#
        ),
    );
    let reply = read_text(&mut editor);
    assert!(reply.contains("\"id\":4"), "{reply}");
    assert!(reply.contains("\"selector\":\"servedSave\""), "{reply}");
    assert!(
        read_text(&mut watcher).contains("\"kind\":\"methodChanged\""),
        "the overwrite is announced"
    );

    // The removal of the installed method, announced.
    send_text(
        &mut editor,
        r#"{"id": 6, "op": "code.removeMethod", "args": {"class": "ToolSessionEditFixture", "side": "instance", "selector": "servedSave"}}"#,
    );
    let reply = read_text(&mut editor);
    assert!(reply.contains("\"result\":{\"epoch\":"), "{reply}");
    assert!(
        read_text(&mut watcher).contains("\"kind\":\"methodRemoved\""),
        "the removal is announced"
    );

    let (rest, err) = server.finish();
    assert_eq!(rest, "", "unexpected standard output: {rest}");
    assert!(
        !err.contains(&token),
        "the token leaked to standard error: {err}"
    );
    let _ = std::fs::remove_dir_all(image.parent().unwrap());
}

/// A string field of a JSON object's text (`"key":"value"`, no escapes in the value), or `None`.
fn json_string(text: &str, key: &str) -> Option<String> {
    let marker = format!("\"{key}\":\"");
    let start = text.find(&marker)? + marker.len();
    Some(text[start..].split('"').next()?.to_string())
}

/// A non-negative integer field of a JSON object's text (`"key":123`), or `None`.
fn json_number(text: &str, key: &str) -> Option<u64> {
    let marker = format!("\"{key}\":");
    let start = text.find(&marker)? + marker.len();
    text[start..]
        .chars()
        .take_while(char::is_ascii_digit)
        .collect::<String>()
        .parse()
        .ok()
}

/// The rows of a `diag.processes` reply as `(pid, name, state, waitKind)`: the objects of its
/// `processes` array, whose values hold no bracket or brace.
fn process_rows(reply: &str) -> Vec<(u64, Option<String>, String, Option<String>)> {
    let marker = "\"processes\":[";
    let start = reply.find(marker).expect("a processes array") + marker.len();
    let end = start
        + reply[start..]
            .find(']')
            .expect("the end of the processes array");
    reply[start..end]
        .split('}')
        .filter_map(|row| {
            Some((
                json_number(row, "pid")?,
                json_string(row, "name"),
                json_string(row, "state")?,
                json_string(row, "waitKind"),
            ))
        })
        .collect()
}

/// `server.cancelConnection` over real sockets (ADR-021 D.5; slice WS-E8.4): one tab's long
/// evaluation is ended from a second tab, which finds the first tab's session under
/// `diag.processes` — its front process `session <n>` while its evaluator's turn is busy
/// evaluating (slice WS-E9.0) —, names the front process's pid, and gets `true`; the session
/// ends, its evaluation never answers, its connection closes (the session's `finish`, in the
/// task's `ensure:`, closes its evaluator and its connection, with a close frame), and the tab
/// connects again and evaluates. The second tab's own pid
/// is refused (`ownConnection`) and a pid no connection has is `notFound`; the server goes on
/// serving.
#[test]
fn a_tab_cancels_another_tabs_long_evaluation_and_that_tab_reconnects() {
    let Some(image) = kernel("cancel") else {
        return;
    };
    let server = Server::start(&image, &[]);
    let (port, token) = (server.port, server.token.clone());
    let mut long = upgrade(port, &token);
    let mut other = upgrade(port, &token);
    send_text(
        &mut other,
        r#"{"id": 1, "op": "lifecycle.self", "args": {}}"#,
    );
    let me = json_string(&read_text(&mut other), "name").expect("this tab's connection name");
    send_text(
        &mut long,
        r#"{"id": 1, "op": "eval.evaluate", "args": {"source": "| t | t := SystemClock monotonicMillis. [ SystemClock monotonicMillis - t < 60000 ] whileTrue. 'not cancelled'"}}"#,
    );
    // The long tab's session, found by its front process's name while its evaluator's turn is
    // busy with the evaluation (no wait), and this tab's own pid.
    let deadline = Instant::now() + PATIENCE;
    let (target, own) = loop {
        send_text(
            &mut other,
            r#"{"id": 2, "op": "diag.processes", "args": {}}"#,
        );
        let rows = process_rows(&read_text(&mut other));
        let own = rows
            .iter()
            .find(|(_, name, _, _)| name.as_deref() == Some(me.as_str()))
            .map(|row| row.0);
        let front = rows.iter().find(|(_, name, _, _)| {
            name.as_deref().is_some_and(|n| {
                n.strip_prefix("session ")
                    .is_some_and(|rest| rest.chars().all(|c| c.is_ascii_digit()))
                    && n != me
            })
        });
        let busy = front.and_then(|(_, front_name, _, _)| {
            let evaluator = format!("{} evaluations", front_name.as_deref().unwrap_or(""));
            rows.iter().find(|(_, name, state, wait)| {
                name.as_deref() == Some(evaluator.as_str())
                    && (state == "runnable" || state == "running")
                    && wait.is_none()
            })
        });
        if let (Some(front), Some(_), Some(own)) = (front, busy, own) {
            break (front.0, own);
        }
        assert!(
            Instant::now() < deadline,
            "the long evaluation's task never showed busy: {rows:?}"
        );
    };
    send_text(
        &mut other,
        &format!(r#"{{"id": 3, "op": "server.cancelConnection", "args": {{"pid": {own}}}}}"#),
    );
    let reply = read_text(&mut other);
    assert!(reply.contains("\"tag\":\"ownConnection\""), "{reply}");
    send_text(
        &mut other,
        r#"{"id": 4, "op": "server.cancelConnection", "args": {"pid": 987654321}}"#,
    );
    let reply = read_text(&mut other);
    assert!(reply.contains("\"tag\":\"notFound\""), "{reply}");
    let cancelled_at = Instant::now();
    send_text(
        &mut other,
        &format!(r#"{{"id": 5, "op": "server.cancelConnection", "args": {{"pid": {target}}}}}"#),
    );
    let reply = read_text(&mut other);
    assert!(reply.contains("\"id\":5"), "{reply}");
    assert!(reply.contains("\"result\":true"), "{reply}");
    // The cancelled tab: no reply, the end of the connection.
    long.set_read_timeout(Some(PATIENCE)).unwrap();
    assert!(
        ends_without_a_reply(&mut long),
        "the cancelled evaluation answered"
    );
    assert!(
        cancelled_at.elapsed() < Duration::from_secs(30),
        "the cancellation took {:?}",
        cancelled_at.elapsed()
    );
    // The cancelled session's evaluator is closed with it: its evaluation leaves no turn behind.
    let deadline = Instant::now() + PATIENCE;
    loop {
        send_text(
            &mut other,
            r#"{"id": 7, "op": "server.evaluations", "args": {}}"#,
        );
        let reply = read_text(&mut other);
        if reply.contains("\"evaluations\":[]") {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "the cancelled session's evaluation still runs: {reply}"
        );
        std::thread::sleep(Duration::from_millis(50));
    }
    // The tab reconnects, as the page does, and is served.
    let mut again = upgrade(port, &token);
    send_text(
        &mut again,
        r#"{"id": 1, "op": "eval.evaluate", "args": {"source": "3 + 4"}}"#,
    );
    assert!(read_text(&mut again).contains("\"printString\":\"7\""));
    send_text(&mut other, r#"{"id": 6, "op": "session.ping", "args": {}}"#);
    assert!(read_text(&mut other).contains("\"result\":\"pong\""));
    let (rest, err) = server.finish();
    assert_eq!(rest, "", "unexpected standard output: {rest}");
    assert!(
        !err.contains(&token),
        "the token leaked to standard error: {err}"
    );
    let _ = std::fs::remove_dir_all(image.parent().unwrap());
}

/// Durable sessions over real sockets (the owner's decision D42, slice WS-E9.0): a new
/// connection's first frame is `session.attached` with the session's id, number and evaluator; a
/// request is answered while the session's evaluation runs; the socket closing — a reload — leaves
/// the session alive, and a new socket presenting the id reattaches to it (`resumed`, the
/// evaluation still running), receives the evaluation's outcome as `eval.completed` with the
/// purpose its page gave it, and finds the inspector's handle the session handed out before; a
/// third socket presenting the id takes the session over — the second gets `session.takenOver`
/// and is closed —; `server.cancelEvaluation` ends the session's next evaluation alone, which
/// answers `evaluationCancelled` while the session goes on; an unknown id starts a new session;
/// and neither the token nor the id reaches standard output or error.
#[test]
fn a_reload_reattaches_to_its_session_and_a_newer_tab_takes_it_over() {
    let Some(image) = kernel("sessions") else {
        return;
    };
    let server = Server::start(&image, &[]);
    let (port, token) = (server.port, server.token.clone());
    let (mut first, attached) = upgrade_presenting(port, &token, None);
    assert!(attached.contains("\"resumed\":false"), "a new session");
    let id = json_string(&attached, "session").expect("the session's id");
    assert_eq!(id.len(), 32, "16 bytes of entropy as hex");
    assert!(id.chars().all(|c| c.is_ascii_hexdigit()));
    let number = json_number(&attached, "number").expect("the session's number");
    assert_eq!(
        json_string(&attached, "evaluator").as_deref(),
        Some(format!("session {number} evaluations").as_str())
    );

    // The inspector's handle of an evaluation's value, then a long evaluation and a request
    // answered while it runs.
    send_text(
        &mut first,
        r#"{"id": 1, "op": "eval.evaluate", "args": {"source": "OrderedCollection new add: 3; yourself"}}"#,
    );
    let reply = read_text(&mut first);
    let handle = json_number(&reply, "object").expect("a handle for a value with state");
    send_text(
        &mut first,
        r#"{"id": 2, "op": "eval.evaluate", "args": {"source": "| t | t := SystemClock monotonicMillis. [ SystemClock monotonicMillis - t < 3000 ] whileTrue: [ Processor yield ]. 'answered after the reload'", "purpose": "print"}}"#,
    );
    let asked = Instant::now();
    send_text(&mut first, r#"{"id": 3, "op": "session.ping", "args": {}}"#);
    let reply = read_text(&mut first);
    assert!(reply.contains("\"id\":3"), "{reply}");
    assert!(reply.contains("\"result\":\"pong\""), "{reply}");
    assert!(
        asked.elapsed() < Duration::from_secs(2),
        "the ping waited for the evaluation: {:?}",
        asked.elapsed()
    );

    // A reload: the socket closes while the evaluation runs; a new one presenting the id
    // reattaches, the evaluation still running, and receives its outcome.
    drop(first);
    let (mut second, attached) = upgrade_presenting(port, &token, Some(&id));
    assert!(attached.contains("\"resumed\":true"), "{attached}");
    assert!(attached.contains("\"evaluating\":true"), "{attached}");
    assert_eq!(json_number(&attached, "number"), Some(number));
    let frames = read_texts_until(&mut second, 8, |frames| {
        frames
            .iter()
            .any(|f| f.contains("\"event\":\"eval.completed\""))
    });
    let completed = frames
        .iter()
        .find(|f| f.contains("\"event\":\"eval.completed\""))
        .unwrap();
    assert!(
        completed.contains("'answered after the reload'"),
        "{completed}"
    );
    assert!(completed.contains("\"purpose\":\"print\""), "{completed}");
    send_text(
        &mut second,
        &format!(r#"{{"id": 1, "op": "inspect.object", "args": {{"ref": {handle}}}}}"#),
    );
    let reply = read_text(&mut second);
    assert!(
        reply.contains("\"className\":\"OrderedCollection\""),
        "{reply}"
    );

    // A newer connection presenting the id takes the session over.
    let (mut third, attached) = upgrade_presenting(port, &token, Some(&id));
    assert!(attached.contains("\"resumed\":true"), "{attached}");
    assert_eq!(json_number(&attached, "number"), Some(number));
    let taken = read_text(&mut second);
    assert!(taken.contains("\"event\":\"session.takenOver\""), "{taken}");
    let mut byte = [0u8; 1];
    loop {
        match second.read(&mut byte) {
            Ok(0) | Err(_) => break,
            Ok(_) => continue,
        }
    }

    // The session's evaluation cancelled through server.cancelEvaluation: the evaluation alone.
    send_text(
        &mut third,
        r#"{"id": 1, "op": "eval.evaluate", "args": {"source": "| t | t := SystemClock monotonicMillis. [ SystemClock monotonicMillis - t < 60000 ] whileTrue: [ Processor yield ]. 'not cancelled'"}}"#,
    );
    let deadline = Instant::now() + PATIENCE;
    let pid = loop {
        send_text(
            &mut third,
            r#"{"id": 2, "op": "server.evaluations", "args": {}}"#,
        );
        let reply = read_text(&mut third);
        if reply.contains("\"own\":true") {
            break json_number(&reply, "pid").expect("the evaluation's pid");
        }
        assert!(
            Instant::now() < deadline,
            "the evaluation was never listed: {reply}"
        );
        std::thread::sleep(Duration::from_millis(50));
    };
    send_text(
        &mut third,
        &format!(r#"{{"id": 3, "op": "server.cancelEvaluation", "args": {{"pid": {pid}}}}}"#),
    );
    let frames = read_texts_until(&mut third, 4, |frames| {
        frames.iter().any(|f| f.contains("\"id\":1"))
            && frames.iter().any(|f| f.contains("\"id\":3"))
    });
    let cancelled = frames.iter().find(|f| f.contains("\"id\":1")).unwrap();
    assert!(
        cancelled.contains("\"tag\":\"evaluationCancelled\""),
        "{cancelled}"
    );
    let answered = frames.iter().find(|f| f.contains("\"id\":3")).unwrap();
    assert!(answered.contains("\"result\":true"), "{answered}");
    // Refused only while the cancelled turn unwinds past the session's grace (slice WS-LIM), which
    // a busy machine may bring about.
    let next = loop {
        send_text(
            &mut third,
            r#"{"id": 4, "op": "eval.evaluate", "args": {"source": "6 * 7"}}"#,
        );
        let reply = read_text(&mut third);
        if !reply.contains("evaluatorBusy") {
            break reply;
        }
        assert!(Instant::now() < deadline, "never free: {reply}");
        std::thread::sleep(Duration::from_millis(50));
    };
    assert!(next.contains("\"printString\":\"42\""), "{next}");
    send_text(
        &mut third,
        &format!(r#"{{"id": 5, "op": "inspect.object", "args": {{"ref": {handle}}}}}"#),
    );
    assert!(read_text(&mut third).contains("\"className\":\"OrderedCollection\""));

    // An unknown id starts a new session, with an id of its own.
    let (_fourth, attached) =
        upgrade_presenting(port, &token, Some("0123456789abcdef0123456789abcdef"));
    assert!(attached.contains("\"resumed\":false"), "{attached}");
    assert_ne!(json_number(&attached, "number"), Some(number));
    assert_ne!(
        json_string(&attached, "session").as_deref(),
        Some(id.as_str())
    );
    drop(third);

    let (rest, err) = server.finish();
    assert_eq!(rest, "", "unexpected standard output: {rest}");
    assert!(!err.contains(&token), "the token leaked to standard error");
    assert!(
        !err.contains(&id),
        "the session id leaked to standard error"
    );
    let _ = std::fs::remove_dir_all(image.parent().unwrap());
}

/// The error-report viewer's second half (ADR-021 D.5; slice WS-E8.4): under `manytalk serve` a
/// callback's unhandled error — here the failing callbacks of a `parallelCollect:` an evaluation
/// started — is reported to the `Transcript` service, so a subscribed tab receives the report,
/// with the logical stack the runtime prints, as `transcript.output`; standard error does not
/// carry it (`run` and `test` keep it there).
#[test]
fn an_unhandled_callback_error_reaches_the_transcript_not_standard_error() {
    let Some(image) = kernel("unhandled") else {
        return;
    };
    let server = Server::start(&image, &[]);
    let (port, token) = (server.port, server.token.clone());
    let mut socket = upgrade(port, &token);
    send_text(
        &mut socket,
        r#"{"id": 1, "op": "transcript.subscribe", "args": {}}"#,
    );
    assert!(read_text(&mut socket).contains("\"result\":true"));
    send_text(
        &mut socket,
        r#"{"id": 2, "op": "eval.evaluate", "args": {"source": "[ #(1 2) parallelCollect: [ :x | x / 0 ] ] on: Error do: [ :e | e class name ]"}}"#,
    );
    let deadline = Instant::now() + Duration::from_secs(20);
    let (mut reply, mut report) = (None, None);
    while reply.is_none() || report.is_none() {
        let frame = read_text_by(&mut socket, deadline).unwrap_or_else(|| {
            panic!("within 20 s: the reply {reply:?}, the unhandled error's report {report:?}")
        });
        if frame.contains("\"id\":2") {
            reply = Some(frame);
        } else if frame.contains("block ended with ZeroDivide: division by zero") {
            report = Some(frame);
        }
    }
    let reply = reply.unwrap();
    assert!(reply.contains("CollectionFailure"), "{reply}");
    let report = report.unwrap();
    assert!(
        report.contains("\"event\":\"transcript.output\""),
        "{report}"
    );
    assert!(report.contains("SmallInteger>>/"), "{report}");
    let (rest, err) = server.finish();
    assert_eq!(rest, "", "unexpected standard output: {rest}");
    assert!(
        !err.contains("Unhandled") && !err.contains("ended with"),
        "the report reached standard error: {err}"
    );
    let _ = std::fs::remove_dir_all(image.parent().unwrap());
}

/// ADR-011, "An idle worker sleeps until it is woken": the workers of an idle server don't look for
/// work. Before, 63 of them took a second of processor time in four, looking every 2 ms.
#[cfg(unix)]
#[test]
fn an_idle_server_costs_next_to_nothing_with_many_workers() {
    let Some(image) = kernel("idle") else {
        return;
    };
    let server = Server::start(&image, &["--workers", "63"]);
    // Something happens, and then nothing: the server answers a request.
    let mut socket = TcpStream::connect(("127.0.0.1", server.port)).unwrap();
    write!(
        socket,
        "GET /nothing HTTP/1.1\r\nHost: 127.0.0.1:{}\r\n\r\n",
        server.port
    )
    .unwrap();
    let mut answer = String::new();
    let _ = socket.read_to_string(&mut answer);
    assert!(answer.starts_with("HTTP/1.1 "), "{answer}");
    // Past the idle collection, half a second after that.
    std::thread::sleep(Duration::from_millis(1500));
    let before = common::processor_time(server.child.id());
    std::thread::sleep(Duration::from_secs(4));
    let taken = common::processor_time(server.child.id()) - before;
    assert!(taken < Duration::from_millis(400), "{taken:?} in 4 s");
    drop(server);
    let _ = std::fs::remove_dir_all(image.parent().unwrap());
}

/// A port that somebody has: `serve` and `mcp --web-port` end with 1 and one line that names the port and
/// what to do, without the image's report and its stack; a ManyTalk that has it is told from another
/// program. The port is free again for whoever has it: the question to it leaves its server serving.
#[test]
fn a_taken_port_is_said_in_one_line() {
    let Some(image) = kernel("taken-port") else {
        return;
    };
    let i = image.to_str().unwrap();
    let refused = |args: &[&str]| -> String {
        // Standard input stays open: its end would stop `mcp` before it serves.
        let mut child = manytalk()
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let input = child.stdin.take();
        let mut said = String::new();
        (child.stderr.take().unwrap())
            .read_to_string(&mut said)
            .unwrap();
        drop(input);
        assert_eq!(child.wait().unwrap().code(), Some(1), "{args:?}: {said}");
        assert!(
            !said.contains("Unhandled") && !said.contains(">>"),
            "{said}"
        );
        let about: Vec<&str> = said
            .lines()
            .filter(|l| l.contains("cannot listen"))
            .collect();
        assert_eq!(about.len(), 1, "{said}");
        about[0].to_string()
    };
    // Another program, which accepts nothing and answers nothing.
    let other = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let port = other.local_addr().unwrap().port().to_string();
    // Under the parallel executor another worker may run the start before this one goes on: what it
    // runs under is set before.
    for executor in ["--reference", "--parallel"] {
        assert_eq!(
            refused(&["serve", "--image", i, "--port", &port, executor]),
            format!(
                "manytalk serve: cannot listen on port {port}: another program has it. Add `--port 0` to take a free port"
            )
        );
        let mcp = ["mcp", "--image", i, "--web-port", &port, "--browser", "on"];
        let said = refused(&[&mcp[..], &[executor]].concat());
        assert!(
            said.contains(&format!(
                "cannot listen on port {port}: another program has it"
            )),
            "{said}"
        );
        assert!(said.contains("Add `--web-port 0`"), "{said}");
    }
    drop(other);

    let server = Server::start(&image, &[]);
    let port = server.port.to_string();
    let said = refused(&["serve", "--image", i, "--port", &port]);
    assert!(
        said.contains("another ManyTalk has it already") && said.contains("`--port 0`"),
        "{said}"
    );
    // The supervised form binds the port itself.
    let project = image.with_file_name("project");
    copy_tree(&repo_root().join("examples/shapes"), &project);
    let (p, corpus) = (project.to_str().unwrap(), repo_root().join("corpus"));
    let k = corpus.to_str().unwrap();
    let said = refused(&[
        "serve",
        "--mcp",
        "--project",
        p,
        "--kernel",
        k,
        "--port",
        &port,
    ]);
    assert!(said.contains("another ManyTalk has it already"), "{said}");
    assert_eq!(
        status_of(server.port, &format!("/?token={}", server.token)),
        Some(200)
    );
    server.finish();
    let _ = std::fs::remove_dir_all(image.parent().unwrap());
}

/// ADR-011 A.1's report under `manytalk serve` (slice WS-K96): the fatal error of a Task an
/// evaluation started — here out of memory under a 64 MiB ceiling — goes where the session's other
/// process errors go, to the `Transcript` service, so a subscribed tab receives it as
/// `transcript.output`, and not to standard error; the evaluation learns the Task failed.
#[test]
fn a_task_s_fatal_error_reaches_the_transcript_not_standard_error() {
    let Some(image) = kernel("fatal") else {
        return;
    };
    let server = Server::start(&image, &["--heap-limit", "64M"]);
    let (port, token) = (server.port, server.token.clone());
    let mut socket = upgrade(port, &token);
    send_text(
        &mut socket,
        r#"{"id": 1, "op": "transcript.subscribe", "args": {}}"#,
    );
    assert!(read_text(&mut socket).contains("\"result\":true"));
    send_text(
        &mut socket,
        r#"{"id": 2, "op": "eval.evaluate", "args": {"source": "| t | t := Task execute: [ (Array new: 8000000) size ]. t awaitOutcome. t observation state"}}"#,
    );
    let deadline = Instant::now() + Duration::from_secs(20);
    let (mut reply, mut report) = (None, None);
    while reply.is_none() || report.is_none() {
        let frame = read_text_by(&mut socket, deadline).unwrap_or_else(|| {
            panic!("within 20 s: the reply {reply:?}, the fatal error's report {report:?}")
        });
        if frame.contains("\"id\":2") {
            reply = Some(frame);
        } else if frame.contains("fatal interpreter error") {
            report = Some(frame);
        }
    }
    let reply = reply.unwrap();
    assert!(reply.contains("\"printString\":\"#failed\""), "{reply}");
    let report = report.unwrap();
    assert!(
        report.contains("\"event\":\"transcript.output\""),
        "{report}"
    );
    assert!(
        report.contains(
            "(a Task): allocation failed: out of memory: 8000002 words requested, semispace capacity "
        ),
        "{report}"
    );
    let (rest, err) = server.finish();
    assert_eq!(rest, "", "unexpected standard output: {rest}");
    assert!(
        !err.contains("fatal interpreter error"),
        "the report reached standard error: {err}"
    );
    let _ = std::fs::remove_dir_all(image.parent().unwrap());
}

/// Copies the directory tree `from` into `to`.
fn copy_tree(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_tree(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), &target).unwrap();
        }
    }
}

/// A class the image alone cannot export exactly, for the sources leg below: `#type : #variable`
/// (no reflection tells it from `#normal`), an export describer (the image keeps none, ADR-016
/// §4) and class-side forms (whose generated `initializeDeclaredBindings` the boot refuses in a
/// source).
const SOURCES_PROBE: &str = "\"A class of serve.rs's sources leg: what only its file can say.\"
Class {
\t#name : #SourcesProbe,
\t#superclass : #IdentityObject,
\t#type : #variable,
\t#instVars : [ 'label' ],
\t#classVars : [ 'local Cache := [ Dictionary new ]', 'dynamic Current', 'once Default := [ #probe ]' ],
\t#exportDescriber : #describeForExport,
\t#category : 'Web-Tools'
}

{ #category : #accessing }
SourcesProbe class >> cache [
\t^ Cache
]

{ #category : #describing }
SourcesProbe >> describeForExport [
\t^ 'described'
]

{ #category : #accessing }
SourcesProbe >> label [
\t^ label
]
";

/// What the Rust reader keeps of a class file, in a comparable form: the header's fields that
/// matter here and every method's side, selector, category and source, sorted.
fn class_reading(path: &Path, text: &str) -> String {
    let class = mt_syntax::tonel::parse_class(path, text)
        .unwrap_or_else(|error| panic!("{} does not read: {error}\n{text}", path.display()));
    let mut methods: Vec<_> = class
        .methods
        .iter()
        .map(|m| {
            (
                m.class_side,
                m.selector.clone(),
                m.category.clone(),
                m.source.clone(),
            )
        })
        .collect();
    methods.sort();
    format!(
        "{} {:?} {:?} {:?} {:?} {:?} {:?} {:?} {:?} {methods:?}",
        class.name,
        class.superclass,
        class.shape,
        class.inst_vars,
        class.class_vars,
        class.export_describer,
        class.export_projection,
        class.category,
        class.comment
    )
}

/// `manytalk serve --sources-dir` (ADR-021 D.6, D.8; slice WS-E8.4) over a scratch copy of
/// `corpus/` holding one more class, `SourcesProbe`, that only its file describes exactly: its
/// `code.export` reads back through the Rust Tonel reader as its file — `#type : #variable`, the
/// export describer and the forms kept, the generated `initializeDeclaredBindings` left out —; a
/// save of a new method rewrites the class's file, the method's chunk added after the last one and
/// every other byte kept, and the reply names the file under `written`; so does a save in a corpus
/// class (`ToolSessionEditFixture`); a `fileWrite` outside the directory, or of a file that is no
/// Tonel source, is refused and writes nothing; and once the server has stopped, `manytalk build`
/// and `manytalk verify` from the copy pass and the built image answers the saved method.
#[test]
fn a_save_under_the_sources_directory_rewrites_the_class_file_for_build_and_verify() {
    let corpus = repo_root().join("corpus");
    if !corpus.is_dir() {
        println!("skipped: no corpus directory");
        return;
    }
    let dir = std::env::temp_dir().join(format!("manytalk-serve-sources-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let copy = dir.join("corpus");
    copy_tree(&corpus, &copy);
    let copy = copy.canonicalize().unwrap();
    let probe = copy.join("Web-Tools/SourcesProbe.class.st");
    std::fs::write(&probe, SOURCES_PROBE).unwrap();
    let fixture = copy.join("Web-Tools/ToolSessionEditFixture.class.st");
    let fixture_text = std::fs::read_to_string(&fixture).unwrap();
    let image = dir.join("kernel.mtimage");
    let built = manytalk()
        .args([
            "build",
            copy.to_str().unwrap(),
            "-o",
            image.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        built.status.success(),
        "{}",
        String::from_utf8_lossy(&built.stderr)
    );
    let server = Server::start(&image, &["--sources-dir", copy.to_str().unwrap()]);
    let (port, token) = (server.port, server.token.clone());
    let mut socket = upgrade(port, &token);

    // The export under --sources-dir reads back as the file.
    send_text(
        &mut socket,
        r#"{"id": 1, "op": "code.export", "args": {"name": "SourcesProbe"}}"#,
    );
    let reply = read_text(&mut socket);
    let exported = json_string(&reply.replace("\\\"", "\u{1}"), "tonel")
        .unwrap_or_else(|| panic!("no tonel in {reply}"))
        .replace("\\n", "\n")
        .replace("\\t", "\t")
        .replace('\u{1}', "\"");
    assert!(
        !exported.contains("initializeDeclaredBindings"),
        "{exported}"
    );
    assert_eq!(
        class_reading(&probe, &exported),
        class_reading(&probe, SOURCES_PROBE)
    );

    // A save rewrites the file in place: the new method's chunk after the last one.
    send_text(
        &mut socket,
        r#"{"id": 2, "op": "code.save", "args": {"class": "SourcesProbe", "side": "instance", "source": "servedProbe\n\t^ #saved", "category": "checks"}}"#,
    );
    let reply = read_text(&mut socket);
    assert!(
        reply.contains("\"written\":[\"Web-Tools/SourcesProbe.class.st\"]"),
        "{reply}"
    );
    assert!(reply.contains("\"warnings\":[]"), "{reply}");
    let written = std::fs::read_to_string(&probe).unwrap();
    assert_eq!(
        written,
        format!(
            "{SOURCES_PROBE}\n{{ #category : #checks }}\nSourcesProbe >> servedProbe [\n\t^ #saved\n]\n"
        )
    );
    let read_back = mt_syntax::tonel::parse_class(&probe, &written).unwrap();
    assert_eq!(read_back.shape, mt_syntax::tonel::InstanceShape::Variable);
    assert_eq!(
        read_back.export_describer.as_deref(),
        Some("describeForExport")
    );

    // A corpus class's file, likewise.
    send_text(
        &mut socket,
        r#"{"id": 3, "op": "code.save", "args": {"class": "ToolSessionEditFixture", "side": "instance", "source": "servedSourcesSave\n\t^ #fromTheBrowser", "category": "checks"}}"#,
    );
    let reply = read_text(&mut socket);
    assert!(
        reply.contains("\"written\":[\"Web-Tools/ToolSessionEditFixture.class.st\"]"),
        "{reply}"
    );
    assert_eq!(
        std::fs::read_to_string(&fixture).unwrap(),
        format!(
            "{fixture_text}\n{{ #category : #checks }}\nToolSessionEditFixture >> servedSourcesSave [\n\t^ #fromTheBrowser\n]\n"
        )
    );

    // Writes outside the directory, or of a file that is no Tonel source, are refused.
    let outside = dir.join("Outside.class.st");
    let notes = copy.join("Web-Tools/notes.txt");
    for path in [&outside, &notes] {
        // The path inside a JSON string: a Windows path's `\` escaped (ADR-024 C.1).
        let json_path = path.display().to_string().replace('\\', "\\\\");
        send_text(
            &mut socket,
            &format!(
                r#"{{"id": 4, "op": "eval.evaluate", "args": {{"source": "SystemFile write: '{json_path}' contents: 'x'"}}}}"#
            ),
        );
        let reply = read_text(&mut socket);
        assert!(reply.contains("\"tag\":\"evaluationFailed\""), "{reply}");
        assert!(!path.exists(), "{} was written", path.display());
    }
    let (rest, err) = server.finish();
    assert_eq!(rest, "", "unexpected standard output: {rest}");
    assert!(
        !err.contains(&token),
        "the token leaked to standard error: {err}"
    );

    // `manytalk build` and `manytalk verify` from the copy see the change.
    let rebuilt = dir.join("rebuilt.mtimage");
    let built = manytalk()
        .args([
            "build",
            copy.to_str().unwrap(),
            "-o",
            rebuilt.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        built.status.success(),
        "{}",
        String::from_utf8_lossy(&built.stderr)
    );
    let verified = manytalk()
        .args(["verify", copy.to_str().unwrap(), rebuilt.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(
        verified.status.success(),
        "{}{}",
        String::from_utf8_lossy(&verified.stdout),
        String::from_utf8_lossy(&verified.stderr)
    );
    let answered = manytalk()
        .args([
            "run",
            "--image",
            rebuilt.to_str().unwrap(),
            "--eval",
            "{ ToolSessionEditFixture new servedSourcesSave. (SourcesProbe new: 0) servedProbe }",
        ])
        .output()
        .unwrap();
    assert_eq!(
        String::from_utf8_lossy(&answered.stdout).trim(),
        "#(#fromTheBrowser #saved)",
        "{}",
        String::from_utf8_lossy(&answered.stderr)
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// The objects of a JSON array reply's array whose objects are flat (no nested object or array),
/// each as its text: the entries of `code.classes`.
fn flat_entries(reply: &str) -> Vec<String> {
    let start = reply.find("\"result\":[").expect("an array result") + "\"result\":[".len();
    reply[start..]
        .split('}')
        .take_while(|entry| !entry.trim_start_matches(',').starts_with(']'))
        .filter(|entry| entry.contains('{'))
        .map(|entry| entry.trim_start_matches(',').to_string())
        .collect()
}

/// The browser's class and package editing over real sockets under `--sources-dir` (ADR-021 D.1,
/// D.2, D.6, C.3–C.7; slice WS-E8.2), on a scratch copy of `corpus/`: a watcher subscribed to
/// `code.changed`; `code.definePackage` writing the package's `package.st`; `code.defineClass`
/// defining a value class with a method, its file rendered whole; `code.classify` of the header
/// with a field added — descriptor-changing, a new version possible — and the header change in
/// place refused with that classification; the new version (`classVersioned`, version 2, a method
/// of its own) rewriting the file; `code.classes` listing both versions, the first retired; a second
/// class defined and removed, whose file stays with the warning naming it; the five change events in
/// order. Every file reads back through the Rust Tonel reader — the class file as the image's own
/// export reads —, and once the server has stopped `manytalk build` and `manytalk verify` from the
/// copy pass and the rebuilt image runs the new version.
#[test]
fn a_class_is_defined_versioned_and_removed_and_its_files_written_under_the_sources_directory() {
    let corpus = repo_root().join("corpus");
    if !corpus.is_dir() {
        println!("skipped: no corpus directory");
        return;
    }
    let dir = std::env::temp_dir().join(format!("manytalk-serve-classes-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let copy = dir.join("corpus");
    copy_tree(&corpus, &copy);
    let copy = copy.canonicalize().unwrap();
    let image = dir.join("kernel.mtimage");
    let built = manytalk()
        .args([
            "build",
            copy.to_str().unwrap(),
            "-o",
            image.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        built.status.success(),
        "{}",
        String::from_utf8_lossy(&built.stderr)
    );
    let server = Server::start(&image, &["--sources-dir", copy.to_str().unwrap()]);
    let (port, token) = (server.port, server.token.clone());
    let mut editor = upgrade(port, &token);
    let mut watcher = upgrade(port, &token);
    send_text(
        &mut watcher,
        r#"{"id": 1, "op": "code.subscribe", "args": {}}"#,
    );
    assert!(read_text(&mut watcher).contains("\"result\":true"));

    // A package, its package.st written.
    send_text(
        &mut editor,
        r#"{"id": 1, "op": "code.definePackage", "args": {"name": "ServedCheck", "requires": ["Kernel-Objects"], "comment": "A package serve.rs defines."}}"#,
    );
    let reply = read_text(&mut editor);
    for field in [
        "\"name\":\"ServedCheck\"",
        "\"epoch\":",
        "\"written\":[\"ServedCheck/package.st\"]",
    ] {
        assert!(reply.contains(field), "{field} missing in {reply}");
    }
    let manifest_path = copy.join("ServedCheck/package.st");
    let manifest = mt_syntax::tonel::parse_package(
        &manifest_path,
        &std::fs::read_to_string(&manifest_path).unwrap(),
    )
    .unwrap();
    assert_eq!(manifest.name, "ServedCheck");
    assert_eq!(manifest.requires, vec!["Kernel-Objects".to_string()]);
    assert_eq!(
        manifest.comment.as_deref(),
        Some("A package serve.rs defines.")
    );

    // A value class with a method, its file written whole.
    send_text(
        &mut editor,
        r#"{"id": 2, "op": "code.defineClass", "args": {"package": "ServedCheck", "definition": "Class { #name : #ServedPoint, #superclass : #ValueObject, #kind : #value, #fields : [ #x ], #category : 'ServedCheck' }", "comment": "A point serve.rs defines.", "methods": [{"side": "instance", "source": "x\n\t^ x", "category": "accessing"}]}}"#,
    );
    let reply = read_text(&mut editor);
    for field in [
        "\"name\":\"ServedPoint\"",
        "\"kind\":\"value\"",
        "\"version\":1",
        "\"change\":\"classDefined\"",
        "\"package\":\"ServedCheck\"",
        "\"written\":[\"ServedCheck/ServedPoint.class.st\"]",
        "\"warnings\":[]",
    ] {
        assert!(reply.contains(field), "{field} missing in {reply}");
    }
    let point = copy.join("ServedCheck/ServedPoint.class.st");
    let first =
        mt_syntax::tonel::parse_class(&point, &std::fs::read_to_string(&point).unwrap()).unwrap();
    assert_eq!(first.fields, vec!["x".to_string()]);
    assert_eq!(first.comment.as_deref(), Some("A point serve.rs defines."));

    // A field added: descriptor-changing, never applied in place, a new version possible.
    let widened = "Class { #name : #ServedPoint, #superclass : #ValueObject, #kind : #value, #fields : [ #x, #y ], #category : 'ServedCheck' }";
    send_text(
        &mut editor,
        &format!(
            r#"{{"id": 3, "op": "code.classify", "args": {{"definition": "{widened}", "package": "ServedCheck"}}}}"#
        ),
    );
    let reply = read_text(&mut editor);
    // The header names no equality key, so every field is in it (§1.7.1): the key changes too.
    for field in [
        "\"kind\":\"descriptorChanging\"",
        "\"properties\":[\"fields\",\"equalityKey\"]",
        "\"newVersionPossible\":true",
        "\"subclasses\":[]",
    ] {
        assert!(reply.contains(field), "{field} missing in {reply}");
    }
    send_text(
        &mut editor,
        &format!(
            r#"{{"id": 4, "op": "code.defineClass", "args": {{"package": "ServedCheck", "definition": "{widened}", "comment": "A point serve.rs defines."}}}}"#
        ),
    );
    let reply = read_text(&mut editor);
    assert!(reply.contains("\"tag\":\"refused\""), "{reply}");
    assert!(reply.contains("\"classification\":{"), "{reply}");

    // The new version, with a method of its own; the file rewritten.
    send_text(
        &mut editor,
        &format!(
            r#"{{"id": 5, "op": "code.defineClass", "args": {{"package": "ServedCheck", "definition": "{widened}", "comment": "A point serve.rs defines, version 2.", "newVersion": true, "methods": [{{"side": "instance", "source": "y\n\t^ y", "category": "accessing"}}]}}}}"#
        ),
    );
    let reply = read_text(&mut editor);
    for field in [
        "\"change\":\"classVersioned\"",
        "\"version\":2",
        "\"written\":[\"ServedCheck/ServedPoint.class.st\"]",
    ] {
        assert!(reply.contains(field), "{field} missing in {reply}");
    }
    send_text(
        &mut editor,
        r#"{"id": 6, "op": "code.classes", "args": {"package": "ServedCheck"}}"#,
    );
    let reply = read_text(&mut editor);
    let versions: Vec<String> = flat_entries(&reply)
        .into_iter()
        .filter(|entry| entry.contains("\"name\":\"ServedPoint\""))
        .collect();
    assert_eq!(versions.len(), 2, "{reply}");
    assert!(
        versions
            .iter()
            .any(|entry| entry.contains("\"retired\":false") && entry.contains("\"version\":2")),
        "{reply}"
    );
    assert!(
        versions
            .iter()
            .any(|entry| entry.contains("\"retired\":true")
                && entry.contains("\"version\":1")
                && entry.contains("\"identityHash\":")),
        "{reply}"
    );

    // The file reads as the image's export of the class does.
    send_text(
        &mut editor,
        r#"{"id": 7, "op": "code.export", "args": {"name": "ServedPoint"}}"#,
    );
    let reply = read_text(&mut editor);
    let exported = json_string(&reply.replace("\\\"", "\u{1}"), "tonel")
        .unwrap_or_else(|| panic!("no tonel in {reply}"))
        .replace("\\n", "\n")
        .replace("\\t", "\t")
        .replace('\u{1}', "\"");
    let written = std::fs::read_to_string(&point).unwrap();
    assert_eq!(
        class_reading(&point, &written),
        class_reading(&point, &exported)
    );
    let second = mt_syntax::tonel::parse_class(&point, &written).unwrap();
    assert_eq!(second.fields, vec!["x".to_string(), "y".to_string()]);
    let mut selectors: Vec<&str> = second.methods.iter().map(|m| m.selector.as_str()).collect();
    selectors.sort_unstable();
    assert_eq!(selectors, vec!["x", "y"]);

    // A class removed: unbound in the image, its file left with the warning naming it.
    send_text(
        &mut editor,
        r#"{"id": 8, "op": "code.defineClass", "args": {"package": "ServedCheck", "definition": "Class { #name : #ServedGone, #superclass : #IdentityObject, #category : 'ServedCheck' }", "comment": "A class serve.rs removes."}}"#,
    );
    assert!(read_text(&mut editor).contains("\"change\":\"classDefined\""));
    send_text(
        &mut editor,
        r#"{"id": 9, "op": "code.removeClass", "args": {"name": "ServedGone"}}"#,
    );
    let reply = read_text(&mut editor);
    assert!(reply.contains("\"written\":[]"), "{reply}");
    assert!(
        reply.contains("ServedCheck/ServedGone.class.st was not deleted"),
        "{reply}"
    );
    assert!(copy.join("ServedCheck/ServedGone.class.st").is_file());

    // The watcher saw the five changes, in order.
    let mut kinds = Vec::new();
    while kinds.len() < 5 {
        let event = read_text(&mut watcher);
        assert!(event.contains("\"event\":\"code.changed\""), "{event}");
        let name = json_string(&event, "class").unwrap_or_default();
        if name.starts_with("Served") {
            kinds.push((json_string(&event, "kind").unwrap(), name));
        }
    }
    assert_eq!(
        kinds,
        [
            ("packageDefined", "ServedCheck"),
            ("classDefined", "ServedPoint"),
            ("classVersioned", "ServedPoint"),
            ("classDefined", "ServedGone"),
            ("classRemoved", "ServedGone"),
        ]
        .map(|(kind, name)| (kind.to_string(), name.to_string()))
    );
    let (rest, err) = server.finish();
    assert_eq!(rest, "", "unexpected standard output: {rest}");
    assert!(
        !err.contains(&token),
        "the token leaked to standard error: {err}"
    );

    // `manytalk build` and `manytalk verify` from the copy see the package and the new version.
    let rebuilt = dir.join("rebuilt.mtimage");
    let built = manytalk()
        .args([
            "build",
            copy.to_str().unwrap(),
            "-o",
            rebuilt.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        built.status.success(),
        "{}",
        String::from_utf8_lossy(&built.stderr)
    );
    let verified = manytalk()
        .args(["verify", copy.to_str().unwrap(), rebuilt.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(
        verified.status.success(),
        "{}{}",
        String::from_utf8_lossy(&verified.stdout),
        String::from_utf8_lossy(&verified.stderr)
    );
    let answered = manytalk()
        .args([
            "run",
            "--image",
            rebuilt.to_str().unwrap(),
            "--eval",
            "{ (ServedPoint fromFields: #(3 4)) y. ServedPoint comment. ServedPoint package }",
        ])
        .output()
        .unwrap();
    assert_eq!(
        String::from_utf8_lossy(&answered.stdout).trim(),
        "#(4 'A point serve.rs defines, version 2.' #ServedCheck)",
        "{}",
        String::from_utf8_lossy(&answered.stderr)
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// The reply to request `id` among the next frames (events may come before it).
fn reply_to(stream: &mut TcpStream, id: u32) -> String {
    let tag = format!("\"id\":{id}");
    let frames = read_texts_until(stream, 16, |frames| frames.iter().any(|f| f.contains(&tag)));
    frames
        .into_iter()
        .find(|f| f.contains(&tag))
        .unwrap_or_else(|| panic!("no reply to request {id}"))
}

/// A save that reached no file, its package's `package.st` being gone: a clean stop tries it once more, and names it
/// if it still can't be written. It was gone with the process, and only the warning at the save had said so.
#[test]
fn a_clean_stop_writes_what_a_save_could_not_or_names_it() {
    let corpus = repo_root().join("corpus");
    if !corpus.is_dir() {
        println!("skipped: no corpus directory");
        return;
    }
    let corpus = corpus.canonicalize().unwrap();
    let dir = std::env::temp_dir().join(format!("manytalk-serve-owed-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for (back, page) in [(true, false), (false, false), (false, true)] {
        let project = dir.join(format!("{back}-{page}"));
        copy_tree(&repo_root().join("examples/shapes"), &project);
        let _ = std::fs::remove_dir_all(project.join("build"));
        let (p, k) = (project.to_str().unwrap(), corpus.to_str().unwrap());
        let mut server = Server::start_args(&["--project", p, "--kernel", k], true);
        let record = project.join("src/Shapes-Tests/package.st");
        let text = std::fs::read(&record).unwrap();
        std::fs::remove_file(&record).unwrap();
        let mut socket = upgrade(server.port, &server.token);
        send_text(
            &mut socket,
            r#"{"id": 1, "op": "code.save", "args": {"class": "Square", "side": "instance", "source": "late\n\t^ 1", "category": "*Shapes-Tests"}}"#,
        );
        let reply = reply_to(&mut socket, 1);
        assert!(reply.contains("its folder has no package.st"), "{reply}");
        if back {
            std::fs::write(&record, &text).unwrap();
        }
        // The page's button answers it; the line on standard input has standard error.
        let mut told = String::new();
        if page {
            send_text(&mut socket, r#"{"id": 2, "op": "server.stop", "args": {}}"#);
            told = reply_to(&mut socket, 2);
        } else {
            let mut stdin = server.stdin.take().unwrap();
            stdin.write_all(b"stop\n").unwrap();
        }
        let (status, out, err) = server.wait_for_exit();
        assert!(status.success(), "{err}");
        let file = project.join("src/Shapes-Tests/Square.extension.st");
        assert_eq!(file.is_file(), back, "{out}{err}");
        let told = if page { &told } else { &err };
        let says = told.contains("The files do not have as the image had it: Square >> late");
        assert_eq!(says, !back, "{out}{told}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// A method that is saved in another category is written into its new file before it is taken out of the old one,
/// and the process ends at each point of the two writes (`MANYTALK_TEST_STOP_AT_WRITE`). Without a journal, nobody
/// puts the files right: the method is in a file at every point, and where it is in two, the next build names both
/// places with what to do. Both ways, out of the class's file and back into it.
#[test]
fn a_server_that_ends_at_any_write_leaves_a_moved_method_in_a_file() {
    if !cfg!(debug_assertions) {
        println!("skipped: the knob is in debug builds alone");
        return;
    }
    let corpus = repo_root().join("corpus");
    if !corpus.is_dir() {
        println!("skipped: no corpus directory");
        return;
    }
    let corpus = corpus.canonicalize().unwrap();
    let dir = std::env::temp_dir().join(format!("manytalk-serve-stops-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    const AREA: &str = "Square >> area [\n\t^ side * side\n]\n";
    let mut in_two = 0;
    for back in [false, true] {
        for stop in 1..=7 {
            let project = dir.join(format!("{back}-{stop}"));
            copy_tree(&repo_root().join("examples/shapes"), &project);
            let _ = std::fs::remove_dir_all(project.join("build"));
            let own = project.join("src/Shapes/Square.class.st");
            let other = project.join("src/Shapes-Tests/Square.extension.st");
            let (old, new, category) = if back {
                let text = std::fs::read_to_string(&own).unwrap();
                let chunk = format!("{{ #category : #measuring }}\n{AREA}\n");
                assert!(text.contains(&chunk), "{text}");
                std::fs::write(&own, text.replace(&chunk, "")).unwrap();
                std::fs::write(
                    &other,
                    format!(
                        "Extension {{ #name : #Square }}\n\n{{ #category : #'*Shapes-Tests' }}\n{AREA}"
                    ),
                )
                .unwrap();
                (&other, &own, "measuring")
            } else {
                (&own, &other, "*Shapes-Tests")
            };
            let args = [
                "--project",
                project.to_str().unwrap(),
                "--kernel",
                corpus.to_str().unwrap(),
            ];
            let mut command = manytalk();
            command.env("MANYTALK_TEST_STOP_AT_WRITE", stop.to_string());
            let server = Server::start_from(command, &args, false);
            let mut socket = upgrade(server.port, &server.token);
            send_text(
                &mut socket,
                &format!(
                    r#"{{"id": 1, "op": "code.save", "args": {{"class": "Square", "side": "instance", "source": "area\n\t^ side * side", "category": "{category}"}}}}"#
                ),
            );
            if stop == 7 {
                // Two writes of three points each.
                let reply = reply_to(&mut socket, 1);
                assert!(reply.contains("\"result\""), "{reply}");
                drop(server);
            } else {
                let (status, _, err) = server.wait_for_exit();
                assert_eq!(status.code(), Some(86), "{err}");
            }
            let holds = |path: &Path| {
                std::fs::read_to_string(path).is_ok_and(|text| text.contains("Square >> area ["))
            };
            let (before, after) = (holds(old), holds(new));
            // The new file from its rename on, the old one until its own.
            assert_eq!((before, after), (stop < 6, stop > 2), "{back} {stop}");
            let built = manytalk()
                .arg("build")
                .args(args)
                .output()
                .expect("the manytalk binary runs");
            let err = String::from_utf8_lossy(&built.stderr).into_owned();
            assert_eq!(built.status.success(), !(before && after), "{err}");
            if before && after {
                in_two += 1;
                for expected in [
                    "Square.extension.st:4:1: Square >> area is already defined in ",
                    if back {
                        "Square.class.st:32, with"
                    } else {
                        "Square.class.st:27, with"
                    },
                    ", with the same text: there in `measuring`, here in `*Shapes-Tests`. If saving Square >> area in another category was interrupted between the two files, delete it in the one whose category you don't want",
                ] {
                    assert!(err.contains(expected), "{expected}: {err}");
                }
            }
        }
    }
    assert_eq!(in_two, 6);
    let _ = std::fs::remove_dir_all(&dir);
}

/// `manytalk serve --project` (ADR-035 B.4, B.5; the administrator's decision D119; slice
/// WS-AP1) over a scratch copy of the example project `examples/shapes`: the command builds the
/// project's image afresh and grants the project's sources root alone. Through the browser's
/// operations a new extension method on a kernel class filed under `*Shapes` is saved and written
/// into `src/Shapes/Integer.extension.st`, a method of the application saved and written into its
/// class's file, and a package defined at run time written under the sources root; saving and
/// removing a kernel method, defining a class into a kernel package and removing a kernel class
/// are refused before effect with the reason `kernel`, and no file of the kernel is written —
/// no kernel package directory appears under the sources root. Once the server has stopped,
/// `build`, `verify` and `test --project` see the browser's changes.
#[test]
fn a_project_is_served_and_its_write_back_confined_to_the_application() {
    let corpus = repo_root().join("corpus");
    if !corpus.is_dir() {
        println!("skipped: no corpus directory");
        return;
    }
    let corpus = corpus.canonicalize().unwrap();
    let dir = std::env::temp_dir().join(format!("manytalk-serve-project-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let project = dir.join("shapes");
    copy_tree(&repo_root().join("examples/shapes"), &project);
    let _ = std::fs::remove_dir_all(project.join("build"));
    let project = project.canonicalize().unwrap();
    let (p, k) = (project.to_str().unwrap(), corpus.to_str().unwrap());
    let server = Server::start_args(&["--project", p, "--kernel", k], false);
    assert!(project.join("build/Shapes.mtimage").is_file());
    let (port, token) = (server.port, server.token.clone());
    let mut socket = upgrade(port, &token);
    let src = project.join("src");

    send_text(
        &mut socket,
        r#"{"id": 1, "op": "code.save", "args": {"class": "Integer", "side": "instance", "source": "isShapesProbe\n\t^ self isSquare", "category": "*Shapes"}}"#,
    );
    let reply = reply_to(&mut socket, 1);
    assert!(
        reply.contains("\"written\":[\"Shapes/Integer.extension.st\"]"),
        "{reply}"
    );
    let extension = std::fs::read_to_string(src.join("Shapes/Integer.extension.st")).unwrap();
    assert!(
        extension.contains("Integer >> isShapesProbe ["),
        "{extension}"
    );
    assert!(extension.contains("Integer >> isSquare ["), "{extension}");

    send_text(
        &mut socket,
        r#"{"id": 2, "op": "code.save", "args": {"class": "Rect", "side": "instance", "source": "perimeter\n\t^ 2 * (width + height)", "category": "measuring"}}"#,
    );
    let reply = reply_to(&mut socket, 2);
    assert!(
        reply.contains("\"written\":[\"Shapes/Rect.class.st\"]"),
        "{reply}"
    );

    for (id, request) in [
        (
            3,
            r#"{"id": 3, "op": "code.save", "args": {"class": "Number", "side": "instance", "source": "squared\n\t^ self * self", "category": "*Shapes"}}"#,
        ),
        (
            4,
            r#"{"id": 4, "op": "code.removeMethod", "args": {"class": "Number", "side": "instance", "selector": "squared"}}"#,
        ),
        (
            5,
            r#"{"id": 5, "op": "code.defineClass", "args": {"package": "Kernel-Objects", "definition": "Class { #name : #ServedIntruder, #superclass : #IdentityObject, #category : 'Kernel-Objects' }"}}"#,
        ),
        (
            6,
            r#"{"id": 6, "op": "code.removeClass", "args": {"name": "ExampleSavings"}}"#,
        ),
    ] {
        send_text(&mut socket, request);
        let reply = reply_to(&mut socket, id);
        assert!(
            reply.contains("\"tag\":\"refused\"") && reply.contains("\"reason\":\"kernel\""),
            "{request}: {reply}"
        );
    }

    send_text(
        &mut socket,
        r#"{"id": 7, "op": "code.definePackage", "args": {"name": "Shapes-Extra", "requires": ["Shapes"], "comment": "A package the browser defines."}}"#,
    );
    let reply = reply_to(&mut socket, 7);
    assert!(
        reply.contains("\"written\":[\"Shapes-Extra/package.st\"]"),
        "{reply}"
    );
    send_text(
        &mut socket,
        r#"{"id": 8, "op": "eval.evaluate", "args": {"source": "{ 9 isShapesProbe. (Rect width: 2 height: 3) perimeter. Number includesSelector: #squared. Smalltalk includesKey: #ServedIntruder }"}}"#,
    );
    let reply = reply_to(&mut socket, 8);
    assert!(
        reply.contains("\"printString\":\"#(true 10 true false)\""),
        "{reply}"
    );
    drop(socket);
    let (_, err) = server.finish();
    assert!(!err.contains("token="), "the token leaked: {err}");

    let mut directories: Vec<String> = std::fs::read_dir(&src)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    directories.sort();
    assert_eq!(directories, ["Shapes", "Shapes-Extra", "Shapes-Tests"]);
    let built = manytalk()
        .args(["build", "--project", p, "--kernel", k])
        .output()
        .unwrap();
    assert!(
        built.status.success(),
        "{}",
        String::from_utf8_lossy(&built.stderr)
    );
    let verified = manytalk()
        .args(["verify", "--project", p, "--kernel", k])
        .output()
        .unwrap();
    assert!(
        verified.status.success(),
        "{}",
        String::from_utf8_lossy(&verified.stdout)
    );
    let tested = manytalk()
        .args(["test", "--project", p, "--kernel", k])
        .output()
        .unwrap();
    assert!(
        tested.status.success(),
        "{}",
        String::from_utf8_lossy(&tested.stdout)
    );
    let ran = manytalk()
        .args([
            "run",
            "--project",
            p,
            "--kernel",
            k,
            "--eval",
            "9 isShapesProbe",
        ])
        .output()
        .unwrap();
    assert_eq!(String::from_utf8_lossy(&ran.stdout).trim_end(), "true");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The count `key` of a `diag.actors` reply (`"reclaimed":N`).
fn count_in(reply: &str, key: &str) -> u64 {
    let at = reply
        .find(&format!("\"{key}\":"))
        .unwrap_or_else(|| panic!("no {key} in {reply}"))
        + key.len()
        + 3;
    reply[at..]
        .chars()
        .take_while(char::is_ascii_digit)
        .collect::<String>()
        .parse()
        .unwrap_or_else(|_| panic!("{key} is no count in {reply}"))
}

/// ADR-023 D.4 (slice WS-W2.3): a long `serve` no longer keeps the idle actors its evaluations
/// dropped. An evaluation spawns three idle actors and keeps none; `diag.actors` lists them; a
/// collection the workspace asks for (`RuntimeDiagnostics collectGarbage`) reclaims them, which
/// `diag.actors` shows by no longer listing them and by counting them among the reclaimed, while
/// the services something reaches stay.
#[test]
fn an_evaluations_idle_actors_are_reclaimed_by_a_collection() {
    let Some(image) = kernel("reclaimed-actors") else {
        return;
    };
    let server = Server::start(&image, &[]);
    let (port, token) = (server.port, server.token.clone());
    let mut socket = upgrade(port, &token);
    send_text(
        &mut socket,
        r#"{"id": 1, "op": "eval.evaluate", "args": {"source": "1 to: 3 do: [ :i | ((Actor spawn: ActorTestRecorder with: (ActorSpec named: 'servedIdle')) reference request: #yourself) value ]. 'spawned'"}}"#,
    );
    let reply = reply_to(&mut socket, 1);
    assert!(reply.contains("spawned"), "{reply}");
    send_text(&mut socket, r#"{"id": 2, "op": "diag.actors", "args": {}}"#);
    let before = reply_to(&mut socket, 2);
    assert_eq!(
        before.matches("\"name\":\"servedIdle\"").count(),
        3,
        "{before}"
    );
    let reclaimed = count_in(&before, "reclaimed");
    let mut after = String::new();
    for attempt in 0..50u32 {
        let id = 10 + 2 * attempt;
        send_text(
            &mut socket,
            &format!(
                r#"{{"id": {id}, "op": "eval.evaluate", "args": {{"source": "RuntimeDiagnostics collectGarbage. 'collected'"}}}}"#
            ),
        );
        let collected = reply_to(&mut socket, id);
        assert!(collected.contains("collected"), "{collected}");
        send_text(
            &mut socket,
            &format!(r#"{{"id": {}, "op": "diag.actors", "args": {{}}}}"#, id + 1),
        );
        after = reply_to(&mut socket, id + 1);
        if !after.contains("\"name\":\"servedIdle\"") {
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(
        !after.contains("\"name\":\"servedIdle\""),
        "the idle actors were never reclaimed: {after}"
    );
    assert!(count_in(&after, "reclaimed") >= reclaimed + 3, "{after}");
    for name in ["Transcript", "SystemChangeNotifier", "web server"] {
        assert!(
            after.contains(&format!("\"name\":\"{name}\"")),
            "{name}, which something reaches, stays: {after}"
        );
    }
    let (rest, err) = server.finish();
    assert_eq!(rest, "");
    assert!(
        !err.contains(&token),
        "the token leaked to standard error: {err}"
    );
    let _ = std::fs::remove_dir_all(image.parent().unwrap());
}

// ---------------------------------------------------------------------------------------------
// `serve --mcp`: Streamable HTTP at /mcp (ADR-035 C.5, D.3, D.5, E.4; slice WS-MC3).
// ---------------------------------------------------------------------------------------------

/// The modern revision's `_meta` (ADR-035 C.2).
const MODERN_META: &str = r#""_meta":{"io.modelcontextprotocol/protocolVersion":"2026-07-28","io.modelcontextprotocol/clientCapabilities":{}}"#;

/// A `manytalk serve --mcp` on `--port 0` with its MCP token's file in a scratch directory, the
/// token read from that file — never from an output (D.8).
struct McpServer {
    server: Server,
    token: String,
    token_file: PathBuf,
}

impl McpServer {
    /// Starts `manytalk serve --mcp --mcp-token-file <dir>/mcp.token` on `image` with `extra`
    /// arguments, standard input a pipe the test holds.
    fn start(image: &Path, extra: &[&str]) -> McpServer {
        McpServer::start_from(manytalk(), image, extra)
    }

    /// [`start`](Self::start) from `command` (slice WS-RJ3: `common::manytalk_with_descriptors`).
    fn start_from(command: Command, image: &Path, extra: &[&str]) -> McpServer {
        let token_file = image.parent().unwrap().join("tokens").join("mcp.token");
        let mut args = vec![
            "--image",
            image.to_str().unwrap(),
            "--mcp",
            "--mcp-token-file",
            token_file.to_str().unwrap(),
        ];
        args.extend_from_slice(extra);
        let server = Server::start_from(command, &args, true);
        let token = std::fs::read_to_string(&token_file)
            .expect("the MCP token's file is written before the serving line")
            .trim()
            .to_string();
        assert_eq!(token.len(), 32);
        assert!(token.chars().all(|c| c.is_ascii_hexdigit()));
        assert!(
            token != server.token,
            "the MCP token is a token of its own (D.3)"
        );
        McpServer {
            server,
            token,
            token_file,
        }
    }

    /// Stops the server with a `stop` line and answers its status, standard output and error.
    fn stop(mut self) -> (ExitStatus, String, String) {
        let mut stdin = self.server.stdin.take().unwrap();
        writeln!(stdin, "stop").unwrap();
        stdin.flush().unwrap();
        let result = self.server.wait_for_exit();
        drop(stdin);
        result
    }
}

/// One HTTP reply: the status, the head and the body.
#[derive(Debug)]
struct Reply {
    status: u16,
    head: String,
    body: String,
}

impl Reply {
    /// The value of the header `name` (in any case), or `None`.
    fn header(&self, name: &str) -> Option<String> {
        self.head.lines().find_map(|line| {
            let (key, value) = line.split_once(':')?;
            key.trim()
                .eq_ignore_ascii_case(name)
                .then(|| value.trim().to_string())
        })
    }
}

/// Sends one HTTP request to the server on `port` over a fresh connection — `Host` naming the
/// server unless `headers` names another — and reads the whole reply (`Connection: close`).
fn http(port: u16, method: &str, target: &str, headers: &[(&str, &str)], body: &str) -> Reply {
    let mut stream = connect(port);
    write_request(&mut stream, port, method, target, headers, body);
    let mut response = Vec::new();
    stream.read_to_end(&mut response).unwrap();
    parse_reply(&response)
}

fn write_request(
    stream: &mut TcpStream,
    port: u16,
    method: &str,
    target: &str,
    headers: &[(&str, &str)],
    body: &str,
) {
    let mut request = format!("{method} {target} HTTP/1.1\r\n");
    if !headers
        .iter()
        .any(|(name, _)| name.eq_ignore_ascii_case("host"))
    {
        request.push_str(&format!("Host: 127.0.0.1:{port}\r\n"));
    }
    for (name, value) in headers {
        request.push_str(&format!("{name}: {value}\r\n"));
    }
    request.push_str(&format!("Content-Length: {}\r\n\r\n{body}", body.len()));
    stream.write_all(request.as_bytes()).unwrap();
    stream.flush().unwrap();
}

fn parse_reply(response: &[u8]) -> Reply {
    let text = String::from_utf8_lossy(response).into_owned();
    let (head, body) = text
        .split_once("\r\n\r\n")
        .unwrap_or_else(|| panic!("no head in {text:?}"));
    let status = head
        .split(' ')
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or_else(|| panic!("no status in {head:?}"));
    Reply {
        status,
        head: head.to_string(),
        body: body.to_string(),
    }
}

/// The headers of an MCP POST: the MCP token as `Authorization: Bearer` (D.3), the content types
/// and `extra`.
fn mcp_headers<'a>(token: &'a str, extra: &[(&'a str, &'a str)]) -> Vec<(&'a str, String)> {
    let mut headers = vec![
        ("Authorization", format!("Bearer {token}")),
        ("Content-Type", "application/json".to_string()),
        ("Accept", "application/json, text/event-stream".to_string()),
    ];
    headers.extend(extra.iter().map(|(name, value)| (*name, value.to_string())));
    headers
}

/// A POST of `body` to `/mcp` with the MCP token and `extra` headers.
fn mcp_post(port: u16, token: &str, extra: &[(&str, &str)], body: &str) -> Reply {
    let headers = mcp_headers(token, extra);
    let borrowed: Vec<(&str, &str)> = headers.iter().map(|(n, v)| (*n, v.as_str())).collect();
    http(port, "POST", "/mcp", &borrowed, body)
}

/// A modern request (2026-07-28): `method` with `params` (an object's members, no braces) and
/// the protocol headers — `Mcp-Name` for a `tools/call` naming `name`.
fn modern(
    port: u16,
    token: &str,
    id: u32,
    method: &str,
    name: Option<&str>,
    params: &str,
) -> Reply {
    let mut extra = vec![
        ("MCP-Protocol-Version", "2026-07-28"),
        ("Mcp-Method", method),
    ];
    if let Some(name) = name {
        extra.push(("Mcp-Name", name));
    }
    let comma = if params.is_empty() { "" } else { "," };
    let body = format!(
        r#"{{"jsonrpc":"2.0","id":{id},"method":"{method}","params":{{{params}{comma}{MODERN_META}}}}}"#
    );
    mcp_post(port, token, &extra, &body)
}

/// Slice WS-RJ3 (ADR-035 C.5, D.3): silent connections to an unsupervised `serve --mcp` under the
/// macOS default descriptor limit, 256, set in the server before it starts — up to a hundred a
/// second for eight seconds, each kept open without a byte — leave its clients served: a genuine
/// request answered within two seconds every time, a tab's WebSocket and an evaluation's event
/// stream open across the flood and answering after it; the server closes the silent ones
/// unanswered, all but the last few that wait for their request. Before the slice each became a
/// connection task polling it on one of the pool's four threads, and the genuine requests queued
/// behind them unanswered.
#[test]
fn silent_connections_to_the_served_port_leave_its_clients_served() {
    let Some(image) = kernel("flood") else {
        return;
    };
    let mcp = McpServer::start_from(common::manytalk_with_descriptors(256), &image, &[]);
    let port = mcp.server.port;
    let mut socket = upgrade(port, &mcp.server.token);
    let opened = modern_call(port, &mcp.token, 1, "open_workspace", "{}");
    let handle = json_string(&opened.body, "workspace").expect("a handle");
    // An evaluation answered as an event stream: a progress every five seconds, its answer at
    // fourteen.
    let stream = {
        let token = mcp.token.clone();
        let body = format!(
            r#"{{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{{"name":"evaluate","arguments":{{"workspace":"{handle}","source":"(SystemClock sleepMillis: 14000). 6 * 7","timeoutSeconds":60}},"_meta":{{"progressToken":"p-2",{}}}}}}}"#,
            &MODERN_META[9..MODERN_META.len() - 1]
        );
        std::thread::spawn(move || {
            let mut stream = connect(port);
            let headers = mcp_headers(
                &token,
                &[
                    ("MCP-Protocol-Version", "2026-07-28"),
                    ("Mcp-Method", "tools/call"),
                    ("Mcp-Name", "evaluate"),
                ],
            );
            let borrowed: Vec<(&str, &str)> =
                headers.iter().map(|(n, v)| (*n, v.as_str())).collect();
            write_request(&mut stream, port, "POST", "/mcp", &borrowed, &body);
            let mut answer = Vec::new();
            let _ = stream.read_to_end(&mut answer);
            String::from_utf8_lossy(&answer).into_owned()
        })
    };
    std::thread::sleep(Duration::from_millis(500));
    let flood = common::Flood::start(port, 100);
    let bearer = format!("Bearer {}", mcp.token);
    let mut slowest = Duration::ZERO;
    let until = Instant::now() + Duration::from_secs(8);
    while Instant::now() < until {
        let started = Instant::now();
        let reply = http(port, "GET", "/mcp", &[("Authorization", &bearer)], "");
        assert_eq!(reply.status, 405, "a genuine request beside the flood");
        slowest = slowest.max(started.elapsed());
        std::thread::sleep(Duration::from_millis(200));
    }
    let (silent, closed, _) = flood.stop();
    send_text(
        &mut socket,
        r#"{"id": 3, "op": "eval.evaluate", "args": {"source": "3 + 4"}}"#,
    );
    let reply = reply_to(&mut socket, 3);
    assert!(reply.contains("\"printString\":\"7\""), "{reply}");
    let answer = stream.join().unwrap();
    assert!(
        answer.contains("text/event-stream")
            && answer.contains("notifications/progress")
            && answer.contains("42"),
        "{answer}"
    );
    let info = modern_call(port, &mcp.token, 4, "image_info", "{}");
    assert_eq!(info.status, 200, "{info:?}");
    // More than the limit holds (a hundred a second asked, the connects' own time between them).
    assert!(silent > 400, "{silent} silent connections");
    assert!(
        closed + mt_net::PENDING_MAX >= silent,
        "{closed} of {silent} silent connections closed"
    );
    assert!(
        slowest < Duration::from_secs(2),
        "a genuine request took {slowest:?} beside {silent} silent connections"
    );
    drop(socket);
    let (status, _, errors) = mcp.stop();
    assert!(status.success(), "{errors}");
}

/// Slice WS-RJ3: an accept that finds no descriptor free is no error. Under a limit of 24
/// descriptors, set in the server before it starts, two dozen tabs' WebSockets take what the
/// connections that wait for their request leave (three at this limit), and silent connections
/// keep coming beside them: the server stays up — before each accept it looks for a free
/// descriptor (macOS's accept drops a connection it finds none for), and closes a waiting
/// connection for it or waits —, its CPU time is printed (the tabs' sessions poll, so a debug
/// build's is no bound), and once the tabs have closed and the server answers again, the next
/// requests beside the flood are each served within two seconds.
/// Before the slice the accepts failed and dropped what came, and a genuine request waited some
/// twelve seconds. (Windows counts no socket against a descriptor limit: there the leg runs
/// without one.)
#[test]
fn an_accept_that_finds_no_descriptor_keeps_the_server_serving() {
    let Some(image) = kernel("exhausted") else {
        return;
    };
    let mut mcp = McpServer::start_from(common::manytalk_with_descriptors(24), &image, &[]);
    let port = mcp.server.port;
    let tabs: Vec<TcpStream> = (0..24)
        .map(|_| {
            let mut tab = connect(port);
            write!(
                tab,
                "GET /ws?token={} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\nSec-WebSocket-Version: 13\r\n\r\n",
                mcp.server.token
            )
            .unwrap();
            tab
        })
        .collect();
    let flood = common::Flood::start(port, 50);
    std::thread::sleep(Duration::from_millis(1500));
    let pid = mcp.server.child.id();
    let before = common::cpu_seconds(pid);
    std::thread::sleep(Duration::from_secs(3));
    let after = common::cpu_seconds(pid);
    if let (Some(before), Some(after)) = (before, after) {
        println!(
            "the server used {:.2} s of CPU in three seconds without descriptors",
            after - before
        );
    }
    assert!(
        mcp.server.child.try_wait().unwrap().is_none(),
        "the server ended without descriptors"
    );
    drop(tabs);
    let closed_at = Instant::now();
    let bearer = format!("Bearer {}", mcp.token);
    // One genuine request through the port: answered 405, or `None` when the connection is
    // refused, dropped or not answered within two seconds.
    let genuine = || {
        let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).ok()?;
        // A connection the server dropped refuses even its options (macOS: `EINVAL`).
        let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
        write!(
            stream,
            "GET /mcp HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nAuthorization: {bearer}\r\n\r\n"
        )
        .ok()?;
        let mut reply = Vec::new();
        stream.read_to_end(&mut reply).ok()?;
        reply.starts_with(b"HTTP/1.1 405").then_some(())
    };
    // The image winds the tabs' sessions down in its own time — a debug build under load takes
    // longer (the review of slice WS-RJ3, m3) —, so the first answer may wait for that; from then
    // on the accept is healthy: three requests more, beside the flood, each answered within its
    // two seconds.
    let served = loop {
        if genuine().is_some() {
            break closed_at.elapsed();
        }
        assert!(
            closed_at.elapsed() < Duration::from_secs(45),
            "no genuine request was served after the tabs closed"
        );
        std::thread::sleep(Duration::from_millis(100));
    };
    for _ in 0..3 {
        assert!(
            genuine().is_some(),
            "a request after the first was not answered in time"
        );
    }
    let (silent, _, _) = flood.stop();
    println!("served {served:?} after the tabs closed, beside {silent} silent connections");
    let (status, _, errors) = mcp.stop();
    assert!(status.success(), "{errors}");
}

/// A modern `tools/call` of `tool` with `arguments` (an object's text).
fn modern_call(port: u16, token: &str, id: u32, tool: &str, arguments: &str) -> Reply {
    modern(
        port,
        token,
        id,
        "tools/call",
        Some(tool),
        &format!(r#""name":"{tool}","arguments":{arguments}"#),
    )
}

/// A legacy session's request (2025-11-25) naming `session`.
fn legacy(port: u16, token: &str, session: &str, id: u32, method: &str, params: &str) -> Reply {
    mcp_post(
        port,
        token,
        &[
            ("Mcp-Session-Id", session),
            ("MCP-Protocol-Version", "2025-11-25"),
        ],
        &format!(r#"{{"jsonrpc":"2.0","id":{id},"method":"{method}","params":{{{params}}}}}"#),
    )
}

/// Opens a legacy session (`initialize`, then `notifications/initialized`) and answers its id.
fn legacy_session(port: u16, token: &str) -> String {
    let reply = mcp_post(
        port,
        token,
        &[],
        r#"{"jsonrpc":"2.0","id":0,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"serve.rs","version":"1"}}}"#,
    );
    assert_eq!(reply.status, 200, "{reply:?}");
    assert!(
        reply.body.contains(r#""protocolVersion":"2025-11-25""#),
        "{reply:?}"
    );
    let session = reply
        .header("Mcp-Session-Id")
        .unwrap_or_else(|| panic!("no Mcp-Session-Id: {reply:?}"));
    assert_eq!(session.len(), 32, "{session}");
    let initialized = mcp_post(
        port,
        token,
        &[("Mcp-Session-Id", &session)],
        r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
    );
    assert_eq!(initialized.status, 202, "{initialized:?}");
    assert_eq!(initialized.body, "");
    session
}

/// The workspace handle an `open_workspace` reply names.
fn workspace_of(reply: &Reply) -> String {
    json_string(&reply.body, "workspace").unwrap_or_else(|| panic!("no workspace: {reply:?}"))
}

/// `text` with every one of `tokens` replaced by `<token>`, for a failing assertion's message (the
/// review of slice WS-MC3, n5): no test prints a token.
fn redacted(text: &str, tokens: &[&str]) -> String {
    tokens
        .iter()
        .filter(|token| !token.is_empty())
        .fold(text.to_string(), |text, token| {
            text.replace(token, "<token>")
        })
}

/// The outputs of a stopped server hold neither token (D.8).
fn assert_no_token(outputs: &[&str], tokens: &[&str]) {
    for output in outputs {
        for token in tokens {
            assert!(
                !output.contains(token),
                "a token leaked: {}",
                redacted(output, tokens)
            );
        }
    }
}

/// ADR-035 C.2, C.5 and D.3 over a real socket, in both eras: the modern revision served
/// statelessly with its protocol headers checked against the body (HeaderMismatch); the legacy one
/// in a session whose id the initialize's response names, a session it does not hold 404, DELETE
/// ending it; a notification 202 and GET 405; each token refused on the other's routes (401 with
/// `WWW-Authenticate: Bearer` on `/mcp`, 403 on the page and `/ws`); `Host` on every route and
/// `Origin` on `/mcp` and `/ws`; the MCP token's file made for its user alone and removed at the
/// clean stop, and neither token on an output.
#[test]
fn the_mcp_endpoint_serves_both_eras_and_each_token_opens_its_own_routes() {
    let Some(image) = kernel("mcp-eras") else {
        return;
    };
    let mcp = McpServer::start(&image, &[]);
    let (port, page, token) = (mcp.server.port, mcp.server.token.clone(), mcp.token.clone());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&mcp.token_file)
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600);
    }

    // The modern era: discovery, the tool list, a call, with the headers mirroring the body.
    let discover = modern(port, &token, 1, "server/discover", None, "");
    assert_eq!(discover.status, 200, "{discover:?}");
    assert_eq!(
        discover.header("Content-Type").as_deref(),
        Some("application/json")
    );
    assert!(
        discover
            .body
            .contains(r#""supportedVersions":["2026-07-28","2025-11-25","2025-06-18"]"#),
        "{discover:?}"
    );
    let list = modern(port, &token, 2, "tools/list", None, "");
    assert!(list.body.contains(r#""name":"evaluate""#), "{list:?}");
    let info = modern_call(port, &token, 3, "image_info", "{}");
    assert_eq!(info.status, 200, "{info:?}");
    assert!(
        info.body.contains(r#"\"transport\":\"http\""#)
            || info.body.contains(r#""transport":"http""#),
        "{info:?}"
    );
    // A header missing or not matching the body is 400 with HeaderMismatch (-32020).
    for extra in [
        vec![("Mcp-Method", "tools/call"), ("Mcp-Name", "image_info")],
        vec![
            ("MCP-Protocol-Version", "2026-07-28"),
            ("Mcp-Name", "image_info"),
        ],
        vec![
            ("MCP-Protocol-Version", "2026-07-28"),
            ("Mcp-Method", "tools/call"),
        ],
        vec![
            ("MCP-Protocol-Version", "2026-07-28"),
            ("Mcp-Method", "tools/list"),
            ("Mcp-Name", "image_info"),
        ],
        vec![
            ("MCP-Protocol-Version", "2026-07-28"),
            ("Mcp-Method", "tools/call"),
            ("Mcp-Name", "list_packages"),
        ],
        vec![
            ("MCP-Protocol-Version", "2025-11-25"),
            ("Mcp-Method", "tools/call"),
            ("Mcp-Name", "image_info"),
        ],
    ] {
        let reply = mcp_post(
            port,
            &token,
            &extra,
            &format!(
                r#"{{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{{"name":"image_info","arguments":{{}},{MODERN_META}}}}}"#
            ),
        );
        assert_eq!(reply.status, 400, "{extra:?}: {reply:?}");
        assert!(reply.body.contains(r#""code":-32020"#), "{reply:?}");
    }
    // Mcp-Name in its Base64 sentinel form ("image_info").
    let encoded = mcp_post(
        port,
        &token,
        &[
            ("MCP-Protocol-Version", "2026-07-28"),
            ("Mcp-Method", "tools/call"),
            ("Mcp-Name", "=?base64?aW1hZ2VfaW5mbw==?="),
        ],
        &format!(
            r#"{{"jsonrpc":"2.0","id":5,"method":"tools/call","params":{{"name":"image_info","arguments":{{}},{MODERN_META}}}}}"#
        ),
    );
    assert_eq!(encoded.status, 200, "{encoded:?}");
    // A method not found is 404 with -32601, an unsupported revision 400; a body that is no JSON
    // 400 with -32700, a batch 400.
    let unknown = modern(port, &token, 6, "ping", None, "");
    assert_eq!(unknown.status, 404, "{unknown:?}");
    assert!(unknown.body.contains(r#""code":-32601"#), "{unknown:?}");
    let future = mcp_post(
        port,
        &token,
        &[
            ("MCP-Protocol-Version", "2027-01-01"),
            ("Mcp-Method", "tools/list"),
        ],
        r#"{"jsonrpc":"2.0","id":7,"method":"tools/list","params":{"_meta":{"io.modelcontextprotocol/protocolVersion":"2027-01-01","io.modelcontextprotocol/clientCapabilities":{}}}}"#,
    );
    assert_eq!(future.status, 400, "{future:?}");
    assert!(future.body.contains(r#""supported""#), "{future:?}");
    assert_eq!(mcp_post(port, &token, &[], "not json").status, 400);
    assert_eq!(mcp_post(port, &token, &[], "[]").status, 400);

    // The legacy era: a session named by Mcp-Session-Id.
    let session = legacy_session(port, &token);
    let packages = legacy(
        port,
        &token,
        &session,
        8,
        "tools/call",
        r#""name":"list_packages","arguments":{}"#,
    );
    assert_eq!(packages.status, 200, "{packages:?}");
    assert!(packages.body.contains("Kernel-Objects"), "{packages:?}");
    assert!(
        !packages.body.contains("resultType"),
        "no modern field in a legacy reply: {packages:?}"
    );
    let ping = legacy(port, &token, &session, 9, "ping", "");
    assert!(ping.body.contains(r#""result":{}"#), "{ping:?}");
    // Without a session id a legacy request is 400, with one the endpoint does not hold 404.
    let anonymous = mcp_post(
        port,
        &token,
        &[],
        r#"{"jsonrpc":"2.0","id":10,"method":"tools/list","params":{}}"#,
    );
    assert_eq!(anonymous.status, 400, "{anonymous:?}");
    let stranger = legacy(
        port,
        &token,
        "0123456789abcdef0123456789abcdef",
        11,
        "tools/list",
        "",
    );
    assert_eq!(stranger.status, 404, "{stranger:?}");
    // DELETE ends the session; afterwards it is 404.
    let delete = http(
        port,
        "DELETE",
        "/mcp",
        &[
            ("Authorization", &format!("Bearer {token}")),
            ("Mcp-Session-Id", &session),
        ],
        "",
    );
    assert_eq!(delete.status, 200, "{delete:?}");
    assert_eq!(legacy(port, &token, &session, 12, "ping", "").status, 404);
    // GET is 405: no stream of the server's own.
    let get_mcp = http(
        port,
        "GET",
        "/mcp",
        &[("Authorization", &format!("Bearer {token}"))],
        "",
    );
    assert_eq!(get_mcp.status, 405, "{get_mcp:?}");

    // Each token opens its own routes alone (D.3).
    for bearer in [
        None,
        Some(page.as_str()),
        Some("0123456789abcdef0123456789abcdef"),
    ] {
        let mut headers = vec![("Content-Type", "application/json".to_string())];
        if let Some(bearer) = bearer {
            headers.push(("Authorization", format!("Bearer {bearer}")));
        }
        let borrowed: Vec<(&str, &str)> = headers.iter().map(|(n, v)| (*n, v.as_str())).collect();
        let refused = http(
            port,
            "POST",
            "/mcp",
            &borrowed,
            r#"{"jsonrpc":"2.0","id":1,"method":"tools/list","params":{}}"#,
        );
        assert_eq!(refused.status, 401, "{refused:?}");
        assert_eq!(
            refused.header("WWW-Authenticate").as_deref(),
            Some("Bearer")
        );
    }
    let query = http(port, "POST", &format!("/mcp?token={page}"), &[], "{}");
    assert_eq!(
        query.status, 401,
        "the page's token in a query opens no /mcp"
    );
    assert_eq!(
        get(port, &format!("/?token={token}")).0,
        403,
        "the MCP token opens no page"
    );
    assert_eq!(get(port, &format!("/?token={page}")).0, 200);
    let mut ws = connect(port);
    write!(ws, "GET /ws?token={token} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\nSec-WebSocket-Version: 13\r\n\r\n").unwrap();
    assert!(
        read_head(&mut ws).starts_with("HTTP/1.1 403"),
        "the MCP token opens no /ws"
    );

    // Host on every route, Origin on /mcp and /ws (D.3).
    let localhost = format!("localhost:{port}");
    let evil = format!("evil.example:{port}");
    assert_eq!(
        http(
            port,
            "GET",
            &format!("/?token={page}"),
            &[("Host", &localhost)],
            ""
        )
        .status,
        307,
        "the page is at home at 127.0.0.1"
    );
    // A number that runs no evaluation: the words of `manytalk mcp` (McpEndpointTest).
    let unknown = modern_call(port, &token, 90, "cancel_evaluation", r#"{"pid":999999}"#);
    assert!(
        unknown
            .body
            .contains("notFound: no evaluation runs in process 999999: it has ended, or"),
        "{unknown:?}"
    );
    for target in [
        format!("/?token={page}"),
        "/web/app.js".to_string(),
        format!("/ws?token={page}"),
    ] {
        let shown = redacted(&target, &[&page, &token]);
        assert_eq!(
            http(port, "GET", &target, &[("Host", &evil)], "").status,
            403,
            "{shown}"
        );
        assert_eq!(
            http(port, "GET", &target, &[("Host", "127.0.0.1")], "").status,
            403,
            "{shown}"
        );
    }
    let mut rebound = mcp_headers(&token, &[]);
    rebound.push(("Host", evil.clone()));
    let borrowed: Vec<(&str, &str)> = rebound.iter().map(|(n, v)| (*n, v.as_str())).collect();
    assert_eq!(http(port, "POST", "/mcp", &borrowed, "{}").status, 403);
    let foreign = modern_with_origin(port, &token, "http://evil.example");
    assert_eq!(foreign.status, 403, "{foreign:?}");
    let own = modern_with_origin(port, &token, &format!("http://127.0.0.1:{port}"));
    assert_eq!(own.status, 200, "{own:?}");
    let mut upgrade_from_elsewhere = connect(port);
    write!(upgrade_from_elsewhere, "GET /ws?token={page} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nOrigin: http://evil.example\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\nSec-WebSocket-Version: 13\r\n\r\n").unwrap();
    assert!(read_head(&mut upgrade_from_elsewhere).starts_with("HTTP/1.1 403"));
    let (_tab, attached) = upgrade_presenting(port, &page, None);
    assert!(attached.contains("session.attached"));

    // `manytalk mcp header` prints the header from the file (D.3); the clean stop removes it.
    let helper = manytalk()
        .args([
            "mcp",
            "header",
            "--token-file",
            mcp.token_file.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(helper.status.success());
    assert!(
        String::from_utf8_lossy(&helper.stdout)
            == format!("{{\"Authorization\": \"Bearer {token}\"}}\n"),
        "mcp header does not print the header (its output not shown: it holds the token)"
    );
    assert!(helper.stderr.is_empty());
    let token_file = mcp.token_file.clone();
    let (status, rest, err) = mcp.stop();
    assert_eq!(status.code(), Some(0), "stderr: {err}");
    assert!(
        err.contains("its token is in"),
        "standard error names the file: {err}"
    );
    assert_no_token(&[&rest, &err], &[&token, &page]);
    assert!(
        !token_file.exists(),
        "the clean stop removes the MCP token's file"
    );
    let missing = manytalk()
        .args([
            "mcp",
            "header",
            "--token-file",
            token_file.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert_eq!(missing.status.code(), Some(1));
    assert!(missing.stdout.is_empty());
    let _ = std::fs::remove_dir_all(image.parent().unwrap());
}

/// A modern `tools/list` carrying `Origin: origin`.
fn modern_with_origin(port: u16, token: &str, origin: &str) -> Reply {
    mcp_post(
        port,
        token,
        &[
            ("MCP-Protocol-Version", "2026-07-28"),
            ("Mcp-Method", "tools/list"),
            ("Origin", origin),
        ],
        &format!(r#"{{"jsonrpc":"2.0","id":1,"method":"tools/list","params":{{{MODERN_META}}}}}"#),
    )
}

/// Reads an event stream's next event's data line, or `None` at its end.
fn next_event(reader: &mut BufReader<TcpStream>) -> Option<String> {
    let mut data = None;
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).unwrap_or(0) == 0 {
            return data;
        }
        let line = line.trim_end_matches(['\r', '\n']);
        if line.is_empty() {
            if data.is_some() {
                return data;
            }
            continue;
        }
        if let Some(rest) = line.strip_prefix("data: ") {
            data = Some(rest.to_string());
        }
    }
}

/// ADR-035 C.5 and E.4 over a real socket, the modern revision: an evaluation with a
/// `progressToken` is answered as an event stream (`text/event-stream`, `X-Accel-Buffering: no`)
/// of its `notifications/progress`, then its response; a closed stream cancels its request, so
/// that the workspace's next evaluation, which waits for the one before, answers at once; a
/// request without progress is a JSON object.
#[test]
fn an_mcp_evaluation_streams_its_progress_and_a_closed_stream_cancels_it() {
    let Some(image) = kernel("mcp-stream") else {
        return;
    };
    let mcp = McpServer::start(&image, &[]);
    let (port, token) = (mcp.server.port, mcp.token.clone());
    let open = modern_call(port, &token, 1, "open_workspace", r#"{"name":"stream"}"#);
    let workspace = workspace_of(&open);
    // E.4 over HTTP: an evaluation's limit is at most 240 s, below Claude Code's idle window.
    let over = modern_call(
        port,
        &token,
        9,
        "evaluate",
        &format!(r#"{{"workspace":"{workspace}","source":"1","timeoutSeconds":241}}"#),
    );
    assert!(
        over.body.contains("between 1 and 240"),
        "the HTTP bound of a call: {over:?}"
    );

    // Progress, then the response, on one stream.
    let body = format!(
        r#"{{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{{"name":"evaluate","arguments":{{"workspace":"{workspace}","source":"SystemClock sleepMillis: 6000. 42"}},"_meta":{{"progressToken":"p-1","io.modelcontextprotocol/protocolVersion":"2026-07-28","io.modelcontextprotocol/clientCapabilities":{{}}}}}}}}"#
    );
    let headers = mcp_headers(
        &token,
        &[
            ("MCP-Protocol-Version", "2026-07-28"),
            ("Mcp-Method", "tools/call"),
            ("Mcp-Name", "evaluate"),
        ],
    );
    let borrowed: Vec<(&str, &str)> = headers.iter().map(|(n, v)| (*n, v.as_str())).collect();
    let mut stream = connect(port);
    write_request(&mut stream, port, "POST", "/mcp", &borrowed, &body);
    let mut reader = BufReader::new(stream);
    let head = read_head_buffered(&mut reader);
    assert!(head.starts_with("HTTP/1.1 200"), "{head}");
    assert!(head.contains("Content-Type: text/event-stream"), "{head}");
    assert!(head.contains("X-Accel-Buffering: no"), "{head}");
    let progress = next_event(&mut reader).expect("a progress notification");
    assert!(
        progress.contains(r#""method":"notifications/progress""#),
        "{progress}"
    );
    assert!(progress.contains(r#""progressToken":"p-1""#), "{progress}");
    let mut last = progress;
    while !last.contains(r#""id":2"#) {
        last = next_event(&mut reader).expect("the response ends the stream");
    }
    assert!(last.contains(r#""printString":"42""#), "{last}");
    assert!(
        next_event(&mut reader).is_none(),
        "the response ends the stream"
    );

    // A closed stream cancels its request (C.5): the next evaluation of the workspace answers
    // long before the 60 s the first would sleep.
    let long = format!(
        r#"{{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{{"name":"evaluate","arguments":{{"workspace":"{workspace}","source":"SystemClock sleepMillis: 60000. 1","timeoutSeconds":120}},"_meta":{{"progressToken":"p-2","io.modelcontextprotocol/protocolVersion":"2026-07-28","io.modelcontextprotocol/clientCapabilities":{{}}}}}}}}"#
    );
    let mut stream = connect(port);
    write_request(&mut stream, port, "POST", "/mcp", &borrowed, &long);
    let mut reader = BufReader::new(stream);
    assert!(read_head_buffered(&mut reader).contains("text/event-stream"));
    assert!(
        next_event(&mut reader)
            .unwrap()
            .contains("notifications/progress")
    );
    drop(reader);
    let started = Instant::now();
    let after = modern_call(
        port,
        &token,
        4,
        "evaluate",
        &format!(r#"{{"workspace":"{workspace}","source":"3 + 4"}}"#),
    );
    assert_eq!(after.status, 200, "{after:?}");
    assert_eq!(
        after.header("Content-Type").as_deref(),
        Some("application/json")
    );
    assert!(after.body.contains(r#""printString":"7""#), "{after:?}");
    assert!(
        started.elapsed() < Duration::from_secs(30),
        "the cancelled evaluation held up its workspace for {:?}",
        started.elapsed()
    );
    let (status, rest, err) = mcp.stop();
    assert_eq!(status.code(), Some(0), "stderr: {err}");
    assert_no_token(&[&rest, &err], &[&token]);
    let _ = std::fs::remove_dir_all(image.parent().unwrap());
}

/// Reads an HTTP head through a buffered reader.
fn read_head_buffered(reader: &mut BufReader<TcpStream>) -> String {
    let mut head = String::new();
    loop {
        let mut line = String::new();
        assert_ne!(
            reader.read_line(&mut line).unwrap(),
            0,
            "closed inside the head: {head}"
        );
        if line == "\r\n" {
            return head;
        }
        head.push_str(&line);
    }
}

/// ADR-035 C.2 and C.5, the legacy revision: a disconnect is no cancellation, but
/// `notifications/cancelled` naming the request in its session is — its POST, still waiting,
/// ends without a reply, the workspace goes on, and another session's request of the same id is
/// not touched.
#[test]
fn a_legacy_cancel_ends_its_call_and_the_workspace_goes_on() {
    let Some(image) = kernel("mcp-legacy-cancel") else {
        return;
    };
    let mcp = McpServer::start(&image, &[]);
    let (port, token) = (mcp.server.port, mcp.token.clone());
    let session = legacy_session(port, &token);
    let other = legacy_session(port, &token);
    let open = legacy(
        port,
        &token,
        &session,
        1,
        "tools/call",
        r#""name":"open_workspace","arguments":{}"#,
    );
    let workspace = workspace_of(&open);
    let open_other = legacy(
        port,
        &token,
        &other,
        1,
        "tools/call",
        r#""name":"open_workspace","arguments":{}"#,
    );
    let other_workspace = workspace_of(&open_other);
    let call = |session: &str, workspace: &str, id: u32, source: &str| {
        format!(
            r#"{{"jsonrpc":"2.0","id":{id},"method":"tools/call","params":{{"name":"evaluate","arguments":{{"workspace":"{workspace}","source":"{source}"}}}}}}"#
        )
        .replace("SESSION", session)
    };
    let headers = |session: &str| {
        mcp_headers(&token, &[])
            .into_iter()
            .chain([("Mcp-Session-Id", session.to_string())])
            .collect::<Vec<_>>()
    };
    // Both sessions run a long evaluation under the same request id, 7.
    let mut waiting = Vec::new();
    for (session, workspace) in [(&session, &workspace), (&other, &other_workspace)] {
        let mut stream = connect(port);
        let owned = headers(session);
        let borrowed: Vec<(&str, &str)> = owned.iter().map(|(n, v)| (*n, v.as_str())).collect();
        write_request(
            &mut stream,
            port,
            "POST",
            "/mcp",
            &borrowed,
            &call(session, workspace, 7, "SystemClock sleepMillis: 4000. 99"),
        );
        waiting.push(stream);
    }
    std::thread::sleep(Duration::from_millis(500));
    let cancel = mcp_post(
        port,
        &token,
        &[("Mcp-Session-Id", &session)],
        r#"{"jsonrpc":"2.0","method":"notifications/cancelled","params":{"requestId":7,"reason":"the test"}}"#,
    );
    assert_eq!(cancel.status, 202, "{cancel:?}");
    // The cancelled call gets no JSON-RPC reply: its POST is answered 202 with no body (the
    // review's m5).
    let mut first = Vec::new();
    waiting[0].read_to_end(&mut first).unwrap();
    let first = parse_reply(&first);
    assert_eq!(first.status, 202, "the cancelled call: {first:?}");
    assert_eq!(first.body, "", "the cancelled call: {first:?}");
    let mut second = Vec::new();
    waiting[1].read_to_end(&mut second).unwrap();
    let second = parse_reply(&second);
    assert!(
        second.body.contains(r#""printString":"99""#),
        "the other session's call 7 ran on: {second:?}"
    );
    // Refused only while the cancelled turn unwinds past the session's grace (slice WS-LIM), which
    // a busy machine may bring about.
    let deadline = Instant::now() + PATIENCE;
    let after = loop {
        let after = legacy(
            port,
            &token,
            &session,
            8,
            "tools/call",
            &format!(
                r#""name":"evaluate","arguments":{{"workspace":"{workspace}","source":"1 + 1"}}"#
            ),
        );
        if !after.body.contains("evaluatorBusy") {
            break after;
        }
        assert!(Instant::now() < deadline, "never free: {after:?}");
        std::thread::sleep(Duration::from_millis(50));
    };
    assert!(after.body.contains(r#""printString":"2""#), "{after:?}");
    let (status, rest, err) = mcp.stop();
    assert_eq!(status.code(), Some(0), "stderr: {err}");
    assert_no_token(&[&rest, &err], &[&token]);
    let _ = std::fs::remove_dir_all(image.parent().unwrap());
}

/// Slice WS-LIM (§8.3; ADR-035 E.3, E.4, C.3): work that goes on after its cancel, in a cleanup of
/// `ensure:` that never ends, beside a `serve --mcp` with two tabs. The first tab's evaluation,
/// cancelled from a Processes view, is answered after the session's grace with the process that
/// still runs, and the tab's next evaluation refused at once; the second tab's test run leaves its
/// two such tests, names them and evaluates again; a call of `/mcp` past its limit is answered
/// too. A `stop` then ends the server within the test's patience, with all of them still running.
fn work_that_never_ends_keeps_no_tab_and_no_stop(executor: &str, kind: &str) {
    let Some(image) = kernel(&format!("lasting{executor}-{kind}")) else {
        return;
    };
    let mcp = McpServer::start(&image, &[executor]);
    let (port, token) = (mcp.server.port, mcp.token.clone());
    let workspace = workspace_of(&modern_call(port, &token, 1, "open_workspace", "{}"));
    let other = workspace_of(&modern_call(port, &token, 2, "open_workspace", "{}"));
    let evaluate = |id: u32, workspace: &str, source: &str, limit: u32| {
        modern_call(
            port,
            &token,
            id,
            "evaluate",
            &format!(
                r#"{{"workspace":"{workspace}","source":"{source}","timeoutSeconds":{limit}}}"#
            ),
        )
    };
    let held = evaluate(
        3,
        &other,
        &format!("LastingCleanupFixture hold: #{kind}. 1"),
        60,
    );
    assert!(held.body.contains(r#""printString":"1""#), "{held:?}");

    // The first tab's evaluation, cancelled in its cleanup.
    let mut tab = upgrade(port, &mcp.server.token);
    send_text(
        &mut tab,
        r#"{"id": 1, "op": "eval.evaluate", "args": {"source": "LastingCleanupFixture cleanUpAfter42"}}"#,
    );
    let deadline = Instant::now() + PATIENCE;
    while !evaluate(4, &other, "LastingCleanupFixture hasBegun", 60)
        .body
        .contains(r#""printString":"true""#)
    {
        assert!(Instant::now() < deadline, "the cleanup never began");
        std::thread::sleep(Duration::from_millis(20));
    }
    send_text(
        &mut tab,
        r#"{"id": 2, "op": "server.evaluations", "args": {}}"#,
    );
    let pid = json_number(&reply_to(&mut tab, 2), "pid").expect("the evaluation's pid");
    send_text(
        &mut tab,
        &format!(r#"{{"id": 3, "op": "server.cancelEvaluation", "args": {{"pid": {pid}}}}}"#),
    );
    let cancelled = reply_to(&mut tab, 1);
    assert!(
        cancelled.contains("\"tag\":\"evaluationCancelled\""),
        "{cancelled}"
    );
    assert!(cancelled.contains("\"stillRunning\":["), "{cancelled}");
    assert!(
        cancelled.contains(&format!(
            "was asked to stop, but is still running as process {pid} "
        )),
        "{cancelled}"
    );
    send_text(
        &mut tab,
        r#"{"id": 5, "op": "eval.evaluate", "args": {"source": "3 + 4"}}"#,
    );
    let refused = reply_to(&mut tab, 5);
    assert!(refused.contains("\"tag\":\"evaluatorBusy\""), "{refused}");

    // The second tab's test run: with a longer limit again where a busy machine let a limit pass
    // before a held test was in its cleanup.
    let mut second = upgrade(port, &mcp.server.token);
    let (mut id, mut limit) = (1, 2_000);
    let run = loop {
        send_text(
            &mut second,
            &format!(
                r#"{{"id": {id}, "op": "test.run", "args": {{"class": "LastingCleanupFixture", "timeoutMillis": {limit}}}}}"#
            ),
        );
        let reply = reply_to(&mut second, id);
        if reply.matches("\"process\":").count() == 2 || limit > 20_000 {
            break reply;
        }
        (id, limit) = (id + 1, limit * 4);
    };
    for expected in [
        "\"passed\":2",
        "\"errors\":2",
        "\"stillRunning\":[",
        ">>testFailsAndCleansUpWhenHeld\"",
        ">>testParksAndCleansUpWhenHeld\"",
    ] {
        assert!(run.contains(expected), "{expected}: {run}");
    }
    send_text(
        &mut second,
        r#"{"id": 90, "op": "eval.evaluate", "args": {"source": "3 + 4"}}"#,
    );
    let free = reply_to(&mut second, 90);
    assert!(free.contains("\"printString\":\"7\""), "{free}");

    // An evaluation of a workspace past its limit.
    let past = evaluate(5, &workspace, "LastingCleanupFixture cleanUpAfter42", 2);
    assert!(past.body.contains(r#""tag":"timeout""#), "{past:?}");
    assert!(past.body.contains(r#""stillRunning":["#), "{past:?}");

    let page_token = mcp.server.token.clone();
    let (status, rest, err) = mcp.stop();
    assert_eq!(status.code(), Some(0), "stderr: {err}");
    assert_no_token(&[&rest, &err], &[&token, &page_token]);
    let _ = std::fs::remove_dir_all(image.parent().unwrap());
}

#[test]
fn a_waiting_cleanup_that_never_ends_keeps_no_tab_and_no_stop() {
    work_that_never_ends_keeps_no_tab_and_no_stop("--parallel", "waiting");
}

#[test]
fn a_computing_cleanup_that_never_ends_keeps_no_tab_and_no_stop() {
    work_that_never_ends_keeps_no_tab_and_no_stop("--parallel", "computing");
}

#[test]
fn a_waiting_cleanup_that_never_ends_keeps_no_tab_and_no_stop_under_the_reference_executor() {
    work_that_never_ends_keeps_no_tab_and_no_stop("--reference", "waiting");
}

#[test]
fn a_computing_cleanup_that_never_ends_keeps_no_tab_and_no_stop_under_the_reference_executor() {
    work_that_never_ends_keeps_no_tab_and_no_stop("--reference", "computing");
}

/// ADR-035 D.5 over HTTP: under `--mcp-tools read` the MCP token of its own is a boundary — the
/// tool list holds browsing, the transcript, `image_info` and the diagnostics alone, and a call of
/// any other tool (evaluate, a workspace, a code change, the cancel) is refused before effect,
/// while the token opens no page and no `/ws`.
#[test]
fn the_read_only_profile_is_a_boundary_over_http() {
    let Some(image) = kernel("mcp-read") else {
        return;
    };
    let mcp = McpServer::start(&image, &["--mcp-tools", "read"]);
    let (port, token) = (mcp.server.port, mcp.token.clone());
    let list = modern(port, &token, 1, "tools/list", None, "");
    for listed in [
        "image_info",
        "list_packages",
        "method_source",
        "transcript",
        "diagnostics",
    ] {
        assert!(
            list.body.contains(&format!(r#""name":"{listed}""#)),
            "{listed}: {list:?}"
        );
    }
    for absent in [
        "open_workspace",
        "evaluate",
        "inspect",
        "run_tests",
        "save_method",
        "define_class",
        "remove_method",
        "cancel_evaluation",
        "collect_garbage",
    ] {
        assert!(
            !list.body.contains(&format!(r#""name":"{absent}""#)),
            "{absent} is listed: {list:?}"
        );
        let refused = modern_call(port, &token, 2, absent, "{}");
        assert!(
            refused.body.contains(r#""code":-32602"#),
            "{absent}: {refused:?}"
        );
    }
    let save = modern_call(
        port,
        &token,
        3,
        "save_method",
        r#"{"class":"Object","side":"instance","source":"probe ^ 1"}"#,
    );
    assert!(save.body.contains("Unknown tool"), "{save:?}");
    let source = modern_call(
        port,
        &token,
        4,
        "method_source",
        r#"{"class":"Object","side":"instance","selector":"probe"}"#,
    );
    assert!(
        !source.body.contains("probe ^ 1"),
        "nothing was saved: {source:?}"
    );
    let packages = modern_call(port, &token, 5, "list_packages", "{}");
    assert!(packages.body.contains("Kernel-Objects"), "{packages:?}");
    assert_eq!(get(port, &format!("/?token={token}")).0, 403);
    let (status, rest, err) = mcp.stop();
    assert_eq!(status.code(), Some(0), "stderr: {err}");
    assert_no_token(&[&rest, &err], &[&token]);
    let _ = std::fs::remove_dir_all(image.parent().unwrap());
}

/// ADR-035 C.4: a workspace is named by its handle, never held by a connection or a legacy
/// session — it survives the session's end and a client's reconnect, its objects with it, and a
/// modern request names it as a legacy one does.
#[test]
fn an_mcp_workspace_survives_a_reconnect() {
    let Some(image) = kernel("mcp-reconnect") else {
        return;
    };
    let mcp = McpServer::start(&image, &[]);
    let (port, token) = (mcp.server.port, mcp.token.clone());
    let first = legacy_session(port, &token);
    let open = legacy(
        port,
        &token,
        &first,
        1,
        "tools/call",
        r#""name":"open_workspace","arguments":{"name":"kept"}"#,
    );
    let workspace = workspace_of(&open);
    let evaluated = legacy(
        port,
        &token,
        &first,
        2,
        "tools/call",
        &format!(
            r#""name":"evaluate","arguments":{{"workspace":"{workspace}","source":"OrderedCollection new add: 41; add: 1; yourself"}}"#
        ),
    );
    let handle = json_number(&evaluated.body, "object")
        .unwrap_or_else(|| panic!("no handle: {evaluated:?}"));
    // The client goes away: its session ends; it comes back in a new one.
    let delete = http(
        port,
        "DELETE",
        "/mcp",
        &[
            ("Authorization", &format!("Bearer {token}")),
            ("Mcp-Session-Id", &first),
        ],
        "",
    );
    assert_eq!(delete.status, 200);
    let second = legacy_session(port, &token);
    let inspected = legacy(
        port,
        &token,
        &second,
        1,
        "tools/call",
        &format!(r#""name":"inspect","arguments":{{"workspace":"{workspace}","handle":{handle}}}"#),
    );
    assert!(
        inspected.body.contains("OrderedCollection"),
        "{inspected:?}"
    );
    let modern_eval = modern_call(
        port,
        &token,
        3,
        "evaluate",
        &format!(r#"{{"workspace":"{workspace}","source":"6 * 7"}}"#),
    );
    assert!(
        modern_eval.body.contains(r#""printString":"42""#),
        "{modern_eval:?}"
    );
    let info = modern_call(port, &token, 4, "image_info", "{}");
    assert!(
        info.body.contains(&workspace),
        "image_info lists the workspace: {info:?}"
    );
    let (status, rest, err) = mcp.stop();
    assert_eq!(status.code(), Some(0), "stderr: {err}");
    assert_no_token(&[&rest, &err], &[&token]);
    let _ = std::fs::remove_dir_all(image.parent().unwrap());
}

/// The administrator's decisions D243 and D267 (ADR-035's notes on an evaluation that waits at its
/// error) over HTTP: an evaluation that waits belongs to its workspace, not to the client that
/// asked. Its client goes away, the legacy session ended; another client finds the wait in
/// `image_info` and answers it. Of two clients that answer one wait at the same moment exactly one
/// makes the evaluation go on, and the other is told `evaluationNotWaiting`. Every choice; the end of
/// the connection that carried the answer, an event stream, ends nothing; and the server stops
/// beside an evaluation that waits.
#[test]
fn an_evaluation_waits_for_any_client_over_http() {
    let Some(image) = kernel("mcp-waits") else {
        return;
    };
    let mcp = McpServer::start(&image, &[]);
    let (port, token) = (mcp.server.port, mcp.token.clone());
    let first = legacy_session(port, &token);
    let open = r#""name":"open_workspace","arguments":{"name":"waits"}"#;
    let workspace = workspace_of(&legacy(port, &token, &first, 1, "tools/call", open));
    let waiting = |reply: &Reply| {
        assert!(
            reply.body.contains(r#""isError":false"#) && reply.body.contains(r#""waiting":{"#),
            "{reply:?}"
        );
        json_number(&reply.body, "number").unwrap_or_else(|| panic!("no number: {reply:?}"))
    };
    let evaluate = |id: u32, source: &str| {
        let arguments =
            format!(r#"{{"workspace":"{workspace}","source":"{source}","waitAtError":true}}"#);
        modern_call(port, &token, id, "evaluate", &arguments)
    };
    let answer = |id: u32, number: u64, choice: &str| {
        let arguments =
            format!(r#"{{"workspace":"{workspace}","number":{number},"choice":{choice}}}"#);
        modern_call(port, &token, id, "answer_evaluation", &arguments)
    };

    // The client that asked goes away.
    let asked = legacy(
        port,
        &token,
        &first,
        2,
        "tools/call",
        &format!(
            r#""name":"evaluate","arguments":{{"workspace":"{workspace}","source":"(1 / 0) + (2 / 0)","waitAtError":true}}"#
        ),
    );
    let number = waiting(&asked);
    let bearer = format!("Bearer {token}");
    let session = [
        ("Authorization", bearer.as_str()),
        ("Mcp-Session-Id", first.as_str()),
    ];
    assert_eq!(http(port, "DELETE", "/mcp", &session, "").status, 200);
    let info = modern_call(port, &token, 3, "image_info", "{}");
    assert_eq!(json_number(&info.body, "number"), Some(number), "{info:?}");

    // Two clients answer it at once.
    let mut number = number;
    for round in 0..8 {
        let replies: Vec<Reply> = std::thread::scope(|scope| {
            let both = [10, 11].map(|id| {
                let answer = &answer;
                scope.spawn(move || answer(id, number, r#""value","sources":["21"]"#))
            });
            both.into_iter().map(|one| one.join().unwrap()).collect()
        });
        let (taken, late): (Vec<&Reply>, Vec<&Reply>) = replies
            .iter()
            .partition(|reply| reply.body.contains(r#""isError":false"#));
        assert_eq!(
            (taken.len(), late.len()),
            (1, 1),
            "round {round}: {replies:?}"
        );
        assert!(late[0].body.contains("evaluationNotWaiting"), "{late:?}");
        let next = waiting(taken[0]);
        assert_eq!(next, number + 1);
        let done = answer(12, next, r#""value","sources":["21"]"#);
        assert!(done.body.contains(r#""printString":"42""#), "{done:?}");
        number = waiting(&evaluate(13, "(1 / 0) + (2 / 0)"));
    }
    let given = answer(20, number, r#""giveUp""#);
    assert!(
        given.body.contains("evaluationFailed: division"),
        "{given:?}"
    );

    // A restart, and the message once more: nobody saved it, so the evaluation waits again.
    let restart = "[ 1 / 0 ] withRestart: #use do: [ :n | n ]";
    let number = waiting(&evaluate(21, restart));
    let used = answer(
        22,
        number,
        r#""restart","restart":"use","sources":["'it'"]"#,
    );
    assert!(used.body.contains(r#""printString":"'it'""#), "{used:?}");
    let number = waiting(&evaluate(23, "3 mcpNobodyHasIt"));
    let again = waiting(&answer(24, number, r#""sendAgain""#));
    let value = answer(25, again, r#""value","sources":["7"]"#);
    assert!(value.body.contains(r#""printString":"7""#), "{value:?}");

    // The reply on an event stream, which begins with the first progress after 5 s: its end is no
    // cancel.
    let body = format!(
        r#"{{"jsonrpc":"2.0","id":30,"method":"tools/call","params":{{"name":"evaluate","arguments":{{"workspace":"{workspace}","source":"SystemClock sleepMillis: 6000. 1 / 0","waitAtError":true}},"_meta":{{"progressToken":"w-1","io.modelcontextprotocol/protocolVersion":"2026-07-28","io.modelcontextprotocol/clientCapabilities":{{}}}}}}}}"#
    );
    let headers = mcp_headers(
        &token,
        &[
            ("MCP-Protocol-Version", "2026-07-28"),
            ("Mcp-Method", "tools/call"),
            ("Mcp-Name", "evaluate"),
        ],
    );
    let borrowed: Vec<(&str, &str)> = headers.iter().map(|(n, v)| (*n, v.as_str())).collect();
    let mut stream = connect(port);
    write_request(&mut stream, port, "POST", "/mcp", &borrowed, &body);
    let mut reader = BufReader::new(stream);
    let head = read_head_buffered(&mut reader);
    assert!(head.contains("text/event-stream"), "{head}");
    let mut last = next_event(&mut reader).expect("the response");
    while !last.contains(r#""id":30"#) {
        last = next_event(&mut reader).expect("the response ends the stream");
    }
    let number = json_number(&last, "number").unwrap_or_else(|| panic!("no wait: {last}"));
    drop(reader);
    let value = answer(31, number, r#""value","sources":["8"]"#);
    assert!(value.body.contains(r#""printString":"8""#), "{value:?}");

    // The server stops beside an evaluation that waits.
    waiting(&evaluate(32, "[ 3 ] ensure: [ 1 / 0 ]"));
    let (status, rest, err) = mcp.stop();
    assert_eq!(status.code(), Some(0), "stderr: {err}");
    assert_no_token(&[&rest, &err], &[&token]);
    let _ = std::fs::remove_dir_all(image.parent().unwrap());
}

/// The administrator's decision D142 (slice WS-MV3b; ADR-035 K.4 item 6 as amended), end to end
/// over `serve --mcp --approve-in browser`: a tab of the page subscribes to the approvals and makes
/// a method, another writer's version for the MCP workspace; the workspace's save over it, from a
/// client that shows no dialog, is refused `approvalPending` with the approval's number, nothing
/// written; the tab answers it with `replace`, taken from its own live session; the model's
/// repeated call with the same arguments finds the page's answer and is applied. `image_info`
/// names the setting, and no token leaks.
#[test]
fn an_approval_is_answered_in_the_browser_page() {
    let Some(image) = kernel("mcp-page-approval") else {
        return;
    };
    let mcp = McpServer::start(&image, &["--approve-in", "browser"]);
    let (port, token) = (mcp.server.port, mcp.token.clone());
    let page = mcp.server.token.clone();
    let mut tab = upgrade(port, &page);
    send_text(
        &mut tab,
        r#"{"id": 1, "op": "approvals.subscribe", "args": {}}"#,
    );
    let subscribed = reply_to(&mut tab, 1);
    assert!(subscribed.contains(r#""approvals":[]"#), "{subscribed}");
    send_text(
        &mut tab,
        r#"{"id": 2, "op": "code.save", "args": {"class": "McpEndpointFixture", "side": "instance", "source": "mcpPaged ^ 1", "category": "probes", "absent": true}}"#,
    );
    let saved = reply_to(&mut tab, 2);
    assert!(!saved.contains(r#""error""#), "{saved}");
    let open = modern_call(port, &token, 3, "open_workspace", r#"{"name":"mine"}"#);
    let workspace = workspace_of(&open);
    let read = modern_call(
        port,
        &token,
        4,
        "method_source",
        &format!(
            r#"{{"workspace":"{workspace}","class":"McpEndpointFixture","side":"instance","selector":"mcpPaged"}}"#
        ),
    );
    let base = json_string(&read.body, "base").unwrap_or_else(|| panic!("no base: {read:?}"));
    let arguments = format!(
        r#"{{"workspace":"{workspace}","class":"McpEndpointFixture","side":"instance","source":"mcpPaged ^ 2","base":"{base}"}}"#
    );
    let pending = modern_call(port, &token, 5, "save_method", &arguments);
    assert!(pending.body.contains("approvalPending"), "{pending:?}");
    let number =
        json_number(&pending.body, "approval").unwrap_or_else(|| panic!("no number: {pending:?}"));
    send_text(
        &mut tab,
        &format!(
            r#"{{"id": 6, "op": "approvals.answer", "args": {{"approval": {number}, "decision": "replace"}}}}"#
        ),
    );
    let answered = reply_to(&mut tab, 6);
    assert!(answered.contains(r#""decision":"replace""#), "{answered}");
    let applied = modern_call(port, &token, 7, "save_method", &arguments);
    assert!(applied.body.contains(r#""isError":false"#), "{applied:?}");
    send_text(
        &mut tab,
        r#"{"id": 8, "op": "code.source", "args": {"class": "McpEndpointFixture", "side": "instance", "selector": "mcpPaged"}}"#,
    );
    let source = reply_to(&mut tab, 8);
    assert!(source.contains("mcpPaged ^ 2"), "{source}");
    let info = modern_call(port, &token, 9, "image_info", "{}");
    assert!(info.body.contains(r#""approveIn":"browser""#), "{info:?}");
    let (status, rest, err) = mcp.stop();
    assert_eq!(status.code(), Some(0), "stderr: {err}");
    assert_no_token(&[&rest, &err], &[&token, &page]);
    let _ = std::fs::remove_dir_all(image.parent().unwrap());
}

/// The administrator's decisions D144 and D145 (slice WS-MV7), end to end over `serve --mcp
/// --approve-in browser`: a workspace a Claude Code session opened (`client`) asks before its save
/// replaces a tab's version, and the page offers the third choice, the grant; the tab gives it,
/// the model's repeated call is applied and the page lists the grant with the session's id; the
/// tab's next change is replaced unasked by the session's next save; the tab's Revoke ends the
/// grant, and the save after it asks again. No token leaks.
#[test]
fn a_grant_is_given_listed_and_revoked_in_the_browser_page() {
    const SESSION: &str = "8d6e3a52-9c41-4f7e-b2a0-5e1d3c7f9a10";
    const GRANT: &str = "replace, and don't ask again for this session";
    let Some(image) = kernel("mcp-page-grant") else {
        return;
    };
    let mcp = McpServer::start(&image, &["--approve-in", "browser"]);
    let (port, token) = (mcp.server.port, mcp.token.clone());
    let page = mcp.server.token.clone();
    let mut tab = upgrade(port, &page);
    send_text(
        &mut tab,
        r#"{"id": 31, "op": "approvals.subscribe", "args": {}}"#,
    );
    let subscribed = reply_to(&mut tab, 31);
    assert!(subscribed.contains(r#""grants":[]"#), "{subscribed}");
    let tab_save = |tab: &mut TcpStream, id: u32, source: &str, absent: bool| {
        let absent = if absent { r#", "absent": true"# } else { "" };
        send_text(
            tab,
            &format!(
                r#"{{"id": {id}, "op": "code.save", "args": {{"class": "McpEndpointFixture", "side": "instance", "source": "{source}", "category": "probes"{absent}}}}}"#
            ),
        );
        let saved = reply_to(tab, id);
        assert!(!saved.contains(r#""error""#), "{saved}");
    };
    tab_save(&mut tab, 32, "mcpGrantPaged ^ 1", true);
    let open = modern_call(
        port,
        &token,
        41,
        "open_workspace",
        &format!(r#"{{"name":"granted","client":"{SESSION}"}}"#),
    );
    let workspace = workspace_of(&open);
    let save = |id: u32, source: &str| {
        let read = modern_call(
            port,
            &token,
            id,
            "method_source",
            &format!(
                r#"{{"workspace":"{workspace}","class":"McpEndpointFixture","side":"instance","selector":"mcpGrantPaged"}}"#
            ),
        );
        let base = json_string(&read.body, "base").unwrap_or_else(|| panic!("no base: {read:?}"));
        let arguments = format!(
            r#"{{"workspace":"{workspace}","class":"McpEndpointFixture","side":"instance","source":"{source}","base":"{base}"}}"#
        );
        (
            modern_call(port, &token, id + 1, "save_method", &arguments),
            arguments,
        )
    };
    let (pending, arguments) = save(42, "mcpGrantPaged ^ 2");
    assert!(pending.body.contains("approvalPending"), "{pending:?}");
    let number =
        json_number(&pending.body, "approval").unwrap_or_else(|| panic!("no number: {pending:?}"));
    send_text(
        &mut tab,
        r#"{"id": 33, "op": "approvals.list", "args": {}}"#,
    );
    let listed = reply_to(&mut tab, 33);
    assert!(
        listed.contains(&format!(r#""grant":"{GRANT}""#)),
        "{listed}"
    );
    send_text(
        &mut tab,
        &format!(
            r#"{{"id": 34, "op": "approvals.answer", "args": {{"approval": {number}, "decision": "{GRANT}"}}}}"#
        ),
    );
    let answered = reply_to(&mut tab, 34);
    assert!(
        answered.contains(&format!(r#""decision":"{GRANT}""#)),
        "{answered}"
    );
    let applied = modern_call(port, &token, 44, "save_method", &arguments);
    assert!(applied.body.contains(r#""isError":false"#), "{applied:?}");
    send_text(
        &mut tab,
        r#"{"id": 35, "op": "approvals.list", "args": {}}"#,
    );
    let granted = reply_to(&mut tab, 35);
    assert!(
        granted.contains(&format!(r#""client":"{SESSION}""#)),
        "{granted}"
    );
    let grant = granted
        .split(r#""grants":["#)
        .nth(1)
        .and_then(|rest| json_number(rest, "grant"))
        .unwrap_or_else(|| panic!("no grant: {granted}"));
    tab_save(&mut tab, 36, "mcpGrantPaged ^ 3", false);
    let (unasked, _) = save(45, "mcpGrantPaged ^ 4");
    assert!(unasked.body.contains(r#""isError":false"#), "{unasked:?}");
    send_text(
        &mut tab,
        &format!(r#"{{"id": 37, "op": "approvals.revoke", "args": {{"grant": {grant}}}}}"#),
    );
    let revoked = reply_to(&mut tab, 37);
    assert!(
        revoked.contains(&format!(r#""grant":{grant}"#)),
        "{revoked}"
    );
    tab_save(&mut tab, 38, "mcpGrantPaged ^ 5", false);
    let (asked, _) = save(47, "mcpGrantPaged ^ 6");
    assert!(asked.body.contains("approvalPending"), "{asked:?}");
    send_text(
        &mut tab,
        r#"{"id": 39, "op": "code.source", "args": {"class": "McpEndpointFixture", "side": "instance", "selector": "mcpGrantPaged"}}"#,
    );
    let source = reply_to(&mut tab, 39);
    assert!(source.contains("mcpGrantPaged ^ 5"), "{source}");
    let (status, rest, err) = mcp.stop();
    assert_eq!(status.code(), Some(0), "stderr: {err}");
    assert_no_token(&[&rest, &err], &[&token, &page]);
    let _ = std::fs::remove_dir_all(image.parent().unwrap());
}

/// Slice WS-MV3b, its review's M1: a socket handle is held by the process that opened, accepted
/// or claimed it, so an MCP workspace's evaluation — the model's own `evaluate` — uses none of the
/// web server's: on every handle of the first 32 its `netLocalPort`, `netAccept`, `netRead` and
/// `netWrite` fail (the review's probes took a page request from the listener and wrote a forged
/// frame into a tab), the tab gets nothing, and the server, the tab and the endpoint go on.
#[test]
fn an_evaluation_uses_none_of_the_web_servers_sockets() {
    let Some(image) = kernel("mcp-own-sockets") else {
        return;
    };
    let mcp = McpServer::start(&image, &[]);
    let (port, token) = (mcp.server.port, mcp.token.clone());
    let page = mcp.server.token.clone();
    let mut tab = upgrade(port, &page);
    let open = modern_call(port, &token, 1, "open_workspace", r#"{"name":"probe"}"#);
    let workspace = workspace_of(&open);
    let source = "| var used | used := 0. 1 to: 32 do: [ :h | { [ NetListener primLocalPort: h ]. [ NetListener primAccept: h timeout: 10 ]. [ NetSocket primRead: h max: 16 timeout: 10 ]. [ NetSocket primWrite: h bytes: #[129 1 120] timeout: 10 ] } do: [ :each | ([ each value. true ] on: Error do: [ :e | e return: false ]) ifTrue: [ used := used + 1 ] ] ]. used";
    let probed = modern_call(
        port,
        &token,
        2,
        "evaluate",
        &format!(r#"{{"workspace":"{workspace}","source":"{source}"}}"#),
    );
    assert!(probed.body.contains(r#""printString":"0""#), "{probed:?}");
    send_text(&mut tab, r#"{"id": 3, "op": "session.ping", "args": {}}"#);
    let pong = reply_to(&mut tab, 3);
    assert!(pong.contains("pong"), "{pong}");
    assert!(
        !pong.contains("\"x\""),
        "a forged frame reached the tab: {pong}"
    );
    let info = modern_call(port, &token, 4, "image_info", "{}");
    assert!(info.body.contains("\"release\""), "{info:?}");
    let (status, rest, err) = mcp.stop();
    assert_eq!(status.code(), Some(0), "stderr: {err}");
    assert_no_token(&[&rest, &err], &[&token, &page]);
    let _ = std::fs::remove_dir_all(image.parent().unwrap());
}

/// ADR-035 D.3: without `--mcp-token-file` the MCP token goes to `~/.manytalk/tokens/<port>.mcp.token`
/// (here under a scratch home), its directory made for its user alone, and `manytalk mcp header
/// --port` reads it; `--token-file` writes the page's URL with its token beside the serving line;
/// both files are removed at the clean stop, and a file the command did not write is refused.
#[test]
fn the_token_files_and_the_header_helper() {
    let Some(image) = kernel("mcp-files") else {
        return;
    };
    let dir = image.parent().unwrap().to_path_buf();
    let home = dir.join("home");
    std::fs::create_dir_all(&home).unwrap();
    let page_file = dir.join("page.token");
    let notes = dir.join("notes.txt");
    std::fs::write(&notes, "my notes\n").unwrap();
    let refused = manytalk_at_home(&home)
        .args([
            "serve",
            "--port",
            "0",
            "--image",
            image.to_str().unwrap(),
            "--mcp",
            "--mcp-token-file",
            notes.to_str().unwrap(),
        ])
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert_eq!(refused.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&refused.stderr).contains("did not write"));
    assert_eq!(std::fs::read_to_string(&notes).unwrap(), "my notes\n");

    let mut child = manytalk_at_home(&home)
        .args([
            "serve",
            "--port",
            "0",
            "--image",
            image.to_str().unwrap(),
            "--mcp",
            "--token-file",
            page_file.to_str().unwrap(),
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdout = BufReader::new(child.stdout.take().unwrap());
    let mut line = String::new();
    stdout.read_line(&mut line).unwrap();
    let url = line
        .trim_end()
        .strip_prefix("serving ")
        .unwrap()
        .to_string();
    let port: u16 = url
        .strip_prefix("http://127.0.0.1:")
        .unwrap()
        .split('/')
        .next()
        .unwrap()
        .parse()
        .unwrap();
    assert!(
        std::fs::read_to_string(&page_file).unwrap() == format!("{url}\n"),
        "--token-file does not hold the serving line's URL (neither shown: they hold the token)"
    );
    let token_file = home
        .join(".manytalk")
        .join("tokens")
        .join(format!("{port}.mcp.token"));
    let token = std::fs::read_to_string(&token_file)
        .unwrap()
        .trim()
        .to_string();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = |path: &Path| std::fs::metadata(path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&token_file), 0o600);
        assert_eq!(mode(token_file.parent().unwrap()), 0o700);
        assert_eq!(mode(&page_file), 0o600);
    }
    let helper = manytalk_at_home(&home)
        .args(["mcp", "header", "--port", &port.to_string()])
        .output()
        .unwrap();
    assert!(helper.status.success());
    assert!(
        String::from_utf8_lossy(&helper.stdout)
            == format!("{{\"Authorization\": \"Bearer {token}\"}}\n"),
        "mcp header does not print the header (its output not shown: it holds the token)"
    );
    let reply = modern(port, &token, 1, "tools/list", None, "");
    assert_eq!(reply.status, 200, "{reply:?}");
    let mut stdin = child.stdin.take().unwrap();
    writeln!(stdin, "stop").unwrap();
    stdin.flush().unwrap();
    let status = child.wait().unwrap();
    let mut err = String::new();
    child
        .stderr
        .take()
        .unwrap()
        .read_to_string(&mut err)
        .unwrap();
    assert_eq!(status.code(), Some(0), "stderr: {err}");
    assert!(err.contains(&token_file.display().to_string()), "{err}");
    assert!(
        !token_file.exists() && !page_file.exists(),
        "the clean stop removes both files"
    );
    assert_no_token(&[&err], &[&token]);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The holder records of a home's default token directory (slice WS-K53).
fn holder_records(tokens: &Path) -> Vec<PathBuf> {
    let mut records: Vec<PathBuf> = std::fs::read_dir(tokens)
        .map(|entries| {
            entries
                .flatten()
                .map(|entry| entry.path())
                .filter(|path| path.extension().is_some_and(|e| e == "holder"))
                .collect()
        })
        .unwrap_or_default();
    records.sort();
    records
}

/// Slice WS-K53 (0.7.0's known limit: "A crash, `SIGKILL` and a console host that ends without its
/// close event leave `serve`'s token files"). A server killed — `SIGKILL`; `TerminateProcess` on
/// Windows — leaves its page's `--token-file` and its MCP token's default file; the next start
/// removes both and names them, though the records' pid now names a live process — a reused pid,
/// simulated: this test's own —; a live server's files survive other starts' sweeps, its token
/// still opening `/mcp` and `manytalk mcp header --port` printing it; a `manytalk mcp --web-port`
/// start sweeps too; `manytalk mcp header --port` of a killed server refuses its dead token, the
/// file removed; and a token file no record names — a server of 0.7.0 — is left and named.
#[test]
fn the_token_files_of_a_killed_server_go_at_the_next_start() {
    let Some(image) = kernel("killed-files") else {
        return;
    };
    let dir = image.parent().unwrap().to_path_buf();
    let home = dir.join("home");
    let tokens = home.join(".manytalk").join("tokens");
    std::fs::create_dir_all(&tokens).unwrap();
    // Its user's alone, as the command makes it, whatever the umask: a directory others may write
    // into is neither swept nor recorded in.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&tokens, std::fs::Permissions::from_mode(0o700)).unwrap();
    }
    let image_arg = image.to_str().unwrap();
    let untold = tokens.join("8799.mcp.token");
    std::fs::write(&untold, format!("{}\n", "7".repeat(32))).unwrap();
    let mcp_file = |port: u16| tokens.join(format!("{port}.mcp.token"));
    let header = |port: u16| {
        manytalk_at_home(&home)
            .args(["mcp", "header", "--port", &port.to_string()])
            .output()
            .unwrap()
    };

    // A: killed, its files left; its records' pid then a live process's.
    let page_a = dir.join("a.url");
    let a = Server::start_from(
        manytalk_at_home(&home),
        &[
            "--image",
            image_arg,
            "--mcp",
            "--token-file",
            page_a.to_str().unwrap(),
        ],
        false,
    );
    let (port_a, pid_a) = (a.port, a.child.id());
    let _ = a.finish();
    assert!(
        page_a.exists() && mcp_file(port_a).exists(),
        "a kill leaves the token files"
    );
    let records = holder_records(&tokens);
    assert_eq!(records.len(), 2, "{records:?}");
    for record in &records {
        let text = std::fs::read_to_string(record).unwrap();
        assert!(text.contains(&format!("\npid {pid_a}\n")), "{text}");
        let reused = text.replace(
            &format!("\npid {pid_a}\n"),
            &format!("\npid {}\n", std::process::id()),
        );
        std::fs::write(record, reused).unwrap();
    }

    // B: its start removes A's files; it stays, serving.
    let page_b = dir.join("b.url");
    let mut b = Server::start_from(
        manytalk_at_home(&home),
        &[
            "--image",
            image_arg,
            "--mcp",
            "--token-file",
            page_b.to_str().unwrap(),
        ],
        true,
    );
    assert!(
        !page_a.exists() && !mcp_file(port_a).exists(),
        "the next start removes a killed server's token files"
    );
    assert!(untold.exists(), "a file no record names is left");

    // C: killed; a `manytalk mcp --web-port` start removes its files.
    let page_c = dir.join("c.url");
    let c = Server::start_from(
        manytalk_at_home(&home),
        &[
            "--image",
            image_arg,
            "--mcp",
            "--token-file",
            page_c.to_str().unwrap(),
        ],
        false,
    );
    let port_c = c.port;
    let _ = c.finish();
    assert!(page_c.exists() && mcp_file(port_c).exists());
    let page_m = dir.join("m.url");
    let mut mcp = manytalk_at_home(&home)
        .args([
            "mcp",
            "--image",
            image_arg,
            "--web-port",
            "0",
            "--token-file",
            page_m.to_str().unwrap(),
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let deadline = Instant::now() + PATIENCE;
    while !page_m.exists() {
        assert!(Instant::now() < deadline, "manytalk mcp never served");
        std::thread::sleep(Duration::from_millis(20));
    }
    drop(mcp.stdin.take());
    let output = mcp.wait_with_output().unwrap();
    let mcp_errors = String::from_utf8_lossy(&output.stderr).into_owned();
    assert!(output.status.success(), "{mcp_errors}");
    assert!(
        !page_c.exists() && !mcp_file(port_c).exists(),
        "manytalk mcp --web-port's start removes them: {mcp_errors}"
    );
    for removed in [&page_c, &mcp_file(port_c)] {
        assert!(
            mcp_errors.contains(&format!("manytalk mcp: removed {}", removed.display())),
            "{mcp_errors}"
        );
    }
    assert!(
        mcp_errors.contains(&format!("manytalk mcp: left {}", untold.display())),
        "{mcp_errors}"
    );

    // D: killed; `mcp header --port` refuses its dead token and removes the file.
    let d = Server::start_from(
        manytalk_at_home(&home),
        &["--image", image_arg, "--mcp"],
        false,
    );
    let port_d = d.port;
    let _ = d.finish();
    assert!(mcp_file(port_d).exists());
    let refused = header(port_d);
    let refusal = String::from_utf8_lossy(&refused.stderr).into_owned();
    assert_eq!(refused.status.code(), Some(1), "{refusal}");
    assert!(refused.stdout.is_empty(), "a dead token was printed");
    assert!(
        refusal.contains(&format!("on port {port_d}"))
            && refusal.contains("ended without its stop"),
        "{refusal}"
    );
    assert!(
        !mcp_file(port_d).exists(),
        "the dead token's file is removed"
    );

    // B, live through every sweep: its files there, its token opening /mcp, the helper printing it.
    let token_b = std::fs::read_to_string(mcp_file(b.port))
        .unwrap()
        .trim()
        .to_string();
    assert!(page_b.exists());
    let helper = header(b.port);
    assert!(helper.status.success());
    assert!(
        String::from_utf8_lossy(&helper.stdout)
            == format!("{{\"Authorization\": \"Bearer {token_b}\"}}\n"),
        "mcp header does not print the live server's header (not shown: it holds the token)"
    );
    let reply = modern(b.port, &token_b, 1, "tools/list", None, "");
    assert_eq!(reply.status, 200, "{reply:?}");
    let port_b = b.port;
    let mut stdin = b.stdin.take().unwrap();
    writeln!(stdin, "stop").unwrap();
    stdin.flush().unwrap();
    let (status, _, err) = b.wait_for_exit();
    drop(stdin);
    assert_eq!(status.code(), Some(0), "stderr: {err}");
    for removed in [&page_a, &mcp_file(port_a)] {
        assert!(
            err.contains(&format!(
                "manytalk serve: removed {}, a token file of process {}",
                removed.display(),
                std::process::id()
            )),
            "{err}"
        );
    }
    assert!(
        err.contains(&format!("manytalk serve: left {}", untold.display())),
        "{err}"
    );
    assert!(!page_b.exists() && !mcp_file(port_b).exists());
    assert_eq!(holder_records(&tokens), Vec::<PathBuf>::new());
    assert_eq!(
        std::fs::read_to_string(&untold).unwrap(),
        format!("{}\n", "7".repeat(32)),
        "the file no record names is left as it is"
    );
    assert_no_token(&[&err, &mcp_errors, &refusal], &[&token_b]);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The review of slice WS-MC3, m2: two servers given the same `--mcp-token-file` — the second
/// replaces the first's file — each remove only their own file at their stop, so the first's stop
/// leaves the second's live token in place; and one path for both tokens is refused.
#[test]
fn a_shared_token_file_is_removed_by_its_last_writer_alone() {
    let Some(image) = kernel("mcp-shared-file") else {
        return;
    };
    let dir = image.parent().unwrap().to_path_buf();
    let file = dir.join("shared.mcp.token");
    let args = [
        "--image",
        image.to_str().unwrap(),
        "--mcp",
        "--mcp-token-file",
        file.to_str().unwrap(),
    ];
    let mut first = Server::start_args(&args, true);
    let first_token = std::fs::read_to_string(&file).unwrap();
    let mut second = Server::start_args(&args, true);
    let second_token = std::fs::read_to_string(&file).unwrap();
    assert!(
        first_token != second_token,
        "the second server's token replaced the first's"
    );
    let stop = |server: &mut Server| {
        let mut stdin = server.stdin.take().unwrap();
        writeln!(stdin, "stop").unwrap();
        stdin.flush().unwrap();
        stdin
    };
    let first_stdin = stop(&mut first);
    let (status, _, err) = first.wait_for_exit();
    assert_eq!(status.code(), Some(0), "stderr: {err}");
    assert!(
        std::fs::read_to_string(&file).is_ok_and(|text| text == second_token),
        "the first server's stop removed or changed the second's live file"
    );
    let second_port = second.port;
    let token = second_token.trim().to_string();
    let reply = modern(second_port, &token, 1, "tools/list", None, "");
    assert_eq!(
        reply.status, 200,
        "the second server's token still opens /mcp"
    );
    let second_stdin = stop(&mut second);
    let (status, _, err) = second.wait_for_exit();
    assert_eq!(status.code(), Some(0), "stderr: {err}");
    assert!(!file.exists(), "the last writer's stop removes the file");
    drop((first_stdin, second_stdin));

    let same = dir.join("both.token");
    let refused = manytalk()
        .args([
            "serve",
            "--port",
            "0",
            "--image",
            image.to_str().unwrap(),
            "--mcp",
            "--token-file",
            same.to_str().unwrap(),
            "--mcp-token-file",
            same.to_str().unwrap(),
        ])
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert_eq!(refused.status.code(), Some(1));
    assert!(
        String::from_utf8_lossy(&refused.stderr).contains("a file of its own"),
        "{}",
        String::from_utf8_lossy(&refused.stderr)
    );
    assert!(!same.exists());
    let _ = std::fs::remove_dir_all(&dir);
}

/// Starts `manytalk serve --port 0 --mcp` on `image` with the page's token in `page_file` and the
/// MCP token in `mcp_file`, standard input at `/dev/null` — what a background job or a terminal's
/// `nohup` has —, so that only a signal ends it.
#[cfg(any(target_os = "macos", target_os = "linux"))]
fn start_with_token_files(image: &Path, page_file: &Path, mcp_file: &Path) -> Server {
    Server::start_args(
        &[
            "--image",
            image.to_str().unwrap(),
            "--mcp",
            "--token-file",
            page_file.to_str().unwrap(),
            "--mcp-token-file",
            mcp_file.to_str().unwrap(),
        ],
        false,
    )
}

/// Sends `signal` (`-INT`, `-TERM`, `-HUP`) to the process `pid` with `/bin/kill`, run as a
/// process.
#[cfg(any(target_os = "macos", target_os = "linux"))]
fn send_signal(signal: &str, pid: u32) {
    let sent = Command::new("/bin/kill")
        .arg(signal)
        .arg(pid.to_string())
        .status()
        .expect("/bin/kill runs");
    assert!(sent.success(), "{signal} {pid}");
}

/// The status of a process that catches nothing — `/bin/sleep` — ended by `signal`: what `serve`'s
/// status was before the administrator's decision D134, and must stay. `None` when the signal does
/// not end it within 10 s: the test's environment ignores the signal (a background job of a
/// non-interactive shell starts with `SIGINT` ignored), and a server it starts ignores it too.
#[cfg(any(target_os = "macos", target_os = "linux"))]
fn status_of_an_uncaught(signal: &str) -> Option<ExitStatus> {
    let mut sleeper = Command::new("/bin/sleep")
        .arg("60")
        .spawn()
        .expect("/bin/sleep runs");
    send_signal(signal, sleeper.id());
    let deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < deadline {
        if let Some(status) = sleeper.try_wait().unwrap() {
            return Some(status);
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let _ = sleeper.kill();
    let _ = sleeper.wait();
    None
}

/// Whether `server` is still running half a second after a signal — ten times the termination
/// watcher's look —, its `/mcp` answering with `token`.
#[cfg(any(target_os = "macos", target_os = "linux"))]
fn still_serving(server: &mut Server, token: &str) -> bool {
    std::thread::sleep(Duration::from_millis(500));
    server.child.try_wait().unwrap().is_none()
        && modern(server.port, token, 9, "tools/list", None, "").status == 200
}

/// The administrator's decision D134: `SIGINT` or `SIGTERM` — and since slice WS-K38 `SIGHUP`, the
/// terminal closed — makes `manytalk serve` remove the token files it wrote and still holds — the
/// page's `--token-file` and the MCP token's file — and end with the status the signal gave it
/// before (that of a process that catches nothing). Two servers
/// share one `--mcp-token-file`, the second replacing the first's file (the review of slice
/// WS-MC3, m2): the first's signal removes its page file and leaves the second's live MCP token,
/// which still opens `/mcp`; the second's signal removes both of its files. Neither token reaches
/// an output. Where the test's environment ignores the signal, the server ignores it too, as
/// before, and keeps its files.
#[cfg(any(target_os = "macos", target_os = "linux"))]
fn a_signal_removes_the_token_files(signal: &str, name: &str) {
    use std::os::unix::process::ExitStatusExt;
    let Some(image) = kernel(name) else {
        return;
    };
    let dir = image.parent().unwrap().to_path_buf();
    let (first_page, second_page) = (dir.join("first.page.token"), dir.join("second.page.token"));
    let shared = dir.join("tokens").join("shared.mcp.token");
    let mut first = start_with_token_files(&image, &first_page, &shared);
    let first_token = std::fs::read_to_string(&shared).unwrap();
    let second = start_with_token_files(&image, &second_page, &shared);
    let second_token = std::fs::read_to_string(&shared).unwrap();
    assert!(
        first_token != second_token && first_page.is_file() && second_page.is_file(),
        "both servers wrote their files"
    );
    let tokens = [
        first.token.clone(),
        second.token.clone(),
        first_token.trim().to_string(),
        second_token.trim().to_string(),
    ];
    let tokens: Vec<&str> = tokens.iter().map(String::as_str).collect();
    let Some(uncaught) = status_of_an_uncaught(signal) else {
        send_signal(signal, first.child.id());
        // The first server's own MCP token: the shared file holds the second's since it started,
        // which the first never accepts (slice WS-K53b).
        assert!(
            still_serving(&mut first, tokens[2]) && first_page.is_file(),
            "{signal}, which this environment ignores, ended the server or took its file"
        );
        println!("{signal} is ignored here: the server ignores it too, as before");
        let _ = std::fs::remove_dir_all(&dir);
        return;
    };
    let expected = signal_number(signal);
    assert_eq!(uncaught.signal(), Some(expected), "{uncaught:?}");

    let sent = Instant::now();
    send_signal(signal, first.child.id());
    let (status, _, err) = first.wait_for_exit();
    println!(
        "{signal}: the first server ended in {} ms",
        sent.elapsed().as_millis()
    );
    assert_eq!(
        status,
        uncaught,
        "{signal}: the status is a process's the signal ends: {}",
        redacted(&err, &tokens)
    );
    assert!(
        !first_page.exists(),
        "{signal}: the first's page file is removed"
    );
    assert!(
        std::fs::read_to_string(&shared).is_ok_and(|text| text == second_token),
        "{signal}: the first's signal removed or changed the second's live MCP token file"
    );
    let reply = modern(second.port, tokens[3], 1, "tools/list", None, "");
    assert_eq!(
        reply.status, 200,
        "the second server's token still opens /mcp"
    );
    assert_no_token(&[&err], &tokens);

    send_signal(signal, second.child.id());
    let (status, _, err) = second.wait_for_exit();
    assert_eq!(
        status,
        uncaught,
        "{signal}: the second's status: {}",
        redacted(&err, &tokens)
    );
    assert!(
        !second_page.exists() && !shared.exists(),
        "{signal}: the second's signal removes both of its files"
    );
    assert_no_token(&[&err], &tokens);
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
#[test]
fn sigint_removes_the_token_files_and_ends_serve_as_before() {
    a_signal_removes_the_token_files("-INT", "sigint-files");
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
#[test]
fn sigterm_removes_the_token_files_and_ends_serve_as_before() {
    a_signal_removes_the_token_files("-TERM", "sigterm-files");
}

/// Slice WS-K38: `SIGHUP`, what a closed terminal sends, is caught as `SIGINT` and `SIGTERM` are
/// (D134's path, the same handler and flag): the token files are removed and the server ends as
/// `SIGHUP` ends a process that catches nothing.
#[cfg(any(target_os = "macos", target_os = "linux"))]
#[test]
fn sighup_removes_the_token_files_and_ends_serve_as_before() {
    a_signal_removes_the_token_files("-HUP", "sighup-files");
}

/// The number of a signal `/bin/kill` takes as `-<name>`, the same on macOS and Linux.
#[cfg(any(target_os = "macos", target_os = "linux"))]
fn signal_number(signal: &str) -> i32 {
    match signal {
        "-HUP" => 1,
        "-INT" => 2,
        "-TERM" => 15,
        other => panic!("no number for {other}"),
    }
}

/// A shell that runs a server as its background job, stopped when dropped — the job by its pid
/// while the shell still waits for it, so that the pid is still the job's, then the shell —, so
/// that a failing assertion leaves nothing running (the review of slice WS-MC3b, n4).
#[cfg(any(target_os = "macos", target_os = "linux"))]
struct ShellJob {
    shell: Child,
    job: Option<u32>,
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
impl Drop for ShellJob {
    fn drop(&mut self) {
        if let (Some(job), Ok(None)) = (self.job, self.shell.try_wait()) {
            let _ = Command::new("/bin/kill")
                .arg("-KILL")
                .arg(job.to_string())
                .status();
        }
        let _ = self.shell.kill();
        let _ = self.shell.wait();
    }
}

/// D134 changes nothing a signal did before: a background job of a non-interactive shell starts
/// with `SIGINT` ignored, and `manytalk serve … &` in a script went on serving through a `SIGINT`.
/// It still does, its files in place; `SIGTERM`, which the job does not ignore, removes them and
/// ends it as it ends `/bin/sleep`.
#[cfg(any(target_os = "macos", target_os = "linux"))]
#[test]
fn a_signal_ignored_at_the_start_stays_ignored() {
    let Some(image) = kernel("ignored-signal") else {
        return;
    };
    let Some(uncaught) = status_of_an_uncaught("-TERM") else {
        println!("skipped: SIGTERM is ignored here");
        return;
    };
    let dir = image.parent().unwrap().to_path_buf();
    let (page_file, mcp_file) = (dir.join("page.token"), dir.join("mcp.token"));
    // The shell starts the server as a background job, `SIGINT` ignored, and names its pid on
    // standard error; the server's standard output is the shell's.
    let shell = common::command_at("/bin/sh")
        .arg("-c")
        .arg("\"$@\" < /dev/null & job=$!; echo \"$job\" >&2; wait \"$job\"")
        .arg("sh")
        .arg(env!("CARGO_BIN_EXE_manytalk"))
        .args([
            "serve",
            "--port",
            "0",
            "--image",
            image.to_str().unwrap(),
            "--mcp",
        ])
        .args(["--token-file", page_file.to_str().unwrap()])
        .args(["--mcp-token-file", mcp_file.to_str().unwrap()])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("/bin/sh runs");
    let mut job = ShellJob { shell, job: None };
    let mut err = BufReader::new(job.shell.stderr.take().unwrap());
    let mut pid = String::new();
    err.read_line(&mut pid).unwrap();
    let pid: u32 = pid
        .trim()
        .parse()
        .unwrap_or_else(|_| panic!("no pid: {pid:?}"));
    job.job = Some(pid);
    let mut out = BufReader::new(job.shell.stdout.take().unwrap());
    let mut line = String::new();
    out.read_line(&mut line).unwrap();
    let port: u16 = line
        .trim_end()
        .strip_prefix("serving http://127.0.0.1:")
        .and_then(|rest| rest.split('/').next())
        .and_then(|port| port.parse().ok())
        .unwrap_or_else(|| panic!("no serving line"));
    let token = std::fs::read_to_string(&mcp_file)
        .unwrap()
        .trim()
        .to_string();

    send_signal("-INT", pid);
    std::thread::sleep(Duration::from_millis(500));
    let reply = modern(port, &token, 1, "tools/list", None, "");
    assert_eq!(reply.status, 200, "SIGINT, ignored, ended the server");
    assert!(
        page_file.is_file() && mcp_file.is_file(),
        "SIGINT, ignored, took a file"
    );

    send_signal("-TERM", pid);
    // The shell's `wait` answers the job's status as a shell reports it, 128 + 15, and the shell
    // exits with it.
    let status = job.shell.wait().unwrap();
    assert_eq!(status.code(), Some(128 + 15), "{status:?}, {uncaught:?}");
    assert!(
        !page_file.exists() && !mcp_file.exists(),
        "SIGTERM removes both files"
    );
    let mut rest = String::new();
    err.read_to_string(&mut rest).unwrap();
    assert_no_token(&[&rest], &[&token]);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The re-check of slice WS-MC3, m8 (slice WS-MC3b): a body is read in time proportional to its
/// length — before, each 4 KiB chunk copied the whole buffer again, and 128 KB took 12 to 16 s, 1
/// MiB about 12 minutes. A body of 1 MiB, the most `/mcp` takes, sent whole, is read and answered
/// (400, not JSON) within a limit far below the quadratic cost even of a debug build; a body of 8
/// KiB, read past the buffered chunk, reaches the endpoint intact (a `tools/list` whose params
/// carry it is answered 200). The routes that take no body answer a head that declares 512 KiB at
/// once, without waiting for it: a GET 400, a POST 405.
#[test]
fn a_long_body_is_read_in_linear_time_and_a_route_without_one_refuses_it_unread() {
    let Some(image) = kernel("long-body") else {
        return;
    };
    let mcp = McpServer::start(&image, &[]);
    let (port, token) = (mcp.server.port, mcp.token.clone());
    const LIMIT: Duration = Duration::from_secs(180);
    let body = vec![b'x'; 1024 * 1024];
    let mut stream = connect(port);
    stream.set_read_timeout(Some(LIMIT)).unwrap();
    stream.set_write_timeout(Some(LIMIT)).unwrap();
    let head = format!(
        "POST /mcp HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nAuthorization: Bearer {token}\r\nContent-Type: application/json\r\nAccept: application/json\r\nContent-Length: {}\r\n\r\n",
        body.len()
    );
    let sent = Instant::now();
    stream.write_all(head.as_bytes()).unwrap();
    stream.write_all(&body).unwrap();
    stream.flush().unwrap();
    let mut response = Vec::new();
    stream.read_to_end(&mut response).unwrap();
    let took = sent.elapsed();
    let reply = parse_reply(&response);
    assert_eq!(reply.status, 400, "{}", redacted(&reply.body, &[&token]));
    assert!(reply.body.contains("\"code\":-32700"), "{reply:?}");
    assert!(reply.body.contains("the body is not JSON"), "{reply:?}");
    assert!(took < LIMIT, "1 MiB took {took:?}");
    println!(
        "a body of 1 MiB read and answered in {} ms",
        took.as_millis()
    );

    let pad = "x".repeat(8 * 1024);
    let padded = modern(
        port,
        &token,
        2,
        "tools/list",
        None,
        &format!(r#""pad":"{pad}""#),
    );
    assert_eq!(padded.status, 200, "{}", redacted(&padded.body, &[&token]));
    assert!(padded.body.contains("\"tools\":["), "{padded:?}");

    for (method, target, status) in [
        ("GET", format!("/?token={}", mcp.server.token), 400),
        ("GET", "/web/app.js".to_string(), 400),
        ("POST", "/nope".to_string(), 405),
    ] {
        let mut stream = connect(port);
        let asked = Instant::now();
        write!(
            stream,
            "{method} {target} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Length: 524288\r\n\r\n"
        )
        .unwrap();
        stream.flush().unwrap();
        let mut response = Vec::new();
        stream.read_to_end(&mut response).unwrap();
        let reply = parse_reply(&response);
        assert_eq!(
            reply.status,
            status,
            "{method} {}",
            target.split('?').next().unwrap()
        );
        assert!(
            asked.elapsed() < Duration::from_secs(9),
            "{method}: the head was answered before its body's 10 s wait ended: {:?}",
            asked.elapsed()
        );
    }
    let (status, _, err) = mcp.stop();
    assert_eq!(status.code(), Some(0), "{}", redacted(&err, &[&token]));
    let _ = std::fs::remove_dir_all(image.parent().unwrap());
}

/// The output of `command`, which must end within `limit`: else it is killed and the test fails,
/// so that a refusal that does not come never hangs the test (the review of slice WS-MC3b, n4).
fn output_within(mut command: Command, limit: Duration) -> std::process::Output {
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the manytalk binary runs");
    let deadline = Instant::now() + limit;
    while child.try_wait().unwrap().is_none() {
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            panic!("{command:?} did not end within {limit:?}");
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    child.wait_with_output().unwrap()
}

/// Slice WS-MC3b (n6 of the review of slice WS-MC3): `serve --project --mcp` takes C.3's project
/// lock, `build/mcp.lock`, holding its pid, as `manytalk mcp --project` does — one process writes
/// a project's sources —; since slice WS-MV5 (ADR-035 K.7, K6 (b)) the lock refuses no start: a
/// browser-only `serve --project` and a `manytalk mcp --project` for the project serve it
/// read-only, naming the holder and how to attach to it (its port, from `build/mcp.writer`) — the
/// browser's session says so and its save is refused `readOnly`; the clean stop releases the lock.
#[test]
fn serve_project_mcp_takes_the_projects_lock() {
    let corpus = repo_root().join("corpus");
    if !corpus.is_dir() {
        println!("skipped: no corpus directory");
        return;
    }
    let corpus = corpus.canonicalize().unwrap();
    let dir = std::env::temp_dir().join(format!("manytalk-serve-lock-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let project = dir.join("shapes");
    copy_tree(&repo_root().join("examples/shapes"), &project);
    let _ = std::fs::remove_dir_all(project.join("build"));
    let project = project.canonicalize().unwrap();
    let (p, k) = (project.to_str().unwrap(), corpus.to_str().unwrap());
    let first_file = dir.join("first.mcp.token");
    let server = Server::start_args(
        &[
            "--project",
            p,
            "--kernel",
            k,
            "--mcp",
            "--mcp-token-file",
            first_file.to_str().unwrap(),
        ],
        true,
    );
    let lock = project.join("build/mcp.lock");
    let holder = server.child.id().to_string();
    assert_eq!(std::fs::read_to_string(&lock).unwrap().trim(), holder);
    let described = std::fs::read_to_string(project.join("build/mcp.writer")).unwrap();
    assert!(
        described.contains(&format!("manytalk serve --mcp on port {}", server.port)),
        "{described}"
    );
    // A browser-only second server serves the project read-only: its session says so, its save
    // is refused before any effect.
    let second = Server::start_args(&["--project", p, "--kernel", k], false);
    let (mut socket, attached) = upgrade_presenting(second.port, &second.token, None);
    assert!(
        attached.contains(&format!("\"readOnly\":\"process {holder}")),
        "{attached}"
    );
    assert!(attached.contains("attach to its server"), "{attached}");
    send_text(
        &mut socket,
        r#"{"id": 1, "op": "code.save", "args": {"class": "Square", "side": "instance", "source": "isSquare\n\t^ false", "category": "testing"}}"#,
    );
    let refused = reply_to(&mut socket, 1);
    assert!(refused.contains("\"tag\":\"readOnly\""), "{refused}");
    assert!(
        std::fs::read_to_string(project.join("src/Shapes/Square.class.st"))
            .unwrap()
            .contains("^ true")
    );
    drop(socket);
    drop(second);
    // A manytalk mcp for the project serves it read-only too (standard input empty: it stops).
    let mut stdio = manytalk();
    stdio.args(["mcp", "--project", p, "--kernel", k]);
    let output = output_within(stdio, PATIENCE);
    let err = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{err}");
    assert!(
        err.contains(&format!("process {holder} ")) && err.contains("serves it read-only"),
        "{err}"
    );
    assert_eq!(std::fs::read_to_string(&lock).unwrap().trim(), holder);
    let mut server = server;
    let mut stdin = server.stdin.take().unwrap();
    writeln!(stdin, "stop").unwrap();
    stdin.flush().unwrap();
    let (status, _, err) = server.wait_for_exit();
    drop(stdin);
    assert_eq!(status.code(), Some(0), "stopped: {}", err.lines().count());
    assert_eq!(
        std::fs::read_to_string(&lock).unwrap(),
        "",
        "the clean stop releases the lock"
    );
    assert!(
        !first_file.exists(),
        "the clean stop removes the token file"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// Starts `manytalk serve --port 0` with `args` and its standard output's reader gone before the
/// serving line, and answers its status and standard error once it has ended.
fn serve_without_a_reader(args: &[&str]) -> (ExitStatus, String) {
    let mut child = manytalk()
        .args(["serve", "--port", "0"])
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the manytalk binary runs");
    drop(child.stdout.take());
    let deadline = Instant::now() + PATIENCE;
    while child.try_wait().unwrap().is_none() {
        assert!(Instant::now() < deadline, "the server did not end");
        std::thread::sleep(Duration::from_millis(20));
    }
    let output = child.wait_with_output().unwrap();
    (
        output.status,
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

/// Slice WS-K38: a standard output whose reader went away before the serving line still ends
/// `serve` quietly with 141 (slice WS-K7), now through the command's own return, so that the token
/// files it wrote are removed — before, the process ended where it stood and left them — and,
/// under `--project`, the project's lock is released (its pid cleared). Since slice WS-MV5 a
/// browser-only `serve --project` takes the lock too, as a marker (ADR-035 K.7, K6 (b)).
#[test]
fn a_serving_line_without_a_reader_removes_the_token_files_and_releases_the_lock() {
    let corpus = repo_root().join("corpus");
    if !corpus.is_dir() {
        println!("skipped: no corpus directory");
        return;
    }
    let corpus = corpus.canonicalize().unwrap();
    let dir = std::env::temp_dir().join(format!("manytalk-serve-no-reader-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let project = dir.join("shapes");
    copy_tree(&repo_root().join("examples/shapes"), &project);
    let _ = std::fs::remove_dir_all(project.join("build"));
    let project = project.canonicalize().unwrap();
    let (p, k) = (project.to_str().unwrap(), corpus.to_str().unwrap());
    let lock = project.join("build/mcp.lock");

    let page_file = dir.join("browser.page.token");
    let (status, err) = serve_without_a_reader(&[
        "--project",
        p,
        "--kernel",
        k,
        "--token-file",
        page_file.to_str().unwrap(),
    ]);
    assert_eq!(status.code(), Some(141), "{err}");
    assert!(!page_file.exists(), "the page's token file is removed");
    assert!(
        project.join("build/Shapes.mtimage").is_file(),
        "the writer builds the project's image"
    );
    assert_eq!(
        std::fs::read_to_string(&lock).unwrap(),
        "",
        "a browser-only serve --project takes the marker and releases it (slice WS-MV5)"
    );

    let (page_file, mcp_file) = (dir.join("mcp.page.token"), dir.join("mcp.mcp.token"));
    let (status, err) = serve_without_a_reader(&[
        "--project",
        p,
        "--kernel",
        k,
        "--token-file",
        page_file.to_str().unwrap(),
        "--mcp",
        "--mcp-token-file",
        mcp_file.to_str().unwrap(),
    ]);
    assert_eq!(status.code(), Some(141), "{err}");
    assert!(
        !page_file.exists() && !mcp_file.exists(),
        "both token files are removed"
    );
    assert_eq!(
        std::fs::read_to_string(&lock).unwrap(),
        "",
        "the project's lock is released"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// Waits until `child` has ended (at most `PATIENCE`) and answers its status.
fn ended(child: &mut Child) -> ExitStatus {
    let deadline = Instant::now() + PATIENCE;
    loop {
        if let Some(status) = child.try_wait().unwrap() {
            return status;
        }
        assert!(Instant::now() < deadline, "the server did not end");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// The review of slice WS-K38, n1: a standard error whose reader went away ends `serve` with 141
/// (slice WS-K7) at whichever write meets it, but only after the token files are removed and the
/// project's lock released (`output::before_broken_pipe_exit`) — before, the MCP token's note and
/// the clean stop's `stopped` line ended the process where they stood and left both. Under
/// `--mcp` the note, the first write to standard error once the files exist, meets it; under
/// `--project --mcp` the start's first write, the lock's pid cleared; and a browser-only server
/// with `--token-file` meets it at the `stopped` line of a clean stop.
#[test]
fn a_standard_error_without_a_reader_removes_the_token_files_and_releases_the_lock() {
    let Some(image) = kernel("no-stderr-reader") else {
        return;
    };
    let dir = image.parent().unwrap().to_path_buf();
    let corpus = repo_root().join("corpus").canonicalize().unwrap();
    let project = dir.join("shapes");
    copy_tree(&repo_root().join("examples/shapes"), &project);
    let _ = std::fs::remove_dir_all(project.join("build"));
    let project = project.canonicalize().unwrap();
    let start = |args: &[&str], piped: bool| {
        let mut child = manytalk()
            .args(["serve", "--port", "0"])
            .args(args)
            .stdin(if piped { Stdio::piped() } else { Stdio::null() })
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("the manytalk binary runs");
        drop(child.stderr.take());
        child
    };

    // The MCP token's note.
    let (page, mcp) = (dir.join("note.page.token"), dir.join("note.mcp.token"));
    let mut child = start(
        &[
            "--image",
            image.to_str().unwrap(),
            "--mcp",
            "--token-file",
            page.to_str().unwrap(),
            "--mcp-token-file",
            mcp.to_str().unwrap(),
        ],
        false,
    );
    assert_eq!(ended(&mut child).code(), Some(141));
    assert!(
        !page.exists() && !mcp.exists(),
        "the note's broken write removes both token files"
    );

    // Under --project --mcp: the lock released.
    let mcp = dir.join("project.mcp.token");
    let mut child = start(
        &[
            "--project",
            project.to_str().unwrap(),
            "--kernel",
            corpus.to_str().unwrap(),
            "--mcp",
            "--mcp-token-file",
            mcp.to_str().unwrap(),
        ],
        false,
    );
    assert_eq!(ended(&mut child).code(), Some(141));
    assert!(!mcp.exists(), "the MCP token's file is removed");
    assert_eq!(
        std::fs::read_to_string(project.join("build/mcp.lock")).unwrap(),
        "",
        "the project's lock is released"
    );

    // The clean stop's `stopped` line.
    let page = dir.join("stopped.page.token");
    let mut child = start(
        &[
            "--image",
            image.to_str().unwrap(),
            "--token-file",
            page.to_str().unwrap(),
        ],
        true,
    );
    let mut line = String::new();
    BufReader::new(child.stdout.take().unwrap())
        .read_line(&mut line)
        .unwrap();
    assert!(line.starts_with("serving "), "{line:?}");
    assert!(page.is_file(), "the server serves with its token file");
    let mut stdin = child.stdin.take().unwrap();
    writeln!(stdin, "stop").unwrap();
    stdin.flush().unwrap();
    assert_eq!(ended(&mut child).code(), Some(141));
    drop(stdin);
    assert!(
        !page.exists(),
        "the stopped line's broken write removes the token file"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// The resident memory of the process `pid` in KiB, read by `ps -o rss=` run as a process.
#[cfg(any(target_os = "macos", target_os = "linux"))]
fn resident_kib(pid: u32) -> u64 {
    let output = Command::new("ps")
        .args(["-o", "rss=", "-p", &pid.to_string()])
        .output()
        .expect("ps runs");
    String::from_utf8_lossy(&output.stdout)
        .trim()
        .parse()
        .unwrap_or_else(|_| panic!("no resident size for {pid}"))
}

/// The review of slice WS-MC3b, m1: a read holds memory in proportion to what arrived, not to what
/// a peer declared. Four WebSocket frames each declare a payload of 16 MiB — the most a frame may
/// carry — and send 16 bytes of it; while their reads wait for the rest, the server's resident
/// memory grows by less than one declared payload (a buffer of the declared length, allocated
/// before anything arrived, made it grow by 96 MiB for the four).
#[cfg(any(target_os = "macos", target_os = "linux"))]
#[test]
fn a_declared_payload_holds_no_memory_before_it_arrives() {
    let Some(image) = kernel("declared-payload") else {
        return;
    };
    let server = Server::start(&image, &[]);
    let (port, token) = (server.port, server.token.clone());
    let pid = server.child.id();
    let mut sockets: Vec<TcpStream> = (0..4).map(|_| upgrade(port, &token)).collect();
    std::thread::sleep(Duration::from_secs(1));
    let before = resident_kib(pid);
    let mask = [0x37u8, 0xfa, 0x21, 0x3d];
    for socket in &mut sockets {
        // FIN and binary, masked, the 64-bit length 16 MiB, the key, then 16 bytes of the payload.
        let mut frame = vec![0x82, 0x80 | 127];
        frame.extend_from_slice(&(16u64 * 1024 * 1024).to_be_bytes());
        frame.extend_from_slice(&mask);
        frame.extend((0..16).map(|i| b'x' ^ mask[i % 4]));
        socket.write_all(&frame).unwrap();
        socket.flush().unwrap();
    }
    std::thread::sleep(Duration::from_secs(2));
    let after = resident_kib(pid);
    let grown = after.saturating_sub(before);
    println!("four declared payloads of 16 MiB: resident {before} KiB, then {after} KiB");
    assert!(
        grown < 16 * 1024,
        "the server grew by {grown} KiB for four payloads it was only told of"
    );
    drop(sockets);
    let _ = server.finish();
    let _ = std::fs::remove_dir_all(image.parent().unwrap());
}

/// ADR-035 K.7, K.8 (the administrator's decision D140, K7 (a); slice WS-MV5) under a
/// browser-only `serve --project`: a class file edited by hand refuses the browser's save of the
/// class before any effect (`conflict`, the file named and kept), `code.diskChanges` lists the
/// method with the disk's source, `code.loadFromDisk` with another hash takes nothing
/// (`changedAgain`) and with the hash it answered takes the disk's version in, writing nothing;
/// the save after it is written, over the hand edit's other text kept.
#[test]
fn a_hand_edit_refuses_the_browsers_save_until_load_from_disk_takes_it_in() {
    let corpus = repo_root().join("corpus");
    if !corpus.is_dir() {
        println!("skipped: no corpus directory");
        return;
    }
    let corpus = corpus.canonicalize().unwrap();
    let dir = std::env::temp_dir().join(format!("manytalk-serve-disk-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let project = dir.join("shapes");
    copy_tree(&repo_root().join("examples/shapes"), &project);
    let _ = std::fs::remove_dir_all(project.join("build"));
    let project = project.canonicalize().unwrap();
    let (p, k) = (project.to_str().unwrap(), corpus.to_str().unwrap());
    let server = Server::start_args(&["--project", p, "--kernel", k], false);
    let mut socket = upgrade(server.port, &server.token);
    let file = project.join("src/Shapes/Square.class.st");
    let text = std::fs::read_to_string(&file).unwrap();
    std::fs::write(
        &file,
        text.replace("^ side * side\n", "^ side * side * 1\n"),
    )
    .unwrap();
    send_text(
        &mut socket,
        r#"{"id": 1, "op": "code.save", "args": {"class": "Square", "side": "instance", "source": "isSquare\n\t^ false", "category": "testing"}}"#,
    );
    let refused = reply_to(&mut socket, 1);
    assert!(refused.contains("\"tag\":\"conflict\""), "{refused}");
    assert!(refused.contains("Shapes/Square.class.st"), "{refused}");
    assert!(std::fs::read_to_string(&file).unwrap().contains("^ true"));
    send_text(
        &mut socket,
        r#"{"id": 2, "op": "code.diskChanges", "args": {}}"#,
    );
    let listed = reply_to(&mut socket, 2);
    assert!(listed.contains("Square >> area"), "{listed}");
    assert!(listed.contains("side * side * 1"), "{listed}");
    let hash = json_string(&listed, "hash").expect("a hash");
    send_text(
        &mut socket,
        r#"{"id": 3, "op": "code.loadFromDisk", "args": {"files": [{"path": "Shapes/Square.class.st", "hash": "0000"}]}}"#,
    );
    assert!(reply_to(&mut socket, 3).contains("changedAgain"));
    send_text(
        &mut socket,
        &format!(
            r#"{{"id": 4, "op": "code.loadFromDisk", "args": {{"files": [{{"path": "Shapes/Square.class.st", "hash": "{hash}"}}]}}}}"#
        ),
    );
    let loaded = reply_to(&mut socket, 4);
    assert!(loaded.contains("\"state\":\"adopted\""), "{loaded}");
    send_text(
        &mut socket,
        r#"{"id": 5, "op": "code.source", "args": {"class": "Square", "side": "instance", "selector": "area"}}"#,
    );
    assert!(reply_to(&mut socket, 5).contains("side * side * 1"));
    send_text(
        &mut socket,
        r#"{"id": 6, "op": "code.save", "args": {"class": "Square", "side": "instance", "source": "isSquare\n\t^ false", "category": "testing"}}"#,
    );
    let saved = reply_to(&mut socket, 6);
    assert!(
        saved.contains("\"written\":[\"Shapes/Square.class.st\"]"),
        "{saved}"
    );
    let written = std::fs::read_to_string(&file).unwrap();
    assert!(
        written.contains("side * side * 1") && written.contains("^ false"),
        "{written}"
    );
    drop(socket);
    drop(server);
    let _ = std::fs::remove_dir_all(&dir);
}

/// §28.3 in a server at work: a class that a tab defined gets another variable by the evaluation of
/// one tab while another tab's evaluation uses its instances without a pause, and the listener, its
/// connections and idle workers wait. Every instance has the variable, the busy evaluation ends
/// with what it would have had, and the server goes on.
#[test]
fn a_class_gets_another_variable_while_the_server_works() {
    let Some(image) = kernel("layout-change") else {
        return;
    };
    for extra in [
        &["--reference"][..],
        &["--workers", "4"][..],
        &["--workers", "4", "--low-latency"][..],
    ] {
        let server = Server::start(&image, extra);
        let (port, token) = (server.port, server.token.clone());
        let [mut busy, mut changing] = [0; 2].map(|_| upgrade(port, &token));
        let evaluate = |socket: &mut TcpStream, source: &str| {
            let request =
                format!(r#"{{"id": 1, "op": "eval.evaluate", "args": {{"source": "{source}"}}}}"#);
            send_text(socket, &request);
        };
        evaluate(
            &mut changing,
            "| class | class := Behavior primDefine: { #name -> #ServedCrate. #superclass -> \
             #IdentityObject. #instVars -> #(#label) }. class privateSealDefined; primBind. \
             Smalltalk at: #ServedCrates put: (SharedStorage size: 2 initial: 0). 'defined'",
        );
        let reply = read_text(&mut changing);
        assert!(reply.contains("'defined'"), "{extra:?}: {reply}");
        // It counts its rounds and goes on until the other tab has said that it is done.
        evaluate(
            &mut busy,
            "| crates class var wrong | class := Smalltalk at: #ServedCrate. wrong := 0. crates := \
             (1 to: 50) asArray collect: [ :i | class new instVarAt: 1 put: i; yourself ]. [ \
             (ServedCrates at: 2) = 0 ] whileTrue: [ 1 to: 50 do: [ :i | ((crates at: i) instVarAt: 1) \
             = i ifFalse: [ wrong := wrong + 1 ] ]. ServedCrates at: 1 put: (ServedCrates at: 1) + 1 \
             ]. { wrong. crates allSatisfy: [ :each | each class instSize = 6 and: [ (each instVarAt: \
             6) isNil ] ] }",
        );
        evaluate(
            &mut changing,
            "1 to: 5 do: [ :k | | seen names | seen := ServedCrates at: 1. [ (ServedCrates at: 1) > \
             seen ] whileFalse: [ Processor yield ]. names := (Smalltalk at: #ServedCrate) \
             instanceVariableNames. Behavior primReshape: { #layoutEpoch -> RuntimeDiagnostics \
             layoutEpoch. #classes -> { { Smalltalk at: #ServedCrate. names copyWith: 'added' , k \
             printString } } } ]. ServedCrates at: 2 put: 1. 'changed'",
        );
        let reply = read_text(&mut changing);
        assert!(reply.contains("'changed'"), "{extra:?}: {reply}");
        let reply = read_text(&mut busy);
        assert!(reply.contains("#(0 true)"), "{extra:?}: {reply}");
        // The listener takes connections as before.
        assert_eq!(status_of(port, "/web/style.css"), Some(200), "{extra:?}");
        let (rest, err) = server.finish();
        assert_eq!(rest, "", "{extra:?}");
        assert!(!err.contains("panicked"), "{extra:?}: {err}");
    }
    let _ = std::fs::remove_dir_all(image.parent().unwrap());
}
