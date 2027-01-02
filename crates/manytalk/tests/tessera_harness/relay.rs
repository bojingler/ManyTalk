//! A relay in the path between two processes of a run, over loopback: the harness's stand-in for a
//! network, and for the adversary of TESSERA §6.5.1, who controls it and holds no key (the cases
//! M2-01 to M2-10 of TM7's slice 7l). It listens on a port of its own and connects each connection
//! it takes to one port ([`Relay::to`]); what a process sends it passes on, a record of the carrier
//! at a time, and meanwhile it counts, records ([`Link::recorded`]), and, told to, delays, throttles
//! ([`Relay::slow`], [`Relay::slow_once_open`]), cuts into pieces ([`Relay::pieces`]), stalls ([`Relay::stall`]), and alters,
//! repeats, exchanges and cuts ([`Relay::rule`]).
//!
//! It reads no more than an adversary can: the outside of a TLS record, five bytes that give its
//! kind and length (RFC 8446, §5.1). From kinds and order it tells how far a connection is
//! ([`Stage`]), which holds for the one carrier TESSERA has (§6.5.4): the initiator's handshake ends
//! with its first encrypted record, its opening message comes next, and the responder's after that.
//!
//! A stall tells no one: both connections stay open, whatever either side sends or however it ends
//! ([`Relay::stall`]). Up to [`HELD`] bytes of a stalled direction the relay takes and keeps, as a
//! path keeps what is under way; then its reading stops, and the sender's own buffer fills.
//! Standard library only (ADR-007).

use std::collections::VecDeque;
use std::io::{ErrorKind, Read, Write};
use std::net::{IpAddr, Shutdown, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicU16, AtomicU64, AtomicUsize, Ordering::SeqCst};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// How much of a stalled direction, and of one of a limited rate, the relay takes from its sender.
pub const HELD: usize = 64 * 1024;

/// How long a direction rests before it looks again at what the test told the relay.
const LOOK: Duration = Duration::from_millis(5);

/// A direction of a connection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    /// From the process that connected, the initiator.
    Up,
    /// From the process that listens, the responder.
    Down,
}

impl Way {
    pub const BOTH: [Way; 2] = [Way::Up, Way::Down];

    /// The direction in which the receiver of this one sends.
    fn back(self) -> Way {
        match self {
            Way::Up => Way::Down,
            Way::Down => Way::Up,
        }
    }
}

/// How far a connection is, as its records show from outside.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Stage {
    /// The first flight: a hello.
    Hello,
    /// The rest of the carrier's handshake.
    Handshake,
    /// The initiator's opening message, up; the responder's, down.
    Opening,
    /// Protocol messages: both proofs have passed.
    Messages,
}

/// One record that arrived at the relay.
#[derive(Clone, Copy, Debug)]
pub struct Seen {
    /// The number of its connection at this relay, from 0.
    pub connection: usize,
    pub way: Way,
    pub stage: Stage,
    /// Its number in its direction of the connection, from 0.
    pub index: usize,
    /// Its length, the five bytes before it counted.
    pub length: usize,
}

/// What becomes of a record.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    Pass,
    /// It is passed on twice.
    Twice,
    /// It is passed on behind the next one.
    BehindTheNext,
    /// Its first bytes are passed on, as many as this, and both connections end.
    Cut(usize),
}

type Rule = Box<dyn FnMut(Seen, &mut Vec<u8>) -> Act + Send>;

/// Where both directions of a connection are.
#[derive(Default)]
struct Stages {
    /// How many records came, by direction, and how many of them were encrypted.
    counted: [usize; 2],
    encrypted: [usize; 2],
    /// How many encrypted records the initiator had sent when it was first answered.
    answered: Option<usize>,
    /// Whether the responder sent an opening message of its own, and the initiator a message after
    /// it. An alert is neither: a side that refuses an opening sends one, and so does the other then.
    opened: bool,
    spoke: bool,
}

/// The whole length of a record that holds an alert (RFC 8446, §6: two bytes, behind them the kind
/// and the tag). No message of an opening or of the protocol is as short.
const ALERT: usize = 5 + 2 + 1 + 16;

impl Stages {
    /// The stage of a record of `kind` that goes `way`, and its number there. The opening message
    /// of either side may take several records.
    fn next(&mut self, way: Way, kind: u8, length: usize) -> (Stage, usize) {
        const ENCRYPTED: u8 = 23;
        let index = self.counted[way as usize];
        self.counted[way as usize] += 1;
        if kind == ENCRYPTED {
            self.encrypted[way as usize] += 1;
        }
        let up = self.encrypted[Way::Up as usize];
        let stage = match (index, way) {
            (0, _) => Stage::Hello,
            _ if kind != ENCRYPTED || up < 2 => Stage::Handshake,
            (_, Way::Up) if self.answered.is_none() => Stage::Opening,
            (_, Way::Down) if *self.answered.get_or_insert(up) == up => Stage::Opening,
            _ => Stage::Messages,
        };
        if kind == ENCRYPTED && length > ALERT && !matches!(stage, Stage::Hello | Stage::Handshake)
        {
            match way {
                Way::Down => self.opened = true,
                Way::Up => self.spoke |= self.opened,
            }
        }
        (stage, index)
    }
}

/// One connection through the relay, as it was so far.
pub struct Link {
    /// Its number at this relay, from 0.
    pub number: usize,
    pub began: Instant,
    recorded: [Mutex<Vec<u8>>; 2],
    passed: [AtomicU64; 2],
    ended: Mutex<Option<(Way, Instant)>>,
    stages: Mutex<Stages>,
    near: TcpStream,
    far: TcpStream,
    over: AtomicBool,
    /// From where it was made, the port it leads to, and how it ended, for a failure's message.
    from: String,
    to: u16,
    end: Mutex<Option<String>>,
}

impl Link {
    /// Which connection it is and who ended it, and when, for a failure's message.
    pub fn tell(&self) -> String {
        let end = lock(&self.end).clone();
        format!(
            "connection {} to port {}, from {}, made {:?} ago, {}",
            self.number,
            self.to,
            self.from,
            self.began.elapsed(),
            end.unwrap_or_else(|| "which stands".to_string())
        )
    }

    /// The first that is heard of its end stays.
    fn note(&self, end: &str) {
        let after = self.began.elapsed();
        lock(&self.end).get_or_insert_with(|| format!("{end} after {after:?}"));
    }

    /// Every byte that came from the sender of `way`, passed on or not.
    pub fn recorded(&self, way: Way) -> Vec<u8> {
        lock(&self.recorded[way as usize]).clone()
    }

    /// How many bytes went on in direction `way`.
    pub fn passed(&self, way: Way) -> u64 {
        self.passed[way as usize].load(SeqCst)
    }

    /// Which side ended the connection, by the direction it sends in, and when; `None` while both
    /// keep it, and where the relay cut it.
    pub fn ended(&self) -> Option<(Way, Instant)> {
        *lock(&self.ended)
    }

    /// The side that sends in direction `way` ended the connection, unless the relay did before.
    fn note_end(&self, way: Way) {
        if !self.over.load(SeqCst) {
            self.note(match way {
                Way::Up => "ended by who made it",
                Way::Down => "ended by who took it",
            });
            lock(&self.ended).get_or_insert((way, Instant::now()));
        }
    }

    /// How long it lasted, once a side ended it.
    pub fn lasted(&self) -> Option<Duration> {
        self.ended().map(|(_, at)| at - self.began)
    }

    /// Whether the responder answered the initiator's opening message with its own.
    pub fn opened(&self) -> bool {
        lock(&self.stages).opened
    }

    /// Whether the initiator sent a protocol message, both proofs having passed.
    pub fn carried_messages(&self) -> bool {
        lock(&self.stages).spoke
    }

    /// Whether it is a channel in use: it carried a message, or it is open for a second. A node sends on
    /// its own channel what goes by who leads, entries as the leader and answers to it, so that two nodes
    /// which follow say nothing to each other: who waits for a node's message waits for its lead too.
    pub fn stands(&self) -> bool {
        let second = Duration::from_secs(1);
        let open = self.opened() && !self.is_over() && self.ended().is_none();
        self.carried_messages() || open && self.began.elapsed() > second
    }

    /// Whether the relay passes nothing on any more.
    pub fn is_over(&self) -> bool {
        self.over.load(SeqCst)
    }

    /// Ends the connection on both sides.
    pub fn cut(&self) {
        self.note("cut here");
        self.over.store(true, SeqCst);
        let _ = self.near.shutdown(Shutdown::Both);
        let _ = self.far.shutdown(Shutdown::Both);
    }
}

/// What the test told the relay.
struct Told {
    address: IpAddr,
    to: AtomicU16,
    /// By direction, the number below which connections are stalled: 0 for none.
    stalled: [AtomicUsize; 2],
    refusing: AtomicBool,
    silent: AtomicBool,
    delay_micros: AtomicU64,
    bytes_per_second: AtomicU64,
    /// Whether the limit is for protocol messages alone, not for what opens a channel.
    once_open: AtomicBool,
    piece: AtomicUsize,
    pause_micros: AtomicU64,
    rule: Mutex<Option<Rule>>,
    links: Mutex<Vec<Arc<Link>>>,
    stopped: AtomicBool,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A relay to one port (the module's documentation). Its connections end with it.
pub struct Relay {
    pub port: u16,
    told: Arc<Told>,
}

impl Relay {
    /// A relay on loopback to the port `to`, whether anybody listens there yet or not: where nobody
    /// does, a connection ends as soon as it is made.
    pub fn to(to: u16) -> Relay {
        Relay::at(IpAddr::from([127, 0, 0, 1]), to)
    }

    /// [`Relay::to`] at `address`, an address of this machine, listening there and connecting there.
    pub fn at(address: IpAddr, to: u16) -> Relay {
        let listener = TcpListener::bind((address, 0)).expect("a port for the relay");
        let port = listener.local_addr().expect("the relay's address").port();
        listener.set_nonblocking(true).expect("a listener");
        let told = Arc::new(Told {
            address,
            to: AtomicU16::new(to),
            stalled: Default::default(),
            refusing: AtomicBool::new(false),
            silent: AtomicBool::new(false),
            delay_micros: AtomicU64::new(0),
            bytes_per_second: AtomicU64::new(0),
            once_open: AtomicBool::new(false),
            piece: AtomicUsize::new(0),
            pause_micros: AtomicU64::new(0),
            rule: Mutex::new(None),
            links: Mutex::new(Vec::new()),
            stopped: AtomicBool::new(false),
        });
        let its = Arc::clone(&told);
        std::thread::spawn(move || accept(&listener, &its));
        Relay { port, told }
    }

    /// From now on a connection goes on as soon as it is made, before its maker said anything.
    pub fn take_silent(&self) {
        self.told.silent.store(true, SeqCst);
    }

    /// From now on each record goes where `rule` says, which may change it.
    pub fn rule(&self, rule: impl FnMut(Seen, &mut Vec<u8>) -> Act + Send + 'static) {
        *lock(&self.told.rule) = Some(Box::new(rule));
    }

    /// From now on every record passes.
    pub fn no_rule(&self) {
        *lock(&self.told.rule) = None;
    }

    /// Passes nothing on in the directions `ways`, and tells no one, on the connections there are
    /// and on those to come.
    pub fn stall(&self, ways: &[Way]) {
        for way in ways {
            self.told.stalled[*way as usize].store(usize::MAX, SeqCst);
        }
    }

    /// The same on the connections there are, while those to come pass: a path that forgot them.
    pub fn stall_present(&self, ways: &[Way]) {
        let count = lock(&self.told.links).len();
        for way in ways {
            self.told.stalled[*way as usize].store(count, SeqCst);
        }
    }

    /// Ends every stall: what was held goes on.
    pub fn release(&self) {
        for way in Way::BOTH {
            self.told.stalled[way as usize].store(0, SeqCst);
        }
    }

    /// New connections go to the port `to`.
    pub fn redirect(&self, to: u16) {
        self.told.to.store(to, SeqCst);
    }

    /// Whether each new connection ends at once, before a byte passed.
    pub fn refuse(&self, refusing: bool) {
        self.told.refusing.store(refusing, SeqCst);
    }

    /// Each record goes on `delay` after it came, and at most `bytes_per_second` of them, 0 for any
    /// number; where there is such a limit, no more than [`HELD`] bytes and a read wait here.
    pub fn slow(&self, delay: Duration, bytes_per_second: u64) {
        let micros = delay.as_micros() as u64;
        self.told.delay_micros.store(micros, SeqCst);
        self.told.once_open.store(false, SeqCst);
        self.told.bytes_per_second.store(bytes_per_second, SeqCst);
    }

    /// At most `bytes_per_second` bytes of protocol messages go on, as [`Relay::slow`] has it; what
    /// opens a channel goes on as it comes. Opening one takes some 64,000 bytes, half of them each way
    /// and one way after the other, and the nodes give it ten seconds.
    pub fn slow_once_open(&self, bytes_per_second: u64) {
        self.told.delay_micros.store(0, SeqCst);
        self.told.once_open.store(true, SeqCst);
        self.told.bytes_per_second.store(bytes_per_second, SeqCst);
    }

    /// What goes on goes in pieces of at most `size` bytes, `pause` apart; 0 for whole records.
    pub fn pieces(&self, size: usize, pause: Duration) {
        let micros = pause.as_micros() as u64;
        self.told.pause_micros.store(micros, SeqCst);
        self.told.piece.store(size, SeqCst);
    }

    /// The connections so far, in the order they were taken.
    pub fn links(&self) -> Vec<Arc<Link>> {
        lock(&self.told.links).clone()
    }

    /// Those that neither side ended nor the relay.
    pub fn open(&self) -> Vec<Arc<Link>> {
        let mut links = self.links();
        links.retain(|link| !link.is_over() && link.ended().is_none());
        links
    }

    /// Cuts every connection there is.
    pub fn cut(&self) {
        for link in self.links() {
            link.cut();
        }
    }
}

impl Drop for Relay {
    fn drop(&mut self) {
        self.told.stopped.store(true, SeqCst);
        self.cut();
    }
}

/// The relay's listener, until it is dropped.
fn accept(listener: &TcpListener, told: &Arc<Told>) {
    while !told.stopped.load(SeqCst) {
        let Ok((near, _)) = listener.accept() else {
            std::thread::sleep(LOOK);
            continue;
        };
        if told.refusing.load(SeqCst) {
            continue;
        }
        let told = Arc::clone(told);
        std::thread::spawn(move || {
            if let Some(near) = said_something(&told, near) {
                connect_on(&told, near);
            }
        });
    }
}

/// `near` once whoever made it has sent a byte. Before that it leads nowhere and is no connection of the
/// relay's: a machine scans ports, and a number that was another's a moment ago is still dialled. Such a
/// one was counted among a group's, and cost a node a pending place.
fn said_something(told: &Told, near: TcpStream) -> Option<TcpStream> {
    if told.silent.load(SeqCst) {
        // A system may give an accepted connection its listener's mode.
        near.set_nonblocking(false).ok()?;
        return Some(near);
    }
    let began = Instant::now();
    near.set_nonblocking(true).ok()?;
    while !told.stopped.load(SeqCst) {
        match near.peek(&mut [0]) {
            Ok(count) if count > 0 => {
                near.set_nonblocking(false).ok()?;
                return Some(near);
            }
            Err(error) if is_waiting(&error) => std::thread::sleep(Duration::from_millis(1)),
            end => {
                println!(
                    "a stranger at the relay to port {}: {:?} connected, said nothing and was gone \
                     after {:?} ({end:?})",
                    told.to.load(SeqCst),
                    near.peer_addr().ok(),
                    began.elapsed()
                );
                return None;
            }
        }
    }
    None
}

/// Connects `near` to where the relay leads, and carries both directions.
fn connect_on(told: &Arc<Told>, near: TcpStream) {
    let to = told.to.load(SeqCst);
    let Ok(far) = TcpStream::connect((told.address, to)) else {
        return;
    };
    let _ = near.set_nodelay(true);
    let _ = far.set_nodelay(true);
    let from = near.peer_addr();
    let mut links = lock(&told.links);
    let link = Arc::new(Link {
        number: links.len(),
        began: Instant::now(),
        recorded: Default::default(),
        passed: Default::default(),
        ended: Mutex::new(None),
        stages: Mutex::new(Stages::default()),
        near,
        far,
        over: AtomicBool::new(false),
        from: from.map_or_else(|error| error.to_string(), |from| from.to_string()),
        to,
        end: Mutex::new(None),
    });
    links.push(Arc::clone(&link));
    drop(links);
    for way in Way::BOTH {
        let (told, link) = (Arc::clone(told), Arc::clone(&link));
        std::thread::spawn(move || {
            if let Err(error) = carry(&told, &link, way) {
                link.note(&format!("lost at {error:?}, which came {way:?},"));
            }
            link.cut();
        });
    }
}

/// The next whole record at the head of `bytes`, taken from it: the carrier's (RFC 8446, §5.1), or
/// everything there is where these are no records of the carrier.
fn take_record(bytes: &mut Vec<u8>) -> Option<Vec<u8>> {
    if bytes.is_empty() {
        return None;
    }
    let length = if (20..=23).contains(&bytes[0]) {
        if bytes.len() < 5 {
            return None;
        }
        5 + usize::from(u16::from_be_bytes([bytes[3], bytes[4]]))
    } else {
        bytes.len()
    };
    if bytes.len() < length {
        return None;
    }
    let rest = bytes.split_off(length);
    Some(std::mem::replace(bytes, rest))
}

/// The kinds and lengths of the records in `bytes`, for a failure's message.
pub fn records(bytes: &[u8]) -> Vec<(u8, usize)> {
    let mut rest = bytes.to_vec();
    let mut found = Vec::new();
    while let Some(record) = take_record(&mut rest) {
        found.push((record[0], record.len()));
    }
    found
}

/// Whether an operation only took longer than it was given.
fn is_waiting(error: &std::io::Error) -> bool {
    matches!(
        error.kind(),
        ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted
    )
}

/// Carries one direction of `link` until either side ends, the relay is dropped or a rule cuts it.
fn carry(told: &Told, link: &Link, way: Way) -> std::io::Result<()> {
    let (mut from, mut to) = match way {
        Way::Up => (link.near.try_clone()?, link.far.try_clone()?),
        Way::Down => (link.far.try_clone()?, link.near.try_clone()?),
    };
    limit_writes(&to);
    let mut buffer = vec![0; 64 * 1024];
    let mut arrived = Vec::new();
    let mut behind: Option<Vec<u8>> = None;
    // What goes on and when; `true` with what the connection ends after.
    let mut due: VecDeque<(Instant, Vec<u8>, bool)> = VecDeque::new();
    let mut last = Instant::now();
    let mut ended = false;
    while !link.over.load(SeqCst) && !told.stopped.load(SeqCst) {
        let stalled = link.number < told.stalled[way as usize].load(SeqCst);
        if !stalled {
            while let Some(mut record) = take_record(&mut arrived) {
                let (stage, index) = lock(&link.stages).next(way, record[0], record.len());
                let seen = Seen {
                    connection: link.number,
                    way,
                    stage,
                    index,
                    length: record.len(),
                };
                let act = match lock(&told.rule).as_mut() {
                    Some(rule) => rule(seen, &mut record),
                    None => Act::Pass,
                };
                let mut cut = false;
                match act {
                    Act::Pass => {}
                    Act::Twice => record.extend_from_within(..),
                    Act::BehindTheNext if behind.is_none() => {
                        behind = Some(record);
                        continue;
                    }
                    Act::BehindTheNext => {}
                    Act::Cut(count) => {
                        record.truncate(count);
                        cut = true;
                    }
                }
                if let Some(held) = behind.take() {
                    record.extend(held);
                }
                let delay = Duration::from_micros(told.delay_micros.load(SeqCst));
                last = last.max(Instant::now() + delay);
                let rate = match told.once_open.load(SeqCst) && stage != Stage::Messages {
                    true => 0,
                    false => told.bytes_per_second.load(SeqCst),
                };
                if let Some(micros) = (record.len() as u64 * 1_000_000).checked_div(rate) {
                    last += Duration::from_micros(micros);
                }
                due.push_back((last, record, cut));
            }
            while due.front().is_some_and(|(at, ..)| *at <= Instant::now()) {
                let (_, bytes, cut) = due.pop_front().expect("it is there");
                if let Err(error) = give(told, link, way, &mut to, &bytes) {
                    // The receiver ended it while the sender went on, and this is the first to
                    // hear of it: the other direction may not get to read its end any more.
                    link.note_end(way.back());
                    return Err(error);
                }
                if cut {
                    return Ok(());
                }
            }
            if ended && due.is_empty() {
                // What is no whole record goes on as it is.
                return give(told, link, way, &mut to, &arrived);
            }
        }
        // A path of a limited rate holds so much and no more: then its sender's own buffers fill.
        let limited = told.bytes_per_second.load(SeqCst) > 0;
        let full = limited && due.iter().map(|(_, bytes, _)| bytes.len()).sum::<usize>() >= HELD;
        if ended || full || (stalled && arrived.len() >= HELD) {
            std::thread::sleep(LOOK);
            continue;
        }
        let rest = due.front().map_or(LOOK, |(at, ..)| {
            at.saturating_duration_since(Instant::now())
                .clamp(Duration::from_micros(100), LOOK)
        });
        match read_within(&mut from, &mut buffer, rest) {
            Ok(0) => ended = true,
            Ok(count) => {
                lock(&link.recorded[way as usize]).extend_from_slice(&buffer[..count]);
                arrived.extend_from_slice(&buffer[..count]);
            }
            Err(error) if is_waiting(&error) => {}
            Err(error) => {
                link.note(&format!("ended at {error:?}, which came {way:?},"));
                ended = true;
            }
        }
        if ended {
            link.note_end(way);
        }
    }
    Ok(())
}

/// Lets a write at `to` give up after [`LOOK`], so that its writer looks at what the test told.
#[cfg(not(windows))]
fn limit_writes(to: &TcpStream) {
    // A system may refuse a limit on a connection that the other side has ended already. The read or
    // the write that follows says so at once, and a read has the last that was sent before.
    let _ = to.set_write_timeout(Some(LOOK));
}

/// What `from` has within `limit`, or an error that [`is_waiting`].
#[cfg(not(windows))]
fn read_within(from: &mut TcpStream, buffer: &mut [u8], limit: Duration) -> std::io::Result<usize> {
    let _ = from.set_read_timeout(Some(limit));
    from.read(buffer)
}

/// On Windows no read and no write may end by a time limit of its own (ADR-024 B.12): where data came as
/// the limit ran out, a read answered error 997, an operation still in progress, and the relay cut a sound
/// connection (three in 55 runs; 35 in a minute over 250 busy ones). So they wait for nothing there.
#[cfg(windows)]
fn limit_writes(to: &TcpStream) {
    let _ = to.set_nonblocking(true);
}

/// What `from` has within `limit`, or an error that [`is_waiting`].
#[cfg(windows)]
fn read_within(from: &mut TcpStream, buffer: &mut [u8], limit: Duration) -> std::io::Result<usize> {
    use std::os::windows::io::AsSocket;
    match mt_platform::wait_readable(from.as_socket(), limit)? {
        mt_platform::Readiness::TimedOut => Err(ErrorKind::WouldBlock.into()),
        mt_platform::Readiness::Readable => from.read(buffer),
    }
}

/// Gives `bytes` to the receiver, in the pieces the test asked for.
fn give(
    told: &Told,
    link: &Link,
    way: Way,
    to: &mut TcpStream,
    mut bytes: &[u8],
) -> std::io::Result<()> {
    while !bytes.is_empty() && !link.over.load(SeqCst) {
        let piece = match told.piece.load(SeqCst) {
            0 => bytes.len(),
            size => size.min(bytes.len()),
        };
        match to.write(&bytes[..piece]) {
            Ok(count) => {
                link.passed[way as usize].fetch_add(count as u64, SeqCst);
                bytes = &bytes[count..];
            }
            Err(error) if is_waiting(&error) => {
                if cfg!(windows) {
                    std::thread::sleep(Duration::from_millis(1));
                }
                continue;
            }
            Err(error) => return Err(error),
        }
        let pause = told.pause_micros.load(SeqCst);
        if pause > 0 && !bytes.is_empty() {
            std::thread::sleep(Duration::from_micros(pause));
        }
    }
    Ok(())
}
