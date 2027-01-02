//! Supervision over real processes (ADR-035 J.6; the administrator's decision D122: J4 (a), J5 (b);
//! slice WS-RJ2): `manytalk mcp` runs its image in a child process of the same binary and restarts
//! it — a child killed in the middle of a call (the call answered with the restart and the unit the
//! journal recovered to, the old workspace's handle closed, the next call served, the lock still
//! the parent's), a hung child (`SIGSTOP`: no line comes; the kill and the restart), a child that
//! never begins its stop after the end of the input (slice WS-K63: killed within the limit `stop`,
//! the lock released; calls queued behind the end all answered and landed; a signal after the end
//! bounding only the time without progress), the restart limit (three within ten minutes; the
//! fourth crash answered and the command ended), and the crash edge WS-CC2 found (a start by hand
//! after a crash no longer ends the session before a reply carried the recovery's offer). `serve
//! --project --mcp` restarted keeps its port and both tokens. `--open` opens the browser once — a
//! stub opener (`MANYTALK_OPEN_STUB`), never a browser —, neither a restarted child nor a rewound
//! image opening it again (slice WS-CC3). Standard library only (ADR-007): JSON is matched as text.

mod common;

use common::{output_of, spawned, status_of};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, ExitStatus, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Longest wait for any answer before the test fails instead of hanging.
const PATIENCE: Duration = Duration::from_secs(180);

/// How long after closing the parent's input a test signals it, tripled in a debug build: longer
/// than any lag of the parent's reader of its input under load, so that the parent has read the end
/// before the signal, as after MCP's shutdown (slice WS-J5a; the release gate's rehearsal). Unix
/// only, as the one test that signals.
#[cfg(unix)]
const SIGNAL_AFTER_CLOSE: Duration = Duration::from_secs(2);

/// The supervisor's default `Limits::progress` in a release build (`mcp::STOP_AFTER_INPUT`),
/// tripled in a debug build: how long a child serving after a signal after the end of its input may
/// go without progress.
#[cfg(unix)]
const PROGRESS: Duration = Duration::from_secs(5);

fn manytalk() -> Command {
    common::manytalk_command()
}

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// A fresh scratch directory of this test process.
fn scratch(name: &str) -> PathBuf {
    mt_scratch::directory(&format!("manytalk-supervisor-{name}"))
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
    let built = output_of(manytalk().args([
        "build",
        corpus.to_str().unwrap(),
        "-o",
        image.to_str().unwrap(),
    ]));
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

/// The project's arguments: `--project <dir> --kernel <corpus>`.
fn project_args(project: &Path) -> Vec<String> {
    vec![
        "--project".to_string(),
        project.to_str().unwrap().to_string(),
        "--kernel".to_string(),
        repo_root().join("corpus").to_str().unwrap().to_string(),
    ]
}

const INITIALIZE: &str = r#"{"jsonrpc":"2.0","id":0,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"supervisor.rs","version":"1"}}}"#;
const INITIALIZED: &str = r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#;

/// A legacy `tools/call`.
fn call(id: u32, tool: &str, arguments: &str) -> String {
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

/// A running `manytalk mcp` (the parent): its standard input held, its standard output read line
/// by line and its standard error collected by threads of their own.
struct Mcp {
    child: Child,
    stdin: Option<ChildStdin>,
    lines: Receiver<String>,
    stdout: Arc<Mutex<Vec<String>>>,
    stderr: Arc<Mutex<String>>,
}

impl Mcp {
    fn start(args: &[String]) -> Mcp {
        Mcp::spawn_with(manytalk(), args)
    }

    /// `manytalk mcp` with `args` over `command` (its environment set by the caller).
    fn spawn_with(mut command: Command, args: &[String]) -> Mcp {
        command.arg("mcp").args(args);
        let mut child = spawned(
            command
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped()),
        );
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

    fn send(&mut self, message: &str) {
        let stdin = self.stdin.as_mut().expect("standard input is open");
        stdin.write_all(message.as_bytes()).unwrap();
        stdin.write_all(b"\n").unwrap();
        stdin.flush().unwrap();
    }

    /// The response to `id`, the lines before it skipped.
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

    fn ask(&mut self, id: u32, message: &str) -> String {
        self.send(message);
        self.response(id)
    }

    /// The next line holding `needle`, the lines before it skipped.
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

    /// The legacy session's start.
    fn initialize(&mut self) {
        let answer = self.ask(0, INITIALIZE);
        assert!(answer.contains("\"protocolVersion\""), "{answer}");
        self.send(INITIALIZED);
    }

    /// The pid of the `n`-th child (from 1), once standard error names it.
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
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// Waits for the process to exit within `limit`: its status and standard error.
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
            std::thread::sleep(Duration::from_millis(10));
        };
        let settle = Instant::now() + Duration::from_secs(10);
        while (Arc::strong_count(&self.stderr) > 1 || Arc::strong_count(&self.stdout) > 1)
            && Instant::now() < settle
        {
            std::thread::sleep(Duration::from_millis(10));
        }
        let lines = self.stdout.lock().unwrap().clone();
        let errors = self.stderr.lock().unwrap().clone();
        (status, lines, errors)
    }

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

/// Sends `signal` (`STOP`, say) to `pid` by `/bin/kill`.
#[cfg(unix)]
fn signal(pid: u32, signal: &str) {
    let sent = status_of(
        Command::new("/bin/kill")
            .arg(format!("-{signal}"))
            .arg(pid.to_string()),
    );
    assert!(sent.success(), "kill -{signal} {pid}");
}

/// Kills `pid` the system's way: `SIGKILL` on POSIX, `TerminateProcess` (`taskkill /F`) on Windows
/// (untested there until slice WS-MC4's visit).
fn kill(pid: u32) {
    #[cfg(unix)]
    signal(pid, "KILL");
    #[cfg(windows)]
    {
        let root = std::env::var_os("SystemRoot")
            .map_or_else(|| PathBuf::from(r"C:\Windows"), PathBuf::from);
        let sent = status_of(
            Command::new(root.join(r"System32\taskkill.exe"))
                .args(["/F", "/PID", &pid.to_string()])
                .stdout(Stdio::null()),
        );
        assert!(sent.success(), "taskkill /F /PID {pid}");
    }
}

/// J.6: a child killed in the middle of a call. The call is answered with a tool error saying the
/// image crashed and was recovered to unit 0, the old workspace's handle answers closed because
/// the image restarted, the next workspace is served, the legacy session goes on (its
/// `initialize` replayed to the new child), and the project's lock stays the parent's.
#[test]
fn a_child_killed_mid_call_is_restarted_and_the_call_answered() {
    let Some(project) = shapes("killed") else {
        return;
    };
    let mut mcp = Mcp::start(&project_args(&project));
    mcp.initialize();
    let opened = mcp.ask(1, &call(1, "open_workspace", "{}"));
    let handle = json_string(&opened, "workspace").expect("a handle");
    // An evaluation that does not end before the kill, then a call answered after it: the
    // evaluation is in flight at the child.
    mcp.send(&call(
        2,
        "evaluate",
        &format!(
            r#"{{"workspace":"{handle}","source":"[ true ] whileTrue","timeoutSeconds":300}}"#
        ),
    ));
    let info = mcp.ask(3, &call(3, "image_info", "{}"));
    assert!(info.contains("\"isError\":false"), "{info}");
    let first = mcp.child_pid(1);
    assert_ne!(first, mcp.pid());
    kill(first);
    let answer = mcp.response(2);
    assert!(
        answer.contains("\"isError\":true") && answer.contains("\"tag\":\"restarted\""),
        "{answer}"
    );
    assert!(
        answer.contains("crashed") && answer.contains("recovered to unit 0"),
        "{answer}"
    );
    let second = mcp.child_pid(2);
    assert_ne!(first, second);
    // The old handle: closed by the restart; a new workspace evaluates.
    let old = mcp.ask(
        4,
        &call(
            4,
            "evaluate",
            &format!(r#"{{"workspace":"{handle}","source":"3 + 4"}}"#),
        ),
    );
    assert!(
        old.contains("\"tag\":\"closed\"") && old.contains("the image restarted"),
        "{old}"
    );
    let opened = mcp.ask(5, &call(5, "open_workspace", "{}"));
    let fresh = json_string(&opened, "workspace").expect("a handle");
    let seven = mcp.ask(
        6,
        &call(
            6,
            "evaluate",
            &format!(r#"{{"workspace":"{fresh}","source":"3 + 4"}}"#),
        ),
    );
    assert!(
        seven.contains("\"isError\":false") && seven.contains('7'),
        "{seven}"
    );
    let info = mcp.ask(7, &call(7, "image_info", "{}"));
    assert!(
        info.contains("\"restarted\":\"after the image crashed"),
        "{info}"
    );
    // The lock is the parent's throughout.
    let lock = std::fs::read_to_string(project.join("build/mcp.lock")).unwrap();
    assert_eq!(lock.trim(), mcp.pid().to_string());
    mcp.close();
    let (status, lines, errors) = mcp.exit_within(Duration::from_secs(60));
    assert!(status.success(), "{status:?}\n{errors}");
    assert!(
        errors.contains("manytalk mcp: the image crashed"),
        "{errors}"
    );
    for line in &lines {
        assert!(
            line.starts_with('{') && line.contains("\"jsonrpc\":\"2.0\""),
            "{line}"
        );
    }
    assert_eq!(
        std::fs::read_to_string(project.join("build/mcp.lock")).unwrap(),
        "",
        "the lock is released"
    );
}

/// `manytalk mcp`'s legacy session that declares elicitation, so that a write over another
/// writer's version asks by `elicitation/create`.
fn initialize_with_elicitation(mcp: &mut Mcp) {
    let answer = mcp.ask(
        0,
        r#"{"jsonrpc":"2.0","id":0,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{"elicitation":{}},"clientInfo":{"name":"supervisor.rs","version":"1"}}}"#,
    );
    assert!(answer.contains("\"protocolVersion\""), "{answer}");
    mcp.send(INITIALIZED);
}

/// The fixture class the questions' saves write to.
const FIXTURE: &str = r#""class":"McpEndpointFixture","side":"instance""#;

/// Two fresh workspaces, A (`theirs`) and B (`mine`), on calls `first` to `first + 4`: A writes
/// `mv9Asked ^ 1`, B reads it and saves `mv9Asked ^ 2` over A's version, so that the user is
/// asked. Answers the question's id and the two workspaces' handles; B's save, call `first + 4`,
/// waits for the answer.
fn ask_in_a_fresh_pair(mcp: &mut Mcp, first: u32) -> (String, String, String) {
    let opened = mcp.ask(
        first,
        &call(first, "open_workspace", r#"{"name":"theirs"}"#),
    );
    let a = json_string(&opened, "workspace").expect("a handle");
    let opened = mcp.ask(
        first + 1,
        &call(first + 1, "open_workspace", r#"{"name":"mine"}"#),
    );
    let b = json_string(&opened, "workspace").expect("a handle");
    let saved = mcp.ask(
        first + 2,
        &call(
            first + 2,
            "save_method",
            &format!(r#"{{"workspace":"{a}",{FIXTURE},"source":"mv9Asked ^ 1","base":"absent"}}"#),
        ),
    );
    assert!(saved.contains("\"isError\":false"), "{saved}");
    let read = mcp.ask(
        first + 3,
        &call(
            first + 3,
            "method_source",
            &format!(r#"{{"workspace":"{b}",{FIXTURE},"selector":"mv9Asked"}}"#),
        ),
    );
    let base = json_string(&read, "base").expect("a base");
    mcp.send(&call(
        first + 4,
        "save_method",
        &format!(r#"{{"workspace":"{b}",{FIXTURE},"source":"mv9Asked ^ 2","base":"{base}"}}"#),
    ));
    let asked = mcp.line_with("elicitation/create");
    let id = json_string(&asked, "id").expect("the question's id");
    (id, a, b)
}

/// Slice WS-MV9 (the review's m1): a child killed while its approval's question waits for the
/// client. The parent withdraws the question toward the client (`notifications/cancelled`), and
/// the new child's questions are named afresh, so that a late answer to the dead child's dialog —
/// `replace` here — is taken for none of the new child's: its question is decided by its own
/// answer, `keep`. Before, both were `manytalk-approval-1`, and the late `replace` wrote the new
/// child's save.
#[test]
fn a_question_the_dead_child_left_is_withdrawn_and_its_late_answer_taken_for_no_other() {
    let Some(image) = kernel("question") else {
        return;
    };
    let mut mcp = Mcp::start(&["--image".to_string(), image.to_str().unwrap().to_string()]);
    initialize_with_elicitation(&mut mcp);
    let (old, ..) = ask_in_a_fresh_pair(&mut mcp, 1);
    kill(mcp.child_pid(1));
    let answer = mcp.response(5);
    assert!(answer.contains("\"tag\":\"restarted\""), "{answer}");
    let withdrawn = format!(r#""requestId":"{old}""#);
    assert!(
        mcp.stdout
            .lock()
            .unwrap()
            .iter()
            .any(|line| line.contains("notifications/cancelled") && line.contains(&withdrawn)),
        "no withdrawal of {old}: {:?}",
        mcp.stdout.lock().unwrap()
    );
    let (new, ..) = ask_in_a_fresh_pair(&mut mcp, 11);
    assert_ne!(old, new, "the new child names its questions afresh");
    // The dead child's dialog answered late, then the new one's own answer.
    mcp.send(&format!(
        r#"{{"jsonrpc":"2.0","id":"{old}","result":{{"action":"accept","content":{{"decision":"replace"}}}}}}"#
    ));
    mcp.send(&format!(
        r#"{{"jsonrpc":"2.0","id":"{new}","result":{{"action":"accept","content":{{"decision":"keep"}}}}}}"#
    ));
    let decided = mcp.response(15);
    assert!(decided.contains("\"tag\":\"declined\""), "{decided}");
    mcp.close();
    let (status, _, errors) = mcp.exit_within(Duration::from_secs(60));
    assert!(status.success(), "{status:?}\n{errors}");
}

/// Slice WS-K47 (WS-MV9's re-check, n3, the slice's review and its re-check): a question nobody
/// answers or withdraws within the bound — `hold=3` here, ten minutes and a minute by default — is
/// withdrawn toward the client with the reason the parent writes, and answered to the image with
/// the supervisor's mark, so that the save it held is answered `approvalTimedOut` then, naming the
/// supervisor, not after the approval's ten minutes and never as the user's `declined`; the
/// client's late answers to it — `replace`, twice — are taken for no question, and the method
/// stays as A wrote it.
#[test]
fn a_question_past_the_hold_is_withdrawn_its_call_timed_out_and_its_late_answers_taken_for_none() {
    let Some(image) = kernel("hold") else {
        return;
    };
    let mut command = manytalk();
    command.env("MANYTALK_SUPERVISOR_LIMITS", "hold=3");
    let mut mcp = Mcp::spawn_with(
        command,
        &["--image".to_string(), image.to_str().unwrap().to_string()],
    );
    initialize_with_elicitation(&mut mcp);
    // The parent sees the question after this instant and drops it no sooner than 3 s after it saw
    // it: the save's answer comes 3 s after this instant at the earliest, however late the test
    // reads the question.
    let before = Instant::now();
    let (asked, a, _) = ask_in_a_fresh_pair(&mut mcp, 1);
    let answer = mcp.response(5);
    let after = before.elapsed();
    assert!(answer.contains("\"tag\":\"approvalTimedOut\""), "{answer}");
    assert!(
        answer.contains("supervisor withdrew its question"),
        "{answer}"
    );
    assert!(
        after >= Duration::from_secs(3),
        "answered {after:?} after the question's call, before the bound: {answer}"
    );
    let withdrawn = format!(r#""requestId":"{asked}""#);
    let reason = r#""reason":"the image kept this question open for 3 s: nothing was written""#;
    assert!(
        mcp.stdout.lock().unwrap().iter().any(|line| {
            line.contains("notifications/cancelled")
                && line.contains(&withdrawn)
                && line.contains(reason)
        }),
        "no withdrawal of {asked}: {:?}",
        mcp.stdout.lock().unwrap()
    );
    mcp.stderr_until(&format!(
        "manytalk mcp: the image's request \"{asked}\" to the client got no answer and no withdrawal within 3 s; withdrawing it toward the client"
    ));
    // The dialog answered late, twice: neither reaches the image, which would replace A's method
    // were it still asking.
    let late = format!(
        r#"{{"jsonrpc":"2.0","id":"{asked}","result":{{"action":"accept","content":{{"decision":"replace"}}}}}}"#
    );
    mcp.send(&late);
    mcp.send(&late);
    let read = mcp.ask(
        6,
        &call(
            6,
            "method_source",
            &format!(r#"{{"workspace":"{a}",{FIXTURE},"selector":"mv9Asked"}}"#),
        ),
    );
    assert!(
        read.contains("mv9Asked ^ 1") && !read.contains("mv9Asked ^ 2"),
        "{read}"
    );
    let taken = format!(
        "manytalk mcp: the client's answer to the image's request \"{asked}\", which was withdrawn, is taken for no question"
    );
    let deadline = Instant::now() + PATIENCE;
    while mcp.stderr.lock().unwrap().matches(&taken).count() < 2 {
        assert!(
            Instant::now() < deadline,
            "standard error never said {taken:?} twice:\n{}",
            mcp.stderr.lock().unwrap()
        );
        std::thread::sleep(Duration::from_millis(20));
    }
    mcp.close();
    let (status, _, errors) = mcp.exit_within(Duration::from_secs(60));
    assert!(status.success(), "{status:?}\n{errors}");
}

/// J.6: a hung child — stopped by `SIGSTOP`, so that no line comes from it — is killed and a new
/// child serves; the call it held is answered with the hang.
#[cfg(unix)]
#[test]
fn a_hung_child_is_killed_and_restarted() {
    let Some(image) = kernel("hung") else {
        return;
    };
    let mut mcp = Mcp::start(&["--image".to_string(), image.to_str().unwrap().to_string()]);
    mcp.initialize();
    let first = mcp.child_pid(1);
    signal(first, "STOP");
    let started = Instant::now();
    mcp.send(&call(1, "image_info", "{}"));
    let answer = mcp.response(1);
    assert!(
        answer.contains("\"tag\":\"restarted\"") && answer.contains("hung (no line came"),
        "{answer}"
    );
    assert!(answer.contains("started afresh"), "{answer}");
    assert!(
        started.elapsed() >= Duration::from_secs(5),
        "not before the silence's limit"
    );
    let second = mcp.child_pid(2);
    assert_ne!(first, second);
    let info = mcp.ask(2, &call(2, "image_info", "{}"));
    assert!(
        info.contains("\"isError\":false") && info.contains("hung"),
        "{info}"
    );
    mcp.close();
    let (status, _, errors) = mcp.exit_within(Duration::from_secs(60));
    assert!(status.success(), "{status:?}\n{errors}");
    assert!(errors.contains("manytalk mcp: the image hung"), "{errors}");
}

/// Slice WS-K63: after the end of its input the parent waits for an idle child's stop within a
/// bound. A child that serves on idle — its health lines coming, every call answered — and never
/// begins its stop (a debug build's `MANYTALK_SUPERVISED_IGNORES_STOP=1`: it takes no stop from
/// its parent's line) is killed once `stop` (2 s here) passed since the end, said on standard
/// error, and the command exits 1 with its lock released, so that the next start writes the
/// project; before, the parent waited for it without end. That next start, under the same short
/// `stop` and without the knob, still stops cleanly at the end of its input. A release build reads
/// no knob: there the test is skipped.
#[test]
fn a_child_that_never_begins_its_stop_is_killed_within_the_bound() {
    if !cfg!(debug_assertions) {
        println!("skipped: MANYTALK_SUPERVISED_IGNORES_STOP is a debug build's");
        return;
    }
    let Some(project) = shapes("no-stop") else {
        return;
    };
    let lock = project.join("build/mcp.lock");
    let mut command = manytalk();
    command
        .env("MANYTALK_SUPERVISOR_LIMITS", "stop=2")
        .env("MANYTALK_SUPERVISED_IGNORES_STOP", "1");
    let mut mcp = Mcp::spawn_with(command, &project_args(&project));
    mcp.initialize();
    let info = mcp.ask(1, &call(1, "image_info", "{}"));
    assert!(
        info.contains("\"isError\":false") && info.contains("\"readOnly\":null"),
        "{info}"
    );
    assert_eq!(
        std::fs::read_to_string(&lock).unwrap().trim(),
        mcp.pid().to_string()
    );
    let child = mcp.child_pid(1);
    let ended = Instant::now();
    mcp.close();
    let (status, _, errors) = mcp.exit_within(Duration::from_secs(60));
    let took = ended.elapsed();
    println!("killed {} ms after the end of the input", took.as_millis());
    assert_eq!(status.code(), Some(1), "{errors}");
    assert!(
        errors.contains("idle after the end of the input, it did not begin its stop within 2 s"),
        "{errors}"
    );
    assert!(
        took >= Duration::from_secs(2),
        "not before the bound: {took:?}"
    );
    assert!(took < Duration::from_secs(20), "within the bound: {took:?}");
    assert_eq!(
        std::fs::read_to_string(&lock).unwrap(),
        "",
        "the lock is released"
    );
    #[cfg(unix)]
    {
        let alive = status_of(
            Command::new("/bin/kill")
                .args(["-0", &child.to_string()])
                .stderr(Stdio::null()),
        );
        assert!(!alive.success(), "the child {child} is gone");
    }
    #[cfg(not(unix))]
    let _ = child;
    let mut command = manytalk();
    command.env("MANYTALK_SUPERVISOR_LIMITS", "stop=2");
    let mut next = Mcp::spawn_with(command, &project_args(&project));
    next.initialize();
    let info = next.ask(1, &call(1, "image_info", "{}"));
    assert!(
        info.contains("\"readOnly\":null"),
        "the next start writes: {info}"
    );
    next.close();
    let (status, _, errors) = next.exit_within(Duration::from_secs(60));
    assert!(status.success(), "{status:?}\n{errors}");
    assert!(!errors.contains("did not begin its stop"), "{errors}");
}

/// `count` `save_method` calls of `Shape`'s `k63queued<n> ^ <n>`, ids from 100, one per line; the
/// second half carries a fraction in its `_meta` (slice WS-K63's re-review: the parent's reader
/// refused one, and the call went untracked).
fn queued_saves(workspace: &str, count: u32) -> String {
    queued_saves_in(workspace, count, &["Shape"])
}

/// [`queued_saves`] with the `n`-th save in `classes[n % classes.len()]`.
fn queued_saves_in(workspace: &str, count: u32, classes: &[&str]) -> String {
    let mut batch = String::new();
    for n in 0..count {
        let meta = if n < count / 2 {
            ""
        } else {
            r#","_meta":{"k63":1.5}"#
        };
        let class = classes[n as usize % classes.len()];
        batch.push_str(&format!(
            r#"{{"jsonrpc":"2.0","id":{},"method":"tools/call","params":{{"name":"save_method","arguments":{{"workspace":"{workspace}","class":"{class}","side":"instance","source":"k63queued{n} ^ {n}","category":"k63","base":"absent"}}{meta}}}}}"#,
            100 + n
        ));
        batch.push('\n');
    }
    batch
}

/// The classes of the example project the signal test spreads its saves over first (slice WS-K84):
/// a save's time grows with the methods its class holds — at `opt-level` 1 on the release machine
/// from about 50 ms to 430 ms over `Shape`'s first 260 (the mean of the first 25 saves 50 ms, of
/// the last nine 431) —, and over the four classes in turn it grows about a quarter as fast (45
/// to 75 ms over 200 saves).
#[cfg(unix)]
const SHAPE_CLASSES: [&str; 4] = ["Shape", "Rect", "Square", "ShapeCatalog"];

/// The most saves of the signal test's queue one class takes (slice WS-K84's review, S3): a
/// save's time grows with its class's methods, so a queue of `count` saves over a fixed number of
/// classes takes time that grows as `count` squared, while `count` grows as the measured save's
/// time falls — on a quiet release machine 46 ms a save, 804 saves over the four classes and the
/// child's exit 112 s after the signal, against [`PATIENCE`]'s 180. Twenty a class keep a save
/// within about a fifth of its first time, and the queue's time near what its count says.
#[cfg(unix)]
const QUEUED_A_CLASS: u32 = 20;

/// The classes `count` queued saves go to, [`QUEUED_A_CLASS`] at most each: [`SHAPE_CLASSES`],
/// then classes `SignalQueue<i>` of the package `Shapes` defined through `define_class` for the
/// rest (ids from 1 000 000, clear of the queue's).
#[cfg(unix)]
fn queue_classes(mcp: &mut Mcp, workspace: &str, count: u32) -> Vec<String> {
    let mut classes: Vec<String> = SHAPE_CLASSES.iter().map(|c| c.to_string()).collect();
    let wanted = count.div_ceil(QUEUED_A_CLASS) as usize;
    for i in 0..wanted.saturating_sub(classes.len()) {
        let name = format!("SignalQueue{i}");
        let id = 1_000_000 + i as u32;
        let definition = format!(
            "Class {{\\n\\t#name : #{name},\\n\\t#superclass : #IdentityObject,\\n\\t#category : 'Shapes'\\n}}"
        );
        let defined = mcp.ask(
            id,
            &call(
                id,
                "define_class",
                &format!(
                    r#"{{"workspace":"{workspace}","package":"Shapes","definition":"{definition}","base":"absent"}}"#
                ),
            ),
        );
        assert!(defined.contains("\"isError\":false"), "{defined}");
        classes.push(name);
    }
    classes
}

/// How many saves a round of [`save_time`] times.
#[cfg(unix)]
const PROBES: u32 = 16;

/// The rounds of [`PROBES`] saves [`save_time`] times at most.
#[cfg(unix)]
const PROBE_ROUNDS: u32 = 2;

/// What [`save_time`] read: the fastest save, the slowest, and the saves timed.
#[cfg(unix)]
struct SaveTimes {
    fastest: Duration,
    slowest: Duration,
    probes: u32,
}

/// The time a `save_method` call takes in this build on this machine (slice WS-K84 and its
/// re-review), measured since it is no constant: a debug build's save took about half a second at
/// `opt-level` 0 and takes a tenth of that at 1, the development profile's level since the
/// administrator's decision D187. [`PROBES`] saves of `k84probe<n> ^ <n>` over [`SHAPE_CLASSES`]
/// in turn, one at a time (ids 50 on), each timed from its request to its answer, over a second or
/// two; a second round where the slowest took more than half as long again as the fastest, the
/// machine's load changing under them. The queue is sized from the fastest: only a time read too
/// short is safe, the queue then lasting longer, while a load that falls after the probes — the
/// first seconds of `scripts/check.sh`'s lane T, every lane and four test binaries starting at once
/// — made a mean read 152 ms a save where the queue then ran at 69 ms or less, and the queue fell
/// short (WS-K85's timed check, 2026-12-11). A request's own round trip is in each time, a few
/// milliseconds at most against 45 or more.
#[cfg(unix)]
fn save_time(mcp: &mut Mcp, workspace: &str) -> SaveTimes {
    let mut times = Vec::new();
    for round in 0..PROBE_ROUNDS {
        for k in 0..PROBES {
            let n = round * PROBES + k;
            let class = SHAPE_CLASSES[n as usize % SHAPE_CLASSES.len()];
            let id = 50 + n;
            let started = Instant::now();
            let answer = mcp.ask(
                id,
                &call(
                    id,
                    "save_method",
                    &format!(
                        r#"{{"workspace":"{workspace}","class":"{class}","side":"instance","source":"k84probe{n} ^ {n}","category":"k84","base":"absent"}}"#
                    ),
                ),
            );
            times.push(started.elapsed());
            assert!(answer.contains("\"isError\":false"), "{answer}");
        }
        let fastest = times.iter().copied().min().unwrap_or_default();
        let slowest = times.iter().copied().max().unwrap_or_default();
        if slowest <= fastest * 3 / 2 {
            break;
        }
    }
    SaveTimes {
        fastest: times.iter().copied().min().unwrap_or_default(),
        slowest: times.iter().copied().max().unwrap_or_default(),
        probes: times.len() as u32,
    }
}

/// Slice WS-K63's review and re-review: calls queued behind the end of the input are all answered
/// and all land, however long they take beside the bound. Twelve `save_method` calls go in one
/// write — the last six with a fraction in their `_meta` —, then a request whose id is `true` and
/// a line that is no JSON, and the input ends at once, `stop` at 1 s: the child works through them
/// for longer than that, owing answers all the while, so the bound never counts; every save is
/// answered without error, the last two lines are answered under `id` null, the command exits 0 (a
/// clean stop, the journal's `stop` line written), and the next start recovers nothing and finds
/// every method in the sources. Before the review's fix the bound counted from the end while the
/// child served and killed it in the middle of the queue; before the re-review's, it took the
/// saves with a fraction for no calls at all and killed the child working on them. Either way the
/// next start recovered as after a crash, taking back saves already answered as done.
#[test]
fn calls_queued_behind_the_end_of_the_input_all_land() {
    let Some(project) = shapes("queued-saves") else {
        return;
    };
    let count = 12;
    let mut command = manytalk();
    command.env("MANYTALK_SUPERVISOR_LIMITS", "stop=1");
    let mut mcp = Mcp::spawn_with(command, &project_args(&project));
    mcp.initialize();
    let opened = mcp.ask(1, &call(1, "open_workspace", "{}"));
    let workspace = json_string(&opened, "workspace").expect("a handle");
    let mut batch = queued_saves(&workspace, count);
    batch.push_str("{\"jsonrpc\":\"2.0\",\"id\":true,\"method\":\"ping\"}\n{not json\n");
    let stdin = mcp.stdin.as_mut().expect("standard input is open");
    stdin.write_all(batch.as_bytes()).unwrap();
    stdin.flush().unwrap();
    let ended = Instant::now();
    mcp.close();
    let (status, lines, errors) = mcp.exit_within(PATIENCE);
    println!(
        "{count} queued saves: exit {:?} {} ms after the end of the input",
        status.code(),
        ended.elapsed().as_millis()
    );
    for n in 0..count {
        let id = 100 + n;
        let answer = lines
            .iter()
            .find(|line| is_response_to(line, id))
            .unwrap_or_else(|| panic!("save {id} was not answered; standard error:\n{errors}"));
        assert!(answer.contains("\"isError\":false"), "{answer}");
    }
    let null_answers = lines
        .iter()
        .filter(|line| line.contains("\"id\":null"))
        .count();
    assert_eq!(
        null_answers, 2,
        "the odd id and the line that is no JSON:\n{lines:#?}"
    );
    assert!(status.success(), "{status:?}\n{errors}");
    assert!(!errors.contains("hung"), "{errors}");
    let mut next = Mcp::start(&project_args(&project));
    next.initialize();
    let info = next.ask(1, &call(1, "image_info", "{}"));
    assert!(info.contains("\"readOnly\":null"), "{info}");
    next.close();
    let (status, _, errors) = next.exit_within(Duration::from_secs(60));
    assert!(status.success(), "{status:?}\n{errors}");
    assert!(
        !errors.contains("recovered to unit"),
        "a clean stop: {errors}"
    );
    let source = std::fs::read_to_string(project.join("src/Shapes/Shape.class.st")).unwrap();
    for n in 0..count {
        assert!(
            source.contains(&format!("k63queued{n}")),
            "k63queued{n} is in the sources:\n{source}"
        );
    }
}

/// The saves `100..100 + count` queued behind an evaluation that lets the first of them begin with
/// `how` (`delay_evaluation`), the input closed at once; what the command answered, and its standard
/// error. `None` without the example.
fn saves_at_the_end(
    name: &str,
    limits: &str,
    how: &str,
    millis: u64,
    count: u32,
) -> Option<(std::process::ExitStatus, Vec<String>, String)> {
    let project = shapes(name)?;
    let mut command = manytalk();
    command.env("MANYTALK_SUPERVISOR_LIMITS", limits);
    let mut mcp = Mcp::spawn_with(command, &project_args(&project));
    mcp.initialize();
    let opened = mcp.ask(1, &call(1, "open_workspace", "{}"));
    let workspace = json_string(&opened, "workspace").expect("a handle");
    let delayed = mcp.ask(
        2,
        &call(2, "evaluate", &delay_evaluation(&workspace, how, millis)),
    );
    assert!(delayed.contains("\"isError\":false"), "{delayed}");
    let stdin = mcp.stdin.as_mut().expect("standard input is open");
    stdin
        .write_all(queued_saves(&workspace, count).as_bytes())
        .unwrap();
    stdin.flush().unwrap();
    mcp.close();
    Some(mcp.exit_within(PATIENCE))
}

/// What comes before the end of the input is done, however long it takes, and the time for the stop
/// counts from there. A call that takes long lets the endpoint take what waits behind it, the end of the
/// input too: nothing of that is lost. Nor is a long call that is the last line. Each takes longer than
/// the stop may ([`manytalk::mcp::STOP_AFTER_INPUT`], 5 s), on any machine.
#[test]
fn a_long_call_before_the_end_of_the_input_is_done_and_those_behind_it() {
    std::thread::scope(|scope| {
        for (name, count) in [("long-save-and-others", 12), ("long-save-at-the-end", 1)] {
            scope.spawn(move || {
                let Some((status, lines, errors)) =
                    saves_at_the_end(name, "stop=5", "computes", 7000, count)
                else {
                    return;
                };
                for id in 100..100 + count {
                    let answer = lines.iter().find(|line| is_response_to(line, id));
                    assert!(
                        answer.is_some_and(|answer| answer.contains("\"isError\":false")),
                        "{name}: save {id} was answered {answer:?}; standard error:\n{errors}"
                    );
                }
                assert!(status.success(), "{name}: {status:?}\n{errors}");
            });
        }
    });
}

/// A rewind as the last line: the files go back, and the image that is built from them answers the
/// call, though the input has ended behind it, and stops then.
#[test]
fn a_rewind_before_the_end_of_the_input_is_answered_by_the_next_image() {
    let Some(project) = shapes("piped-rewind") else {
        return;
    };
    let source = project.join("src/Shapes/Shape.class.st");
    let before = std::fs::read_to_string(&source).unwrap();
    let mut mcp = Mcp::start(&project_args(&project));
    mcp.initialize();
    let opened = mcp.ask(1, &call(1, "open_workspace", "{}"));
    let workspace = json_string(&opened, "workspace").expect("a handle");
    let stdin = mcp.stdin.as_mut().expect("standard input is open");
    stdin
        .write_all(queued_saves(&workspace, 1).as_bytes())
        .unwrap();
    stdin.flush().unwrap();
    let saved = mcp.response(100);
    assert!(saved.contains("\"isError\":false"), "{saved}");
    assert_ne!(std::fs::read_to_string(&source).unwrap(), before);
    mcp.send(&call(2, "rewind_image", "{}"));
    mcp.close();
    let (status, lines, errors) = mcp.exit_within(PATIENCE);
    let answer = lines.iter().find(|line| is_response_to(line, 2));
    assert!(
        answer.is_some_and(|answer| answer.contains("\"isError\":false")),
        "the rewind was answered {answer:?}; standard error:\n{errors}"
    );
    assert!(status.success(), "{status:?}\n{errors}");
    assert_eq!(std::fs::read_to_string(&source).unwrap(), before);
}

/// A signal right behind many calls: the image takes few, and each of the others that the command has
/// read is answered too, as one of which nothing was done. What the pipe still holds then nobody has read:
/// 64 KiB at most, some 250 of these lines.
#[cfg(unix)]
#[test]
fn a_signal_right_behind_many_calls_leaves_none_that_was_read_without_an_answer() {
    let Some(project) = shapes("signal-behind-many") else {
        return;
    };
    let count = 1_000;
    let mut mcp = Mcp::start(&project_args(&project));
    mcp.initialize();
    let opened = mcp.ask(1, &call(1, "open_workspace", "{}"));
    let workspace = json_string(&opened, "workspace").expect("a handle");
    let stdin = mcp.stdin.as_mut().expect("standard input is open");
    stdin
        .write_all(queued_saves(&workspace, count).as_bytes())
        .unwrap();
    stdin.flush().unwrap();
    signal(mcp.child.id(), "TERM");
    let (_, lines, errors) = mcp.exit_within(PATIENCE);
    let source = std::fs::read_to_string(project.join("src/Shapes/Shape.class.st")).unwrap();
    let mut answered = 0;
    for n in 0..count {
        let answers: Vec<&String> = lines
            .iter()
            .filter(|line| is_response_to(line, 100 + n))
            .collect();
        assert!(answers.len() <= 1, "save {n}: {answers:?}");
        let Some(answer) = answers.first() else {
            continue;
        };
        answered += 1;
        if answer.contains("nothing of it was done") {
            assert!(
                !source.contains(&format!("k63queued{n} ")),
                "save {n} is there, and its answer says that nothing was done"
            );
        }
    }
    println!("{answered} of {count} answered");
    assert!(
        answered >= count - 300,
        "{answered} of {count} answered; standard error:\n{errors}"
    );
}

/// An evaluation without an end that allocates, so that collections run all the time, with a limit of ten
/// minutes.
const ENDLESS: &str = "[ true ] whileTrue: [ Array new: 1000 ]";

/// The command serving the project with one workspace open, its handle, and its image's `McpWork` told to
/// take `millis` for the first save.
#[cfg(unix)]
fn serving_slow_saves(name: &str, millis: u64) -> Option<(Mcp, String)> {
    let project = shapes(name)?;
    let mut mcp = Mcp::start(&project_args(&project));
    mcp.initialize();
    let opened = mcp.ask(1, &call(1, "open_workspace", "{}"));
    let workspace = json_string(&opened, "workspace").expect("a handle");
    let arguments = delay_evaluation(&workspace, "computes", millis);
    let delayed = mcp.ask(2, &call(2, "evaluate", &arguments));
    assert!(delayed.contains("\"isError\":false"), "{delayed}");
    Some((mcp, workspace))
}

/// An `evaluate` of `source` that may take ten minutes.
fn long_evaluation(id: u32, workspace: &str, source: &str) -> String {
    let arguments =
        format!(r#"{{"workspace":"{workspace}","source":"{source}","timeoutSeconds":600}}"#);
    call(id, "evaluate", &arguments)
}

/// A signal after the end of the input ends evaluations at once, whatever they do: here one that never ends
/// and whose collections would count as progress for as long as it runs, and one that waits for it. The saves
/// that came before the end are done all the same. A session of Claude Code's that ends leaves nothing
/// running.
#[cfg(unix)]
#[test]
fn a_signal_after_the_end_of_the_input_ends_evaluations_and_no_save() {
    let Some((mut mcp, workspace)) = serving_slow_saves("signal-evaluations", 3_000) else {
        return;
    };
    mcp.send(&long_evaluation(50, &workspace, ENDLESS));
    mcp.send(&long_evaluation(51, &workspace, "1"));
    mcp.send(queued_saves(&workspace, 3).trim_end());
    mcp.close();
    std::thread::sleep(SIGNAL_AFTER_CLOSE);
    signal(mcp.pid(), "TERM");
    let (status, lines, errors) = mcp.exit_within(Duration::from_secs(60));
    for (id, expected) in [
        (50, "\"tag\":\"closed\""),
        (51, "\"tag\":\"closed\""),
        (100, "\"isError\":false"),
        (101, "\"isError\":false"),
        (102, "\"isError\":false"),
    ] {
        let answer = lines.iter().find(|line| is_response_to(line, id));
        assert!(
            answer.is_some_and(|answer| answer.contains(expected)),
            "call {id} was answered {answer:?}; standard error:\n{errors}"
        );
    }
    assert!(status.success(), "{status:?}\n{errors}");
}

/// A second signal ends everything at once. The save under way, which would take ten minutes, and the one
/// behind it are answered as stopped.
#[cfg(unix)]
#[test]
fn a_second_signal_after_the_end_of_the_input_ends_everything() {
    let Some((mut mcp, workspace)) = serving_slow_saves("two-signals", 600_000) else {
        return;
    };
    mcp.send(queued_saves(&workspace, 2).trim_end());
    mcp.close();
    std::thread::sleep(SIGNAL_AFTER_CLOSE);
    signal(mcp.pid(), "INT");
    mcp.stderr_until("a signal after the end of the input");
    signal(mcp.pid(), "TERM");
    let (_, lines, errors) = mcp.exit_within(Duration::from_secs(30));
    assert!(errors.contains("a second signal"), "{errors}");
    for id in [100, 101] {
        let answer = lines.iter().find(|line| is_response_to(line, id));
        assert!(
            answer.is_some_and(|answer| answer.contains("\"tag\":\"stopped\"")),
            "save {id} was answered {answer:?}; standard error:\n{errors}"
        );
    }
}

/// A client that is gone without a signal: nothing is written while an evaluation runs, so the supervisor
/// looks whether anybody reads still. The evaluation ends, and the command with it.
#[test]
fn an_evaluation_whose_client_is_gone_ends() {
    let Some(project) = shapes("client-gone") else {
        return;
    };
    let mut command = manytalk();
    command.arg("mcp").args(project_args(&project));
    let mut child = spawned(
        command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped()),
    );
    let mut stdin = child.stdin.take().unwrap();
    let mut stdout = BufReader::new(child.stdout.take().unwrap());
    let mut ask = |id: u32, message: &str| {
        writeln!(stdin, "{message}").unwrap();
        let mut line = String::new();
        while !is_response_to(&line, id) {
            line.clear();
            assert!(
                stdout.read_line(&mut line).unwrap() > 0,
                "no answer to {id}"
            );
        }
        line
    };
    ask(0, INITIALIZE);
    let opened = ask(1, &call(1, "open_workspace", "{}"));
    let workspace = json_string(&opened, "workspace").expect("a handle");
    writeln!(stdin, "{}", long_evaluation(2, &workspace, ENDLESS)).unwrap();
    drop(stdin);
    drop(stdout);
    let deadline = Instant::now() + Duration::from_secs(60);
    while child.try_wait().unwrap().is_none() {
        if Instant::now() >= deadline {
            child.kill().unwrap();
            panic!("the command runs on though its client is gone");
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let mut errors = String::new();
    child
        .stderr
        .take()
        .unwrap()
        .read_to_string(&mut errors)
        .unwrap();
    assert!(
        errors.contains("nobody reads the answers any more"),
        "{errors}"
    );
}

/// The image ends at once when its supervisor is killed, whatever it does at that moment: the project's
/// lock is the supervisor's and is free then, and an image that went on would write beside the next start.
/// Before the end of the input and after it, when the supervisor has already told the end; while a save, an
/// evaluation takes ten minutes; and in the stop, which would end by itself. That the image has ended shows in its standard error, the
/// supervisor's, which ends with the last process that holds it.
#[test]
fn an_image_whose_supervisor_is_killed_ends_at_once() {
    // Less than a stop may take in a debug build (15 s).
    const AT_ONCE: Duration = Duration::from_secs(10);
    let save = |workspace: &str| queued_saves(workspace, 1);
    let evaluation = |workspace: &str| {
        let arguments = format!(
            r#"{{"workspace":"{workspace}","source":"SystemClock sleepMillis: 600000","timeoutSeconds":600}}"#
        );
        format!("{}\n", call(100, "evaluate", &arguments))
    };
    let nothing = |_: &str| String::new();
    let long_save = "McpWork delay: #computes millis: 600000";
    // It waits at its error, for which the end of the input doesn't wait, and the stop ends it: its cleanup
    // holds the stop up for the grace that a workspace has (`McpEndpoint class >> closeGraceMillis`).
    let in_the_stop = |workspace: &str| {
        let source = "[ Error signal: 'asks' ] ensure: [ Transcript show: 'the stop began'; cr. SystemClock sleepMillis: 600000 ]";
        let arguments =
            format!(r#"{{"workspace":"{workspace}","source":"{source}","waitAtError":true}}"#);
        format!("{}\n", call(100, "evaluate", &arguments))
    };
    type Lines<'a> = &'a (dyn Fn(&str) -> String + Sync);
    let moments: [(&str, &str, Lines, bool); 6] = [
        ("idle", "1", &nothing, false),
        ("in-a-save", long_save, &save, false),
        ("in-a-save-after-the-end", long_save, &save, true),
        ("in-an-evaluation", "1", &evaluation, false),
        ("in-an-evaluation-after-the-end", "1", &evaluation, true),
        ("in-its-stop", "1", &in_the_stop, true),
    ];
    std::thread::scope(|scope| {
        for (name, before, lines, closes) in moments {
            scope.spawn(move || {
                let Some(project) = shapes(&format!("orphan-{name}")) else {
                    return;
                };
                let mut mcp = Mcp::start(&project_args(&project));
                mcp.initialize();
                let opened = mcp.ask(1, &call(1, "open_workspace", "{}"));
                let workspace = json_string(&opened, "workspace").expect("a handle");
                let arguments = format!(r#"{{"workspace":"{workspace}","source":"{before}. 1"}}"#);
                let prepared = mcp.ask(2, &call(2, "evaluate", &arguments));
                assert!(prepared.contains("\"isError\":false"), "{name}: {prepared}");
                let stdin = mcp.stdin.as_mut().expect("standard input is open");
                stdin.write_all(lines(&workspace).as_bytes()).unwrap();
                stdin.flush().unwrap();
                if closes {
                    mcp.close();
                }
                if name == "in-its-stop" {
                    mcp.stderr_until("the stop began");
                } else {
                    // The supervisor has read what there is by now, and told the image of the end.
                    std::thread::sleep(Duration::from_secs(2));
                }
                let image = mcp.child_pid(1);
                let errors = Arc::clone(&mcp.stderr);
                mcp.child.kill().unwrap();
                mcp.child.wait().unwrap();
                let killed = Instant::now();
                let deadline = killed + AT_ONCE;
                // The collector's share of the text goes with the end of standard error.
                while Arc::strong_count(&errors) > 2 {
                    if Instant::now() >= deadline {
                        kill(image);
                        panic!(
                            "{name}: the image outlived its supervisor:\n{}",
                            errors.lock().unwrap()
                        );
                    }
                    std::thread::sleep(Duration::from_millis(1));
                }
                println!("{name}: ended {} ms later", killed.elapsed().as_millis());
            });
        }
    });
}

/// Evaluations that a script pipes in before it closes the input are answered, each within its own
/// limit, also those that wait for one before them: here one that takes longer than the stop may (5 s),
/// one that never ends, and one behind them. Then the image stops cleanly.
#[test]
fn evaluations_before_the_end_of_the_input_are_answered() {
    let Some(project) = shapes("piped-evaluations") else {
        return;
    };
    let mut mcp = Mcp::start(&project_args(&project));
    mcp.initialize();
    let opened = mcp.ask(1, &call(1, "open_workspace", "{}"));
    let workspace = json_string(&opened, "workspace").expect("a handle");
    let evaluation = |id: u32, source: &str, limit: u32| {
        let arguments = format!(
            r#"{{"workspace":"{workspace}","source":"{source}","timeoutSeconds":{limit}}}"#
        );
        format!("{}\n", call(id, "evaluate", &arguments))
    };
    let batch = [
        evaluation(10, "SystemClock sleepMillis: 7000. 6 * 7", 120),
        evaluation(11, "[ true ] whileTrue: [ SystemClock sleepMillis: 5 ]", 2),
        evaluation(12, "40 + 3", 120),
    ]
    .concat();
    let stdin = mcp.stdin.as_mut().expect("standard input is open");
    stdin.write_all(batch.as_bytes()).unwrap();
    stdin.flush().unwrap();
    mcp.close();
    let (status, lines, errors) = mcp.exit_within(PATIENCE);
    for (id, expected) in [
        (10, "\"printString\":\"42\""),
        (11, "\"tag\":\"timeout\""),
        (12, "\"printString\":\"43\""),
    ] {
        let answer = lines.iter().find(|line| is_response_to(line, id));
        assert!(
            answer.is_some_and(|answer| answer.contains(expected)),
            "evaluation {id} was answered {answer:?}; standard error:\n{errors}"
        );
    }
    assert!(status.success(), "{status:?}\n{errors}");
}

/// A call that stands still is ended though, or the image would hold the project for ever: after the
/// end of the input nobody asks it by a ping. What the stop cuts off is no silent loss: each call is
/// answered as not completed, under its id, and standard error names them.
#[test]
fn a_call_that_stands_still_at_the_end_of_the_input_is_ended_and_named() {
    let count = 12;
    let Some((status, lines, errors)) =
        saves_at_the_end("stands-at-the-end", "still=2,stop=5", "stands", 0, count)
    else {
        return;
    };
    for id in 100..100 + count {
        let answers: Vec<&String> = lines
            .iter()
            .filter(|line| is_response_to(line, id))
            .collect();
        assert!(
            matches!(answers[..], [answer] if answer.contains("\"isError\":true")
                && answer.contains("\"tag\":\"stopped\"")),
            "save {id}: {answers:?}\n{errors}"
        );
    }
    assert!(!status.success(), "{status:?}\n{errors}");
    assert!(
        errors.contains("12 requests were without an answer when the image stopped")
            && errors.contains("tools/call save_method (id 100)")
            && errors.contains("and 2 more"),
        "{errors}"
    );
}

/// The same beside an evaluation that was given up at its limit and runs on for ever in a cleanup: that
/// is no sign that the call which stands still moves.
#[test]
fn a_call_that_stands_still_beside_an_evaluation_without_an_end_is_ended() {
    let Some(project) = shapes("stands-beside") else {
        return;
    };
    let mut command = manytalk();
    command.env("MANYTALK_SUPERVISOR_LIMITS", "still=2,stop=5");
    let mut mcp = Mcp::spawn_with(command, &project_args(&project));
    mcp.initialize();
    let opened = mcp.ask(1, &call(1, "open_workspace", "{}"));
    let other = json_string(&opened, "workspace").expect("a handle");
    let opened = mcp.ask(2, &call(2, "open_workspace", "{}"));
    let workspace = json_string(&opened, "workspace").expect("a handle");
    let given_up = mcp.ask(
        3,
        &call(
            3,
            "evaluate",
            &format!(
                r#"{{"workspace":"{other}","source":"[ 1 ] ensure: [ [ true ] whileTrue ]","timeoutSeconds":1}}"#
            ),
        ),
    );
    assert!(given_up.contains("\"tag\":\"timeout\""), "{given_up}");
    let delayed = mcp.ask(
        4,
        &call(4, "evaluate", &delay_evaluation(&workspace, "stands", 0)),
    );
    assert!(delayed.contains("\"isError\":false"), "{delayed}");
    let stdin = mcp.stdin.as_mut().expect("standard input is open");
    stdin
        .write_all(queued_saves(&workspace, 2).as_bytes())
        .unwrap();
    stdin.flush().unwrap();
    mcp.close();
    let (_, lines, errors) = mcp.exit_within(PATIENCE);
    for id in [100, 101] {
        let answer = lines.iter().find(|line| is_response_to(line, id));
        assert!(
            answer.is_some_and(|answer| answer.contains("\"tag\":\"stopped\"")),
            "save {id} was answered {answer:?}; standard error:\n{errors}"
        );
    }
}

/// Slice WS-K63's third review: a signal after the end of the input bounds only the time without
/// progress, so that a child working through its queue finishes — MCP's shutdown over stdio closes
/// the server's input and sends `SIGTERM` only later. The saves are queued (the second half with
/// a fraction in their `_meta`) and the input closed; once the first is answered, `SIGTERM`
/// to the command: it says so, every save is answered without error, the command exits 0, and the
/// next start recovers nothing and finds every method in the sources. The limit `progress` is its
/// default (15 s in a debug build): each save answers within it, while the queue takes longer, so
/// a count that no answer restarted would stop the child in the middle of the queue. Thirty saves
/// were enough until saves took half a second on the release machine, alone and under
/// `scripts/check.sh`'s load alike (batch AR, 2026-12-08), sixty until the debug build took
/// `opt-level` 1 (D187), where a save takes a fifth of that: each time the queue left at the
/// signal fell short of the limit and its quarter, and the test's own precondition failed. Since
/// slice WS-K84 the queue is sized from the fastest of the saves timed first ([`save_time`]),
/// sixty saves at least, and spread over the example's four classes and as many more as keep each
/// at twenty ([`queue_classes`]), each method found in its class's sources. A load that falls
/// between the probes and the queue can still leave the queue short (all 16 probes slow at once,
/// as when every lane of `scripts/check.sh` starts): an attempt whose precondition fails is not
/// judged, the child let finish, and a second attempt in a fresh copy is sized from the rate the
/// first ran at up to the signal ([`signal_attempt`]); the test fails if that one is short too,
/// "the machine's speed changed twice". `MT_SIGNAL_PROBE_MS`, a knob of this test alone, sizes
/// the first attempt from that time a save instead of the probes: `MT_SIGNAL_PROBE_MS=150`
/// reproduces WS-K85's check, the first attempt short and the second judged.
/// Before, the signal stopped the child at once and the saves it had not taken were lost.
///
/// The signal comes [`SIGNAL_AFTER_CLOSE`] after the close (tripled in a debug build, as the
/// supervisor's limits are) and the first answer (slice WS-J5a), and the test asserts that the
/// saves still queued then take longer than [`PROGRESS`] and a quarter, read at their lower bound
/// from the rate since the first answer, so that a deadline the answers did not restart would stop
/// the child in the middle of the queue and fail the test (WS-J5a's re-review). The parent learns
/// of the end of its input from its reader thread, which under load can fall behind the child's
/// first answer: a signal the parent takes before it read the end is a signal before the end — the
/// child told to stop at once, under the signal's limit (1000 ms in a debug build) —, which the
/// release gate's rehearsal met under `scripts/check.sh`'s load ("the image did not finish its stop
/// within 1000 ms", no "a signal after the end of the input"). MCP's shutdown leaves that time
/// between its close and its signal; the test leaves it too, and still asserts the signal's path.
/// That the supervisor takes such a signal as one before the end is its own behaviour, a known
/// limit of 0.8.0 (the CHANGELOG).
#[cfg(unix)]
#[test]
fn a_signal_after_the_end_of_the_input_lets_a_working_child_finish() {
    let forced = std::env::var("MT_SIGNAL_PROBE_MS")
        .ok()
        .and_then(|ms| ms.parse().ok())
        .map(Duration::from_millis);
    let Some(first) = signal_attempt("signal-after-end", forced) else {
        return;
    };
    let Attempt::Short { per_save, why } = first else {
        return;
    };
    println!(
        "the first attempt's queue was short, its precondition failed and it is not judged ({why}); \
         a second attempt sized from the rate it ran at, {} ms a save",
        per_save.as_millis()
    );
    match signal_attempt("signal-after-end-again", Some(per_save)) {
        Some(Attempt::Judged) => {}
        Some(Attempt::Short { why, .. }) => panic!(
            "the machine's speed changed twice: the second attempt, sized from the first's rate \
             ({} ms a save), was short too: {why}",
            per_save.as_millis()
        ),
        None => unreachable!("the example was there for the first attempt"),
    }
}

/// How an attempt of [`a_signal_after_the_end_of_the_input_lets_a_working_child_finish`] ended.
#[cfg(unix)]
enum Attempt {
    /// Its precondition held and every assertion was judged.
    Judged,
    /// Its queue was short at the signal: the precondition failed, nothing was judged, and the
    /// child was let finish. `per_save` is the rate it ran at, a save's time up to the signal.
    Short { per_save: Duration, why: String },
}

/// One attempt of the signal test in a fresh copy of the example (`name`): the queue sized from
/// `rate` where given — a save's time, both the fastest and the slowest — else from the probes
/// ([`save_time`]); `None` without the example.
#[cfg(unix)]
fn signal_attempt(name: &str, rate: Option<Duration>) -> Option<Attempt> {
    let project = shapes(name)?;
    let lock = project.join("build/mcp.lock");
    let mut mcp = Mcp::start(&project_args(&project));
    mcp.initialize();
    let opened = mcp.ask(1, &call(1, "open_workspace", "{}"));
    let workspace = json_string(&opened, "workspace").expect("a handle");
    let scale = if cfg!(debug_assertions) { 3 } else { 1 };
    let after_close = SIGNAL_AFTER_CLOSE * scale;
    let progress = PROGRESS * scale;
    // The queue, sized from the fastest save timed (slice WS-K84 and its re-review): the signal's
    // delay and the progress limit with its quarter, twice, at that time each; sixty at least, the
    // count before. A save that takes longer leaves more work at the signal; twice holds the
    // precondition while the queue's saves take half the fastest probe's time or more — under
    // `scripts/check.sh`'s load a fifth more fell short once, the probes' mean at 213 ms a save
    // and the queue at 167 ms, and half as much again once more, a mean of 152 against 69 ms
    // (2026-12-11). At most twenty saves a class ([`queue_classes`]) keep the queue's time linear
    // in its count, and at most half of [`PATIENCE`] at the slowest save timed bounds it the other
    // way, where the probes caught a quiet moment of a load that then holds: the two agree while
    // the slowest probe took at most 3.6 times the fastest — beside 16 busy processes 108 ms
    // against 45, its second round taken.
    let probed = match rate {
        Some(time) => SaveTimes {
            fastest: time,
            slowest: time,
            probes: 0,
        },
        None => save_time(&mut mcp, &workspace),
    };
    let needed = (after_close + progress + progress / 4) * 2;
    let quick = needed.as_micros() / probed.fastest.as_micros().max(1);
    let room = (PATIENCE / 2).as_micros() / probed.slowest.as_micros().max(1);
    let count = quick.min(room).max(60) as u32;
    let classes = queue_classes(&mut mcp, &workspace, count);
    let names: Vec<&str> = classes.iter().map(String::as_str).collect();
    let sized = if probed.probes == 0 {
        format!("sized from {} ms a save", probed.fastest.as_millis())
    } else {
        format!(
            "a save took {} to {} ms over {} probes",
            probed.fastest.as_millis(),
            probed.slowest.as_millis(),
            probed.probes
        )
    };
    println!(
        "{name}: {sized}: {count} saves queued over {} classes",
        classes.len()
    );
    let stdin = mcp.stdin.as_mut().expect("standard input is open");
    stdin
        .write_all(queued_saves_in(&workspace, count, &names).as_bytes())
        .unwrap();
    stdin.flush().unwrap();
    mcp.close();
    let closed = Instant::now();
    let first = mcp.response(100);
    let first_at = Instant::now();
    assert!(first.contains("\"isError\":false"), "{first}");
    while closed.elapsed() < after_close {
        std::thread::sleep(Duration::from_millis(20));
    }
    let answered = {
        let lines = mcp.stdout.lock().unwrap();
        (100..100 + count)
            .filter(|&id| lines.iter().any(|line| is_response_to(line, id)))
            .count() as u32
    };
    // The work left at the signal, at its lower bound: since the first answer `answered - 1` more
    // saves ended and at most one is under way, so a save took at least the time since the first
    // answer over `answered`. It must outlast the progress limit by a quarter.
    let per_save = first_at.elapsed() / answered.max(1);
    let left = per_save * (count - answered);
    if left <= progress + progress / 4 {
        let why = format!(
            "the saves queued at the signal must outlast the progress limit ({} ms) by a quarter, \
             else a deadline the answers did not restart could go unseen: {answered} of {count} \
             answered {} ms after the close, at least {} ms a save, at least {} ms left",
            progress.as_millis(),
            closed.elapsed().as_millis(),
            per_save.as_millis(),
            left.as_millis()
        );
        // Not judged: the child finishes its queue and stops, as a signal after the end of the
        // input asks, and nothing of it is asserted.
        signal(mcp.pid(), "TERM");
        let _ = mcp.exit_within(PATIENCE);
        return Some(Attempt::Short { per_save, why });
    }
    let signalled = Instant::now();
    signal(mcp.pid(), "TERM");
    let (status, lines, errors) = mcp.exit_within(PATIENCE);
    println!(
        "SIGTERM {} ms after the close, {answered} of {count} saves answered, at least {} ms left: \
         exit {:?} {} ms later",
        signalled.duration_since(closed).as_millis(),
        left.as_millis(),
        status.code(),
        signalled.elapsed().as_millis()
    );
    assert!(
        errors.contains("a signal after the end of the input"),
        "{errors}"
    );
    assert!(!errors.contains("no progress"), "{errors}");
    for id in 100..100 + count {
        let answer = lines
            .iter()
            .find(|line| is_response_to(line, id))
            .unwrap_or_else(|| panic!("save {id} was not answered; standard error:\n{errors}"));
        assert!(answer.contains("\"isError\":false"), "{answer}");
    }
    assert!(status.success(), "{status:?}\n{errors}");
    assert_eq!(
        std::fs::read_to_string(&lock).unwrap(),
        "",
        "the lock is released"
    );
    let mut next = Mcp::start(&project_args(&project));
    next.initialize();
    let info = next.ask(1, &call(1, "image_info", "{}"));
    assert!(info.contains("\"readOnly\":null"), "{info}");
    next.close();
    let (status, _, errors) = next.exit_within(Duration::from_secs(60));
    assert!(status.success(), "{status:?}\n{errors}");
    assert!(
        !errors.contains("recovered to unit"),
        "a clean stop: {errors}"
    );
    let sources: Vec<String> = classes
        .iter()
        .map(|class| {
            std::fs::read_to_string(project.join(format!("src/Shapes/{class}.class.st"))).unwrap()
        })
        .collect();
    for n in 0..count {
        let class = n as usize % classes.len();
        assert!(
            sources[class].contains(&format!("k63queued{n}")),
            "k63queued{n} is in {}'s sources",
            classes[class]
        );
    }
    Some(Attempt::Judged)
}

/// Slice WS-K63's third review: a child that makes no progress after a signal past the end of the
/// input is stopped within the signal's limit. The child never begins its stop and takes no stop
/// line (the debug build's `MANYTALK_SUPERVISED_IGNORES_STOP=1`), `stop` is a minute so that the
/// idle bound stays out of it, `progress` 2 s, and `SIGTERM` comes once the child says that it
/// ignores the stop line, which the parent sends when it takes the end: no answer, host work or
/// collection follows, so the parent tells the child the signal's stop once `progress` passed and
/// kills it at the signal's limit after that; the command exits 1 within seconds, its lock
/// released. The bound is wide, 40 s, for a loaded machine (the fourth review saw 11.1 s once
/// under load); before the slice the command never exited. A release build reads no knob: there
/// the test is skipped.
#[cfg(unix)]
#[test]
fn a_signal_after_the_end_of_the_input_ends_a_stuck_child_within_its_limit() {
    if !cfg!(debug_assertions) {
        println!("skipped: MANYTALK_SUPERVISED_IGNORES_STOP is a debug build's");
        return;
    }
    let Some(project) = shapes("signal-stuck") else {
        return;
    };
    let lock = project.join("build/mcp.lock");
    let mut command = manytalk();
    command
        .env("MANYTALK_SUPERVISOR_LIMITS", "stop=60,progress=2")
        .env("MANYTALK_SUPERVISED_IGNORES_STOP", "1");
    let mut mcp = Mcp::spawn_with(command, &project_args(&project));
    mcp.initialize();
    let info = mcp.ask(1, &call(1, "image_info", "{}"));
    assert!(info.contains("\"isError\":false"), "{info}");
    let child = mcp.child_pid(1);
    mcp.close();
    // The signal must come after the parent took the end of the input. The parent then sends the
    // child its stop line, and the child says that it ignores it.
    mcp.stderr_until("the stop line is ignored");
    let signalled = Instant::now();
    signal(mcp.pid(), "TERM");
    let (status, _, errors) = mcp.exit_within(Duration::from_secs(60));
    let took = signalled.elapsed();
    println!(
        "SIGTERM to a stuck child: exit {:?} {} ms later",
        status.code(),
        took.as_millis()
    );
    assert!(
        errors.contains("a signal after the end of the input"),
        "{errors}"
    );
    assert!(
        errors.contains("no progress for") && errors.contains("after the signal"),
        "{errors}"
    );
    assert_eq!(status.code(), Some(1), "{errors}");
    assert!(took < Duration::from_secs(40), "within the limit: {took:?}");
    assert_eq!(
        std::fs::read_to_string(&lock).unwrap(),
        "",
        "the lock is released"
    );
    let alive = status_of(
        Command::new("/bin/kill")
            .args(["-0", &child.to_string()])
            .stderr(Stdio::null()),
    );
    assert!(!alive.success(), "the child {child} is gone");
}

/// J.6: three restarts within ten minutes stop the restarting. The fourth crash's call in flight is
/// answered so, and the command exits 1.
#[test]
fn three_restarts_within_ten_minutes_stop_the_restarting() {
    let Some(image) = kernel("limit") else {
        return;
    };
    let mut mcp = Mcp::start(&["--image".to_string(), image.to_str().unwrap().to_string()]);
    mcp.initialize();
    for n in 1..=3 {
        let pid = mcp.child_pid(n);
        kill(pid);
        mcp.stderr_until(&format!("restarting it (restart {n} of at most 3"));
        // The new child serves before the next kill.
        let id = 10 + n as u32;
        let info = mcp.ask(id, &call(id, "image_info", "{}"));
        assert!(info.contains("\"isError\":false"), "{info}");
    }
    let opened = mcp.ask(20, &call(20, "open_workspace", "{}"));
    let handle = json_string(&opened, "workspace").expect("a handle");
    mcp.send(&call(
        21,
        "evaluate",
        &format!(r#"{{"workspace":"{handle}","source":"[ true ] whileTrue"}}"#),
    ));
    let info = mcp.ask(22, &call(22, "image_info", "{}"));
    assert!(info.contains("\"isError\":false"), "{info}");
    kill(mcp.child_pid(4));
    let answer = mcp.response(21);
    assert!(
        answer.contains("\"tag\":\"restarted\"") && answer.contains("was not restarted"),
        "{answer}"
    );
    let (status, _, errors) = mcp.exit_within(Duration::from_secs(60));
    assert_eq!(status.code(), Some(1), "{errors}");
    assert!(errors.contains("the restarting stops"), "{errors}");
}

/// J.5, J.6, J.7: with a file that no build takes no image starts, and whoever could end one says which file it
/// is, its line and the reason (the build's reader: K.8). A start; a save of its class; `checkpoint`, and with
/// `accept`; `rewind_image`, which leaves the image as it is, and with `force` puts the file back; and a crash,
/// after which each restart fails. Before, a rewind ended the image, and the client heard of a crash alone.
#[test]
fn a_file_that_no_build_takes_is_named_wherever_an_image_would_start() {
    let Some(project) = shapes("no-build") else {
        return;
    };
    let square = project.join("src/Shapes/Square.class.st");
    let whole = std::fs::read_to_string(&square).unwrap();
    let broken = format!("{whole}\n\"and so on");
    let words = format!(
        "Square.class.st:{}:1: unterminated comment",
        broken.lines().count()
    );
    std::fs::write(&square, &broken).unwrap();
    let mut mcp = Mcp::start(&project_args(&project));
    let answer = mcp.ask(0, INITIALIZE);
    assert!(
        answer.contains("The image did not start") && answer.contains(&words),
        "{answer}"
    );
    let (status, _, errors) = mcp.exit_within(Duration::from_secs(60));
    assert_eq!(status.code(), Some(1), "{errors}");

    std::fs::write(&square, &whole).unwrap();
    let mut mcp = Mcp::start(&project_args(&project));
    mcp.initialize();
    let opened = mcp.ask(1, &call(1, "open_workspace", "{}"));
    let handle = json_string(&opened, "workspace").expect("a handle");
    std::fs::write(&square, &broken).unwrap();
    let save = format!(
        r#"{{"workspace":"{handle}","class":"Square","side":"instance","source":"later ^ 1","category":"probes","base":"absent"}}"#
    );
    let mut told = vec![mcp.ask(2, &call(2, "save_method", &save))];
    told.push(mcp.ask(3, &call(3, "rewind_image", "{}")));
    told.push(mcp.ask(4, &call(4, "checkpoint", r#"{"accept":true}"#)));
    for answer in &told {
        assert!(answer.contains("\"isError\":true"), "{answer}");
        assert!(answer.contains(&words), "{answer}");
        assert!(!answer.contains("rebuilds the image"), "{answer}");
    }
    mcp.ask(5, &call(5, "checkpoint", r#"{"label":"mine"}"#));
    let info = mcp.ask(6, &call(6, "image_info", "{}"));
    assert!(
        info.contains("was not closed: no build takes") && info.contains(&words),
        "{info}"
    );
    // The image is the one that was there, and its workspace.
    let value = mcp.ask(
        7,
        &call(
            7,
            "evaluate",
            &format!(r#"{{"workspace":"{handle}","source":"3 + 4"}}"#),
        ),
    );
    assert!(value.contains("\"isError\":false"), "{value}");

    let rewound = mcp.ask(8, &call(8, "rewind_image", r#"{"force":true}"#));
    assert!(rewound.contains("\"isError\":false"), "{rewound}");
    assert!(rewound.contains("Shapes/Square.class.st"), "{rewound}");
    assert_eq!(std::fs::read_to_string(&square).unwrap(), whole);

    std::fs::write(&square, &broken).unwrap();
    kill(mcp.child_pid(1));
    let answer = mcp.ask(9, &call(9, "image_info", "{}"));
    assert!(
        answer.contains("was not restarted") && answer.contains(&words),
        "{answer}"
    );
    let (status, _, errors) = mcp.exit_within(Duration::from_secs(60));
    assert_eq!(status.code(), Some(1), "{errors}");
}

/// The same under `manytalk serve --mcp`, where a rewind is a start by hand: the refusal says that none would come,
/// and a call that was under way at a crash is answered with the error of the starts that failed.
#[test]
fn a_server_names_the_file_that_no_build_takes() {
    let Some(project) = shapes("no-build-serve") else {
        return;
    };
    let served = Served::start(&project, None);
    let (_, opened) = served.call(1, "open_workspace", "{}");
    let handle = json_string(&opened, "workspace").expect("a handle");
    let square = project.join("src/Shapes/Square.class.st");
    let broken = format!("{}\n\"and so on", std::fs::read_to_string(&square).unwrap());
    std::fs::write(&square, &broken).unwrap();
    let words = format!(
        "Square.class.st:{}:1: unterminated comment",
        broken.lines().count()
    );
    let (_, answer) = served.call(2, "rewind_image", "{}");
    assert!(
        answer.contains("no server starts") && answer.contains(&words),
        "{answer}"
    );
    let answer = std::thread::scope(|scope| {
        let call = scope.spawn(|| {
            served.call(
                3,
                "evaluate",
                &format!(
                    r#"{{"workspace":"{handle}","source":"SystemClock sleepMillis: 60000","timeoutSeconds":90}}"#
                ),
            )
        });
        let deadline = Instant::now() + PATIENCE;
        // The image says that it evaluates.
        while !served
            .call(4, "image_info", "{}")
            .1
            .contains(r#""evaluating":true"#)
        {
            assert!(Instant::now() < deadline, "{}", served.errors());
            std::thread::sleep(Duration::from_millis(20));
        }
        kill(served.child_pid(1));
        call.join().unwrap().1
    });
    assert!(
        answer.contains("was not restarted") && answer.contains(&words),
        "{answer}"
    );
}

/// The lines a stub opener (`MANYTALK_OPEN_STUB`) recorded in `stub`: the URLs `--open` would
/// have launched the browser on.
fn opened(stub: &Path) -> Vec<String> {
    std::fs::read_to_string(stub)
        .map(|text| text.lines().map(str::to_string).collect())
        .unwrap_or_default()
}

/// Waits until `stub` holds `count` lines.
fn opened_until(stub: &Path, count: usize) -> Vec<String> {
    let deadline = Instant::now() + PATIENCE;
    loop {
        let lines = opened(stub);
        if lines.len() >= count {
            return lines;
        }
        assert!(
            Instant::now() < deadline,
            "{} opened {lines:?}",
            stub.display()
        );
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Slice WS-CC3: `manytalk mcp --browser on` (the plugin's `browser` option: `--web-port 0
/// --open`, no token file) opens the browser once — a stub opener, never a browser — on the
/// browser tools' URL, which serves the page; neither the image a `rewind_image` restarts nor the
/// child restarted after a crash opens it again. Since slice WS-MC5 (0.7.0's walkthrough, D160)
/// both serve the page on the same port under the same token, so that the tab opened first
/// reconnects to them by itself, and standard error says so each time. No token file is written,
/// and the token reaches no line of standard error. Ignored in a release build: the stub is a
/// debug build's (its review's m2), and without it the test would open a real browser.
#[test]
#[cfg_attr(
    not(debug_assertions),
    ignore = "MANYTALK_OPEN_STUB is read by a debug build alone; a release build would open a real browser"
)]
fn the_browser_opens_once_and_its_page_outlives_a_rewind_and_a_restart() {
    let Some(project) = shapes("open") else {
        return;
    };
    let stub = project.parent().unwrap().join("opened");
    let mut command = manytalk();
    command.env("MANYTALK_OPEN_STUB", &stub);
    let mut args = project_args(&project);
    args.extend(["--browser".to_string(), "on".to_string()]);
    let mut mcp = Mcp::spawn_with(command, &args);
    mcp.initialize();
    let lines = opened_until(&stub, 1);
    let rest = lines[0]
        .strip_prefix("http://127.0.0.1:")
        .unwrap_or_else(|| panic!("{lines:?}"));
    let (port, token) = rest.split_once("/?token=").expect("the page's URL");
    let port: u16 = port.parse().unwrap();
    assert!(
        token.len() == 32 && token.bytes().all(|b| b.is_ascii_hexdigit()),
        "{token}"
    );
    let (status, page) = http(port, "GET", &format!("/?token={token}"), &[], "");
    assert_eq!(status, 200, "{page}");
    mcp.stderr_until("the default browser was opened on them");
    // A rewind restarts the image in the same child: a new listener on the same port under the
    // same token, which the page opened first reaches, nothing opened.
    let rewound = mcp.ask(1, &call(1, "rewind_image", "{}"));
    assert!(rewound.contains("recovered to unit"), "{rewound}");
    let again = format!("serve the page on port {port} again, under the same token");
    mcp.stderr_until(&again);
    let info = mcp.ask(2, &call(2, "image_info", "{}"));
    assert!(info.contains("\"isError\":false"), "{info}");
    let (status, page) = http(port, "GET", &format!("/?token={token}"), &[], "");
    assert_eq!(status, 200, "after the rewind: {page}");
    assert_eq!(opened(&stub).len(), 1, "a rewind opened the browser again");
    // A crash restarts the child: the parent hands it the port and the token, nothing opened.
    let first = mcp.child_pid(1);
    kill(first);
    mcp.stderr_until("restarting it (restart 1 of at most 3");
    let info = mcp.ask(3, &call(3, "image_info", "{}"));
    assert!(info.contains("after the image crashed"), "{info}");
    let deadline = Instant::now() + PATIENCE;
    while mcp.stderr_until(&again).matches(&again).count() < 2 {
        assert!(Instant::now() < deadline, "the restarted child's page");
        std::thread::sleep(Duration::from_millis(20));
    }
    let (status, page) = http(port, "GET", &format!("/?token={token}"), &[], "");
    assert_eq!(status, 200, "after the restart: {page}");
    assert_eq!(
        opened(&stub),
        lines,
        "a restarted child opened the browser again"
    );
    mcp.close();
    let (status, _, errors) = mcp.exit_within(Duration::from_secs(60));
    assert!(status.success(), "{status:?}\n{errors}");
    assert!(!errors.contains(token), "the token reached standard error");
    assert_eq!(opened(&stub), lines);
}

/// Slice WS-MC5's review (S2): a rewind whose kept port another process took in the moment
/// between gives way to a free port under a fresh token and opens the browser there; the child
/// tells its parent so after that bind too (`{"page": …}`), so that the child a later crash starts
/// serves the page on that port under that token — where the tab is — and opens nothing, never
/// the first port under the first token, which the fallback takes for learnt. Ignored in a release
/// build, as the test above.
#[test]
#[cfg_attr(
    not(debug_assertions),
    ignore = "MANYTALK_OPEN_STUB is read by a debug build alone; a release build would open a real browser"
)]
fn a_rewind_that_gives_way_to_a_free_port_tells_the_next_child() {
    let Some(project) = shapes("open-moved") else {
        return;
    };
    let stub = project.parent().unwrap().join("opened");
    let mut command = manytalk();
    command.env("MANYTALK_OPEN_STUB", &stub);
    let mut args = project_args(&project);
    args.extend(["--browser".to_string(), "on".to_string()]);
    let mut mcp = Mcp::spawn_with(command, &args);
    mcp.initialize();
    let parts = |url: &str| {
        let rest = url
            .strip_prefix("http://127.0.0.1:")
            .unwrap_or_else(|| panic!("{url}"));
        let (port, token) = rest.split_once("/?token=").expect("the page's URL");
        (port.parse::<u16>().unwrap(), token.to_string())
    };
    let (first_port, first_token) = parts(&opened_until(&stub, 1)[0]);
    // Another process takes the port the moment the rewound image's listener lets it go.
    let grab = std::thread::spawn(move || {
        let deadline = Instant::now() + PATIENCE;
        loop {
            if let Ok(listener) = std::net::TcpListener::bind(("127.0.0.1", first_port)) {
                return Some(listener);
            }
            if Instant::now() >= deadline {
                return None;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
    });
    let rewound = mcp.ask(1, &call(1, "rewind_image", "{}"));
    assert!(rewound.contains("recovered to unit"), "{rewound}");
    let holder = grab.join().unwrap().expect("the port was taken over");
    let lines = opened_until(&stub, 2);
    let (moved_port, moved_token) = parts(&lines[1]);
    assert_ne!(moved_port, first_port);
    assert_ne!(moved_token, first_token, "the token was not fresh");
    mcp.stderr_until("the port before was taken");
    // A crash: the next child serves the page where the tab is now, and opens nothing.
    kill(mcp.child_pid(1));
    mcp.stderr_until("restarting it (restart 1 of at most 3");
    let info = mcp.ask(2, &call(2, "image_info", "{}"));
    assert!(info.contains("after the image crashed"), "{info}");
    mcp.stderr_until(&format!(
        "serve the page on port {moved_port} again, under the same token"
    ));
    let (status, page) = http(
        moved_port,
        "GET",
        &format!("/?token={moved_token}"),
        &[],
        "",
    );
    assert_eq!(status, 200, "the moved page after the restart: {page}");
    assert_eq!(
        opened(&stub),
        lines,
        "the restarted child opened the browser"
    );
    drop(holder);
    mcp.close();
    let (status, _, errors) = mcp.exit_within(Duration::from_secs(60));
    assert!(status.success(), "{status:?}\n{errors}");
    assert!(
        !errors.contains(&first_token) && !errors.contains(&moved_token),
        "a token reached standard error"
    );
}

/// The note a `manytalk mcp --web-port --token-file` image's every bind gives on standard error:
/// the browser tools' URL is in the file again.
const PAGE_IN_FILE: &str = "the browser tools serve this image; their URL, with its token, is in";

/// The port and the token of the page's URL, `http://127.0.0.1:<port>/?token=<hex>`.
fn page_parts(url: &str) -> (u16, String) {
    let rest = url
        .strip_prefix("http://127.0.0.1:")
        .unwrap_or_else(|| panic!("not the page's URL ({} bytes)", url.len()));
    let (port, token) = rest.split_once("/?token=").expect("the page's URL");
    assert!(
        token.len() == 32 && token.bytes().all(|b| b.is_ascii_hexdigit()),
        "the page's token is 32 hex digits"
    );
    (port.parse().unwrap(), token.to_string())
}

/// The URL `--token-file` holds once standard error has given [`PAGE_IN_FILE`] `count` times — the
/// `count`-th image's bind —: the file's one line, read as the page's port and token.
fn page_of_file(mcp: &Mcp, file: &Path, count: usize) -> (u16, String) {
    let deadline = Instant::now() + PATIENCE;
    while mcp.stderr_until(PAGE_IN_FILE).matches(PAGE_IN_FILE).count() < count {
        assert!(
            Instant::now() < deadline,
            "bind {count} never wrote the file"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
    let text = std::fs::read_to_string(file).expect("the token file is there");
    let line = text.strip_suffix('\n').expect("one line");
    assert!(!line.contains('\n'), "one line");
    page_parts(line)
}

/// Slice WS-K53 (WS-MC5's re-check, its nit): the test above without the stub opener, so that it
/// runs in a release build too — `--web-port 0 --token-file <file>`, the browser opened by no one.
/// The page answers on the URL the file holds; after a `rewind_image` and after a crash's restart
/// the file holds the same URL again — the port kept, the page's token the front's — and the page
/// answers there; the clean stop removes the file, and the token reaches no line of standard error.
#[test]
fn the_page_of_the_token_file_outlives_a_rewind_and_a_restart() {
    let Some(project) = shapes("page-file") else {
        return;
    };
    let file = project.parent().unwrap().join("page.url");
    let mut args = project_args(&project);
    args.extend([
        "--web-port".to_string(),
        "0".to_string(),
        "--token-file".to_string(),
        file.to_str().unwrap().to_string(),
    ]);
    let mut mcp = Mcp::start(&args);
    mcp.initialize();
    let (port, token) = page_of_file(&mcp, &file, 1);
    let (status, page) = http(port, "GET", &format!("/?token={token}"), &[], "");
    assert_eq!(status, 200, "{page}");
    // A rewind restarts the image in the same child: the same port under the same token.
    let rewound = mcp.ask(1, &call(1, "rewind_image", "{}"));
    assert!(rewound.contains("recovered to unit"), "{rewound}");
    let info = mcp.ask(2, &call(2, "image_info", "{}"));
    assert!(info.contains("\"isError\":false"), "{info}");
    assert_eq!(page_of_file(&mcp, &file, 2), (port, token.clone()));
    let (status, page) = http(port, "GET", &format!("/?token={token}"), &[], "");
    assert_eq!(status, 200, "after the rewind: {page}");
    // A crash restarts the child: the parent hands it the port and the token.
    kill(mcp.child_pid(1));
    mcp.stderr_until("restarting it (restart 1 of at most 3");
    let info = mcp.ask(3, &call(3, "image_info", "{}"));
    assert!(info.contains("after the image crashed"), "{info}");
    assert_eq!(page_of_file(&mcp, &file, 3), (port, token.clone()));
    let (status, page) = http(port, "GET", &format!("/?token={token}"), &[], "");
    assert_eq!(status, 200, "after the restart: {page}");
    mcp.close();
    let (status, _, errors) = mcp.exit_within(Duration::from_secs(60));
    assert!(status.success(), "{status:?}\n{errors}");
    assert!(!errors.contains(&token), "the token reached standard error");
    assert!(!file.exists(), "the clean stop removes the token file");
}

/// ADR-035 J.7, K.4 item 6: a tab that has changed no code, but has evaluated something, has made objects
/// that go with the image, so `rewind_image` asks. The yes is to what had been evaluated by then. `force` is no
/// answer while a page is open that shows the question, and goes on once there is none. The image after it
/// knows of no evaluation, and nothing is asked.
#[test]
fn a_rewind_asks_where_a_tab_has_only_evaluated() {
    let Some(project) = shapes("page-evaluated") else {
        return;
    };
    let file = project.parent().unwrap().join("page.url");
    let mut args = project_args(&project);
    args.extend([
        "--web-port".to_string(),
        "0".to_string(),
        "--token-file".to_string(),
        file.to_str().unwrap().to_string(),
    ]);
    let mut mcp = Mcp::start(&args);
    mcp.initialize();
    let (port, token) = page_of_file(&mcp, &file, 1);
    let mut page = tab(port, &token);
    tab_send(
        &mut page,
        r#"{"id": 1, "op": "approvals.subscribe", "args": {}}"#,
    );
    assert!(tab_reply(&mut page, 1).contains(r#""approvals":[]"#));
    let evaluate = |page: &mut std::net::TcpStream, id: u32| {
        tab_send(
            page,
            &format!(r#"{{"id": {id}, "op": "eval.evaluate", "args": {{"source": "3 + 4"}}}}"#),
        );
        let reply = tab_reply(page, id);
        assert!(reply.contains(r#""printString":"7""#), "{reply}");
    };
    evaluate(&mut page, 2);
    let pending = mcp.ask(1, &call(1, "rewind_image", "{}"));
    assert!(pending.contains("approvalPending"), "{pending}");
    let first = number_of(&pending, "approval").expect("its number");
    tab_send(
        &mut page,
        r#"{"id": 3, "op": "approvals.list", "args": {}}"#,
    );
    let shown = tab_reply(&mut page, 3);
    assert!(
        shown.contains("Code was run in the browser once, less than a minute ago"),
        "{shown}"
    );
    tab_send(
        &mut page,
        &format!(
            r#"{{"id": 4, "op": "approvals.answer", "args": {{"approval": {first}, "decision": "rewind"}}}}"#
        ),
    );
    let answered = tab_reply(&mut page, 4);
    assert!(answered.contains(r#""decision":"rewind""#), "{answered}");
    // The yes was to one evaluation.
    evaluate(&mut page, 5);
    let pending = mcp.ask(2, &call(2, "rewind_image", "{}"));
    assert!(pending.contains("approvalPending"), "{pending}");
    assert_ne!(number_of(&pending, "approval"), Some(first));
    let forced = mcp.ask(3, &call(3, "rewind_image", r#"{"force":true}"#));
    assert!(forced.contains("approvalPending"), "{forced}");
    // The page is closed: its session goes on, and nobody sees the question.
    drop(page);
    let deadline = Instant::now() + PATIENCE;
    let mut id = 3;
    let rewound = loop {
        id += 1;
        let answer = mcp.ask(id, &call(id, "rewind_image", r#"{"force":true}"#));
        if !answer.contains("approvalPending") || Instant::now() > deadline {
            break answer;
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    assert!(rewound.contains("recovered to unit"), "{rewound}");
    let again = mcp.ask(id + 1, &call(id + 1, "rewind_image", "{}"));
    assert!(again.contains("recovered to unit"), "{again}");
    mcp.close();
    let (status, _, errors) = mcp.exit_within(Duration::from_secs(60));
    assert!(status.success(), "{status:?}\n{errors}");
}

/// ADR-035 J.7, K.4 item 6: people may have put data into an application that the image serves, whoever started
/// it, so `rewind_image` asks while it listens, and names its port. Where the browser tools alone serve it asks
/// nothing, and the image after the rewind serves nothing of the one before.
#[test]
fn a_rewind_asks_where_an_application_serves() {
    let Some(project) = shapes("page-application") else {
        return;
    };
    let file = project.parent().unwrap().join("page.url");
    let mut args = project_args(&project);
    args.extend([
        "--web-port".to_string(),
        "0".to_string(),
        "--token-file".to_string(),
        file.to_str().unwrap().to_string(),
    ]);
    let mut mcp = Mcp::start(&args);
    mcp.initialize();
    let rewound = mcp.ask(1, &call(1, "rewind_image", "{}"));
    assert!(rewound.contains("recovered to unit"), "{rewound}");
    let (port, token) = page_of_file(&mcp, &file, 2);
    let opened = mcp.ask(2, &call(2, "open_workspace", "{}"));
    let workspace = json_string(&opened, "workspace").expect("a handle");
    let serves = format!(
        r#"{{"workspace":"{workspace}","source":"Smalltalk at: #ServesHere put: (NetListener on: 0) port. Smalltalk at: #ServesHere"}}"#
    );
    let served = mcp.ask(3, &call(3, "evaluate", &serves));
    let serving = json_string(&served, "printString").expect("its port");
    let pending = mcp.ask(4, &call(4, "rewind_image", "{}"));
    assert!(pending.contains("approvalPending"), "{pending}");
    let number = number_of(&pending, "approval").expect("its number");
    let mut page = tab(port, &token);
    tab_send(
        &mut page,
        r#"{"id": 1, "op": "approvals.list", "args": {}}"#,
    );
    let shown = tab_reply(&mut page, 1);
    assert!(
        shown.contains(&format!(
            "An application in this image serves on port {serving}. What people have entered there since it \
             began, less than a minute ago, is gone, unless it has been written to a file."
        )),
        "{shown}"
    );
    tab_send(
        &mut page,
        &format!(
            r#"{{"id": 2, "op": "approvals.answer", "args": {{"approval": {number}, "decision": "rewind"}}}}"#
        ),
    );
    let answered = tab_reply(&mut page, 2);
    assert!(answered.contains(r#""decision":"rewind""#), "{answered}");
    let deadline = Instant::now() + PATIENCE;
    let mut id = 4;
    let rewound = loop {
        id += 1;
        let answer = mcp.ask(id, &call(id, "rewind_image", "{}"));
        if !answer.contains("approvalPending") || Instant::now() > deadline {
            break answer;
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    assert!(rewound.contains("recovered to unit"), "{rewound}");
    let again = mcp.ask(id + 1, &call(id + 1, "rewind_image", "{}"));
    assert!(again.contains("recovered to unit"), "{again}");
    mcp.close();
    let (status, _, errors) = mcp.exit_within(Duration::from_secs(60));
    assert!(status.success(), "{status:?}\n{errors}");
}

/// Slice WS-K53 (WS-MC5's re-check, its nit): the second test above without the stub opener, so
/// that it runs in a release build too. Another process takes the kept port the moment the rewound
/// image lets it go: the image gives way to a free port under a fresh token, which the file then
/// holds and the page answers on; after a crash the next child serves that moved page — the file
/// holding its URL again —, never the first port under the first token.
#[test]
fn a_rewind_that_gives_way_writes_the_moved_page_to_the_token_file() {
    let Some(project) = shapes("page-file-moved") else {
        return;
    };
    let file = project.parent().unwrap().join("page.url");
    let mut args = project_args(&project);
    args.extend([
        "--web-port".to_string(),
        "0".to_string(),
        "--token-file".to_string(),
        file.to_str().unwrap().to_string(),
    ]);
    let mut mcp = Mcp::start(&args);
    mcp.initialize();
    let (first_port, first_token) = page_of_file(&mcp, &file, 1);
    let (status, page) = http(
        first_port,
        "GET",
        &format!("/?token={first_token}"),
        &[],
        "",
    );
    assert_eq!(status, 200, "{page}");
    // Another process takes the port the moment the rewound image's listener lets it go.
    let grab = std::thread::spawn(move || {
        let deadline = Instant::now() + PATIENCE;
        loop {
            if let Ok(listener) = std::net::TcpListener::bind(("127.0.0.1", first_port)) {
                return Some(listener);
            }
            if Instant::now() >= deadline {
                return None;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
    });
    let rewound = mcp.ask(1, &call(1, "rewind_image", "{}"));
    assert!(rewound.contains("recovered to unit"), "{rewound}");
    let holder = grab.join().unwrap().expect("the port was taken over");
    let (moved_port, moved_token) = page_of_file(&mcp, &file, 2);
    assert_ne!(moved_port, first_port);
    assert_ne!(moved_token, first_token, "the token was not fresh");
    let (status, page) = http(
        moved_port,
        "GET",
        &format!("/?token={moved_token}"),
        &[],
        "",
    );
    assert_eq!(status, 200, "the moved page: {page}");
    // A crash: the next child serves the page where it moved, under its token.
    kill(mcp.child_pid(1));
    mcp.stderr_until("restarting it (restart 1 of at most 3");
    let info = mcp.ask(2, &call(2, "image_info", "{}"));
    assert!(info.contains("after the image crashed"), "{info}");
    assert_eq!(
        page_of_file(&mcp, &file, 3),
        (moved_port, moved_token.clone())
    );
    let (status, page) = http(
        moved_port,
        "GET",
        &format!("/?token={moved_token}"),
        &[],
        "",
    );
    assert_eq!(status, 200, "the moved page after the restart: {page}");
    drop(holder);
    mcp.close();
    let (status, _, errors) = mcp.exit_within(Duration::from_secs(60));
    assert!(status.success(), "{status:?}\n{errors}");
    assert!(
        !errors.contains(&first_token) && !errors.contains(&moved_token),
        "a token reached standard error"
    );
    assert!(!file.exists(), "the clean stop removes the token file");
}

/// The journal's lines of `project`'s session.
fn journal_text(project: &Path) -> String {
    std::fs::read_to_string(project.join("build/journal/journal.jsonl")).unwrap_or_default()
}

/// WS-CC2's crash edge: after a crash, a stop that no reply carried the recovery's offer through
/// keeps the session — a start by hand with no client, `< /dev/null`, recovers and stops and the
/// offer survives —, and the first reply that carries it ends that: the next stop ends the session.
#[test]
fn a_recoverys_offer_survives_until_a_reply_carries_it() {
    let Some(project) = shapes("offer") else {
        return;
    };
    let args = project_args(&project);
    // A session with an evaluation after the start unit, then a crash: the restart recovers to
    // unit 0 and offers the evaluation; the client then leaves without a call.
    let mut mcp = Mcp::start(&args);
    mcp.initialize();
    let opened = mcp.ask(1, &call(1, "open_workspace", "{}"));
    let handle = json_string(&opened, "workspace").expect("a handle");
    let done = mcp.ask(
        2,
        &call(
            2,
            "evaluate",
            &format!(r#"{{"workspace":"{handle}","source":"6 * 7 \"the offered one\""}}"#),
        ),
    );
    assert!(done.contains("42"), "{done}");
    kill(mcp.child_pid(1));
    mcp.stderr_until("restarting it (restart 1");
    mcp.child_pid(2);
    // Ready when the new child answers a ping (no tool call: no reply carries the report).
    let pong = mcp.ask(3, r#"{"jsonrpc":"2.0","id":3,"method":"ping"}"#);
    assert!(pong.contains("\"result\""), "{pong}");
    mcp.close();
    let (status, _, errors) = mcp.exit_within(Duration::from_secs(60));
    assert!(status.success(), "{status:?}\n{errors}");
    assert!(
        !journal_text(&project).contains("\"kind\":\"stop\""),
        "the session is kept"
    );
    // A start by hand with no client (WS-CC2's case): it recovers, stops, and keeps the offer.
    let by_hand = output_of(manytalk().arg("mcp").args(&args));
    assert!(
        by_hand.status.success(),
        "{}",
        String::from_utf8_lossy(&by_hand.stderr)
    );
    assert!(
        !journal_text(&project).contains("\"kind\":\"stop\""),
        "still no stop: {}",
        journal_text(&project)
    );
    // The next session's first reply carries the offer; its stop then ends the session.
    let mut mcp = Mcp::start(&args);
    mcp.initialize();
    let info = mcp.ask(1, &call(1, "image_info", "{}"));
    assert!(
        info.contains("the offered one") && info.contains("\"recovery\""),
        "{info}"
    );
    mcp.close();
    let (status, _, errors) = mcp.exit_within(Duration::from_secs(60));
    assert!(status.success(), "{status:?}\n{errors}");
    assert!(
        journal_text(&project).contains("\"kind\":\"stop\""),
        "the session ended: {}",
        journal_text(&project)
    );
}

/// The modern request's `_meta` (2026-07-28).
const MODERN_META: &str = r#""_meta":{"io.modelcontextprotocol/protocolVersion":"2026-07-28","io.modelcontextprotocol/clientCapabilities":{}}"#;

/// One HTTP exchange over a fresh connection to `port`: the status and the body.
fn http(
    port: u16,
    method: &str,
    target: &str,
    headers: &[(&str, String)],
    body: &str,
) -> (u16, String) {
    use std::net::{Ipv4Addr, TcpStream};
    let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
    stream.set_read_timeout(Some(PATIENCE)).unwrap();
    let mut request = format!("{method} {target} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n");
    for (name, value) in headers {
        request.push_str(&format!("{name}: {value}\r\n"));
    }
    request.push_str(&format!("Content-Length: {}\r\n\r\n{body}", body.len()));
    stream.write_all(request.as_bytes()).unwrap();
    let mut response = Vec::new();
    let _ = stream.read_to_end(&mut response);
    let text = String::from_utf8_lossy(&response).into_owned();
    let (head, body) = text.split_once("\r\n\r\n").unwrap_or((text.as_str(), ""));
    let status = head
        .split(' ')
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    (status, body.to_string())
}

/// A modern `tools/call` of `tool` with `arguments` over `/mcp` with the MCP `token`.
fn modern_call(port: u16, token: &str, id: u32, tool: &str, arguments: &str) -> (u16, String) {
    let body = format!(
        r#"{{"jsonrpc":"2.0","id":{id},"method":"tools/call","params":{{"name":"{tool}","arguments":{arguments},{MODERN_META}}}}}"#
    );
    http(
        port,
        "POST",
        "/mcp",
        &[
            ("Authorization", format!("Bearer {token}")),
            ("Content-Type", "application/json".to_string()),
            ("Accept", "application/json, text/event-stream".to_string()),
            ("MCP-Protocol-Version", "2026-07-28".to_string()),
            ("Mcp-Method", "tools/call".to_string()),
            ("Mcp-Name", tool.to_string()),
        ],
        &body,
    )
}

/// J5 (b): `serve --project --mcp` supervised. The child killed while an evaluation's `POST` is in
/// flight: the `POST` is answered by the parent with the restart, and the next requests reach the
/// new image on the same port with the same MCP token and the same page token — the files
/// unchanged, the lock the parent's —; a `stop` line then stops it cleanly, the files removed.
/// With `--open` (a stub opener, slice WS-CC3) the browser opens once, on the page's URL, and not
/// again for the restarted child, which serves the same URL — in a debug build alone, whose
/// binary reads the stub: a release build runs the rest without `--open`, which would open a real
/// browser.
#[test]
fn serve_project_mcp_keeps_its_port_and_both_tokens_across_a_restart() {
    let Some(project) = shapes("serve") else {
        return;
    };
    let files = project.parent().unwrap().join("tokens");
    let mcp_file = files.join("mcp.token");
    let page_file = files.join("page.url");
    let stub = project.parent().unwrap().join("opened");
    let mut args = vec!["serve".to_string(), "--port".to_string(), "0".to_string()];
    args.extend(project_args(&project));
    args.extend(
        [
            "--mcp",
            "--mcp-token-file",
            mcp_file.to_str().unwrap(),
            "--token-file",
            page_file.to_str().unwrap(),
        ]
        .map(str::to_string),
    );
    let stubbed = cfg!(debug_assertions);
    if stubbed {
        args.push("--open".to_string());
    } else {
        println!("--open left out: a release build reads no MANYTALK_OPEN_STUB");
    }
    let mut child = spawned(
        manytalk()
            .env("MANYTALK_OPEN_STUB", &stub)
            .args(&args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped()),
    );
    let mut stdin = child.stdin.take().unwrap();
    let mut stdout = BufReader::new(child.stdout.take().unwrap());
    let stderr = Arc::new(Mutex::new(String::new()));
    {
        let stderr = Arc::clone(&stderr);
        let mut pipe = child.stderr.take().unwrap();
        std::thread::spawn(move || {
            let mut buffer = [0u8; 4096];
            while let Ok(n) = pipe.read(&mut buffer) {
                if n == 0 {
                    break;
                }
                stderr
                    .lock()
                    .unwrap()
                    .push_str(&String::from_utf8_lossy(&buffer[..n]));
            }
        });
    }
    let mut line = String::new();
    stdout.read_line(&mut line).unwrap();
    let rest = line
        .trim_end()
        .strip_prefix("serving http://127.0.0.1:")
        .unwrap_or_else(|| panic!("{line:?}\n{}", stderr.lock().unwrap()));
    let (port, page) = rest.split_once("/?token=").unwrap();
    let port: u16 = port.parse().unwrap();
    let page = page.to_string();
    let token = std::fs::read_to_string(&mcp_file)
        .unwrap()
        .trim()
        .to_string();
    let page_url = std::fs::read_to_string(&page_file).unwrap();
    let child_pid = |n: usize| {
        let marker = "the image runs in process ";
        let deadline = Instant::now() + PATIENCE;
        loop {
            let errors = stderr.lock().unwrap().clone();
            if let Some(pid) = errors.match_indices(marker).nth(n - 1).and_then(|(at, _)| {
                errors[at + marker.len()..]
                    .split(|c: char| !c.is_ascii_digit())
                    .next()
                    .and_then(|d| d.parse::<u32>().ok())
            }) {
                return pid;
            }
            assert!(Instant::now() < deadline, "no child {n}:\n{errors}");
            std::thread::sleep(Duration::from_millis(20));
        }
    };
    let (status, opened) = modern_call(port, &token, 1, "open_workspace", "{}");
    assert_eq!(status, 200, "{opened}");
    let handle = json_string(&opened, "workspace").expect("a handle");
    // An evaluation in flight on its own connection.
    let pending = {
        let (token, handle) = (token.clone(), handle.clone());
        std::thread::spawn(move || {
            modern_call(
                port,
                &token,
                2,
                "evaluate",
                &format!(
                    r#"{{"workspace":"{handle}","source":"[ true ] whileTrue","timeoutSeconds":200}}"#
                ),
            )
        })
    };
    // Served meanwhile: the evaluation is in flight at the child.
    let (status, info) = modern_call(port, &token, 3, "image_info", "{}");
    assert_eq!(status, 200, "{info}");
    let first = child_pid(1);
    kill(first);
    let (status, answer) = pending.join().unwrap();
    assert_eq!(status, 200, "{answer}");
    assert!(
        answer.contains("\"isError\":true")
            && answer.contains("\"tag\":\"restarted\"")
            && answer.contains("recovered to unit 0")
            && answer.contains("\"resultType\":\"complete\""),
        "{answer}"
    );
    assert_ne!(child_pid(2), first);
    // The same port, the same MCP token: the new image answers, and names the restart.
    let (status, info) = modern_call(port, &token, 4, "image_info", "{}");
    assert_eq!(status, 200, "{info}");
    assert!(
        info.contains("\"isError\":false") && info.contains("after the image crashed"),
        "{info}"
    );
    let (status, old) = modern_call(
        port,
        &token,
        5,
        "evaluate",
        &format!(r#"{{"workspace":"{handle}","source":"3 + 4"}}"#),
    );
    assert_eq!(status, 200, "{old}");
    assert!(old.contains("the image restarted"), "{old}");
    // The same page token opens the page; the files are as they were.
    let (status, _) = http(port, "GET", &format!("/?token={page}"), &[], "");
    assert_eq!(status, 200);
    assert_eq!(std::fs::read_to_string(&mcp_file).unwrap().trim(), token);
    assert_eq!(std::fs::read_to_string(&page_file).unwrap(), page_url);
    if stubbed {
        assert_eq!(
            opened_until(&stub, 1),
            [page_url.trim_end().to_string()],
            "the browser opened once, on the page's URL"
        );
    }
    let lock = std::fs::read_to_string(project.join("build/mcp.lock")).unwrap();
    assert_eq!(lock.trim(), child.id().to_string());
    assert!(
        stderr
            .lock()
            .unwrap()
            .contains("the port and both tokens stay"),
        "{}",
        stderr.lock().unwrap()
    );
    writeln!(stdin, "stop").unwrap();
    stdin.flush().unwrap();
    let deadline = Instant::now() + PATIENCE;
    let status = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break status;
        }
        assert!(Instant::now() < deadline, "serve did not stop");
        std::thread::sleep(Duration::from_millis(20));
    };
    assert!(status.success(), "{status:?}\n{}", stderr.lock().unwrap());
    assert!(
        !mcp_file.exists() && !page_file.exists(),
        "the files are removed"
    );
    assert_eq!(
        std::fs::read_to_string(project.join("build/mcp.lock")).unwrap(),
        "",
        "the lock is released"
    );
}

// ------------------------------------------------------------------------------------------------
// The review's legs (2026-11-24): the hop's handshake (M1), a cancel (M2), a slow start (M3), a
// queued call (M4), a stream a dead child left (m5), a passed deadline as a question (m6), load on
// the held port (m8). Each sets the limits it needs through `MANYTALK_SUPERVISOR_LIMITS`, never a
// debug build's tripled defaults.

/// A running supervised `serve --project --mcp`: the parent, its streams, the held port, both
/// tokens and its standard error collected.
struct Served {
    child: Child,
    stdin: Option<ChildStdin>,
    port: u16,
    page: String,
    token: String,
    stderr: Arc<Mutex<String>>,
}

impl Served {
    fn start(project: &Path, limits: Option<&str>) -> Served {
        Served::start_with(project, limits, None, &[])
    }

    /// [`start`](Self::start), the server under a soft limit of `descriptors` open files when
    /// given (slice WS-RJ3; `common::manytalk_with_descriptors`), which its child inherits, and
    /// `variables` set.
    fn start_with(
        project: &Path,
        limits: Option<&str>,
        descriptors: Option<u32>,
        variables: &[(&str, &Path)],
    ) -> Served {
        let files = project.parent().unwrap().join("tokens");
        let mcp_file = files.join("mcp.token");
        let mut args = vec!["serve".to_string(), "--port".to_string(), "0".to_string()];
        args.extend(project_args(project));
        args.extend(["--mcp", "--mcp-token-file", mcp_file.to_str().unwrap()].map(str::to_string));
        let mut command = descriptors.map_or_else(manytalk, common::manytalk_with_descriptors);
        command.args(&args).envs(variables.iter().copied());
        if let Some(limits) = limits {
            command.env("MANYTALK_SUPERVISOR_LIMITS", limits);
        }
        let mut child = spawned(
            command
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped()),
        );
        let stdin = child.stdin.take();
        let mut stdout = BufReader::new(child.stdout.take().unwrap());
        let stderr = Arc::new(Mutex::new(String::new()));
        {
            let stderr = Arc::clone(&stderr);
            let mut pipe = child.stderr.take().unwrap();
            std::thread::spawn(move || {
                let mut buffer = [0u8; 4096];
                while let Ok(n) = pipe.read(&mut buffer) {
                    if n == 0 {
                        break;
                    }
                    stderr
                        .lock()
                        .unwrap()
                        .push_str(&String::from_utf8_lossy(&buffer[..n]));
                }
            });
        }
        let mut line = String::new();
        stdout.read_line(&mut line).unwrap();
        let rest = line
            .trim_end()
            .strip_prefix("serving http://127.0.0.1:")
            .unwrap_or_else(|| panic!("{line:?}\n{}", stderr.lock().unwrap()));
        let (port, page) = rest.split_once("/?token=").unwrap();
        std::thread::spawn(move || {
            let mut rest = String::new();
            let _ = stdout.read_to_string(&mut rest);
        });
        Served {
            port: port.parse().unwrap(),
            page: page.to_string(),
            token: std::fs::read_to_string(&mcp_file)
                .unwrap()
                .trim()
                .to_string(),
            child,
            stdin,
            stderr,
        }
    }

    fn errors(&self) -> String {
        self.stderr.lock().unwrap().clone()
    }

    /// The number after the `n`-th `marker` on standard error, once it is there.
    fn number_after(&self, marker: &str, n: usize) -> u32 {
        let deadline = Instant::now() + PATIENCE;
        loop {
            let errors = self.errors();
            if let Some(value) = errors.match_indices(marker).nth(n - 1).and_then(|(at, _)| {
                errors[at + marker.len()..]
                    .split(|c: char| !c.is_ascii_digit())
                    .next()
                    .and_then(|d| d.parse::<u32>().ok())
            }) {
                return value;
            }
            assert!(Instant::now() < deadline, "no {marker:?} {n}:\n{errors}");
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    fn child_pid(&self, n: usize) -> u32 {
        self.number_after("the image runs in process ", n)
    }

    fn private_port(&self, n: usize) -> u16 {
        u16::try_from(self.number_after("serves on its private port ", n)).unwrap()
    }

    fn call(&self, id: u32, tool: &str, arguments: &str) -> (u16, String) {
        modern_call(self.port, &self.token, id, tool, arguments)
    }

    fn stop(mut self) -> (ExitStatus, String) {
        let mut stdin = self.stdin.take().unwrap();
        writeln!(stdin, "stop").unwrap();
        stdin.flush().unwrap();
        let deadline = Instant::now() + PATIENCE;
        let status = loop {
            if let Some(status) = self.child.try_wait().unwrap() {
                break status;
            }
            assert!(Instant::now() < deadline, "serve did not stop");
            std::thread::sleep(Duration::from_millis(20));
        };
        drop(stdin);
        (status, self.errors())
    }
}

impl Drop for Served {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// M1: the private port greets no stranger — one that sends a wrong secret or nothing is closed
/// unanswered —, and a process that takes a dead child's private port, while a client keeps
/// sending authorised requests to the held port, receives no request and no token: at most the
/// dead child's secret of the parent's, which opens nothing.
#[test]
fn the_hop_greets_no_stranger_and_a_taken_port_receives_no_request() {
    use std::net::{Ipv4Addr, TcpListener, TcpStream};
    let Some(project) = shapes("hop") else {
        return;
    };
    let served = Served::start(&project, None);
    let private = served.private_port(1);
    for first in [&b"0123456789abcdef0123456789abcdef"[..], &b""[..]] {
        let mut stranger = TcpStream::connect((Ipv4Addr::LOCALHOST, private)).unwrap();
        stranger.write_all(first).unwrap();
        stranger
            .set_read_timeout(Some(Duration::from_secs(10)))
            .unwrap();
        let mut sent = Vec::new();
        let _ = stranger.read_to_end(&mut sent);
        assert!(sent.is_empty(), "a stranger was sent {sent:?}");
    }
    // A client sending authorised requests to the held port meanwhile.
    let done = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let client = {
        let (done, port, token) = (Arc::clone(&done), served.port, served.token.clone());
        std::thread::spawn(move || {
            let mut id = 100;
            while !done.load(std::sync::atomic::Ordering::Acquire) {
                id += 1;
                let _ = modern_call(port, &token, id, "image_info", "{}");
            }
        })
    };
    // The impostor: binds the private port once it is free, greets with a guess and keeps what
    // it is sent.
    let received = Arc::new(Mutex::new(Vec::new()));
    let impostor = {
        let (done, received) = (Arc::clone(&done), Arc::clone(&received));
        std::thread::spawn(move || {
            let deadline = Instant::now() + Duration::from_secs(60);
            let listener = loop {
                if let Ok(listener) = TcpListener::bind((Ipv4Addr::LOCALHOST, private)) {
                    break Some(listener);
                }
                if Instant::now() > deadline || done.load(std::sync::atomic::Ordering::Acquire) {
                    break None;
                }
                std::thread::yield_now();
            };
            let Some(listener) = listener else {
                return false;
            };
            listener.set_nonblocking(true).unwrap();
            while !done.load(std::sync::atomic::Ordering::Acquire) && Instant::now() < deadline {
                match listener.accept() {
                    Ok((mut connection, _)) => {
                        connection.set_nonblocking(false).unwrap();
                        let _ = connection.write_all(&[b'a'; 32]);
                        connection
                            .set_read_timeout(Some(Duration::from_secs(2)))
                            .unwrap();
                        let mut got = Vec::new();
                        let _ = connection.read_to_end(&mut got);
                        received.lock().unwrap().push(got);
                    }
                    Err(_) => std::thread::sleep(Duration::from_millis(5)),
                }
            }
            true
        })
    };
    kill(served.child_pid(1));
    assert_ne!(served.child_pid(2), 0);
    served.private_port(2);
    // The new child serves the client with the same tokens.
    let (status, info) = served.call(1, "image_info", "{}");
    assert_eq!(status, 200, "{info}");
    let (status, _) = http(
        served.port,
        "GET",
        &format!("/?token={}", served.page),
        &[],
        "",
    );
    assert_eq!(status, 200);
    std::thread::sleep(Duration::from_secs(2));
    done.store(true, std::sync::atomic::Ordering::Release);
    client.join().unwrap();
    let bound = impostor.join().unwrap();
    let received = received.lock().unwrap().clone();
    for got in &received {
        let text = String::from_utf8_lossy(got);
        assert!(
            !text.contains("POST") && !text.contains(&served.token) && got.len() <= 32,
            "the impostor received {} bytes: {text:?}",
            got.len()
        );
    }
    println!(
        "the impostor bound the port: {bound}; it was connected to {} times",
        received.len()
    );
    let (status, errors) = served.stop();
    assert!(status.success(), "{errors}");
}

/// M2: a cancelled call is forgotten — the image sends nothing for it, its deadline is gone, and
/// a crash after it leaves no answer to it from the parent either.
#[test]
fn a_cancelled_call_is_forgotten() {
    let Some(image) = kernel("cancel") else {
        return;
    };
    let mut command = manytalk();
    command.env("MANYTALK_SUPERVISOR_LIMITS", "call=1,margin=1,probe=20");
    let mut mcp = Mcp::spawn_with(
        command,
        &["--image".to_string(), image.to_str().unwrap().to_string()],
    );
    mcp.initialize();
    let opened = mcp.ask(1, &call(1, "open_workspace", "{}"));
    let handle = json_string(&opened, "workspace").expect("a handle");
    mcp.send(&call(
        5,
        "evaluate",
        &format!(r#"{{"workspace":"{handle}","source":"[ true ] whileTrue","timeoutSeconds":1}}"#),
    ));
    mcp.send(r#"{"jsonrpc":"2.0","method":"notifications/cancelled","params":{"requestId":5}}"#);
    let info = mcp.ask(6, &call(6, "image_info", "{}"));
    assert!(info.contains("\"isError\":false"), "{info}");
    std::thread::sleep(Duration::from_secs(4));
    kill(mcp.child_pid(1));
    mcp.child_pid(2);
    let info = mcp.ask(7, &call(7, "image_info", "{}"));
    assert!(info.contains("\"isError\":false"), "{info}");
    mcp.close();
    let (status, lines, errors) = mcp.exit_within(Duration::from_secs(60));
    assert!(status.success(), "{errors}");
    assert!(
        !lines.iter().any(|line| is_response_to(line, 5)),
        "nothing answers the cancelled call: {lines:?}"
    );
    assert!(!errors.contains("the image hung"), "{errors}");
}

/// M3: a start longer than the silence's limit — the journal's recovery, the build and the load —
/// is no hang: both children report health from their first moment.
#[test]
fn a_slow_start_is_no_hang() {
    let Some(project) = shapes("slow") else {
        return;
    };
    let served = Served::start(&project, Some("silence=1"));
    let (status, info) = served.call(1, "image_info", "{}");
    assert_eq!(status, 200, "{info}");
    let (status, errors) = served.stop();
    assert!(status.success(), "{errors}");
    assert!(!errors.contains("hung"), "{errors}");
    let mut command = manytalk();
    command.env("MANYTALK_SUPERVISOR_LIMITS", "silence=1");
    let Some(project) = shapes("slow-mcp") else {
        return;
    };
    let mut mcp = Mcp::spawn_with(command, &project_args(&project));
    mcp.initialize();
    let info = mcp.ask(1, &call(1, "image_info", "{}"));
    assert!(info.contains("\"isError\":false"), "{info}");
    mcp.close();
    let (status, _, errors) = mcp.exit_within(Duration::from_secs(60));
    assert!(status.success() && !errors.contains("hung"), "{errors}");
}

/// M4 and m6 over HTTP: a call queued behind a long evaluation in its workspace counts from the
/// moment the workspace begins it (C.4), and a deadline passed — a browsing call slower than its
/// limit — asks the endpoint before anything is killed; the image lives.
#[test]
fn a_queued_call_and_a_slow_one_are_no_hang_over_http() {
    let Some(project) = shapes("queued") else {
        return;
    };
    let served = Served::start(&project, Some("call=2,margin=2,probe=60"));
    let (_, opened) = served.call(1, "open_workspace", "{}");
    let handle = json_string(&opened, "workspace").expect("a handle");
    let long = {
        let (port, token, handle) = (served.port, served.token.clone(), handle.clone());
        std::thread::spawn(move || {
            modern_call(
                port,
                &token,
                2,
                "evaluate",
                &format!(
                    r#"{{"workspace":"{handle}","source":"SystemClock sleepMillis: 6000. 42","timeoutSeconds":30}}"#
                ),
            )
        })
    };
    std::thread::sleep(Duration::from_millis(500));
    // Queued behind the evaluation: its two seconds count once the evaluation ended.
    let (status, inspected) = served.call(
        3,
        "inspect",
        &format!(r#"{{"workspace":"{handle}","handle":1}}"#),
    );
    assert_eq!(status, 200, "{inspected}");
    let (status, answer) = long.join().unwrap();
    assert_eq!(status, 200, "{answer}");
    assert!(answer.contains("42"), "{answer}");
    let errors = served.errors();
    assert!(
        !errors.contains("tools/call inspect got no answer"),
        "the queued call's deadline counted while it waited: {errors}"
    );
    // A browsing call slower than its limit: a question to the endpoint, which answers.
    let (status, exported) = served.call(4, "export_tonel", r#"{"package":"Shapes"}"#);
    assert_eq!(status, 200, "{exported}");
    let (status, errors) = served.stop();
    assert!(status.success(), "{errors}");
    assert!(!errors.contains("the image hung"), "{errors}");
}

/// The next work that the endpoint waits for begins with `how` (`McpWork class >> delay:millis:`), set by an
/// evaluation in `workspace`.
fn delay_evaluation(workspace: &str, how: &str, millis: u64) -> String {
    format!(r#"{{"workspace":"{workspace}","source":"McpWork delay: #{how} millis: {millis}. 1"}}"#)
}

/// J.6 as amended (a tool call that takes long): a call that takes longer than a browsing call's limit and
/// the ping's together is at work and not hung, whatever it does. Meanwhile pings are answered. Beside one
/// that reads, another workspace evaluates, and its cancel ends it; beside one that writes nothing begins
/// that evaluates, and its cancel leaves it to its end, which the next reply says.
#[test]
fn a_call_that_takes_long_is_no_hang_and_leaves_the_others_served() {
    const LONG: Duration = Duration::from_secs(20);
    let run = |name: &str, tool: &'static str, arguments: &str, writes: bool| {
        let project = shapes(name)?;
        let mut command = manytalk();
        command.env("MANYTALK_SUPERVISOR_LIMITS", "call=2,margin=2,probe=10");
        let mut options = project_args(&project);
        if name == "long-list" {
            options.extend(["--parallel", "--workers", "3"].map(str::to_string));
        }
        let mut mcp = Mcp::spawn_with(command, &options);
        mcp.initialize();
        let opened = mcp.ask(1, &call(1, "open_workspace", "{}"));
        let first = json_string(&opened, "workspace").expect("a handle");
        let opened = mcp.ask(2, &call(2, "open_workspace", "{}"));
        let other = json_string(&opened, "workspace").expect("a handle");
        let delayed = mcp.ask(
            3,
            &call(
                3,
                "evaluate",
                &delay_evaluation(&other, "computes", LONG.as_millis() as u64),
            ),
        );
        assert!(delayed.contains("\"isError\":false"), "{delayed}");
        let began = Instant::now();
        mcp.send(&call(4, tool, &arguments.replace("FIRST", &first)));
        // Long enough for the work to have begun, and for a deadline that asks by ping.
        std::thread::sleep(Duration::from_secs(4));
        let pong = mcp.ask(5, r#"{"jsonrpc":"2.0","id":5,"method":"ping"}"#);
        assert!(pong.contains("\"result\""), "{pong}");
        mcp.send(&call(
            6,
            "evaluate",
            &format!(r#"{{"workspace":"{other}","source":"3 + 4"}}"#),
        ));
        if !writes {
            let seven = mcp.response(6);
            assert!(seven.contains("7"), "{seven}");
        }
        assert!(
            began.elapsed() < LONG,
            "{tool}: answered only after the work"
        );
        mcp.send(
            r#"{"jsonrpc":"2.0","method":"notifications/cancelled","params":{"requestId":4}}"#,
        );
        let info = mcp.ask(7, &call(7, "image_info", "{}"));
        let took = began.elapsed();
        if writes {
            assert!(took >= LONG, "{tool}: {took:?}");
            let seven = mcp.response(6);
            assert!(seven.contains("7"), "{seven}");
        } else {
            assert!(took < LONG, "{tool}: its cancel was not heard: {took:?}");
        }
        assert!(info.contains("\"isError\":false"), "{info}");
        mcp.close();
        let (status, lines, errors) = mcp.exit_within(Duration::from_secs(60));
        assert!(status.success(), "{status:?}\n{errors}");
        assert!(!errors.contains("hung"), "{tool}: {errors}");
        assert!(
            errors.contains("asking the endpoint whether it is alive"),
            "{tool}: no deadline passed: {errors}"
        );
        assert!(
            !lines.iter().any(|line| is_response_to(line, 4)),
            "{tool}: a cancelled call is answered: {lines:?}"
        );
        let all = info + &lines.concat();
        assert_eq!(all.contains("was completed"), writes, "{tool}: {all}");
        Some(())
    };
    std::thread::scope(|scope| {
        scope.spawn(|| run("long-read", "senders", r#"{"selector":"area"}"#, false));
        scope.spawn(|| {
            run(
                "long-list",
                "list_packages",
                r#"{"workspace":"FIRST"}"#,
                false,
            )
        });
        scope.spawn(|| {
            run(
                "long-write",
                "save_method",
                r#"{"workspace":"FIRST","class":"Square","side":"instance","source":"long ^ 1","base":"absent"}"#,
                true,
            )
        });
    });
}

/// The same of adopt_changes, which waits for the user first: its cancel before anything is taken in leaves
/// the image and the file as they were.
#[test]
fn an_adoption_cancelled_before_it_begins_takes_nothing_in() {
    let Some(project) = shapes("long-adopt") else {
        return;
    };
    let mut command = manytalk();
    command.env("MANYTALK_SUPERVISOR_LIMITS", "call=2,margin=2,probe=10");
    let mut mcp = Mcp::spawn_with(command, &project_args(&project));
    initialize_with_elicitation(&mut mcp);
    let opened = mcp.ask(1, &call(1, "open_workspace", "{}"));
    let first = json_string(&opened, "workspace").expect("a handle");
    let opened = mcp.ask(2, &call(2, "open_workspace", "{}"));
    let other = json_string(&opened, "workspace").expect("a handle");
    let file = project.join("src/Shapes/Square.class.st");
    let text = std::fs::read_to_string(&file).expect("the class's file");
    let edited = text + "\n{ #category : #late }\nSquare >> late [\n\t^ 1\n]\n";
    std::fs::write(&file, &edited).unwrap();
    let workspace = format!(r#"{{"workspace":"{first}"}}"#);
    mcp.send(&call(3, "adopt_changes", &workspace));
    let asked = mcp.line_with("elicitation/create");
    let question = json_string(&asked, "id").expect("the question's id");
    let delayed = mcp.ask(
        4,
        &call(4, "evaluate", &delay_evaluation(&other, "computes", 20_000)),
    );
    assert!(delayed.contains("\"isError\":false"), "{delayed}");
    let began = Instant::now();
    mcp.send(&format!(
        r#"{{"jsonrpc":"2.0","id":"{question}","result":{{"action":"accept","content":{{"decision":"adopt"}}}}}}"#
    ));
    std::thread::sleep(Duration::from_secs(4));
    let pong = mcp.ask(5, r#"{"jsonrpc":"2.0","id":5,"method":"ping"}"#);
    assert!(pong.contains("\"result\""), "{pong}");
    mcp.send(r#"{"jsonrpc":"2.0","method":"notifications/cancelled","params":{"requestId":3}}"#);
    let info = mcp.ask(6, &call(6, "image_info", "{}"));
    assert!(
        began.elapsed() < Duration::from_secs(20),
        "its cancel was not heard"
    );
    assert!(info.contains("Square >> late"), "{info}");
    assert!(!info.contains("was completed"), "{info}");
    let there = mcp.ask(
        7,
        &call(
            7,
            "evaluate",
            &format!(r#"{{"workspace":"{other}","source":"Square includesSelector: #late"}}"#),
        ),
    );
    assert!(there.contains("false"), "{there}");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), edited);
    mcp.close();
    let (status, _, errors) = mcp.exit_within(Duration::from_secs(60));
    assert!(status.success(), "{status:?}\n{errors}");
    assert!(!errors.contains("hung"), "{errors}");
}

/// J.6 as amended: a call whose work waits for what never comes is found, though pings are answered beside a
/// work: not before it has stood still for `still`, and then as a hang of the endpoint's is.
#[test]
fn a_call_whose_work_stands_still_is_found() {
    let Some(project) = shapes("stands") else {
        return;
    };
    let mut command = manytalk();
    command.env(
        "MANYTALK_SUPERVISOR_LIMITS",
        "call=2,margin=2,probe=4,still=6",
    );
    let mut mcp = Mcp::spawn_with(command, &project_args(&project));
    mcp.initialize();
    let opened = mcp.ask(1, &call(1, "open_workspace", "{}"));
    let handle = json_string(&opened, "workspace").expect("a handle");
    let delayed = mcp.ask(
        2,
        &call(2, "evaluate", &delay_evaluation(&handle, "stands", 0)),
    );
    assert!(delayed.contains("\"isError\":false"), "{delayed}");
    let began = Instant::now();
    let answer = mcp.ask(3, &call(3, "senders", r#"{"selector":"area"}"#));
    let took = began.elapsed();
    assert!(
        answer.contains("\"tag\":\"restarted\"") && answer.contains("answered no ping"),
        "{answer}"
    );
    assert!(took >= Duration::from_secs(6), "{took:?}");
    let info = mcp.ask(4, &call(4, "image_info", "{}"));
    assert!(info.contains("\"isError\":false"), "{info}");
    mcp.close();
    let (status, _, errors) = mcp.exit_within(Duration::from_secs(60));
    assert!(status.success(), "{status:?}\n{errors}");
}

/// m5: an evaluation answered as an event stream (its request carried a `progressToken`) whose
/// child dies after its first progress gets the restart as the stream's last event.
#[test]
fn an_event_stream_a_dead_child_left_ends_with_the_restart() {
    use std::net::{Ipv4Addr, TcpStream};
    let Some(project) = shapes("stream") else {
        return;
    };
    let served = Served::start(&project, None);
    let (_, opened) = served.call(1, "open_workspace", "{}");
    let handle = json_string(&opened, "workspace").expect("a handle");
    let body = format!(
        r#"{{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{{"name":"evaluate","arguments":{{"workspace":"{handle}","source":"[ true ] whileTrue","timeoutSeconds":200}},"_meta":{{"progressToken":"p-1",{}}}}}}}"#,
        &MODERN_META[9..MODERN_META.len() - 1]
    );
    let port = served.port;
    let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
    stream.set_read_timeout(Some(PATIENCE)).unwrap();
    let request = format!(
        "POST /mcp HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nAuthorization: Bearer {}\r\nContent-Type: application/json\r\nAccept: application/json, text/event-stream\r\nMCP-Protocol-Version: 2026-07-28\r\nMcp-Method: tools/call\r\nMcp-Name: evaluate\r\nContent-Length: {}\r\n\r\n{body}",
        served.token,
        body.len()
    );
    stream.write_all(request.as_bytes()).unwrap();
    let mut reader = BufReader::new(stream);
    let mut seen = String::new();
    while !seen.contains("notifications/progress") {
        let mut line = String::new();
        assert!(reader.read_line(&mut line).unwrap() > 0, "{seen}");
        seen.push_str(&line);
    }
    assert!(seen.contains("text/event-stream"), "{seen}");
    kill(served.child_pid(1));
    let mut rest = String::new();
    let _ = reader.read_to_string(&mut rest);
    assert!(
        rest.contains("event: message")
            && rest.contains("\"tag\":\"restarted\"")
            && rest.contains("\"id\":2"),
        "{rest}"
    );
    let (status, errors) = served.stop();
    assert!(status.success(), "{errors}");
}

/// J.6 as amended, over HTTP: beside a call that takes long another connection's evaluation is answered, its
/// own stream has its progress meanwhile, and closing that stream ends it.
#[test]
fn a_call_that_takes_long_leaves_the_others_served_over_http() {
    use std::net::{Ipv4Addr, TcpStream};
    let Some(project) = shapes("long-http") else {
        return;
    };
    let served = Served::start(&project, Some("call=2,margin=2,probe=10"));
    let (_, opened) = served.call(1, "open_workspace", "{}");
    let handle = json_string(&opened, "workspace").expect("a handle");
    let (_, delayed) = served.call(
        2,
        "evaluate",
        &delay_evaluation(&handle, "computes", 40_000),
    );
    assert!(delayed.contains("\"isError\":false"), "{delayed}");
    let began = Instant::now();
    let body = format!(
        r#"{{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{{"name":"senders","arguments":{{"selector":"area"}},"_meta":{{"progressToken":"p-1",{}}}}}}}"#,
        &MODERN_META[9..MODERN_META.len() - 1]
    );
    let port = served.port;
    let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
    stream.set_read_timeout(Some(PATIENCE)).unwrap();
    let request = format!(
        "POST /mcp HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nAuthorization: Bearer {}\r\nContent-Type: application/json\r\nAccept: application/json, text/event-stream\r\nMCP-Protocol-Version: 2026-07-28\r\nMcp-Method: tools/call\r\nMcp-Name: senders\r\nContent-Length: {}\r\n\r\n{body}",
        served.token,
        body.len()
    );
    stream.write_all(request.as_bytes()).unwrap();
    let mut reader = BufReader::new(stream);
    let mut seen = String::new();
    while !seen.contains("notifications/progress") {
        let mut line = String::new();
        assert!(reader.read_line(&mut line).unwrap() > 0, "{seen}");
        seen.push_str(&line);
    }
    assert!(seen.contains("senders: "), "{seen}");
    let (status, seven) = served.call(
        4,
        "evaluate",
        &format!(r#"{{"workspace":"{handle}","source":"3 + 4"}}"#),
    );
    assert_eq!(status, 200, "{seven}");
    assert!(seven.contains('7'), "{seven}");
    std::thread::sleep(Duration::from_secs(3));
    drop(reader);
    let (status, info) = served.call(5, "image_info", "{}");
    assert_eq!(status, 200, "{info}");
    assert!(
        began.elapsed() < Duration::from_secs(40),
        "the closed stream didn't end its call"
    );
    let (status, errors) = served.stop();
    assert!(status.success(), "{errors}");
    assert!(
        !errors.contains("hung") && errors.contains("asking the endpoint"),
        "{errors}"
    );
}

/// m8: many connections at once on the held port all reach the image through the hop, none
/// dropped: each a `GET /mcp`, which a connection task answers 405 without the endpoint, so that
/// the test reads the hop's accepts and handshakes rather than a debug build's endpoint.
#[test]
fn many_connections_at_once_are_all_served() {
    let Some(project) = shapes("load") else {
        return;
    };
    let served = Served::start(&project, None);
    let threads: Vec<_> = (0..64u32)
        .map(|_| {
            let (port, token) = (served.port, served.token.clone());
            std::thread::spawn(move || {
                http(
                    port,
                    "GET",
                    "/mcp",
                    &[("Authorization", format!("Bearer {token}"))],
                    "",
                )
                .0
            })
        })
        .collect();
    let statuses: Vec<u16> = threads.into_iter().map(|t| t.join().unwrap()).collect();
    assert!(statuses.iter().all(|s| *s == 405), "{statuses:?}");
    let (status, info) = served.call(1, "image_info", "{}");
    assert_eq!(status, 200, "{info}");
    let (status, errors) = served.stop();
    assert!(status.success(), "{errors}");
    assert!(!errors.contains("hung"), "{errors}");
}

/// Connections that wait while the host's work holds the image's slice up longer than `accept` are
/// no sign of a hang: the start's snapshot of a large project syncs every source file, and the
/// image was killed in the middle of it, again after every restart. The work here is held up by a
/// file of the test's (a debug build's `MANYTALK_SUPERVISED_HOST_WORK`), not by a slow disk. Of
/// three connections the listener takes one at most meanwhile, so two wait. Once the file is gone
/// all are answered, by the same child. A release build reads no knob: there the test is skipped.
#[test]
fn a_connection_that_waits_for_the_hosts_work_restarts_nothing() {
    if !cfg!(debug_assertions) {
        println!("skipped: MANYTALK_SUPERVISED_HOST_WORK is a debug build's");
        return;
    }
    let Some(project) = shapes("host-work") else {
        return;
    };
    let work = project.with_file_name("work");
    std::fs::write(&work, "").unwrap();
    let served = Served::start_with(
        &project,
        Some("accept=5"),
        None,
        &[("MANYTALK_SUPERVISED_HOST_WORK", &work)],
    );
    let deadline = Instant::now() + PATIENCE;
    while !served.errors().contains("the host's work goes on") {
        assert!(Instant::now() < deadline, "{}", served.errors());
        std::thread::sleep(Duration::from_millis(20));
    }
    let waiting: Vec<_> = (0..3)
        .map(|_| {
            let (port, token) = (served.port, served.token.clone());
            std::thread::spawn(move || {
                let token = [("Authorization", format!("Bearer {token}"))];
                http(port, "GET", "/mcp", &token, "").0
            })
        })
        .collect();
    // Longer than `accept`: a slower machine only waits longer.
    std::thread::sleep(Duration::from_secs(8));
    let errors = served.errors();
    assert!(
        !errors.contains("hung") && !errors.contains("restarting"),
        "{errors}"
    );
    std::fs::remove_file(&work).unwrap();
    let statuses: Vec<u16> = waiting.into_iter().map(|t| t.join().unwrap()).collect();
    assert_eq!(statuses, [405, 405, 405], "{}", served.errors());
    let (status, errors) = served.stop();
    assert!(status.success(), "{errors}");
    assert!(
        !errors.contains("hung") && !errors.contains("restarting"),
        "{errors}"
    );
}

/// A call that waits while the host's work goes on, for longer than the call's limit and the ping's
/// together, is no sign of a hang either: under `mcp` `initialize` is such a call, so that no client
/// got past the start of a project whose snapshot took over a minute. Both commands at once, their
/// work held up by the test's file as above; then both answer, `mcp` its client's `initialize` and
/// `serve` the calls, neither restarted.
#[test]
fn a_call_that_waits_for_the_hosts_work_restarts_nothing() {
    if !cfg!(debug_assertions) {
        println!("skipped: MANYTALK_SUPERVISED_HOST_WORK is a debug build's");
        return;
    }
    let (Some(stdio), Some(http)) = (shapes("work-stdio"), shapes("work-http")) else {
        return;
    };
    let work = stdio.with_file_name("work");
    std::fs::write(&work, "").unwrap();
    let limits = "call=4,probe=4";
    let mut command = manytalk();
    command
        .env("MANYTALK_SUPERVISOR_LIMITS", limits)
        .env("MANYTALK_SUPERVISED_HOST_WORK", &work);
    let mut mcp = Mcp::spawn_with(command, &project_args(&stdio));
    mcp.send(INITIALIZE);
    let variables = [("MANYTALK_SUPERVISED_HOST_WORK", work.as_path())];
    let served = Served::start_with(&http, Some(limits), None, &variables);
    // Sent before the work begins, so that the listener takes them and their time runs.
    let calls: Vec<_> = (0..3)
        .map(|id| {
            let (port, token) = (served.port, served.token.clone());
            std::thread::spawn(move || modern_call(port, &token, id, "image_info", "{}"))
        })
        .collect();
    mcp.stderr_until("the host's work goes on");
    let deadline = Instant::now() + PATIENCE;
    while !served.errors().contains("the host's work goes on") {
        assert!(Instant::now() < deadline, "{}", served.errors());
        std::thread::sleep(Duration::from_millis(20));
    }
    // Longer than both limits: a slower machine only waits longer.
    std::thread::sleep(Duration::from_secs(12));
    std::fs::remove_file(&work).unwrap();
    let answer = mcp.response(0);
    let answers: Vec<_> = calls.into_iter().map(|t| t.join().unwrap()).collect();
    mcp.close();
    let (status, _, errors) = mcp.exit_within(PATIENCE);
    assert!(answer.contains("\"protocolVersion\""), "{answer}\n{errors}");
    assert!(!errors.contains("restarting"), "{errors}");
    assert!(status.success(), "{errors}");
    let (status, errors) = served.stop();
    for (code, answer) in answers {
        assert_eq!(code, 200, "{answer}\n{errors}");
        assert!(answer.contains("\"isError\":false"), "{answer}\n{errors}");
    }
    assert!(!errors.contains("restarting"), "{errors}");
    assert!(status.success(), "{errors}");
}

/// The re-check's M: silent connections to the private port at a steady rate — four a second, each
/// left open without a byte — neither slow a genuine request through the held port beyond two
/// seconds (its latency alone is a tenth of one; the bound stated in turns: a silent connection
/// holds a pending handshake for at most a second and is looked at without blocking, so a genuine
/// one waits for no silent one) nor make the parent take the image for hung.
#[test]
fn silent_connections_to_the_private_port_neither_slow_nor_restart_the_server() {
    use std::net::{Ipv4Addr, TcpStream};
    let Some(project) = shapes("silent") else {
        return;
    };
    let served = Served::start(&project, Some("accept=5"));
    let private = served.private_port(1);
    // The start unit's snapshot syncs every source file to the disk within one slice of the image,
    // which answers nobody meanwhile: on a busy disk that took over two seconds. It is taken before
    // the first call is answered, so the requests below come after it.
    let (status, info) = served.call(1, "image_info", "{}");
    assert_eq!(status, 200, "{info}");
    let done = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let flood = {
        let done = Arc::clone(&done);
        std::thread::spawn(move || {
            let mut held = Vec::new();
            while !done.load(std::sync::atomic::Ordering::Acquire) {
                if let Ok(stream) = TcpStream::connect((Ipv4Addr::LOCALHOST, private)) {
                    held.push(stream);
                }
                std::thread::sleep(Duration::from_millis(250));
            }
            held.len()
        })
    };
    let mut slowest = Duration::ZERO;
    let until = Instant::now() + Duration::from_secs(12);
    while Instant::now() < until {
        let started = Instant::now();
        let (status, _) = http(
            served.port,
            "GET",
            "/mcp",
            &[("Authorization", format!("Bearer {}", served.token))],
            "",
        );
        assert_eq!(status, 405);
        slowest = slowest.max(started.elapsed());
        std::thread::sleep(Duration::from_millis(300));
    }
    done.store(true, std::sync::atomic::Ordering::Release);
    let silent = flood.join().unwrap();
    assert!(silent >= 30, "{silent} silent connections");
    assert!(
        slowest < Duration::from_secs(2),
        "a genuine request took {slowest:?} beside {silent} silent connections"
    );
    let errors = served.errors();
    assert!(
        !errors.contains("hung") && !errors.contains("restarting"),
        "{errors}"
    );
    let (status, errors) = served.stop();
    assert!(status.success(), "{errors}");
}

/// Slice WS-RJ3 (ADR-035 C.5, D.3): silent connections to the held port under the macOS default
/// descriptor limit, 256, set in the server before it starts — up to a hundred a second for eight
/// seconds, each kept open without a byte, twice what the limit holds — leave its clients
/// served: a genuine request through the held port answered within two seconds every time (its
/// latency alone a tenth of one), a tab's WebSocket and an evaluation's event stream open across
/// the flood and answering after it. The parent closes the silent ones unanswered, all but the
/// last few that wait for their request, and nothing is taken for hung or restarted. Before the
/// slice the parent's descriptors ran out within three seconds and the genuine requests went
/// unanswered.
#[test]
fn silent_connections_to_the_held_port_leave_its_clients_served() {
    use std::net::{Ipv4Addr, TcpStream};
    let Some(project) = shapes("flood") else {
        return;
    };
    let served = Served::start_with(&project, None, Some(256), &[]);
    let mut page = tab(served.port, &served.page);
    let (_, opened) = served.call(1, "open_workspace", "{}");
    let handle = json_string(&opened, "workspace").expect("a handle");
    // An evaluation answered as an event stream: a progress every five seconds, its answer at
    // fourteen.
    let stream = {
        let (port, token) = (served.port, served.token.clone());
        let body = format!(
            r#"{{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{{"name":"evaluate","arguments":{{"workspace":"{handle}","source":"(SystemClock sleepMillis: 14000). 6 * 7","timeoutSeconds":60}},"_meta":{{"progressToken":"p-2",{}}}}}}}"#,
            &MODERN_META[9..MODERN_META.len() - 1]
        );
        std::thread::spawn(move || {
            let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
            stream.set_read_timeout(Some(PATIENCE)).unwrap();
            let request = format!(
                "POST /mcp HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nAuthorization: Bearer {token}\r\nContent-Type: application/json\r\nAccept: application/json, text/event-stream\r\nMCP-Protocol-Version: 2026-07-28\r\nMcp-Method: tools/call\r\nMcp-Name: evaluate\r\nContent-Length: {}\r\n\r\n{body}",
                body.len()
            );
            stream.write_all(request.as_bytes()).unwrap();
            let mut answer = Vec::new();
            let _ = stream.read_to_end(&mut answer);
            String::from_utf8_lossy(&answer).into_owned()
        })
    };
    std::thread::sleep(Duration::from_millis(500));
    let flood = common::Flood::start(served.port, 100);
    let mut slowest = Duration::ZERO;
    let until = Instant::now() + Duration::from_secs(8);
    while Instant::now() < until {
        let started = Instant::now();
        let (status, _) = http(
            served.port,
            "GET",
            "/mcp",
            &[("Authorization", format!("Bearer {}", served.token))],
            "",
        );
        assert_eq!(status, 405, "a genuine request beside the flood");
        slowest = slowest.max(started.elapsed());
        std::thread::sleep(Duration::from_millis(200));
    }
    let (silent, closed, _) = flood.stop();
    // The tab and the stream went on through the flood.
    tab_send(
        &mut page,
        r#"{"id": 3, "op": "eval.evaluate", "args": {"source": "3 + 4"}}"#,
    );
    let reply = tab_reply(&mut page, 3);
    assert!(reply.contains("\"printString\":\"7\""), "{reply}");
    let answer = stream.join().unwrap();
    assert!(
        answer.contains("text/event-stream")
            && answer.contains("notifications/progress")
            && answer.contains("42"),
        "{answer}"
    );
    let (status, info) = served.call(4, "image_info", "{}");
    assert_eq!(status, 200, "{info}");
    // More than the limit holds (a hundred a second asked, the connects' own time between them).
    assert!(silent > 400, "{silent} silent connections");
    // All but those still waiting for their request (48 at this limit) were closed.
    assert!(
        closed + mt_net::PENDING_MAX >= silent,
        "{closed} of {silent} silent connections closed"
    );
    assert!(
        slowest < Duration::from_secs(2),
        "a genuine request took {slowest:?} beside {silent} silent connections"
    );
    let errors = served.errors();
    assert!(
        !errors.contains("hung") && !errors.contains("restarting"),
        "{errors}"
    );
    let (status, errors) = served.stop();
    assert!(status.success(), "{errors}");
}

/// The re-check's n: a child that fails before it serves — here its project does not build — is
/// no restart, but the call the client made meanwhile is answered, and standard error says why.
#[test]
fn a_first_start_that_fails_answers_the_call_in_flight() {
    let Some(project) = shapes("broken") else {
        return;
    };
    let file = std::fs::read_dir(project.join("src"))
        .unwrap()
        .flatten()
        .filter(|entry| entry.path().is_dir())
        .flat_map(|dir| std::fs::read_dir(dir.path()).unwrap().flatten())
        .find(|entry| entry.file_name().to_string_lossy().ends_with(".class.st"))
        .expect("a class file")
        .path();
    std::fs::write(&file, "Class { #name : 'Broken' ] this is no Tonel").unwrap();
    let mut mcp = Mcp::start(&project_args(&project));
    mcp.send(INITIALIZE);
    let answer = mcp.response(0);
    assert!(
        answer.contains("\"error\"") && answer.contains("did not start"),
        "{answer}"
    );
    let (status, _, errors) = mcp.exit_within(Duration::from_secs(120));
    assert_eq!(status.code(), Some(1), "{errors}");
    assert!(errors.contains("before it served"), "{errors}");
}

/// WS-MV3b's finding (about one run in three of `tests/mcp.rs`' scripted client): a supervised
/// child read its parent's `--trace-file` as the front reads a file it would replace, and refused
/// it when it met the parent's first line half written. The child leaves its parent's files alone:
/// here a child is started by hand on a trace file that holds half a line, or no trace at all, and
/// serves, the file untouched.
#[test]
fn a_supervised_child_leaves_its_parents_trace_file_alone() {
    let Some(image) = kernel("trace") else {
        return;
    };
    for held in ["12 ", "not a trace at all\n"] {
        let trace = image.with_file_name("parent.trace");
        std::fs::write(&trace, held).unwrap();
        let mut command = manytalk();
        command.env("MANYTALK_SUPERVISED", "mcp");
        let mut child = Mcp::spawn_with(
            command,
            &[
                "--image".to_string(),
                image.to_str().unwrap().to_string(),
                "--trace-file".to_string(),
                trace.to_str().unwrap().to_string(),
            ],
        );
        child.send("c {\"start\":{\"writes\":true}}");
        child.send(&format!("m {INITIALIZE}"));
        let deadline = Instant::now() + PATIENCE;
        let answer = loop {
            let left = deadline.saturating_duration_since(Instant::now());
            match child.lines.recv_timeout(left) {
                Ok(line) if line.starts_with("m ") && is_response_to(&line, 0) => break line,
                Ok(_) => {}
                Err(_) => panic!(
                    "the child served nothing over {held:?}; standard error:\n{}",
                    child.stderr.lock().unwrap()
                ),
            }
        };
        assert!(answer.contains("\"protocolVersion\""), "{answer}");
        // Its input stays open, as the supervisor's pipe does: its end would be the supervisor's own.
        child.send("c {\"stop\":\"input\"}");
        let (status, _, errors) = child.exit_within(Duration::from_secs(60));
        assert!(status.success(), "{errors}");
        assert_eq!(
            std::fs::read_to_string(&trace).unwrap(),
            held,
            "the parent's file is untouched"
        );
    }
}

/// The batch's seam with WS-MV5 (ADR-035 K.7, K6 (b); J.6): a second supervised `manytalk mcp` on
/// a project another supervised one writes serves read-only, and stays so across its child's
/// restart — the parent's decision reaching every child through the start line, the dead child's
/// read-only image removed at the restart —; and the writer's own restart hands writing to nobody:
/// its parent keeps the marker, its new child writes, the second still reads only.
#[test]
fn a_second_supervised_mcp_stays_read_only_across_restarts() {
    let Some(project) = shapes("second") else {
        return;
    };
    let args = project_args(&project);
    let mut writer = Mcp::start(&args);
    writer.initialize();
    let mut second = Mcp::start(&args);
    second.initialize();
    let holder = format!("\"readOnly\":\"process {}", writer.pid());
    let info = second.ask(1, &call(1, "image_info", "{}"));
    assert!(info.contains(&holder), "{info}");
    let image_of = |pid: u32| project.join(format!("build/Shapes.readonly-{pid}.mtimage"));
    let first = second.child_pid(1);
    assert!(image_of(first).is_file(), "the read-only child's own image");
    let save = |id: u32, handle: &str, source: &str| {
        call(
            id,
            "save_method",
            &format!(
                r#"{{"workspace":"{handle}","class":"Integer","side":"instance","source":"{source}","category":"*Shapes","base":"absent"}}"#
            ),
        )
    };
    // The second's child killed: its restart is read-only still, and its dead image is gone.
    kill(first);
    let next = second.child_pid(2);
    let info = second.ask(2, &call(2, "image_info", "{}"));
    assert!(
        info.contains(&holder) && info.contains("after the image crashed"),
        "{info}"
    );
    assert!(
        !image_of(first).exists(),
        "the dead child's image is removed"
    );
    assert!(image_of(next).is_file(), "the new child's own image");
    let opened = second.ask(3, &call(3, "open_workspace", "{}"));
    let s = json_string(&opened, "workspace").expect("a handle");
    let refused = second.ask(4, &save(4, &s, "mcpSecond ^ 1"));
    assert!(refused.contains("\"tag\":\"readOnly\""), "{refused}");
    // The writer's child killed: its parent keeps the marker, its new child writes.
    kill(writer.child_pid(1));
    writer.child_pid(2);
    let opened = writer.ask(2, &call(2, "open_workspace", "{}"));
    let w = json_string(&opened, "workspace").expect("a handle");
    let written = writer.ask(3, &save(3, &w, "mcpWriter ^ 2"));
    assert!(written.contains("\"isError\":false"), "{written}");
    let lock = std::fs::read_to_string(project.join("build/mcp.lock")).unwrap();
    assert_eq!(
        lock.trim(),
        writer.pid().to_string(),
        "the marker stays the writer's parent's"
    );
    let still = second.ask(5, &save(5, &s, "mcpSecond ^ 1"));
    assert!(still.contains("\"tag\":\"readOnly\""), "{still}");
    second.close();
    let (status, _, errors) = second.exit_within(Duration::from_secs(60));
    assert!(status.success(), "{errors}");
    assert!(
        !image_of(next).exists(),
        "the read-only image goes with the stop"
    );
    writer.close();
    let (status, _, errors) = writer.exit_within(Duration::from_secs(60));
    assert!(status.success(), "{errors}");
}

/// The seam is fail-safe: a supervised child whose start line does not say, explicitly, that it
/// writes serves read-only — here a child started by hand with an empty start line.
#[test]
fn a_child_without_the_word_that_it_writes_serves_read_only() {
    let Some(project) = shapes("failsafe") else {
        return;
    };
    let mut command = manytalk();
    command.env("MANYTALK_SUPERVISED", "mcp");
    // The child's pipe frames: `c ` control, `m ` messages.
    let mut child = Mcp::spawn_with(command, &project_args(&project));
    child.send("c {\"start\":{}}");
    child.send(&format!("m {INITIALIZE}"));
    child.send(&format!("m {}", call(1, "image_info", "{}")));
    let deadline = Instant::now() + PATIENCE;
    let info = loop {
        let left = deadline.saturating_duration_since(Instant::now());
        match child.lines.recv_timeout(left) {
            Ok(line) if line.starts_with("m ") && is_response_to(&line, 1) => break line,
            Ok(_) => {}
            Err(_) => panic!(
                "no image_info; standard error:\n{}",
                child.stderr.lock().unwrap()
            ),
        }
    };
    assert!(
        info.contains("\"readOnly\":\"the supervisor did not say that this process writes"),
        "{info}"
    );
    // Its input stays open, as the supervisor's pipe does: its end would be the supervisor's own.
    child.send("c {\"stop\":\"input\"}");
    let (status, _, errors) = child.exit_within(Duration::from_secs(60));
    assert!(status.success(), "{errors}");
}

// ------------------------------------------------------------------------------------------------
// Slice WS-MV3b after the merge with WS-RJ2: the browser page's approval (D142) under the
// supervisor. A tab's WebSocket through the held port, with the few frame helpers it needs.

/// Opens a tab's WebSocket on `/ws` through `port` with the page's token; answers the stream once
/// its first frame, `session.attached`, came.
fn tab(port: u16, page: &str) -> std::net::TcpStream {
    let mut stream = std::net::TcpStream::connect((std::net::Ipv4Addr::LOCALHOST, port)).unwrap();
    stream.set_read_timeout(Some(PATIENCE)).unwrap();
    write!(
        stream,
        "GET /ws?token={page} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\nSec-WebSocket-Version: 13\r\n\r\n"
    )
    .unwrap();
    stream.flush().unwrap();
    let mut head = Vec::new();
    let mut byte = [0u8; 1];
    while !head.ends_with(b"\r\n\r\n") {
        stream.read_exact(&mut byte).unwrap();
        head.push(byte[0]);
    }
    let head = String::from_utf8_lossy(&head).into_owned();
    assert!(head.starts_with("HTTP/1.1 101"), "{head}");
    let attached = tab_read(&mut stream);
    assert!(attached.contains("session.attached"), "{attached}");
    stream
}

/// Sends one masked text frame.
fn tab_send(stream: &mut std::net::TcpStream, text: &str) {
    let mask = [0x37u8, 0xfa, 0x21, 0x3d];
    let payload = text.as_bytes();
    let mut frame = vec![0x81u8];
    if payload.len() < 126 {
        frame.push(0x80 | payload.len() as u8);
    } else {
        frame.push(0x80 | 126);
        frame.extend_from_slice(&(payload.len() as u16).to_be_bytes());
    }
    frame.extend_from_slice(&mask);
    frame.extend(payload.iter().enumerate().map(|(i, b)| b ^ mask[i % 4]));
    stream.write_all(&frame).unwrap();
    stream.flush().unwrap();
}

/// Reads one unmasked text frame.
fn tab_read(stream: &mut std::net::TcpStream) -> String {
    let mut header = [0u8; 2];
    stream.read_exact(&mut header).unwrap();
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
    String::from_utf8_lossy(&payload).into_owned()
}

/// The tab's reply to request `id`, past the events before it.
fn tab_reply(stream: &mut std::net::TcpStream, id: u32) -> String {
    let tag = format!("\"id\":{id}");
    for _ in 0..64 {
        let frame = tab_read(stream);
        if frame.contains(&tag) {
            return frame;
        }
    }
    panic!("no reply to request {id}")
}

/// The number after `"key":` in `text`.
fn number_of(text: &str, key: &str) -> Option<u64> {
    let marker = format!("\"{key}\":");
    let start = text.find(&marker)? + marker.len();
    text[start..]
        .chars()
        .take_while(char::is_ascii_digit)
        .collect::<String>()
        .parse()
        .ok()
}

/// D142 under WS-RJ2's supervisor (slice WS-MV3b, after the merge): a write over a tab's version,
/// from a client that shows no dialog, waits in the page as `approvalPending`; the tab's answer,
/// through the parent's held port, reaches the current child and the retry applies it. An
/// approval pending when the child is killed fails closed: the new child knows no such number —
/// the page's answer to it is refused — and the old call is refused with the restart, nothing
/// applied.
#[test]
fn a_page_approval_reaches_the_current_child_and_a_restart_fails_it_closed() {
    let Some(project) = shapes("page-approval") else {
        return;
    };
    let served = Served::start(&project, None);
    let mut page = tab(served.port, &served.page);
    tab_send(
        &mut page,
        r#"{"id": 1, "op": "code.save", "args": {"class": "Shape", "side": "instance", "source": "supervised ^ 1", "category": "probes", "absent": true}}"#,
    );
    let saved = tab_reply(&mut page, 1);
    assert!(!saved.contains("\"error\""), "{saved}");
    let (_, opened) = served.call(2, "open_workspace", r#"{"name":"mine"}"#);
    let workspace = json_string(&opened, "workspace").expect("a handle");
    let base_of = |id: u32| {
        let (_, read) = served.call(
            id,
            "method_source",
            &format!(
                r#"{{"workspace":"{workspace}","class":"Shape","side":"instance","selector":"supervised"}}"#
            ),
        );
        json_string(&read, "base").unwrap_or_else(|| panic!("no base: {read}"))
    };
    let save = |base: &str, value: u32| {
        format!(
            r#"{{"workspace":"{workspace}","class":"Shape","side":"instance","source":"supervised ^ {value}","base":"{base}"}}"#
        )
    };
    let base = base_of(3);
    let (_, pending) = served.call(4, "save_method", &save(&base, 2));
    assert!(pending.contains("approvalPending"), "{pending}");
    let number = number_of(&pending, "approval").unwrap_or_else(|| panic!("{pending}"));
    tab_send(
        &mut page,
        &format!(
            r#"{{"id": 5, "op": "approvals.answer", "args": {{"approval": {number}, "decision": "replace"}}}}"#
        ),
    );
    let answered = tab_reply(&mut page, 5);
    assert!(answered.contains(r#""decision":"replace""#), "{answered}");
    // The page's answer travels from the tab's session through the listener to the endpoint: the
    // retry finds it once it arrived.
    let deadline = Instant::now() + PATIENCE;
    let applied = loop {
        let (_, applied) = served.call(6, "save_method", &save(&base, 2));
        if !applied.contains("approvalPending") || Instant::now() > deadline {
            break applied;
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    assert!(applied.contains(r#""isError":false"#), "{applied}");
    // Another write over the tab's version, pending when the child dies.
    tab_send(
        &mut page,
        r#"{"id": 7, "op": "code.save", "args": {"class": "Shape", "side": "instance", "source": "supervised ^ 3", "category": "probes"}}"#,
    );
    let _ = tab_reply(&mut page, 7);
    let base = base_of(8);
    let (_, pending) = served.call(9, "save_method", &save(&base, 4));
    assert!(pending.contains("approvalPending"), "{pending}");
    let old = number_of(&pending, "approval").unwrap_or_else(|| panic!("{pending}"));
    let first = served.child_pid(1);
    kill(first);
    assert_ne!(served.child_pid(2), first);
    let (status, _) = served.call(10, "image_info", "{}");
    assert_eq!(status, 200);
    let mut page = tab(served.port, &served.page);
    tab_send(
        &mut page,
        &format!(
            r#"{{"id": 11, "op": "approvals.answer", "args": {{"approval": {old}, "decision": "replace"}}}}"#
        ),
    );
    let refused = tab_reply(&mut page, 11);
    assert!(refused.contains("\"error\""), "{refused}");
    // The old call again: the workspace is the dead child's, the approval with it — refused,
    // nothing applied.
    let (_, retried) = served.call(12, "save_method", &save(&base, 4));
    assert!(!retried.contains(r#""isError":false"#), "{retried}");
    assert!(retried.contains("restarted"), "{retried}");
    let (status, errors) = served.stop();
    assert!(status.success(), "{status:?}\n{errors}");
}
