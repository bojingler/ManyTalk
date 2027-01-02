//! Recovery on the built binary (ADR-035 J.3 to J.8; the administrator's decision D122; slice
//! WS-RJ1): `manytalk mcp --project` over real pipes keeps the project's change journal and its
//! snapshots under `build/journal/`; a process killed mid-unit is recovered at the next start —
//! the image's own writes after the last closed unit taken back, the methods evaluations
//! installed installed again, what followed offered — and the recovered image is byte for byte a
//! build of the restored files; a rewind of the files (Claude Code's, played here by hand) is
//! detected before the next call, a code change refused, `rewind_image` rebuilds the image in
//! place and answers in the client's era, and `replay_unit` undoes it; a line that does not
//! validate stops the reading there and the journal from it on is set aside; the journal is
//! owner-only; `serve --project --mcp` keeps the journal from its start unit to its clean stop;
//! and since slice WS-MV7 (D144) the same Claude Code session's code is its own after a restart;
//! since slice WS-K43 a class whose class side overrides `name` is written, recovered and replayed
//! by its defined name. Standard library only (ADR-007): JSON is matched as text.

mod common;

use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const PATIENCE: Duration = Duration::from_secs(180);

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// A scratch copy of `examples/shapes`, `build/` left out; `None` without the example.
fn shapes(name: &str) -> Option<PathBuf> {
    let example = repo_root().join("examples/shapes");
    if !example.join("project.st").is_file() || !repo_root().join("corpus").is_dir() {
        println!("skipped: no examples/shapes or corpus");
        return None;
    }
    let dir = mt_scratch::path(&format!("manytalk-journal-{name}"));
    copy_tree(&example, &dir);
    Some(dir)
}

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

const META: &str = r#""_meta":{"io.modelcontextprotocol/protocolVersion":"2026-07-28","io.modelcontextprotocol/clientCapabilities":{},"io.modelcontextprotocol/clientInfo":{"name":"journal.rs","version":"1"}}"#;

/// A JSON string literal of `text`.
fn quoted(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// The `base` a reply answers (method_source, describe_class, a write), or `None`.
fn base_in(reply: &str) -> Option<String> {
    let start = reply.find("\"base\":\"")? + 8;
    let end = reply[start..].find('"')?;
    Some(reply[start..start + end].to_string())
}

/// A running `manytalk mcp --project`.
struct Mcp {
    child: Child,
    stdin: Option<ChildStdin>,
    lines: Receiver<String>,
    stderr: Arc<Mutex<String>>,
    next: u32,
    legacy: bool,
    /// The workspace the harness's writes name (toolset 2, ADR-035 K.4 item 3), opened at the
    /// first write and again after a rewind closed it.
    workspace: Option<String>,
}

impl Mcp {
    fn start(project: &Path) -> Mcp {
        Mcp::start_with(project, &[])
    }

    /// `manytalk mcp` over `project` with the further arguments `extra` (`--writer`, slice WS-MV8).
    fn start_with(project: &Path, extra: &[&str]) -> Mcp {
        Mcp::start_from(common::manytalk_command(), project, extra)
    }

    /// The same from `command`, the binary with its environment.
    fn start_from(mut command: std::process::Command, project: &Path, extra: &[&str]) -> Mcp {
        let mut child = command
            .args(["mcp", "--project"])
            .arg(project)
            .arg("--kernel")
            .arg(repo_root().join("corpus"))
            .args(extra)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("the manytalk binary runs");
        let stdin = child.stdin.take();
        let stdout = BufReader::new(child.stdout.take().unwrap());
        let mut stderr = child.stderr.take().unwrap();
        let (send, lines) = mpsc::channel();
        std::thread::spawn(move || {
            for line in stdout.lines() {
                let Ok(line) = line else { break };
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
            stderr: errors,
            next: 0,
            legacy: false,
            workspace: None,
        }
    }

    fn send(&mut self, message: &str) {
        let stdin = self.stdin.as_mut().expect("standard input is open");
        stdin.write_all(message.as_bytes()).unwrap();
        stdin.write_all(b"\n").unwrap();
        stdin.flush().unwrap();
    }

    fn response(&mut self, id: u32) -> String {
        let deadline = Instant::now() + PATIENCE;
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            match self.lines.recv_timeout(left) {
                Ok(line)
                    if line.contains(&format!("\"id\":{id},"))
                        || line.contains(&format!("\"id\":{id}}}")) =>
                {
                    return line;
                }
                Ok(_) => {}
                Err(_) => panic!(
                    "no response to {id}; standard error:\n{}",
                    self.stderr.lock().unwrap()
                ),
            }
        }
    }

    /// Opens a legacy session (2025-11-25): later calls carry no `_meta`.
    fn initialize_legacy(&mut self) {
        self.next += 1;
        let id = self.next;
        self.send(&format!(
            r#"{{"jsonrpc":"2.0","id":{id},"method":"initialize","params":{{"protocolVersion":"2025-11-25","capabilities":{{}},"clientInfo":{{"name":"journal.rs","version":"1"}}}}}}"#
        ));
        self.response(id);
        self.send(r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#);
        self.legacy = true;
    }

    /// A `tools/call` and its response.
    fn call(&mut self, tool: &str, arguments: &str) -> String {
        self.next += 1;
        let id = self.next;
        let message = if self.legacy {
            format!(
                r#"{{"jsonrpc":"2.0","id":{id},"method":"tools/call","params":{{"name":"{tool}","arguments":{arguments}}}}}"#
            )
        } else {
            format!(
                r#"{{"jsonrpc":"2.0","id":{id},"method":"tools/call","params":{{"name":"{tool}","arguments":{arguments},{META}}}}}"#
            )
        };
        self.send(&message);
        self.response(id)
    }

    /// `checkpoint`, then a call that waits for the unit's close (the close follows the reply).
    fn checkpoint(&mut self) {
        let answer = self.call("checkpoint", "{}");
        assert!(answer.contains(r#""content":[]"#), "{answer}");
        assert!(answer.contains(r#""recording":true"#), "{answer}");
        self.call("image_info", "{}");
    }

    /// A save of `source` on Integer under `*Shapes` (save_in).
    fn save(&mut self, source: &str) -> String {
        self.save_in("Integer", source, "*Shapes")
    }

    /// A save through the harness's workspace on the base `method_source` answers (absent for a
    /// new method; toolset 2), the workspace opened again when a rewind closed it.
    fn save_in(&mut self, class: &str, source: &str, category: &str) -> String {
        let selector = source.split_whitespace().next().unwrap_or("").to_string();
        let workspace = self.workspace();
        let read = self.call(
            "method_source",
            &format!(
                r#"{{"workspace":"{workspace}","class":"{class}","side":"instance","selector":"{selector}"}}"#
            ),
        );
        let base = base_in(&read).unwrap_or_else(|| "absent".to_string());
        self.call(
            "save_method",
            &format!(
                r#"{{"workspace":"{workspace}","class":"{class}","side":"instance","source":{},"category":"{category}","base":"{base}"}}"#,
                quoted(source)
            ),
        )
    }

    /// The harness's workspace, opened when there is none or the last one was closed.
    fn workspace(&mut self) -> String {
        if let Some(handle) = &self.workspace {
            let handle = handle.clone();
            let probe = self.call("list_packages", &format!(r#"{{"workspace":"{handle}"}}"#));
            if !probe.contains(r#""isError":true"#) {
                return handle;
            }
        }
        let opened = self.call("open_workspace", "{}");
        let handle = opened
            .split("\"workspace\":\"")
            .nth(1)
            .and_then(|rest| rest.get(..17))
            .unwrap()
            .to_string();
        self.workspace = Some(handle.clone());
        handle
    }

    fn stderr(&self) -> String {
        self.stderr.lock().unwrap().clone()
    }

    /// The end of the input, a clean stop, its exit status 0.
    fn stop(mut self) -> String {
        drop(self.stdin.take());
        let deadline = Instant::now() + PATIENCE;
        loop {
            if let Some(status) = self.child.try_wait().unwrap() {
                assert!(status.success(), "{status:?}: {}", self.stderr());
                return self.stderr();
            }
            assert!(Instant::now() < deadline, "no stop: {}", self.stderr());
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    /// `SIGKILL` (`TerminateProcess` on Windows): the crash.
    fn kill(mut self) {
        self.child.kill().unwrap();
        self.child.wait().unwrap();
    }
}

impl Drop for Mcp {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// The number value of the first `"key":N` in `text`.
fn number(text: &str, key: &str) -> Option<u64> {
    let start = text.find(&format!("\"{key}\":"))? + key.len() + 3;
    let digits: String = text[start..]
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    digits.parse().ok()
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap()
}

#[test]
fn a_crash_is_recovered_at_the_next_start_and_the_image_is_a_build_of_its_files() {
    let Some(project) = shapes("crash") else {
        return;
    };
    let extension = project.join("src/Shapes/Integer.extension.st");
    let mut mcp = Mcp::start(&project);
    // Unit 1: a method saved through the tools, one an evaluation installed.
    let saved = mcp.save("isTiny ^ self < 3");
    assert!(saved.contains(r#""isError":false"#), "{saved}");
    let workspace = mcp.call("open_workspace", "{}");
    let handle = workspace
        .split("\"workspace\":\"")
        .nth(1)
        .and_then(|rest| rest.get(..17))
        .unwrap()
        .to_string();
    let installed = mcp.call(
        "evaluate",
        &format!(
            r#"{{"workspace":"{handle}","source":"Integer addSelector: #isHuge withMethod: (Compiler compile: 'isHuge ^ self > 1000' in: Integer classified: #'*Shapes'). 2000 isHuge"}}"#
        ),
    );
    assert!(installed.contains("true"), "{installed}");
    mcp.checkpoint();
    let at_unit = read(&extension);
    // Unit 2, never closed: another save, then the crash.
    let again = mcp.save("isTiny ^ self < 4");
    assert!(again.contains(r#""isError":false"#), "{again}");
    assert_ne!(read(&extension), at_unit);
    mcp.kill();

    let mut mcp = Mcp::start(&project);
    let info = mcp.call("image_info", "{}");
    assert!(info.contains(r#""recovery":{"#), "{info}");
    assert!(info.contains(r#""reason":"crash""#), "{info}");
    assert_eq!(number(&info, "unit"), Some(1), "{info}");
    // The image's own write after unit 1 taken back; the method the evaluation installed in it is
    // there again, unwritten; the later save offered.
    assert_eq!(read(&extension), at_unit);
    assert!(info.contains(r#""selector":"isHuge""#), "{info}");
    let source = mcp.call(
        "method_source",
        r#"{"class":"Integer","side":"instance","selector":"isTiny"}"#,
    );
    assert!(source.contains("self < 3"), "{source}");
    let workspace = mcp.call("open_workspace", "{}");
    let handle = workspace
        .split("\"workspace\":\"")
        .nth(1)
        .and_then(|rest| rest.get(..17))
        .unwrap()
        .to_string();
    let huge = mcp.call(
        "evaluate",
        &format!(r#"{{"workspace":"{handle}","source":"2000 isHuge"}}"#),
    );
    assert!(huge.contains(r#""printString":"true""#), "{huge}");
    // The record of latest writers restored from the journal (the review of slice WS-MV3, m5):
    // the method the workspace before the crash saved is another writer's for this one, whose
    // save asks the user — refused here, where the client declares no elicitation.
    let reread = mcp.call(
        "method_source",
        &format!(
            r#"{{"workspace":"{handle}","class":"Integer","side":"instance","selector":"isTiny"}}"#
        ),
    );
    let base = base_in(&reread).expect("a base");
    let asked = mcp.call(
        "save_method",
        &format!(
            r#"{{"workspace":"{handle}","class":"Integer","side":"instance","source":"isTiny ^ self < 5","category":"*Shapes","base":"{base}"}}"#
        ),
    );
    assert!(asked.contains("approvalUnavailable"), "{asked}");
    assert!(read(&extension).contains("self < 3"));
    let offered = info
        .split(r#""offered":["#)
        .nth(1)
        .expect("offered entries");
    let seq = number(offered, "seq").expect("an offered seq");
    assert!(offered.contains("isTiny"), "{offered}");

    // The recovered image is a build of the files it was recovered to.
    let copy = mt_scratch::path("manytalk-journal-copy");
    copy_tree(&project, &copy);
    let built = common::manytalk_command()
        .args(["build", "--project"])
        .arg(&copy)
        .arg("--kernel")
        .arg(repo_root().join("corpus"))
        .output()
        .unwrap();
    assert!(
        built.status.success(),
        "{}",
        String::from_utf8_lossy(&built.stderr)
    );
    assert_eq!(
        std::fs::read(project.join("build/Shapes.mtimage")).unwrap(),
        std::fs::read(copy.join("build/Shapes.mtimage")).unwrap(),
        "the recovered image and a build of the same files differ"
    );
    let _ = std::fs::remove_dir_all(&copy);

    // The offered save made again, checked against its target.
    let replayed = mcp.call("replay_entry", &format!(r#"{{"seq":{seq}}}"#));
    assert!(replayed.contains(r#""outcome":"applied""#), "{replayed}");
    assert!(read(&extension).contains("self < 4"));
    let twice = mcp.call("replay_entry", &format!(r#"{{"seq":{seq}}}"#));
    assert!(twice.contains(r#""outcome":"skipped""#), "{twice}");
    let errors = mcp.stop();
    assert!(errors.contains("recovered to unit 1 (crash)"), "{errors}");
    let journal = read(&project.join("build/journal/journal.jsonl"));
    let last = journal.lines().last().unwrap_or("");
    assert!(last.contains(r#""kind":"stop""#), "{journal}");
    assert!(journal.contains(r#""writer":"workspace w"#), "{journal}");
}

#[test]
fn a_rewind_of_the_files_is_detected_refused_and_undone_in_the_legacy_era() {
    let Some(project) = shapes("rewind") else {
        return;
    };
    let extension = project.join("src/Shapes/Integer.extension.st");
    let mut mcp = Mcp::start(&project);
    mcp.initialize_legacy();
    mcp.save("isTiny ^ self < 3");
    mcp.checkpoint();
    let unit1 = read(&extension);
    mcp.save("isTiny ^ self < 4");
    mcp.checkpoint();
    let unit2 = read(&extension);
    // Claude Code's rewind, by hand: the file as it was at unit 1.
    std::fs::write(&extension, &unit1).unwrap();
    let listed = mcp.call("list_packages", "{}");
    assert!(listed.contains("filesChanged"), "{listed}");
    let refused = mcp.save("isTiny ^ self < 5");
    assert!(refused.contains(r#""isError":true"#), "{refused}");
    assert!(refused.contains("unit 1"), "{refused}");
    // A unit never closes over files the image does not hold: an evaluation, a checkpoint, and
    // the files still differ.
    let workspace = mcp.call("open_workspace", "{}");
    let handle = workspace
        .split("\"workspace\":\"")
        .nth(1)
        .and_then(|rest| rest.get(..17))
        .unwrap()
        .to_string();
    mcp.call(
        "evaluate",
        &format!(r#"{{"workspace":"{handle}","source":"3 + 4"}}"#),
    );
    mcp.call("checkpoint", "{}");
    let info = mcp.call("image_info", "{}");
    assert!(info.contains("was not closed"), "{info}");
    assert!(info.contains("filesChanged"), "{info}");
    // rewind_image rebuilds the image in place, its answer in the legacy era from the new image.
    let rewound = mcp.call("rewind_image", "{}");
    assert!(
        rewound.contains("recovered to unit 1 (rewind)"),
        "{rewound}"
    );
    assert!(
        !rewound.contains("resultType"),
        "a legacy answer: {rewound}"
    );
    let source = mcp.call(
        "method_source",
        r#"{"class":"Integer","side":"instance","selector":"isTiny"}"#,
    );
    assert!(source.contains("self < 3"), "{source}");
    // replay_unit takes the rewound unit's change again.
    let replayed = mcp.call("replay_unit", r#"{"unit":2}"#);
    assert!(replayed.contains("applied"), "{replayed}");
    assert_eq!(read(&extension), unit2);
    let errors = mcp.stop();
    assert!(
        errors.contains("rewind_image: recovered to unit 1"),
        "{errors}"
    );
}

#[test]
fn a_line_that_does_not_validate_stops_the_reading_and_the_journal_is_owner_only() {
    let Some(project) = shapes("tamper") else {
        return;
    };
    let mut mcp = Mcp::start(&project);
    mcp.save("isTiny ^ self < 3");
    mcp.checkpoint();
    mcp.kill();
    let journal = project.join("build/journal/journal.jsonl");
    let mut file = std::fs::OpenOptions::new()
        .append(true)
        .open(&journal)
        .unwrap();
    // Valid JSON, not a line the journal writes: a code change of a class whose name holds a
    // control character, then a line after it.
    writeln!(
        file,
        r#"{{"seq":99,"time":1,"unit":2,"kind":"codeChange","workspace":null,"epoch":1,"change":{{"kind":"methodRemoval","className":"A\u0000","side":"instance","selector":"x"}},"prior":"absent","sequence":1,"files":[]}}"#
    )
    .unwrap();
    writeln!(file, r#"{{"seq":100,"time":1,"unit":2,"kind":"stop"}}"#).unwrap();
    drop(file);
    let mut mcp = Mcp::start(&project);
    let info = mcp.call("image_info", "{}");
    assert!(info.contains(r#""reason":"crash""#), "{info}");
    // What no rewind and no replay offers any more is told: in the first reply, and in each image_info.
    assert!(
        info.contains("line(s) of the change journal could not be read"),
        "{info}"
    );
    let info = mcp.call("image_info", "{}");
    let aside = r#""setAsideIn":["build/journal/journal.rest-"#;
    assert_eq!(number(&info, "linesSetAside"), Some(2), "{info}");
    assert!(info.contains(aside), "{info}");
    let errors = mcp.stop();
    assert!(errors.contains("did not read"), "{errors}");
    assert!(errors.contains("set aside"), "{errors}");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
        let dir = project.join("build/journal");
        assert_eq!(mode(&dir), 0o700);
        assert_eq!(mode(&dir.join("journal.jsonl")), 0o600);
        assert_eq!(mode(&dir.join("units")), 0o700);
        for entry in std::fs::read_dir(dir.join("store")).unwrap() {
            assert_eq!(mode(&entry.unwrap().path()), 0o600);
        }
        for entry in std::fs::read_dir(dir.join("units")).unwrap() {
            assert_eq!(mode(&entry.unwrap().path()), 0o600);
        }
    }
    // The next session has nothing of that; and a journal whose first line already doesn't read is
    // kept as the session before's, all its lines counted.
    let mut mcp = Mcp::start(&project);
    let info = mcp.call("image_info", "{}");
    assert_eq!(number(&info, "linesSetAside"), Some(0), "{info}");
    mcp.save("isSmall ^ self < 30");
    mcp.checkpoint();
    mcp.kill();
    let text = read(&journal);
    std::fs::write(&journal, format!("{{}}\n{text}")).unwrap();
    let mut mcp = Mcp::start(&project);
    let info = mcp.call("image_info", "{}");
    let lines = 1 + text.lines().count() as u64;
    assert_eq!(number(&info, "linesSetAside"), Some(lines), "{info}");
    let aside = r#""setAsideIn":["build/journal/previous/1/journal.jsonl"]"#;
    assert!(info.contains(aside), "{info}");
    mcp.stop();
}

#[test]
fn serve_with_a_project_and_mcp_keeps_the_journal_too() {
    let Some(project) = shapes("serve") else {
        return;
    };
    let token = project.join("mcp.token");
    let mut child = common::manytalk_command()
        .args(["serve", "--port", "0", "--mcp", "--project"])
        .arg(&project)
        .arg("--kernel")
        .arg(repo_root().join("corpus"))
        .arg("--mcp-token-file")
        .arg(&token)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the manytalk binary runs");
    let mut stdout = BufReader::new(child.stdout.take().unwrap());
    let mut line = String::new();
    let deadline = Instant::now() + PATIENCE;
    while !line.contains("serving http") {
        line.clear();
        assert!(
            stdout.read_line(&mut line).unwrap() > 0 && Instant::now() < deadline,
            "no serving line"
        );
    }
    child.stdin.take().unwrap().write_all(b"stop\n").unwrap();
    let status = child.wait().unwrap();
    assert!(status.success(), "{status:?}");
    // The start unit closed and the clean stop recorded: the next start begins a new session.
    let journal = read(&project.join("build/journal/journal.jsonl"));
    let lines: Vec<&str> = journal.lines().collect();
    assert!(
        lines
            .first()
            .is_some_and(|l| l.contains(r#""kind":"unitClosed""#)),
        "{journal}"
    );
    assert!(
        lines.last().is_some_and(|l| l.contains(r#""kind":"stop""#)),
        "{journal}"
    );
    assert!(project.join("build/journal/units/0.json").is_file());
}

/// Opens a workspace for the Claude Code session `client` (`open_workspace`'s `client`; none
/// without) and answers its handle.
fn open_for(mcp: &mut Mcp, client: Option<&str>) -> String {
    let arguments = client.map_or_else(|| "{}".to_string(), |c| format!(r#"{{"client":"{c}"}}"#));
    let opened = mcp.call("open_workspace", &arguments);
    opened
        .split("\"workspace\":\"")
        .nth(1)
        .and_then(|rest| rest.get(..17))
        .unwrap_or_else(|| panic!("no workspace: {opened}"))
        .to_string()
}

/// A save of `source` on Integer under `*Shapes` through `workspace`, on the base its read answers.
fn save_through(mcp: &mut Mcp, workspace: &str, source: &str) -> String {
    let selector = source.split_whitespace().next().unwrap_or("").to_string();
    let read = mcp.call(
        "method_source",
        &format!(
            r#"{{"workspace":"{workspace}","class":"Integer","side":"instance","selector":"{selector}"}}"#
        ),
    );
    let base = base_in(&read).unwrap_or_else(|| "absent".to_string());
    mcp.call(
        "save_method",
        &format!(
            r#"{{"workspace":"{workspace}","class":"Integer","side":"instance","source":{},"category":"*Shapes","base":"{base}"}}"#,
            quoted(source)
        ),
    )
}

/// The administrator's decision D144 (slice WS-MV7): the writer of an MCP change is the Claude
/// Code session that made it (`open_workspace`'s `client`), whose lines name it (`client`). After
/// a clean stop and a new start — `claude --resume` starts the server again — a new workspace of
/// the same session replaces the code it wrote with no question, the record of latest writers
/// restored from the session before; a workspace of another session, and one that named no
/// session, are asked (this client declares no elicitation: `approvalUnavailable`). After a crash
/// the continued session, recovered to its start unit, keeps the session before's writers under
/// its own (`read::last_writers_after`): the same session unasked, another one asked still.
#[test]
fn the_same_claude_code_session_replaces_its_own_code_after_a_restart_unasked() {
    const SESSION: &str = "8d6e3a52-9c41-4f7e-b2a0-5e1d3c7f9a10";
    const OTHER: &str = "0f1e2d3c-4b5a-4968-8776-655443322110";
    let Some(project) = shapes("session") else {
        return;
    };
    let extension = project.join("src/Shapes/Integer.extension.st");
    let mut mcp = Mcp::start(&project);
    let first = open_for(&mut mcp, Some(SESSION));
    let saved = save_through(&mut mcp, &first, "isTiny ^ self < 3");
    assert!(saved.contains(r#""isError":false"#), "{saved}");
    mcp.stop();
    let journal = read(&project.join("build/journal/journal.jsonl"));
    assert!(
        journal.contains(&format!(r#""client":"{SESSION}""#)),
        "{journal}"
    );

    let mut mcp = Mcp::start(&project);
    let resumed = open_for(&mut mcp, Some(SESSION));
    let own = save_through(&mut mcp, &resumed, "isTiny ^ self < 4");
    assert!(own.contains(r#""isError":false"#), "{own}");
    let other = open_for(&mut mcp, Some(OTHER));
    let asked = save_through(&mut mcp, &other, "isTiny ^ self < 5");
    assert!(asked.contains("approvalUnavailable"), "{asked}");
    let plain = open_for(&mut mcp, None);
    let asked = save_through(&mut mcp, &plain, "isTiny ^ self < 5");
    assert!(asked.contains("approvalUnavailable"), "{asked}");
    assert!(read(&extension).contains("self < 4"));
    mcp.kill();

    let mut mcp = Mcp::start(&project);
    let info = mcp.call("image_info", "{}");
    assert!(info.contains(r#""reason":"crash""#), "{info}");
    assert!(read(&extension).contains("self < 3"));
    let after = open_for(&mut mcp, Some(SESSION));
    let own = save_through(&mut mcp, &after, "isTiny ^ self < 6");
    assert!(own.contains(r#""isError":false"#), "{own}");
    let other = open_for(&mut mcp, Some(OTHER));
    let asked = save_through(&mut mcp, &other, "isTiny ^ self < 7");
    assert!(asked.contains("approvalUnavailable"), "{asked}");
    assert!(read(&extension).contains("self < 6"));
    let plain = open_for(&mut mcp, None);
    let small = save_through(&mut mcp, &plain, "isSmall ^ self < 10");
    assert!(small.contains(r#""isError":false"#), "{small}");
    mcp.stop();

    // The review's m1: two sessions that change nothing, and the record is still the journal's —
    // carried by each new session's first line (`writers`).
    for _ in 0..2 {
        let mut mcp = Mcp::start(&project);
        mcp.call("image_info", "{}");
        mcp.stop();
    }
    let mut mcp = Mcp::start(&project);
    let later = open_for(&mut mcp, Some(SESSION));
    let own = save_through(&mut mcp, &later, "isTiny ^ self < 8");
    assert!(own.contains(r#""isError":false"#), "{own}");
    let theirs = save_through(&mut mcp, &later, "isSmall ^ self < 11");
    assert!(theirs.contains("approvalUnavailable"), "{theirs}");
    let other = open_for(&mut mcp, Some(OTHER));
    let asked = save_through(&mut mcp, &other, "isTiny ^ self < 9");
    assert!(asked.contains("approvalUnavailable"), "{asked}");
    mcp.stop();
    let journal = read(&project.join("build/journal/journal.jsonl"));
    assert!(
        journal
            .lines()
            .next()
            .is_some_and(|l| l.contains(r#""kind":"writers""#)),
        "{journal}"
    );
}

/// The administrator's decision D146 (slice WS-MV8): under one writer name (`--writer`, the
/// plugin's `writer` option) every Claude Code session is one writer, and the journal's lines name
/// the name (`client`). After a clean stop and a new start under the name, a workspace of another
/// session replaces what the first session wrote with no question; after a start under another
/// name, and after one with a writer per session (an empty `--writer`, D144), a workspace is asked
/// (this client declares no elicitation: `approvalUnavailable`) — the code stays the name's.
#[test]
fn one_writer_name_replaces_another_sessions_code_after_a_restart_unasked() {
    const SESSION: &str = "8d6e3a52-9c41-4f7e-b2a0-5e1d3c7f9a10";
    const NEXT: &str = "1a2b3c4d-5e6f-4a7b-8c9d-0e1f2a3b4c5d";
    const OTHER: &str = "0f1e2d3c-4b5a-4968-8776-655443322110";
    let Some(project) = shapes("named-writer") else {
        return;
    };
    let extension = project.join("src/Shapes/Integer.extension.st");
    let mut mcp = Mcp::start_with(&project, &["--writer", "ClaudeMCP"]);
    let first = open_for(&mut mcp, Some(SESSION));
    let saved = save_through(&mut mcp, &first, "isTiny ^ self < 3");
    assert!(saved.contains(r#""isError":false"#), "{saved}");
    let info = mcp.call("image_info", "{}");
    assert!(info.contains(r#""writer":"ClaudeMCP""#), "{info}");
    mcp.stop();
    let journal = read(&project.join("build/journal/journal.jsonl"));
    assert!(journal.contains(r#""client":"ClaudeMCP""#), "{journal}");
    assert!(!journal.contains(SESSION), "{journal}");

    let mut mcp = Mcp::start_with(&project, &["--writer", "ClaudeMCP"]);
    let next = open_for(&mut mcp, Some(NEXT));
    let own = save_through(&mut mcp, &next, "isTiny ^ self < 4");
    assert!(own.contains(r#""isError":false"#), "{own}");
    mcp.stop();

    let mut mcp = Mcp::start_with(&project, &["--writer", "someone-else"]);
    let other = open_for(&mut mcp, Some(OTHER));
    let asked = save_through(&mut mcp, &other, "isTiny ^ self < 5");
    assert!(asked.contains("approvalUnavailable"), "{asked}");
    mcp.stop();

    let mut mcp = Mcp::start_with(&project, &["--writer", ""]);
    let per_session = open_for(&mut mcp, Some(NEXT));
    let asked = save_through(&mut mcp, &per_session, "isTiny ^ self < 6");
    assert!(asked.contains("approvalUnavailable"), "{asked}");
    let info = mcp.call("image_info", "{}");
    assert!(info.contains(r#""writer":null"#), "{info}");
    mcp.stop();
    assert!(read(&extension).contains("self < 4"));
}

/// The review of slice WS-MV8 (m1, n3): `--writer session` is a writer per Claude Code session,
/// whose lines name the session; after a clean stop and a start under a name, the code stays that
/// session's — the same session's workspace under the name is asked once (`approvalUnavailable`)
/// —, and the name's own code is its own from then on.
#[test]
fn a_per_session_change_stays_the_sessions_after_a_start_under_a_name() {
    const SESSION: &str = "8d6e3a52-9c41-4f7e-b2a0-5e1d3c7f9a10";
    let Some(project) = shapes("per-session-then-named") else {
        return;
    };
    let extension = project.join("src/Shapes/Integer.extension.st");
    let mut mcp = Mcp::start_with(&project, &["--writer", "session"]);
    let info = mcp.call("image_info", "{}");
    assert!(info.contains(r#""writer":null"#), "{info}");
    let first = open_for(&mut mcp, Some(SESSION));
    let saved = save_through(&mut mcp, &first, "isTiny ^ self < 3");
    assert!(saved.contains(r#""isError":false"#), "{saved}");
    mcp.stop();
    let journal = read(&project.join("build/journal/journal.jsonl"));
    assert!(
        journal.contains(&format!(r#""client":"{SESSION}""#)),
        "{journal}"
    );

    let mut mcp = Mcp::start_with(&project, &["--writer", "ClaudeMCP"]);
    let named = open_for(&mut mcp, Some(SESSION));
    let asked = save_through(&mut mcp, &named, "isTiny ^ self < 4");
    assert!(asked.contains("approvalUnavailable"), "{asked}");
    let own = save_through(&mut mcp, &named, "isSmall ^ self < 10");
    assert!(own.contains(r#""isError":false"#), "{own}");
    let again = save_through(&mut mcp, &named, "isSmall ^ self < 11");
    assert!(again.contains(r#""isError":false"#), "{again}");
    mcp.stop();
    let text = read(&extension);
    assert!(
        text.contains("self < 3") && text.contains("self < 11"),
        "{text}"
    );
}

/// The review of slice WS-MV7, n4 and n3: after `rewind_image` the record of latest writers is the
/// unit's — the same session's code its own, another session and a workspace of its own asked —,
/// and a replayed change names its writer's Claude Code session (`client`) as the line it replays
/// did, though its workspace wrote nothing before the unit.
#[test]
fn the_writers_after_rewind_image_are_the_units_and_a_replay_names_its_session() {
    const SESSION: &str = "8d6e3a52-9c41-4f7e-b2a0-5e1d3c7f9a10";
    const OTHER: &str = "0f1e2d3c-4b5a-4968-8776-655443322110";
    let Some(project) = shapes("rewound-writers") else {
        return;
    };
    let extension = project.join("src/Shapes/Integer.extension.st");
    let mut mcp = Mcp::start(&project);
    let first = open_for(&mut mcp, Some(SESSION));
    let saved = save_through(&mut mcp, &first, "isTiny ^ self < 3");
    assert!(saved.contains(r#""isError":false"#), "{saved}");
    let plain = open_for(&mut mcp, None);
    let huge = save_through(&mut mcp, &plain, "isHuge ^ self > 1000");
    assert!(huge.contains(r#""isError":false"#), "{huge}");
    mcp.checkpoint();
    let unit1 = read(&extension);
    let third = open_for(&mut mcp, Some(SESSION));
    let again = save_through(&mut mcp, &third, "isTiny ^ self < 4");
    assert!(again.contains(r#""isError":false"#), "{again}");
    mcp.checkpoint();
    // Claude Code's rewind of the files, by hand, then the image's.
    std::fs::write(&extension, &unit1).unwrap();
    let rewound = mcp.call("rewind_image", "{}");
    assert!(
        rewound.contains("recovered to unit 1 (rewind)"),
        "{rewound}"
    );
    let replayed = mcp.call("replay_unit", r#"{"unit":2}"#);
    assert!(replayed.contains("applied"), "{replayed}");
    let journal = read(&project.join("build/journal/journal.jsonl"));
    let last_change = journal
        .lines()
        .rfind(|l| l.contains(r#""kind":"codeChange""#))
        .unwrap_or("");
    assert!(last_change.contains("self < 4"), "{last_change}");
    assert!(
        last_change.contains(&format!(r#""client":"{SESSION}""#)),
        "{last_change}"
    );
    let after = open_for(&mut mcp, Some(SESSION));
    let own = save_through(&mut mcp, &after, "isTiny ^ self < 5");
    assert!(own.contains(r#""isError":false"#), "{own}");
    let theirs = save_through(&mut mcp, &after, "isHuge ^ self > 999");
    assert!(theirs.contains("approvalUnavailable"), "{theirs}");
    let other = open_for(&mut mcp, Some(OTHER));
    let asked = save_through(&mut mcp, &other, "isTiny ^ self < 6");
    assert!(asked.contains("approvalUnavailable"), "{asked}");
    assert!(read(&extension).contains("self < 5"));
    mcp.stop();
}

/// ADR-035, J.7 and K.4 item 6: `rewind_image` asks the user where somebody else has changed code since the unit, here
/// another session before a crash. Without a yes nothing is taken back, whoever calls how often, and `force`
/// answers for nobody who can be asked.
#[test]
fn a_rewind_over_anothers_changes_asks() {
    const SESSION: &str = "8d6e3a52-9c41-4f7e-b2a0-5e1d3c7f9a10";
    const OTHER: &str = "0f1e2d3c-4b5a-4968-8776-655443322110";
    let Some(project) = shapes("rewound-others") else {
        return;
    };
    let extension = project.join("src/Shapes/Integer.extension.st");
    let mut mcp = Mcp::start(&project);
    let other = open_for(&mut mcp, Some(OTHER));
    save_through(&mut mcp, &other, "isTiny ^ self < 3");
    mcp.checkpoint();
    save_through(&mut mcp, &other, "isHuge ^ self > 1000");
    mcp.checkpoint();
    mcp.kill();

    let mut mcp = Mcp::start(&project);
    let workspace = open_for(&mut mcp, Some(SESSION));
    assert!(read(&extension).contains("isHuge"));
    // Three objects that the workspace holds.
    let made = mcp.call(
        "evaluate",
        &format!(
            r#"{{"workspace":"{workspace}","source":"(1 to: 3) collect: [ :each | ShapeCatalog basicNew ]"}}"#
        ),
    );
    assert!(made.contains(r#""isError":false"#), "{made}");
    // This client shows no dialog, and no tab is open.
    let refused = mcp.call("rewind_image", r#"{"unit":1}"#);
    assert!(refused.contains("approvalUnavailable"), "{refused}");
    let asking = META.replace(
        r#"clientCapabilities":{}"#,
        r#"clientCapabilities":{"elicitation":{}}"#,
    );
    let call = |id: u32, arguments: &str, answer: &str| {
        format!(
            r#"{{"jsonrpc":"2.0","id":{id},"method":"tools/call","params":{{"name":"rewind_image","arguments":{arguments}{answer},{asking}}}}}"#
        )
    };
    let answered = |asked: &str, decision: &str| {
        let state = asked.split(r#""requestState":""#).nth(1);
        let state = state.and_then(|rest| rest.split('"').next()).unwrap();
        format!(
            r#","requestState":"{state}","inputResponses":{{"approval":{{"action":"accept","content":{{"decision":"{decision}"}}}}}}"#
        )
    };
    let unit = r#"{"unit":1}"#;
    for (id, arguments) in [
        (900, unit),
        (901, unit),
        (902, r#"{"unit":1,"force":true}"#),
    ] {
        mcp.send(&call(id, arguments, ""));
        let asked = mcp.response(id);
        assert!(
            asked.contains(r#""resultType":"input_required""#)
                && asked.contains("from the files of unit 1")
                && asked.contains("Integer >> isHuge")
                && asked.contains("3 objects of 1 class of the project among them")
                && !asked.contains("isTiny"),
            "{asked}"
        );
    }
    mcp.send(&call(903, unit, ""));
    let asked = mcp.response(903);
    mcp.send(&call(904, unit, &answered(&asked, "keep")));
    let kept = mcp.response(904);
    assert!(kept.contains("nothing was rewound"), "{kept}");
    assert!(read(&extension).contains("isHuge"));
    mcp.send(&call(905, unit, ""));
    let asked = mcp.response(905);
    mcp.send(&call(906, unit, &answered(&asked, "rewind")));
    let rewound = mcp.response(906);
    assert!(
        rewound.contains("recovered to unit 1 (rewind)"),
        "{rewound}"
    );
    assert!(!read(&extension).contains("isHuge"));
    mcp.stop();
}

/// Slice WS-MC5 (0.7.0's walkthrough, the administrator's decision D160): a checkpoint with a label
/// right after a unit closed — nothing journaled since, as after a turn whose `Stop` hook closed
/// it — closes a unit of its own under the label's first line, a point named on request; one
/// without a label then closes nothing, as before. In the walkthrough the label was lost so.
/// `image_info`'s journal lists the units with their labels and times, after a crash too.
#[test]
fn a_labelled_checkpoint_names_a_unit_even_with_nothing_new_in_it() {
    let Some(project) = shapes("label") else {
        return;
    };
    let mut mcp = Mcp::start(&project);
    mcp.save("isTiny ^ self < 3");
    mcp.checkpoint();
    let before = units_closed(&project);
    let answer = mcp.call(
        "checkpoint",
        r#"{"label":"before the crash\nthe rest is not kept"}"#,
    );
    assert!(answer.contains(r#""recording":true"#), "{answer}");
    mcp.call("image_info", "{}");
    assert_eq!(units_closed(&project), before + 1);
    let journal = read(&project.join("build/journal/journal.jsonl"));
    let last = journal
        .lines()
        .rfind(|line| line.contains(r#""kind":"unitClosed""#))
        .unwrap();
    assert!(
        last.contains(r#""label":"before the crash""#) && last.contains(r#""checkpoint""#),
        "{last}"
    );
    mcp.checkpoint();
    assert_eq!(
        units_closed(&project),
        before + 1,
        "an unlabelled one closed a unit"
    );
    // image_info's journal lists the session's closed units, newest first, with their labels and
    // times (the finding's small one: a rewind's unit chosen by what it holds); a start after a
    // crash lists the units the host read, the recovery's own first.
    let info = mcp.call("image_info", "{}");
    assert!(
        info.contains(r#""label":"before the crash""#) && info.contains(r#""closedAt":""#),
        "{info}"
    );
    mcp.kill();
    let mut mcp = Mcp::start(&project);
    let info = mcp.call("image_info", "{}");
    let structured = info.split("\"structuredContent\"").nth(1).unwrap_or("");
    let recovered = structured.find(r#"["recovered"]"#).unwrap_or(usize::MAX);
    let labelled = structured.find("before the crash").unwrap_or(0);
    assert!(recovered < labelled, "{info}");
    mcp.stop();
}

/// How many units the journal records closed.
fn units_closed(project: &Path) -> usize {
    read(&project.join("build/journal/journal.jsonl"))
        .lines()
        .filter(|l| l.contains(r#""kind":"unitClosed""#))
        .count()
}

/// Files that differ in form alone keep no unit open (ADR-035 J.5, K.8): a checkout on Windows gives every file
/// CRLF, more of them than a poll compares.
#[test]
fn a_unit_closes_over_files_of_another_form() {
    let Some(project) = shapes("forms") else {
        return;
    };
    let src = project.join("src/Shapes");
    for k in 0..40 {
        std::fs::write(
            src.join(format!("Line{k}.class.st")),
            format!("Class {{\n\t#name : #Line{k},\n\t#superclass : #IdentityObject\n}}\n\nLine{k} >> a [\n\t^ 1\n]\n"),
        )
        .unwrap();
    }
    let mut mcp = Mcp::start(&project);
    let saved = mcp.save("isTiny ^ self < 3");
    assert!(saved.contains(r#""isError":false"#), "{saved}");
    for k in 0..40 {
        let path = src.join(format!("Line{k}.class.st"));
        std::fs::write(&path, read(&path).replace('\n', "\r\n")).unwrap();
    }
    let before = units_closed(&project);
    mcp.checkpoint();
    assert_eq!(units_closed(&project), before + 1, "the unit closed");
    let info = mcp.call("image_info", "{}");
    assert!(info.contains("\"filesChanged\":null"), "{info}");

    // Nor is one that no build takes a file of another form: no start would come from such a unit.
    let path = src.join("Line7.class.st");
    let text = read(&path);
    std::fs::write(&path, format!("{text}\"and so on")).unwrap();
    let saved = mcp.save("isSmaller ^ self < 2");
    assert!(saved.contains(r#""isError":false"#), "{saved}");
    mcp.checkpoint();
    assert_eq!(units_closed(&project), before + 1, "no unit closes");
    std::fs::write(&path, &text).unwrap();
    mcp.checkpoint();
    assert_eq!(units_closed(&project), before + 2, "the unit closed");
}

#[test]
fn a_removed_class_whose_file_is_deleted_and_a_hand_edit_refuse_only_their_targets() {
    // The review's M1 and J.7 per target (ADR-035 K.6, D140): the file a removal's reply asks to
    // delete, deleted, is no change; a hand edit refuses the calls that write its class alone, no
    // unit closes over it, and the model cannot accept it (D140, K4: the user's approval, WS-MV3).
    let Some(project) = shapes("targets") else {
        return;
    };
    let mut mcp = Mcp::start(&project);
    let header =
        "Class {\n\t#name : #Circle,\n\t#superclass : #IdentityObject,\n\t#category : 'Shapes'\n}";
    let workspace = mcp.workspace();
    let defined = mcp.call(
        "define_class",
        &format!(
            r#"{{"workspace":"{workspace}","package":"Shapes","definition":{},"base":"absent"}}"#,
            quoted(header)
        ),
    );
    assert!(defined.contains(r#""isError":false"#), "{defined}");
    mcp.checkpoint();
    let circle = project.join("src/Shapes/Circle.class.st");
    assert!(circle.is_file());
    let described = mcp.call(
        "describe_class",
        &format!(r#"{{"workspace":"{workspace}","class":"Circle"}}"#),
    );
    let removed = mcp.call(
        "remove_class",
        &format!(
            r#"{{"workspace":"{workspace}","class":"Circle","base":"{}"}}"#,
            base_in(&described).expect("the class's base")
        ),
    );
    assert!(removed.contains(r#""isError":false"#), "{removed}");
    std::fs::remove_file(&circle).unwrap();
    let saved = mcp.save("isTiny ^ self < 3");
    assert!(saved.contains(r#""isError":false"#), "{saved}");
    assert!(!saved.contains("filesChanged"), "{saved}");
    let before = units_closed(&project);
    mcp.checkpoint();
    assert_eq!(units_closed(&project), before + 1, "the unit closed");

    // A hand edit of Square's file: a save of Square refused, one of Integer goes on, reported.
    let square = project.join("src/Shapes/Square.class.st");
    let original = read(&square);
    let mut text = original.clone();
    text.push_str("\n{ #category : #accessing }\nSquare >> byHand [\n\t^ 1\n]\n");
    std::fs::write(&square, text).unwrap();
    let refused = mcp.save_in("Square", "double ^ side * 2", "accessing");
    assert!(refused.contains(r#""isError":true"#), "{refused}");
    assert!(refused.contains("Shapes/Square.class.st"), "{refused}");
    let other = mcp.save("isSmall ^ self < 10");
    assert!(other.contains(r#""isError":false"#), "{other}");
    assert!(other.contains("filesChanged"), "{other}");
    let before = units_closed(&project);
    mcp.checkpoint();
    assert_eq!(
        units_closed(&project),
        before,
        "no unit closes over the hand edit"
    );
    assert!(
        refused.contains("ask"),
        "the refusal asks the user: {refused}"
    );
    assert!(!refused.contains("accept"), "{refused}");
    let accepted = mcp.call("checkpoint", r#"{"accept":true}"#);
    assert!(accepted.contains(r#""isError":true"#), "{accepted}");
    // The file the image's again: the save of Square goes on, and the unit closes.
    std::fs::write(&square, &original).unwrap();
    let after = mcp.save_in("Square", "double ^ side * 2", "accessing");
    assert!(after.contains(r#""isError":false"#), "{after}");
    mcp.checkpoint();
    assert_eq!(units_closed(&project), before + 1, "the unit closed");

    // WS-RJ1's held accept behind WS-MV3's elicitation (K.4 item 6): a client that can be asked
    // asks the user with `accept`; the user's answer, never an argument, closes the unit over the
    // hand edit, which its line names under `accepted`.
    let mut text = read(&square);
    text.push_str("\n{ #category : #accessing }\nSquare >> byHand [\n\t^ 1\n]\n");
    std::fs::write(&square, text).unwrap();
    let before = units_closed(&project);
    let asking = META.replace(
        r#"clientCapabilities":{}"#,
        r#"clientCapabilities":{"elicitation":{}}"#,
    );
    mcp.send(&format!(
        r#"{{"jsonrpc":"2.0","id":900,"method":"tools/call","params":{{"name":"checkpoint","arguments":{{"accept":true}},{asking}}}}}"#
    ));
    let asked = mcp.response(900);
    assert!(
        asked.contains(r#""resultType":"input_required""#),
        "{asked}"
    );
    assert!(asked.contains("Shapes/Square.class.st"), "{asked}");
    let state_of = |reply: &str| {
        reply
            .split(r#""requestState":""#)
            .nth(1)
            .and_then(|rest| rest.split('"').next())
            .expect("a requestState")
            .to_string()
    };
    // Nobody has answered: the same call again, and one with other arguments, close nothing and ask again.
    // After a no the next call asks anew.
    for (id, arguments) in [
        (903, r#"{"accept":true}"#),
        (904, r#"{"accept":true,"label":"mine"}"#),
    ] {
        mcp.send(&format!(
            r#"{{"jsonrpc":"2.0","id":{id},"method":"tools/call","params":{{"name":"checkpoint","arguments":{arguments},{asking}}}}}"#
        ));
        let asked_again = mcp.response(id);
        assert!(
            asked_again.contains(r#""resultType":"input_required""#),
            "{asked_again}"
        );
    }
    let unanswered = state_of(&asked);
    mcp.send(&format!(
        r#"{{"jsonrpc":"2.0","id":905,"method":"tools/call","params":{{"name":"checkpoint","arguments":{{"accept":true}},"requestState":"{unanswered}","inputResponses":{{"approval":{{"action":"accept","content":{{"decision":"keep"}}}}}},{asking}}}}}"#
    ));
    let kept = mcp.response(905);
    assert!(kept.contains("declined"), "{kept}");
    mcp.send(&format!(
        r#"{{"jsonrpc":"2.0","id":906,"method":"tools/call","params":{{"name":"checkpoint","arguments":{{"accept":true}},{asking}}}}}"#
    ));
    let asked = mcp.response(906);
    assert!(
        asked.contains(r#""resultType":"input_required""#),
        "{asked}"
    );
    mcp.call("image_info", "{}");
    assert_eq!(units_closed(&project), before, "nobody has accepted");
    // Bound to the files' contents as the dialog showed them (the review of slice WS-MV3, m2):
    // the same file edited again after the dialog is not what the user accepted, and is asked
    // about again.
    let mut text = read(&square);
    text.push_str("\n{ #category : #accessing }\nSquare >> again [\n\t^ 1\n]\n");
    std::fs::write(&square, text).unwrap();
    let stale = state_of(&asked);
    mcp.send(&format!(
        r#"{{"jsonrpc":"2.0","id":902,"method":"tools/call","params":{{"name":"checkpoint","arguments":{{"accept":true}},"requestState":"{stale}","inputResponses":{{"approval":{{"action":"accept","content":{{"decision":"accept"}}}}}},{asking}}}}}"#
    ));
    let again = mcp.response(902);
    assert!(
        again.contains(r#""resultType":"input_required""#),
        "{again}"
    );
    assert_eq!(units_closed(&project), before, "not what the user accepted");
    let state = state_of(&again);
    mcp.send(&format!(
        r#"{{"jsonrpc":"2.0","id":901,"method":"tools/call","params":{{"name":"checkpoint","arguments":{{"accept":true}},"requestState":"{state}","inputResponses":{{"approval":{{"action":"accept","content":{{"decision":"accept"}}}}}},{asking}}}}}"#
    ));
    let accepted = mcp.response(901);
    assert!(accepted.contains(r#""accept":true"#), "{accepted}");
    mcp.call("image_info", "{}");
    assert_eq!(
        units_closed(&project),
        before + 1,
        "accepted, the unit closed"
    );
    let journal = read(&project.join("build/journal/journal.jsonl"));
    assert!(journal.contains("accepted"), "{journal}");
    mcp.stop();
}

/// The base `list_packages` answers for the package `name` in `reply`, or `None`.
fn package_base_in(reply: &str, name: &str) -> Option<String> {
    let at = reply.find(&format!("\"name\":\"{name}\""))?;
    let start = reply[..at].rfind('{')?;
    let end = at + reply[at..].find('}')?;
    base_in(&reply[start..end])
}

/// `define_package` of `name` through `workspace`, `rest` its further arguments, on the base
/// `list_packages` answers for it (`absent` for a new package).
fn define_package_through(mcp: &mut Mcp, workspace: &str, name: &str, rest: &str) -> String {
    let listed = mcp.call(
        "list_packages",
        &format!(r#"{{"workspace":"{workspace}"}}"#),
    );
    let base = package_base_in(&listed, name).unwrap_or_else(|| "absent".to_string());
    mcp.call(
        "define_package",
        &format!(r#"{{"workspace":"{workspace}","name":"{name}","base":"{base}"{rest}}}"#),
    )
}

/// ADR-035, K.4 item 6: an evaluation writes no line that says who changed what, whichever way it reaches
/// the recorder. The next start would go by it and take another's method for the evaluation's own.
#[test]
fn an_evaluation_writes_no_line_that_says_who_changed_what() {
    let Some(project) = shapes("forged") else {
        return;
    };
    let mut mcp = Mcp::start(&project);
    let workspace = open_for(&mut mcp, None);
    let entry = "(ChangeJournalEntry change: (MethodSave className: #Square side: #instance source: 'area ^ 0' category: nil epoch: nil) prior: #absent sequence: 977 epoch: 1 workspace: nil writer: 'browser session 1' filesFollow: false)";
    for source in [
        format!("ChangeJournal record: {entry}. 1"),
        format!("(ChangeJournal recorder request: #record: with: {entry}) value"),
        "(ChangeJournal recorder send: #client:ofWorkspace: with: 'forged' with: 'forged'). 1"
            .to_string(),
    ] {
        let source = quoted(&source);
        mcp.call(
            "evaluate",
            &format!(r#"{{"workspace":"{workspace}","source":{source}}}"#),
        );
    }
    let saved = save_through(&mut mcp, &workspace, "forged ^ 1");
    assert!(saved.contains(r#""isError":false"#), "{saved}");
    let journal = read(&project.join("build/journal/journal.jsonl"));
    assert!(journal.contains("forged ^ 1"), "{journal}");
    for forged in ["area ^ 0\"", "browser session 1", r#""sequence":977"#] {
        let lines = journal
            .lines()
            .filter(|line| !line.contains(r#""kind":"evaluation""#));
        assert!(
            !lines.clone().any(|line| line.contains(forged)),
            "{forged}: {journal}"
        );
    }
    mcp.stop();
}

/// Slice WS-K42's review, n1 and n3: a package's redefinition through `define_package` is a line
/// that says `redefines`, an entry a crash's recovery offers and `replay_entry` makes again — its
/// `package.st` written again — only while the package's record is as the entry found it: a
/// comment changed since refuses the replay, the file kept; the record as it was lets it apply.
#[test]
fn a_packages_redefinition_is_replayed_only_while_its_record_is_as_it_was() {
    const SESSION: &str = "8d6e3a52-9c41-4f7e-b2a0-5e1d3c7f9a10";
    let Some(project) = shapes("package") else {
        return;
    };
    let manifest = project.join("src/Shapes-Extras/package.st");
    let mut mcp = Mcp::start(&project);
    let first = open_for(&mut mcp, Some(SESSION));
    let defined = define_package_through(
        &mut mcp,
        &first,
        "Shapes-Extras",
        r#","requires":["Kernel-Objects"],"comment":"First.""#,
    );
    assert!(defined.contains(r#""isError":false"#), "{defined}");
    mcp.checkpoint();
    assert!(read(&manifest).contains("\"First.\""));
    let redefined =
        define_package_through(&mut mcp, &first, "Shapes-Extras", r#","comment":"Second.""#);
    assert!(redefined.contains(r#""isError":false"#), "{redefined}");
    assert!(read(&manifest).contains("\"Second.\""));
    let journal = read(&project.join("build/journal/journal.jsonl"));
    assert!(journal.contains(r#""redefines":true"#), "{journal}");
    mcp.kill();

    let mut mcp = Mcp::start(&project);
    let info = mcp.call("image_info", "{}");
    assert!(info.contains(r#""reason":"crash""#), "{info}");
    assert!(read(&manifest).contains("\"First.\""));
    let offered = info
        .split(r#""offered":["#)
        .nth(1)
        .expect("offered entries");
    assert!(offered.contains("Shapes-Extras"), "{offered}");
    let seq = number(offered, "seq").expect("an offered seq");
    let after = open_for(&mut mcp, Some(SESSION));
    let meanwhile = define_package_through(
        &mut mcp,
        &after,
        "Shapes-Extras",
        r#","comment":"Meanwhile.""#,
    );
    assert!(meanwhile.contains(r#""isError":false"#), "{meanwhile}");
    let refused = mcp.call("replay_entry", &format!(r#"{{"seq":{seq}}}"#));
    assert!(refused.contains(r#""outcome":"refused""#), "{refused}");
    assert!(read(&manifest).contains("\"Meanwhile.\""));
    let back = define_package_through(&mut mcp, &after, "Shapes-Extras", r#","comment":"First.""#);
    assert!(back.contains(r#""isError":false"#), "{back}");
    let replayed = mcp.call("replay_entry", &format!(r#"{{"seq":{seq}}}"#));
    assert!(replayed.contains(r#""outcome":"applied""#), "{replayed}");
    assert!(read(&manifest).contains("\"Second.\""));
    mcp.stop();
    let journal = read(&project.join("build/journal/journal.jsonl"));
    let last_change = journal
        .lines()
        .rfind(|l| l.contains(r#""kind":"codeChange""#))
        .unwrap_or("");
    assert!(last_change.contains(r#""redefines":true"#), "{last_change}");
    assert!(last_change.contains("Second."), "{last_change}");
}

/// §28.3, D274: a header change that gives a class a new variable, with the methods that came along,
/// is one journal line. `rewind_image` undoes it, for it rebuilds the image from the files of the
/// unit, whose header has no such variable, and `replay_entry` makes the whole change again: the
/// objects that exist then have the variable, and the files have it and the methods.
#[test]
fn a_new_variable_is_undone_by_a_rewind_and_replayed_with_its_methods() {
    const SESSION: &str = "5b4f3c2d-1e0a-4f9b-8c8d-7e6f5a4b3c21";
    let Some(project) = shapes("variable") else {
        return;
    };
    let file = project.join("src/Shapes/Tag.class.st");
    let header = |variables: &str| {
        format!(
            "Class {{\n\t#name : #Tag,\n\t#superclass : #IdentityObject,\n\t#instVars : [ {variables} ],\n\t#category : 'Shapes'\n}}"
        )
    };
    let define = |mcp: &mut Mcp, workspace: &str, variables: &str, base: &str, methods: &str| {
        mcp.call(
            "define_class",
            &format!(
                r#"{{"workspace":"{workspace}","package":"Shapes","definition":{},"base":"{base}","methods":[{methods}]}}"#,
                quoted(&header(variables))
            ),
        )
    };
    let size = r#"{"side":"instance","source":"size ^ size","category":"accessing"}"#;
    let colour = r#"{"side":"instance","source":"colour ^ colour","category":"accessing"}"#;
    let mut mcp = Mcp::start(&project);
    let workspace = open_for(&mut mcp, Some(SESSION));
    let defined = define(&mut mcp, &workspace, "'size'", "absent", size);
    assert!(defined.contains(r#""isError":false"#), "{defined}");
    mcp.checkpoint();
    let at_unit = read(&file);
    let base = base_in(&defined).expect("the class's base");
    let grown = define(&mut mcp, &workspace, "'size', 'colour'", &base, colour);
    assert!(grown.contains(r#""isError":false"#), "{grown}");
    assert!(grown.contains(r#""variables":["colour"]"#), "{grown}");
    let with_colour = read(&file);
    assert!(with_colour.contains("'colour'"), "{with_colour}");
    assert!(with_colour.contains("Tag >> colour ["), "{with_colour}");
    let journal = read(&project.join("build/journal/journal.jsonl"));
    let line = journal
        .lines()
        .rfind(|l| l.contains(r#""kind":"classUpdate""#))
        .expect("the change's line");
    // The header after it, and what the class was before, its variables among them.
    assert!(line.contains(r#""methods":[{"#), "{line}");
    assert!(line.contains("colour ^ colour"), "{line}");
    assert!(line.contains(r#""prior":""#), "{line}");
    let seq = number(line, "seq").expect("the line's seq");

    let rewound = mcp.call("rewind_image", "{}");
    assert!(rewound.contains(r#""isError":false"#), "{rewound}");
    assert_eq!(read(&file), at_unit);
    let replayed = mcp.call("replay_entry", &format!(r#"{{"seq":{seq}}}"#));
    assert!(replayed.contains(r#""outcome":"applied""#), "{replayed}");
    assert!(replayed.contains(r#""variables":["colour"]"#), "{replayed}");
    assert_eq!(read(&file), with_colour);
    let again = mcp.call("replay_entry", &format!(r#"{{"seq":{seq}}}"#));
    assert!(again.contains(r#""outcome":"skipped""#), "{again}");

    // A change that takes the variable away, when no object had a value in it. Made again where one has, it is refused, for a
    // replay asks nobody, and the sentence says what to call instead, with everything that the call needs.
    mcp.checkpoint();
    let workspace = open_for(&mut mcp, Some(SESSION));
    let tag = format!(r#""workspace":"{workspace}","class":"Tag""#);
    let class = mcp.call("describe_class", &format!("{{{tag}}}"));
    let base = base_in(&class).expect("the class's base");
    let method = mcp.call(
        "method_source",
        &format!(r#"{{{tag},"side":"instance","selector":"colour"}}"#),
    );
    let of_method = base_in(&method).expect("the method's base");
    let none = format!(
        r#"{{"side":"instance","source":"colour ^ nil","category":"accessing","base":"{of_method}"}}"#
    );
    let narrowed = define(&mut mcp, &workspace, "'size'", &base, &none);
    assert!(narrowed.contains(r#""isError":false"#), "{narrowed}");
    let journal = read(&project.join("build/journal/journal.jsonl"));
    let line = journal
        .lines()
        .rfind(|l| l.contains(r#""kind":"classUpdate""#))
        .expect("the change's line");
    let seq = number(line, "seq").expect("the line's seq");
    mcp.call("rewind_image", "{}");
    let workspace = open_for(&mut mcp, Some(SESSION));
    mcp.call(
        "evaluate",
        &format!(
            r#"{{"workspace":"{workspace}","source":"Tag new instVarNamed: 'colour' put: 3; yourself"}}"#
        ),
    );
    let refused = mcp.call("replay_entry", &format!(r#"{{"seq":{seq}}}"#));
    for part in [
        r#""outcome":"refused""#,
        "1 object has a value in `colour`, which would be gone, and a replay can't ask the user",
        r#"Make the change with define_class and \"removed\": {\"colour\": 1}, which asks them"#,
        "#name : #Tag",
        r"(instance):\ncolour ^ nil",
    ] {
        assert!(refused.contains(part), "{part}: {refused}");
    }
    mcp.stop();
}

/// The journal's writer is in the image, its reader in the host, and a start after a crash is where they meet: a key
/// that the one writes and the other doesn't know cuts the journal there, which nobody sees who looks at the
/// written line alone. So every kind of change is made here through the tools, each of its fields
/// written at least once, and the next start reads all of it. The kinds and their fields are the
/// image's own (`PackageManager changeClasses`): a new one fails here until a change with it is among these.
#[test]
fn every_field_of_every_kind_of_change_is_read_by_the_next_start() {
    const SESSION: &str = "5b4f3c2d-1e0a-4f9b-8c8d-7e6f5a4b3c22";
    /// Checked against the image as the change is made, and of no use to a later one: the epoch that a source was
    /// read at, and how many values somebody was told would go. A replay asks anew.
    const NOT_WRITTEN: [(&str, &str); 2] = [("methodSave", "epoch"), ("classUpdate", "removed")];
    let Some(project) = shapes("kinds") else {
        return;
    };
    let header = |variables: &str, category: &str| {
        quoted(&format!(
            "Class {{\n\t#name : #Tag,\n\t#superclass : #IdentityObject,\n\t#instVars : [ {variables} ],\n\t#category : '{category}'\n}}"
        ))
    };
    let method = |source: &str, base: &str| {
        format!(
            r#"{{"side":"instance","source":{},"category":"accessing"{base}}}"#,
            quoted(source)
        )
    };
    let fine = |reply: String| {
        assert!(reply.contains(r#""isError":false"#), "{reply}");
        reply
    };
    let mut mcp = Mcp::start(&project);
    let workspace = open_for(&mut mcp, Some(SESSION));
    let w = format!(r#""workspace":"{workspace}""#);
    let of_method_in = |mcp: &mut Mcp, class: &str, selector: &str| {
        let read = mcp.call(
            "method_source",
            &format!(r#"{{{w},"class":"{class}","side":"instance","selector":"{selector}"}}"#),
        );
        base_in(&read).unwrap_or_else(|| panic!("{read}"))
    };
    let of_method = |mcp: &mut Mcp, selector: &str| of_method_in(mcp, "Tag", selector);
    let of = |mcp: &mut Mcp, class: &str| {
        let read = mcp.call("describe_class", &format!(r#"{{{w},"class":"{class}"}}"#));
        base_in(&read).unwrap_or_else(|| panic!("{read}"))
    };
    let of_class = |mcp: &mut Mcp| of(mcp, "Tag");
    let define = |mcp: &mut Mcp, header: &str, base: &str, rest: &str| {
        fine(mcp.call(
            "define_class",
            &format!(r#"{{{w},"package":"Extra","definition":{header},"base":"{base}"{rest}}}"#),
        ))
    };
    fine(define_package_through(
        &mut mcp,
        &workspace,
        "Extra",
        r#","requires":["Shapes"],"comment":"one more""#,
    ));
    fine(define_package_through(
        &mut mcp,
        &workspace,
        "Extra",
        r#","comment":"said again""#,
    ));
    let first = format!(
        r#","comment":"a tag","methods":[{}]"#,
        method("size ^ size", "")
    );
    define(
        &mut mcp,
        &header("'size', 'owner'", "Extra"),
        "absent",
        &first,
    );
    let base = of_class(&mut mcp);
    define(
        &mut mcp,
        &header("'size', 'owner'", "Extra-Tags"),
        &base,
        r#","comment":"a tag of a thing""#,
    );
    let below =
        quoted("Class {\n\t#name : #Badge,\n\t#superclass : #Tag,\n\t#category : 'Extra'\n}");
    let first = [method("area ^ size * 2", ""), method("half ^ size / 2", "")].join(",");
    define(
        &mut mcp,
        &below,
        "absent",
        &format!(r#","methods":[{first}]"#),
    );
    // Another name, which the methods that use it follow: one comes along, one of the class below too, and
    // one gets the name by itself. Then a variable that goes while another comes.
    let base = of_class(&mut mcp);
    let old = format!(r#","base":"{}""#, of_method(&mut mcp, "size"));
    let of_badge = format!(
        r#","class":"Badge","base":"{}""#,
        of_method_in(&mut mcp, "Badge", "area")
    );
    let follows = format!(
        r#","renamed":{{"size":"width"}},"methods":[{},{}]"#,
        method("size ^ width", &old),
        method("area ^ width * 3", &of_badge)
    );
    define(
        &mut mcp,
        &header("'owner', 'width'", "Extra-Tags"),
        &base,
        &follows,
    );
    let badge = read(&project.join("src/Extra/Badge.class.st"));
    for method in ["area [\n\t^ width * 3", "half [\n\t^ width / 2"] {
        assert!(badge.contains(method), "{badge}");
    }
    let base = of_class(&mut mcp);
    define(
        &mut mcp,
        &header("'width', 'colour'", "Extra-Tags"),
        &base,
        r#","renamed":{}"#,
    );
    // A variable that goes with the value that an object has in it.
    fine(mcp.call(
        "evaluate",
        &format!(r#"{{{w},"source":"Tag new instVarNamed: 'colour' put: 3; yourself"}}"#),
    ));
    let base = of_class(&mut mcp);
    let narrow = header("'width'", "Extra-Tags");
    let asked = mcp.call(
        "define_class",
        &format!(r#"{{{w},"package":"Extra","definition":{narrow},"base":"{base}"}}"#),
    );
    assert!(
        asked.contains("1 object has a value in `colour`") && asked.contains(r#""isError":true"#),
        "{asked}"
    );
    // What Claude knows is no permission: the user is asked, and their yes is what the change is made with.
    let asking = META.replace(
        r#"clientCapabilities":{}"#,
        r#"clientCapabilities":{"elicitation":{}}"#,
    );
    let arguments = format!(
        r#"{{{w},"package":"Extra","definition":{narrow},"base":"{base}","removed":{{"colour":1}}}}"#
    );
    mcp.send(&format!(
        r#"{{"jsonrpc":"2.0","id":900,"method":"tools/call","params":{{"name":"define_class","arguments":{arguments},{asking}}}}}"#
    ));
    let asked = mcp.response(900);
    assert!(
        asked.contains(r#""resultType":"input_required""#)
            && asked.contains("1 object has a value in `colour`, which would be gone"),
        "{asked}"
    );
    let state = asked.split(r#""requestState":""#).nth(1);
    let state = state.and_then(|rest| rest.split('"').next()).unwrap();
    mcp.send(&format!(
        r#"{{"jsonrpc":"2.0","id":901,"method":"tools/call","params":{{"name":"define_class","arguments":{arguments},"requestState":"{state}","inputResponses":{{"approval":{{"action":"accept","content":{{"decision":"replace"}}}}}},{asking}}}}}"#
    ));
    fine(mcp.response(901));
    let base = of_class(&mut mcp);
    define(
        &mut mcp,
        &header("'width', 'colour'", "Extra-Tags"),
        &base,
        "",
    );
    let base = of(&mut mcp, "Badge");
    fine(mcp.call(
        "remove_class",
        &format!(r#"{{{w},"class":"Badge","base":"{base}"}}"#),
    ));
    let base = of_class(&mut mcp);
    define(
        &mut mcp,
        &header("'width', 'colour'", "Extra-Tags"),
        &base,
        r#","newVersion":true"#,
    );
    for (source, category) in [
        ("colour ^ colour", "accessing"),
        ("isWide ^ width > 1", "testing"),
    ] {
        fine(mcp.call(
            "save_method",
            &format!(
                r#"{{{w},"class":"Tag","side":"instance","source":{},"category":"{category}","base":"absent"}}"#,
                quoted(source)
            ),
        ));
    }
    let base = of_method(&mut mcp, "isWide");
    fine(mcp.call(
        "remove_method",
        &format!(r#"{{{w},"class":"Tag","side":"instance","selector":"isWide","base":"{base}"}}"#),
    ));
    let bases = ["colour", "size"].map(|s| format!(r#""{s}":"{}""#, of_method(&mut mcp, s)));
    fine(mcp.call(
        "remove_protocol",
        &format!(
            r#"{{{w},"class":"Tag","side":"instance","protocol":"accessing","bases":{{{}}}}}"#,
            bases.join(",")
        ),
    ));
    // What an evaluation changes: by the package manager, and past it.
    for source in [
        "PackageManager apply: (MethodSave className: #Tag side: #class source: 'new ^ super new' category: #creating epoch: nil). 1",
        "Tag class removeSelector: #new. Smalltalk at: #TagCount put: 3. 2",
        "3 + 4",
    ] {
        fine(mcp.call(
            "evaluate",
            &format!(r#"{{{w},"source":{}}}"#, quoted(source)),
        ));
    }
    let base = of_class(&mut mcp);
    fine(mcp.call(
        "remove_class",
        &format!(r#"{{{w},"class":"Tag","base":"{base}"}}"#),
    ));
    let listed = mcp.call("list_packages", &format!(r#"{{{w}}}"#));
    let base = package_base_in(&listed, "Extra").expect("the package's base");
    fine(mcp.call(
        "remove_package",
        &format!(r#"{{{w},"name":"Extra","base":"{base}"}}"#),
    ));
    // The kinds and the fields that there are: `kind field field …;` for each.
    let fields = fine(mcp.call(
        "evaluate",
        &format!(
            r#"{{{w},"source":{}}}"#,
            quoted(
                "PackageManager changeClasses inject: '<<' into: [ :all :each | \
                 (each allInstanceVariableNames inject: all , each basicNew kind asString into: [ :text :name | \
                 text , ' ' , name asString ]) , ';' ]"
            )
        ),
    ));
    mcp.call("image_info", "{}");
    mcp.kill();
    let journal = read(&project.join("build/journal/journal.jsonl"));
    let changes: Vec<&str> = journal
        .lines()
        .filter(|line| line.contains(r#""kind":"codeChange""#))
        // The change alone: the line has an epoch of its own, for instance.
        .filter_map(|line| line.split(r#""change":"#).nth(1))
        .filter_map(|rest| rest.split(r#","prior":"#).next())
        .collect();
    let fields = fields.split("<<").nth(1).expect("the fields");
    let kinds: Vec<&str> = fields
        .split(';')
        .filter(|kind| kind.contains(' '))
        .collect();
    assert!(kinds.len() >= 7, "{fields}");
    for kind in kinds.iter().filter(|kind| !kind.contains('\'')) {
        let mut names = kind.split(' ');
        let kind = names.next().unwrap();
        let of_kind = format!(r#""kind":"{kind}""#);
        for field in names.filter(|field| !NOT_WRITTEN.contains(&(kind, field))) {
            let key = format!(r#""{field}":"#);
            assert!(
                changes
                    .iter()
                    .any(|line| line.contains(&of_kind) && line.contains(&key)),
                "no change of the kind {kind} has {field} in the journal: make one above"
            );
        }
    }
    assert!(
        journal.contains(r#""renamed":{}"#) && journal.contains(r#""renamed":{"size":"width"}"#)
    );
    assert!(journal.contains(r#""kind":"installed""#), "{journal}");
    assert!(!changes.iter().any(|line| line.contains(r#""removed":"#)));
    let along = changes
        .iter()
        .find(|line| line.contains(r#""renamed":{"size":"width"}"#))
        .expect("the change with a method of a class below");
    assert_eq!(
        along.matches(r#""class":"Badge""#).count(),
        1,
        "the method that came along names its class, and no other: {along}"
    );

    let mut mcp = Mcp::start(&project);
    let info = mcp.call("image_info", "{}");
    assert!(info.contains(r#""reason":"crash""#), "{info}");
    let errors = mcp.stderr();
    assert!(!errors.contains("did not read"), "{errors}");
    assert_eq!(number(&info, "linesSetAside"), Some(0), "{info}");
    assert!(info.contains(r#""setAsideIn":[]"#), "{info}");
    mcp.stop();
}

/// Of two changes of a class the second can't be made again before the first: the refusal names the
/// class and says what to do. And the answer to a rewind says that the objects are gone.
#[test]
fn the_second_of_two_class_changes_is_replayed_after_the_first() {
    const SESSION: &str = "6c5a4d3e-2f1b-4a0c-9d9e-8f7a6b5c4d32";
    let Some(project) = shapes("second") else {
        return;
    };
    let file = project.join("src/Shapes/Tag.class.st");
    let mut mcp = Mcp::start(&project);
    let workspace = open_for(&mut mcp, Some(SESSION));
    let define = |mcp: &mut Mcp, variables: &str, base: &str| {
        let header = format!(
            "Class {{\n\t#name : #Tag,\n\t#superclass : #IdentityObject,\n\t#instVars : [ {variables} ],\n\t#category : 'Shapes'\n}}"
        );
        let defined = mcp.call(
            "define_class",
            &format!(
                r#"{{"workspace":"{workspace}","package":"Shapes","definition":{},"base":"{base}"}}"#,
                quoted(&header)
            ),
        );
        assert!(defined.contains(r#""isError":false"#), "{defined}");
        base_in(&defined).expect("the class's base")
    };
    let base = define(&mut mcp, "'size'", "absent");
    mcp.checkpoint();
    let base = define(&mut mcp, "'size', 'colour'", &base);
    define(&mut mcp, "'size', 'colour', 'weight'", &base);
    let with_both = read(&file);
    let journal = read(&project.join("build/journal/journal.jsonl"));
    let seqs: Vec<_> = journal
        .lines()
        .filter(|l| l.contains(r#""kind":"classUpdate""#))
        .map(|l| number(l, "seq").expect("the line's seq"))
        .collect();
    let [first, second] = seqs[..] else {
        panic!("two changes: {seqs:?}");
    };

    let rewound = mcp.call("rewind_image", "{}");
    assert!(
        rewound.contains("the objects of the image before are gone"),
        "{rewound}"
    );
    let early = mcp.call("replay_entry", &format!(r#"{{"seq":{second}}}"#));
    assert!(early.contains(r#""outcome":"refused""#), "{early}");
    assert!(
        early.contains("the class Tag is not as the change journal's entry found it"),
        "{early}"
    );
    assert!(
        early.contains("Replay the entries before this one that change it first"),
        "{early}"
    );
    assert!(!early.contains("the method changed"), "{early}");
    for seq in [first, second] {
        let replayed = mcp.call("replay_entry", &format!(r#"{{"seq":{seq}}}"#));
        assert!(replayed.contains(r#""outcome":"applied""#), "{replayed}");
    }
    assert_eq!(read(&file), with_both);
    mcp.stop();
}

#[test]
fn a_class_whose_class_side_overrides_name_is_written_recovered_and_replayed_by_its_defined_name() {
    // Slice WS-K43 (ADR-021 C.5, C.6; §28.6.6; D6): a class-side `name` override is legal, and the
    // tools go by the name the class was defined under (`Behavior nameOf:`), never by what `name`
    // answers: `define_class` writes `Tag.class.st` and warns, `describe_class` calls the class
    // not retired, its journal's records name `Tag`, a crash is recovered to its files with the
    // class, the offered save replays onto it, and its override and the class itself are removed
    // through the tools — every write through one Claude Code session's workspaces, so that its
    // code stays its own across the crash (D144).
    const SESSION: &str = "4a3e2b1c-0d9f-4e8a-9b7c-6d5e4f3a2b10";
    let Some(project) = shapes("named") else {
        return;
    };
    let mut mcp = Mcp::start(&project);
    let workspace = open_for(&mut mcp, Some(SESSION));
    let header =
        "Class {\n\t#name : #Tag,\n\t#superclass : #IdentityObject,\n\t#category : 'Shapes'\n}";
    let defined = mcp.call(
        "define_class",
        &format!(
            r#"{{"workspace":"{workspace}","package":"Shapes","definition":{},"base":"absent","methods":[{{"side":"class","source":{},"category":"accessing"}},{{"side":"instance","source":"size ^ 1","category":"accessing"}}]}}"#,
            quoted(header),
            quoted("name ^ 'Label'")
        ),
    );
    assert!(defined.contains(r#""isError":false"#), "{defined}");
    assert!(defined.contains(r#""name":"Tag""#), "{defined}");
    assert!(defined.contains("Tag class >> name overrides"), "{defined}");
    assert!(!defined.contains("no class named"), "{defined}");
    let file = project.join("src/Shapes/Tag.class.st");
    let text = read(&file);
    assert!(text.contains("#name : #Tag"), "{text}");
    assert!(text.contains("Tag class >> name ["), "{text}");
    let described = mcp.call(
        "describe_class",
        &format!(r#"{{"workspace":"{workspace}","class":"Tag"}}"#),
    );
    assert!(described.contains(r#""retired":false"#), "{described}");
    let saved = save_on(&mut mcp, &workspace, "double ^ 2");
    assert!(saved.contains(r#""isError":false"#), "{saved}");
    assert!(read(&file).contains("Tag >> double ["));
    mcp.checkpoint();
    let at_unit = read(&file);
    // Unit 2, never closed: another save, then the crash.
    let again = save_on(&mut mcp, &workspace, "triple ^ 3");
    assert!(again.contains(r#""isError":false"#), "{again}");
    mcp.kill();

    let mut mcp = Mcp::start(&project);
    let info = mcp.call("image_info", "{}");
    assert!(info.contains(r#""reason":"crash""#), "{info}");
    let workspace = open_for(&mut mcp, Some(SESSION));
    assert_eq!(read(&file), at_unit);
    let source = mcp.call(
        "method_source",
        r#"{"class":"Tag","side":"instance","selector":"double"}"#,
    );
    assert!(source.contains(r#""source":"double"#), "{source}");
    assert!(source.contains("^ 2"), "{source}");
    let described = mcp.call("describe_class", r#"{"class":"Tag"}"#);
    assert!(described.contains(r#""retired":false"#), "{described}");
    let offered = info
        .split(r#""offered":["#)
        .nth(1)
        .expect("offered entries");
    let seq = number(offered, "seq").expect("an offered seq");
    assert!(offered.contains("triple"), "{offered}");
    let replayed = mcp.call("replay_entry", &format!(r#"{{"seq":{seq}}}"#));
    assert!(replayed.contains(r#""outcome":"applied""#), "{replayed}");
    assert!(read(&file).contains("Tag >> triple ["));

    // The override removed through the tools, then the class.
    let read_name = mcp.call(
        "method_source",
        &format!(r#"{{"workspace":"{workspace}","class":"Tag","side":"class","selector":"name"}}"#),
    );
    let removed = mcp.call(
        "remove_method",
        &format!(
            r#"{{"workspace":"{workspace}","class":"Tag","side":"class","selector":"name","base":"{}"}}"#,
            base_in(&read_name).expect("the method's base")
        ),
    );
    assert!(removed.contains(r#""isError":false"#), "{removed}");
    assert!(!read(&file).contains("Tag class >> name ["));
    let described = mcp.call(
        "describe_class",
        &format!(r#"{{"workspace":"{workspace}","class":"Tag"}}"#),
    );
    let gone = mcp.call(
        "remove_class",
        &format!(
            r#"{{"workspace":"{workspace}","class":"Tag","base":"{}"}}"#,
            base_in(&described).expect("the class's base")
        ),
    );
    assert!(gone.contains(r#""isError":false"#), "{gone}");
    assert!(gone.contains(r#""retiredReferences":0"#), "{gone}");
    mcp.stop();
    let journal = read(&project.join("build/journal/journal.jsonl"));
    assert!(journal.contains(r#""className":"Tag""#), "{journal}");
    assert!(!journal.contains(r#""className":"Label""#), "{journal}");
}

#[test]
fn a_class_whose_class_side_overrides_its_reflective_protocol_is_written_recovered_and_replayed() {
    // Slice WS-K44 (ADR-021 C.4 to C.6; ADR-035 J.3, J.4; D6): a class side may override any
    // message of the reflective protocol — here `superclass`, `subclasses`, `methodDictionary`,
    // `instanceVariableNames`, `isValueClass`, `addSelector:withMethod:`, `removeSelector:` and
    // `privateBind` at once, each a lie or a swallowed change — and the tools read the class and
    // change its code without a message to it: `define_class` binds it, writes `Tag.class.st`
    // with its own header and warns, `describe_class` describes it, a save is installed and
    // written, a crash is recovered to its files with the class, the offered save replays onto
    // it, a new version is made, the swallowing override and the class are removed, and the
    // journal's records name `Tag` — through one Claude Code session's workspaces (D144).
    const SESSION: &str = "7c1d2e3f-4a5b-4c6d-8e7f-9a0b1c2d3e44";
    let Some(project) = shapes("reflective") else {
        return;
    };
    let mut mcp = Mcp::start(&project);
    let workspace = open_for(&mut mcp, Some(SESSION));
    let header = "Class {\n\t#name : #Tag,\n\t#superclass : #IdentityObject,\n\t#instVars : [ 'label' ],\n\t#category : 'Shapes'\n}";
    let overrides = [
        "superclass ^ nil",
        "subclasses ^ #()",
        "methodDictionary ^ nil",
        "instanceVariableNames ^ #()",
        "isValueClass ^ true",
        "addSelector: aSymbol withMethod: aMethod ^ self",
        "removeSelector: aSymbol ^ self",
        "privateBind ^ self",
    ];
    let mut methods: Vec<String> = overrides
        .iter()
        .map(|source| {
            format!(
                r#"{{"side":"class","source":{},"category":"overriding"}}"#,
                quoted(source)
            )
        })
        .collect();
    methods.push(r#"{"side":"instance","source":"size ^ 1","category":"accessing"}"#.to_string());
    let defined = mcp.call(
        "define_class",
        &format!(
            r#"{{"workspace":"{workspace}","package":"Shapes","definition":{},"base":"absent","methods":[{}]}}"#,
            quoted(header),
            methods.join(",")
        ),
    );
    assert!(defined.contains(r#""isError":false"#), "{defined}");
    assert!(defined.contains(r#""change":"classDefined""#), "{defined}");
    assert!(
        defined.contains("Tag class >> addSelector:withMethod: overrides addSelector:withMethod:"),
        "{defined}"
    );
    assert!(
        defined.contains("only the application's own code sees"),
        "{defined}"
    );
    let file = project.join("src/Shapes/Tag.class.st");
    let text = read(&file);
    assert!(text.contains("#superclass : #IdentityObject"), "{text}");
    assert!(text.contains("'label'"), "{text}");
    assert!(
        text.contains("Tag class >> addSelector: aSymbol withMethod: aMethod ["),
        "{text}"
    );
    let described = mcp.call(
        "describe_class",
        &format!(r#"{{"workspace":"{workspace}","class":"Tag"}}"#),
    );
    assert!(described.contains(r#""isError":false"#), "{described}");
    assert!(described.contains(r#""kind":"identity""#), "{described}");
    assert!(described.contains(r#""retired":false"#), "{described}");
    let saved = save_on(&mut mcp, &workspace, "double ^ 2");
    assert!(saved.contains(r#""isError":false"#), "{saved}");
    assert!(read(&file).contains("Tag >> double ["));
    mcp.checkpoint();
    let at_unit = read(&file);
    // Unit 2, never closed: another save, then the crash.
    let again = save_on(&mut mcp, &workspace, "triple ^ 3");
    assert!(again.contains(r#""isError":false"#), "{again}");
    mcp.kill();

    let mut mcp = Mcp::start(&project);
    let info = mcp.call("image_info", "{}");
    assert!(info.contains(r#""reason":"crash""#), "{info}");
    let workspace = open_for(&mut mcp, Some(SESSION));
    assert_eq!(read(&file), at_unit);
    let source = mcp.call(
        "method_source",
        r#"{"class":"Tag","side":"instance","selector":"double"}"#,
    );
    assert!(source.contains("^ 2"), "{source}");
    let offered = info
        .split(r#""offered":["#)
        .nth(1)
        .expect("offered entries");
    let seq = number(offered, "seq").expect("an offered seq");
    assert!(offered.contains("triple"), "{offered}");
    let replayed = mcp.call("replay_entry", &format!(r#"{{"seq":{seq}}}"#));
    assert!(replayed.contains(r#""outcome":"applied""#), "{replayed}");
    assert!(read(&file).contains("Tag >> triple ["));

    // A new version, then the swallowing override removed through the tools, then the class.
    let described = mcp.call(
        "describe_class",
        &format!(r#"{{"workspace":"{workspace}","class":"Tag"}}"#),
    );
    let versioned = mcp.call(
        "define_class",
        &format!(
            r#"{{"workspace":"{workspace}","package":"Shapes","definition":{},"base":"{}","newVersion":true}}"#,
            quoted(&header.replace("[ 'label' ]", "[ 'label', 'tone' ]")),
            base_in(&described).expect("the class's base")
        ),
    );
    assert!(versioned.contains(r#""isError":false"#), "{versioned}");
    assert!(
        versioned.contains(r#""change":"classVersioned""#),
        "{versioned}"
    );
    assert!(read(&file).contains("'tone'"));
    assert!(read(&file).contains("Tag >> triple ["));
    let read_override = mcp.call(
        "method_source",
        &format!(
            r#"{{"workspace":"{workspace}","class":"Tag","side":"class","selector":"removeSelector:"}}"#
        ),
    );
    let removed = mcp.call(
        "remove_method",
        &format!(
            r#"{{"workspace":"{workspace}","class":"Tag","side":"class","selector":"removeSelector:","base":"{}"}}"#,
            base_in(&read_override).expect("the method's base")
        ),
    );
    assert!(removed.contains(r#""isError":false"#), "{removed}");
    assert!(!read(&file).contains("Tag class >> removeSelector: aSymbol ["));
    let described = mcp.call(
        "describe_class",
        &format!(r#"{{"workspace":"{workspace}","class":"Tag"}}"#),
    );
    let gone = mcp.call(
        "remove_class",
        &format!(
            r#"{{"workspace":"{workspace}","class":"Tag","base":"{}"}}"#,
            base_in(&described).expect("the class's base")
        ),
    );
    assert!(gone.contains(r#""isError":false"#), "{gone}");
    mcp.stop();
    let journal = read(&project.join("build/journal/journal.jsonl"));
    assert!(journal.contains(r#""className":"Tag""#), "{journal}");
    assert!(journal.contains(r#""kind":"classRemoval""#), "{journal}");
}

/// A save on `Tag`'s instance side through the known `workspace` on the base its read answers —
/// the handle passed, never probed (`Mcp::workspace` asks `list_packages` first; the review of
/// slice WS-K43, m3).
fn save_on(mcp: &mut Mcp, workspace: &str, source: &str) -> String {
    let selector = source.split_whitespace().next().unwrap_or("").to_string();
    let read = mcp.call(
        "method_source",
        &format!(
            r#"{{"workspace":"{workspace}","class":"Tag","side":"instance","selector":"{selector}"}}"#
        ),
    );
    let base = base_in(&read).unwrap_or_else(|| "absent".to_string());
    mcp.call(
        "save_method",
        &format!(
            r#"{{"workspace":"{workspace}","class":"Tag","side":"instance","source":{},"category":"accessing","base":"{base}"}}"#,
            quoted(source)
        ),
    )
}

/// A method that is saved in another category goes from one file to another. The process that
/// serves the image ends at each point of the writes (`MANYTALK_TEST_STOP_AT_WRITE`), the next one recovers the files
/// from the journal: the method is in one file, in none never, and the project builds.
#[test]
fn a_process_that_ends_at_any_write_leaves_a_moved_method_in_one_file() {
    if !cfg!(debug_assertions) {
        println!("skipped: the knob is in debug builds alone");
        return;
    }
    for stop in 1..=10 {
        let Some(project) = shapes(&format!("stop-{stop}")) else {
            return;
        };
        let mut command = common::manytalk_command();
        command.env("MANYTALK_TEST_STOP_AT_WRITE", stop.to_string());
        let mut mcp = Mcp::start_from(command, &project, &[]);
        let saved = mcp.save_in("Square", "area\n\t^ side * side", "*Shapes-Tests");
        // Three writes of three points each: the old file as it is, the new one, the old one.
        assert_eq!(
            saved.contains(r#""isError":false"#),
            stop == 10,
            "{stop}: {saved}"
        );
        let source = mcp.call(
            "method_source",
            r#"{"class":"Square","side":"instance","selector":"area"}"#,
        );
        assert!(source.contains("side * side"), "{stop}: {source}");
        assert_eq!(
            mcp.stderr().contains("the process ends"),
            stop < 10,
            "{stop}: {}",
            mcp.stderr()
        );
        let holds = |file: &str| {
            std::fs::read_to_string(project.join("src").join(file))
                .is_ok_and(|text| text.contains("Square >> area ["))
        };
        let files = [
            holds("Shapes/Square.class.st"),
            holds("Shapes-Tests/Square.extension.st"),
        ];
        assert!(files[0] != files[1], "{stop}: {files:?}");
        mcp.stop();
        let built = common::manytalk_command()
            .args(["build", "--project"])
            .arg(&project)
            .arg("--kernel")
            .arg(repo_root().join("corpus"))
            .output()
            .unwrap();
        assert!(
            built.status.success(),
            "{stop}: {}",
            String::from_utf8_lossy(&built.stderr)
        );
        let _ = std::fs::remove_dir_all(&project);
    }
}

/// A method moved into another file, the process killed, and one of the two files edited by hand: the files of a
/// change stay together, the method is in one of them, and the next start builds the project and says which
/// change it was. It did not start, or the method was in no file.
#[test]
fn a_hand_edit_after_a_crash_keeps_the_files_of_its_change() {
    for new_file in [true, false] {
        let Some(project) = shapes(&format!("hand-{new_file}")) else {
            return;
        };
        let old = project.join("src/Shapes/Square.class.st");
        let new = project.join("src/Shapes-Tests/Square.extension.st");
        let mut mcp = Mcp::start(&project);
        let saved = mcp.save_in("Square", "area\n\t^ side * side", "*Shapes-Tests");
        assert!(saved.contains(r#""isError":false"#), "{saved}");
        mcp.kill();
        let (edited, other) = if new_file { (&new, &old) } else { (&old, &new) };
        let text = read(edited);
        let (from, to) = if new_file {
            ("side * side", "side * side * 1")
        } else {
            ("^ true", "^ side = side")
        };
        assert!(text.contains(from), "{text}");
        std::fs::write(edited, text.replace(from, to)).unwrap();
        let (edited, other) = (read(edited), read(other));
        let mut mcp = Mcp::start(&project);
        let info = mcp.call("image_info", "{}");
        assert!(
            info.contains("Square >> area saved in *Shapes-Tests"),
            "{info}"
        );
        let files = [read(&old), read(&new)];
        assert_eq!(
            files,
            if new_file {
                [other.clone(), edited.clone()]
            } else {
                [edited.clone(), other.clone()]
            }
        );
        assert!(!files[0].contains("Square >> area [") && files[1].contains("Square >> area ["));
        mcp.stop();
        let _ = std::fs::remove_dir_all(&project);
    }
}

/// `image_info` and `checkpoint` name what the files lack since a write failed, and the clean stop writes it or names
/// it on standard error.
#[test]
fn what_the_files_lack_is_named_until_it_is_written() {
    let Some(project) = shapes("owed") else {
        return;
    };
    let mut mcp = Mcp::start(&project);
    let record = project.join("src/Shapes-Tests/package.st");
    let text = read(&record);
    let workspace = mcp.workspace();
    std::fs::remove_file(&record).unwrap();
    let save = |mcp: &mut Mcp, selector: &str| {
        mcp.call(
            "save_method",
            &format!(
                r#"{{"workspace":"{workspace}","class":"Square","side":"instance","source":"{selector} ^ 1","category":"*Shapes-Tests","base":"absent"}}"#
            ),
        )
    };
    let saved = save(&mut mcp, "late");
    assert!(saved.contains("its folder has no package.st"), "{saved}");
    let info = mcp.call("image_info", "{}");
    assert!(
        info.contains(r#""writesOwed":["Square >> late"]"#),
        "{info}"
    );
    let checkpoint = mcp.call("checkpoint", "{}");
    assert!(
        checkpoint.contains("Saved, and not in the files: Square >> late. The image alone has it"),
        "{checkpoint}"
    );
    std::fs::write(&record, text).unwrap();
    let checkpoint = mcp.call("checkpoint", "{}");
    assert!(checkpoint.contains(r#""content":[]"#), "{checkpoint}");
    let file = project.join("src/Shapes-Tests/Square.extension.st");
    assert!(read(&file).contains("Square >> late ["));
    let info = mcp.call("image_info", "{}");
    assert!(info.contains(r#""writesOwed":[]"#), "{info}");
    std::fs::remove_file(&record).unwrap();
    let saved = save(&mut mcp, "later");
    assert!(saved.contains("its folder has no package.st"), "{saved}");
    let said = mcp.stop();
    assert!(
        said.contains("The files do not have as the image had it: Square >> later"),
        "{said}"
    );
    let _ = std::fs::remove_dir_all(&project);
}
