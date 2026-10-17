//! Loopback behaviour of the pool through the synchronous façade (§27.1, §30.4, ADR-008).

use std::io::{Read, Write};
use std::net::{Ipv4Addr, Shutdown, SocketAddr, TcpStream};
use std::thread;
use std::time::{Duration, Instant};

use mt_net::{Handle, MAX_READ_BYTES, NetErrorKind, SyncNet};

const PATIENT: Option<Duration> = Some(Duration::from_secs(5));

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

    // The peer never reads, so a write larger than the socket buffers cannot finish in time.
    let flood = vec![0x5a; 32 << 20];
    let written = net
        .write(connection, &flood, Some(Duration::from_millis(100)))
        .unwrap();
    assert!(written < flood.len(), "{written} bytes written");
    let error = net
        .write_all(connection, &flood, Some(Duration::from_millis(50)))
        .unwrap_err();
    assert_eq!(error.kind, NetErrorKind::TimedOut);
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
fn remote_binding_is_refused_without_the_flag() {
    let net = SyncNet::new(1);
    let any: SocketAddr = (Ipv4Addr::UNSPECIFIED, 0).into();
    let error = net.listen(any, false).unwrap_err();
    assert_eq!(error.kind, NetErrorKind::RemoteBindingRefused);
    assert!(error.message.contains("allow_remote"));

    // With the flag the policy no longer refuses; the operating system (or a sandbox) still
    // may, so only the refusal kind is checked.
    match net.listen(any, true) {
        Ok((listener, _)) => net.close(listener).unwrap(),
        Err(error) => assert_ne!(error.kind, NetErrorKind::RemoteBindingRefused),
    }

    // IPv6 loopback is loopback.
    let v6: SocketAddr = "[::1]:0".parse().unwrap();
    match net.listen(v6, false) {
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
