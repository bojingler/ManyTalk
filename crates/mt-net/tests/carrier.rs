//! Secured connections, one wait for many handles, and pending places (ADR-T01 F rows H7 and H8,
//! slice tessera-carrier; TESSERA §6.5.4), with a carrier of the tests' own: this crate has none.
//! `mt-trust`'s tests take the same pool through TLS 1.3.
//!
//! [`Veil`] is no protection: it hides bytes under a counter and adds a check byte, so that a test
//! sees whether what passed was sealed, whole and in order. It behaves towards the pool as TLS 1.3
//! does: a handshake of three messages, records of at most 16 KiB, an alert after a failure, a last
//! word, no reading while plain bytes are held.
//!
//! The last tests are those of a connection that is begun and answered at once (row H4's amendment,
//! slice tessera-network). [`ServicePool::distance`] makes `127.0.0.1` as far off as a test wants.

use std::io::{self, Read, Write};
use std::net::{Ipv4Addr, Shutdown, TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use mt_net::{
    BINDING_BYTES, Carrier, CarrierRole, Carriers, Carrying, Handle, Held, MAX_ATTEMPTS,
    MAX_READY_HANDLES, NetError, NetErrorKind, Operation, OperationId, Outcome, PendingRule,
    ServicePool,
};

const PATIENT: Option<Duration> = Some(Duration::from_secs(10));
const NOW: Option<Duration> = Some(Duration::ZERO);

const HELLO: u8 = 1;
const FINISHED: u8 = 2;
const DATA: u8 = 3;
const REKEY: u8 = 4;
const CLOSE: u8 = 5;
const ALERT: u8 = 6;

/// The largest record's payload.
const RECORD: usize = 16 * 1024;

/// One direction's keys: a key and the number of the next record.
#[derive(Clone, Copy, Default)]
struct Key(u64, u64);

impl Key {
    fn apply(&mut self, bytes: &mut [u8]) {
        for (at, byte) in bytes.iter_mut().enumerate() {
            let word = (self.0 ^ self.1).wrapping_mul(0x9E37_79B9_7F4A_7C15 ^ at as u64);
            *byte ^= (word >> 32) as u8;
        }
        self.1 += 1;
    }
}

/// The tests' carrier (the module's documentation).
struct Veil {
    role: CarrierRole,
    own: u64,
    peer: u64,
    handshaking: bool,
    send: Key,
    receive: Key,
    arrived: Vec<u8>,
    plain: Vec<u8>,
    out: Vec<u8>,
    closed: bool,
    failed: bool,
    rekeys: Arc<AtomicUsize>,
}

fn failure(why: &str) -> NetError {
    NetError::new(NetErrorKind::Carrier, why)
}

impl Veil {
    fn new(role: CarrierRole, own: u64, rekeys: Arc<AtomicUsize>) -> Veil {
        let mut veil = Veil {
            role,
            own,
            peer: 0,
            handshaking: true,
            send: Key::default(),
            receive: Key::default(),
            arrived: Vec::new(),
            plain: Vec::new(),
            out: Vec::new(),
            closed: false,
            failed: false,
            rekeys,
        };
        if role == CarrierRole::Initiator {
            veil.record(HELLO, &own.to_be_bytes());
        }
        veil
    }

    fn record(&mut self, kind: u8, payload: &[u8]) {
        self.out.push(kind);
        self.out
            .extend_from_slice(&(payload.len() as u16).to_be_bytes());
        self.out.extend_from_slice(payload);
    }

    fn agree(&mut self, peer: &[u8]) -> Result<(), NetError> {
        self.peer = u64::from_be_bytes(peer.try_into().map_err(|_| failure("a bad hello"))?);
        self.send = Key(self.own ^ self.peer.rotate_left(1), 0);
        self.receive = Key(self.peer ^ self.own.rotate_left(1), 0);
        Ok(())
    }

    fn act_on(&mut self, kind: u8, payload: &[u8]) -> Result<(), NetError> {
        match (kind, self.role, self.handshaking) {
            (HELLO, CarrierRole::Responder, true) => {
                self.agree(payload)?;
                let own = self.own;
                self.record(HELLO, &own.to_be_bytes());
            }
            (HELLO, CarrierRole::Initiator, true) => {
                self.agree(payload)?;
                self.record(FINISHED, &[]);
                self.handshaking = false;
            }
            (FINISHED, CarrierRole::Responder, true) if self.peer != 0 => self.handshaking = false,
            // Also during the handshake, as no carrier should: the pool is not to give it out.
            (DATA, _, _) => {
                let mut bytes = payload.to_vec();
                self.receive.apply(&mut bytes);
                let sum = bytes.pop().ok_or_else(|| failure("an empty record"))?;
                if bytes.iter().fold(0u8, |sum, byte| sum.wrapping_add(*byte)) != sum {
                    return Err(failure("a record that is not the peer's"));
                }
                self.plain.extend_from_slice(&bytes);
            }
            (REKEY, _, false) => self.receive.0 = self.receive.0.rotate_left(7),
            (CLOSE, _, _) => self.closed = true,
            (ALERT, _, _) => return Err(failure("the peer refused")),
            _ => return Err(failure("an unexpected record")),
        }
        Ok(())
    }

    fn act(&mut self) -> Result<(), NetError> {
        while self.arrived.len() >= 3 {
            let length = usize::from(u16::from_be_bytes([self.arrived[1], self.arrived[2]]));
            if !(HELLO..=ALERT).contains(&self.arrived[0]) {
                return Err(failure("no record"));
            }
            if self.arrived.len() < 3 + length {
                break;
            }
            let record: Vec<u8> = self.arrived.drain(..3 + length).collect();
            self.act_on(record[0], &record[3..])?;
        }
        Ok(())
    }
}

impl Carrier for Veil {
    fn take(&mut self, from: &mut dyn Read) -> io::Result<Result<usize, NetError>> {
        assert!(self.wants_read(), "read while it wants none");
        let mut buffer = [0; 4096];
        let count = from.read(&mut buffer)?;
        self.arrived.extend_from_slice(&buffer[..count]);
        if let Err(error) = self.act() {
            self.failed = true;
            self.record(ALERT, &[]);
            return Ok(Err(error));
        }
        Ok(Ok(count))
    }

    fn give(&mut self, to: &mut dyn Write) -> io::Result<usize> {
        let count = to.write(&self.out)?;
        self.out.drain(..count);
        Ok(count)
    }

    fn wants_read(&self) -> bool {
        self.plain.is_empty()
            && !self.closed
            && !self.failed
            && !(self.handshaking && self.wants_write())
    }

    fn wants_write(&self) -> bool {
        !self.out.is_empty()
    }

    fn is_handshaking(&self) -> bool {
        self.handshaking
    }

    fn held(&mut self) -> Held<'_> {
        match (self.plain.is_empty(), self.closed) {
            (false, _) => Held::Bytes(&self.plain),
            (true, true) => Held::Closed,
            (true, false) => Held::Nothing,
        }
    }

    fn consume(&mut self, count: usize) {
        self.plain.drain(..count);
    }

    fn seal(&mut self, bytes: &[u8]) -> Result<usize, NetError> {
        assert!(!self.handshaking, "sealed during the handshake");
        let mut taken = 0;
        for part in bytes.chunks(RECORD) {
            if self.out.len() >= 1 << 16 {
                break;
            }
            let mut payload = part.to_vec();
            payload.push(part.iter().fold(0u8, |sum, byte| sum.wrapping_add(*byte)));
            self.send.apply(&mut payload);
            self.record(DATA, &payload);
            taken += part.len();
        }
        Ok(taken)
    }

    fn binding(&self, context: &[u8; BINDING_BYTES]) -> Result<[u8; BINDING_BYTES], NetError> {
        assert!(!self.handshaking, "a binding during the handshake");
        let mut binding = *context;
        let shared = (self.own ^ self.peer).to_be_bytes();
        for (byte, key) in binding.iter_mut().zip(shared.iter().cycle()) {
            *byte ^= key;
        }
        Ok(binding)
    }

    fn rekey(&mut self) -> Result<(), NetError> {
        assert!(!self.handshaking, "a rekeying during the handshake");
        self.rekeys.fetch_add(1, Ordering::Relaxed);
        self.record(REKEY, &[]);
        self.send.0 = self.send.0.rotate_left(7);
        Ok(())
    }

    fn close(&mut self) {
        self.record(CLOSE, &[]);
    }
}

/// The maker, which counts the rekeyings of all it made.
#[derive(Default)]
struct Veils {
    made: AtomicU64,
    rekeys: Arc<AtomicUsize>,
}

impl Veils {
    fn veil(&self, role: CarrierRole) -> Veil {
        let number = self.made.fetch_add(1, Ordering::Relaxed) + 1;
        let own = number.wrapping_mul(0xD134_2543_DE82_EF95) | 1;
        Veil::new(role, own, Arc::clone(&self.rekeys))
    }
}

impl Carriers for Veils {
    fn carrier(&self, role: CarrierRole) -> Result<Box<dyn Carrier>, NetError> {
        Ok(Box::new(self.veil(role)))
    }
}

fn submit(pool: &ServicePool, operation: Operation) -> OperationId {
    pool.submit(operation).unwrap()
}

fn wait(pool: &ServicePool, id: OperationId) -> Result<Outcome, NetError> {
    pool.completions()
        .wait_for(id, Some(Duration::from_secs(30)))
        .expect("a completion within thirty seconds")
        .result
}

fn run(pool: &ServicePool, operation: Operation) -> Result<Outcome, NetError> {
    wait(pool, submit(pool, operation))
}

fn kind(result: Result<Outcome, NetError>) -> NetErrorKind {
    result.expect_err("a refusal").kind
}

fn listen(pool: &ServicePool) -> (Handle, u16) {
    let addr = (Ipv4Addr::LOCALHOST, 0).into();
    match run(pool, Operation::Listen { addr }) {
        Ok(Outcome::Listening { listener, port }) => (listener, port),
        other => panic!("unexpected {other:?}"),
    }
}

fn try_accept(pool: &ServicePool, listener: Handle, timeout: Duration) -> Option<Handle> {
    let timeout = Some(timeout);
    match run(pool, Operation::Accept { listener, timeout }) {
        Ok(Outcome::Accepted { connection, .. }) => Some(connection),
        Ok(Outcome::AcceptTimedOut) => None,
        other => panic!("unexpected {other:?}"),
    }
}

fn accept(pool: &ServicePool, listener: Handle) -> Handle {
    try_accept(pool, listener, Duration::from_secs(10)).expect("a connection")
}

fn connect(pool: &ServicePool, port: u16) -> Handle {
    let addr = (Ipv4Addr::LOCALHOST, port).into();
    let timeout = PATIENT;
    match run(pool, Operation::Connect { addr, timeout }) {
        Ok(Outcome::Connected { connection }) => connection,
        other => panic!("unexpected {other:?}"),
    }
}

/// A pool with the tests' carriers.
fn pool(threads: usize) -> (ServicePool, Arc<Veils>) {
    let pool = ServicePool::new(threads);
    let veils = Arc::new(Veils::default());
    pool.carry_with(Arc::clone(&veils) as Arc<dyn Carriers>);
    (pool, veils)
}

/// Both ends of a connection of `pool`: the connecting one and the accepted one.
fn pair(pool: &ServicePool) -> (Handle, Handle) {
    let (listener, port) = listen(pool);
    let near = connect(pool, port);
    let far = accept(pool, listener);
    run(pool, Operation::Close { handle: listener }).unwrap();
    (near, far)
}

/// A connection of `pool` whose other end is the test's own socket.
fn with_stranger(pool: &ServicePool) -> (Handle, TcpStream) {
    let (listener, port) = listen(pool);
    let stranger = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
    stranger.set_nodelay(true).unwrap();
    stranger.set_read_timeout(PATIENT).unwrap();
    let own = accept(pool, listener);
    run(pool, Operation::Close { handle: listener }).unwrap();
    (own, stranger)
}

fn secure(pool: &ServicePool, connection: Handle, role: CarrierRole) -> Result<Outcome, NetError> {
    run(pool, Operation::Secure { connection, role })
}

fn carrying(pool: &ServicePool, connection: Handle) -> Result<Carrying, NetError> {
    match run(pool, Operation::Carrier { connection })? {
        Outcome::Carrying(carrying) => Ok(carrying),
        other => panic!("unexpected {other:?}"),
    }
}

fn ready(pool: &ServicePool, handles: &[Handle], timeout: Option<Duration>) -> Vec<u16> {
    let handles = handles.to_vec();
    match run(pool, Operation::Ready { handles, timeout }) {
        Ok(Outcome::Ready(places)) => places,
        other => panic!("unexpected {other:?}"),
    }
}

fn secured_pair(pool: &ServicePool) -> (Handle, Handle) {
    let (near, far) = pair(pool);
    secure(pool, near, CarrierRole::Initiator).unwrap();
    secure(pool, far, CarrierRole::Responder).unwrap();
    let started = Instant::now();
    while carrying(pool, near).unwrap() != Carrying::Secured
        || carrying(pool, far).unwrap() != Carrying::Secured
    {
        assert!(started.elapsed() < Duration::from_secs(10), "no handshake");
        ready(pool, &[near, far], Some(Duration::from_millis(20)));
    }
    (near, far)
}

fn read_op(connection: Handle, max: usize, timeout: Option<Duration>) -> Operation {
    Operation::Read {
        connection,
        max,
        timeout,
    }
}

fn write_op(connection: Handle, bytes: &[u8], timeout: Option<Duration>) -> Operation {
    Operation::Write {
        connection,
        bytes: bytes.to_vec(),
        timeout,
    }
}

/// Exactly `count` bytes.
fn read_all(pool: &ServicePool, connection: Handle, count: usize) -> Vec<u8> {
    let mut bytes = Vec::new();
    while bytes.len() < count {
        match run(
            pool,
            read_op(connection, (count - bytes.len()).min(1 << 20), PATIENT),
        ) {
            Ok(Outcome::Data(data)) if !data.is_empty() => bytes.extend(data),
            other => panic!("{} of {count} bytes, then {other:?}", bytes.len()),
        }
    }
    bytes
}

/// `count` bytes that differ from place to place.
fn pattern(count: usize, seed: usize) -> Vec<u8> {
    (0..count)
        .map(|at| (at.wrapping_mul(31) ^ (at >> 8) ^ seed) as u8)
        .collect()
}

/// Everything `from` has to send.
fn sent(from: &mut Veil) -> Vec<u8> {
    std::mem::take(&mut from.out)
}

/// Lets `to` take what arrives at `stream` until `until` holds.
fn take_until(to: &mut Veil, stream: &mut TcpStream, until: impl Fn(&Veil) -> bool) {
    while !until(to) {
        let count = to.take(stream).unwrap().unwrap();
        assert!(count > 0, "the pool's end closed");
    }
}

/// A secured connection of `pool`, and the test's own end of it with its carrier.
fn with_secured_stranger(pool: &ServicePool, veils: &Veils) -> (Handle, TcpStream, Veil) {
    let (own, mut stranger) = with_stranger(pool);
    secure(pool, own, CarrierRole::Responder).unwrap();
    let mut veil = veils.veil(CarrierRole::Initiator);
    stranger.write_all(&sent(&mut veil)).unwrap();
    assert_eq!(ready(pool, &[own], Some(Duration::from_millis(60))), []);
    take_until(&mut veil, &mut stranger, |veil| !veil.handshaking);
    stranger.write_all(&sent(&mut veil)).unwrap();
    assert_eq!(ready(pool, &[own], PATIENT), [0]);
    assert_eq!(carrying(pool, own).unwrap(), Carrying::Secured);
    (own, stranger, veil)
}

#[test]
fn bytes_go_both_ways_and_both_ends_share_a_binding() {
    let (pool, _) = pool(2);
    let (near, far) = pair(&pool);
    assert_eq!(carrying(&pool, near).unwrap(), Carrying::Plain);
    secure(&pool, near, CarrierRole::Initiator).unwrap();
    assert_eq!(carrying(&pool, near).unwrap(), Carrying::Handshaking);
    secure(&pool, far, CarrierRole::Responder).unwrap();
    // No operation is for the handshake alone: a write and a read take it to its end.
    let reading = submit(&pool, read_op(far, 64, PATIENT));
    assert_eq!(
        run(&pool, write_op(near, b"ping", PATIENT)),
        Ok(Outcome::Written(4))
    );
    assert_eq!(wait(&pool, reading), Ok(Outcome::Data(b"ping".to_vec())));
    run(&pool, write_op(far, b"pong", PATIENT)).unwrap();
    assert_eq!(read_all(&pool, near, 4), b"pong");
    assert_eq!(carrying(&pool, near).unwrap(), Carrying::Secured);
    assert_eq!(carrying(&pool, far).unwrap(), Carrying::Secured);

    let binding = |connection, context| {
        run(
            &pool,
            Operation::Exporter {
                connection,
                context: [context; BINDING_BYTES],
            },
        )
        .unwrap()
    };
    assert_eq!(binding(near, 1), binding(far, 1));
    assert_ne!(binding(near, 1), binding(far, 2));
    let (other, _) = secured_pair(&pool);
    assert_ne!(binding(other, 1), binding(near, 1));

    // Many records, and a change of keys among them.
    let bytes = pattern(200_000, 1);
    run(&pool, write_op(near, &bytes[..100_000], PATIENT)).unwrap();
    run(&pool, Operation::Rekey { connection: near }).unwrap();
    let writing = submit(&pool, write_op(near, &bytes[100_000..], PATIENT));
    assert_eq!(read_all(&pool, far, bytes.len()), bytes);
    assert_eq!(wait(&pool, writing), Ok(Outcome::Written(100_000)));
    // Nothing more: a read waits its time, one of no time only looks.
    assert_eq!(
        run(&pool, read_op(far, 1, Some(Duration::from_millis(30)))),
        Ok(Outcome::ReadTimedOut)
    );
    assert_eq!(run(&pool, read_op(far, 1, NOW)), Ok(Outcome::ReadTimedOut));
}

#[test]
fn a_connection_is_secured_once_and_before_any_byte() {
    let (pool, _) = pool(3);
    let refused = NetErrorKind::InvalidArgument;
    let exporter = |connection| Operation::Exporter {
        connection,
        context: [0; BINDING_BYTES],
    };
    // Written, and read.
    let (near, far) = pair(&pool);
    assert_eq!(kind(run(&pool, exporter(near))), refused);
    let rekey = Operation::Rekey { connection: near };
    assert_eq!(kind(run(&pool, rekey)), refused);
    run(&pool, write_op(near, b"x", PATIENT)).unwrap();
    assert_eq!(kind(secure(&pool, near, CarrierRole::Initiator)), refused);
    assert_eq!(read_all(&pool, far, 1), b"x");
    assert_eq!(kind(secure(&pool, far, CarrierRole::Responder)), refused);
    // Being read: what the read would answer was said before the handshake.
    let (near, far) = pair(&pool);
    let reading = submit(&pool, read_op(near, 1, PATIENT));
    while pool.in_flight() == 0 {
        thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(kind(secure(&pool, near, CarrierRole::Initiator)), refused);
    run(&pool, write_op(far, b"y", PATIENT)).unwrap();
    assert_eq!(wait(&pool, reading), Ok(Outcome::Data(b"y".to_vec())));
    // A read that found nothing is none.
    let (near, _far) = pair(&pool);
    let nothing = run(&pool, read_op(near, 1, Some(Duration::from_millis(5))));
    assert_eq!(nothing, Ok(Outcome::ReadTimedOut));
    secure(&pool, near, CarrierRole::Initiator).unwrap();
    assert_eq!(kind(secure(&pool, near, CarrierRole::Initiator)), refused);
    // Before the handshake is over there is nothing to export and no key to change.
    assert_eq!(kind(run(&pool, exporter(near))), refused);
    let rekey = Operation::Rekey { connection: near };
    assert_eq!(kind(run(&pool, rekey)), refused);
    // A handle that is not open, and a host without a carrier.
    assert_eq!(
        kind(secure(&pool, Handle(9_999), CarrierRole::Initiator)),
        NetErrorKind::InvalidHandle
    );
    let bare = ServicePool::new(1);
    let (near, _far) = pair(&bare);
    assert_eq!(
        kind(secure(&bare, near, CarrierRole::Initiator)),
        NetErrorKind::Unsupported
    );
    // Which leaves the connection as it was.
    run(&bare, write_op(near, b"x", PATIENT)).unwrap();
}

#[test]
fn what_an_unfinished_handshake_delivered_is_not_given_out() {
    let (pool, veils) = pool(1);
    let (own, mut stranger) = with_stranger(&pool);
    secure(&pool, own, CarrierRole::Responder).unwrap();
    let mut veil = veils.veil(CarrierRole::Initiator);
    stranger.write_all(&sent(&mut veil)).unwrap();
    assert_eq!(ready(&pool, &[own], Some(Duration::from_millis(60))), []);
    take_until(&mut veil, &mut stranger, |veil| !veil.handshaking);
    // Data before the last message of the handshake, which the tests' carrier takes and holds.
    let finished = sent(&mut veil);
    veil.seal(b"early").unwrap();
    stranger.write_all(&sent(&mut veil)).unwrap();
    let time = Some(Duration::from_millis(60));
    assert_eq!(
        run(&pool, read_op(own, 64, time)),
        Ok(Outcome::ReadTimedOut)
    );
    assert_eq!(ready(&pool, &[own], time), []);
    assert_eq!(carrying(&pool, own).unwrap(), Carrying::Handshaking);
    // A write of a time that passes has sent nothing.
    assert_eq!(
        run(&pool, write_op(own, b"early", time)),
        Ok(Outcome::Written(0))
    );
    drop(finished);
}

#[test]
fn a_failure_is_every_later_operations_answer_and_the_peer_is_told() {
    let (pool, veils) = pool(2);
    let failed = |own: Handle| {
        let exporter = Operation::Exporter {
            connection: own,
            context: [0; BINDING_BYTES],
        };
        for operation in [
            read_op(own, 64, PATIENT),
            write_op(own, b"x", PATIENT),
            exporter,
            Operation::Rekey { connection: own },
            Operation::Carrier { connection: own },
            Operation::Shutdown { connection: own },
        ] {
            assert_eq!(kind(run(&pool, operation)), NetErrorKind::Carrier);
        }
        assert_eq!(ready(&pool, &[own], PATIENT), [0]);
    };
    // In the handshake: what comes is no record.
    let (own, mut stranger) = with_stranger(&pool);
    secure(&pool, own, CarrierRole::Responder).unwrap();
    stranger.write_all(b"GET / HTTP/1.1\r\n\r\n").unwrap();
    assert_eq!(ready(&pool, &[own], PATIENT), [0]);
    failed(own);
    let mut told = [0; 3];
    stranger.read_exact(&mut told).unwrap();
    assert_eq!(told, [ALERT, 0, 0]);
    // After it: a record changed on its way, behind one that is whole and not read yet.
    let (own, mut stranger, mut veil) = with_secured_stranger(&pool, &veils);
    veil.seal(b"whole").unwrap();
    veil.seal(b"changed").unwrap();
    let mut bytes = sent(&mut veil);
    *bytes.last_mut().unwrap() ^= 1;
    stranger.write_all(&bytes).unwrap();
    assert_eq!(ready(&pool, &[own], PATIENT), [0]);
    failed(own);
    stranger.read_exact(&mut told).unwrap();
    assert_eq!(told, [ALERT, 0, 0]);
    run(&pool, Operation::Close { handle: own }).unwrap();
    assert_eq!(stranger.read(&mut told).unwrap(), 0);
    // The peer's own alert.
    let (own, mut stranger, mut veil) = with_secured_stranger(&pool, &veils);
    veil.record(ALERT, &[]);
    stranger.write_all(&sent(&mut veil)).unwrap();
    failed(own);
}

#[test]
fn the_peers_word_is_an_end_and_a_cut_is_an_error() {
    let (pool, veils) = pool(2);
    let data = |bytes: &[u8]| Ok(Outcome::Data(bytes.to_vec()));
    // Its word: the bytes before it, then the end, as often as it is asked for; the other direction
    // goes on.
    let (own, mut stranger, mut veil) = with_secured_stranger(&pool, &veils);
    veil.seal(b"last").unwrap();
    veil.close();
    stranger.write_all(&sent(&mut veil)).unwrap();
    assert_eq!(run(&pool, read_op(own, 64, PATIENT)), data(b"last"));
    for _ in 0..2 {
        assert_eq!(ready(&pool, &[own], PATIENT), [0]);
        assert_eq!(run(&pool, read_op(own, 64, PATIENT)), data(b""));
    }
    run(&pool, write_op(own, b"still", PATIENT)).unwrap();
    veil.closed = false;
    take_until(&mut veil, &mut stranger, |veil| veil.plain.len() == 5);
    assert_eq!(veil.plain, b"still");
    // Its end without a word: the bytes before it, then the error.
    let (own, mut stranger, mut veil) = with_secured_stranger(&pool, &veils);
    veil.seal(b"last").unwrap();
    stranger.write_all(&sent(&mut veil)).unwrap();
    stranger.shutdown(Shutdown::Write).unwrap();
    assert_eq!(run(&pool, read_op(own, 64, PATIENT)), data(b"last"));
    for _ in 0..2 {
        assert_eq!(ready(&pool, &[own], PATIENT), [0]);
        assert_eq!(
            kind(run(&pool, read_op(own, 64, PATIENT))),
            NetErrorKind::ConnectionClosed
        );
    }
    assert_eq!(
        kind(run(&pool, write_op(own, b"x", PATIENT))),
        NetErrorKind::ConnectionClosed
    );
    // In the handshake.
    let (own, stranger) = with_stranger(&pool);
    secure(&pool, own, CarrierRole::Initiator).unwrap();
    drop(stranger);
    assert_eq!(ready(&pool, &[own], PATIENT), [0]);
    assert_eq!(
        kind(run(&pool, Operation::Carrier { connection: own })),
        NetErrorKind::ConnectionClosed
    );
    // This side's: `netShutdown` is a word, and the last one; the other direction goes on.
    let (near, far) = secured_pair(&pool);
    run(&pool, write_op(near, b"bye", PATIENT)).unwrap();
    run(&pool, Operation::Shutdown { connection: near }).unwrap();
    run(&pool, Operation::Shutdown { connection: near }).unwrap();
    assert_eq!(
        kind(run(&pool, write_op(near, b"x", PATIENT))),
        NetErrorKind::ConnectionClosed
    );
    assert_eq!(read_all(&pool, far, 3), b"bye");
    assert_eq!(run(&pool, read_op(far, 1, PATIENT)), data(b""));
    run(&pool, write_op(far, b"answer", PATIENT)).unwrap();
    assert_eq!(read_all(&pool, near, 6), b"answer");
    // And so is `netClose`.
    run(&pool, Operation::Close { handle: far }).unwrap();
    assert_eq!(run(&pool, read_op(near, 1, PATIENT)), data(b""));
}

#[test]
fn a_read_that_waits_holds_no_write_up_nor_the_other_way_round() {
    let (pool, _) = pool(4);
    let (near, far) = secured_pair(&pool);
    // Two reads wait, one at each end; the writes pass by them.
    let reading = submit(&pool, read_op(near, 64, PATIENT));
    let started = Instant::now();
    for round in 0..50u8 {
        run(&pool, write_op(near, &[round], PATIENT)).unwrap();
        assert_eq!(read_all(&pool, far, 1), [round]);
    }
    assert!(started.elapsed() < Duration::from_secs(5));
    run(&pool, write_op(far, b"at last", PATIENT)).unwrap();
    assert_eq!(wait(&pool, reading), Ok(Outcome::Data(b"at last".to_vec())));
    // Both directions full at once, each end written and read by two threads.
    let (one, other) = (pattern(6 << 20, 1), pattern(6 << 20, 2));
    thread::scope(|scope| {
        for (end, bytes) in [(near, &one), (far, &other)] {
            let pool = &pool;
            scope.spawn(move || {
                let written = run(pool, write_op(end, bytes, Some(Duration::from_secs(30))));
                assert_eq!(written, Ok(Outcome::Written(bytes.len())));
            });
        }
        for (end, bytes) in [(near, &other), (far, &one)] {
            let pool = &pool;
            scope.spawn(move || assert!(read_all(pool, end, bytes.len()) == *bytes));
        }
    });
}

/// A peer that reads nothing: a write answers what it sealed when its time has passed, a second one
/// waits behind the record the socket took in part, and once the peer reads every record comes whole
/// and in order. Windows' loopback buffers more than a test should send (ADR-024 B.12).
#[cfg(not(windows))]
#[test]
fn a_record_sent_in_part_is_finished_before_the_next() {
    let (pool, veils) = pool(2);
    let (own, mut stranger, mut veil) = with_secured_stranger(&pool, &veils);
    let bytes = pattern(32 << 20, 3);
    let time = Some(Duration::from_millis(300));
    let written = match run(&pool, write_op(own, &bytes, time)) {
        Ok(Outcome::Written(count)) => count,
        other => panic!("unexpected {other:?}"),
    };
    assert!(0 < written && written < bytes.len(), "{written}");
    assert_eq!(
        run(
            &pool,
            write_op(own, b"behind", Some(Duration::from_millis(60)))
        ),
        Ok(Outcome::Written(0))
    );
    // Its keys change behind what waits, and its last word comes behind all.
    run(&pool, Operation::Rekey { connection: own }).unwrap();
    let writing = submit(&pool, write_op(own, b"after", PATIENT));
    let mut read = Vec::new();
    while read.len() < written + 5 {
        veil.take(&mut stranger).unwrap().unwrap();
        read.append(&mut veil.plain);
    }
    assert_eq!(wait(&pool, writing), Ok(Outcome::Written(5)));
    assert!(read[..written] == bytes[..written]);
    assert_eq!(&read[written..], b"after");
}

/// What a write sealed and the socket did not take goes out with the next wait, also where the
/// connection is ready all the time, since something stands on it that nobody reads.
#[test]
fn what_was_sealed_goes_out_though_something_stands_unread() {
    let (pool, veils) = pool(2);
    let (own, mut stream, mut veil) = with_secured_stranger(&pool, &veils);
    let text = pattern(1 << 20, 5);
    let mut count = 0;
    // Until the socket takes no more: the last record sealed is in the carrier, whole or in part.
    loop {
        let Ok(Outcome::Written(written)) = run(&pool, write_op(own, &text, NOW)) else {
            panic!("a write fails");
        };
        count += written;
        if written < text.len() {
            break;
        }
        if count >= 256 << 20 {
            eprintln!("skipped: this system's loopback takes 256 MiB that nobody reads");
            return;
        }
    }
    veil.seal(b"!").unwrap();
    stream.write_all(&sent(&mut veil)).unwrap();
    assert_eq!(ready(&pool, &[own], PATIENT), [0]);
    let read = AtomicUsize::new(0);
    thread::scope(|scope| {
        scope.spawn(|| {
            stream
                .set_read_timeout(Some(Duration::from_secs(1)))
                .unwrap();
            let mut bytes = vec![0; 1 << 16];
            while read.load(Ordering::Acquire) < count {
                let Ok(taken) = stream.read(&mut bytes) else {
                    return;
                };
                let mut from = &bytes[..taken];
                while !from.is_empty() {
                    veil.take(&mut from).unwrap().unwrap();
                    read.fetch_add(veil.plain.len(), Ordering::AcqRel);
                    veil.plain.clear();
                }
            }
        });
        // Nobody reads the byte nor writes; the wait alone is asked.
        let started = Instant::now();
        while read.load(Ordering::Acquire) < count && started.elapsed() < Duration::from_secs(5) {
            assert_eq!(ready(&pool, &[own], NOW), [0]);
        }
    });
    assert_eq!(read.into_inner(), count);
}

#[test]
fn keys_are_not_changed_without_end_while_nothing_is_written() {
    let (pool, veils) = pool(1);
    let (near, far) = secured_pair(&pool);
    for _ in 0..40 {
        run(&pool, Operation::Rekey { connection: near }).unwrap();
    }
    assert_eq!(veils.rekeys.load(Ordering::Relaxed), 16);
    run(&pool, write_op(near, b"x", PATIENT)).unwrap();
    assert_eq!(read_all(&pool, far, 1), b"x");
    run(&pool, Operation::Rekey { connection: near }).unwrap();
    assert_eq!(veils.rekeys.load(Ordering::Relaxed), 17);
}

#[test]
fn one_wait_answers_all_that_have_something() {
    let (pool, veils) = pool(2);
    let (listener, port) = listen(&pool);
    let (own, mut stranger, mut veil) = with_secured_stranger(&pool, &veils);
    let mut plain: Vec<(Handle, TcpStream)> = (0..12).map(|_| with_stranger(&pool)).collect();
    let mut all: Vec<Handle> = plain.iter().map(|(handle, _)| *handle).collect();
    all.push(own);
    all.push(listener);
    // Nothing: the time passes, or it is no time.
    let started = Instant::now();
    let time = Duration::from_millis(80);
    assert_eq!(ready(&pool, &all, Some(time)), []);
    assert!(started.elapsed() >= time);
    assert_eq!(ready(&pool, &all, NOW), []);
    assert_eq!(ready(&pool, &[], NOW), []);
    // One ends the wait of all.
    let waiting = submit(
        &pool,
        Operation::Ready {
            handles: all.clone(),
            timeout: None,
        },
    );
    thread::sleep(Duration::from_millis(40));
    plain[7].1.write_all(b"x").unwrap();
    assert_eq!(wait(&pool, waiting), Ok(Outcome::Ready(vec![7])));
    // Part of a record is nothing; the whole is.
    assert_eq!(read_all(&pool, all[7], 1), b"x");
    veil.seal(b"record").unwrap();
    let record = sent(&mut veil);
    stranger.write_all(&record[..5]).unwrap();
    assert_eq!(ready(&pool, &all, Some(Duration::from_millis(60))), []);
    stranger.write_all(&record[5..]).unwrap();
    assert_eq!(ready(&pool, &all, PATIENT), [12]);
    // What the carrier holds stays reported until it is read whole, though the socket is empty.
    assert_eq!(read_all(&pool, own, 2), b"re");
    assert_eq!(ready(&pool, &all, PATIENT), [12]);
    assert_eq!(read_all(&pool, own, 4), b"cord");
    assert_eq!(ready(&pool, &all, NOW), []);
    // An end, a connection to accept, and a handle that is closed: all at once.
    plain[3].1.shutdown(Shutdown::Write).unwrap();
    let _caller = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
    run(&pool, Operation::Close { handle: all[9] }).unwrap();
    let started = Instant::now();
    while ready(&pool, &all, PATIENT) != [3, 9, 13] {
        assert!(started.elapsed() < Duration::from_secs(10));
    }
    accept(&pool, listener);
    // A close and the pool's stop end a wait.
    let waiting = submit(
        &pool,
        Operation::Ready {
            handles: vec![all[5]],
            timeout: None,
        },
    );
    thread::sleep(Duration::from_millis(40));
    run(&pool, Operation::Close { handle: all[5] }).unwrap();
    assert_eq!(wait(&pool, waiting), Ok(Outcome::Ready(vec![0])));
    // More than the bound.
    let handles = vec![all[0]; MAX_READY_HANDLES + 1];
    let timeout = NOW;
    assert_eq!(
        kind(run(&pool, Operation::Ready { handles, timeout })),
        NetErrorKind::InvalidArgument
    );
    let waiting = submit(
        &pool,
        Operation::Ready {
            handles: vec![all[0]],
            timeout: None,
        },
    );
    thread::sleep(Duration::from_millis(40));
    pool.shutdown();
    let stopped = pool.completions().take(waiting).unwrap().result;
    assert!(
        matches!(&stopped, Ok(Outcome::Ready(_)))
            || matches!(&stopped, Err(error) if error.kind == NetErrorKind::PoolShutDown),
        "{stopped:?}"
    );
}

/// A listener under a server's admission is not waited for: its backlog says nothing of its accept.
#[test]
fn a_listener_under_an_admission_is_refused() {
    let (pool, _) = pool(1);
    pool.admit_listens(Some(mt_net::AdmissionRule::for_descriptors(None)));
    let (listener, _) = listen(&pool);
    let ready = Operation::Ready {
        handles: vec![listener],
        timeout: NOW,
    };
    assert_eq!(kind(run(&pool, ready)), NetErrorKind::InvalidArgument);
    assert_eq!(
        kind(hold(&pool, listener, 1, 1_000)),
        NetErrorKind::InvalidArgument
    );
}

fn hold(
    pool: &ServicePool,
    listener: Handle,
    places: usize,
    millis: u64,
) -> Result<Outcome, NetError> {
    let rule = PendingRule::new(places, Duration::from_millis(millis)).unwrap();
    run(pool, Operation::Pending { listener, rule })
}

fn opened(pool: &ServicePool, connection: Handle) -> Result<Outcome, NetError> {
    run(pool, Operation::Opened { connection })
}

const SHORT: Duration = Duration::from_millis(40);

#[test]
fn sixty_four_are_pending_and_the_next_waits_in_the_backlog() {
    let (pool, _) = pool(2);
    let (one, one_port) = listen(&pool);
    let (other, other_port) = listen(&pool);
    // One count over both listeners.
    hold(&pool, one, 64, 60_000).unwrap();
    hold(&pool, other, 64, 60_000).unwrap();
    assert_eq!(
        kind(hold(&pool, one, 65, 60_000)),
        NetErrorKind::InvalidArgument
    );
    let mut strangers = Vec::new();
    let mut accepted = Vec::new();
    for at in 0..64 {
        let (listener, port) = [(one, one_port), (other, other_port)][at % 2];
        strangers.push(TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap());
        accepted.push(accept(&pool, listener));
    }
    // The next of either waits, and its listener has nothing to report.
    let mut late: Vec<TcpStream> = [one_port, other_port]
        .map(|port| TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap())
        .into();
    late[0].write_all(b"patience").unwrap();
    assert_eq!(try_accept(&pool, one, SHORT), None);
    assert_eq!(try_accept(&pool, other, SHORT), None);
    assert_eq!(ready(&pool, &[one, other], Some(SHORT)), []);
    // One that opened gives its place to the next, once; one that is closed does too.
    opened(&pool, accepted[10]).unwrap();
    opened(&pool, accepted[10]).unwrap();
    assert_eq!(ready(&pool, &[one, other], PATIENT), [0, 1]);
    let next = accept(&pool, one);
    assert_eq!(read_all(&pool, next, 8), b"patience");
    assert_eq!(try_accept(&pool, other, SHORT), None);
    run(
        &pool,
        Operation::Close {
            handle: accepted[11],
        },
    )
    .unwrap();
    accept(&pool, other);
    // The one that opened is a connection as any other.
    run(&pool, write_op(accepted[10], b"open", PATIENT)).unwrap();
    strangers[10].set_read_timeout(PATIENT).unwrap();
    let mut read = [0; 4];
    strangers[10].read_exact(&mut read).unwrap();
    assert_eq!(&read, b"open");
}

#[test]
fn the_deadline_closes_what_has_not_opened_whatever_is_done_with_it() {
    let (pool, _) = pool(3);
    let (listener, port) = listen(&pool);
    hold(&pool, listener, 4, 400).unwrap();
    let mut strangers: Vec<TcpStream> = (0..5)
        .map(|_| TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap())
        .collect();
    let started = Instant::now();
    let accepted: Vec<Handle> = (0..4).map(|_| accept(&pool, listener)).collect();
    // The first opens. The second is read all the time, the third says a byte now and then, and the
    // fourth nobody looks at.
    opened(&pool, accepted[0]).unwrap();
    let reading = submit(&pool, read_op(accepted[1], 1, None));
    while started.elapsed() < Duration::from_millis(300) {
        strangers[2].write_all(b".").unwrap();
        thread::sleep(Duration::from_millis(50));
    }
    // The fifth took the first one's place, and has its own time.
    let fifth = accept(&pool, listener);
    // As a read that meets a close: the end, or the handle that is no more.
    let read = wait(&pool, reading);
    assert!(
        matches!(&read, Ok(Outcome::Data(data)) if data.is_empty())
            || matches!(&read, Err(error) if error.kind == NetErrorKind::InvalidHandle),
        "{read:?}"
    );
    let late = started.elapsed();
    assert!(late >= Duration::from_millis(400), "{late:?}");
    assert!(late < Duration::from_secs(5), "{late:?}");
    for (at, stranger) in strangers.iter_mut().enumerate().skip(1).take(3) {
        stranger.set_read_timeout(PATIENT).unwrap();
        // The third's bytes were not read, for which some systems reset the connection.
        assert!(matches!(stranger.read(&mut [0]), Ok(0) | Err(_)), "{at}");
        let handle = accepted[at];
        assert_eq!(kind(opened(&pool, handle)), NetErrorKind::InvalidHandle);
        assert_eq!(
            kind(run(&pool, Operation::Close { handle })),
            NetErrorKind::InvalidHandle
        );
    }
    opened(&pool, fifth).unwrap();
    // Neither of the two that opened is touched later on.
    thread::sleep(Duration::from_millis(500));
    for (at, connection) in [(0, accepted[0]), (4, fifth)] {
        run(&pool, write_op(connection, b"!", PATIENT)).unwrap();
        strangers[at].set_read_timeout(PATIENT).unwrap();
        strangers[at].read_exact(&mut [0]).unwrap();
    }
    // Another rule may stand once this one is not used.
    assert_eq!(
        kind(hold(&pool, listener, 5, 400)),
        NetErrorKind::InvalidArgument
    );
    run(&pool, Operation::Close { handle: listener }).unwrap();
    let (listener, _) = listen(&pool);
    hold(&pool, listener, 5, 400).unwrap();
    // The pool stops while a connection is pending and its thread waits for the deadline.
    let started = Instant::now();
    pool.shutdown();
    assert!(started.elapsed() < Duration::from_secs(2));
}

#[test]
fn a_handle_that_never_was_is_reported_as_an_end() {
    let (pool, _) = pool(1);
    let outside = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let own = connect(&pool, outside.local_addr().unwrap().port());
    assert_eq!(ready(&pool, &[own, Handle(77_777)], None), [1]);
}

/// Begins a connection to `port` and answers its handle, which takes no part of `within`.
fn begin(pool: &ServicePool, port: u16, within: Duration) -> Handle {
    let addr = (Ipv4Addr::LOCALHOST, port).into();
    let timeout = Some(within);
    let started = Instant::now();
    match run(pool, Operation::Begin { addr, timeout }) {
        Ok(Outcome::Connected { connection }) => {
            assert!(started.elapsed() < within / 2, "the begin waited");
            connection
        }
        other => panic!("unexpected {other:?}"),
    }
}

/// A pool for which `127.0.0.1` is `round_trip` away.
fn distant_pool(round_trip: u64) -> (ServicePool, Arc<Veils>) {
    let (pool, veils) = pool(3);
    let own = Ipv4Addr::LOCALHOST.into();
    pool.distance(own, Duration::from_millis(round_trip));
    (pool, veils)
}

/// A port of loopback on which nothing listens.
fn silent_port() -> u16 {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    listener.local_addr().unwrap().port()
}

/// A connect that waits makes one attempt for all of its time (TM7's slice 7r): it reaches a machine
/// that is several of the pool's slices away, which sees one connection and no other, and hears of
/// a refusal and of its own time limit from there.
#[test]
fn a_waiting_connect_reaches_a_machine_far_off() {
    let (pool, _) = distant_pool(120);
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    listener.set_nonblocking(true).unwrap();
    let addr = listener.local_addr().unwrap();
    let connect = |addr, millis| {
        let timeout = Some(Duration::from_millis(millis));
        run(&pool, Operation::Connect { addr, timeout })
    };
    assert!(matches!(
        connect(addr, 5_000),
        Ok(Outcome::Connected { .. })
    ));
    // The connecting side may know of the connection before the listener has it to give.
    let until = Instant::now() + Duration::from_secs(5);
    while let Err(error) = listener.accept() {
        assert_eq!(error.kind(), std::io::ErrorKind::WouldBlock);
        assert!(Instant::now() < until, "no connection arrived");
        std::thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(
        listener.accept().unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );
    assert_eq!(connect(addr, 60), Ok(Outcome::ConnectTimedOut));
    let silent = (Ipv4Addr::LOCALHOST, silent_port()).into();
    assert_eq!(connect(silent, 5_000), Ok(Outcome::ConnectRefused));
}

/// What a loop of a machine far off does: it begins a connection and secures it, goes on with its
/// other connections meanwhile, and hears of the one it began when its handshake is over.
#[test]
fn a_connection_is_begun_and_secured_before_it_is_made() {
    let (pool, _) = distant_pool(300);
    let (listener, port) = listen(&pool);
    let (other, mut stranger) = with_stranger(&pool);
    let began = Instant::now();
    let near = begin(&pool, port, Duration::from_secs(10));
    assert_eq!(carrying(&pool, near), Ok(Carrying::Plain));
    secure(&pool, near, CarrierRole::Initiator).unwrap();
    assert_eq!(carrying(&pool, near), Ok(Carrying::Handshaking));
    assert_eq!(
        kind(secure(&pool, near, CarrierRole::Initiator)),
        NetErrorKind::InvalidArgument
    );
    // Not made: nothing to report, nothing to write to, and the others are waited for as before.
    assert_eq!(ready(&pool, &[near, other], NOW), []);
    assert_eq!(
        run(&pool, write_op(near, b"x", NOW)),
        Ok(Outcome::Written(0))
    );
    assert_eq!(run(&pool, read_op(near, 1, NOW)), Ok(Outcome::ReadTimedOut));
    let rekeying = run(&pool, Operation::Rekey { connection: near });
    assert_eq!(kind(rekeying), NetErrorKind::InvalidArgument);
    stranger.write_all(b"meanwhile").unwrap();
    assert_eq!(ready(&pool, &[near, other], PATIENT), [1]);
    assert!(
        began.elapsed() < Duration::from_millis(300),
        "the wait took the round trip"
    );
    read_all(&pool, other, 9);
    // Made, it goes on by itself: the wait takes the handshake to its end and says so once.
    let waiting = submit(
        &pool,
        Operation::Ready {
            handles: vec![other, near],
            timeout: PATIENT,
        },
    );
    let far = accept(&pool, listener);
    assert!(began.elapsed() >= Duration::from_millis(300));
    secure(&pool, far, CarrierRole::Responder).unwrap();
    run(&pool, write_op(far, b"welcome", PATIENT)).unwrap();
    assert_eq!(wait(&pool, waiting), Ok(Outcome::Ready(vec![1])));
    assert_eq!(carrying(&pool, near), Ok(Carrying::Secured));
    assert_eq!(read_all(&pool, near, 7), b"welcome");
    run(&pool, write_op(near, b"thanks", PATIENT)).unwrap();
    assert_eq!(read_all(&pool, far, 6), b"thanks");
    assert_eq!(ready(&pool, &[near], NOW), []);
}

/// Without a carrier `netReady` reports the connection itself, once; from then on it is one like any
/// other. A read or a write waits for it within its own time.
#[test]
fn a_plain_connection_is_reported_when_it_is_made() {
    let (pool, _) = distant_pool(100);
    let (listener, port) = listen(&pool);
    let near = begin(&pool, port, Duration::from_secs(10));
    assert_eq!(ready(&pool, &[near], PATIENT), [0]);
    assert_eq!(ready(&pool, &[near], NOW), []);
    let far = accept(&pool, listener);
    run(&pool, write_op(near, b"plain", PATIENT)).unwrap();
    assert_eq!(read_all(&pool, far, 5), b"plain");
    let near = begin(&pool, port, Duration::from_secs(10));
    run(&pool, write_op(near, b"at once", PATIENT)).unwrap();
    let far = accept(&pool, listener);
    assert_eq!(read_all(&pool, far, 7), b"at once");
}

/// Where nothing listens the connection fails as soon as the refusal is there, and where nobody
/// answers at the end of its time; each is reported, and answered to whatever is asked.
#[test]
fn a_connection_that_is_not_made_is_reported_as_failed() {
    let failed = |pool: &ServicePool, near: Handle, why: NetErrorKind| {
        assert_eq!(ready(pool, &[near], PATIENT), [0]);
        // It stays so, as an end does.
        assert_eq!(ready(pool, &[near], NOW), [0]);
        assert_eq!(carrying(pool, near), Ok(Carrying::NotMade));
        assert_eq!(kind(run(pool, read_op(near, 1, PATIENT))), why);
        assert_eq!(kind(run(pool, write_op(near, b"x", PATIENT))), why);
        let rekey = Operation::Rekey { connection: near };
        assert_eq!(kind(run(pool, rekey)), why);
        let close = Operation::Close { handle: near };
        assert_eq!(run(pool, close.clone()), Ok(Outcome::Closed));
        assert_eq!(kind(run(pool, close)), NetErrorKind::InvalidHandle);
    };
    let (near_by, _) = pool(1);
    let near = begin(&near_by, silent_port(), Duration::from_secs(10));
    // Securing it answers alike, whether the refusal is there already or not.
    thread::sleep(Duration::from_millis(20));
    assert_eq!(
        secure(&near_by, near, CarrierRole::Initiator),
        Ok(Outcome::Secured)
    );
    failed(&near_by, near, NetErrorKind::ConnectionClosed);
    // Nobody answers within the time.
    let (distant, _) = distant_pool(60_000);
    let (_listener, port) = listen(&distant);
    let began = Instant::now();
    let near = begin(&distant, port, Duration::from_millis(200));
    failed(&distant, near, NetErrorKind::TimedOut);
    assert!(began.elapsed() >= Duration::from_millis(200));
    // The connect that waits for its answer spends its time, whatever the caller has to do.
    let near = begin(&distant, port, Duration::from_millis(400));
    let began = Instant::now();
    assert_eq!(
        kind(run(&distant, read_op(near, 1, None))),
        NetErrorKind::TimedOut
    );
    assert!(began.elapsed() >= Duration::from_millis(200));
}

/// Closed before it is made, a connection is no longer waited for, and what its thread makes is
/// dropped: the listener's end sees it end. A pool stops without waiting for one.
#[test]
fn a_connection_that_is_closed_or_whose_pool_stops_waits_for_nothing() {
    let (pool, _) = distant_pool(200);
    let (listener, port) = listen(&pool);
    let near = begin(&pool, port, Duration::from_secs(10));
    let waiting = submit(&pool, read_op(near, 1, None));
    run(&pool, Operation::Close { handle: near }).unwrap();
    assert_eq!(kind(wait(&pool, waiting)), NetErrorKind::InvalidHandle);
    assert_eq!(ready(&pool, &[near], NOW), [0]);
    let far = accept(&pool, listener);
    assert_eq!(
        run(&pool, read_op(far, 1, PATIENT)),
        Ok(Outcome::Data(Vec::new()))
    );
    pool.distance(Ipv4Addr::LOCALHOST.into(), Duration::from_secs(60));
    begin(&pool, port, Duration::from_secs(60));
    let started = Instant::now();
    pool.shutdown();
    assert!(started.elapsed() < Duration::from_secs(2));
}

/// So many are being made at a time and no more, and each gives its place back when it is done,
/// closed or not.
#[test]
fn only_so_many_connections_are_being_made() {
    let (pool, _) = distant_pool(400);
    let port = silent_port();
    let addr = (Ipv4Addr::LOCALHOST, port).into();
    let timeout = PATIENT;
    let begun: Vec<_> = (0..MAX_ATTEMPTS)
        .map(|_| run(&pool, Operation::Begin { addr, timeout }).unwrap())
        .collect();
    let one_more = run(&pool, Operation::Begin { addr, timeout });
    assert_eq!(kind(one_more), NetErrorKind::QueueFull);
    let Outcome::Connected { connection } = begun[0] else {
        panic!("unexpected {:?}", begun[0]);
    };
    run(&pool, Operation::Close { handle: connection }).unwrap();
    let started = Instant::now();
    while run(&pool, Operation::Begin { addr, timeout }).is_err() {
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "none came back"
        );
        thread::sleep(Duration::from_millis(5));
    }
}
