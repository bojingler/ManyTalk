//! What holds beyond loopback (ADR-008's amendment of slice tessera-network; the branch TESSERA's
//! decision T70; TESSERA §6.5.4): an address is reached only where the host granted it, and a
//! connection that goes there carries no plain byte.
//!
//! The tests open no listener on the network. [`ServicePool::expose`] holds `127.0.0.1` to what
//! holds beyond loopback, so every rule is met by sockets of the machine's own; that a real network
//! address is held to it follows from the one test by which the pool tells the two apart, whose
//! refusals are asked for with addresses that no machine has (192.0.2.0/24, 2001:db8::/32).

use std::io::{ErrorKind, Read, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::sync::Arc;
use std::time::Duration;

use mt_net::{
    AdmissionRule, BINDING_BYTES, Carrier, CarrierRole, Carriers, Handle, Handshake, Held,
    NetError, NetErrorKind, Operation, Outcome, PendingRule, Reach, ServicePool, parse_endpoint,
};

const PATIENT: Option<Duration> = Some(Duration::from_secs(10));
const OWN: IpAddr = IpAddr::V4(Ipv4Addr::LOCALHOST);

/// A carrier that seals by turning every bit over and has no handshake: enough to tell what was
/// sealed from what was not.
#[derive(Default)]
struct Turned {
    plain: Vec<u8>,
    out: Vec<u8>,
}

impl Carrier for Turned {
    fn take(&mut self, from: &mut dyn Read) -> std::io::Result<Result<usize, NetError>> {
        let mut buffer = [0u8; 1024];
        let count = from.read(&mut buffer)?;
        self.plain.extend(buffer[..count].iter().map(|byte| !byte));
        Ok(Ok(count))
    }

    fn give(&mut self, to: &mut dyn Write) -> std::io::Result<usize> {
        let count = to.write(&self.out)?;
        self.out.drain(..count);
        Ok(count)
    }

    fn wants_read(&self) -> bool {
        self.plain.is_empty()
    }

    fn wants_write(&self) -> bool {
        !self.out.is_empty()
    }

    fn is_handshaking(&self) -> bool {
        false
    }

    fn held(&mut self) -> Held<'_> {
        if self.plain.is_empty() {
            Held::Nothing
        } else {
            Held::Bytes(&self.plain)
        }
    }

    fn consume(&mut self, count: usize) {
        self.plain.drain(..count);
    }

    fn seal(&mut self, bytes: &[u8]) -> Result<usize, NetError> {
        self.out.extend(bytes.iter().map(|byte| !byte));
        Ok(bytes.len())
    }

    fn binding(&self, _: &[u8; BINDING_BYTES]) -> Result<[u8; BINDING_BYTES], NetError> {
        Ok([0; BINDING_BYTES])
    }

    fn rekey(&mut self) -> Result<(), NetError> {
        Ok(())
    }

    fn close(&mut self) {}
}

struct Turning;

impl Carriers for Turning {
    fn carrier(&self, _: CarrierRole) -> Result<Box<dyn Carrier>, NetError> {
        Ok(Box::new(Turned::default()))
    }
}

fn run(pool: &ServicePool, operation: Operation) -> Result<Outcome, NetError> {
    let id = pool.submit(operation).unwrap();
    pool.completions()
        .wait_for(id, Some(Duration::from_secs(30)))
        .expect("a completion within thirty seconds")
        .result
}

fn kind(result: Result<Outcome, NetError>) -> NetErrorKind {
    result.expect_err("a refusal").kind
}

fn connect(pool: &ServicePool, addr: SocketAddr) -> Result<Outcome, NetError> {
    let timeout = PATIENT;
    run(pool, Operation::Connect { addr, timeout })
}

fn begin(pool: &ServicePool, addr: SocketAddr) -> Result<Outcome, NetError> {
    let timeout = PATIENT;
    run(pool, Operation::Begin { addr, timeout })
}

fn read(pool: &ServicePool, connection: Handle) -> Result<Outcome, NetError> {
    let (max, timeout) = (64, PATIENT);
    let read = Operation::Read {
        connection,
        max,
        timeout,
    };
    run(pool, read)
}

fn write(pool: &ServicePool, connection: Handle, bytes: &[u8]) -> Result<Outcome, NetError> {
    let (bytes, timeout) = (bytes.to_vec(), PATIENT);
    let write = Operation::Write {
        connection,
        bytes,
        timeout,
    };
    run(pool, write)
}

/// A pool for which `127.0.0.1` is beyond loopback.
fn exposed_pool() -> ServicePool {
    let pool = ServicePool::new(2);
    pool.carry_with(Arc::new(Turning));
    pool.expose(OWN);
    pool
}

/// The address of a listener that the pool was granted and bound, and its handle: on a port that
/// was free a moment ago, another one where it was taken since.
fn granted_listener(pool: &ServicePool) -> (Handle, SocketAddr) {
    for _ in 0..20 {
        let addr = TcpListener::bind((OWN, 0)).unwrap().local_addr().unwrap();
        pool.grant(Reach {
            listen: [addr].into(),
            connect: [addr].into(),
        });
        match run(pool, Operation::Listen { addr }) {
            Ok(Outcome::Listening { listener, port }) => {
                assert_eq!(port, addr.port());
                return (listener, addr);
            }
            Err(error) if error.kind == NetErrorKind::Io(ErrorKind::AddrInUse) => {}
            other => panic!("unexpected {other:?}"),
        }
    }
    panic!("no free port in twenty tries");
}

/// What `pool` accepts at `listener` from a socket of the test's own, and that socket.
fn accepted(pool: &ServicePool, listener: Handle, addr: SocketAddr) -> (Handle, TcpStream) {
    let stranger = TcpStream::connect(addr).unwrap();
    stranger.set_read_timeout(PATIENT).unwrap();
    let timeout = PATIENT;
    match run(pool, Operation::Accept { listener, timeout }) {
        Ok(Outcome::Accepted { connection, .. }) => (connection, stranger),
        other => panic!("unexpected {other:?}"),
    }
}

/// What `pool` connects by `how` to a listener of the test's own, and the end that this one
/// accepted.
fn connected(
    pool: &ServicePool,
    how: fn(&ServicePool, SocketAddr) -> Result<Outcome, NetError>,
) -> (Handle, TcpStream) {
    let theirs = TcpListener::bind((OWN, 0)).unwrap();
    let addr = theirs.local_addr().unwrap();
    pool.grant(Reach {
        connect: [addr].into(),
        ..Reach::default()
    });
    let connection = match how(pool, addr) {
        Ok(Outcome::Connected { connection }) => connection,
        other => panic!("unexpected {other:?}"),
    };
    let (stranger, _) = theirs.accept().unwrap();
    stranger.set_read_timeout(PATIENT).unwrap();
    (connection, stranger)
}

/// How many bytes the test's own end received before the connection ended. A reset is an end too:
/// a close makes one of what was left unread.
fn received(mut stranger: TcpStream) -> usize {
    let mut bytes = Vec::new();
    match stranger.read_to_end(&mut bytes) {
        Ok(_) => {}
        Err(error) if error.kind() == ErrorKind::ConnectionReset => {}
        Err(error) => panic!("the connection did not end: {error}"),
    }
    bytes.len()
}

/// The case M1-03: another address, another port, and an address in another spelling, each before
/// anything is bound or sent.
#[test]
fn an_address_that_was_not_granted_is_refused() {
    let pool = ServicePool::new(1);
    let at = |text: &str| parse_endpoint(text).unwrap();
    let refused = NetErrorKind::RemoteBindingRefused;
    // Nothing granted: nothing beyond loopback.
    for text in ["192.0.2.7:7411", "[2001:db8::7]:7411"] {
        let addr = at(text);
        assert_eq!(kind(run(&pool, Operation::Listen { addr })), refused);
        assert_eq!(kind(connect(&pool, addr)), refused, "{text}");
        assert_eq!(kind(begin(&pool, addr)), refused, "{text}");
    }
    // Granted: that address at that port, for what it was granted for.
    pool.grant(Reach {
        listen: [at("192.0.2.7:7411")].into(),
        connect: [at("[2001:db8::7]:7411")].into(),
    });
    for text in [
        "192.0.2.7:7411",
        "[2001:db8::7]:7412",
        "[2001:db8::8]:7411",
        "192.0.2.8:7411",
    ] {
        assert_eq!(kind(connect(&pool, at(text))), refused, "{text}");
        assert_eq!(kind(begin(&pool, at(text))), refused, "{text}");
    }
    for text in ["[2001:db8::7]:7411", "192.0.2.7:7412", "192.0.2.8:7411"] {
        let addr = at(text);
        let listening = run(&pool, Operation::Listen { addr });
        assert_eq!(kind(listening), refused, "{text}");
    }
    // An ephemeral port is loopback's alone, and the unspecified address is no grant's.
    for addr in ["192.0.2.7:0", "0.0.0.0:7411", "[::]:7411"] {
        let addr = addr.parse().unwrap();
        assert_eq!(kind(run(&pool, Operation::Listen { addr })), refused);
    }
    // The granted address in another spelling is the granted address.
    assert!(pool.grants_connect(at("[2001:DB8:0:0::7]:7411")));
    assert!(!pool.grants_connect(at("[2001:db8::7]:7412")));
    assert!(!pool.grants_connect(at("192.0.2.7:7411")));
    // An IPv4 address mapped into IPv6 is another one, loopback's too.
    let mapped = "[::ffff:127.0.0.1]:7411".parse().unwrap();
    assert_eq!(kind(connect(&pool, mapped)), refused);
}

/// The rule that a test can set forbids more and never less: under it `127.0.0.1` needs a grant,
/// and an address that is not loopback needs one as before.
#[test]
fn an_exposed_loopback_address_needs_a_grant() {
    let pool = exposed_pool();
    let refused = NetErrorKind::RemoteBindingRefused;
    let addr = SocketAddr::new(OWN, 0);
    assert_eq!(kind(run(&pool, Operation::Listen { addr })), refused);
    let theirs = TcpListener::bind((OWN, 0)).unwrap();
    theirs.set_nonblocking(true).unwrap();
    let addr = theirs.local_addr().unwrap();
    assert_eq!(kind(connect(&pool, addr)), refused);
    assert_eq!(kind(begin(&pool, addr)), refused);
    assert_eq!(
        theirs.accept().unwrap_err().kind(),
        ErrorKind::WouldBlock,
        "a refused connect reached the listener"
    );
    pool.expose("192.0.2.7".parse().unwrap());
    let addr = "192.0.2.7:7411".parse().unwrap();
    assert_eq!(kind(connect(&pool, addr)), refused);
}

/// The cases M1-04 and M1-05 with an exposed loopback address: whichever side made the connection,
/// each plain operation on it fails, the peer receives no byte, and the connection is closed, its
/// pending place given back.
#[test]
fn no_plain_byte_passes_beyond_loopback() {
    let pool = exposed_pool();
    let (listener, addr) = granted_listener(&pool);
    let rule = PendingRule::new(1, Duration::from_secs(600)).unwrap();
    assert_eq!(
        run(&pool, Operation::Pending { listener, rule }),
        Ok(Outcome::Held)
    );
    type Act = fn(&ServicePool, Handle) -> Result<Outcome, NetError>;
    let acts: [(&str, Act); 4] = [
        ("a write", |pool, own| write(pool, own, b"in the clear")),
        ("a write of nothing", |pool, own| write(pool, own, b"")),
        ("a read", read),
        ("a shutdown", |pool, connection| {
            run(pool, Operation::Shutdown { connection })
        }),
    ];
    let refused = |own, act: Act, stranger: TcpStream, what: &str| {
        assert_eq!(kind(act(&pool, own)), NetErrorKind::NotSecured, "{what}");
        assert_eq!(received(stranger), 0, "{what}: bytes went out");
        assert_eq!(kind(read(&pool, own)), NetErrorKind::InvalidHandle);
        let closing = run(&pool, Operation::Close { handle: own });
        assert_eq!(kind(closing), NetErrorKind::InvalidHandle, "{what}");
    };
    for (what, act) in acts {
        // One pending place, so that the next is accepted only when this one's came back.
        let (own, mut stranger) = accepted(&pool, listener, addr);
        stranger.write_all(b"from anyone").unwrap();
        refused(own, act, stranger, what);
    }
    for (what, act) in acts {
        let (own, mut stranger) = connected(&pool, connect);
        stranger.write_all(b"from anyone").unwrap();
        refused(own, act, stranger, what);
    }
    // A connection that was begun, too, once it is made: `netReady` says when.
    for (what, act) in acts {
        let (own, stranger) = connected(&pool, begin);
        let ready = Operation::Ready {
            handles: vec![own],
            timeout: PATIENT,
        };
        assert_eq!(run(&pool, ready), Ok(Outcome::Ready(vec![0])));
        refused(own, act, stranger, what);
    }
}

/// Secured first, the same connections carry what is written, sealed; and what only looks at one,
/// or waits for it, passes no byte and leaves it to be secured.
#[test]
fn a_connection_beyond_loopback_carries_what_is_sealed() {
    let pool = exposed_pool();
    let (connection, mut stranger) = connected(&pool, connect);
    stranger.write_all(&[!b'h', !b'i']).unwrap();
    let ready = Operation::Ready {
        handles: vec![connection],
        timeout: PATIENT,
    };
    assert_eq!(run(&pool, ready), Ok(Outcome::Ready(vec![0])));
    assert!(run(&pool, Operation::Carrier { connection }).is_ok());
    let role = CarrierRole::Initiator;
    assert_eq!(
        run(&pool, Operation::Secure { connection, role }),
        Ok(Outcome::Secured)
    );
    assert_eq!(read(&pool, connection), Ok(Outcome::Data(b"hi".to_vec())));
    assert_eq!(write(&pool, connection, b"yes"), Ok(Outcome::Written(3)));
    let mut sealed = [0u8; 3];
    stranger.read_exact(&mut sealed).unwrap();
    assert_eq!(sealed, [!b'y', !b'e', !b's']);
}

/// What reads or writes a connection before its accept answers it is on loopback alone: an
/// admission, which reads a request, and an adopted listener's handshake, which exchanges secrets.
#[test]
fn nothing_reads_a_connection_beyond_loopback_before_its_accept() {
    let pool = exposed_pool();
    let refused = NetErrorKind::RemoteBindingRefused;
    let (listener, addr) = granted_listener(&pool);
    run(&pool, Operation::Close { handle: listener }).unwrap();
    pool.admit_listens(Some(AdmissionRule::for_descriptors(None)));
    assert_eq!(kind(run(&pool, Operation::Listen { addr })), refused);
    let theirs = TcpListener::bind((OWN, 0)).unwrap();
    let handshake = Handshake::new(b"expect".to_vec(), b"greeting".to_vec());
    let adopted = pool.adopt_listener(theirs, Some(handshake));
    assert_eq!(adopted.unwrap_err().kind, refused);
}

/// Loopback stays what it was, beside an exposed address and beside what was granted: no grant, no
/// carrier. Shown over IPv6, where the machine has it.
#[test]
fn loopback_needs_no_grant_and_no_carrier() {
    let pool = exposed_pool();
    let addr = "[::1]:0".parse().unwrap();
    let (listener, port) = match run(&pool, Operation::Listen { addr }) {
        Ok(Outcome::Listening { listener, port }) => (listener, port),
        Err(error) if error.kind != NetErrorKind::RemoteBindingRefused => {
            println!("skipped: no IPv6 loopback ({error})");
            return;
        }
        other => panic!("unexpected {other:?}"),
    };
    let addr: SocketAddr = format!("[::1]:{port}").parse().unwrap();
    assert!(pool.listens_on(addr));
    let Ok(Outcome::Connected { connection }) = connect(&pool, addr) else {
        panic!("no connection over IPv6 loopback");
    };
    let timeout = PATIENT;
    let accepted = run(&pool, Operation::Accept { listener, timeout });
    let Ok(Outcome::Accepted {
        connection: far, ..
    }) = accepted
    else {
        panic!("no connection accepted over IPv6 loopback");
    };
    assert_eq!(write(&pool, connection, b"plain"), Ok(Outcome::Written(5)));
    assert_eq!(read(&pool, far), Ok(Outcome::Data(b"plain".to_vec())));
}
