//! The asynchronous pool interface the scheduler will use (§27.1): submission ids,
//! completion delivery, the pending bound and shutdown behaviour.

use std::net::{Ipv4Addr, TcpStream};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use mt_net::{
    Handle, HostedOperation, NetError, NetErrorKind, Operation, OperationId, Outcome, ServicePool,
};

const PATIENT: Option<Duration> = Some(Duration::from_secs(5));

fn wait(pool: &ServicePool, id: OperationId) -> Result<Outcome, mt_net::NetError> {
    pool.completions()
        .wait_for(id, PATIENT)
        .expect("a completion within five seconds")
        .result
}

fn listen(pool: &ServicePool) -> (Handle, u16) {
    let id = pool
        .submit(Operation::Listen {
            addr: (Ipv4Addr::LOCALHOST, 0).into(),
        })
        .unwrap();
    match wait(pool, id) {
        Ok(Outcome::Listening { listener, port }) => (listener, port),
        other => panic!("unexpected {other:?}"),
    }
}

fn accept(pool: &ServicePool, listener: Handle) -> Handle {
    let id = pool
        .submit(Operation::Accept {
            listener,
            timeout: PATIENT,
        })
        .unwrap();
    match wait(pool, id) {
        Ok(Outcome::Accepted { connection, .. }) => connection,
        other => panic!("unexpected {other:?}"),
    }
}

fn until_in_flight(pool: &ServicePool) {
    let started = Instant::now();
    while pool.in_flight() == 0 || pool.pending() > 0 {
        assert!(
            started.elapsed() < Duration::from_secs(5),
            "the pool never got busy"
        );
        thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn completions_carry_their_submission_ids() {
    let pool = ServicePool::new(2);
    assert_eq!(pool.thread_count(), 2);
    let slow = pool
        .submit(Operation::Sleep {
            duration: Duration::from_millis(120),
        })
        .unwrap();
    let fast = pool.submit(Operation::MonotonicMillis).unwrap();
    assert_ne!(slow, fast);
    assert!(matches!(wait(&pool, fast), Ok(Outcome::MonotonicMillis(_))));
    assert_eq!(wait(&pool, slow), Ok(Outcome::Slept));
    assert!(pool.completions().is_empty());

    let entropy = pool.submit(Operation::Entropy { count: 8 }).unwrap();
    match wait(&pool, entropy) {
        Ok(Outcome::Entropy(bytes)) => assert_eq!(bytes.len(), 8),
        other => panic!("unexpected {other:?}"),
    }
    let wall = pool.submit(Operation::WallMillis).unwrap();
    assert!(matches!(wait(&pool, wall), Ok(Outcome::WallMillis(millis)) if millis > 0));
}

#[test]
fn the_pending_bound_is_enforced() {
    let pool = ServicePool::with_limits(1, 1);
    assert_eq!(pool.thread_count(), 1);
    let busy = pool
        .submit(Operation::Sleep {
            duration: Duration::from_millis(250),
        })
        .unwrap();
    until_in_flight(&pool);
    let queued = pool.submit(Operation::MonotonicMillis).unwrap();
    let refused = pool.submit(Operation::MonotonicMillis).unwrap_err();
    assert_eq!(refused.kind, NetErrorKind::QueueFull);
    assert_eq!(pool.pending(), 1);
    assert_eq!(wait(&pool, busy), Ok(Outcome::Slept));
    assert!(matches!(
        wait(&pool, queued),
        Ok(Outcome::MonotonicMillis(_))
    ));
    assert_eq!(pool.pending(), 0);
}

#[test]
fn shutdown_wakes_blocked_operations_and_fails_pending_ones() {
    let pool = ServicePool::new(1);
    let (listener, port) = listen(&pool);
    let client = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
    let connection = accept(&pool, listener);
    let blocked = pool
        .submit(Operation::Read {
            connection,
            max: 16,
            timeout: None,
        })
        .unwrap();
    until_in_flight(&pool);
    let pending = pool.submit(Operation::MonotonicMillis).unwrap();

    let started = Instant::now();
    pool.shutdown();
    assert!(started.elapsed() < Duration::from_secs(2));
    assert!(pool.is_shut_down());

    let blocked_result = pool.completions().take(blocked).unwrap().result;
    assert!(
        matches!(
            &blocked_result,
            Err(error) if matches!(error.kind, NetErrorKind::PoolShutDown | NetErrorKind::InvalidHandle)
        ) || matches!(&blocked_result, Ok(Outcome::Data(data)) if data.is_empty()),
        "unexpected {blocked_result:?}"
    );
    assert_eq!(
        pool.completions()
            .take(pending)
            .unwrap()
            .result
            .unwrap_err()
            .kind,
        NetErrorKind::PoolShutDown
    );
    assert_eq!(
        pool.submit(Operation::WallMillis).unwrap_err().kind,
        NetErrorKind::PoolShutDown
    );
    pool.shutdown();
    drop(client);
}

#[test]
fn shutdown_tells_the_waker_of_the_submitted_operations_alone() {
    // ADR-011 notes "WS-K6": a pending operation the shutdown fails is told as its submission
    // asked, so one its submitter waits for itself reaches the waiters but not the waker.
    let pool = ServicePool::new(1);
    let woken = Arc::new(Mutex::new(Vec::new()));
    let seen = Arc::clone(&woken);
    pool.completions()
        .set_waker(Box::new(move |id| seen.lock().unwrap().push(id)));
    // Long enough that only the shutdown ends it.
    let busy = pool
        .submit(Operation::Sleep {
            duration: Duration::from_secs(30),
        })
        .unwrap();
    until_in_flight(&pool);
    let waited = pool
        .submit_without_waker(Operation::MonotonicMillis)
        .unwrap();
    let parked = pool.submit(Operation::MonotonicMillis).unwrap();
    pool.shutdown();
    assert_eq!(
        pool.completions()
            .take(busy)
            .unwrap()
            .result
            .unwrap_err()
            .kind,
        NetErrorKind::PoolShutDown
    );
    for id in [waited, parked] {
        // Failed by the shutdown, or performed by the thread should it have taken the operation
        // between the stop and the drain: either way told as it was submitted.
        let result = pool.completions().take(id).unwrap().result;
        assert!(
            matches!(&result, Err(error) if error.kind == NetErrorKind::PoolShutDown)
                || matches!(result, Ok(Outcome::MonotonicMillis(_))),
            "unexpected {result:?}"
        );
    }
    let mut woken = woken.lock().unwrap().clone();
    woken.sort();
    assert_eq!(woken, vec![busy, parked]);
}

#[test]
fn closing_a_listener_interrupts_its_accept() {
    let pool = ServicePool::new(2);
    let (listener, _) = listen(&pool);
    let accepting = pool
        .submit(Operation::Accept {
            listener,
            timeout: None,
        })
        .unwrap();
    until_in_flight(&pool);
    let closing = pool.submit(Operation::Close { handle: listener }).unwrap();
    assert_eq!(wait(&pool, closing), Ok(Outcome::Closed));
    assert_eq!(
        wait(&pool, accepting).unwrap_err().kind,
        NetErrorKind::InvalidHandle
    );
}

#[test]
fn closing_a_connection_interrupts_its_read() {
    let pool = ServicePool::new(2);
    let (listener, port) = listen(&pool);
    let client = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
    let connection = accept(&pool, listener);
    let reading = pool
        .submit(Operation::Read {
            connection,
            max: 16,
            timeout: None,
        })
        .unwrap();
    until_in_flight(&pool);
    let closing = pool
        .submit(Operation::Close { handle: connection })
        .unwrap();
    assert_eq!(wait(&pool, closing), Ok(Outcome::Closed));
    let result = wait(&pool, reading);
    assert!(
        matches!(&result, Err(error) if error.kind == NetErrorKind::InvalidHandle)
            || matches!(&result, Ok(Outcome::Data(data)) if data.is_empty()),
        "unexpected {result:?}"
    );
    drop(client);
}

#[test]
fn dropping_a_pool_with_a_blocked_accept_returns_promptly() {
    let pool = ServicePool::new(1);
    let (listener, _) = listen(&pool);
    pool.submit(Operation::Accept {
        listener,
        timeout: None,
    })
    .unwrap();
    until_in_flight(&pool);
    let started = Instant::now();
    drop(pool);
    assert!(started.elapsed() < Duration::from_secs(2));
}

/// ADR-024 B.12 (slice WS-N2.1), "a close during a blocked send": a write to a peer that reads
/// nothing, once the connection's buffers are full, and a close from another thread.
/// - On macOS the write waits in slices and returns soon after the close.
/// - On Windows it waits in one send under its timeout (at most `WINDOWS_WRITE_LIMIT`, 30 s), and
///   the close — a shutdown of both directions — does not wake that send. The write fails at its
///   own timeout with `TimedOut`, so `ServicePool::shutdown` may wait that long for it. Windows'
///   loopback buffers 128 MiB and more before a send blocks, so the test writes 128 MiB at a
///   time, under a timeout of 4 s, until one write stays blocked.
#[test]
fn a_close_during_a_blocked_write() {
    let (chunk, timeout) = if cfg!(windows) {
        (128 << 20, Some(Duration::from_secs(4)))
    } else {
        (16 << 20, None)
    };
    let pool = ServicePool::new(2);
    let (listener, port) = listen(&pool);
    let client = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
    let connection = accept(&pool, listener);
    let (writing, written_at) = (1..=16)
        .find_map(|_| {
            let written_at = Instant::now();
            let id = pool
                .submit(Operation::Write {
                    connection,
                    bytes: vec![0x5A; chunk],
                    timeout,
                })
                .unwrap();
            match pool
                .completions()
                .wait_for(id, Some(Duration::from_secs(1)))
            {
                None => Some((id, written_at)),
                Some(done) => {
                    assert_eq!(
                        done.result,
                        Ok(Outcome::Written(chunk)),
                        "a write completed"
                    );
                    None
                }
            }
        })
        .expect("a write blocked on the peer that reads nothing within 16 writes");
    let closed_at = Instant::now();
    let closing = pool
        .submit(Operation::Close { handle: connection })
        .unwrap();
    assert_eq!(wait(&pool, closing), Ok(Outcome::Closed));
    let result = pool
        .completions()
        .wait_for(writing, Some(Duration::from_secs(40)))
        .expect("the write's completion")
        .result;
    let (after_close, after_write) = (closed_at.elapsed(), written_at.elapsed());
    if cfg!(windows) {
        assert!(
            matches!(&result, Err(error) if error.kind == NetErrorKind::TimedOut),
            "unexpected {result:?}"
        );
        assert!(
            after_write >= Duration::from_millis(3_900) && after_close >= Duration::from_secs(2),
            "the send ended {after_close:?} after the close and {after_write:?} after it began: \
             a close now wakes it, and pool.rs' documentation of the 30 s may go"
        );
    } else {
        assert!(
            after_close < Duration::from_secs(2),
            "the blocked write returned {after_close:?} after the close: {result:?}"
        );
        assert!(
            result.is_err() || matches!(&result, Ok(Outcome::Written(n)) if *n < chunk),
            "unexpected {result:?}"
        );
    }
    drop(client);
}

/// The byte a stream of [`polled_reads_lose_no_byte_of_a_stream`] carries at `position`.
fn byte_at(position: u64) -> u8 {
    (position.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 56) as u8
}

/// ADR-024 B.12 (slice WS-N2.1), the byte-exact race of the reads: a peer streams frames of every
/// size, with pauses shorter and longer than a poll between them, while the pool reads in polls of
/// 20 ms — as a served session's `ConnectionTask` does, about fifty timeouts a second — and every
/// byte arrives once and in order, whatever the polls' timeouts met. On Windows a read waits for
/// readability with `WSAPoll` and never under a receive timeout, whose expiry Windows documents
/// as leaving the connection indeterminate. `MT_READ_RACE_SECONDS` (default 2) sets how long the
/// peer streams; slice WS-N2.1 ran it for minutes on the owner's machine.
#[test]
fn polled_reads_lose_no_byte_of_a_stream() {
    use std::io::Write;
    let seconds: u64 = std::env::var("MT_READ_RACE_SECONDS")
        .ok()
        .and_then(|text| text.parse().ok())
        .unwrap_or(2);
    let pool = ServicePool::new(2);
    let (listener, port) = listen(&pool);
    let mut client = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
    let connection = accept(&pool, listener);
    let writer = thread::spawn(move || {
        let mut state = 0x2545_F491_4F6C_DD1D_u64;
        let mut next = move || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state
        };
        let end = Instant::now() + Duration::from_secs(seconds);
        let (mut sent, mut frames) = (0u64, 0u64);
        let mut frame = Vec::new();
        while Instant::now() < end {
            let r = next();
            let len = 1 + match r % 4 {
                0 => (r >> 8) % 16,
                1 => (r >> 8) % 1500,
                2 => (r >> 8) % 65_536,
                _ => (r >> 8) % 300_000,
            };
            frame.clear();
            frame.extend((0..len).map(|k| byte_at(sent + k)));
            client.write_all(&frame).unwrap();
            sent += len;
            frames += 1;
            // No pause, one inside a poll, one across several polls.
            match (r >> 40) % 4 {
                0 => {}
                1 => thread::sleep(Duration::from_millis((r >> 44) % 20)),
                2 => thread::sleep(Duration::from_millis(15 + (r >> 44) % 60)),
                _ => thread::yield_now(),
            }
        }
        client.shutdown(std::net::Shutdown::Write).unwrap();
        (sent, frames, client)
    });
    let (mut received, mut polls, mut timeouts) = (0u64, 0u64, 0u64);
    loop {
        let max = 1 + (polls.wrapping_mul(7919) % 65_536) as usize;
        let id = pool
            .submit(Operation::Read {
                connection,
                max,
                timeout: Some(Duration::from_millis(20)),
            })
            .unwrap();
        polls += 1;
        match wait(&pool, id) {
            Ok(Outcome::Data(data)) if data.is_empty() => break,
            Ok(Outcome::Data(data)) => {
                assert!(data.len() <= max);
                if let Some(k) = (0..data.len()).find(|&k| data[k] != byte_at(received + k as u64))
                {
                    panic!(
                        "byte {} of the stream is {} where {} was sent",
                        received + k as u64,
                        data[k],
                        byte_at(received + k as u64)
                    );
                }
                received += data.len() as u64;
            }
            Ok(Outcome::ReadTimedOut) => timeouts += 1,
            other => panic!("unexpected {other:?}"),
        }
    }
    let (sent, frames, client) = writer.join().unwrap();
    eprintln!(
        "{seconds} s: {frames} frames, {sent} bytes; {polls} polls, {timeouts} of them timed out"
    );
    assert_eq!(received, sent, "every byte arrived once");
    assert!(timeouts > 0, "the polls met timeouts between the frames");
    drop(client);
}

/// ADR-035 J.6 (slice WS-RJ2, its review's M1): a listener the host bound and the pool adopted
/// is served as one `netListen` bound; a connection is sent the greeting only after it sent the
/// supervisor's secret, and one that sends anything else, or nothing, is closed unanswered and
/// never reaches the image; a listener on another address than loopback is refused.
#[test]
fn an_adopted_listener_greets_only_a_connection_that_proves_itself_first() {
    use std::io::{Read, Write};
    let pool = ServicePool::new(2);
    let bound = std::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let handshake = mt_net::Handshake::new(b"parent!".to_vec(), b"child!\n".to_vec());
    let (listener, port) = pool.adopt_listener(bound, Some(handshake)).unwrap();
    assert_ne!(port, 0);
    // Strangers first: a wrong secret, then silence. Neither is greeted.
    let mut wrong = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
    wrong.write_all(b"guess!!").unwrap();
    let mut silent = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
    for round in 0..2u8 {
        let mut client = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
        client.write_all(b"parent!").unwrap();
        client.set_read_timeout(PATIENT).unwrap();
        let connection = accept(&pool, listener);
        let mut greeting = [0u8; 7];
        client.read_exact(&mut greeting).unwrap();
        assert_eq!(&greeting, b"child!\n", "connection {round}");
        client.write_all(&[round]).unwrap();
        let id = pool
            .submit(Operation::Read {
                connection,
                max: 16,
                timeout: PATIENT,
            })
            .unwrap();
        match wait(&pool, id) {
            Ok(Outcome::Data(data)) => assert_eq!(data, vec![round]),
            other => panic!("unexpected {other:?}"),
        }
    }
    for stranger in [&mut wrong, &mut silent] {
        stranger.set_read_timeout(PATIENT).unwrap();
        let mut rest = Vec::new();
        let _ = stranger.read_to_end(&mut rest);
        assert!(rest.is_empty(), "a stranger was sent {rest:?}");
    }
    // A listener `netListen` bound greets nobody.
    let (plain, plain_port) = listen(&pool);
    let mut client = TcpStream::connect((Ipv4Addr::LOCALHOST, plain_port)).unwrap();
    let _connection = accept(&pool, plain);
    client
        .set_read_timeout(Some(Duration::from_millis(100)))
        .unwrap();
    let mut byte = [0u8; 1];
    assert!(client.read(&mut byte).is_err(), "nothing was sent");
    // Only loopback is adopted (ADR-008).
    if let Ok(any) = std::net::TcpListener::bind((std::net::Ipv4Addr::UNSPECIFIED, 0)) {
        assert_eq!(
            pool.adopt_listener(any, None).unwrap_err().kind,
            NetErrorKind::RemoteBindingRefused
        );
    }
}

/// ADR-035 J.6 (slice WS-RJ2, its re-check's M): the handshake is off the serial accept — silent
/// connections waiting for their secret delay no connection whose secret is there, and are dropped
/// after `HANDSHAKE_READ` without reaching the image.
#[test]
fn silent_connections_delay_no_genuine_one() {
    use std::io::{Read, Write};
    let pool = ServicePool::new(2);
    let bound = std::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let (listener, port) = pool
        .adopt_listener(
            bound,
            Some(mt_net::Handshake::new(
                b"parent!".to_vec(),
                b"child!\n".to_vec(),
            )),
        )
        .unwrap();
    let silent: Vec<TcpStream> = (0..8)
        .map(|_| TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap())
        .collect();
    let started = Instant::now();
    let mut client = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
    client.write_all(b"parent!").unwrap();
    let _connection = accept(&pool, listener);
    let waited = started.elapsed();
    assert!(
        waited < mt_net::HANDSHAKE_READ / 2,
        "a genuine connection waited {waited:?} behind silent ones"
    );
    let mut greeting = [0u8; 7];
    client.set_read_timeout(PATIENT).unwrap();
    client.read_exact(&mut greeting).unwrap();
    assert_eq!(&greeting, b"child!\n");
    // Past their limit the silent ones are dropped at the accept's next turn, unanswered.
    thread::sleep(mt_net::HANDSHAKE_READ + Duration::from_millis(100));
    let id = pool
        .submit(Operation::Accept {
            listener,
            timeout: Some(Duration::from_millis(50)),
        })
        .unwrap();
    assert!(matches!(wait(&pool, id), Ok(Outcome::AcceptTimedOut)));
    for mut stranger in silent {
        stranger.set_read_timeout(PATIENT).unwrap();
        let mut rest = Vec::new();
        let _ = stranger.read_to_end(&mut rest);
        assert!(rest.is_empty(), "a silent connection was sent {rest:?}");
    }
}

/// Slice WS-RJ3 (ADR-035 C.5, D.3): a listener `netListen` binds while the host holds the pool's
/// listens to an admission rule answers a connection only once it sent its request — silent ones
/// and one that sent half a head wait unanswered, the oldest closed when more come than the rule
/// lets wait, the rest closed at the rule's wait —, a genuine one is accepted at once beside them
/// and the image reads its whole request, the bytes read while it waited first; once the rule is
/// cleared, a listener bound then accepts a silent connection as before.
#[test]
fn an_admitted_listener_answers_only_connections_that_sent_a_request() {
    use std::io::{Read, Write};
    let pool = ServicePool::new(2);
    pool.admit_listens(Some(
        mt_net::AdmissionRule::for_descriptors(None)
            .with_pending(4)
            .with_first_request(Duration::from_millis(1500)),
    ));
    let (listener, port) = listen(&pool);
    pool.admit_listens(None);
    let mut silent: Vec<TcpStream> = Vec::new();
    for _ in 0..6 {
        silent.push(TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap());
        // Each waits past the time before a newer one may close it.
        let id = pool
            .submit(Operation::Accept {
                listener,
                timeout: Some(Duration::from_millis(150)),
            })
            .unwrap();
        assert!(matches!(wait(&pool, id), Ok(Outcome::AcceptTimedOut)));
    }
    silent[5].write_all(b"GET / HTTP/1.1\r\n").unwrap();
    // The first two were closed for the newer ones, unanswered, within the rule's wait: their
    // ends are there to read.
    for stranger in &mut silent[..2] {
        stranger
            .set_read_timeout(Some(Duration::from_millis(300)))
            .unwrap();
        let mut rest = [0u8; 8];
        assert_eq!(stranger.read(&mut rest).unwrap(), 0, "closed, unanswered");
    }
    let started = Instant::now();
    let request = b"GET /web/app.js HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n";
    let mut client = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
    client.write_all(&request[..20]).unwrap();
    thread::sleep(Duration::from_millis(30));
    client.write_all(&request[20..]).unwrap();
    let connection = accept(&pool, listener);
    assert!(
        started.elapsed() < Duration::from_millis(500),
        "a genuine connection waited {:?}",
        started.elapsed()
    );
    let mut read = Vec::new();
    while read.len() < request.len() {
        let id = pool
            .submit(Operation::Read {
                connection,
                max: 7,
                timeout: PATIENT,
            })
            .unwrap();
        match wait(&pool, id) {
            Ok(Outcome::Data(data)) if !data.is_empty() => read.extend(data),
            other => panic!("unexpected {other:?}"),
        }
    }
    assert_eq!(read, request);
    // Past the rule's wait the rest are closed at the accept's next turn, the half head too.
    thread::sleep(Duration::from_millis(1600));
    let id = pool
        .submit(Operation::Accept {
            listener,
            timeout: Some(Duration::from_millis(50)),
        })
        .unwrap();
    assert!(matches!(wait(&pool, id), Ok(Outcome::AcceptTimedOut)));
    for stranger in &mut silent[2..] {
        stranger.set_read_timeout(PATIENT).unwrap();
        let mut rest = Vec::new();
        let _ = stranger.read_to_end(&mut rest);
        assert!(rest.is_empty(), "a silent connection was sent {rest:?}");
    }
    // A listener bound after the rule was cleared is plain.
    let (plain, plain_port) = listen(&pool);
    let _quiet = TcpStream::connect((Ipv4Addr::LOCALHOST, plain_port)).unwrap();
    let _connection = accept(&pool, plain);
}

/// ADR-T01 F row H4: a connect with a time limit waits in attempts of a slice each, so the pool's
/// stop ends it as it ends a blocked accept — here an attempt macOS never answers (127.0.0.2 is
/// loopback to the rule but configured on no interface; Linux refuses it at once, so the test is
/// macOS's).
#[cfg(target_os = "macos")]
#[test]
fn a_timed_connect_ends_at_the_pools_stop() {
    let pool = ServicePool::new(1);
    let connecting = pool
        .submit(Operation::Connect {
            addr: "127.0.0.2:9".parse().unwrap(),
            timeout: Some(Duration::from_secs(30)),
        })
        .unwrap();
    until_in_flight(&pool);
    let started = Instant::now();
    pool.shutdown();
    assert!(started.elapsed() < Duration::from_secs(2));
    assert_eq!(
        pool.completions()
            .take(connecting)
            .unwrap()
            .result
            .unwrap_err()
            .kind,
        NetErrorKind::PoolShutDown
    );
}

#[test]
fn a_submitted_connect_completes_with_a_connection_the_table_holds() {
    // ADR-T01 F row H4: the operation a parked process submits, as `netAccept`'s is; its
    // connection serves a read and a close as an accepted one does.
    let pool = ServicePool::new(2);
    let (listener, port) = listen(&pool);
    let id = pool
        .submit(Operation::Connect {
            addr: (Ipv4Addr::LOCALHOST, port).into(),
            timeout: PATIENT,
        })
        .unwrap();
    let Ok(Outcome::Connected { connection }) = wait(&pool, id) else {
        panic!("no connection");
    };
    let accepted = accept(&pool, listener);
    let closing = pool.submit(Operation::Close { handle: accepted }).unwrap();
    assert_eq!(wait(&pool, closing), Ok(Outcome::Closed));
    let reading = pool
        .submit(Operation::Read {
            connection,
            max: 16,
            timeout: PATIENT,
        })
        .unwrap();
    // The peer closed: end of file, or the reset its close may send.
    let result = wait(&pool, reading);
    assert!(
        matches!(&result, Ok(Outcome::Data(data)) if data.is_empty())
            || matches!(&result, Err(error) if error.kind == NetErrorKind::ConnectionClosed),
        "unexpected {result:?}"
    );
    let closing = pool
        .submit(Operation::Close { handle: connection })
        .unwrap();
    assert_eq!(wait(&pool, closing), Ok(Outcome::Closed));
    // The port of the listener, once closed: refused at once, an outcome and no error.
    let closed = pool.submit(Operation::Close { handle: listener }).unwrap();
    assert_eq!(wait(&pool, closed), Ok(Outcome::Closed));
    let refused = pool
        .submit(Operation::Connect {
            addr: (Ipv4Addr::LOCALHOST, port).into(),
            timeout: PATIENT,
        })
        .unwrap();
    assert_eq!(wait(&pool, refused), Ok(Outcome::ConnectRefused));
}

#[test]
fn the_pool_knows_the_addresses_its_open_listeners_are_bound_to() {
    // The branch TESSERA's decision T32: a host admits a connect to the ports the pool's own
    // listeners are bound to — one bound or adopted, while it is open — and the pool answers
    // which they are. A listener outside the pool, another address at the port, or a listener
    // closed since is none of them.
    let pool = ServicePool::new(2);
    let (listener, port) = listen(&pool);
    let own = (Ipv4Addr::LOCALHOST, port).into();
    assert!(pool.listens_on(own));
    assert!(!pool.listens_on((Ipv4Addr::new(127, 0, 0, 2), port).into()));
    assert!(!pool.listens_on((std::net::Ipv6Addr::LOCALHOST, port).into()));
    let outside = std::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let outside_addr = outside.local_addr().unwrap();
    assert!(!pool.listens_on(outside_addr));
    let (adopted, adopted_port) = pool.adopt_listener(outside, None).unwrap();
    assert_eq!(adopted_port, outside_addr.port());
    assert!(
        pool.listens_on(outside_addr),
        "an adopted listener is the pool's"
    );
    for handle in [listener, adopted] {
        let closing = pool.submit(Operation::Close { handle }).unwrap();
        assert_eq!(wait(&pool, closing), Ok(Outcome::Closed));
    }
    assert!(!pool.listens_on(own), "closed since");
    assert!(!pool.listens_on(outside_addr), "closed since");
}

/// ADR-T01 F row H8 (slice tessera-hood-trust, on the branch TESSERA): an operation of the host's
/// own runs on a service thread and completes with its outcome or its error; it holds no handle,
/// and its text shows its primitive's name and nothing it was given.
#[test]
fn an_operation_of_the_hosts_runs_on_a_service_thread() {
    let pool = ServicePool::new(1);
    let caller = thread::current().id();
    let secret = b"captured".to_vec();
    let signs = HostedOperation::new("trustSign", move || {
        assert_ne!(
            thread::current().id(),
            caller,
            "not on the submitter's thread"
        );
        Ok(Outcome::HostedBytes(Some(secret.clone())))
    });
    assert_eq!(signs, signs.clone());
    let operation = Operation::Hosted(signs);
    assert_eq!(operation.primitive_name(), "trustSign");
    assert!(!operation.may_suspend());
    let shown = format!("{operation:?}");
    assert!(
        shown.contains("trustSign") && !shown.contains("captured") && !shown.contains("99"),
        "{shown}"
    );
    let id = pool.submit(operation).unwrap();
    assert_eq!(
        wait(&pool, id),
        Ok(Outcome::HostedBytes(Some(b"captured".to_vec())))
    );
    let fails = HostedOperation::new("trustMac", || {
        Err(NetError::new(NetErrorKind::InvalidArgument, "refused"))
    });
    let id = pool.submit(Operation::Hosted(fails)).unwrap();
    let error = wait(&pool, id).unwrap_err();
    assert_eq!(error.kind, NetErrorKind::InvalidArgument);
    assert_eq!(error.message, "refused");
}
