//! TESSERA with an adversary in the path: the cases M2-01 to M2-10 of TM7's slice 7l, over
//! loopback, in every check (decision T70). A relay ([`tessera_harness::relay`]) stands between
//! every two processes of a run, the group's three nodes, the identity authority and a caller, and
//! holds no key (TESSERA §6.5.1). It records, changes, repeats, exchanges, cuts, stalls and slows
//! what passes; what must hold is §6.5.4's: such a connection ends, nothing it carried counts, and
//! the group goes on over another.
//!
//! The caller of a group's case (`TesseraNodeCaller relayCaseWithPorts:…`) commits without a pause,
//! each request tried again under its key until it is answered (§1.4), and reads after every fifth.
//! At the end of each such case ([`Group::finish`]) the count read is the number of commits, every
//! node's log is the others', and the checker written apart from the implementation accepts the
//! run's history (T27).
//!
//! What one machine cannot show is in ADR-T01's note on the slice: a round trip, a lost packet, an
//! address where nobody answers at all. Part 1's case of a changed address (M1-08) is at the end; it
//! runs on loopback, and again on an address of the machine on a network where
//! `TESSERA_NETWORK_ADDRESS` names one ([`common::network_address`]). Part 1's others are in
//! `run.rs` (M1-01 to M1-06) and `tessera_nodes.rs` (M1-07).
//! Standard library and the workspace's own crates only (ADR-007).

mod common;
mod tessera_harness;

/// The checker of TESSERA's gate histories, shared with `mt-conformance`'s `tessera_oracle.rs`.
#[path = "../../mt-conformance/tests/tessera_support/mod.rs"]
mod tessera_support;

use std::collections::{BTreeSet, HashSet};
use std::io::{ErrorKind, Read, Write};
use std::net::{IpAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use mt_trust::carrier::{Carrier, Initiator, Responder};
use tessera_harness::relay::{Act, Relay, Seen, Stage, Way, records};
use tessera_harness::*;

/// The machines of the cases: the group's, the caller's, and one whose roles take nearly the 4,096
/// bytes that the authority admits, so that its opening messages are large (M2-08).
const RELAYED: [(&str, &str); 5] = [
    ("node-1", REPLICA),
    ("node-2", REPLICA),
    ("node-3", REPLICA),
    ("caller", CALLERS),
    ("crowd", CROWD),
];

/// The roles of a machine that speaks for sixteen callers with long names.
const CROWD: &str = "((1 to: 16) collect: [ :i | TesseraTrustRecords caller: ('crowd-' , \
                     i printString , (String new: 230 withAll: $a)) utf8Encoded ]) asArray";

/// How long a process may take to say something, for a case's sake. On four processors that twenty
/// groups shared, every group made its first commit, after 52 to 66 seconds.
const SOON: Duration = Duration::from_secs(180);

/// How long a side that wrote waits for any sign of the other before it gives the channel up, and at
/// most a second more (`TesseraChannelLink silenceMicros`).
const SILENCE: Duration = Duration::from_secs(10);

/// The caller among those who ask the authority and the nodes.
const CALLER: usize = 0;

/// What a case says of its machine is true: a write that stands still is the longest, from the moment
/// on when it began, and already while it lasts; one that fails is named; and the file goes.
#[test]
fn a_disk_that_stands_still_is_told() {
    use std::io::Error;
    let zero = Instant::now();
    let took = |told: &str, before: &str| -> (f64, f64) {
        let (_, rest) = told.split_once(before).expect(told);
        let mut numbers = rest.split(' ').filter_map(|word| word.parse().ok());
        (numbers.next().expect(told), numbers.next().expect(told))
    };
    let (open, gate) = std::sync::mpsc::channel::<()>();
    let mut writes = 0;
    let write = move || {
        writes += 1;
        match writes {
            // Until this test has looked at it.
            2 => gate.recv().map_err(|_| Error::other("no word")),
            4 => Err(Error::other("the disk is full")),
            _ => Ok(()),
        }
    };
    let gone = Arc::new(AtomicBool::new(false));
    let its = Arc::clone(&gone);
    let waits = waits::Waits::of(write, move || its.store(true, SeqCst));
    let longest = || took(&waits.told(zero), "the longest took ");
    let (during, from) = within(SOON, "a write that stands still", || {
        let (so_long, from) = longest();
        (so_long > 0.6).then_some((so_long, from))
    });
    assert!(from > 0.2, "it is the second write: from {from} s on");
    open.send(()).unwrap();
    let told = within(SOON, "a write that fails", || {
        let told = waits.told(zero);
        told.ends_with("; a write failed: the disk is full")
            .then_some(told)
    });
    let (after, still) = longest();
    assert!(after >= during && still == from, "{told}");
    drop(waits);
    assert!(gone.load(SeqCst), "the watch ended what it began");

    let path = mt_scratch::path("manytalk-waits");
    let waits = waits::Waits::at(&path);
    within(SOON, "a write to a file", || {
        (!waits.told(zero).contains(" of 0 writes") && path.exists()).then_some(())
    });
    println!("{}", waits.told(zero));
    drop(waits);
    assert!(!path.exists(), "the file goes with its watch");
}

/// A group of three nodes with their authority and a caller, a relay between every two of them.
struct Group {
    deployed: Arc<Deployed>,
    /// Where the processes and the relays listen; loopback where none is given.
    address: Option<IpAddr>,
    dir: PathBuf,
    /// By who connects and who listens, from 0; a node has one to itself, which nobody uses.
    peers: Vec<Vec<Relay>>,
    /// The caller's, by node.
    clients: Vec<Relay>,
    /// By who asks: the caller, then the nodes.
    authority: Vec<Relay>,
    /// The nodes' own ports.
    ports: Vec<u16>,
    signal: u16,
    processes: Processes,
    lines: Sender<(usize, String)>,
    received: Receiver<(usize, String)>,
    seen: Vec<String>,
}

impl Group {
    /// Starts the processes under `dir`, at `address`, and waits until every one is ready.
    fn start(deployed: &Arc<Deployed>, dir: &Path, address: Option<IpAddr>) -> Group {
        deployed.equip(dir);
        let ports = free_ports(8);
        let relay_to = |port: &u16| {
            address.map_or_else(|| Relay::to(*port), |address| Relay::at(address, *port))
        };
        let peers = (0..3)
            .map(|_| ports[..3].iter().map(relay_to).collect())
            .collect();
        let clients = ports[3..6].iter().map(relay_to).collect();
        let authority = (0..4).map(|_| relay_to(&ports[6])).collect();
        let (lines, received) = std::sync::mpsc::channel();
        let mut group = Group {
            deployed: Arc::clone(deployed),
            address,
            dir: dir.to_path_buf(),
            peers,
            clients,
            authority,
            signal: ports[7],
            ports,
            processes: Processes(Vec::new()),
            lines,
            received,
            seen: Vec::new(),
        };
        for id in 1..=3 {
            let child = group.node(id);
            group.processes.0.push(Some(child));
        }
        let its = place(address, group.ports[6]);
        let child = start_authority_at(deployed, dir, its, &group.lines);
        group.processes.0.push(Some(child));
        wait_until_ready(
            &group.received,
            &mut group.seen,
            &mut group.processes.0,
            &GROUP,
            dir,
        );
        for child in group.processes.0.iter().flatten() {
            common::assert_room_for_descriptors(child.id());
        }
        group
    }

    /// Node `id`'s process, which finds the others behind its relays and listens at its own ports.
    fn node(&self, id: usize) -> std::process::Child {
        let mut peers: Vec<u16> = self.peers[id - 1].iter().map(|relay| relay.port).collect();
        peers[id - 1] = self.ports[id - 1];
        let mut clients: Vec<u16> = self.clients.iter().map(|relay| relay.port).collect();
        clients[id - 1] = self.ports[id + 2];
        let ports = (&peers[..], &clients[..], self.authority[id].port);
        let places = Places::at(self.address, ports);
        let how = Start::default();
        start_node_at(&self.deployed, &self.dir, id, &places, how, &self.lines)
    }

    /// Starts the caller, which commits until [`Group::finish`], and waits for its first commits.
    fn call(&mut self) -> usize {
        let clients: Vec<u16> = self.clients.iter().map(|relay| relay.port).collect();
        let clients = places(self.address, &clients);
        let authority = place(self.address, self.authority[CALLER].port);
        let eval = format!(
            "TesseraNodeCaller relayCaseWithPorts: {} authorityPort: {} \
             signalPort: {} root: #TesseraStock classes: #(#TesseraStock)",
            literal_places(&clients),
            authority.literal(),
            self.signal
        );
        let connect = [&clients[..], &[authority, Place::Port(self.signal)]].concat();
        let child = start_caller_at(&self.deployed, &self.dir, &connect, &eval, &self.lines);
        self.processes.0.push(Some(child));
        self.commits(3)
    }

    /// The first line that `wanted` accepts within `limit`, or the case's failure.
    fn wait(
        &mut self,
        limit: Duration,
        what: &str,
        wanted: impl Fn(usize, &str) -> bool,
    ) -> (usize, String) {
        let ended = |tag: usize, line: &str| tag == CALLER && line.starts_with('\'');
        let said = wait_for_line(&self.received, limit, &mut self.seen, |tag, line| {
            wanted(tag, line.trim()) || ended(tag, line)
        });
        match said {
            Some((tag, line)) if wanted(tag, line.trim()) => (tag, line.trim().to_string()),
            other => panic!(
                "{what}: {other:?} after {limit:?}: {:#?}\n{}",
                self.tail(),
                errors(&self.dir)
            ),
        }
    }

    fn tail(&self) -> &[String] {
        &self.seen[self.seen.len().saturating_sub(40)..]
    }

    /// Waits for `count` commits from now on; the node that made the last one, from 0.
    fn commits(&mut self, count: usize) -> usize {
        while let Ok((tag, line)) = self.received.try_recv() {
            self.seen.push(format!("{tag}: {line}"));
        }
        let mut node = 0;
        for _ in 0..count {
            let (_, line) = self.wait(SOON, "the group's commits", |tag, line| {
                tag == CALLER && line.starts_with("commit ")
            });
            let (_, id) = line.rsplit_once(' ').expect("a node");
            node = id.parse().expect("a node");
        }
        node - 1
    }

    /// The node of the last commit among the lines that nobody has read yet.
    fn led_last(&mut self) -> Option<usize> {
        let mut node = None;
        while let Ok((tag, line)) = self.received.try_recv() {
            if tag == CALLER && line.starts_with("commit ") {
                let (_, id) = line.rsplit_once(' ').expect("a node");
                node = Some(id.parse::<usize>().expect("a node") - 1);
            }
            self.seen.push(format!("{tag}: {line}"));
        }
        node
    }

    /// Ends the run: the caller's last words, the logs and the history judged. How many commits
    /// were made.
    fn finish(&mut self) -> usize {
        let signal = TcpListener::bind(("127.0.0.1", self.signal)).expect("the signal's port");
        let said = wait_for_line(&self.received, SOON, &mut self.seen, |tag, line| {
            tag == CALLER && line.starts_with('\'')
        });
        drop(signal);
        let Some((_, said)) = said else {
            panic!(
                "the caller did not finish: {:#?}\n{}",
                self.tail(),
                errors(&self.dir)
            );
        };
        let said = said.trim().trim_matches('\'').to_string();
        let words: Vec<&str> = said
            .split([' ', ','])
            .filter(|word| !word.is_empty())
            .collect();
        assert!(
            said.starts_with("the relay: ") && words[2] == words[5],
            "{said}: {:#?}\n{}",
            self.tail(),
            errors(&self.dir)
        );
        println!("{said}");
        let (name, history) = caller_history(&self.seen).expect("the caller's history");
        let file = self.dir.join(format!("{name}.jsonl"));
        std::fs::write(&file, history.join("\n") + "\n").expect("the history is written");
        match tessera_support::check_file(&file) {
            Ok(verdict) if verdict.accepted() => {
                println!("the checker: {}", verdict.to_string().trim_end());
            }
            Ok(verdict) => panic!("the checker rejects the run's history: {verdict}"),
            Err(error) => panic!("the run's history does not read: {error}"),
        }
        words[2].parse().expect("a count")
    }
}

/// Runs `case` over a group on loopback in a directory of its own.
fn with_group(name: &str, case: impl Fn(Group)) {
    with_group_at(name, None, case);
}

/// [`with_group`] at `address`.
fn with_group_at(name: &str, address: Option<IpAddr>, case: impl Fn(Group)) {
    let Some((corpus, tessera)) = roots() else {
        return;
    };
    let deployed = Deployed::shared_with(&tessera, &corpus, &RELAYED);
    with_fresh_ports_on_a_taken_port(name, |dir| {
        case(Group::start(&deployed, dir, address));
        case_ends(&deployed, dir);
    });
}

/// Polls `reached` until it answers something, at most `limit`.
fn within<T>(limit: Duration, what: &str, mut reached: impl FnMut() -> Option<T>) -> T {
    let deadline = Instant::now() + limit;
    loop {
        if let Some(it) = reached() {
            return it;
        }
        assert!(Instant::now() < deadline, "{what}: not within {limit:?}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Which connection a rule struck ([`strike`]).
struct Struck(Arc<AtomicUsize>);

impl Struck {
    fn number(&self) -> Option<usize> {
        Some(self.0.load(SeqCst)).filter(|number| *number != usize::MAX)
    }
}

/// Does `act` to the first record at `relay` that `wanted` accepts, and lets every other pass; the
/// number of its connection, once it came.
fn strike(
    relay: &Relay,
    wanted: impl Fn(&Seen) -> bool + Send + 'static,
    act: impl Fn(&mut Vec<u8>) -> Act + Send + 'static,
) -> Struck {
    let struck = Arc::new(AtomicUsize::new(usize::MAX));
    let its = Arc::clone(&struck);
    relay.rule(move |seen, bytes| {
        if its.load(SeqCst) != usize::MAX || !wanted(&seen) {
            return Act::Pass;
        }
        its.store(seen.connection, SeqCst);
        act(bytes)
    });
    Struck(struck)
}

/// Changes one bit in the middle of a record: the act of a [`Blow`], which may change its length.
#[allow(clippy::ptr_arg)]
fn flip(bytes: &mut Vec<u8>) -> Act {
    let middle = 5 + (bytes.len() - 5) / 2;
    bytes[middle] ^= 4;
    Act::Pass
}

/// A record of the carrier's shape: a kind and a length before `payload`.
fn record(kind: u8, payload: &[u8]) -> Vec<u8> {
    let mut made = vec![kind, 3, 3];
    made.extend((payload.len() as u16).to_be_bytes());
    made.extend(payload);
    made
}

/// The relay itself: it passes both directions on and records them, and does each thing it is told.
///
/// No machine is too slow for it. What must come is waited for ([`SOON`]); what the relay counts or
/// notices after it gave something is waited for too; that nothing came follows from what came after
/// it; and of a time only the least is asked, which a busy machine makes longer.
#[test]
fn the_relay_does_what_it_is_told() {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    listener.set_nonblocking(true).unwrap();
    let relay = Relay::to(listener.local_addr().unwrap().port());

    // Who says nothing reaches nobody and is no connection of the relay's; who says something does.
    drop(TcpStream::connect(("127.0.0.1", relay.port)).unwrap());
    let silent = TcpStream::connect(("127.0.0.1", relay.port)).unwrap();
    let mut near = TcpStream::connect(("127.0.0.1", relay.port)).unwrap();
    near.write_all(b"word").unwrap();
    let (mut far, _) = within(SOON, "the one that speaks", || listener.accept().ok());
    far.set_nonblocking(false).unwrap();
    far.set_read_timeout(Some(SOON)).unwrap();
    let mut word = [0; 4];
    far.read_exact(&mut word).unwrap();
    assert_eq!(&word, b"word");
    assert_eq!(relay.links().len(), 1, "it alone");
    assert!(listener.accept().is_err(), "and nobody else came");
    drop((silent, near, far));
    let relay = Relay::to(listener.local_addr().unwrap().port());
    relay.take_silent();

    let pair = || {
        let near = TcpStream::connect(("127.0.0.1", relay.port)).unwrap();
        let (far, _) = within(SOON, "the relay's connection", || listener.accept().ok());
        far.set_nonblocking(false).unwrap();
        for end in [&near, &far] {
            end.set_read_timeout(Some(SOON)).unwrap();
        }
        (near, far)
    };
    let take = |from: &mut TcpStream, count: usize| {
        let mut bytes = vec![0; count];
        from.read_exact(&mut bytes).map(|()| bytes)
    };
    let (one, two, three) = (
        record(23, b"one"),
        record(23, b"two."),
        record(23, b"three"),
    );
    let all = [&one[..], &two, &three].concat();

    // Both ways, whole, and recorded; bytes that are no records pass as they are.
    let (mut near, mut far) = pair();
    near.write_all(&all).unwrap();
    assert_eq!(take(&mut far, all.len()).unwrap(), all);
    far.write_all(b"plain").unwrap();
    assert_eq!(take(&mut near, 5).unwrap(), b"plain");
    let link = relay.links()[0].clone();
    assert_eq!(link.recorded(Way::Up), all);
    assert_eq!(link.recorded(Way::Down), b"plain");
    // It records a byte before it gives it, and counts it afterwards: its reader may be sooner.
    let counted = |bytes: usize| (link.passed(Way::Up) >= bytes as u64).then_some(());
    within(SOON, "the count of what went on", || counted(all.len()));
    assert_eq!(link.passed(Way::Up), all.len() as u64);
    assert_eq!(relay.open().len(), 1);

    // A stall of one direction leaves the other, holds what comes and tells nobody of an end. It holds
    // whatever is written after it was told. One thread carries a direction and notices its end: when
    // it has noticed that, it had the record before, and would have counted it had it gone on. The end
    // was not told either, or the record could not arrive after the release.
    relay.stall(&[Way::Up]);
    near.write_all(&one).unwrap();
    far.write_all(b"still").unwrap();
    assert_eq!(take(&mut near, 5).unwrap(), b"still");
    drop(near);
    let (way, _) = within(SOON, "the end of a side", || link.ended());
    assert_eq!(way, Way::Up);
    assert_eq!(link.recorded(Way::Up), [&all[..], &one].concat());
    assert_eq!(link.passed(Way::Up), all.len() as u64, "it is held");
    relay.release();
    assert_eq!(take(&mut far, one.len()).unwrap(), one);
    assert_eq!(far.read(&mut [0]).unwrap(), 0, "and then the end");

    // What a rule says: once more, behind the next, changed, cut.
    for (act, wanted) in [
        (Act::Twice, [&one[..], &one, &two].concat()),
        (Act::BehindTheNext, [&two[..], &one].concat()),
        (Act::Cut(6), one[..6].to_vec()),
    ] {
        relay.rule(move |seen: Seen, _| if seen.index == 0 { act } else { Act::Pass });
        let (mut near, mut far) = pair();
        near.write_all(&[&one[..], &two].concat()).unwrap();
        assert_eq!(take(&mut far, wanted.len()).unwrap(), wanted, "{act:?}");
        if act == Act::Cut(6) {
            assert_eq!(far.read(&mut [0]).unwrap(), 0, "{act:?}: and then the end");
        } else {
            // Nothing more came, and no end: what comes next is the next record.
            near.write_all(&three).unwrap();
            assert_eq!(take(&mut far, three.len()).unwrap(), three, "{act:?}");
        }
    }
    relay.rule(|_, bytes| {
        bytes[5] ^= 1;
        Act::Pass
    });
    let (mut near, mut far) = pair();
    near.write_all(&one).unwrap();
    assert_eq!(take(&mut far, one.len()).unwrap(), record(23, b"nne"));
    relay.no_rule();

    // Later, slower and in pieces.
    relay.slow(Duration::from_millis(60), 200);
    let began = Instant::now();
    near.write_all(&one).unwrap();
    assert_eq!(take(&mut far, one.len()).unwrap(), one);
    assert!(
        began.elapsed() >= Duration::from_millis(100),
        "60 ms and 8 bytes at 200 a second"
    );
    relay.slow(Duration::ZERO, 0);
    relay.pieces(1, Duration::from_millis(5));
    let began = Instant::now();
    near.write_all(&two).unwrap();
    assert_eq!(take(&mut far, two.len()).unwrap(), two);
    assert!(began.elapsed() >= Duration::from_millis(40), "eight pauses");
    relay.pieces(0, Duration::ZERO);

    // Slower once the channel is open: at a byte a second each part of what opens it, more than a
    // thousand bytes, would take far longer than its reader waits.
    let (mut near, mut far) = pair();
    relay.slow_once_open(1);
    let parts = [record(23, &[1; 1000]), record(23, &[2; 1000])];
    for part in &parts {
        near.write_all(part).unwrap();
        assert_eq!(take(&mut far, part.len()).unwrap(), *part);
    }
    for part in &parts {
        far.write_all(part).unwrap();
        assert_eq!(take(&mut near, part.len()).unwrap(), *part);
    }
    relay.slow_once_open(200);
    let began = Instant::now();
    near.write_all(&three).unwrap();
    assert_eq!(take(&mut far, three.len()).unwrap(), three);
    assert!(
        began.elapsed() >= Duration::from_millis(50),
        "10 bytes at 200 a second"
    );
    relay.slow(Duration::ZERO, 0);

    // Nobody passes: a connection ends as soon as it is made; those there are, when they are cut.
    relay.refuse(true);
    let mut refused = TcpStream::connect(("127.0.0.1", relay.port)).unwrap();
    refused.set_read_timeout(Some(SOON)).unwrap();
    let end = refused.read(&mut [0]);
    assert!(
        matches!(&end, Ok(0)) || end.as_ref().is_err_and(was_ended),
        "{end:?}"
    );
    relay.cut();
    assert!(matches!(far.read(&mut [0]), Ok(0)));
}

/// The relay knows who ended a connection also where the sender goes on writing meanwhile: then a
/// failed write is the first that it hears of the end, or a limit that the system refuses to set.
#[test]
fn an_end_is_noticed_while_the_other_side_writes() {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    listener.set_nonblocking(true).unwrap();
    let relay = Relay::to(listener.local_addr().unwrap().port());
    relay.take_silent();
    for round in 0..60 {
        let mut near = TcpStream::connect(("127.0.0.1", relay.port)).unwrap();
        let (far, _) = within(SOON, "the relay's connection", || listener.accept().ok());
        // One small record after another, never so many that a buffer fills: on a Mac a write that
        // waits for room in a connection that ended may wait for ever, whatever limit it was given.
        near.set_nonblocking(true).unwrap();
        let done = Arc::new(AtomicBool::new(false));
        let its = Arc::clone(&done);
        let writer = std::thread::spawn(move || {
            let bytes = record(23, &[7; 20]);
            while !its.load(SeqCst) && near.write(&bytes).is_ok() {
                std::thread::sleep(Duration::from_micros(20));
            }
        });
        std::thread::sleep(Duration::from_millis(1 + round % 7));
        drop(far);
        let link = within(SOON, "the connection", || {
            relay.links().get(round as usize).cloned()
        });
        within(SOON, "its end", || link.is_over().then_some(()));
        done.store(true, SeqCst);
        writer.join().unwrap();
        let (way, _) = link.ended().expect("a side ended it, and not the relay");
        assert_eq!(way, Way::Down, "the one that listens ended it");
    }
}

/// Every window of sixteen bytes at each eighth byte of the files under `dir`, those with too few
/// different bytes to be anybody's left out: whatever run of 24 bytes of a file goes over a wire
/// holds one of them.
fn windows_of(dir: &Path, found: &mut HashSet<[u8; 16]>) {
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            windows_of(&path, found);
            continue;
        }
        let bytes = std::fs::read(&path).expect("a file of the run");
        for window in bytes.windows(16).step_by(8) {
            if window.iter().collect::<BTreeSet<_>>().len() >= 8 {
                found.insert(window.try_into().expect("sixteen bytes"));
            }
        }
    }
}

/// Whether a file under `dir` holds `text`.
fn stands_in(dir: &Path, text: &[u8]) -> bool {
    std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .any(|entry| {
            let path = entry.path();
            if path.is_dir() {
                stands_in(&path, text)
            } else {
                let bytes = std::fs::read(&path).unwrap_or_default();
                bytes.windows(text.len()).any(|window| window == text)
            }
        })
}

/// M2-01: whoever records everything that passes between all processes of a run, from their first
/// connection on, learns what TLS shows and nothing else (§6.5.1, §6.5.4). No private key, secret,
/// credential, floor or statement of any machine's directories is in the recording, no byte run of
/// a node's log, journal or authority's records, and no name: of a machine, a caller, a class, a
/// selector, the deployment or a request's key, each of which stands in those files. The channels'
/// own keys the harness cannot know: they never leave the processes.
#[test]
fn a_recording_of_a_whole_run_tells_nothing() {
    with_group("recorded", |mut group| {
        group.call();
        group.commits(40);
        group.finish();
        let relays = || {
            let between = group.peers.iter().flatten().chain(&group.clients);
            between.chain(&group.authority)
        };
        let recorded: Vec<Vec<u8>> = relays()
            .flat_map(Relay::links)
            .flat_map(|link| Way::BOTH.map(|way| link.recorded(way)))
            .collect();
        let total: usize = recorded.iter().map(Vec::len).sum();
        println!("recorded: {} directions, {total} bytes", recorded.len());
        for (from, relays) in group.peers.iter().enumerate() {
            for (to, relay) in relays.iter().enumerate() {
                let opened = relay.links().iter().any(|link| link.opened());
                assert_eq!(opened, from != to, "node {} to node {}", from + 1, to + 1);
            }
        }
        assert!(
            group
                .authority
                .iter()
                .all(|relay| !relay.links().is_empty())
        );
        // Records of the carrier alone, their insides encrypted after the hellos.
        for bytes in recorded.iter().filter(|bytes| !bytes.is_empty()) {
            let kinds: Vec<(u8, usize)> = records(bytes);
            let hello = kinds.first().expect("a record");
            assert_eq!(hello.0, 22, "a hello comes first: {kinds:?}");
            assert!(
                kinds[1..].iter().all(|(kind, _)| [20, 23].contains(kind)),
                "{kinds:?}"
            );
        }
        // The machines' files are whole once their processes have ended; and Windows lets nobody read
        // the file by which a running process holds its directory.
        group.processes = Processes(Vec::new());
        let mut known = HashSet::new();
        for machine in ["authority", "node-1", "node-2", "node-3", "caller"] {
            let (data, keys) = directories(&group.dir, machine);
            for dir in [data, keys, secrets(&group.dir, machine)] {
                windows_of(&dir, &mut known);
            }
        }
        assert!(known.len() > 10_000, "the machines' files: {}", known.len());
        for bytes in &recorded {
            let told = bytes.windows(16).position(|window| known.contains(window));
            assert_eq!(told, None, "sixteen bytes of a machine's files passed");
        }
        let (node, authority) = (
            directories(&group.dir, "node-1").0,
            directories(&group.dir, "authority").0,
        );
        for name in [
            "alice",
            "node-1",
            "node-2",
            "caller",
            "tessera-tm3",
            "replenish:",
            "tm7-relay-",
        ] {
            assert!(
                [&node, &authority]
                    .iter()
                    .any(|dir| stands_in(dir, name.as_bytes())),
                "{name} is in no file: no test"
            );
            for bytes in &recorded {
                let told = bytes
                    .windows(name.len())
                    .any(|window| window == name.as_bytes());
                assert!(!told, "{name} passed");
            }
        }
    });
}

/// One end of a carrier of the harness's own: whoever completes its handshake is anyone (§6.5.4,
/// 'Carrier'). Everything here waits, ten seconds and a little at most.
struct End {
    carrier: Carrier,
    stream: TcpStream,
    plain: Vec<u8>,
}

impl End {
    /// The initiator's end of a new connection to the loopback port `to`, its handshake done.
    fn connect(to: u16) -> Option<End> {
        End::over(TcpStream::connect(("127.0.0.1", to)).ok()?)
    }

    /// The initiator's end over `stream`, its handshake done.
    fn over(stream: TcpStream) -> Option<End> {
        End::secured(Initiator::new().ok()?.connect().ok()?, stream)
    }

    /// The end of `carrier` over `stream`, its handshake done; `None` where the peer ended it, or
    /// did not answer.
    fn secured(carrier: Carrier, stream: TcpStream) -> Option<End> {
        stream
            .set_read_timeout(Some(Duration::from_secs(15)))
            .ok()?;
        let mut end = End {
            carrier,
            stream,
            plain: Vec::new(),
        };
        while end.carrier.is_handshaking() {
            end.flush()?;
            if end.carrier.is_handshaking() && !end.take_in() {
                return None;
            }
        }
        end.flush()?;
        Some(end)
    }

    fn flush(&mut self) -> Option<()> {
        while self.carrier.wants_write() {
            self.carrier.write_tls(&mut self.stream).ok()?;
        }
        Some(())
    }

    /// Takes in what arrives next; whether anything did, and was sound.
    fn take_in(&mut self) -> bool {
        match self.carrier.read_tls(&mut self.stream) {
            Ok(Ok(count)) if count > 0 => {
                let _ = self.carrier.reader().read_to_end(&mut self.plain);
                true
            }
            _ => false,
        }
    }

    fn send(&mut self, mut bytes: &[u8]) -> Option<()> {
        while !bytes.is_empty() {
            let count = self.carrier.send(bytes).ok()?;
            bytes = &bytes[count..];
            self.flush()?;
        }
        Some(())
    }

    /// An opening message with its length before it (R9.4), once it is there whole.
    fn opening(&mut self) -> Option<Vec<u8>> {
        loop {
            if let Some(prefix) = self.plain.get(..4) {
                let length = u32::from_be_bytes(prefix.try_into().ok()?) as usize;
                if self.plain.len() >= 4 + length {
                    return Some(self.plain.drain(..4 + length).collect());
                }
            }
            if !self.take_in() {
                return None;
            }
        }
    }

    /// Everything the peer still sends before it ends the connection.
    fn rest(mut self) -> Vec<u8> {
        while self.take_in() {}
        self.plain
    }
}

/// What a party in the middle answers an initiator, made of its opening message.
type Answer = fn(&[u8]) -> Vec<u8>;

/// What a party in the middle got out of one connection: what the initiator sent it, and what the
/// responder did.
struct Between {
    opening: Vec<u8>,
    initiator: Vec<u8>,
    responder: Vec<u8>,
}

/// A party in the middle of the connections to the loopback port `to`: it completes the carrier's
/// handshake with each side and passes the initiator's opening message on. The responder judges it
/// over another binding than it was signed for; and the initiator, which no responder answers, gets
/// what `answer` makes of its own opening message. Where it listens, and what became of each.
fn party_in_the_middle(to: u16, answer: Answer) -> (u16, Receiver<Option<Between>>) {
    let listener = TcpListener::bind(("127.0.0.1", 0)).expect("a port");
    let port = listener.local_addr().unwrap().port();
    let (told, outcomes) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let responder = Responder::new().expect("a carrier");
        for stream in listener.incoming().flatten() {
            let carrier = responder.accept().expect("a carrier");
            let told = told.clone();
            std::thread::spawn(move || {
                let outcome = (|| {
                    let mut near = End::secured(carrier, stream)?;
                    let mut far = End::connect(to)?;
                    let opening = near.opening()?;
                    far.send(&opening)?;
                    let responder = far.rest();
                    let _ = near.send(&answer(&opening));
                    Some(Between {
                        initiator: near.rest(),
                        opening,
                        responder,
                    })
                })();
                let _ = told.send(outcome);
            });
        }
    });
    (port, outcomes)
}

/// M2-02: a party that completes the carrier's handshake with each side and passes both openings on
/// gets nothing from either (§6.5.4, 'Binding': the exporter differs between any two connections).
/// The responder ends the connection and has said nothing on it; the initiator, whose opening
/// message is all it ever sent, ends it at an answer that is no responder's for this connection.
/// Between two nodes and between a caller and a node; the group commits meanwhile and after.
#[test]
fn a_party_in_the_middle_is_refused_by_both_sides() {
    with_group("middle", |mut group| {
        let leader = group.call();
        let other = (leader + 1) % 3;
        for (what, relay, door) in [
            ("a node and a node", &group.peers[leader][other], other),
            ("a caller and a node", &group.clients[leader], leader + 3),
        ] {
            let answers: [Answer; 2] = [
                // Its own opening message, and one that claims to be as long as may be.
                |opening| opening.to_vec(),
                |_| [&131_072u32.to_be_bytes()[..], &[0; 1000]].concat(),
            ];
            for answer in answers {
                let (port, outcomes) = party_in_the_middle(group.ports[door], answer);
                relay.redirect(port);
                relay.cut();
                let between = loop {
                    let outcome = outcomes.recv_timeout(SOON).expect("a connection");
                    if let Some(between) = outcome {
                        break between;
                    }
                };
                relay.redirect(group.ports[door]);
                relay.cut();
                assert!(between.opening.len() > 10_000, "{what}: an opening message");
                assert!(
                    between.responder.is_empty(),
                    "{what}: the responder answered"
                );
                assert!(
                    between.initiator.is_empty(),
                    "{what}: the initiator went on"
                );
            }
        }
        group.commits(10);
        group.finish();
    });
}

/// Where in a connection a record is struck, and what is done to it.
type Blow = (&'static str, fn(&Seen) -> bool, fn(&mut Vec<u8>) -> Act);

/// Lets each of `blows` fall on the connections through `relay`, one after the other, each on a
/// connection made for it: the connection must end, whichever side ends it, and the next one must
/// carry protocol messages again and the group commit. `relay` finds the relay in the group.
///
/// The connections there are go on until they are cut, so a blow is for those after them: one that
/// fell on a request in between would strike a connection that nobody but this test ends then.
fn let_fall(group: &mut Group, what: &str, relay: fn(&Group, usize) -> &Relay, blows: &[Blow]) {
    for (name, wanted, act) in blows {
        let (leader, number) = falls(group, &format!("{what}, {name}"), relay, *wanted, *act);
        let its = relay(group, leader);
        let link = its.links()[number].clone();
        let took = within(SOON, &format!("{what}, {name}: its end"), || {
            let cut = act(&mut vec![0; 100]) != Act::Pass && link.is_over();
            (link.ended().is_some() || cut).then(|| link.began.elapsed())
        });
        its.no_rule();
        within(SOON, &format!("{what}, {name}: another connection"), || {
            its.links()[number + 1..]
                .iter()
                .any(|link| link.stands())
                .then_some(())
        });
        group.commits(5);
        println!("{what}, {name}: ended within {took:?} of its beginning");
    }
}

/// Aims a blow at the connections through `relay` that are made from now on, those there are being cut,
/// and waits until it falls: who led, and the number of the connection that it struck. An entry and a
/// request pass where the leader is, so that the blow is aimed anew when the group commits under another.
fn falls(
    group: &mut Group,
    what: &str,
    relay: fn(&Group, usize) -> &Relay,
    wanted: fn(&Seen) -> bool,
    act: fn(&mut Vec<u8>) -> Act,
) -> (usize, usize) {
    let deadline = Instant::now() + SOON;
    loop {
        let leader = group.commits(1);
        let its = relay(group, leader);
        let present = its.links();
        let next = present.len();
        let struck = strike(
            its,
            move |seen| seen.connection >= next && wanted(seen),
            act,
        );
        for link in present {
            link.cut();
        }
        loop {
            if let Some(number) = struck.number() {
                return (leader, number);
            }
            if group.led_last().is_some_and(|node| node != leader) {
                break;
            }
            assert!(
                Instant::now() < deadline,
                "{what}: a connection: not within {SOON:?}"
            );
            std::thread::sleep(Duration::from_millis(5));
        }
        println!("{what}: the lead changed before it fell, and it is aimed anew");
        relay(group, leader).no_rule();
    }
}

/// The relay from the leader to the node after it.
fn to_a_peer(group: &Group, leader: usize) -> &Relay {
    &group.peers[leader][(leader + 1) % 3]
}

/// The relay from the caller to the leader.
fn to_the_leader(group: &Group, leader: usize) -> &Relay {
    &group.clients[leader]
}

/// Whether a record between two nodes carries an entry of the log: a heartbeat and the answer to it
/// take 47 to 52 bytes, an entry of these runs 249 to 255.
fn is_entry(seen: &Seen) -> bool {
    seen.stage == Stage::Messages && seen.way == Way::Up && seen.length > 200
}

/// M2-03: one bit changed in the first flight of either side, in the opening message of either side
/// and in a record in the middle of a commit, between two nodes and between a caller and a node.
/// The connection ends each time and the group commits over a new one; at the end no entry differs
/// between the replicas (§6.5.4, 'Carrier'; §2.1).
#[test]
fn a_changed_bit_ends_the_connection_and_nothing_else() {
    with_group("changed", |mut group| {
        group.call();
        let first: Blow = (
            "the initiator's first flight",
            |seen| seen.stage == Stage::Hello && seen.way == Way::Up,
            flip,
        );
        let second: Blow = (
            "the responder's first flight",
            |seen| seen.stage == Stage::Hello && seen.way == Way::Down,
            flip,
        );
        let third: Blow = (
            "the initiator's opening",
            |seen| seen.stage == Stage::Opening && seen.way == Way::Up,
            flip,
        );
        let fourth: Blow = (
            "the responder's opening",
            |seen| seen.stage == Stage::Opening && seen.way == Way::Down,
            flip,
        );
        let entry: Blow = ("an entry", is_entry, flip);
        let request: Blow = (
            "a request",
            |seen| seen.stage == Stage::Messages && seen.way == Way::Up,
            flip,
        );
        let answer: Blow = (
            "an answer",
            |seen| seen.stage == Stage::Messages && seen.way == Way::Down,
            flip,
        );
        let_fall(
            &mut group,
            "node to node",
            to_a_peer,
            &[first, second, third, fourth, entry],
        );
        let_fall(
            &mut group,
            "caller to node",
            to_the_leader,
            &[first, second, third, fourth, request, answer],
        );
        group.finish();
    });
}

/// Whether the peer ended the connection without reading all that it was sent. Windows tells it in
/// a second way where this side was sending.
fn was_ended(error: &std::io::Error) -> bool {
    matches!(
        error.kind(),
        ErrorKind::ConnectionReset | ErrorKind::ConnectionAborted
    )
}

/// A connection to the loopback port `to` on which `bytes` are sent as they are, and what comes
/// back until the peer ends it: how much, and after what time.
fn send_again(to: u16, bytes: &[u8]) -> (Vec<u8>, Duration) {
    let began = Instant::now();
    let mut stream = TcpStream::connect(("127.0.0.1", to)).expect("a node listens");
    stream
        .set_read_timeout(Some(Duration::from_secs(15)))
        .unwrap();
    // The peer may end the connection before it has everything.
    let _ = stream.write_all(bytes);
    let (mut back, mut buffer) = (Vec::new(), [0; 4096]);
    loop {
        match stream.read(&mut buffer) {
            Ok(0) => break,
            Ok(count) => back.extend_from_slice(&buffer[..count]),
            Err(error) => {
                assert!(was_ended(&error), "it was not ended: {error}");
                break;
            }
        }
    }
    (back, began.elapsed())
}

/// M2-04: a recorded connection repeated from its first byte, one record repeated, two exchanged.
/// The first ends in the carrier's handshake, since the other side's part of it is another each
/// time; the others end the connection at the record that does not come in its turn. Nothing has an
/// effect: the count read at the end is the number of commits, each made once (§6.5.4, §1.4).
#[test]
fn nothing_repeated_or_exchanged_has_an_effect() {
    with_group("repeated", |mut group| {
        let leader = group.call();
        group.commits(10);
        for (what, relay, door) in [
            ("a node's", to_a_peer(&group, leader), (leader + 1) % 3),
            ("a caller's", to_the_leader(&group, leader), leader + 3),
        ] {
            let link = relay
                .links()
                .into_iter()
                .find(|link| link.carried_messages());
            let link = link.expect("a connection with messages");
            let first = records(&link.recorded(Way::Down));
            let (back, took) = send_again(group.ports[door], &link.recorded(Way::Up));
            let again = records(&back);
            println!("{what} connection again: {again:?} after {took:?}");
            assert!(
                took < Duration::from_secs(5),
                "{what}: ended at once, not at a deadline"
            );
            // The responder's handshake as before, then at most an alert: no opening message.
            let opening = first.iter().filter(|(_, length)| *length > 10_000).count();
            assert!(opening > 0, "the recorded one was answered: {first:?}");
            assert!(
                again.iter().all(|(_, length)| *length < 10_000) && again.len() < first.len(),
                "{again:?}"
            );
        }
        let twice: Blow = ("an entry twice", is_entry, |_| Act::Twice);
        let behind: Blow = ("an entry behind the next record", is_entry, |_| {
            Act::BehindTheNext
        });
        let_fall(&mut group, "node to node", to_a_peer, &[twice, behind]);
        let request: Blow = (
            "a request twice",
            |seen| seen.stage == Stage::Messages && seen.way == Way::Up,
            |_| Act::Twice,
        );
        let answer: Blow = (
            "an answer twice",
            |seen| seen.stage == Stage::Messages && seen.way == Way::Down,
            |_| Act::Twice,
        );
        let_fall(
            &mut group,
            "caller to node",
            to_the_leader,
            &[request, answer],
        );
        group.finish();
    });
}

/// M2-07: a connection cut before the carrier's handshake, within it, after one proof, in the
/// middle of an entry, and between a commit and its reply: each time one that failed, and no more.
/// The request whose reply was cut off is tried again under its key and answered once (§1.4): the
/// count read at the end is the number of commits.
#[test]
fn a_connection_cut_at_any_stage_is_one_that_failed() {
    with_group("cut", |mut group| {
        group.call();
        let within_it: [Blow; 2] = [
            (
                "in the initiator's first flight",
                |seen| seen.stage == Stage::Hello && seen.way == Way::Up,
                |bytes| Act::Cut(bytes.len() / 2),
            ),
            (
                "in the responder's first flight",
                |seen| seen.stage == Stage::Hello && seen.way == Way::Down,
                |bytes| Act::Cut(bytes.len() / 2),
            ),
        ];
        let after_one: Blow = (
            "after one proof",
            |seen| seen.stage == Stage::Opening && seen.way == Way::Down,
            |_| Act::Cut(0),
        );
        let entry: Blow = ("in an entry", is_entry, |bytes| Act::Cut(bytes.len() / 2));
        let reply: Blow = (
            "between a commit and its reply",
            |seen| seen.stage == Stage::Messages && seen.way == Way::Down,
            |_| Act::Cut(0),
        );
        for relay in [to_a_peer, to_the_leader] {
            let leader = group.commits(1);
            let its = relay(&group, leader);
            its.refuse(true);
            its.cut();
            std::thread::sleep(Duration::from_secs(1));
            its.refuse(false);
            group.commits(5);
        }
        let node = [&within_it[..], &[after_one, entry]].concat();
        let_fall(&mut group, "node to node", to_a_peer, &node);
        let caller = [&within_it[..], &[after_one, reply, reply, reply]].concat();
        let_fall(&mut group, "caller to node", to_the_leader, &caller);
        group.finish();
    });
}

/// The opening deadline (Appendix A).
const OPENING: Duration = Duration::from_secs(10);

/// The relays between the node `alone`, from 0, and each other node, by what they carry: what it
/// sends and what it is sent. A node connects to each of the others and sends on that connection
/// alone, so that what it hears comes over the connections it accepted.
fn around(group: &Group, alone: usize) -> (Vec<&Relay>, Vec<&Relay>) {
    let others = || (0..3).filter(move |other| *other != alone);
    (
        others().map(|other| &group.peers[alone][other]).collect(),
        others().map(|other| &group.peers[other][alone]).collect(),
    )
}

/// Waits until a node other than `alone` commits: which, and how long that took.
fn successor(group: &mut Group, alone: usize) -> (usize, Duration) {
    let began = Instant::now();
    loop {
        let node = group.commits(1);
        if node != alone {
            return (node, began.elapsed());
        }
        assert!(
            began.elapsed() < SOON,
            "node {} goes on committing",
            alone + 1
        );
    }
}

/// Asserts that every connection which began after `since` and got nowhere was ended by the opening
/// deadline, its pending place given back; and says how many that were there before still are.
fn account_for(what: &str, relays: &[&Relay], since: Instant) {
    let (mut kept, mut held) = (0, Vec::new());
    for link in relays.iter().flat_map(|relay| relay.links()) {
        let lasted = link.lasted().unwrap_or_else(|| link.began.elapsed());
        if link.began < since {
            kept += usize::from(link.ended().is_none() && !link.is_over());
        } else {
            assert!(
                lasted < OPENING * 3 / 2,
                "{what}: pending for {lasted:?}: {}",
                link.tell()
            );
            held.push(lasted);
        }
    }
    println!("{what}: {kept} channels are still held open; the later attempts lasted {held:?}");
}

/// M2-05: the leader's connections to its peers and to the authority stall both ways, and nobody is
/// told. The others find it out by their own deadlines and elect another; the old leader answers
/// nothing on its old word, though a caller reaches it all the while: the count of every strict read
/// is that of the commits, and the checker finds one history (§6.4.3, §2.3). What opens meanwhile
/// gives its pending place back at the opening deadline. Once the path is whole the old leader
/// follows, and holds the same log. The channels on which somebody wrote are given up meanwhile, and
/// so are the attempts to open others: [`a_path_that_forgot_its_connections_is_opened_anew`].
#[test]
fn a_leader_whose_paths_stall_is_replaced() {
    with_group("stalled", |mut group| {
        group.call();
        let leader = group.commits(5);
        let since = Instant::now();
        let (out, into) = around(&group, leader);
        let paths = [&out[..], &into, &[&group.authority[leader + 1]]].concat();
        for relay in &paths {
            relay.stall(&Way::BOTH);
        }
        let (next, took) = successor(&mut group, leader);
        println!(
            "node {} commits {took:?} after node {} was cut off",
            next + 1,
            leader + 1
        );
        group.commits(10);
        let left = (OPENING * 3 / 2).saturating_sub(since.elapsed());
        std::thread::sleep(left);
        let (out, into) = around(&group, leader);
        account_for("out of it", &out, since);
        account_for("into it", &into, since);
        account_for("to the authority", &[&group.authority[leader + 1]], since);
        for relay in out
            .iter()
            .chain(&into)
            .chain(&[&group.authority[leader + 1]])
        {
            relay.release();
        }
        group.commits(5);
        group.finish();
    });
}

/// M2-05's other half, a path that forgot its connections, as a firewall does that starts again:
/// those there are pass nothing on and end nowhere, and new ones pass. The system would tell nobody
/// for minutes. Whoever wrote on such a channel finds it out by the silence that follows, since a
/// peer that lives gives a sign within two seconds, and opens another (TM7's slice 7n;
/// `TesseraChannelLink lookAt:`).
#[test]
fn a_path_that_forgot_its_connections_is_opened_anew() {
    with_group("forgotten", |mut group| {
        let leader = group.call();
        let alone = (leader + 1) % 3;
        // What each of the two sends the other, and what the cut-off node sends the third voter,
        // which it asks for its vote while it hears nobody.
        let paths = |group: &Group| {
            let of = |from: usize, to: usize| group.peers[from][to].links();
            [
                of(leader, alone),
                of(alone, leader),
                of(alone, 3 - leader - alone),
            ]
        };
        let before = paths(&group).map(|links| links.len());
        let (out, into) = around(&group, alone);
        for relay in out.iter().chain(&into) {
            relay.stall_present(&Way::BOTH);
        }
        let since = Instant::now();
        group.commits(5);
        within(SILENCE * 3, "the cut-off node's new channels", || {
            let now = paths(&group);
            let new = |path: usize| &now[path][before[path]..];
            let both = [0, 1]
                .iter()
                .all(|path| new(*path).iter().any(|link| link.stands()));
            (both && new(2).iter().any(|link| link.opened())).then_some(())
        });
        let first = |path: usize| paths(&group)[path][before[path]].began - since;
        println!(
            "opened anew: to the cut-off node after {:?}, from it after {:?} and {:?}",
            first(0),
            first(1),
            first(2)
        );
        group.finish();
    });
}

/// The same for the path to the authority, on which a node has two channels: one for its lease, and
/// one on which it stays, to be told of a new floor (§6.5.3). It says nothing on that one for long,
/// and so would never miss an answer; whoever was revoked meanwhile would be believed for the ten
/// minutes of Appendix A's order check interval. So it asks when the channel was quiet for half a
/// minute (`TesseraCredentialKeeper quietMillis`), and both are opened anew.
#[test]
fn a_node_that_only_listens_finds_a_forgotten_path() {
    with_group("listening", |mut group| {
        let node = (group.call() + 1) % 3;
        let relay = &group.authority[node + 1];
        // The keeper's channel and the lease's, each once it carries messages.
        within(SOON, "both channels to the authority", || {
            let open = relay.open();
            let used = open.iter().filter(|link| link.carried_messages());
            (used.count() == 2).then_some(())
        });
        let before = relay.links().len();
        relay.stall_present(&Way::BOTH);
        let since = Instant::now();
        let quiet = Duration::from_secs(30);
        within(quiet + SILENCE * 2, "both channels made again", || {
            let links = relay.links();
            let new = links[before..]
                .iter()
                .filter(|link| link.carried_messages());
            (new.count() >= 2).then_some(())
        });
        let began: Vec<Duration> = relay.links()[before..]
            .iter()
            .map(|link| link.began - since)
            .collect();
        println!("opened anew to the authority after {began:?}");
        group.commits(5);
        group.finish();
    });
}

/// The same for a caller: its request is lost with the channels, and so would be an answer. It gives
/// each channel up for its silence, asks again under the same key (§1.4), and is answered long
/// before the minute that it waits for an answer from a node that lives. The count at the end says
/// that nothing ran twice.
#[test]
fn a_caller_on_forgotten_channels_is_answered() {
    with_group("asking", |mut group| {
        group.call();
        let held: usize = group.clients.iter().map(|relay| relay.open().len()).sum();
        for relay in &group.clients {
            relay.stall_present(&Way::BOTH);
        }
        let since = Instant::now();
        group.commits(2);
        let took = since.elapsed();
        println!("answered after {took:?}, {held} channels having been forgotten");
        assert!(
            held > 0 && took < SILENCE * 4,
            "{took:?} over {held} channels"
        );
        group.finish();
    });
}

/// M2-06, one direction alone: what the leader sends its peers is lost, while it hears them. They
/// elect another, and it learns so from them: neither side stays convinced alone.
#[test]
fn a_leader_that_is_not_heard_is_replaced() {
    one_way("unheard", |group, leader| around(group, leader).0);
}

/// M2-06, the other direction: what the leader is sent is lost, while its peers hear it. It can
/// commit nothing, and its heartbeats keep the others from an election, until it steps down for want
/// of answers from a majority (TM7's slice 7m; `TesseraRaftNode isAnsweredWithin:`). The voter that
/// hears nobody then campaigns in one term after another, which the others leave unread.
#[test]
fn a_leader_that_hears_nobody_steps_down() {
    one_way("unhearing", |group, leader| around(group, leader).1);
}

/// Stalls the initiators' side of the connections that `lost` names around the leader: the group
/// must commit again under another leader, and go on once the path is whole.
fn one_way(name: &str, lost: fn(&Group, usize) -> Vec<&Relay>) {
    with_group(name, |mut group| {
        group.call();
        let leader = group.commits(5);
        let since = Instant::now();
        for relay in lost(&group, leader) {
            relay.stall(&[Way::Up]);
        }
        let (next, took) = successor(&mut group, leader);
        println!("{name}: node {} commits {took:?} after", next + 1);
        group.commits(5);
        account_for(name, &lost(&group, leader), since);
        for relay in lost(&group, leader) {
            relay.release();
        }
        group.commits(5);
        group.finish();
    });
}

/// M2-08: a large opening message, and one of the largest size, in pieces of 1, 536 and 1,460 bytes.
/// The first is that of a machine with as many roles as the authority admits, 35 KB: it succeeds;
/// and where the path is slower than the opening deadline allows, the connection ends at the
/// deadline. The second has the 131,072 bytes of the opening bound and says nothing, since no
/// deployment of a test has a floor that long: the responder takes it whole, well within the
/// deadline, and ends the connection (§6.5.4, 'Opening deadline', 'Opening bound').
#[test]
fn a_large_opening_in_pieces_succeeds_or_ends_at_the_deadline() {
    let Some((corpus, tessera)) = roots() else {
        return;
    };
    let deployed = Deployed::shared_with(&tessera, &corpus, &RELAYED);
    with_fresh_ports_on_a_taken_port("pieces", |dir| {
        deployed.equip(dir);
        let port = free_ports(1)[0];
        let relay = Relay::to(port);
        let (lines, received) = std::sync::mpsc::channel();
        let mut seen = Vec::new();
        let child = start_authority(&deployed, dir, port, &lines);
        let mut processes = Processes(vec![Some(child)]);
        wait_until_ready(&received, &mut seen, &mut processes.0, &[AUTHORITY], dir);
        // Its machine opens as the first of its callers and asks for a session.
        let ask = || {
            let eval = format!(
                "| caller | caller := TesseraNodeCaller ports: #() authorityPort: {}. \
                 (caller sessionFor: caller callers first) printString",
                relay.port
            );
            let output = output_of(&mut deployed.launch(
                dir,
                "crowd",
                &["--connect", &relay.port.to_string(), "--eval", &eval],
            ));
            answer_of("crowd", &output)
        };
        for size in [1, 536, 1460] {
            relay.pieces(size, Duration::ZERO);
            let before = relay.links().len();
            assert_eq!(ask(), "true", "pieces of {size}");
            for link in &relay.links()[before..] {
                let sent = records(&link.recorded(Way::Up));
                let opening: usize = sent.iter().map(|(_, length)| length).sum();
                assert!(opening > 34_000, "the opening message is large: {sent:?}");
                assert!(link.carried_messages(), "{}", link.tell());
                println!(
                    "{opening} bytes up in pieces of {size}, {:?} in all",
                    link.lasted()
                );
            }
        }
        for size in [1, 536, 1460] {
            relay.pieces(size, Duration::ZERO);
            let mut end = End::connect(relay.port).expect("a handshake");
            let link = relay.links().pop().expect("its connection");
            let bound = 131_072u32;
            let message = [&bound.to_be_bytes()[..], &vec![133; bound as usize]].concat();
            let sent = end.send(&message);
            assert!(end.rest().is_empty(), "nothing was answered");
            let lasted = within(SOON, "its end", || link.lasted());
            println!("the largest message in pieces of {size}: {lasted:?}");
            assert!(sent.is_some(), "sent whole");
            within(SOON, "all of it read", || {
                (link.passed(Way::Up) > u64::from(bound)).then_some(())
            });
            assert!(lasted < OPENING * 9 / 10, "{lasted:?}: before the deadline");
        }
        // 1,460 bytes at a time, 600 ms apart: the opening message alone would take 14 s.
        relay.pieces(1460, Duration::from_millis(600));
        let before = relay.links().len();
        assert_eq!(ask(), "false", "slower than the deadline");
        for link in &relay.links()[before..] {
            // The process may have ended before it closed its last attempt's connection.
            let lasted = within(SOON, "its end", || link.lasted());
            println!("slower than the deadline: ended after {lasted:?}");
            assert!(!link.carried_messages(), "{}", link.tell());
            // The machine counts from its attempt to connect, a moment before the relay took it.
            assert!(
                (OPENING * 9 / 10..OPENING * 5 / 4).contains(&lasted),
                "{lasted:?}"
            );
        }
        drop(processes);
        case_ends(&deployed, dir);
    });
}

/// M2-09: the start of an opening, one byte a second: the connection is closed at the opening
/// deadline, not later through each byte. The bytes of the carrier's first flight, and, on a
/// connection whose handshake is over, those of an opening message, at each door of a deployment.
#[test]
fn a_byte_a_second_buys_no_time() {
    with_group("slow", |group| {
        let doors = [group.ports[0], group.ports[3], group.ports[6]];
        std::thread::scope(|scope| {
            for door in doors {
                scope.spawn(move || {
                    // A hello of the carrier's shape: a record that would hold 1,353 bytes.
                    let mut stream = TcpStream::connect(("127.0.0.1", door)).unwrap();
                    let began = Instant::now();
                    let hello = [&[22, 3, 1, 5, 73, 1, 0, 5, 69, 3, 3][..], &[7; 60]].concat();
                    ended_at_the_deadline(began, &mut stream, |stream, at| {
                        stream.write_all(&hello[at..=at]).is_ok()
                    });
                });
                scope.spawn(move || {
                    let stream = TcpStream::connect(("127.0.0.1", door)).unwrap();
                    let began = Instant::now();
                    let mut end = End::over(stream).expect("a handshake");
                    let mut stream = end.stream.try_clone().unwrap();
                    let opening = [&30_000u32.to_be_bytes()[..], &[133; 60]].concat();
                    ended_at_the_deadline(began, &mut stream, |_, at| {
                        end.send(&opening[at..=at]).is_some()
                    });
                });
            }
        });
    });
}

/// Has `send` send one byte a second, told its number, until the peer ends the connection, which it
/// must do at the opening deadline after `began`, the moment at which the connection was made: the
/// deadline runs from its acceptance (§6.5.4).
fn ended_at_the_deadline(
    began: Instant,
    stream: &mut TcpStream,
    mut send: impl FnMut(&mut TcpStream, usize) -> bool,
) {
    stream
        .set_read_timeout(Some(Duration::from_secs(1)))
        .unwrap();
    for at in 0..15 {
        let sent = send(stream, at);
        let ended = match stream.read(&mut [0; 4096]) {
            Ok(count) => count == 0,
            Err(error) => was_ended(&error),
        };
        if ended || !sent {
            let lasted = began.elapsed();
            println!("a byte a second: ended after {lasted:?}");
            assert!(
                (OPENING * 9 / 10..OPENING * 5 / 4).contains(&lasted),
                "{lasted:?}"
            );
            return;
        }
    }
    panic!("a byte a second: the connection is still there");
}

/// M2-10, §7.10's 'Pending connections': a party without a credential completes the carrier's
/// handshake on more connections than the 64 that may be pending and sends nothing more, while a
/// real peer comes back. The machine takes no more than 64 and closes each at the opening deadline;
/// the peer, which tries again, is on its channel soon after; and the channels that were open stay
/// in use, the group committing throughout.
#[test]
fn a_real_peer_returns_while_every_pending_place_is_held() {
    with_group("pending", |mut group| {
        let leader = group.call();
        let peer = (leader + 1) % 3;
        let door = group.ports[leader];
        let began = Instant::now();
        let holders: Vec<_> = (0..70)
            .map(|_| {
                std::thread::spawn(move || {
                    let end = End::connect(door);
                    let made = began.elapsed();
                    end.map(|end| {
                        assert!(end.rest().is_empty());
                        (made, began.elapsed())
                    })
                })
            })
            .collect();
        std::thread::sleep(Duration::from_secs(2));
        let relay = &group.peers[peer][leader];
        relay.cut();
        let back = relay.links().len();
        // The group goes on meanwhile: the leader and the node that keeps its channel.
        group.commits(20);
        let relay = &group.peers[peer][leader];
        let returned = within(OPENING * 5 / 2, "the peer's return", || {
            relay.links()[back..]
                .iter()
                .any(|link| link.stands())
                .then(|| began.elapsed())
        });
        println!("the peer is back {returned:?} after the first of the 70");
        let held: Vec<_> = holders
            .into_iter()
            .filter_map(|holder| holder.join().expect("a holder"))
            .collect();
        let early = held.iter().filter(|(made, _)| *made < OPENING / 2).count();
        assert_eq!(early, 64, "at most 64 are pending at a time: {held:?}");
        for (made, ended) in &held {
            assert!(
                *ended < *made + OPENING * 5 / 4,
                "closed at the deadline: {held:?}"
            );
        }
        group.commits(5);
        group.finish();
    });
}

/// Where a process of a run cannot listen, since another one has its port, the harness finds that
/// out at once and tries other ports, and does not wait for a word that never comes.
#[test]
fn a_taken_port_is_noticed_at_once() {
    let Some((corpus, tessera)) = roots() else {
        return;
    };
    let deployed = Deployed::shared_with(&tessera, &corpus, &RELAYED);
    let taken = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let ports = std::cell::Cell::new(taken.local_addr().unwrap().port());
    let runs = std::cell::Cell::new(0);
    // From the first run on: the case waits for its turn before that.
    let began = std::cell::Cell::new(Instant::now());
    with_fresh_ports_on_a_taken_port("taken", |dir| {
        if runs.replace(runs.get() + 1) == 0 {
            began.set(Instant::now());
        }
        deployed.equip(dir);
        let (lines, received) = std::sync::mpsc::channel();
        let child = start_authority(&deployed, dir, ports.replace(free_ports(1)[0]), &lines);
        let mut processes = Processes(vec![Some(child)]);
        let mut seen = Vec::new();
        wait_until_ready(&received, &mut seen, &mut processes.0, &[AUTHORITY], dir);
        drop(processes);
        case_ends(&deployed, dir);
    });
    assert_eq!(runs.get(), 2, "a second run on another port");
    let took = began.get().elapsed();
    assert!(took < SOON, "{took:?}");
}

/// M1-08: the address under which one node finds a peer is a third party's, by a wrong entry in its
/// configuration or by somebody on the path. The third party is a machine of the deployment, so that
/// its credential stands and its proof verifies: what is wrong is the name. Neither side takes the
/// other for the one it expects, no message is sent on such a connection, and the group commits on
/// (§6.5.4: a channel is to the machine that the initiator names).
#[test]
fn a_peer_at_a_third_partys_address_is_not_believed() {
    the_third_party("third-party", None);
    if let Some(address) = common::network_address("a changed address (M1-08)") {
        the_third_party("network-third-party", Some(address));
    }
}

fn the_third_party(name: &str, address: Option<IpAddr>) {
    with_group_at(name, address, |mut group| {
        let leader = group.call();
        // The node that does not lead looks for the leader's other follower at the leader's port.
        let node = (leader + 1) % 3;
        let peer = (leader + 2) % 3;
        let changed = &group.peers[node][peer];
        let before = changed.links().len();
        changed.redirect(group.ports[leader]);
        changed.cut();
        let tried = within(SOON, "three attempts at the third party", || {
            let links = group.peers[node][peer].links().split_off(before);
            let over = links.iter().filter(|link| link.is_over()).count();
            (over >= 3).then_some(links)
        });
        for link in &tried {
            assert!(
                !link.carried_messages(),
                "{name}: a message to a third party: {}",
                link.tell()
            );
        }
        group.commits(10);
        let changed = &group.peers[node][peer];
        changed.redirect(group.ports[peer]);
        within(SOON, "the peer's own channel", || {
            let links = group.peers[node][peer].links();
            links.last().filter(|link| link.opened()).map(|_| ())
        });
        group.commits(5);
        group.finish();
    });
}

/// The entries of the group's log in the caller's history, by index: each one's term, and whether it
/// completes a request.
fn entries_of(history: &[String]) -> Vec<(u64, bool)> {
    let after = |line: &str, name: &str| -> u64 {
        let (_, rest) = line.split_once(name).expect("a field of an entry");
        let digits = rest.trim_start().split(|c: char| !c.is_ascii_digit());
        digits
            .into_iter()
            .next()
            .unwrap()
            .parse()
            .expect("a number")
    };
    let entries = history
        .iter()
        .filter(|line| line.contains("\"kind\":\"entry\""));
    let mut found: Vec<(u64, u64, bool)> = entries
        .map(|line| {
            let completes = line.contains("\"type\":\"mutationCompletion\"");
            (
                after(line, "\"index\":"),
                after(line, "\"term\":"),
                completes,
            )
        })
        .collect();
    found.sort_unstable();
    found
        .into_iter()
        .map(|(_, term, done)| (term, done))
        .collect()
}

/// The term in which each commit was made of which the caller said a line, the first one's first.
fn terms_of_commits(group: &Group) -> Vec<u64> {
    let (_, history) = caller_history(&group.seen).expect("the caller's history");
    let commits = entries_of(&history).into_iter().filter(|(_, done)| *done);
    let terms: Vec<u64> = commits.map(|(term, _)| term).collect();
    terms[terms.len() - made(group)..].to_vec()
}

/// How many commits the caller has said it made.
fn made(group: &Group) -> usize {
    let commits = |line: &&String| line.starts_with("0: commit ");
    group.seen.iter().filter(commits).count()
}

/// Waits for `time` while the caller commits, and for one commit more; how many it made a second.
fn commits_during(group: &mut Group, time: Duration) -> f64 {
    group.commits(1);
    let (first, began) = (made(group), Instant::now());
    while began.elapsed() < time {
        group.commits(1);
    }
    (made(group) - first) as f64 / began.elapsed().as_secs_f64()
}

/// M2-11: every path of the group, between its voters, to the authority and to the caller, takes
/// longer each way. The group commits under each delay, and no election starts without a cause: the
/// term of the commits stays, which every election that anybody began would have raised (§2.1).
/// Reported are the commits a second and the elections; no bound is claimed for either (§7.9). Then
/// the leader's channel to a peer is cut, so that one is opened over the slow path too; whether that
/// costs an election is reported apart, since it has a cause.
///
/// What the timing allows (`TesseraNodeLoop defaultTiming`): a heartbeat goes out every 100 ms and
/// waits for no answer, so that under 300 ms each way six are always on their way, of 41 after which
/// a leader that no majority answers steps down. A vote takes a round, 600 ms, of the 2 to 4 s after
/// which a voter that hears nobody asks for votes. `TESSERA_DELAYS` names other delays, in
/// milliseconds: `1,20,100,300` are the case's.
#[test]
fn a_longer_way_costs_time_and_no_election() {
    let named = std::env::var("TESSERA_DELAYS").unwrap_or_else(|_| "20,100".to_string());
    let delays: Vec<u64> = named
        .split(',')
        .map(|delay| delay.trim().parse().expect("TESSERA_DELAYS: milliseconds"))
        .collect();
    with_group("delayed", |mut group| {
        group.call();
        let mut rates = vec![(0, commits_during(&mut group, Duration::from_secs(5)))];
        // The numbers of the commits between which each delay held, and of the one after a cut.
        let mut windows = Vec::new();
        for delay in &delays {
            let relays = group.peers.iter().flatten().chain(&group.clients);
            for relay in relays.chain(&group.authority) {
                relay.slow(Duration::from_millis(*delay), 0);
            }
            let leader = group.commits(2);
            let from = made(&group);
            let rate = commits_during(&mut group, Duration::from_secs(10));
            rates.push((*delay, rate));
            let to = made(&group);
            let peer = (leader + 1) % 3;
            let opened = group.peers[leader][peer].links().len();
            group.peers[leader][peer].cut();
            let began = Instant::now();
            within(SOON, "another channel over the slow path", || {
                let links = group.peers[leader][peer].links().split_off(opened);
                links.iter().any(|link| link.stands()).then_some(())
            });
            println!(
                "{delay} ms each way: another channel after {:?}",
                began.elapsed()
            );
            group.commits(3);
            windows.push((*delay, from, to, made(&group)));
        }
        group.finish();
        for (delay, rate) in rates {
            println!("{delay} ms each way: {rate:.1} commits a second");
        }
        let terms = terms_of_commits(&group);
        for (delay, from, to, after) in windows {
            let elections = terms[to - 1] - terms[from - 1];
            let cut = terms[after - 1] - terms[to - 1];
            println!("{delay} ms each way: {elections} elections, and {cut} after a cut");
            assert_eq!(
                elections, 0,
                "{delay} ms each way: elections without a cause"
            );
        }
    });
}

impl Group {
    /// [`Group::start`] of nodes that are told `how`; [`Group::again`] starts one of them again.
    fn start_as(deployed: &Arc<Deployed>, dir: &Path, how: Start) -> Group {
        deployed.equip(dir);
        let ports = free_ports(8);
        let relays =
            |to: &[u16]| -> Vec<Relay> { to.iter().map(|port| Relay::to(*port)).collect() };
        let (lines, received) = std::sync::mpsc::channel();
        let mut group = Group {
            deployed: Arc::clone(deployed),
            address: None,
            dir: dir.to_path_buf(),
            peers: (0..3).map(|_| relays(&ports[..3])).collect(),
            clients: relays(&ports[3..6]),
            authority: relays(&[ports[6]; 4]),
            signal: ports[7],
            ports,
            processes: Processes(Vec::new()),
            lines,
            received,
            seen: Vec::new(),
        };
        let its = Place::Port(group.ports[6]);
        let authority = start_authority_at(deployed, dir, its, &group.lines);
        for id in 1..=3 {
            let child = group.again(id, how);
            group.processes.0.push(Some(child));
        }
        group.processes.0.push(Some(authority));
        let processes = &mut group.processes.0;
        wait_until_ready(&group.received, &mut group.seen, processes, &GROUP, dir);
        group
    }

    fn again(&self, id: usize, how: Start) -> std::process::Child {
        let ports = |own: usize, relays: &[Relay]| -> Vec<u16> {
            let mut ports: Vec<u16> = relays.iter().map(|relay| relay.port).collect();
            ports[id - 1] = self.ports[own];
            ports
        };
        let (peers, clients) = (
            ports(id - 1, &self.peers[id - 1]),
            ports(id + 2, &self.clients),
        );
        let places = Places::direct((&peers, &clients, self.authority[id].port));
        start_node_at(&self.deployed, &self.dir, id, &places, how, &self.lines)
    }

    /// The last line in which the caller said which nodes hold the log, as it does after every
    /// fifth commit: whether `id` is one of them.
    fn holds(&self, id: usize) -> bool {
        let said = self
            .seen
            .iter()
            .rev()
            .find(|line| line.contains(", held by"));
        let holders = said
            .and_then(|line| line.split_once(", held by"))
            .map(|(_, them)| them);
        holders.is_some_and(|them| them.split(' ').any(|word| word == id.to_string()))
    }
}

/// M2-12, over a path that carries a checkpoint sooner than the next heartbeat goes out: what a
/// voter needs to catch up is a checkpoint, since the group dropped the log that it lacks (§2.1,
/// §5.1).
#[test]
fn a_voter_that_returns_behind_a_checkpoint_catches_up() {
    a_voter_returns("returned", 5_000_000, Duration::from_secs(20));
}

/// M2-12 as it is meant: `TESSERA_RATE` bytes a second, 8,000 unless it is set, on which the
/// checkpoint, some 60 KB, takes longer than the 4 s of the longest election timeout, and the
/// entries since longer than many heartbeats.
///
/// The voter hears nobody for longer than its timeout, and asks whether it would be elected; the
/// others hear their leader and leave that unread, and its term does not rise (the vote before the
/// vote). The leader sends the checkpoint once, and after it each entry once (TM7's slice 7p).
/// Before, it caught up late or never, and the group changed its leader meanwhile (ADR-T01, the
/// note on the second part of slice 7l).
#[test]
fn a_checkpoint_slower_than_an_election_arrives_and_the_leader_stays() {
    let rate = std::env::var("TESSERA_RATE").map_or(8_000, |rate| rate.parse().unwrap());
    a_voter_returns("throttled", rate, Duration::from_secs(40));
}

/// A follower is away while the group commits, cuts a checkpoint some `cut` after its first commit, and
/// drops the log that the follower lacks; then it returns over paths of `rate` bytes a second. It must
/// catch up with one checkpoint, or one more for each that the group cuts meanwhile, and whoever leads
/// when it returns must stay; who led before is no matter. Each step waits for what the next one needs
/// and not for a time, and the paths are slow once a channel is open ([`Relay::slow_once_open`]): at
/// 8,000 bytes a second its opening alone took 8 of its 10 seconds, so that on a busy machine none was
/// ever done in time. Reported: the rate, the checkpoint's size and how often it was sent, the time to
/// catch up, commits a second and elections. The nodes' inclusion lag bound is scaled to twice `cut`,
/// their ticks to 6.4 s, and `T_retire` is 60 s (Appendix A).
fn a_voter_returns(name: &str, rate: u64, cut: Duration) {
    let Some((corpus, tessera)) = roots() else {
        return;
    };
    let deployed = Deployed::shared_with(&tessera, &corpus, &RELAYED);
    let intervals = format!("#(6400000 60000000 {})", (cut * 2).as_micros());
    with_fresh_ports_on_a_taken_port(name, |dir| {
        let how = Start {
            scaled: Some(&intervals),
            ..Start::default()
        };
        let mut group = Group::start_as(&deployed, dir, how);
        let clients: Vec<u16> = group.clients.iter().map(|relay| relay.port).collect();
        let (authority, signal) = (group.authority[CALLER].port, group.signal);
        let eval = format!(
            "TesseraNodeCaller slowPathCaseWithPorts: {} authorityPort: {authority} \
             signalPort: {signal} root: #TesseraStock classes: #(#TesseraStock) \
             scaled: {intervals}",
            literal(&clients),
        );
        let connect = [&clients[..], &[authority, signal]].concat();
        let caller = start_caller(&deployed, dir, &connect, &eval, &group.lines);
        group.processes.0.push(Some(caller));
        let alone = (group.commits(3) + 1) % 3;
        let first = Instant::now();
        kill_node(&mut group.processes, alone + 1);
        // What the voter that is away holds, and where the logs of the others begin.
        let record = |node: usize, name: &str| {
            let data = directories(dir, &format!("node-{}", node + 1)).0;
            voters_record(&data, name).and_then(|fields| *fields.first()?)
        };
        let held = record(alone, "eligible").expect("the log of the voter that is away");
        let lacks = |node: usize| record(node, "base").is_some_and(|base| base > held);
        while !(0..3).all(|node| node == alone || lacks(node)) {
            assert!(
                first.elapsed() < cut * 10,
                "the logs were not cut beyond entry {held}: {:?}\n{}",
                (0..3).map(|node| record(node, "base")).collect::<Vec<_>>(),
                errors(dir)
            );
            group.commits(5);
        }
        for relay in around(&group, alone).1 {
            relay.slow_once_open(rate);
        }
        // The records of the messages that each of the others sends it, of which a checkpoint takes
        // several.
        let sent: [Arc<Mutex<Vec<usize>>>; 3] = Default::default();
        for other in (0..3).filter(|other| *other != alone) {
            let its = Arc::clone(&sent[other]);
            group.peers[other][alone].rule(move |seen, _| {
                if seen.stage == Stage::Messages && seen.way == Way::Up {
                    its.lock().unwrap().push(seen.length);
                }
                Act::Pass
            });
        }
        // The one that must stay leads now. The two others may have elected it while the voter was
        // away: a machine that stands still for some seconds is enough for that.
        let leader = group.commits(1);
        let from = made(&group);
        let began = Instant::now();
        group.processes.0[alone] = Some(group.again(alone + 1, how));
        let processes = &mut group.processes.0;
        wait_until_ready(
            &group.received,
            &mut group.seen,
            processes,
            &[alone + 1],
            dir,
        );
        while !group.holds(alone + 1) && began.elapsed() < cut * 8 {
            group.commits(1);
        }
        let (caught, took) = (group.holds(alone + 1), began.elapsed());
        let to = made(&group);
        for relay in around(&group, alone).1 {
            relay.slow(Duration::ZERO, 0);
        }
        let sent = sent.map(|its| its.lock().unwrap().clone());
        group.finish();
        let terms = terms_of_commits(&group);
        println!("the terms of the commits meanwhile: {:?}", {
            let mut seen = terms[from - 1..to].to_vec();
            seen.dedup();
            seen
        });
        assert!(caught, "the replica did not catch up in {took:?}: {sent:?}");
        assert_eq!(
            terms[from - 1],
            terms[to - 1],
            "node {} led as the voter came back and did not stay; sent to the voter, by node: {sent:?}",
            leader + 1
        );
        let sent = &sent[leader];
        // Heartbeats come before it, and no entries: the voter lacks what they would follow.
        let starts = sent.iter().position(|length| *length == FULL);
        let Some(starts) = starts else {
            let channels = group.peers[leader][alone].links().len();
            panic!("no checkpoint in {took:?}, over {channels} connections; sent: {sent:?}");
        };
        let of_it = &sent[starts..];
        let ends = of_it.iter().position(|length| *length < FULL);
        let checkpoint = &of_it[..=ends.expect("the end of the checkpoint")];
        let copies = sent
            .windows(checkpoint.len())
            .filter(|run| *run == checkpoint)
            .count();
        println!(
            "{rate} bytes a second: a checkpoint of {} bytes, sent {copies} times, of {} bytes in \
             all; caught up: {caught}, {took:?} after its start; {:.1} commits a second",
            checkpoint.iter().sum::<usize>(),
            sent.iter().sum::<usize>(),
            (to - from) as f64 / took.as_secs_f64()
        );
        // One more where the first did not reach it: the leader sent it on a channel of before.
        assert!(copies <= 2, "the checkpoint went {copies} times");
        // Every checkpoint that was sent, this one or a later one: each has records that are full.
        let is_full = |at: usize| sent[at] == FULL;
        let checkpoints = (0..sent.len())
            .filter(|at| is_full(*at) && (*at == 0 || !is_full(at - 1)))
            .count();
        let cut_meanwhile = (took.as_secs_f64() / cut.as_secs_f64()).ceil() as usize;
        assert!(
            checkpoints <= 2 + cut_meanwhile,
            "{checkpoints} checkpoints went in {took:?}"
        );
        // Its processes first: a node that still writes would leave a part of the directory there.
        drop(group);
        case_ends(&deployed, dir);
    });
}

/// The length of a record of the carrier that holds as much as one can.
const FULL: usize = 16_406;
