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
//! (§1.4), the read follows it (§2.3). The server is stopped by `SIGTERM`, as a node is. Standard
//! library only (ADR-007). Unix only: the server is stopped by `SIGTERM`.

#![cfg(unix)]

mod common;

use std::io::BufRead;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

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
