//! The carrier over sockets, in `mt-net`'s pool (ADR-T01 F rows H7 and H8, slice tessera-carrier;
//! TESSERA §6.5.4, §7.10): the handshake however its bytes arrive, a peer that stops, dribbles or
//! goes at every stage of it, both directions full, keys changed in traffic, and what is not
//! possible before the handshake is over. What the pool does around any carrier is tested in
//! `mt-net` (`tests/carrier.rs`).

use std::net::{Ipv4Addr, Shutdown, TcpStream};
use std::thread;
use std::time::{Duration, Instant};

use mt_net::{Carrying, Handle, Operation, OperationId, Outcome, PendingRule, ServicePool};

use rustls::HandshakeKind;
use rustls::client::Resumption;

use super::tests::{initiator_of, open, responder_of};
use super::*;

const PATIENT: Option<Duration> = Some(Duration::from_secs(20));

fn submit(pool: &ServicePool, operation: Operation) -> OperationId {
    pool.submit(operation).unwrap()
}

fn wait(pool: &ServicePool, id: OperationId) -> Result<Outcome, NetError> {
    pool.completions()
        .wait_for(id, Some(Duration::from_secs(60)))
        .expect("a completion within a minute")
        .result
}

fn run(pool: &ServicePool, operation: Operation) -> Result<Outcome, NetError> {
    wait(pool, submit(pool, operation))
}

fn listen(pool: &ServicePool) -> (Handle, u16) {
    let addr = (Ipv4Addr::LOCALHOST, 0).into();
    match run(pool, Operation::Listen { addr }) {
        Ok(Outcome::Listening { listener, port }) => (listener, port),
        other => panic!("unexpected {other:?}"),
    }
}

fn accept(pool: &ServicePool, listener: Handle) -> Handle {
    let timeout = PATIENT;
    match run(pool, Operation::Accept { listener, timeout }) {
        Ok(Outcome::Accepted { connection, .. }) => connection,
        other => panic!("unexpected {other:?}"),
    }
}

fn connect(pool: &ServicePool, port: u16) -> Handle {
    let addr = (Ipv4Addr::LOCALHOST, port).into();
    let timeout = PATIENT;
    match run(pool, Operation::Connect { addr, timeout }) {
        Ok(Outcome::Connected { connection }) => connection,
        other => panic!("unexpected {other:?}"),
    }
}

fn pool(threads: usize, pair: Pair) -> ServicePool {
    let pool = ServicePool::new(threads);
    pool.carry_with(Arc::new(pair));
    pool
}

fn secure(pool: &ServicePool, connection: Handle, role: CarrierRole) {
    assert_eq!(
        run(pool, Operation::Secure { connection, role }),
        Ok(Outcome::Secured)
    );
}

fn carrying(pool: &ServicePool, connection: Handle) -> Result<Carrying, NetError> {
    match run(pool, Operation::Carrier { connection })? {
        Outcome::Carrying(carrying) => Ok(carrying),
        other => panic!("unexpected {other:?}"),
    }
}

fn ready(pool: &ServicePool, handles: &[Handle], millis: u64) -> Vec<u16> {
    let handles = handles.to_vec();
    let timeout = Some(Duration::from_millis(millis));
    match run(pool, Operation::Ready { handles, timeout }) {
        Ok(Outcome::Ready(places)) => places,
        other => panic!("unexpected {other:?}"),
    }
}

fn write(pool: &ServicePool, connection: Handle, bytes: &[u8]) -> OperationId {
    submit(
        pool,
        Operation::Write {
            connection,
            bytes: bytes.to_vec(),
            timeout: PATIENT,
        },
    )
}

fn read(pool: &ServicePool, connection: Handle, max: usize) -> Result<Vec<u8>, NetError> {
    match run(
        pool,
        Operation::Read {
            connection,
            max,
            timeout: PATIENT,
        },
    )? {
        Outcome::Data(bytes) => Ok(bytes),
        other => panic!("unexpected {other:?}"),
    }
}

fn read_all(pool: &ServicePool, connection: Handle, count: usize) -> Vec<u8> {
    let mut bytes = Vec::new();
    while bytes.len() < count {
        let part = read(pool, connection, (count - bytes.len()).min(1 << 20)).unwrap();
        assert!(!part.is_empty(), "the end after {} bytes", bytes.len());
        bytes.extend(part);
    }
    bytes
}

fn binding(pool: &ServicePool, connection: Handle, context: u8) -> Outcome {
    let context = [context; BINDING_BYTES];
    run(
        pool,
        Operation::Exporter {
            connection,
            context,
        },
    )
    .unwrap()
}

/// Both ends of a connection of `pool`, plain.
fn both(pool: &ServicePool) -> (Handle, Handle) {
    let (listener, port) = listen(pool);
    let near = connect(pool, port);
    let far = accept(pool, listener);
    run(pool, Operation::Close { handle: listener }).unwrap();
    (near, far)
}

/// Takes both handshakes to their ends.
fn settle(pool: &ServicePool, near: Handle, far: Handle) {
    let started = Instant::now();
    loop {
        let states = [near, far].map(|end| carrying(pool, end).unwrap());
        if states == [Carrying::Secured; 2] {
            return;
        }
        assert!(started.elapsed() < Duration::from_secs(20), "no handshake");
        ready(pool, &[near, far], 20);
    }
}

fn secured(pool: &ServicePool) -> (Handle, Handle) {
    let (near, far) = both(pool);
    secure(pool, near, CarrierRole::Initiator);
    secure(pool, far, CarrierRole::Responder);
    settle(pool, near, far);
    (near, far)
}

/// A connection the pool accepted, and the test's own end of it.
fn stranger(pool: &ServicePool, listener: Handle, port: u16) -> (Handle, TcpStream) {
    let stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
    stream.set_nodelay(true).unwrap();
    stream.set_read_timeout(PATIENT).unwrap();
    (accept(pool, listener), stream)
}

/// What the carrier has to send.
fn sent(from: &mut Carrier) -> Vec<u8> {
    let mut bytes = Vec::new();
    while from.wants_write() {
        from.write_tls(&mut bytes).unwrap();
    }
    bytes
}

/// A few numbers that look like none.
struct Numbers(u64);

impl Numbers {
    fn below(&mut self, bound: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as usize % bound
    }
}

fn pattern(count: usize, seed: u64) -> Vec<u8> {
    let mut numbers = Numbers(seed | 1);
    (0..count).map(|_| numbers.below(256) as u8).collect()
}

/// The test's end of a handshake with the pool's: `cut` says how many of the bytes that wait to be
/// sent go out in one piece.
fn dribble(
    pool: &ServicePool,
    own: Handle,
    carrier: &mut Carrier,
    stream: &mut TcpStream,
    mut cut: impl FnMut(usize) -> usize,
) {
    stream.set_nonblocking(true).unwrap();
    let started = Instant::now();
    let mut out: Vec<u8> = Vec::new();
    // The pool's end goes on only when it is asked.
    while carrying(pool, own).unwrap() != Carrying::Secured
        || carrier.is_handshaking()
        || !out.is_empty()
        || carrier.wants_write()
    {
        assert!(started.elapsed() < Duration::from_secs(20), "no handshake");
        out.extend(sent(carrier));
        if !out.is_empty() {
            let piece = cut(out.len()).clamp(1, out.len());
            stream.write_all(&out[..piece]).unwrap();
            out.drain(..piece);
        }
        // What the pool sends arrives here in small pieces too.
        let mut piece = [0; 97];
        match stream.read(&mut piece) {
            Ok(count) => {
                let mut bytes = &piece[..count];
                assert!(count > 0, "the pool's end closed");
                while !bytes.is_empty() {
                    carrier.read_tls(&mut bytes).unwrap().unwrap();
                }
            }
            Err(error) => assert_eq!(error.kind(), io::ErrorKind::WouldBlock),
        }
    }
    stream.set_nonblocking(false).unwrap();
}

#[test]
fn a_handshake_ends_however_its_bytes_arrive() {
    let pool = pool(2, Pair::default());
    let (listener, port) = listen(&pool);
    let (initiator, responder) = (Initiator::new().unwrap(), Responder::new().unwrap());
    let mut numbers = Numbers(0x5EED);
    for round in 0..24 {
        let (own, mut stream) = stranger(&pool, listener, port);
        // Either side is the pool's, and the pieces are whole, tiny or of any length.
        let (role, mut carrier) = if round % 2 == 0 {
            (CarrierRole::Responder, initiator.connect().unwrap())
        } else {
            (CarrierRole::Initiator, responder.accept().unwrap())
        };
        secure(&pool, own, role);
        dribble(&pool, own, &mut carrier, &mut stream, |waiting| {
            match round / 2 % 3 {
                0 => waiting,
                1 => 1 + numbers.below(7),
                _ => 1 + numbers.below(waiting),
            }
        });
        // Both have the same binding, and bytes pass, those too in pieces.
        let context = [round as u8; BINDING_BYTES];
        assert_eq!(
            binding(&pool, own, round as u8),
            Outcome::Binding(carrier.binding(&context).unwrap())
        );
        let text = pattern(3_000, round + 1);
        carrier.send(&text).unwrap();
        for piece in sent(&mut carrier).chunks(1 + numbers.below(900)) {
            stream.write_all(piece).unwrap();
        }
        assert_eq!(read_all(&pool, own, text.len()), text);
        run(&pool, Operation::Close { handle: own }).unwrap();
        while carrier.wants_read() {
            assert!(carrier.read_tls(&mut stream).unwrap().unwrap() > 0);
        }
        assert_eq!(carrier.reader().read(&mut [0; 8]).unwrap(), 0, "its word");
    }
}

#[test]
fn both_directions_are_full_at_once_and_keys_change_in_the_traffic() {
    let pool = pool(4, Pair::default());
    let (near, far) = secured(&pool);
    let texts = [pattern(8 << 20, 1), pattern(8 << 20, 2)];
    thread::scope(|scope| {
        for (from, to, text) in [(near, far, &texts[0]), (far, near, &texts[1])] {
            let pool = &pool;
            scope.spawn(move || {
                for part in text.chunks(1 << 20) {
                    let written = wait(pool, write(pool, from, part));
                    assert_eq!(written, Ok(Outcome::Written(part.len())));
                    run(pool, Operation::Rekey { connection: from }).unwrap();
                }
            });
            scope.spawn(move || assert!(read_all(pool, to, text.len()) == *text));
        }
    });
    assert_eq!(binding(&pool, near, 7), binding(&pool, far, 7));
}

#[test]
fn keys_change_by_themselves_at_the_record_limit() {
    // A limit of 8 records: without a change of keys the sender would refuse the ninth.
    static SMALL: Tls13CipherSuite = provider::suite(8);
    let pair = Pair {
        initiator: Mutex::new(Some(Initiator::with_suite(&SMALL).unwrap())),
        responder: Mutex::new(Some(
            Responder::with(&SMALL, certificate::fresh().unwrap()).unwrap(),
        )),
    };
    let pool = pool(2, pair);
    let (near, far) = secured(&pool);
    for at in 0..100u8 {
        for (from, to) in [(near, far), (far, near)] {
            wait(&pool, write(&pool, from, &[at])).unwrap();
            assert_eq!(read_all(&pool, to, 1), [at]);
        }
    }
    // One write of many records, with a change asked for beside the carrier's own.
    run(&pool, Operation::Rekey { connection: near }).unwrap();
    let text = pattern(1 << 20, 3);
    let writing = write(&pool, near, &text);
    assert!(read_all(&pool, far, text.len()) == text);
    assert_eq!(wait(&pool, writing), Ok(Outcome::Written(text.len())));
}

/// The bytes each side of a handshake sends, in turn, from `first`'s on.
fn flights(first: &mut Carrier, second: &mut Carrier) -> Vec<Vec<u8>> {
    let mut flights = Vec::new();
    let (mut from, mut to) = (first, second);
    loop {
        let bytes = sent(from);
        if bytes.is_empty() {
            return flights;
        }
        let mut rest = bytes.as_slice();
        while !rest.is_empty() {
            to.read_tls(&mut rest).unwrap().unwrap();
        }
        flights.push(bytes);
        (from, to) = (to, from);
    }
}

#[test]
fn a_peer_that_goes_in_the_middle_of_the_handshake_has_failed_it() {
    let pool = pool(2, Pair::default());
    let (listener, port) = listen(&pool);
    let initiator = Initiator::new().unwrap();
    let hello = sent(&mut initiator.connect().unwrap());
    // It goes having sent nothing, part of its first message, all of it, and once answered.
    for (length, answered) in [
        (0, false),
        (1, false),
        (hello.len() / 2, false),
        (hello.len() - 1, false),
        (hello.len(), false),
        (hello.len(), true),
    ] {
        for shut in [true, false] {
            let (own, mut stream) = stranger(&pool, listener, port);
            secure(&pool, own, CarrierRole::Responder);
            stream.write_all(&hello[..length]).unwrap();
            assert_eq!(ready(&pool, &[own], 30), []);
            if answered {
                assert!(stream.read(&mut [0; 512]).unwrap() > 0);
            }
            if shut {
                stream.shutdown(Shutdown::Write).unwrap();
            } else {
                drop(stream);
            }
            assert_eq!(ready(&pool, &[own], 10_000), [0]);
            assert!(carrying(&pool, own).is_err());
            assert!(read(&pool, own, 1).is_err());
            assert!(wait(&pool, write(&pool, own, b"x")).is_err());
            run(&pool, Operation::Close { handle: own }).unwrap();
        }
    }
}

#[test]
fn this_side_closes_at_every_stage_and_the_peer_hears_it() {
    let pool = pool(2, Pair::default());
    let (listener, port) = listen(&pool);
    let (initiator, responder) = (Initiator::new().unwrap(), Responder::new().unwrap());
    // As initiator and as responder, after 0, 1, … of the peer's messages.
    for role in [CarrierRole::Initiator, CarrierRole::Responder] {
        for stage in 0..3 {
            let (own, mut stream) = stranger(&pool, listener, port);
            let mut carrier = match role {
                CarrierRole::Initiator => responder.accept().unwrap(),
                CarrierRole::Responder => initiator.connect().unwrap(),
            };
            secure(&pool, own, role);
            for _ in 0..stage {
                let bytes = sent(&mut carrier);
                stream.write_all(&bytes).unwrap();
                ready(&pool, &[own], 20);
                stream.set_nonblocking(true).unwrap();
                while carrier.wants_read() {
                    match carrier.read_tls(&mut stream) {
                        Ok(taken) => assert!(taken.unwrap() > 0),
                        Err(_) => break,
                    }
                }
                stream.set_nonblocking(false).unwrap();
            }
            run(&pool, Operation::Close { handle: own }).unwrap();
            assert!(carrying(&pool, own).is_err(), "closed");
            // What the peer has of it is an end, told or not, never a wait.
            let mut rest = Vec::new();
            let _ = stream.read_to_end(&mut rest);
        }
    }
}

#[test]
fn a_changed_or_replayed_byte_on_the_wire_ends_the_connection() {
    let pool = pool(1, Pair::default());
    let (listener, port) = listen(&pool);
    let initiator = Initiator::new().unwrap();
    for replay in [false, true] {
        let (own, mut stream) = stranger(&pool, listener, port);
        let mut carrier = initiator.connect().unwrap();
        secure(&pool, own, CarrierRole::Responder);
        dribble(&pool, own, &mut carrier, &mut stream, |waiting| waiting);
        carrier.send(b"text").unwrap();
        let mut record = sent(&mut carrier);
        if replay {
            stream.write_all(&record).unwrap();
            assert_eq!(read_all(&pool, own, 4), b"text");
        } else {
            *record.last_mut().unwrap() ^= 1;
        }
        stream.write_all(&record).unwrap();
        let refused = read(&pool, own, 16).unwrap_err();
        assert_eq!(refused.kind, NetErrorKind::Carrier);
        // The peer hears why, and then the end.
        let told = loop {
            match carrier.read_tls(&mut stream).unwrap() {
                Ok(count) => assert!(count > 0, "the end without an alert"),
                Err(error) => break error,
            }
        };
        assert!(told.to_string().contains("BadRecordMac"), "{told}");
    }
}

#[test]
fn sixty_four_openings_are_pending_and_the_deadline_ends_the_idle_and_the_slow() {
    let pool = pool(2, Pair::default());
    let (listener, port) = listen(&pool);
    let deadline = Duration::from_millis(1_500);
    let rule = PendingRule::new(64, deadline).unwrap();
    run(&pool, Operation::Pending { listener, rule }).unwrap();
    let initiator = Initiator::new().unwrap();
    let hello = sent(&mut initiator.connect().unwrap());
    let started = Instant::now();
    let mut idle: Vec<(Handle, TcpStream)> = (0..64)
        .map(|_| {
            let one = stranger(&pool, listener, port);
            secure(&pool, one.0, CarrierRole::Responder);
            one
        })
        .collect();
    // A sixty-fifth, of honest intent, waits in the backlog and is served once there is a place.
    let mut late = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
    late.set_read_timeout(PATIENT).unwrap();
    let mut carrier = initiator.connect().unwrap();
    late.write_all(&sent(&mut carrier)).unwrap();
    let mut handles: Vec<Handle> = idle.iter().map(|(handle, _)| *handle).collect();
    handles.push(listener);
    // One of the pending says a byte of its hello at a time; none of them has anything to report,
    // and no thread is held.
    let mut said = 0;
    while started.elapsed() < Duration::from_millis(900) {
        idle[5].1.write_all(&hello[said..=said]).unwrap();
        said += 1;
        assert_eq!(ready(&pool, &handles, 50), []);
    }
    // The deadline ends them all, whatever the image does: here it waits for the listener.
    assert_eq!(ready(&pool, &[listener], 20_000), [0]);
    assert!(started.elapsed() >= deadline);
    let own = accept(&pool, listener);
    secure(&pool, own, CarrierRole::Responder);
    dribble(&pool, own, &mut carrier, &mut late, |waiting| waiting);
    run(&pool, Operation::Opened { connection: own }).unwrap();
    for (handle, stream) in &mut idle {
        assert_eq!(ready(&pool, &[*handle], 20_000), [0]);
        assert!(carrying(&pool, *handle).is_err());
        let mut rest = Vec::new();
        let _ = stream.read_to_end(&mut rest);
    }
    let writing = write(&pool, own, b"served");
    let mut text = [0; 6];
    while carrier.wants_read() {
        carrier.read_tls(&mut late).unwrap().unwrap();
    }
    carrier.reader().read_exact(&mut text).unwrap();
    assert_eq!(&text, b"served");
    wait(&pool, writing).unwrap();
}

#[test]
fn a_binding_differs_from_connection_to_connection_through_a_middle() {
    // §6.5.4: whoever stands between two ends has a connection with each, and no binding is both's.
    let pool = pool(2, Pair::default());
    let (near, middle) = secured(&pool);
    let (other, far) = secured(&pool);
    assert_eq!(binding(&pool, near, 1), binding(&pool, middle, 1));
    assert_eq!(binding(&pool, other, 1), binding(&pool, far, 1));
    assert_ne!(binding(&pool, near, 1), binding(&pool, far, 1));
}

#[test]
fn a_handshake_replayed_reaches_no_plain_byte() {
    // All that an initiator ever sent, sent again to another connection: its first message is
    // answered anew, and its second is no one's.
    let pool = pool(1, Pair::default());
    let (listener, port) = listen(&pool);
    let (initiator, responder) = (Initiator::new().unwrap(), Responder::new().unwrap());
    let (mut first, mut second) = (initiator.connect().unwrap(), responder.accept().unwrap());
    let mut heard: Vec<u8> = flights(&mut first, &mut second)
        .into_iter()
        .step_by(2)
        .flatten()
        .collect();
    first.send(b"once").unwrap();
    heard.extend(sent(&mut first));
    let (own, mut stream) = stranger(&pool, listener, port);
    secure(&pool, own, CarrierRole::Responder);
    stream.write_all(&heard).unwrap();
    assert_eq!(ready(&pool, &[own], 10_000), [0]);
    assert_eq!(
        read(&pool, own, 16).unwrap_err().kind,
        NetErrorKind::Carrier
    );
}

#[test]
fn no_ticket_resumption_or_early_data_passes_a_socket() {
    let pool = pool(2, Pair::default());
    let (listener, port) = listen(&pool);
    // An initiator that would keep a ticket gets none from the pool's responder: its handshakes
    // are full.
    let mut keeping = initiator_of(|_| {});
    let config = Arc::get_mut(&mut keeping.0).unwrap();
    config.resumption = Resumption::in_memory_sessions(8);
    config.enable_early_data = true;
    for _ in 0..2 {
        let (own, mut stream) = stranger(&pool, listener, port);
        secure(&pool, own, CarrierRole::Responder);
        let mut carrier = keeping.connect().unwrap();
        dribble(&pool, own, &mut carrier, &mut stream, |waiting| waiting);
        wait(&pool, write(&pool, own, b"x")).unwrap();
        while carrier.wants_read() {
            carrier.read_tls(&mut stream).unwrap().unwrap();
        }
        assert_eq!(carrier.0.handshake_kind(), Some(HandshakeKind::Full));
        let Connection::Client(client) = &mut carrier.0 else {
            panic!("the client")
        };
        assert_eq!(client.tls13_tickets_received(), 0);
        assert!(client.early_data().is_none());
    }
    // The pool's initiator keeps none of a responder that gives them.
    let mut giving = responder_of(|_| {});
    Arc::get_mut(&mut giving.0).unwrap().max_early_data_size = 1_024;
    for _ in 0..2 {
        let (own, mut stream) = stranger(&pool, listener, port);
        secure(&pool, own, CarrierRole::Initiator);
        let mut carrier = giving.accept().unwrap();
        dribble(&pool, own, &mut carrier, &mut stream, |waiting| waiting);
        // The tickets come before this byte.
        carrier.send(b"x").unwrap();
        stream.write_all(&sent(&mut carrier)).unwrap();
        assert_eq!(read_all(&pool, own, 1), b"x");
        assert_eq!(carrier.0.handshake_kind(), Some(HandshakeKind::Full));
    }
    // With a ticket of that responder the other initiator offers a session and sends early data,
    // of which the pool's responder gives nothing out.
    open(&keeping, &giving).unwrap();
    let (own, mut stream) = stranger(&pool, listener, port);
    secure(&pool, own, CarrierRole::Responder);
    let mut carrier = keeping.connect().unwrap();
    let Connection::Client(client) = &mut carrier.0 else {
        panic!("the client")
    };
    let mut early = client.early_data().expect("a session with early data");
    early.write_all(b"early").unwrap();
    stream.write_all(&sent(&mut carrier)).unwrap();
    let answer = run(
        &pool,
        Operation::Read {
            connection: own,
            max: 16,
            timeout: Some(Duration::from_millis(200)),
        },
    );
    assert_eq!(answer, Ok(Outcome::ReadTimedOut));
    dribble(&pool, own, &mut carrier, &mut stream, |waiting| waiting);
    assert_eq!(carrier.0.handshake_kind(), Some(HandshakeKind::Full));
    carrier.send(b"late").unwrap();
    stream.write_all(&sent(&mut carrier)).unwrap();
    assert_eq!(read(&pool, own, 16).unwrap(), b"late");
}

/// The numbers of ADR-T01's note of the slice, taken as they come (`cargo test --release -p mt-trust
/// --lib -- --ignored --nocapture measured`): a handshake's time, the rate of sealed bytes, and a
/// pass over 1,024 idle connections, which takes a limit of 2,200 open files.
#[test]
#[ignore = "a measurement, not a check"]
fn measured() {
    let pool = pool(4, Pair::default());
    // The certificate's key is made with the first.
    secured(&pool);
    let started = Instant::now();
    for _ in 0..200 {
        let (near, far) = secured(&pool);
        for handle in [near, far] {
            run(&pool, Operation::Close { handle }).unwrap();
        }
    }
    println!(
        "a connection made, secured at both ends and closed: {:?}",
        started.elapsed() / 200
    );
    let text = pattern(256 << 20, 5);
    let mut plain = None;
    for name in ["plain", "secured"] {
        let (near, far) = if name == "plain" {
            both(&pool)
        } else {
            secured(&pool)
        };
        let started = Instant::now();
        thread::scope(|scope| {
            scope.spawn(|| {
                for part in text.chunks(1 << 20) {
                    wait(&pool, write(&pool, near, part)).unwrap();
                }
            });
            let mut count = 0;
            while count < text.len() {
                count += read(&pool, far, 1 << 20).unwrap().len();
            }
        });
        let rate = text.len() as f64 / started.elapsed().as_secs_f64() / 1e6;
        println!("{name}: {rate:.0} MB/s");
        plain = plain.or(Some(rate));
    }
    let pairs: Vec<(Handle, Handle)> = (0..1_024).map(|_| secured(&pool)).collect();
    let handles: Vec<Handle> = pairs.iter().map(|(_, far)| *far).collect();
    assert_eq!(ready(&pool, &handles, 0), []);
    let started = Instant::now();
    for _ in 0..1_000 {
        assert_eq!(ready(&pool, &handles, 0), []);
    }
    println!(
        "a look at 1,024 idle secured connections: {:?}",
        started.elapsed() / 1_000
    );
    let mut woken = Duration::ZERO;
    for round in 0..200 {
        let waiting = submit(
            &pool,
            Operation::Ready {
                handles: handles.clone(),
                timeout: PATIENT,
            },
        );
        thread::sleep(Duration::from_millis(2));
        let started = Instant::now();
        write(&pool, pairs[round * 5].0, b"x");
        assert_eq!(
            wait(&pool, waiting),
            Ok(Outcome::Ready(vec![round as u16 * 5]))
        );
        woken += started.elapsed();
        read_all(&pool, handles[round * 5], 1);
    }
    println!(
        "a byte written on one of them to its report: {:?}",
        woken / 200
    );
}
