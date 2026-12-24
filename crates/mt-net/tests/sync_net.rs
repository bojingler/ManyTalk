//! Loopback behaviour of the pool through the synchronous façade (§27.1, §30.4, ADR-008).

use std::io::{Read, Write};
use std::net::{Ipv4Addr, Shutdown, SocketAddr, TcpStream};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use mt_net::{Handle, MAX_READ_BYTES, NetErrorKind, Operation, Outcome, SyncNet};

const PATIENT: Option<Duration> = Some(Duration::from_secs(5));

#[test]
fn synchronous_operations_bypass_the_waker_and_submitted_ones_still_wake_it() {
    // ADR-011 B.3, notes "WS-K6" (§27.1): the thread that runs a `SyncNet` operation collects its
    // completion itself, and no logical process registers for it, so the queue's waker — the
    // scheduler's `service_completed` in a session — never hears of it. An operation submitted
    // for a process to park on still wakes it, from the same queue.
    const ROUNDS: usize = 40;
    let net = SyncNet::new(2);
    let woken = Arc::new(Mutex::new(Vec::new()));
    let seen = Arc::clone(&woken);
    net.pool()
        .completions()
        .set_waker(Box::new(move |id| seen.lock().unwrap().push(id)));
    let dir = std::env::temp_dir().join(format!("mt-net-sync-waker-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("app.js");
    std::fs::write(&file, b"// app").unwrap();
    let mut submitted = Vec::new();
    for _ in 0..ROUNDS {
        // One connection's worth of every `SyncNet` operation.
        let (listener, port) = net.listen_loopback(0).unwrap();
        assert_eq!(net.local_port(listener).unwrap(), port);
        let mut client = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
        client.set_read_timeout(PATIENT).unwrap();
        let (connection, _) = net
            .accept(listener, PATIENT)
            .unwrap()
            .expect("a connection");
        client.write_all(b"ping").unwrap();
        let mut received = Vec::new();
        while received.len() < 4 {
            let chunk = net.read(connection, 16, PATIENT).unwrap().expect("data");
            assert!(!chunk.is_empty(), "end of file after {received:?}");
            received.extend(chunk);
        }
        assert_eq!(received, b"ping");
        net.write_all(connection, b"pong", PATIENT).unwrap();
        net.shutdown(connection).unwrap();
        let mut answer = Vec::new();
        client.read_to_end(&mut answer).unwrap();
        assert_eq!(answer, b"pong");
        net.close(connection).unwrap();
        net.close(listener).unwrap();
        net.monotonic_millis().unwrap();
        net.wall_millis().unwrap();
        net.entropy(16).unwrap();
        net.sleep(Duration::ZERO).unwrap();
        assert_eq!(net.read_file(&file).unwrap(), b"// app");
        // Between them, an operation submitted as a host submits one for a process to park on.
        let id = net.pool().submit(Operation::MonotonicMillis).unwrap();
        submitted.push(id);
        let completion = net.pool().completions().wait_for(id, PATIENT).unwrap();
        assert!(matches!(completion.result, Ok(Outcome::MonotonicMillis(_))));
    }
    // Joining the pool's threads: every waker call they were to make is made.
    net.pool().shutdown();
    let mut woken = woken.lock().unwrap().clone();
    woken.sort();
    let synchronous = woken.iter().filter(|id| !submitted.contains(id)).count();
    assert_eq!(
        synchronous,
        0,
        "the waker heard of {synchronous} synchronous operations ({} calls)",
        woken.len()
    );
    assert_eq!(woken, submitted, "each submitted operation wakes it once");
    assert!(net.pool().completions().is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn loopback_echo_through_the_pool() {
    let net = SyncNet::new(2);
    let (listener, port) = net.listen_loopback(0).unwrap();
    assert_ne!(port, 0);
    assert_eq!(net.local_port(listener).unwrap(), port);

    let client = thread::spawn(move || {
        let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
        stream.write_all(b"hello, pool").unwrap();
        stream.shutdown(Shutdown::Write).unwrap();
        let mut echoed = Vec::new();
        stream.read_to_end(&mut echoed).unwrap();
        echoed
    });

    let (connection, peer) = net
        .accept(listener, PATIENT)
        .unwrap()
        .expect("a connection");
    assert!(peer.ip().is_loopback());
    let mut received = Vec::new();
    loop {
        let chunk = net
            .read(connection, 1024, PATIENT)
            .unwrap()
            .expect("data before the deadline");
        if chunk.is_empty() {
            break;
        }
        received.extend(chunk);
    }
    assert_eq!(received, b"hello, pool");
    net.write_all(connection, &received, PATIENT).unwrap();
    net.shutdown(connection).unwrap();
    assert_eq!(client.join().unwrap(), b"hello, pool");

    net.close(connection).unwrap();
    net.close(listener).unwrap();
    assert_eq!(
        net.close(connection).unwrap_err().kind,
        NetErrorKind::InvalidHandle
    );
    assert_eq!(
        net.accept(listener, PATIENT).unwrap_err().kind,
        NetErrorKind::InvalidHandle
    );
}

#[test]
fn a_read_after_both_directions_are_shut_answers_the_buffered_bytes_then_end_of_file() {
    // macOS refuses a socket's receive timeout (EINVAL) once both of its directions are shut;
    // a read then never blocks, so the pool reads without one and answers what is still buffered,
    // then end of file — before slice tessera-hood-connect the read failed instead, its bytes lost.
    let net = SyncNet::new(1);
    let (listener, port) = net.listen_loopback(0).unwrap();
    let mut client = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
    let (connection, _) = net.accept(listener, PATIENT).unwrap().unwrap();
    net.shutdown(connection).unwrap();
    let mut nothing = Vec::new();
    client.read_to_end(&mut nothing).unwrap();
    assert!(nothing.is_empty());
    client.write_all(b"late").unwrap();
    client.shutdown(Shutdown::Write).unwrap();
    // The client's end of file reaches the connection before its first read.
    thread::sleep(Duration::from_millis(50));
    let mut received = Vec::new();
    loop {
        let chunk = net.read(connection, 16, PATIENT).unwrap().expect("data");
        if chunk.is_empty() {
            break;
        }
        received.extend(chunk);
    }
    assert_eq!(received, b"late");
    net.close(connection).unwrap();
    net.close(listener).unwrap();
}

#[test]
fn accept_read_and_write_time_out() {
    let net = SyncNet::new(1);
    let (listener, port) = net.listen_loopback(0).unwrap();

    let started = Instant::now();
    assert_eq!(
        net.accept(listener, Some(Duration::from_millis(60)))
            .unwrap(),
        None
    );
    assert!(started.elapsed() >= Duration::from_millis(60));
    assert!(started.elapsed() < Duration::from_secs(2));

    let silent_client = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
    let (connection, _) = net.accept(listener, PATIENT).unwrap().unwrap();
    let started = Instant::now();
    assert_eq!(
        net.read(connection, 16, Some(Duration::from_millis(60)))
            .unwrap(),
        None
    );
    assert!(started.elapsed() >= Duration::from_millis(60));

    // The peer never reads, so writes larger than the socket buffers cannot all finish in time.
    // One such write suffices on macOS; Windows' loopback took a whole 32 MiB write into its
    // buffers on the owner's machine (ADR-024's notes of slice N1.1), so the flood is sent until a
    // write does not complete, at most 32 times.
    let flood = vec![0x5a; 32 << 20];
    let mut first = None;
    for _ in 0..32 {
        match net.write(connection, &flood, Some(Duration::from_millis(100))) {
            Ok(written) if written == flood.len() => {}
            other => {
                first = Some(other);
                break;
            }
        }
    }
    let first = first.expect("a write of the flood ran into its deadline");
    if cfg!(windows) {
        // ADR-024 B.12: a send that times out on Windows has taken an unknown part of its bytes,
        // so the write fails and shuts the connection down instead of answering a short count;
        // a send that returned part of them before the deadline answers the count as on Unix.
        match first {
            Ok(written) => assert!(written < flood.len(), "{written} bytes written"),
            Err(error) => assert_eq!(error.kind, NetErrorKind::TimedOut),
        }
        assert!(
            net.write_all(connection, &flood, Some(Duration::from_millis(50)))
                .is_err()
        );
    } else {
        let written = first.unwrap();
        assert!(written < flood.len(), "{written} bytes written");
        let error = net
            .write_all(connection, &flood, Some(Duration::from_millis(50)))
            .unwrap_err();
        assert_eq!(error.kind, NetErrorKind::TimedOut);
    }
    drop(silent_client);
}

#[test]
fn files_are_read_through_the_pool() {
    let net = SyncNet::new(1);
    let dir = std::env::temp_dir().join(format!("mt-net-sync-file-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("style.css");
    std::fs::write(&file, b"body { margin: 0 }").unwrap();
    assert_eq!(net.read_file(&file).unwrap(), b"body { margin: 0 }");
    let missing = net.read_file(&dir.join("absent.css")).unwrap_err();
    assert!(
        matches!(missing.kind, NetErrorKind::Io(std::io::ErrorKind::NotFound)),
        "{missing}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn remote_binding_is_refused_without_a_grant() {
    let net = SyncNet::new(1);
    // Neither the wildcard address nor a non-loopback one is bound by a pool to which its host
    // granted none (ADR-008; tests/address.rs has the grants).
    for addr in ["0.0.0.0:0", "[::]:0", "192.0.2.1:0"] {
        let addr: SocketAddr = addr.parse().unwrap();
        let error = net.listen(addr).unwrap_err();
        assert_eq!(error.kind, NetErrorKind::RemoteBindingRefused, "{addr}");
        assert!(error.message.contains("loopback"), "{error}");
    }

    // IPv6 loopback is loopback.
    let v6: SocketAddr = "[::1]:0".parse().unwrap();
    match net.listen(v6) {
        Ok((listener, _)) => net.close(listener).unwrap(),
        Err(error) => assert_ne!(error.kind, NetErrorKind::RemoteBindingRefused),
    }
}

#[test]
fn entropy_and_session_tokens_are_not_degenerate() {
    let net = SyncNet::new(1);
    let bytes = net.entropy(4096).unwrap();
    assert_eq!(bytes.len(), 4096);
    let mut counts = [0usize; 256];
    for byte in &bytes {
        counts[usize::from(*byte)] += 1;
    }
    let distinct = counts.iter().filter(|count| **count > 0).count();
    assert!(distinct > 200, "only {distinct} distinct byte values");
    let most_frequent = counts.iter().max().unwrap();
    assert!(
        *most_frequent < 80,
        "a byte value occurs {most_frequent} times in 4096"
    );

    let first = net.session_token().unwrap();
    let second = net.session_token().unwrap();
    assert_eq!(first.len(), 32);
    assert!(
        first
            .chars()
            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
    );
    assert_ne!(first, second);

    assert_eq!(net.entropy(0).unwrap(), Vec::<u8>::new());
    assert_eq!(
        net.entropy(1 << 20).unwrap_err().kind,
        NetErrorKind::InvalidArgument
    );
}

#[test]
fn clocks_advance_and_sleep_suspends() {
    let net = SyncNet::new(1);
    let before = net.monotonic_millis().unwrap();
    let started = Instant::now();
    net.sleep(Duration::from_millis(40)).unwrap();
    assert!(started.elapsed() >= Duration::from_millis(40));
    let after = net.monotonic_millis().unwrap();
    assert!(after >= before + 39, "{before} -> {after}");
    assert!(net.wall_millis().unwrap() > 1_577_836_800_000);
}

#[test]
fn the_continuous_clock_advances_through_the_pool() {
    // ADR-T01 F row H13 (on the branch TESSERA): `clockContinuousMicros` delivered by the pool
    // as the monotonic clock is, synchronously and submitted. Windows' interrupt time moves at
    // each clock tick, at most 15.625 ms.
    let tick = if cfg!(windows) { 16_000 } else { 1_000 };
    let net = SyncNet::new(1);
    let before = net.continuous_micros().unwrap();
    net.sleep(Duration::from_millis(40)).unwrap();
    let after = net.continuous_micros().unwrap();
    assert!(after >= before + 40_000 - tick, "{before} -> {after}");
    let id = net
        .pool()
        .submit_without_waker(Operation::ContinuousMicros)
        .unwrap();
    let completion = net.pool().completions().wait_for(id, PATIENT).unwrap();
    match completion.result {
        Ok(Outcome::ContinuousMicros(micros)) => assert!(micros >= after, "{after} -> {micros}"),
        other => panic!("clockContinuousMicros answered {other:?}"),
    }
}

#[test]
fn wrong_handles_and_arguments_are_refused() {
    let net = SyncNet::new(1);
    assert_eq!(
        net.read(Handle(999), 1, None).unwrap_err().kind,
        NetErrorKind::InvalidHandle
    );
    assert_eq!(
        net.accept(Handle(0), None).unwrap_err().kind,
        NetErrorKind::InvalidHandle
    );
    let (listener, port) = net.listen_loopback(0).unwrap();
    assert_eq!(
        net.read(listener, 1, None).unwrap_err().kind,
        NetErrorKind::InvalidHandle
    );
    let _client = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
    let (connection, _) = net.accept(listener, PATIENT).unwrap().unwrap();
    assert_eq!(
        net.accept(connection, PATIENT).unwrap_err().kind,
        NetErrorKind::InvalidHandle
    );
    assert_eq!(
        net.local_port(connection).unwrap_err().kind,
        NetErrorKind::InvalidHandle
    );
    assert_eq!(
        net.read(connection, 0, PATIENT).unwrap_err().kind,
        NetErrorKind::InvalidArgument
    );
    assert_eq!(
        net.read(connection, MAX_READ_BYTES + 1, PATIENT)
            .unwrap_err()
            .kind,
        NetErrorKind::InvalidArgument
    );
    assert_eq!(net.write(connection, &[], PATIENT).unwrap(), 0);
}

/// Reads from `connection` until end of file.
fn read_to_end(net: &SyncNet, connection: Handle) -> Vec<u8> {
    let mut received = Vec::new();
    loop {
        let chunk = net
            .read(connection, 1024, PATIENT)
            .unwrap()
            .expect("data before the deadline");
        if chunk.is_empty() {
            return received;
        }
        received.extend(chunk);
    }
}

#[test]
fn a_connection_reaches_a_loopback_listener_and_carries_bytes_both_ways() {
    // ADR-T01 F row H4: `netConnect`'s connection is held in the handle table as an accepted one
    // is, so that reads, writes, the shutdown and the close serve it alike — here against a
    // listener of the same pool, the image's own case, and against one bound outside it.
    let net = SyncNet::new(2);
    let (listener, port) = net.listen_loopback(0).unwrap();
    let dialled = net
        .connect_loopback(port, PATIENT)
        .unwrap()
        .expect("a connection to the listener");
    let (accepted, peer) = net.accept(listener, PATIENT).unwrap().unwrap();
    assert!(peer.ip().is_loopback());
    assert_ne!(dialled, accepted);
    net.write_all(dialled, b"request", PATIENT).unwrap();
    net.shutdown(dialled).unwrap();
    assert_eq!(read_to_end(&net, accepted), b"request");
    net.write_all(accepted, b"response", PATIENT).unwrap();
    net.shutdown(accepted).unwrap();
    assert_eq!(read_to_end(&net, dialled), b"response");
    net.close(dialled).unwrap();
    net.close(accepted).unwrap();
    assert_eq!(
        net.read(dialled, 1, PATIENT).unwrap_err().kind,
        NetErrorKind::InvalidHandle
    );
    // A connection is no listener: an accept on it is refused as on an accepted one.
    let again = net.connect_loopback(port, PATIENT).unwrap().unwrap();
    assert_eq!(
        net.accept(again, PATIENT).unwrap_err().kind,
        NetErrorKind::InvalidHandle
    );
    net.close(again).unwrap();
    net.close(listener).unwrap();

    // A listener the pool does not hold, over IPv4 and no time limit (the operating system's).
    let outside = std::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let port = outside.local_addr().unwrap().port();
    let server = thread::spawn(move || {
        let (mut stream, _) = outside.accept().unwrap();
        let mut request = Vec::new();
        stream.read_to_end(&mut request).unwrap();
        stream.write_all(&request.repeat(2)).unwrap();
    });
    let connection = net.connect_loopback(port, None).unwrap().unwrap();
    net.write_all(connection, b"echo", PATIENT).unwrap();
    net.shutdown(connection).unwrap();
    assert_eq!(read_to_end(&net, connection), b"echoecho");
    net.close(connection).unwrap();
    server.join().unwrap();
}

#[test]
fn a_port_nothing_listens_on_answers_none_and_other_addresses_are_refused() {
    // ADR-T01 F row H4: a refusal is an outcome, not an error — a peer that is down is normal —,
    // with or without a time limit; ADR-008: nothing but loopback is connected to, port 0 never.
    let net = SyncNet::new(1);
    let closed = {
        let listener = std::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        listener.local_addr().unwrap().port()
    };
    // Answered before the limit, each: at once on macOS and Linux, after about two seconds of its
    // own retries on Windows.
    for timeout in [PATIENT, None] {
        let started = Instant::now();
        assert_eq!(net.connect_loopback(closed, timeout).unwrap(), None);
        assert!(
            started.elapsed() < Duration::from_secs(4),
            "{:?}",
            started.elapsed()
        );
    }
    assert_eq!(
        net.connect_loopback(0, PATIENT).unwrap_err().kind,
        NetErrorKind::InvalidArgument
    );
    for addr in [
        "0.0.0.0:80",
        "[::]:80",
        "192.0.2.1:80",
        "[::ffff:127.0.0.1]:80",
    ] {
        let addr: SocketAddr = addr.parse().unwrap();
        let error = net.connect(addr, PATIENT).unwrap_err();
        assert_eq!(error.kind, NetErrorKind::RemoteBindingRefused, "{addr}");
        assert!(error.message.contains("loopback"), "{error}");
    }
    // IPv6 loopback is loopback: refused by nothing listening, never by the rule.
    let v6: SocketAddr = format!("[::1]:{closed}").parse().unwrap();
    match net.connect(v6, PATIENT) {
        Ok(connection) => assert_eq!(connection, None),
        Err(error) => assert_ne!(error.kind, NetErrorKind::RemoteBindingRefused),
    }
}

#[test]
fn a_connect_ends_at_its_time_limit() {
    // ADR-T01 F row H4: an attempt not made in time answers `None` once the limit has passed, and
    // not much later. On macOS an address of 127/8 other than 127.0.0.1 is loopback to the rule
    // but configured on no interface, so an attempt there is never answered: the limit ends it.
    // Linux answers it at once (a refusal), which the test admits; Windows refuses it only after
    // two seconds, so the limit ends it there too. The port is one nothing listens on: a fixed
    // one may be served (port 9 is, on one Windows machine).
    let net = SyncNet::new(1);
    let limit = Duration::from_millis(150);
    let port = {
        let listener = std::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        listener.local_addr().unwrap().port()
    };
    let unanswered = SocketAddr::from((Ipv4Addr::new(127, 0, 0, 2), port));
    let started = Instant::now();
    let outcome = net.connect(unanswered, Some(limit)).unwrap();
    let elapsed = started.elapsed();
    assert_eq!(outcome, None);
    assert!(elapsed < Duration::from_secs(2), "{elapsed:?}");
    if cfg!(target_os = "macos") {
        assert!(elapsed >= limit, "{elapsed:?}");
    }
    // A limit of zero still makes an attempt: never an error.
    assert_eq!(net.connect(unanswered, Some(Duration::ZERO)).unwrap(), None);
}
