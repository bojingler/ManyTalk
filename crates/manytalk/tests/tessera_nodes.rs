//! TESSERA across processes, milestone TM3's harness (the branch's decision T30; ADR-T01's TM3
//! notes): `manytalk` processes started as TM3's nodes are — `run --project tessera --kernel
//! corpus --build-dir <dir> --no-step-limit --eval …` (H12, T28) — that talk over loopback
//! connections (H4) in frames of the project's `Tessera-Net`. The first case is decision T21's
//! moment, two processes exchanging a request: one serves TESSERA §1.2's example home
//! (`TesseraNodeExample serveStock:port:`, on a port the system chooses, which it announces on
//! standard output), the other is its caller (`TesseraNodeExample exchangeWithPort:`, granted the
//! announced port with `run --connect <port>`, decision T32), which asks
//! the node's facts and a session, replenishes the stock under one key, retries the key and reads
//! the count: the request runs once, its retry is answered from the record with the same receipt
//! (§1.4), the read follows it (§2.3). The server is stopped by `SIGTERM`, as a node is.
//!
//! The second case is TM3's gate, TESSERA §8's decisive case across processes. Three node
//! processes (`TesseraNodeMain`, slice 3c), each over a data directory of its own (H5), elect a
//! leader over loopback and open the example's home on it, under the leases of fencing mechanism
//! 3 (§6.4.3; TM4's slice 4f4) that a fourth process, the identity authority's
//! (`TesseraAuthorityMain`), grants them: every node builds its home's configuration from the
//! deployment's facts the authority answers, holds its voter's lease from it (20 s, the branch's
//! decision T39) and relays its callers' sessions to it. A caller in a fifth process
//! (`TesseraNodeCaller`) runs two phases, and the harness kills and restarts nodes on its lines:
//! - phase 1: a request under one key commits at the leader, whose process is killed
//!   (`SIGKILL`: a crash); the caller's retry of the key at the nodes that remain is answered from
//!   the record with the same receipt, the count read once (§1.4, §2.1, §2.2); the killed node
//!   restarts over its files and its replica holds the home again;
//! - phase 2: a sale is sent to the leader and its reply lost (§8), and the leader is killed at
//!   once, before, during or after the sale's commit and application, wherever the signal falls;
//!   the retry sells once, a second buyer takes the last item, a third finds the stock sold out.
//!
//! The caller writes the run as a history in the format of `tessera/docs/history-format.md`: its
//! invocations, replies and lost replies in the order it saw them, then the group's committed
//! log as a node gives it. The checker written apart from the implementation
//! (`crates/mt-conformance/tests/tessera_support`, the branch's decision T27) must accept it.
//! Standard library only (ADR-007). Unix only: the processes are stopped by signals.

#![cfg(unix)]

mod common;

/// The checker of TESSERA's gate histories, shared with `mt-conformance`'s `tessera_oracle.rs`.
#[path = "../../mt-conformance/tests/tessera_support/mod.rs"]
mod tessera_support;

use std::collections::BTreeSet;
use std::fs::OpenOptions;
use std::io::BufRead;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{Receiver, Sender};
use std::time::{Duration, Instant};

/// The tag of the identity authority's lines (the nodes' are 1 to 3, the caller's 0).
const AUTHORITY: usize = 4;

/// A gate run's scaled lease in milliseconds (the branch's decision T39): 20 s, a margin of 10 s.
const LEASE_MILLIS: u64 = 20_000;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The kernel's corpus and the TESSERA project, `None` (the test skipped) without them.
fn roots() -> Option<(PathBuf, PathBuf)> {
    let corpus = repo_root().join("corpus");
    let tessera = repo_root().join("tessera");
    if corpus.is_dir() && tessera.join("project.st").is_file() {
        Some((
            corpus.canonicalize().unwrap(),
            tessera.canonicalize().unwrap(),
        ))
    } else {
        println!("skipped: no corpus or no tessera project");
        None
    }
}

/// A fresh scratch directory for `name`.
fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("manytalk-tessera-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir.canonicalize().unwrap()
}

/// `manytalk run --project <tessera> --kernel <corpus> --build-dir <dir>` and `more`.
fn node(tessera: &Path, corpus: &Path, dir: &Path, more: &[&str]) -> Command {
    let mut command = common::manytalk_command();
    command
        .args([
            "run",
            "--project",
            tessera.to_str().unwrap(),
            "--kernel",
            corpus.to_str().unwrap(),
            "--build-dir",
            dir.to_str().unwrap(),
        ])
        .args(more);
    command
}

/// Stops a node with `SIGTERM` and waits for it, at most ten seconds.
fn stop(mut child: Child) -> std::process::ExitStatus {
    let killed = Command::new("/bin/kill")
        .arg("-TERM")
        .arg(child.id().to_string())
        .status()
        .unwrap();
    assert!(killed.success());
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        if let Some(status) = child.try_wait().unwrap() {
            return status;
        }
        if Instant::now() > deadline {
            let _ = child.kill();
            panic!("SIGTERM did not stop the node");
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Decision T21's moment: a caller in one process and a home served in another exchange a
/// request, its retry and a read over a loopback connection.
#[test]
fn two_processes_exchange_a_request() {
    use std::os::unix::process::ExitStatusExt;
    let Some((corpus, tessera)) = roots() else {
        return;
    };
    let dir = scratch("exchange");
    let mut server = node(
        &tessera,
        &corpus,
        &dir.join("server"),
        &[
            "--no-step-limit",
            "--eval",
            "TesseraNodeExample serveStock: 0 port: 0",
        ],
    )
    .stdout(Stdio::piped())
    .stderr(Stdio::piped())
    .spawn()
    .expect("the manytalk binary runs");
    let (lines, received) = std::sync::mpsc::channel();
    let out = server.stdout.take().unwrap();
    std::thread::spawn(move || {
        for line in std::io::BufReader::new(out).lines() {
            let Ok(line) = line else { break };
            if lines.send(line).is_err() {
                break;
            }
        }
    });
    // The server builds its image first (a debug build takes a while), then announces its port.
    let announced = received.recv_timeout(Duration::from_secs(300));
    let port = match announced
        .as_deref()
        .ok()
        .and_then(|line| line.strip_prefix("tessera node listening on "))
    {
        Some(port) => port.trim().to_string(),
        None => {
            let _ = server.kill();
            let output = server.wait_with_output().unwrap();
            panic!(
                "the server announced no port: {announced:?}\n{}",
                String::from_utf8_lossy(&output.stderr)
            );
        }
    };
    let exchange = format!("TesseraNodeExample exchangeWithPort: {port}");
    // The caller is granted the server's port (the branch's decision T32): without the grant its
    // connect would be refused, the port being no listener of its own.
    let caller = node(
        &tessera,
        &corpus,
        &dir.join("caller"),
        &["--connect", &port, "--eval", &exchange],
    )
    .output()
    .expect("the manytalk binary runs");
    let status = stop(server);
    let printed = String::from_utf8_lossy(&caller.stdout);
    assert!(
        caller.status.success(),
        "the caller failed: {printed}\n{}",
        String::from_utf8_lossy(&caller.stderr)
    );
    assert!(
        printed.contains("'committed 2; retry same receipt true; read 2'"),
        "the caller's line: {printed}"
    );
    assert_eq!(status.signal(), Some(15), "the server: {status:?}");
    for name in ["server", "caller"] {
        assert!(
            dir.join(name).join("Tessera.mtimage").is_file(),
            "the {name} built its own image"
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// Free loopback ports, each found by binding port 0; all are held until every one is known, then
/// released. Another program taking one in between fails the test, never passes it wrongly.
fn free_ports(count: usize) -> Vec<u16> {
    let held: Vec<std::net::TcpListener> = (0..count)
        .map(|_| std::net::TcpListener::bind("127.0.0.1:0").expect("a loopback port"))
        .collect();
    held.iter()
        .map(|listener| listener.local_addr().expect("its address").port())
        .collect()
}

/// Ports as a ManyTalk literal array, `#(7401 7402 7403)`.
fn literal(ports: &[u16]) -> String {
    let names: Vec<String> = ports.iter().map(u16::to_string).collect();
    format!("#({})", names.join(" "))
}

/// Sends every line `child` writes on standard output to `lines`, tagged with `tag`.
fn forward_lines(child: &mut Child, tag: usize, lines: &Sender<(usize, String)>) {
    let out = child.stdout.take().expect("piped standard output");
    let lines = lines.clone();
    std::thread::spawn(move || {
        for line in std::io::BufReader::new(out).lines() {
            let Ok(line) = line else { break };
            if lines.send((tag, line)).is_err() {
                break;
            }
        }
    });
}

/// Standard error of a process, appended to `<dir>/<name>.err` for the failure's message.
fn error_file(dir: &Path, name: &str) -> Stdio {
    let file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join(format!("{name}.err")))
        .expect("a file for standard error");
    Stdio::from(file)
}

/// The processes of a test, killed when it ends however it ends, so that none outlives it.
struct Processes(Vec<Option<Child>>);

impl Drop for Processes {
    fn drop(&mut self) {
        for child in self.0.iter_mut().flatten() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

/// The first line `wanted` accepts within `limit`, as `(tag, line)`; every line read is kept in
/// `seen`, for the failure's message.
fn wait_for_line(
    received: &Receiver<(usize, String)>,
    limit: Duration,
    seen: &mut Vec<String>,
    wanted: impl Fn(usize, &str) -> bool,
) -> Option<(usize, String)> {
    let deadline = Instant::now() + limit;
    loop {
        let left = deadline.checked_duration_since(Instant::now())?;
        let (tag, line) = received.recv_timeout(left).ok()?;
        seen.push(format!("{tag}: {line}"));
        if wanted(tag, &line) {
            return Some((tag, line));
        }
    }
}

/// The ports of a run: the nodes' peer ports and client ports, by node id, and the identity
/// authority's port.
type Ports<'a> = (&'a [u16], &'a [u16], u16);

/// Starts the identity authority's process (TM4's slice 4f4) as a deployment starts it: a build
/// directory and a data directory of its own under `dir`, listening on `port`, its lines tagged
/// `AUTHORITY`. Its journal is in its data directory, so that a restart replays it.
fn start_authority(
    tessera: &Path,
    corpus: &Path,
    dir: &Path,
    port: u16,
    lines: &Sender<(usize, String)>,
) -> Child {
    let data = dir.join("authority-data");
    let eval = format!(
        "TesseraAuthorityMain runAuthority: {port} deployment: 'tessera-tm3' voters: 3 \
         leaseMillis: {LEASE_MILLIS}"
    );
    let more = [
        "--no-step-limit",
        "--data-dir",
        data.to_str().unwrap(),
        "--eval",
        &eval,
    ];
    let mut child = node(tessera, corpus, &dir.join("authority"), &more)
        .stdout(Stdio::piped())
        .stderr(error_file(dir, "authority"))
        .spawn()
        .expect("the manytalk binary runs");
    forward_lines(&mut child, AUTHORITY, lines);
    child
}

/// Starts node `id` (1 to 3) of the group, as a deployment starts it: a build directory and a data
/// directory of its own under `dir`, granted the other nodes' peer ports and the identity
/// authority's port (T32).
fn start_node(
    tessera: &Path,
    corpus: &Path,
    dir: &Path,
    id: usize,
    ports: Ports,
    lines: &Sender<(usize, String)>,
) -> Child {
    let (peers, clients, authority) = ports;
    let data = dir.join(format!("node{id}-data"));
    let mut more = vec![
        "--no-step-limit".to_string(),
        "--data-dir".to_string(),
        data.to_str().unwrap().to_string(),
    ];
    for (index, port) in peers.iter().enumerate() {
        if index + 1 != id {
            more.push("--connect".to_string());
            more.push(port.to_string());
        }
    }
    more.push("--connect".to_string());
    more.push(authority.to_string());
    more.push("--eval".to_string());
    more.push(format!(
        "TesseraNodeMain runNode: {id} peerPorts: {} clientPorts: {} authorityPort: {authority} \
         deployment: 'tessera-tm3' root: #TesseraStock classes: #(#TesseraStock)",
        literal(peers),
        literal(clients)
    ));
    let more: Vec<&str> = more.iter().map(String::as_str).collect();
    let mut child = node(tessera, corpus, &dir.join(format!("node{id}")), &more)
        .stdout(Stdio::piped())
        .stderr(error_file(dir, &format!("node{id}")))
        .spawn()
        .expect("the manytalk binary runs");
    forward_lines(&mut child, id, lines);
    child
}

/// Every process's standard error under `dir` (`<name>.err`), for a failure's message: a node that
/// ended on an error says why there.
fn errors(dir: &Path) -> String {
    let mut names: Vec<PathBuf> = std::fs::read_dir(dir)
        .map(|entries| entries.flatten().map(|entry| entry.path()).collect())
        .unwrap_or_default();
    names.retain(|path| path.extension().is_some_and(|extension| extension == "err"));
    names.sort();
    names
        .iter()
        .map(|path| {
            let text = std::fs::read_to_string(path).unwrap_or_default();
            format!("--- {}\n{text}", path.display())
        })
        .collect()
}

/// Waits until node `id` says it is ready.
fn wait_until_ready(
    received: &Receiver<(usize, String)>,
    seen: &mut Vec<String>,
    id: usize,
) -> bool {
    let ready = format!("tessera node {id} ready");
    wait_for_line(received, Duration::from_secs(300), seen, |tag, line| {
        tag == id && line.trim() == ready
    })
    .is_some()
}

/// The history the caller wrote, tagged 0 in `seen`, between a line `>>> tessera-history <name>`
/// and a line `<<< tessera-history`: its name and its lines.
fn caller_history(seen: &[String]) -> Option<(String, Vec<String>)> {
    let mut name = None;
    let mut lines = Vec::new();
    for entry in seen {
        let Some(line) = entry.strip_prefix("0: ") else {
            continue;
        };
        if let Some(rest) = line.strip_prefix(">>> tessera-history ") {
            name = Some(rest.trim().to_string());
            lines.clear();
        } else if line.trim() == "<<< tessera-history" {
            return name.map(|name| (name, lines));
        } else if name.is_some() {
            lines.push(line.to_string());
        }
    }
    None
}

/// The node id at the end of `line` after `prefix` (`committed at node 2`), checked to be one of
/// the group's three.
fn node_after(line: &str, prefix: &str) -> usize {
    let id: usize = line[prefix.len()..].trim().parse().expect("a node id");
    assert!((1..=3).contains(&id), "{line}");
    id
}

/// Kills node `id`'s process (`SIGKILL`: a crash) and waits for its end.
fn kill_node(processes: &mut Processes, id: usize) {
    let mut ended = processes.0[id - 1].take().expect("the node runs");
    ended.kill().expect("SIGKILL");
    ended.wait().expect("the node ends");
}

/// Restarts node `id` over its data directory and waits until it says it is ready.
fn restart_node(
    run: (&Path, &Path, &Path),
    id: usize,
    ports: Ports,
    processes: &mut Processes,
    lines: &Sender<(usize, String)>,
    received: &Receiver<(usize, String)>,
    seen: &mut Vec<String>,
) {
    let (tessera, corpus, dir) = run;
    let child = start_node(tessera, corpus, dir, id, ports, lines);
    processes.0[id - 1] = Some(child);
    assert!(
        wait_until_ready(received, seen, id),
        "node {id} did not restart: {seen:#?}\n{}",
        errors(dir)
    );
}

/// TM3's gate, TESSERA §8's decisive case across processes (the module's second case), in two
/// phases on the caller's lines. Phase 1: a request commits at the leader A, A is killed, and the
/// retry under the same key is answered from the record with the same receipt; A restarts over
/// its files. Phase 2: a sale is sent to the leader X and its reply lost, X is killed at once —
/// before, during or after the sale's commit and application —, the retry sells once, a second
/// buyer takes the last item and a third finds the stock sold out. The checker accepts the run's
/// history, and X comes back over its files.
#[test]
fn a_request_runs_once_across_the_end_of_its_leader() {
    let Some((corpus, tessera)) = roots() else {
        return;
    };
    let dir = scratch("group");
    let ports = free_ports(7);
    let (peers, rest) = ports.split_at(3);
    let (clients, authority) = rest.split_at(3);
    let ports: Ports = (peers, clients, authority[0]);
    let (lines, received) = std::sync::mpsc::channel();
    let mut seen = Vec::new();
    let mut processes = Processes(Vec::new());
    for id in 1..=3 {
        let child = start_node(&tessera, &corpus, &dir, id, ports, &lines);
        processes.0.push(Some(child));
    }
    let child = start_authority(&tessera, &corpus, &dir, authority[0], &lines);
    processes.0.push(Some(child));
    // The authority and the nodes build their images side by side and say they are ready in any
    // order; a node asks the authority for the deployment's facts until it answers.
    let mut ready = BTreeSet::new();
    while ready.len() < 4 {
        let said = wait_for_line(
            &received,
            Duration::from_secs(300),
            &mut seen,
            |tag, line| {
                let line = line.trim();
                (tag == AUTHORITY && line == "tessera authority ready")
                    || line == format!("tessera node {tag} ready")
            },
        );
        let Some((id, _)) = said else {
            panic!(
                "the processes did not all start: {seen:#?}\n{}",
                errors(&dir)
            );
        };
        ready.insert(id);
    }
    if let Some(lease) = seen
        .iter()
        .find_map(|entry| entry.strip_prefix(&format!("{AUTHORITY}: tessera authority lease ")))
    {
        println!("the authority's lease {lease}");
    }
    // The caller, tagged 0, granted the three client ports.
    let mut more = Vec::new();
    for port in clients {
        more.push("--connect".to_string());
        more.push(port.to_string());
    }
    more.push("--eval".to_string());
    more.push(format!(
        "TesseraNodeCaller decisiveCaseWithPorts: {} deployment: 'tessera-tm3' \
         root: #TesseraStock classes: #(#TesseraStock)",
        literal(clients)
    ));
    let more: Vec<&str> = more.iter().map(String::as_str).collect();
    let mut caller = node(&tessera, &corpus, &dir.join("caller"), &more)
        .stdout(Stdio::piped())
        .stderr(error_file(&dir, "caller"))
        .spawn()
        .expect("the manytalk binary runs");
    forward_lines(&mut caller, 0, &lines);
    processes.0.push(Some(caller));
    // Phase 1: the leader's process crashes after the commit.
    let Some((_, committed)) = wait_for_line(
        &received,
        Duration::from_secs(300),
        &mut seen,
        |tag, line| tag == 0 && line.starts_with("committed at node "),
    ) else {
        panic!("the caller committed nothing: {seen:#?}\n{}", errors(&dir));
    };
    let first = node_after(&committed, "committed at node ");
    kill_node(&mut processes, first);
    let Some((_, phase1)) = wait_for_line(
        &received,
        Duration::from_secs(180),
        &mut seen,
        |tag, line| tag == 0 && line.starts_with("phase 1: "),
    ) else {
        panic!(
            "the caller's retry was not answered: {seen:#?}\n{}",
            errors(&dir)
        );
    };
    assert!(
        phase1.starts_with(&format!("phase 1: leader {first} ended; retry at node "))
            && phase1.ends_with(": committed, same receipt true; read 2"),
        "the caller's line: {phase1}\n{seen:#?}\n{}",
        errors(&dir)
    );
    println!("the caller, {phase1}");
    // The node that ended restarts over its data directory; the caller waits for its replica.
    let run = (tessera.as_path(), corpus.as_path(), dir.as_path());
    restart_node(
        run,
        first,
        ports,
        &mut processes,
        &lines,
        &received,
        &mut seen,
    );
    // Phase 2: a sale's reply is lost and its leader killed at once.
    let Some((_, sent)) = wait_for_line(
        &received,
        Duration::from_secs(300),
        &mut seen,
        |tag, line| tag == 0 && line.starts_with("sent at node "),
    ) else {
        panic!("the caller sent no sale: {seen:#?}\n{}", errors(&dir));
    };
    let second = node_after(&sent, "sent at node ");
    kill_node(&mut processes, second);
    let Some((_, answer)) = wait_for_line(
        &received,
        Duration::from_secs(300),
        &mut seen,
        |tag, line| tag == 0 && line.contains("'phase 2: "),
    ) else {
        panic!(
            "the caller's sale was not answered: {seen:#?}\n{}",
            errors(&dir)
        );
    };
    assert!(
        answer.contains(&format!(
            "'phase 2: leader {second} ended after a lost reply; retry at node "
        )) && answer.contains(": committed 1; bob committed 0; carol rejected; read 0'"),
        "the caller's line: {answer}\n{seen:#?}\n{}",
        errors(&dir)
    );
    println!("the caller, {}", answer.trim().trim_matches('\''));
    // The run's history (T27): the checker finds one serial history in which every answer the
    // caller received stands, computed again from the operations over the committed log.
    let Some((name, history)) = caller_history(&seen) else {
        panic!("the caller wrote no history: {seen:#?}\n{}", errors(&dir));
    };
    let file = dir.join(format!("{name}.jsonl"));
    std::fs::write(&file, history.join("\n") + "\n").expect("the history is written");
    match tessera_support::check_file(&file) {
        Ok(verdict) if verdict.accepted() => {
            let verdict = verdict.to_string();
            println!(
                "the checker: {} ({} lines)",
                verdict.trim_end(),
                history.len()
            )
        }
        Ok(verdict) => panic!(
            "the checker rejects the run's history: {verdict}\n{}",
            history.join("\n")
        ),
        Err(error) => panic!("the run's history does not read: {error}"),
    }
    // The second node that ended restarts too, and its replica holds the home again.
    restart_node(
        run,
        second,
        ports,
        &mut processes,
        &lines,
        &received,
        &mut seen,
    );
    let port = clients[second - 1].to_string();
    let ask = format!("TesseraNodeCaller rootAtPort: {port} within: 120000");
    let again = node(
        &tessera,
        &corpus,
        &dir.join("caller"),
        &["--connect", &port, "--eval", &ask],
    )
    .output()
    .expect("the manytalk binary runs");
    let printed = String::from_utf8_lossy(&again.stdout);
    assert!(
        printed.contains(&format!("'root known at port {port}'")),
        "the restarted node: {printed}\n{}\n{seen:#?}\n{}",
        String::from_utf8_lossy(&again.stderr),
        errors(&dir)
    );
    drop(processes);
    let _ = std::fs::remove_dir_all(&dir);
}
