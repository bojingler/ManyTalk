//! The cases of TESSERA's machine-trust gate (§7.10) that need real processes and that no other
//! binary has (TM7's slice 7z): a group of three nodes with its identity authority and a caller, as
//! in `tessera_nodes.rs`, whose machines all enroll in band, and what a party without a credential, a
//! crowd of callers, a backup, or an issuer that comes and goes does to it.
//!
//! - [`the_search_for_keys_finds_a_planted_one`]: every case across processes ends with a search for
//!   the private keys and secrets of its machines in all that it wrote ([`case_ends`]); here the
//!   search is searched.
//! - [`a_machine_from_a_backup_enrolls_nowhere`]: a copy of a node's data directory is no node.
//! - [`silent_connections_at_both_doors_stop_nothing`]: pending connections beyond the bound at a
//!   voter's two ports, and what they cost the group.
//! - [`a_voter_returns_while_callers_fill_its_pool`]: the pools are separate.
//! - [`a_caller_that_does_not_read_delays_nobody`]: it asks for more than it takes.
//! - [`three_rotation_periods_without_an_operator`]: the issuer away for a part of each, one machine
//!   out of its reach until the floor has passed it. `TESSERA_LONG=1` runs it at the period of a gate
//!   run, 60 s (Appendix A); without, the period is a test's.
//!
//! The caller commits without a pause (`TesseraNodeCaller relayCaseWithPorts:…`), each request tried
//! again under its key until it is answered, and reads after every fifth; at the end the count read
//! is that of the commits, the logs of the nodes agree, and the checker written apart from the
//! implementation accepts the history (T27). A relay stands between every two processes, for what it
//! sees of their connections from outside ([`tessera_harness::relay`]).
//! Standard library and the workspace's own crates only (ADR-007).

mod common;
mod tessera_harness;

/// The checker of TESSERA's gate histories, shared with `mt-conformance`'s `tessera_oracle.rs`.
#[path = "../../mt-conformance/tests/tessera_support/mod.rs"]
mod tessera_support;

use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, ExitStatus};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};

use mt_trust::carrier::Initiator;
use tessera_harness::keys::{self, FORMS, Looked, Search, written};
use tessera_harness::relay::{Link, Relay};
use tessera_harness::*;

/// The machines of the cases, which all enroll in band: the group's, the caller's, the operator's,
/// and one that speaks for [`CROWD`] callers.
const MACHINES: [(&str, &str); 6] = [
    ("node-1", REPLICA),
    ("node-2", REPLICA),
    ("node-3", REPLICA),
    ("caller", CALLERS),
    (
        "operator",
        "{ TesseraTrustRecords caller: 'operator' utf8Encoded }",
    ),
    (
        "crowd",
        "((1 to: 8) collect: [ :i | TesseraTrustRecords caller: ('crowd-' , i printString) \
         utf8Encoded ]) asArray",
    ),
];

/// How many callers the machine `crowd` speaks for.
const CROWD: &str = "8";

/// The tags of the lines of the caller, of the crowd and of the machine from a backup.
const CALLER: usize = 0;
const CROWDED: usize = 6;
const BACKUP: usize = 7;

/// How long a process may take to say something, for a case's sake: a group's first commit came after
/// more than a minute where five groups shared a processor.
const SOON: Duration = Duration::from_secs(180);

/// How long the end of a channel may take on which the other side reads nothing. The stall time counts
/// from when the leader can send no more, so it has to answer first until the system's buffers are
/// full, some megabytes; how soon depends on the build and on what runs beside it. The end was seen 16
/// to 26 s after the questions in a release build alone, 39 s after them in a debug build beside
/// the two other binaries of this harness, not within 60 s in a full check, and not within 300 s with five
/// such groups to a processor.
const FILLED: Duration = Duration::from_secs(900);

/// The opening deadline (Appendix A), and the bound on pending connections.
const OPENING: Duration = Duration::from_secs(10);
const PENDING: usize = 64;

/// How a case's authority and nodes start.
#[derive(Clone, Copy)]
struct How {
    /// The credentials' rotation period in seconds; below a gate run's 60 only for a test, and said.
    period: u64,
    /// The channels that callers may have at a node, or the profile's.
    caller_channels: Option<u32>,
    /// The node, from 0, that alone finds the authority behind its relay, the others at its own port,
    /// where a connection that nobody takes is told from one that ends; all of them without.
    routed: Option<usize>,
    /// The files and connections that a node may have open, or as many as the tests themselves.
    files: Option<u32>,
    /// A backup every so many seconds, and how many are kept; none without.
    backups: Option<(u32, u32)>,
}

impl Default for How {
    /// The profile's.
    fn default() -> How {
        How {
            period: 2_592_000,
            caller_channels: None,
            routed: None,
            files: None,
            backups: None,
        }
    }
}

/// A group of three nodes with their authority and a caller, a relay between every two of them.
struct Group {
    deployed: Arc<Deployed>,
    dir: PathBuf,
    how: How,
    /// By who connects and who listens, from 0; a node has one to itself, which nobody uses.
    peers: Vec<Vec<Relay>>,
    /// The caller's, by node.
    clients: Vec<Relay>,
    /// By who asks: the caller, then the nodes.
    authority: Vec<Relay>,
    /// The nodes' own ports, for peers and then for callers, the authority's and the signal's.
    ports: Vec<u16>,
    /// The nodes in slots 0 to 2, the authority, the caller.
    processes: Processes,
    lines: Sender<(usize, String)>,
    run: Timed,
}

impl Group {
    /// Starts the processes under `dir` and waits until every one is ready.
    fn start(deployed: &Arc<Deployed>, dir: &Path, how: How) -> Group {
        deployed.equip(dir);
        let ports = free_ports(8);
        let relay_to = |port: &u16| Relay::to(*port);
        let (lines, received) = std::sync::mpsc::channel();
        let mut group = Group {
            deployed: Arc::clone(deployed),
            dir: dir.to_path_buf(),
            how,
            peers: (0..3)
                .map(|_| ports[..3].iter().map(relay_to).collect())
                .collect(),
            clients: ports[3..6].iter().map(relay_to).collect(),
            authority: (0..4).map(|_| relay_to(&ports[6])).collect(),
            ports,
            processes: Processes(Vec::new()),
            lines,
            run: Timed {
                received,
                lines: Vec::new(),
            },
        };
        for id in 1..=3 {
            let child = group.node(id);
            group.processes.0.push(Some(child));
        }
        let child = group.issuer();
        group.processes.0.push(Some(child));
        group.run.ready(&mut group.processes.0, &GROUP, dir);
        group
    }

    /// Where node `id` finds the others, behind its relays, and listens itself.
    fn places(&self, id: usize) -> Places {
        let mut peers: Vec<u16> = self.peers[id - 1].iter().map(|relay| relay.port).collect();
        peers[id - 1] = self.ports[id - 1];
        let mut clients: Vec<u16> = self.clients.iter().map(|relay| relay.port).collect();
        clients[id - 1] = self.ports[id + 2];
        let authority = if self.how.routed.is_none_or(|routed| routed + 1 == id) {
            self.authority[id].port
        } else {
            self.ports[6]
        };
        Places::direct((&peers, &clients, authority))
    }

    fn told(&self) -> Start<'static> {
        Start {
            caller_channels: self.how.caller_channels,
            files: self.how.files,
            backups: self.how.backups,
            events: true,
            ..Start::default()
        }
    }

    /// Node `id`'s process.
    fn node(&self, id: usize) -> Child {
        let (deployed, dir) = (&self.deployed, &self.dir);
        start_node_at(
            deployed,
            dir,
            id,
            &self.places(id),
            self.told(),
            &self.lines,
        )
    }

    /// The identity authority's process, which obeys the operator and lists as many revocations as
    /// the profile has.
    fn issuer(&self) -> Child {
        let eval = format!(
            "TesseraAuthorityMain runAuthority: {} obeying: #('operator') period: {} \
             bound: TesseraProfile revocationsBound testing: {}",
            self.ports[6],
            self.how.period,
            self.how.period < 60,
        );
        let who = ("authority", AUTHORITY);
        start(&self.deployed, &self.dir, who, &[], &eval, &self.lines)
    }

    /// Starts the process in `slot` again and waits until it is ready: when it was.
    fn again(&mut self, slot: usize) -> Instant {
        let child = if slot == 3 {
            self.issuer()
        } else {
            self.node(slot + 1)
        };
        self.processes.0[slot] = Some(child);
        let slots = &mut self.processes.0[slot..=slot];
        self.run.ready(slots, &[slot + 1], &self.dir)
    }

    fn kill(&mut self, slot: usize) -> Instant {
        kill_slot(&mut self.processes, slot);
        Instant::now()
    }

    /// Starts the caller, which commits until [`Group::finish`], and waits for its first commits:
    /// the node that made the last of them, from 0.
    fn call(&mut self) -> usize {
        let clients: Vec<u16> = self.clients.iter().map(|relay| relay.port).collect();
        let (authority, signal) = (self.authority[CALLER].port, self.ports[7]);
        let eval = format!(
            "TesseraNodeCaller relayCaseWithPorts: {} authorityPort: {authority} \
             signalPort: {signal} root: #TesseraStock classes: #(#TesseraStock)",
            literal(&clients)
        );
        let connect = [&clients[..], &[authority, signal]].concat();
        let child = start_caller(&self.deployed, &self.dir, &connect, &eval, &self.lines);
        self.processes.0.push(Some(child));
        self.commits(5)
    }

    /// When the first line came that `wanted` accepts, within `limit`, and the line; otherwise the
    /// case fails, as it does where the caller ends.
    fn wait(
        &mut self,
        limit: Duration,
        what: &str,
        wanted: impl Fn(usize, &str) -> bool,
    ) -> (Instant, String) {
        let ended = |tag: usize, line: &str| tag == CALLER && line.starts_with('\'');
        let found = self
            .run
            .wait_for(limit, |tag, line| wanted(tag, line) || ended(tag, line));
        if let (Some((at, tag)), Some((.., line))) = (found, self.run.lines.last())
            && wanted(tag, line)
        {
            return (at, line.clone());
        }
        self.fail(&format!("{what}: not within {limit:?}"))
    }

    fn fail(&self, what: &str) -> ! {
        panic!("{what}\n{}\n{}", self.run.tail(), errors(&self.dir))
    }

    /// What the processes said of the floor and of their channel to the authority since `from`, each
    /// with its time after it, a line of the same words once for each process.
    fn trust_told(&self, from: Instant) -> String {
        let words = [
            " trust ",
            " authority",
            "epoch",
            "floor",
            "renew",
            "enroll",
            "lease",
        ];
        let mut told = String::new();
        let mut last: Vec<(usize, &str)> = Vec::new();
        for (at, tag, line) in &self.run.lines {
            let text = line
                .split_once(" ms: ")
                .map_or(line.as_str(), |(_, text)| text);
            if *tag == CALLER || *at < from || !words.iter().any(|word| line.contains(word)) {
                continue;
            }
            if last.contains(&(*tag, text)) {
                continue;
            }
            last.retain(|(whose, _)| whose != tag);
            last.push((*tag, text));
            told.push_str(&format!(
                "  +{:.3} s {tag}: {text}\n",
                (*at - from).as_secs_f64()
            ));
        }
        told
    }

    /// Lets the group run for `time`, its lines read.
    fn pass(&mut self, time: Duration) {
        self.run.drain(time);
    }

    /// Waits for `count` commits from now on: the node that made the last one, from 0.
    fn commits(&mut self, count: usize) -> usize {
        self.pass(Duration::from_millis(1));
        let mut node = 0;
        for _ in 0..count {
            let (_, line) = self.wait(SOON, "the group's commits", |tag, line| {
                tag == CALLER && line.starts_with("commit ")
            });
            node = node_after(&line, &line[..=line.trim_end().rfind(' ').expect("a node")]) - 1;
        }
        node
    }

    /// The longest time without a commit from `from` until now, and how many there were.
    fn pause(&self, from: Instant) -> (Duration, usize) {
        let to = Instant::now();
        let commits = self.run.caller("commit ", from, to);
        (longest_gap(from, &commits, to), commits.len())
    }

    /// Why the group stood still from `from` until now, or `None`: `bare` without a commit, and more where
    /// it elected a leader ([`standstill`]). Elections count where the machine was short of processors
    /// before, a commit in half a second or more (`without`): a voter that gets none for two seconds loses
    /// the lead, whatever else goes on. Where the machine has time, an election is no excuse.
    fn stood_still(&self, from: Instant, without: Duration, bare: Duration) -> Option<String> {
        let to = Instant::now();
        let commits = self.run.caller("commit ", from, to);
        let elections = match without < Duration::from_millis(500) {
            true => Vec::new(),
            false => self.run.elections(),
        };
        standstill((from, to), &commits, &elections, bare)
    }

    /// What the operator's machine reads of `machine`'s state at the authority. It is a look and
    /// changes nothing.
    fn state_of(&self, machine: &str) -> String {
        let port = self.ports[6];
        let eval = format!("(TesseraAdministrator at: {port}) stateOf: '{machine}'");
        ask_authority(&self.deployed, &self.dir, "operator", port, &eval)
    }

    /// The epochs of the floor and of what the issuer issues now.
    fn epochs(&self) -> (u64, u64) {
        let state = self.state_of("node-1");
        let number = |after: &str| {
            let rest = state.split(after).nth(1).unwrap_or_default();
            let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
            digits
                .parse()
                .unwrap_or_else(|_| self.fail(&format!("no number after {after:?}: {state}")))
        };
        (number(" at epoch "), number("issuing at epoch "))
    }

    /// The two nodes that are not `node`, from 0.
    fn others(node: usize) -> (usize, usize) {
        ((node + 1) % 3, (node + 2) % 3)
    }

    /// The lines that came since `from` from the process tagged `tag`.
    fn said(&self, tag: usize, from: Instant) -> Vec<&str> {
        self.run
            .lines
            .iter()
            .filter(|(at, whose, _)| *whose == tag && *at >= from)
            .map(|(.., line)| line.as_str())
            .collect()
    }

    /// Ends the run: the caller's last words, the logs and the history judged. How many commits
    /// were made.
    fn finish(&mut self) -> usize {
        let signal = TcpListener::bind(("127.0.0.1", self.ports[7])).expect("the signal's port");
        let last = |tag: usize, line: &str| tag == CALLER && line.starts_with('\'');
        let (_, said) = self.wait(SOON, "the caller's end", last);
        drop(signal);
        let said = said.trim().trim_matches('\'').to_string();
        let words: Vec<&str> = said
            .split([' ', ','])
            .filter(|word| !word.is_empty())
            .collect();
        if !said.starts_with("the relay: ") || words[2] != words[5] {
            self.fail(&said);
        }
        println!("{said}");
        let lines = self.run.lines.iter();
        let seen: Vec<String> = lines
            .map(|(_, tag, line)| format!("{tag}: {line}"))
            .collect();
        let (name, history) = caller_history(&seen).expect("the caller's history");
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

/// The deployment that the cases share.
fn shared(tessera: &Path, corpus: &Path) -> Arc<Deployed> {
    Deployed::shared_as(|name| Deployed::enrolling(tessera, corpus, name, 3, &MACHINES))
}

/// Runs `case` over a group on loopback in a directory of its own.
fn with_group(name: &str, how: How, case: impl Fn(&mut Group)) {
    let Some((corpus, tessera)) = roots() else {
        return;
    };
    let deployed = shared(&tessera, &corpus);
    with_fresh_ports_on_a_taken_port(name, |dir| {
        let mut group = Group::start(&deployed, dir, how);
        case(&mut group);
        drop(group);
        case_ends(&deployed, dir);
    });
}

/// §7.10, 'Keys are not state' (§6.5.3, 'Keys are not home state'): the search that ends every case
/// finds a key that stands where none may. Every private key and secret of a deployment, and one that
/// is made and destroyed while the case runs, is planted in turn, whole and by halves, in each form in
/// which it could have been written down, at each place that base64 tells apart. What a root's private
/// key ends with is its public key, which every machine holds, and is not looked for.
#[test]
fn the_search_for_keys_finds_a_planted_one() {
    let Some((corpus, tessera)) = roots() else {
        return;
    };
    let deployed = shared(&tessera, &corpus);
    let dir = scratch("planted");
    deployed.equip(&dir);
    let (data, its) = directories(&dir, "node-1");
    let pair = directories(&dir, "authority").1.join("authority");
    let mut file = std::fs::read(pair).expect("the authority's key pair");
    // No key of anybody's, in the form of one.
    for (at, byte) in file[12..76].iter_mut().enumerate() {
        *byte = byte.wrapping_mul(5).wrapping_add(at as u8 ^ 0x5a);
    }
    std::fs::write(its.join("gone"), &file).expect("a key");
    keys::looked_again(&dir);
    std::fs::remove_file(its.join("gone")).expect("it is destroyed");

    let found = keys::all_keys(&deployed, &dir);
    let names: Vec<&str> = found.iter().map(|(name, _)| name.as_str()).collect();
    for wanted in [
        "node-1-keys/gone",
        "node-1-secrets/node-1.p1",
        "authority-keys/authority",
    ] {
        assert!(names.contains(&wanted), "{wanted} is looked for: {names:?}");
    }
    let root = found.iter().find(|(name, _)| name.starts_with("root-"));
    assert_eq!(root.expect("the root's key").1.len(), 48, "{names:?}");
    println!("looked for: {names:?}");

    let search = Search::of(&found);
    let finds = |under: &Path| {
        let mut looked = Looked::default();
        search.look_in(under, under, &mut looked);
        looked.finds
    };
    assert_eq!(finds(&dir), Vec::<String>::new());
    let mut planted = 0;
    for (name, key) in &found {
        let half = key.len() / 2;
        for part in [&key[..], &key[..half], &key[half..]] {
            for form in FORMS {
                for before in 0..3 {
                    let text = match form {
                        // Three alignments: bytes before the key, in what is encoded.
                        "base64" => written(&[&b"ab"[..before], part, b"c"].concat(), form),
                        _ => [&b"= "[..before.min(2)], &written(part, form), b";"].concat(),
                    };
                    let text = if form == "hexadecimal" && before == 1 {
                        text.to_ascii_uppercase()
                    } else {
                        text
                    };
                    let at = search.look_at(&text);
                    assert!(
                        at.iter().any(|(_, whose, its)| *its == form
                            && found
                                .iter()
                                .any(|(other, same)| other == whose && same == key)),
                        "{name}, {} bytes as {form} behind {before}: {at:?}",
                        part.len()
                    );
                    planted += 1;
                }
            }
        }
    }
    println!("planted and found: {planted}");

    // In a file of each kind that a case leaves, and at a case's end.
    let (name, key) = found.first().expect("a key");
    std::fs::create_dir_all(data.join("group/deep")).expect("a directory");
    for place in ["node-1-data/group/deep/planted", "node-1.err", "node-1.out"] {
        std::fs::write(
            dir.join(place),
            written(&key[..key.len() / 2], "hexadecimal"),
        )
        .expect("a file");
        let finds = finds(&dir);
        assert!(
            !finds.is_empty()
                && finds
                    .iter()
                    .all(|find| find.replace('\\', "/").contains(place)),
            "{name} in {place}: {finds:?}"
        );
        std::fs::remove_file(dir.join(place)).expect("it goes");
    }
    std::fs::write(data.join("planted"), &key[key.len() / 2..]).expect("a file");
    keys::watch(&dir);
    println!("a case ends that left half a key in its data, and must fail:");
    let ended = std::panic::catch_unwind(|| case_ends(&deployed, &dir));
    assert!(ended.is_err(), "a case with a key in its data ends well");
    std::fs::remove_file(data.join("planted")).expect("it goes");
    keys::watch(&dir);
    case_ends(&deployed, &dir);
}

/// The harness's own: a copy of a directory in which a file is replaced all the time, as a running
/// machine does it, by a temporary one that takes its name. Every copy holds the file, whole.
#[test]
fn a_directory_in_use_is_copied_whole() {
    let dir = scratch("in-use");
    let (from, to) = (dir.join("from"), dir.join("to"));
    std::fs::create_dir(&from).expect("a directory");
    std::fs::write(from.join("kept"), [0; 4096]).expect("a file");
    let over = Arc::new(AtomicBool::new(false));
    let writer = std::thread::spawn({
        let (from, over) = (from.clone(), Arc::clone(&over));
        move || {
            let mut count = 0u64;
            while !over.load(SeqCst) {
                count += 1;
                let new = from.join(format!(".kept+new-{count}"));
                std::fs::write(&new, [count as u8; 4096]).expect("a temporary file");
                // Windows replaces no file that a copy has open, nor removes one: the next does it.
                if std::fs::rename(&new, from.join("kept")).is_err() {
                    let _ = std::fs::remove_file(&new);
                }
            }
        }
    });
    // Until some copies met a file that had gone, which without a pause between two writes is soon.
    let began = Instant::now();
    let (mut copies, mut anew) = (0, 0);
    while anew < 5 {
        assert!(began.elapsed() < SOON, "{anew} of {copies} copies met it");
        copies += 1;
        anew += copy_of_running(&from, &to);
        let kept = std::fs::read(to.join("kept")).expect("the file is in the copy");
        assert!(kept.len() == 4096 && kept.iter().all(|byte| *byte == kept[0]));
        std::fs::remove_dir_all(&to).expect("the copy goes");
    }
    println!("{copies} copies, made anew {anew} times");
    over.store(true, SeqCst);
    writer.join().expect("the writer ends");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Waits for the end of `child`, the group's lines read meanwhile.
fn end_of(group: &mut Group, child: &mut Child, what: &str) -> ExitStatus {
    let began = Instant::now();
    loop {
        if let Some(status) = child.try_wait().expect("a process") {
            return status;
        }
        if began.elapsed() > SOON {
            let _ = child.kill();
            let _ = child.wait();
            group.fail(&format!("{what} runs on"));
        }
        group.pass(Duration::from_millis(50));
    }
}

/// How many of the connections through `relay` from the `from`th on got an answer to an opening
/// message, a channel's or an enrollment's.
fn answered(relay: &Relay, from: usize) -> usize {
    relay.links()[from..]
        .iter()
        .filter(|link| link.opened())
        .count()
}

/// §6.5.3, 'Keys are not home state' (§7.10): a machine made from a backup of another's data
/// directory, which holds no private key and no secret, does not become that machine. It opens no
/// channel, enrolls nowhere and does not start, beside the machine or in its place, and says why; the
/// group commits meanwhile, and what the issuer's record says of the machine stays as it was. Nothing
/// but the keys is missing: the same copy starts once they are there.
#[test]
fn a_machine_from_a_backup_enrolls_nowhere() {
    with_group("backup", How::default(), |group| {
        group.call();
        let dir = group.dir.clone();
        let of = |machine: &str| {
            let (data, keys) = directories(&dir, machine);
            (data, keys, secrets(&dir, machine))
        };
        let before = group.state_of("node-2");
        assert!(before.contains(", enabled, credentials 1;"), "{before}");
        let (copy, no_keys, no_secrets) = of("backup");
        copy_of_running(&of("node-2").0, &copy);
        private_directory(&no_keys);
        private_directory(&no_secrets);
        // Where the authority is in reach it asks for a renewal first and cannot sign the opening,
        // which ends alone; then, as where it is not, it goes on to what its store says and lacks.
        let keyless = "this process does not hold the key of the machine's credential";

        // Beside the machine, at ports of its own.
        for reached in [true, false] {
            let since = Instant::now();
            let ports = free_ports(2);
            let peers: Vec<Relay> = (0..3).map(|at| Relay::to(group.ports[at])).collect();
            let issuer = Relay::to(group.ports[6]);
            issuer.refuse(!reached);
            let mut its: Vec<u16> = peers.iter().map(|relay| relay.port).collect();
            its[1] = ports[0];
            let mut clients = group.ports[3..6].to_vec();
            clients[1] = ports[1];
            let places = Places::direct((&its, &clients, issuer.port));
            let who = ("backup", BACKUP);
            let how = group.told();
            let mut child =
                start_node_as(&group.deployed, &dir, who, 2, &places, how, &group.lines);
            let status = end_of(group, &mut child, "a node from a backup");
            println!(
                "beside node 2, the authority {}: {status} after {:?}, with {} connections to the \
                 authority and {} to peers",
                if reached { "in reach" } else { "out of reach" },
                since.elapsed(),
                issuer.links().len(),
                peers.iter().map(|relay| relay.links().len()).sum::<usize>()
            );
            let said = std::fs::read_to_string(dir.join("backup.err")).expect("its errors");
            assert!(
                !status.success() && said.contains(keyless),
                "{status}: {said}"
            );
            assert_eq!(answered(&issuer, 0), 0, "nothing for it at the authority");
            assert!(peers.iter().all(|relay| answered(relay, 0) == 0));
            let lines = group.said(BACKUP, since);
            assert!(
                !lines.iter().any(|line| line.contains("ready")),
                "{lines:?}"
            );
        }
        group.commits(10);
        assert_eq!(group.state_of("node-2"), before, "its record is as it was");

        // In its place.
        group.kill(1);
        let (data, keys, its_secrets) = of("node-2");
        let kept = of("kept");
        for (from, to) in [(&data, &kept.0), (&keys, &kept.1), (&its_secrets, &kept.2)] {
            std::fs::rename(from, to).expect("node 2's directories are put away");
        }
        copy_directory(&copy, &data);
        private_directory(&keys);
        private_directory(&its_secrets);
        let since = Instant::now();
        let paths = |group: &Group| -> Vec<usize> {
            let its = group.peers[1].iter().chain([&group.authority[2]]);
            its.map(|relay| relay.links().len()).collect()
        };
        let links = paths(group);
        let mut child = group.node(2);
        let status = end_of(group, &mut child, "a backup in the place of node 2");
        println!(
            "in the place of node 2: {status} after {:?}",
            since.elapsed()
        );
        let said = std::fs::read_to_string(dir.join("node-2.err")).expect("its errors");
        assert!(
            !status.success() && said.contains(keyless),
            "{status}: {said}"
        );
        let relays = group.peers[1].iter().chain([&group.authority[2]]);
        for (relay, from) in relays.zip(&links) {
            assert_eq!(answered(relay, *from), 0, "nothing for it anywhere");
        }
        assert!(
            !group
                .said(2, since)
                .iter()
                .any(|line| line.contains("ready"))
        );
        group.commits(10);
        assert_eq!(group.state_of("node-2"), before, "its record is as it was");
        assert!(
            !group
                .run
                .lines
                .iter()
                .any(|(_, tag, line)| *tag == AUTHORITY && line.contains("node-2")),
            "nobody asked for a credential of node 2: {}",
            group.run.tail()
        );

        // Node 2 itself again, and the end of the run.
        for (from, to) in [(&data, &kept.0), (&keys, &kept.1), (&its_secrets, &kept.2)] {
            std::fs::remove_dir_all(from).expect("the copy goes");
            std::fs::rename(to, from).expect("node 2's directories are back");
        }
        group.again(1);
        let (pause, commits) = group.pause(since);
        println!("{commits} commits meanwhile, the longest time between two {pause:?}");
        group.finish();

        // The same copy with the keys: a node, which nobody hears any more.
        group.processes = Processes(Vec::new());
        std::fs::remove_dir_all(&data).expect("node 2's data goes");
        copy_directory(&copy, &data);
        let child = group.node(2);
        group.processes.0.push(Some(child));
        group.run.ready(&mut group.processes.0, &[2], &dir);
        println!("the same copy starts with node 2's keys");
    });
}

/// A party without a credential at the loopback port `to`: it completes the carrier's handshake,
/// which shows that the machine accepted the connection, sends nothing more, and waits for the end.
/// After what time from `began` each was; `None` where the handshake was not completed.
fn silent_party(to: u16, began: Instant) -> Option<(Duration, Duration)> {
    let mut stream = TcpStream::connect(("127.0.0.1", to)).ok()?;
    stream.set_read_timeout(Some(OPENING * 6)).ok()?;
    let mut carrier = Initiator::new().ok()?.connect().ok()?;
    loop {
        while carrier.wants_write() {
            carrier.write_tls(&mut stream).ok()?;
        }
        if !carrier.is_handshaking() {
            break;
        }
        match carrier.read_tls(&mut stream) {
            Ok(Ok(count)) if count > 0 => {}
            _ => return None,
        }
    }
    let accepted = began.elapsed();
    while matches!(carrier.read_tls(&mut stream), Ok(Ok(count)) if count > 0) {}
    Some((accepted, began.elapsed()))
}

/// §7.10, 'Pending connections' (§6.5.4): a party without a credential takes 80 connections at the
/// leader's port for peers and 80 at its port for callers and says nothing on them, while the caller
/// commits. The machine has 64 pending at a time, over both its ports, and ends each at the opening
/// deadline. No channel that was open ends; an honest opening that fell among them is tried again and
/// succeeds; the group goes on, and the longest time between two commits stands beside that of the
/// same run without them.
#[test]
fn silent_connections_at_both_doors_stop_nothing() {
    with_group("silent", How::default(), |group| {
        const EACH: usize = 80;
        let voter = group.call();
        let quiet = Instant::now();
        group.pass(OPENING);
        let (without, commits) = group.pause(quiet);
        println!("without them: {commits} commits, the longest time between two {without:?}");

        let open = |group: &Group| -> Vec<(String, Arc<Link>)> {
            let (its, of) = (voter + 1, |from: usize| from + 1);
            let to_it = (0..3).map(|from| {
                (
                    format!("node {} to node {its}", of(from)),
                    &group.peers[from][voter],
                )
            });
            let from_it = (0..3).map(|to| {
                (
                    format!("node {its} to node {}", of(to)),
                    &group.peers[voter][to],
                )
            });
            let others = [
                (format!("the caller to node {its}"), &group.clients[voter]),
                (
                    format!("node {its} to the authority"),
                    &group.authority[voter + 1],
                ),
            ];
            let all = to_it.chain(from_it).chain(others);
            all.flat_map(|(name, relay)| {
                relay
                    .open()
                    .into_iter()
                    .map(move |link| (name.clone(), link))
            })
            .filter(|(_, link)| link.carried_messages())
            .collect()
        };
        let before = open(group);
        assert!(before.len() >= 6, "{} channels", before.len());
        let began = Instant::now();
        let parties: Vec<_> = [group.ports[voter], group.ports[voter + 3]]
            .into_iter()
            .flat_map(|door| std::iter::repeat_n(door, EACH))
            .map(|door| std::thread::spawn(move || silent_party(door, began)))
            .collect();
        group.pass(Duration::from_secs(2));
        let ended: Vec<String> = before
            .iter()
            .filter(|(_, link)| link.is_over())
            .map(|(name, link)| format!("{name}: {}", link.tell()))
            .collect();
        assert!(ended.is_empty(), "channels ended: {ended:?}");
        // One peer loses its channel now, and opens another.
        let (peer, _) = Group::others(voter);
        let relay = &group.peers[peer][voter];
        let (cut, back) = (relay.open(), relay.links().len());
        relay.cut();
        let mut returned = None;
        while !parties.iter().all(|party| party.is_finished()) {
            group.pass(Duration::from_millis(100));
            let relay = &group.peers[peer][voter];
            if returned.is_none()
                && let Some(link) = relay.links()[back..].iter().find(|link| link.stands())
            {
                returned = Some((began.elapsed(), link.number - back + 1));
            }
            assert!(began.elapsed() < OPENING * 6, "a connection is not ended");
        }
        let (with, commits) = group.pause(began);
        let lives: Vec<(Duration, Duration)> = parties
            .into_iter()
            .map(|party| party.join().expect("a party").expect("it was accepted"))
            .collect();
        let early = lives.iter().filter(|(at, _)| *at < OPENING / 2).count();
        let longest = lives.iter().map(|(at, end)| *end - *at).max().unwrap();
        println!(
            "with {} of them for {:?}: {commits} commits, the longest time between two {with:?}; \
             {early} pending at first, the longest for {longest:?}",
            lives.len(),
            began.elapsed()
        );
        assert_eq!(lives.len(), 2 * EACH);
        assert_eq!(early, PENDING, "as many at a time as may be pending");
        for (accepted, ended) in &lives {
            let lasted = *ended - *accepted;
            assert!(
                lasted < OPENING + Duration::from_secs(1) && lasted > OPENING * 9 / 10,
                "a silent connection ends at the opening deadline: {lasted:?}"
            );
        }
        for (name, link) in &before {
            assert!(
                !link.is_over() || cut.iter().any(|own| Arc::ptr_eq(own, link)),
                "a channel that was open ended, {name}: {}",
                link.tell()
            );
        }
        let Some((after, attempt)) = returned else {
            group.fail("no honest opening succeeded among them")
        };
        println!(
            "the honest peer, cut off after 2 s, is on its channel after {after:?}, at its attempt \
             {attempt}"
        );
        if let Some(why) = group.stood_still(began, without, Duration::from_secs(10)) {
            group.fail(&format!(
                "the group stood still: {why}, {without:?} without them"
            ));
        }
        group.commits(5);
        group.finish();
    });
}

/// What the crowd said last: how many of its callers have a channel, and how many openings failed.
fn crowd_of(line: &str) -> Option<(usize, usize)> {
    let words: Vec<&str> = line.split_whitespace().collect();
    match words[..] {
        ["crowd", held, "of", CROWD, "at", _, "ms,", failed, "failed"] => {
            Some((held.parse().ok()?, failed.parse().ok()?))
        }
        _ => None,
    }
}

/// §7.10, 'The pools are separate' (§6.5.4, 'Open channels'): callers fill the pool of one voter,
/// scaled to four channels (Appendix A), and further ones try again and again. The voter stops and
/// starts again: it opens its channels to the other voters and to the identity authority while the
/// callers have filled its pool anew, and again when those channels are cut. That the group counts
/// it shows once another voter is stopped, when no commit is made without its vote.
#[test]
fn a_voter_returns_while_callers_fill_its_pool() {
    const BOUND: usize = 4;
    let how = How {
        caller_channels: Some(BOUND as u32),
        ..How::default()
    };
    with_group("pools", how, |group| {
        let leader = group.call();
        let (voter, other) = Group::others(leader);
        let clients = group.ports[3..6].to_vec();
        let authority = group.ports[6];
        let eval = format!(
            "TesseraNodeCaller crowdAt: {} ports: {} authorityPort: {authority}",
            voter + 1,
            literal(&clients)
        );
        let connect = [&clients[..], &[authority]].concat();
        let who = ("crowd", CROWDED);
        let child = start(
            &group.deployed,
            &group.dir,
            who,
            &connect,
            &eval,
            &group.lines,
        );
        let crowded = Instant::now();
        group.processes.0.push(Some(child));
        let crowd = group.processes.0.len() - 1;
        // The crowd's channels at the voter by its last line since then, those of the caller that
        // commits, and how many of the crowd's openings failed, once the places are all taken. The
        // caller has up to two: it reads and commits as two callers, and asks node 1 first.
        let full = |group: &mut Group, what: &str, since: Instant| {
            let from = Instant::now();
            loop {
                let said = group.said(CROWDED, since);
                let last = said.last().and_then(|line| crowd_of(line));
                let open = group.clients[voter].open();
                let own = open.iter().filter(|link| link.carried_messages()).count();
                if let Some((held, failed)) = last
                    && held + own == BOUND
                {
                    return (held, own, failed);
                }
                if from.elapsed() > SOON {
                    group.fail(&format!(
                        "{what}: {last:?} of the crowd, {own} of the caller"
                    ));
                }
                group.pass(Duration::from_millis(20));
            }
        };
        let (_, _, before) = full(group, "callers fill the pool", crowded);
        let (held, own, after) = full(group, "callers keep the pool", Instant::now());
        println!(
            "the pool of node {}, bound {BOUND}: {held} of the crowd's {CROWD} and {own} of the \
             committing caller's; openings failed: {before}, then {after}",
            voter + 1
        );
        assert!(after > before, "further callers are refused");

        group.kill(voter);
        group.commits(5);
        let started = Instant::now();
        let ready = group.again(voter);
        full(group, "the callers are back in the pool", started);
        let filled = Instant::now();
        // Open, whether or not it carried a message: a follower has none for another.
        let channel = |relay: &Relay| {
            let links = relay.links();
            let mut its = links.iter().filter(|link| link.began > started);
            its.any(|link| link.opened() && !link.is_over())
        };
        let channels = |group: &Group| {
            channel(&group.peers[voter][leader])
                && channel(&group.peers[voter][other])
                && channel(&group.authority[voter + 1])
        };
        let within = |group: &mut Group, what: &str| {
            let from = Instant::now();
            while !channels(group) {
                if from.elapsed() > SOON {
                    group.fail(what);
                }
                group.pass(Duration::from_millis(20));
            }
            from.elapsed()
        };
        within(group, "the voter's channels");
        println!(
            "node {} was ready {:?} after its start, the callers had filled its pool {:?} later",
            voter + 1,
            ready - started,
            filled.saturating_duration_since(ready)
        );
        for relay in [
            &group.peers[voter][leader],
            &group.peers[voter][other],
            &group.authority[voter + 1],
        ] {
            relay.cut();
        }
        let again = within(
            group,
            "the voter's channels, opened again beside a full pool",
        );
        println!("its three channels, cut beside a full pool, are there again after {again:?}");

        let killed = group.kill(other);
        let node = group.commits(10);
        let (pause, commits) = group.pause(killed);
        let (held, own, _) = full(group, "the pool is full still", Instant::now());
        println!(
            "with node {} stopped: {commits} commits at node {}, the longest time between two \
             {pause:?}; in the pool {held} of the crowd and {own} of the caller",
            other + 1,
            node + 1
        );
        for line in group.said(CROWDED, filled) {
            let held = crowd_of(line).map_or(0, |(held, _)| held);
            assert!(held <= BOUND, "no more callers than the bound: {line}");
        }

        // The callers leave, and whoever reads the logs finds a place.
        group.kill(crowd);
        group.again(other);
        group.finish();
    });
}

/// §6.5.4, 'Open channels': callers never take the files and connections that a node needs itself.
/// Each node may have 176 open, as `ulimit -n` has it, the fewest with which it starts. It keeps 160
/// of them, says that it takes sixteen callers, and takes no more of the 240 channels that are tried
/// one after the other at the leader. It goes on committing and making backups. With the profile's
/// bound of 1,024 its process ended there: the callers had the last place, and it could not open its
/// own log.
#[cfg(unix)]
#[test]
fn callers_leave_a_node_the_files_that_it_needs() {
    const CALLERS: usize = 16;
    let how = How {
        files: Some(176),
        backups: Some((2, 2)),
        ..How::default()
    };
    with_group("files", how, |group| {
        let leader = group.call();
        let clients = group.ports[3..6].to_vec();
        let authority = group.ports[6];
        let eval = format!(
            "TesseraNodeCaller throngAt: {} ports: {} authorityPort: {authority} times: 30",
            leader + 1,
            literal(&clients)
        );
        let connect = [&clients[..], &[authority]].concat();
        let (deployed, dir, lines) = (&group.deployed, &group.dir, &group.lines);
        let child = start(deployed, dir, ("crowd", CROWDED), &connect, &eval, lines);
        group.processes.0.push(Some(child));
        let throng = group.processes.0.len() - 1;
        let tried = |tag: usize, line: &str| tag == CROWDED && line.starts_with("throng ");
        let (_, said) = group.wait(SOON, "the callers have tried", tried);
        let held: usize = said.split(' ').nth(1).unwrap().parse().expect("a count");
        println!("node {}: {said}", leader + 1);
        let node = group.processes.0[leader].as_mut().expect("the leader");
        if let Some(status) = node.try_wait().unwrap() {
            group.fail(&format!("{said}, and the leader's process ended: {status}"));
        }
        // The caller that commits has one or two of the places.
        assert!((1..=CALLERS).contains(&held), "{said}");
        group.commits(10);
        // Two backups more, and with each the copy of the home that it is made from.
        let full = Instant::now();
        let registered =
            |tag: usize, line: &str| tag == leader + 1 && line.ends_with(" is registered");
        for _ in 0..2 {
            group.wait(SOON, "a backup beside the callers", registered);
        }
        println!("two backups at node {} in {:?}", leader + 1, full.elapsed());
        let out = std::fs::read_to_string(group.dir.join(format!("node-{}.out", leader + 1)));
        assert!(
            out.unwrap()
                .contains(&format!("takes {CALLERS} callers at a time"))
        );
        group.kill(throng);
        group.finish();
    });
}

/// §7.10, 'A peer that does not read' (§6.5.4): a caller asks the leader two thousand times for the
/// group's whole log and takes no answer. The leader goes on serving its other channels and the group
/// goes on committing, and once the caller has taken nothing for the stall time, 10 s, its channel
/// ends, alone. How much the leader holds for it is `TesseraConnectionsTest`'s to show.
#[test]
fn a_caller_that_does_not_read_delays_nobody() {
    with_group("deaf", How::default(), |group| {
        let leader = group.call();
        let quiet = Instant::now();
        group.pass(Duration::from_secs(3));
        let (without, commits) = group.pause(quiet);
        println!("without it: {commits} commits, the longest time between two {without:?}");

        let clients = group.ports[3..6].to_vec();
        let authority = group.ports[6];
        let eval = format!(
            "TesseraNodeCaller deafAt: {} ports: {} authorityPort: {authority}",
            leader + 1,
            literal(&clients)
        );
        let child = start(
            &group.deployed,
            &group.dir,
            ("crowd", CROWDED),
            &[&clients[..], &[authority]].concat(),
            &eval,
            &group.lines,
        );
        group.processes.0.push(Some(child));
        let deaf = group.processes.0.len() - 1;
        let (asked, _) = group.wait(SOON, "the caller's questions", |tag, line| {
            tag == CROWDED && line.starts_with("deaf ")
        });
        let end = format!("tessera node {}, callers: ended crowd ", leader + 1);
        let (ended, line) = group.wait(FILLED, "the end of its channel", |_, line| {
            line.starts_with(&end)
        });
        assert!(
            line.ends_with("the peer took nothing for 10000 ms"),
            "{line}"
        );
        let (with, commits) = group.pause(asked);
        println!(
            "its channel ended {:?} after its questions; {commits} commits meanwhile, the longest \
             time between two {with:?}",
            ended - asked
        );
        assert!(ended - asked > OPENING * 9 / 10, "the stall time");
        // A group that waited for this caller would stand still for the stall time, 10 s. Three seconds
        // are asked where the machine has time for it, a commit in half a second without that caller.
        let limit = match without < Duration::from_millis(500) {
            true => Duration::from_secs(3),
            false => (OPENING * 9 / 10).max(without * 4),
        };
        if let Some(why) = group.stood_still(asked, without, limit) {
            group.fail(&format!(
                "the group stood still: {why}, {without:?} without it"
            ));
        }
        // A node names the machine at the other end of a channel that ends. One without a name never was a
        // channel: whoever connected, and left again or said nothing, did not open it.
        let ended = |(at, _, line): &&(Instant, usize, String)| {
            *at >= asked && line.contains(": ended ") && !line.starts_with(&end)
        };
        let lines = group.run.lines.iter().filter(ended).map(|(.., line)| line);
        let (unopened, others): (Vec<&String>, Vec<&String>) =
            lines.partition(|line| line.contains(": ended nil "));
        if !unopened.is_empty() {
            println!("connections that were never opened: {unopened:?}");
        }
        assert!(others.is_empty(), "other channels ended: {others:?}");
        group.kill(deaf);
        group.commits(5);
        group.finish();
    });
}

/// The harness's own: a port that a case drew is nobody else's until the case ends, though nothing
/// listens on it, and is free again soon after.
///
/// Soon, not at once: a process that another case starts at that moment has a copy of every socket
/// here until it runs its program, so a port just closed is taken for a millisecond more.
#[test]
fn a_port_drawn_is_kept_until_its_case_ends() {
    let soon = |holds: &dyn Fn() -> bool, what: &str| {
        let since = Instant::now();
        while !holds() {
            assert!(since.elapsed() < Duration::from_secs(10), "{what}");
            std::thread::sleep(Duration::from_millis(5));
        }
    };
    let ports = std::thread::spawn(move || {
        let ports = free_ports(3);
        for port in &ports {
            assert!(reserve(*port).is_none(), "{port} is this case's");
            let listens = || std::net::TcpListener::bind(("127.0.0.1", *port)).is_ok();
            soon(&listens, "the case listens on its own port");
        }
        ports
    })
    .join()
    .expect("the case ends");
    soon(
        &|| ports.iter().any(|port| reserve(*port).is_some()),
        "the ports are free once their case has ended",
    );
}

/// §7.10, 'The issuer off the commit path' and 'A missed rotation': three rotation periods, the
/// identity authority's process away for a part of each, and one node out of its reach until the
/// floor has passed the node's credential. The group commits throughout; the epochs advance with the
/// periods; the node is refused by its peers from then on, and once it reaches the issuer it enrolls
/// again by itself, opens its channels, and its group counts it. No act of an operator.
///
/// The period is 12 s here, below the 60 s that Appendix A lets a gate run scale it to, so that a
/// check can run the case; under `TESSERA_LONG=1` it is 60 s. The authority's process is killed in the
/// first half of each period and away for 3 s or 8 s, less than the margin of a lease (fencing mechanism
/// 3, §6.4.3), under which a home does need the authority in the end. Its clock stands meanwhile and
/// begins again at the largest reading that a lease, a session or ACLK recorded, so that a period
/// lasts longer by other clocks.
#[test]
fn three_rotation_periods_without_an_operator() {
    let long = std::env::var_os("TESSERA_LONG").is_some_and(|value| value == "1");
    let (period, away) = if long { (60, 8) } else { (12, 3) };
    let alone = 2;
    let how = How {
        period,
        routed: Some(alone),
        ..How::default()
    };
    if !long {
        println!("a test's period of {period} s; TESSERA_LONG=1 runs a gate run's 60 s");
    }
    with_group("periods", how, |group| {
        let mut leader = group.call();
        while leader == alone {
            group.kill(alone);
            leader = group.commits(1);
            group.again(alone);
        }
        let other = 1 - leader;
        let name = format!("node-{}", alone + 1);
        let from = group.epochs();
        let began = Instant::now();
        let route = &group.authority[alone + 1];
        route.refuse(true);
        route.cut();
        // The node's credential is of this epoch at the latest: on a loaded machine a period may have
        // passed before the case began, and the floor's first rise passes only what is older. The
        // periods are counted from it: were they counted from what the look before says, an epoch
        // that begins between the two would leave the floor's rise past the credential to the very
        // moment at which the third period ends, before a peer can have heard of it.
        let held = group.epochs().1;
        let (mut absences, mut periods) = (Vec::new(), Vec::new());
        let mut turned = began;
        for number in 1..=3 {
            group.pass(Duration::from_secs(period / 4));
            // The caller's machine keeps no channel to the authority. Where the floor passed its credential
            // while the authority was away, it commits again once it has another: so the authority does not go
            // again before that. A slow machine had it back for six seconds only, twice in a row.
            group.commits(1);
            let killed = group.kill(3);
            group.pass(Duration::from_secs(away));
            absences.push(group.again(3) - killed);
            // The authority's clock begins again behind the reading at which it was killed.
            while group.epochs().1 < held + number {
                if turned.elapsed() > Duration::from_secs(3 * period + away) {
                    group.fail(&format!("epoch {} does not begin", held + number));
                }
                group.pass(Duration::from_millis(500));
            }
            periods.push(turned.elapsed());
            turned = Instant::now();
        }
        let (pause, commits) = group.pause(began);
        let to = group.epochs();
        println!(
            "three rotation periods of {period} s, which took {periods:?}, the authority away for \
             {absences:?} of them: the issuer's epoch from {held} to {}, the floor's from {} to {}; \
             {commits} commits, the longest time between two {pause:?}; acts of an operator: 0",
            to.1, from.0, to.0
        );
        println!("then: {}", group.run.at_longest_gap("commit ", began));
        assert!(
            to.1 - held >= 3 && to.0 - from.0 >= 2,
            "{from:?}, {held}, {to:?}"
        );
        assert!(to.0 > held, "the floor {to:?} has not passed epoch {held}");
        // Ten seconds, or as long as the authority was away, a further attempt of the caller and an opening.
        let longest = absences.iter().max().copied().unwrap_or_default();
        assert!(
            pause < OPENING.max(longest * 3),
            "{pause:?} without a commit, the authority away for {longest:?}"
        );

        // The floor passed the node out of reach: no channel between it and a peer since that peer has
        // met it. An earlier rise only opens the channels anew, under a credential that still stands.
        let mut tried = 0;
        let mut first = Instant::now();
        let met = |group: &Group, peer: usize| {
            let mut lines = group.run.lines.iter();
            lines
                .find(|(_, tag, line)| *tag == peer + 1 && floor_of(line) > Some(held))
                .map(|(at, ..)| *at)
        };
        for peer in [leader, other] {
            let rise = met(group, peer).unwrap_or_else(|| {
                let looked = Instant::now();
                group.pass(Duration::from_secs(15));
                let later = met(group, peer).map(|at| at.saturating_duration_since(looked));
                group.fail(&format!(
                    "node {} met no floor past the credential, of epoch {held} (within the next \
                     15 s: {later:?}); since the case began:\n{}",
                    peer + 1,
                    group.trust_told(began)
                ))
            });
            let since = rise + Duration::from_secs(1);
            first = first.min(since);
            for relay in [&group.peers[alone][peer], &group.peers[peer][alone]] {
                for link in relay.links() {
                    let after = link.began > since;
                    tried += usize::from(after);
                    assert!(
                        !link.carried_messages() || (!after && link.is_over()),
                        "a peer took the credential that the floor had passed: {}",
                        link.tell()
                    );
                }
            }
        }
        assert!(tried > 0, "it goes on trying");
        println!("{name}: {tried} openings refused in {:?}", first.elapsed());

        let returned = Instant::now();
        group.authority[alone + 1].refuse(false);
        let leased = |tag: usize, line: &str| tag == alone + 1 && line.contains(" ms: leased ");
        let (at, _) = group.wait(SOON, "it enrolls again and holds a lease", leased);
        println!(
            "{name}: enrolled and leased {:?} after its return",
            at - returned
        );
        let killed = group.kill(other);
        group.commits(10);
        let (pause, _) = group.pause(killed);
        println!("commits that need its vote: the longest time between two {pause:?}");
        for (_, tag, line) in &group.run.lines {
            assert!(!line.contains("contested"), "{tag}: {line}");
            // A connection that the authority's end broke off is no refusal; a lapse would be one.
            let lapsed = line.contains("does not stand") || line.contains("credential that stands");
            assert!(
                !lapsed || *tag == alone + 1,
                "the credential of a machine in reach lapsed: {tag}: {line}"
            );
        }
        group.again(other);
        group.finish();
    });
}

/// The epoch of the floor that a node's event names, `tessera node 1 at 512 ms: trust <its number>
/// <its epoch>`.
fn floor_of(line: &str) -> Option<u64> {
    let (_, floor) = line.split_once(" ms: trust ")?;
    floor.split_whitespace().nth(1)?.parse().ok()
}
