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
//! The third case is the identity authority's outages across processes (TM4's slice 4f4, §7.2
//! L2381–L2385): the same group under 20 s leases, a caller committing a new request every 100 ms
//! and asking for a session every 2 s, while the harness kills the authority for 5 s, for 30 s,
//! and with every node, the nodes started again from the deployment's facts they keep.
//!
//! The last case is TM5's staging across processes (slice 5i3, the branch's decision T52): a
//! deployment of two homes in one group, a replica of each on each of the three nodes; requests
//! at the second home that declare for reading an object of the first, unpublished there, or of a
//! home never issued are staged on the leader's node (fetched, observed, looked up at the
//! authority's process) and commit, one of them through a lost reply and its leader's crash.
//!
//! The drain case is TM6's slice 6k2, §7.3's drain test across processes (L2485–L2493): the
//! three nodes dispatch the example home's outbox to the non-production journal's process
//! (`TesseraJournalMain`, a test journal and an idempotent test recipient over a data directory
//! of its own) under an outbox quota of two items; a sale's item drains, the harness kills the
//! journal's process, sales are admitted until one is refused `NotAdmitted(OutboxBacklogExceeded)`
//! while a mutation without effects, a retry and a read go on, and the harness starts the journal
//! again over its records: the items drain and the refused key commits.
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

/// The tag of the non-production journal's lines (TM6's slice 6k2).
const JOURNAL: usize = 5;

/// The outbox quota of the drain case, in bytes, for the home and its group alike: a sale's item
/// is charged 168 bytes, so two pending items fit and a third is refused (TM6's slice 6k2).
const DRAIN_QUOTA: u64 = 420;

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

/// The process `name` under `dir`: built from the project into `<dir>/<name>` (`node`), or, when
/// `built`, started again from the image that build left there (`run --image`), which takes the
/// same runtime options and needs no build.
fn launch(
    tessera: &Path,
    corpus: &Path,
    dir: &Path,
    name: &str,
    built: bool,
    more: &[&str],
) -> Command {
    if !built {
        return node(tessera, corpus, &dir.join(name), more);
    }
    let image = dir.join(name).join("Tessera.mtimage");
    let mut command = common::manytalk_command();
    command
        .args(["run", "--image", image.to_str().unwrap()])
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
    with_fresh_ports_on_a_taken_port("exchange", |dir| {
        let dir = dir.to_path_buf();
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
        // The caller is granted the server's port (the branch's decision T32): without the grant
        // its connect would be refused, the port being no listener of its own.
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
    });
}

/// `count` loopback ports free now, for the processes started next: drawn from 20000 to 31999,
/// below the ephemeral ranges of macOS (49152 on) and Linux (32768 on), whose ports a machine gives
/// to the outgoing connections its processes open. A port that binding port 0 chose and let go
/// lies in that range, and on a loaded machine another process's connection took one before the
/// node it was chosen for listened on it ("cannot listen", in a full check of 2026-12-17). Each
/// port drawn is bound once to see it free, and none is given out twice in this process, whose
/// cases run side by side.
fn free_ports(count: usize) -> Vec<u16> {
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicU64, Ordering};
    static GIVEN: Mutex<BTreeSet<u16>> = Mutex::new(BTreeSet::new());
    static DRAWS: AtomicU64 = AtomicU64::new(0);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_nanos() as u64);
    let seed = nanos ^ (u64::from(std::process::id()) << 32);
    let mut given = GIVEN
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let mut ports = Vec::with_capacity(count);
    for _ in 0..100_000 {
        if ports.len() == count {
            break;
        }
        // splitmix64 over the seed and the draw's number: a spread of ports, std alone (ADR-007)
        let mut x = seed.wrapping_add(
            DRAWS
                .fetch_add(1, Ordering::Relaxed)
                .wrapping_mul(0x9E37_79B9_7F4A_7C15),
        );
        x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        x ^= x >> 31;
        let port = 20_000 + (x % 12_000) as u16;
        if !given.contains(&port) && std::net::TcpListener::bind(("127.0.0.1", port)).is_ok() {
            given.insert(port);
            ports.push(port);
        }
    }
    assert_eq!(
        ports.len(),
        count,
        "free loopback ports from 20000 to 31999"
    );
    ports
}

/// Runs a case of this module in a fresh scratch directory named after `name`. Its processes
/// listen on ports that `free_ports` chose, and such a port may be taken by another process before
/// the one it was chosen for listens on it: the test binaries run side by side, and a node builds
/// its image first (a full check of 2026-12-18 on a second build machine, a node's client port in
/// `staging_across_homes`). That process then ends saying it cannot listen, and the case fails. A
/// run that fails so runs again on fresh ports, in a fresh directory, at most three times in all;
/// a failure of any other kind is the case's own, and stands.
fn with_fresh_ports_on_a_taken_port(name: &str, case: impl Fn(&Path)) {
    for attempt in 1..=3 {
        let dir = scratch(name);
        let run = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| case(&dir)));
        let Err(failure) = run else {
            return;
        };
        if attempt < 3 && errors(&dir).contains("cannot listen") {
            println!("a port was taken before its process listened; the case runs again");
            continue;
        }
        std::panic::resume_unwind(failure);
    }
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

/// How a node starts: built from the project or from the image its first start built (`launch`),
/// with a gate run's scaled intervals (`{ tickMicros. retireMicros. inclusionLagMicros }` as
/// a literal array) or the profile's, and with one home, the example's stock, or the replicas of
/// the deployment's homes a literal array names (`{ rootName. classNames }` each, TM5's slice 5i1),
/// and, for the example's one home, dispatching its outbox to the non-production journal's process
/// on a port under an outbox quota (`journalPort:outboxQuota:`, TM6's slice 6k2).
#[derive(Clone, Copy)]
struct Start<'a> {
    built: bool,
    scaled: Option<&'a str>,
    homes: Option<&'a str>,
    dispatch: Option<(u16, u64)>,
}

/// A first start with the profile's intervals.
const FIRST: Start<'static> = Start {
    built: false,
    scaled: None,
    homes: None,
    dispatch: None,
};

/// Starts the identity authority's process (TM4's slice 4f4) as a deployment starts it: a build
/// directory and a data directory of its own under `dir`, listening on `port`, its lines tagged
/// `AUTHORITY`. Its journal is in its data directory, so that a restart replays it; `built`
/// starts it again from the image its first start built (`launch`).
fn start_authority(
    tessera: &Path,
    corpus: &Path,
    dir: &Path,
    port: u16,
    built: bool,
    lines: &Sender<(usize, String)>,
) -> Child {
    start_authority_of(tessera, corpus, dir, (port, 1), built, lines)
}

/// Starts the identity authority's process as `start_authority` does, for a deployment of
/// `homes` homes in its one group (TM5's slice 5i1), listening on `port`.
fn start_authority_of(
    tessera: &Path,
    corpus: &Path,
    dir: &Path,
    (port, homes): (u16, usize),
    built: bool,
    lines: &Sender<(usize, String)>,
) -> Child {
    let data = dir.join("authority-data");
    let eval = format!(
        "TesseraAuthorityMain runAuthority: {port} deployment: 'tessera-tm3' voters: 3 \
         leaseMillis: {LEASE_MILLIS} homes: {homes}"
    );
    let more = [
        "--no-step-limit",
        "--data-dir",
        data.to_str().unwrap(),
        "--eval",
        &eval,
    ];
    let mut child = launch(tessera, corpus, dir, "authority", built, &more)
        .stdout(Stdio::piped())
        .stderr(error_file(dir, "authority"))
        .spawn()
        .expect("the manytalk binary runs");
    forward_lines(&mut child, AUTHORITY, lines);
    child
}

/// Starts the non-production journal's process (TM6's slice 6k2; TESSERA §6.4.5 L1776), a test
/// journal and an idempotent test recipient, as `start_authority` starts the authority's: a build
/// directory and a data directory of its own under `dir`, listening on `port`, its lines tagged
/// `JOURNAL`. Its records are in its data directory, so that a restart replays them; `built`
/// starts it again from the image its first start built (`launch`).
fn start_journal(
    tessera: &Path,
    corpus: &Path,
    dir: &Path,
    port: u16,
    built: bool,
    lines: &Sender<(usize, String)>,
) -> Child {
    let data = dir.join("journal-data");
    let eval = format!("TesseraJournalMain runJournal: {port} recipient: #idempotent");
    let more = [
        "--no-step-limit",
        "--data-dir",
        data.to_str().unwrap(),
        "--eval",
        &eval,
    ];
    let mut child = launch(tessera, corpus, dir, "journal", built, &more)
        .stdout(Stdio::piped())
        .stderr(error_file(dir, "journal"))
        .spawn()
        .expect("the manytalk binary runs");
    forward_lines(&mut child, JOURNAL, lines);
    child
}

/// Starts node `id` (1 to 3) of the group, as a deployment starts it: a build directory and a data
/// directory of its own under `dir`, granted the other nodes' peer ports and the identity
/// authority's port (T32); `start` says whether it starts again from the image its first start
/// built (`launch`) and with which intervals.
fn start_node(
    tessera: &Path,
    corpus: &Path,
    dir: &Path,
    id: usize,
    ports: Ports,
    start: Start,
    lines: &Sender<(usize, String)>,
) -> Child {
    let (peers, clients, authority) = ports;
    let Start {
        built,
        scaled,
        homes,
        dispatch,
    } = start;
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
    if let Some((journal, _)) = dispatch {
        more.push("--connect".to_string());
        more.push(journal.to_string());
    }
    more.push("--eval".to_string());
    let what = match (homes, dispatch) {
        (Some(homes), None) => format!(" homes: {homes} scaled: {}", scaled.unwrap_or("nil")),
        (Some(_), Some(_)) => panic!("a node of several homes dispatches to no journal here"),
        (None, Some((journal, quota))) => format!(
            " root: #TesseraStock classes: #(#TesseraStock) scaled: {} journalPort: {journal} \
             outboxQuota: {quota}",
            scaled.unwrap_or("nil")
        ),
        (None, None) => format!(
            " root: #TesseraStock classes: #(#TesseraStock){}",
            scaled
                .map(|intervals| format!(" scaled: {intervals}"))
                .unwrap_or_default()
        ),
    };
    more.push(format!(
        "TesseraNodeMain runNode: {id} peerPorts: {} clientPorts: {} authorityPort: {authority} \
         deployment: 'tessera-tm3'{what}",
        literal(peers),
        literal(clients),
    ));
    let more: Vec<&str> = more.iter().map(String::as_str).collect();
    let mut child = launch(tessera, corpus, dir, &format!("node{id}"), built, &more)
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
    kill_slot(processes, id - 1);
}

/// Kills the process in `slot` (`SIGKILL`: a crash) and waits for its end: the nodes are in slots 0
/// to 2, the identity authority in slot 3, the drain case's journal in slot 4.
fn kill_slot(processes: &mut Processes, slot: usize) {
    let mut ended = processes.0[slot].take().expect("the process runs");
    ended.kill().expect("SIGKILL");
    ended.wait().expect("the process ends");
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
    let child = start_node(tessera, corpus, dir, id, ports, FIRST, lines);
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
    with_fresh_ports_on_a_taken_port("group", |dir| {
        let dir = dir.to_path_buf();
        let ports = free_ports(7);
        let (peers, rest) = ports.split_at(3);
        let (clients, authority) = rest.split_at(3);
        let ports: Ports = (peers, clients, authority[0]);
        let (lines, received) = std::sync::mpsc::channel();
        let mut seen = Vec::new();
        let mut processes = Processes(Vec::new());
        for id in 1..=3 {
            let child = start_node(&tessera, &corpus, &dir, id, ports, FIRST, &lines);
            processes.0.push(Some(child));
        }
        let child = start_authority(&tessera, &corpus, &dir, authority[0], false, &lines);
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
    });
}

/// The lines of a run, each with the moment the harness received it: the clock of the phased
/// case, whose processes keep clocks of their own.
struct Timed {
    received: Receiver<(usize, String)>,
    lines: Vec<(Instant, usize, String)>,
}

impl Timed {
    /// Reads lines until `wanted` accepts one or `limit` passes: when that line came and whose it
    /// is.
    fn wait_for(
        &mut self,
        limit: Duration,
        wanted: impl Fn(usize, &str) -> bool,
    ) -> Option<(Instant, usize)> {
        let deadline = Instant::now() + limit;
        loop {
            let left = deadline.checked_duration_since(Instant::now())?;
            let (tag, line) = self.received.recv_timeout(left).ok()?;
            let at = Instant::now();
            let found = wanted(tag, &line);
            self.lines.push((at, tag, line));
            if found {
                return Some((at, tag));
            }
        }
    }

    /// Reads every line that comes within `limit`.
    fn drain(&mut self, limit: Duration) {
        let _ = self.wait_for(limit, |_, _| false);
    }

    /// When the caller (tag 0) wrote a line beginning with `prefix`, from `from` to `to`.
    fn caller(&self, prefix: &str, from: Instant, to: Instant) -> Vec<Instant> {
        self.lines
            .iter()
            .filter(|(at, tag, line)| {
                *tag == 0 && line.starts_with(prefix) && *at >= from && *at <= to
            })
            .map(|(at, _, _)| *at)
            .collect()
    }

    /// The numbers of the sessions the caller was issued from `from` to `to` (`session <ms> <id>`).
    fn sessions(&self, from: Instant, to: Instant) -> Vec<u64> {
        self.lines
            .iter()
            .filter(|(at, tag, _)| *tag == 0 && *at >= from && *at <= to)
            .filter_map(|(_, _, line)| line.strip_prefix("session "))
            .filter_map(|rest| rest.split_whitespace().nth(1)?.parse().ok())
            .collect()
    }

    /// The last lines of the run, for a failure's message.
    fn tail(&self) -> String {
        let from = self.lines.len().saturating_sub(120);
        self.lines[from..]
            .iter()
            .map(|(_, tag, line)| format!("{tag}: {line}\n"))
            .collect()
    }

    /// Waits until the identity authority says it is ready: when.
    fn authority_ready(&mut self, limit: Duration) -> Option<Instant> {
        self.wait_for(limit, |tag, line| {
            tag == AUTHORITY && line.trim() == "tessera authority ready"
        })
        .map(|(at, _)| at)
    }

    /// Waits for the caller's next commit: when.
    fn next_commit(&mut self, limit: Duration) -> Option<Instant> {
        self.wait_for(limit, |tag, line| tag == 0 && line.starts_with("commit "))
            .map(|(at, _)| at)
    }
}

/// The longest time between two of `moments`, `from` and `to` counted as moments too.
fn longest_gap(from: Instant, moments: &[Instant], to: Instant) -> Duration {
    let mut all = vec![from];
    all.extend_from_slice(moments);
    all.push(to);
    all.windows(2)
        .map(|pair| pair[1].saturating_duration_since(pair[0]))
        .max()
        .unwrap_or_default()
}

/// TM4's slice 4f4: the identity authority's outages across processes (§7.2 L2381–L2385), the
/// nodes under its leases of 20 s with a margin of 10 s (T39), a caller in a fifth process
/// committing a new request every 100 ms and asking for a session every 2 s
/// (`TesseraNodeCaller commitsWithPorts:…`). A: the authority killed and back within 9 s, less
/// than the margin less a renewal's own time — no gap of more than 3 s between commits, and a
/// session refused only while it is away. B: the sessions issued after its return are new ones,
/// its journal replayed. C: killed for 30 s — the leases held carry the group for a while, nothing
/// commits once every lease has ended (20 s after the kill at most), and commits resume within
/// 30 s of its return. D: killed with every node, the nodes started again from the facts they
/// keep while it is away — nothing commits until it is back, then within 60 s.
#[test]
fn leases_carry_the_group_across_the_authoritys_outages() {
    let Some((corpus, tessera)) = roots() else {
        return;
    };
    with_fresh_ports_on_a_taken_port("outages", |dir| {
        let dir = dir.to_path_buf();
        let ports = free_ports(7);
        let (peers, rest) = ports.split_at(3);
        let (clients, authority) = rest.split_at(3);
        let authority = authority[0];
        let ports: Ports = (peers, clients, authority);
        let (lines, received) = std::sync::mpsc::channel();
        let mut run = Timed {
            received,
            lines: Vec::new(),
        };
        let mut processes = Processes(Vec::new());
        for id in 1..=3 {
            let child = start_node(&tessera, &corpus, &dir, id, ports, FIRST, &lines);
            processes.0.push(Some(child));
        }
        let child = start_authority(&tessera, &corpus, &dir, authority, false, &lines);
        processes.0.push(Some(child));
        let mut ready = BTreeSet::new();
        while ready.len() < 4 {
            let said = run.wait_for(Duration::from_secs(300), |tag, line| {
                let line = line.trim();
                (tag == AUTHORITY && line == "tessera authority ready")
                    || line == format!("tessera node {tag} ready")
            });
            let Some((_, tag)) = said else {
                panic!(
                    "the processes did not all start:\n{}\n{}",
                    run.tail(),
                    errors(&dir)
                );
            };
            ready.insert(tag);
        }
        let mut more = Vec::new();
        for port in clients {
            more.push("--connect".to_string());
            more.push(port.to_string());
        }
        more.push("--eval".to_string());
        more.push(format!(
            "TesseraNodeCaller commitsWithPorts: {} deployment: 'tessera-tm3' \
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
        assert!(
            run.next_commit(Duration::from_secs(300)).is_some(),
            "the caller committed nothing:\n{}\n{}",
            run.tail(),
            errors(&dir)
        );
        run.drain(Duration::from_secs(3));
        if let Some((_, _, lease)) = run.lines.iter().find(|(_, tag, line)| {
            *tag == AUTHORITY && line.starts_with("tessera authority lease ")
        }) {
            println!("{lease}");
        }
        let restart_authority = |processes: &mut Processes| {
            let child = start_authority(&tessera, &corpus, &dir, authority, true, &lines);
            processes.0[3] = Some(child);
        };

        // A: an outage shorter than the margin stops nothing (L2381).
        let started = run.lines.first().map(|(at, _, _)| *at).unwrap();
        let killed = Instant::now();
        kill_slot(&mut processes, 3);
        run.drain(Duration::from_secs(5));
        restart_authority(&mut processes);
        let Some(back) = run.authority_ready(Duration::from_secs(60)) else {
            panic!(
                "the authority did not start again:\n{}\n{}",
                run.tail(),
                errors(&dir)
            );
        };
        let outage = back - killed;
        assert!(
            outage < Duration::from_secs(9),
            "precondition: phase A needs the authority back within 9 s, less than the margin (10 s) \
             less a renewal's own time; it took {outage:?}"
        );
        run.drain(Duration::from_secs(5));
        let after = Instant::now();
        let gap = longest_gap(killed, &run.caller("commit ", killed, after), after);
        assert!(
            gap <= Duration::from_secs(3),
            "phase A: {gap:?} without a commit while the authority was away for {outage:?}:\n{}",
            run.tail()
        );
        let refused = run.caller("no session ", started, after);
        let slack = Duration::from_millis(2500);
        assert!(
            refused
                .iter()
                .all(|at| *at >= killed && *at <= back + slack),
            "phase A: a session refused while the authority was there:\n{}",
            run.tail()
        );
        println!(
            "phase A: the authority away {outage:?}; the longest time without a commit {gap:?}; \
             {} sessions refused while it was away",
            refused.len()
        );

        // B: the sessions issued after its return are new ones (its journal replayed).
        let before = run.sessions(started, killed);
        let later = run.sessions(back, after);
        assert!(
            !before.is_empty() && !later.is_empty(),
            "phase B: sessions before {before:?}, after {later:?}:\n{}",
            run.tail()
        );
        let (last_before, first_later) =
            (before.iter().max().unwrap(), later.iter().min().unwrap());
        assert!(
            first_later > last_before,
            "phase B: session {first_later} after the restart, {last_before} before it"
        );
        println!(
            "phase B: the last session before the outage {last_before}, the first after {first_later}"
        );

        // C: an outage longer than a lease stops commits until grants resume (L2385).
        let killed = Instant::now();
        kill_slot(&mut processes, 3);
        run.drain(Duration::from_secs(30));
        let now = Instant::now();
        let ended = killed + Duration::from_millis(LEASE_MILLIS + 1500);
        let carried = run.caller("commit ", killed, ended);
        let late = run.caller("commit ", ended, now);
        let unanswered = run.caller("unanswered ", ended, now);
        assert!(
            !carried.is_empty(),
            "phase C: no commit under the leases held when the authority went:\n{}",
            run.tail()
        );
        assert!(
            late.is_empty() && !unanswered.is_empty(),
            "phase C: {} commits and {} unanswered requests after every lease had ended:\n{}",
            late.len(),
            unanswered.len(),
            run.tail()
        );
        restart_authority(&mut processes);
        let Some(back) = run.authority_ready(Duration::from_secs(60)) else {
            panic!(
                "the authority did not start again:\n{}\n{}",
                run.tail(),
                errors(&dir)
            );
        };
        let Some(resumed) = run.next_commit(Duration::from_secs(30)) else {
            panic!(
                "phase C: no commit within 30 s of the authority's return:\n{}\n{}",
                run.tail(),
                errors(&dir)
            );
        };
        println!(
            "phase C: {} commits under the leases held, the last {:?} after the kill; {} unanswered \
             after every lease had ended; commits again {:?} after the authority's return",
            carried.len(),
            carried.last().unwrap().saturating_duration_since(killed),
            unanswered.len(),
            resumed.saturating_duration_since(back)
        );

        // D: every node restarted while the authority is away, from the facts it keeps (L2384).
        kill_slot(&mut processes, 3);
        for id in 1..=3 {
            kill_node(&mut processes, id);
        }
        for id in 1..=3 {
            let child = start_node(
                &tessera,
                &corpus,
                &dir,
                id,
                ports,
                Start {
                    built: true,
                    scaled: None,
                    homes: None,
                    dispatch: None,
                },
                &lines,
            );
            processes.0[id - 1] = Some(child);
        }
        let mut again = BTreeSet::new();
        while again.len() < 3 {
            let said = run.wait_for(Duration::from_secs(120), |tag, line| {
                line.trim() == format!("tessera node {tag} ready")
            });
            let Some((_, tag)) = said else {
                panic!(
                    "phase D: the nodes did not start again while the authority was away:\n{}\n{}",
                    run.tail(),
                    errors(&dir)
                );
            };
            again.insert(tag);
        }
        let nodes_back = Instant::now();
        run.drain(Duration::from_secs(5));
        restart_authority(&mut processes);
        let Some(back) = run.authority_ready(Duration::from_secs(60)) else {
            panic!(
                "the authority did not start again:\n{}\n{}",
                run.tail(),
                errors(&dir)
            );
        };
        assert!(
            run.caller("commit ", nodes_back, back).is_empty(),
            "phase D: a commit before the authority was back:\n{}",
            run.tail()
        );
        let Some(resumed) = run.next_commit(Duration::from_secs(60)) else {
            panic!(
                "phase D: no commit within 60 s of the authority's return:\n{}\n{}",
                run.tail(),
                errors(&dir)
            );
        };
        println!(
            "phase D: the nodes started again from their facts while the authority was away; \
             commits again {:?} after its return",
            resumed.saturating_duration_since(back)
        );
        drop(processes);
        let _ = std::fs::remove_dir_all(&dir);
    });
}

/// A gate run's scaled intervals for the retirement case (Appendix A: `T_retire` no less than 60
/// seconds, the tick interval scaled with it; reported): ticks every 6.4 s, `T_retire` 60 s, an
/// inclusion lag bound of 12.8 s, and a leader's requests for certification every 15 s (Appendix
/// A's 6 hours to 24 hours of `T_retire`; TM6's slice 6k), in microseconds.
const RETIREMENT_SCALE: &str = "#(6400000 60000000 12800000 15000000)";

/// TM4's slice 4g: a key retires across processes (§1.5 'Retirement', §1.4 rule 2). The nodes run
/// with a gate run's scaled intervals; the caller commits a request, keeps the committed log as
/// it runs (the nodes compact theirs once a checkpoint qualifies), retries the key until it is
/// answered `retiredRequest`, retries it under another binding, which a retired key answers the
/// same way without running, and reads the count, which shows the request ran once (3: its 2 and
/// bob's 1). It reports how soon after the commit it saw an inclusion record cover the
/// completion. With it, TM6's slice 6k: bob closes his session at the identity authority's
/// process (§1.5 L823), the home learns of it from its own request for certification, closes the
/// certified range and, `T_retire` after its inclusion, compacts it to a retired range; the
/// profile's difference 21 ends.
#[test]
fn a_key_retires_across_processes() {
    let Some((corpus, tessera)) = roots() else {
        return;
    };
    with_fresh_ports_on_a_taken_port("retirement", |dir| {
        let dir = dir.to_path_buf();
        let ports = free_ports(7);
        let (peers, rest) = ports.split_at(3);
        let (clients, authority) = rest.split_at(3);
        let ports: Ports = (peers, clients, authority[0]);
        let (lines, received) = std::sync::mpsc::channel();
        let mut seen = Vec::new();
        let mut processes = Processes(Vec::new());
        let scaled = Start {
            built: false,
            scaled: Some(RETIREMENT_SCALE),
            homes: None,
            dispatch: None,
        };
        for id in 1..=3 {
            let child = start_node(&tessera, &corpus, &dir, id, ports, scaled, &lines);
            processes.0.push(Some(child));
        }
        let child = start_authority(&tessera, &corpus, &dir, authority[0], false, &lines);
        processes.0.push(Some(child));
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
        let mut more = Vec::new();
        for port in clients.iter().chain(authority) {
            more.push("--connect".to_string());
            more.push(port.to_string());
        }
        // The caller waits for T_retire and more: a long-running process, without the step budget.
        more.push("--no-step-limit".to_string());
        more.push("--eval".to_string());
        more.push(format!(
            "TesseraNodeCaller retirementCaseWithPorts: {} authorityPort: {} \
             deployment: 'tessera-tm3' root: #TesseraStock classes: #(#TesseraStock) \
             scaled: {RETIREMENT_SCALE}",
            literal(clients),
            authority[0]
        ));
        let more: Vec<&str> = more.iter().map(String::as_str).collect();
        let mut caller = node(&tessera, &corpus, &dir.join("caller"), &more)
            .stdout(Stdio::piped())
            .stderr(error_file(&dir, "caller"))
            .spawn()
            .expect("the manytalk binary runs");
        forward_lines(&mut caller, 0, &lines);
        processes.0.push(Some(caller));
        let Some((_, answer)) = wait_for_line(
            &received,
            Duration::from_secs(600),
            &mut seen,
            |tag, line| {
                tag == 0
                    && (line.contains("'retirement: ")
                        || line.contains("'no ")
                        || line.contains("'the "))
            },
        ) else {
            panic!("the caller did not finish: {seen:#?}\n{}", errors(&dir));
        };
        assert!(
            answer.contains("retiredRequest #WasCommitted; under another binding: retiredRequest #WasCommitted; read 3;")
                && answer.contains("closed by range and compacted"),
            "the caller's line: {answer}\n{seen:#?}\n{}",
            errors(&dir)
        );
        println!("the caller, {}", answer.trim().trim_matches('\''));
        // The run's history, in the format's version 10 (version 5 from slice 5q until TM6's slice
        // 6k, version 2 from TM4's slice 4g): the checker written apart (T27) finds the retirement
        // after the completion's verified inclusion and `T_retire` credited by the ledger (§1.5),
        // the range's closure on the authority's certification and its compaction (`closeRange`,
        // `compactRange`), and every answer the caller received standing. `TESSERA_KEEP_HISTORIES`,
        // a directory, keeps a copy, and the caller's line beside it (the conformance report's
        // values).
        let Some((name, history)) = caller_history(&seen) else {
            panic!("the caller wrote no history: {seen:#?}\n{}", errors(&dir));
        };
        assert!(
            history
                .iter()
                .any(|line| line.contains("\"type\":\"retirement\"")),
            "the history holds no retirement: {}",
            history.join("\n")
        );
        for control in ["closeRange", "compactRange"] {
            assert!(
                history
                    .iter()
                    .any(|line| line.contains(&format!("\"control\":\"{control}\""))),
                "the history holds no {control}: {}",
                history.join("\n")
            );
        }
        let file = dir.join(format!("{name}.jsonl"));
        std::fs::write(&file, history.join("\n") + "\n").expect("the history is written");
        if let Some(keep) = std::env::var_os("TESSERA_KEEP_HISTORIES") {
            let keep = PathBuf::from(keep);
            std::fs::create_dir_all(&keep).expect("the directory for histories");
            std::fs::copy(&file, keep.join(format!("{name}.jsonl"))).expect("the history is kept");
            std::fs::write(
                keep.join(format!("{name}.caller.txt")),
                answer.trim().trim_matches('\'').to_string() + "\n",
            )
            .expect("the caller's line is kept");
        }
        match tessera_support::check_file(&file) {
            Ok(verdict) if verdict.accepted() => {
                let verdict = verdict.to_string();
                println!("the checker: {}", verdict.trim_end())
            }
            Ok(verdict) => panic!(
                "the checker rejects the run's history: {verdict}\n{}",
                history.join("\n")
            ),
            Err(error) => panic!("the run's history does not read: {error}"),
        }
        println!("the history: {} lines", history.len());
        drop(processes);
        let _ = std::fs::remove_dir_all(&dir);
    });
}

/// The deployment's two homes in TM5's staging case, as each node runs a replica of each: two
/// shops (`shop-1`, the fixture of the simulated cases), `{ rootName. classNames }` each.
const SHOPS: &str = "#(#(#TesseraShopFixture #(#TesseraShopFixture #TesseraItemFixture \
                     #TesseraShelfFixture)) #(#TesseraShopFixture #(#TesseraShopFixture \
                     #TesseraItemFixture #TesseraShelfFixture)))";

/// TM5's staging across processes (slice 5i3; T52): the identity authority's process makes a
/// deployment of two homes in one group, and three node processes run a replica of each
/// (`TesseraNodeMain runNode:…homes:scaled:`). The caller (`TesseraNodeCaller
/// stagingCaseWithPorts:authorityPort:deployment:homes:`), granted the nodes' client ports and
/// the authority's, publishes an item deeply immutable at the first home (§1.1.3), then sends the
/// second home three requests that each declare for reading an object of another home (§1.2
/// rules 2 to 5): the item, which the leader stages from its node's own replica of the first home
/// under the node's machine credential; an OID of the first home under which nothing is
/// published, observed there; and an OID of a home the authority never issued, looked up at the
/// authority's process. None sends to what it declares, so each commits. A fourth request,
/// declaring the item, is sent to the leader and its reply lost, and the harness kills the leader
/// on the caller's line, wherever its staging or its commit stands (§8); the retry commits once.
/// The run's history, in the format's version 5 (version 3 until slice 5q), is accepted by the
/// checker written apart (T27).
#[test]
fn staging_across_homes() {
    let Some((corpus, tessera)) = roots() else {
        return;
    };
    with_fresh_ports_on_a_taken_port("staging", |dir| {
        let dir = dir.to_path_buf();
        let ports = free_ports(7);
        let (peers, rest) = ports.split_at(3);
        let (clients, authority) = rest.split_at(3);
        let ports: Ports = (peers, clients, authority[0]);
        let (lines, received) = std::sync::mpsc::channel();
        let mut seen = Vec::new();
        let mut processes = Processes(Vec::new());
        let shops = Start {
            built: false,
            scaled: None,
            homes: Some(SHOPS),
            dispatch: None,
        };
        for id in 1..=3 {
            let child = start_node(&tessera, &corpus, &dir, id, ports, shops, &lines);
            processes.0.push(Some(child));
        }
        let child = start_authority_of(&tessera, &corpus, &dir, (authority[0], 2), false, &lines);
        processes.0.push(Some(child));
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
        // The caller, tagged 0, granted the three client ports and the authority's, whose facts
        // give the history's homes.
        let mut more = Vec::new();
        for port in clients.iter().chain(authority) {
            more.push("--connect".to_string());
            more.push(port.to_string());
        }
        more.push("--no-step-limit".to_string());
        more.push("--eval".to_string());
        more.push(format!(
            "TesseraNodeCaller stagingCaseWithPorts: {} authorityPort: {} \
             deployment: 'tessera-tm3' homes: {SHOPS}",
            literal(clients),
            authority[0]
        ));
        let more: Vec<&str> = more.iter().map(String::as_str).collect();
        let mut caller = node(&tessera, &corpus, &dir.join("caller"), &more)
            .stdout(Stdio::piped())
            .stderr(error_file(&dir, "caller"))
            .spawn()
            .expect("the manytalk binary runs");
        forward_lines(&mut caller, 0, &lines);
        processes.0.push(Some(caller));
        let ended = |tag: usize, line: &str| {
            tag == 0
                && (line.contains("'staging: ") || line.contains("'no ") || line.contains("'the "))
        };
        // The lost reply: the leader's process is killed at once.
        let Some((_, sent)) = wait_for_line(
            &received,
            Duration::from_secs(600),
            &mut seen,
            |tag, line| ended(tag, line) || (tag == 0 && line.starts_with("sent at node ")),
        ) else {
            panic!("the caller sent nothing: {seen:#?}\n{}", errors(&dir));
        };
        assert!(
            sent.starts_with("sent at node "),
            "the caller's line: {sent}\n{seen:#?}\n{}",
            errors(&dir)
        );
        let leader = node_after(&sent, "sent at node ");
        kill_node(&mut processes, leader);
        let Some((_, answer)) = wait_for_line(
            &received,
            Duration::from_secs(300),
            &mut seen,
            |tag, line| ended(tag, line) || (tag == 0 && line.contains("'node ")),
        ) else {
            panic!("the caller did not finish: {seen:#?}\n{}", errors(&dir));
        };
        let answer = answer.trim().trim_matches('\'').to_string();
        assert!(
            answer.starts_with(&format!(
                "staging: staged read committed 2; observation committed 3; lookup committed 4; \
                 leader {leader} ended after a lost reply; retry at node "
            )) && answer.ends_with(": committed 1; read gadget 1, widget 4"),
            "the caller's line: {answer}\n{seen:#?}\n{}",
            errors(&dir)
        );
        println!("the caller, {answer}");
        // The run's history, in the format's version 5: the checker written apart (T27) finds each
        // home's results from its own operations, the observation of publication at the first home,
        // and the lost reply's key run once. `TESSERA_KEEP_HISTORIES`, a directory, keeps a copy.
        let Some((name, history)) = caller_history(&seen) else {
            panic!("the caller wrote no history: {seen:#?}\n{}", errors(&dir));
        };
        assert!(
            history
                .first()
                .is_some_and(|header| header.contains("\"version\":5")),
            "the history is not of version 5: {}",
            history.join("\n")
        );
        let file = dir.join(format!("{name}.jsonl"));
        std::fs::write(&file, history.join("\n") + "\n").expect("the history is written");
        if let Some(keep) = std::env::var_os("TESSERA_KEEP_HISTORIES") {
            let keep = PathBuf::from(keep);
            std::fs::create_dir_all(&keep).expect("the directory for histories");
            std::fs::copy(&file, keep.join(format!("{name}.jsonl"))).expect("the history is kept");
            std::fs::write(
                keep.join(format!("{name}.caller.txt")),
                answer.clone() + "\n",
            )
            .expect("the caller's line is kept");
        }
        match tessera_support::check_file(&file) {
            Ok(verdict) if verdict.accepted() => {
                let verdict = verdict.to_string();
                println!("the checker: {}", verdict.trim_end())
            }
            Ok(verdict) => panic!(
                "the checker rejects the run's history: {verdict}\n{}",
                history.join("\n")
            ),
            Err(error) => panic!("the run's history does not read: {error}"),
        }
        println!("the history: {} lines", history.len());
        drop(processes);
        let _ = std::fs::remove_dir_all(&dir);
    });
}

/// The drain case's group as `start_drain_group` started it: its ports (peers, clients, the
/// authority's and the journal's), its processes (slots 0 to 2 the nodes, 3 the authority, 4 the
/// journal), the lines' channel and every line read so far.
struct DrainGroup {
    ports: Vec<u16>,
    processes: Processes,
    lines: Sender<(usize, String)>,
    received: Receiver<(usize, String)>,
    seen: Vec<String>,
}

/// Whether a process of `processes` has ended: a node that cannot listen on its port ends at once.
fn any_ended(processes: &mut Processes) -> bool {
    processes
        .0
        .iter_mut()
        .flatten()
        .any(|child| matches!(child.try_wait(), Ok(Some(_))))
}

/// The drain case's five processes (the module's sixth case), each said ready: the three nodes
/// dispatching to the journal's process, the identity authority's and the journal's, on fresh
/// ports from `free_ports(8)`: peers, clients, the authority's and the journal's. A port that
/// `free_ports` chose may be taken by another process before the one it was chosen for listens
/// on it (the test binaries run side by side): a group in which a process ended saying it cannot
/// listen is stopped and started again on fresh ports, in a fresh directory, at most three times.
fn start_drain_group(tessera: &Path, corpus: &Path, dir: &Path) -> DrainGroup {
    for attempt in 1..=3 {
        let ports = free_ports(8);
        let (lines, received) = std::sync::mpsc::channel();
        let mut seen = Vec::new();
        let mut processes = Processes(Vec::new());
        {
            let (peers, rest) = ports.split_at(3);
            let (clients, rest) = rest.split_at(3);
            let (authority, journal) = (rest[0], rest[1]);
            let group: Ports = (peers, clients, authority);
            let dispatching = Start {
                built: false,
                scaled: None,
                homes: None,
                dispatch: Some((journal, DRAIN_QUOTA)),
            };
            for id in 1..=3 {
                let child = start_node(tessera, corpus, dir, id, group, dispatching, &lines);
                processes.0.push(Some(child));
            }
            let child = start_authority(tessera, corpus, dir, authority, false, &lines);
            processes.0.push(Some(child));
            let child = start_journal(tessera, corpus, dir, journal, false, &lines);
            processes.0.push(Some(child));
        }
        let deadline = Instant::now() + Duration::from_secs(300);
        let mut ready = BTreeSet::new();
        let mut ended = false;
        while ready.len() < 5 && Instant::now() < deadline {
            let said = wait_for_line(&received, Duration::from_secs(2), &mut seen, |tag, line| {
                let line = line.trim();
                (tag == AUTHORITY && line == "tessera authority ready")
                    || (tag == JOURNAL && line == "tessera journal ready")
                    || line == format!("tessera node {tag} ready")
            });
            if let Some((id, _)) = said {
                ready.insert(id);
            } else if any_ended(&mut processes) {
                ended = true;
                break;
            }
        }
        if ready.len() == 5 {
            return DrainGroup {
                ports,
                processes,
                lines,
                received,
                seen,
            };
        }
        let errors = errors(dir);
        if ended && errors.contains("cannot listen") && attempt < 3 {
            println!("a port was taken before its process listened; the group starts again");
            drop(processes);
            let _ = std::fs::remove_dir_all(dir);
            std::fs::create_dir_all(dir).expect("the scratch directory");
            continue;
        }
        panic!("the processes did not all start: {seen:#?}\n{errors}");
    }
    unreachable!("the third attempt returns or panics")
}

/// TM6's slice 6k2: §7.3's drain test across processes (L2485–L2493), its item 4 with the
/// non-production journal's process killed and started again. The three nodes dispatch the
/// example home's outbox to the journal's process under an outbox quota of `DRAIN_QUOTA` bytes;
/// the caller sells once and waits until the sale's item is compacted, and on its line the
/// harness kills the journal's process (`SIGKILL`). The caller sells until a sale is refused
/// `NotAdmitted(OutboxBacklogExceeded)` against no key, while a mutation without effects, a retry
/// of an admitted sale and a strict read go on; on its next line the harness starts the journal
/// again over its data directory, which replays its records. The items drain, the refused key
/// commits under its key, and the count read shows every sale ran once. The checker accepts the
/// run's history, which holds the journal's calls as its process noted them.
#[test]
fn the_outbox_drains_across_the_journals_restart() {
    let Some((corpus, tessera)) = roots() else {
        return;
    };
    with_fresh_ports_on_a_taken_port("drain", |dir| {
        let dir = dir.to_path_buf();
        let DrainGroup {
            ports,
            mut processes,
            lines,
            received,
            mut seen,
        } = start_drain_group(&tessera, &corpus, &dir);
        let (_, rest) = ports.split_at(3);
        let (clients, rest) = rest.split_at(3);
        let journal = rest[1];
        let mut more = Vec::new();
        for port in clients.iter().chain([&journal]) {
            more.push("--connect".to_string());
            more.push(port.to_string());
        }
        more.push("--no-step-limit".to_string());
        more.push("--eval".to_string());
        more.push(format!(
            "TesseraNodeCaller drainCaseWithPorts: {} journalPort: {journal} \
             deployment: 'tessera-tm3' root: #TesseraStock classes: #(#TesseraStock) \
             quota: {DRAIN_QUOTA}",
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
        let ended = |line: &str| line.contains("'no ") || line.contains("'the ");
        let said = wait_for_line(
            &received,
            Duration::from_secs(300),
            &mut seen,
            |tag, line| tag == 0 && (line.contains("kill the journal") || ended(line)),
        );
        match said {
            Some((_, line)) if line.contains("kill the journal") => {}
            _ => panic!(
                "the caller did not reach the journal's end: {seen:#?}\n{}",
                errors(&dir)
            ),
        }
        kill_slot(&mut processes, 4);
        let said = wait_for_line(
            &received,
            Duration::from_secs(300),
            &mut seen,
            |tag, line| tag == 0 && (line.contains("restart the journal") || ended(line)),
        );
        match said {
            Some((_, line)) if line.contains("restart the journal") => {}
            _ => panic!(
                "the caller did not reach the quota: {seen:#?}\n{}",
                errors(&dir)
            ),
        }
        processes.0[4] = Some(start_journal(
            &tessera, &corpus, &dir, journal, true, &lines,
        ));
        let Some((_, answer)) = wait_for_line(
            &received,
            Duration::from_secs(600),
            &mut seen,
            |tag, line| tag == 0 && (line.contains("'drain: ") || ended(line)),
        ) else {
            panic!("the caller did not finish: {seen:#?}\n{}", errors(&dir));
        };
        assert!(
            answer.contains("refused OutboxBacklogExceeded")
                && answer.contains("the refused key committed"),
            "the caller's line: {answer}\n{seen:#?}\n{}",
            errors(&dir)
        );
        let line = answer.trim().trim_matches('\'');
        let admitted: u64 = line["drain: ".len()..]
            .split(' ')
            .next()
            .and_then(|count| count.parse().ok())
            .expect("the number of sales admitted");
        // The stock: 10, less the first sale, the sales admitted and the refused key's, plus the
        // mutation's 1; a retry sells nothing.
        let read: u64 = line
            .rsplit("read ")
            .next()
            .and_then(|count| count.trim().parse().ok())
            .expect("the count read");
        assert_eq!(read, 10 + 1 - (admitted + 2), "the caller's line: {line}");
        println!("the caller, {line}");
        let Some((name, history)) = caller_history(&seen) else {
            panic!("the caller wrote no history: {seen:#?}\n{}", errors(&dir));
        };
        for wanted in [
            "\"kind\":\"journal\"",
            "\"kind\":\"recipient\"",
            "\"state\":\"compacted\"",
            "OutboxBacklogExceeded",
        ] {
            assert!(
                history.iter().any(|line| line.contains(wanted)),
                "the history holds no {wanted}: {}",
                history.join("\n")
            );
        }
        let file = dir.join(format!("{name}.jsonl"));
        std::fs::write(&file, history.join("\n") + "\n").expect("the history is written");
        if let Some(keep) = std::env::var_os("TESSERA_KEEP_HISTORIES") {
            let keep = PathBuf::from(keep);
            std::fs::create_dir_all(&keep).expect("the directory for histories");
            std::fs::copy(&file, keep.join(format!("{name}.jsonl"))).expect("the history is kept");
            std::fs::write(
                keep.join(format!("{name}.caller.txt")),
                line.to_string() + "\n",
            )
            .expect("the caller's line is kept");
        }
        match tessera_support::check_file(&file) {
            Ok(verdict) if verdict.accepted() => {
                let verdict = verdict.to_string();
                println!("the checker: {}", verdict.trim_end())
            }
            Ok(verdict) => panic!(
                "the checker rejects the run's history: {verdict}\n{}",
                history.join("\n")
            ),
            Err(error) => panic!("the run's history does not read: {error}"),
        }
        println!("the history: {} lines", history.len());
        drop(processes);
        let _ = std::fs::remove_dir_all(&dir);
    });
}
