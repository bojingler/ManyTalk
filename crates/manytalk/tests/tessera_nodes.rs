//! TESSERA across processes, milestone TM3's harness (TESSERA's decision T30; ADR-T01's TM3
//! notes): `manytalk` processes started as a deployment's are — `run --project tessera --kernel
//! corpus --build-dir <dir> --data-dir <dir> --keys-dir <dir> --no-step-limit --eval …` (H12, T28),
//! or `run --image` over an image so built — that talk over loopback connections (H4), every one a
//! channel on which both sides proved who they are (§6.5.4; TM7's slice 7d). Before anything runs,
//! the operator's steps give the trust root, the identity authority and every machine their keys
//! and credentials (`TesseraTrustSetup`; §7.1, §6.5.3), each step a process on its machine's own
//! directories and the harness carrying the files between them (`Deployed`); the cases run over
//! copies of those directories.
//!
//! The first case is decision T21's moment, a caller's process and a node's exchanging a request:
//! a deployment of one voter serves TESSERA §1.2's example home, and the caller
//! (`TesseraNodeExample exchangeWithNode:port:authorityPort:`), granted the two ports with
//! `run --connect <port>` (decision T32), asks the authority for a session and the node for its
//! home's facts, replenishes the stock under one key, retries the key and reads the count: the
//! request runs once, its retry is answered from the record with the same receipt (§1.4), the read
//! follows it (§2.3). The node is stopped by `SIGTERM`. Its two machines enroll over a connection
//! when their processes start (§6.5.3; TM7's slice 7f): the operator carries to each a public file
//! and an enrollment secret, and no credential; a party that took a copy of the caller's secret and
//! asks after the caller did gets nothing, and the authority says so.
//!
//! The second case is TM3's gate, TESSERA §8's decisive case across processes. Three node
//! processes (`TesseraNodeMain`, slice 3c), each over a data directory of its own (H5), elect a
//! leader over loopback and open the example's home on it, under the leases of fencing mechanism
//! 3 (§6.4.3; TM4's slice 4f4) that a fourth process, the identity authority's
//! (`TesseraAuthorityMain`), grants them: every node builds its home's configuration from the
//! deployment's facts the authority answers and holds its voter's lease from it (20 s, TESSERA's
//! decision T39). A caller in a fifth process (`TesseraNodeCaller`), its sessions from the
//! authority, runs two phases, and the harness kills and restarts nodes on its lines:
//! - phase 1: a request under one key commits at the leader, whose process is killed
//!   (`SIGKILL`: a crash); the caller's retry of the key at the nodes that remain is answered from
//!   the record with the same receipt, the count read once (§1.4, §2.1, §2.2); the killed node
//!   restarts over its files and its replica holds the home again;
//! - phase 2: a sale is sent to the leader and its reply lost (§8), and the leader is killed at
//!   once, before, during or after the sale's commit and application, wherever the signal falls;
//!   the retry sells once, a second buyer takes the last item, a third finds the stock sold out.
//!
//! The third case is the identity authority's outages across processes (TM4's slice 4f4, §7.2
//! L2398–L2402): the same group under 20 s leases, a caller committing a new request every 100 ms
//! and asking for a session every 2 s, while the harness kills the authority for 5 s, for 30 s,
//! and with every node, the nodes started again from the deployment's facts they keep.
//!
//! The last case is TM5's staging across processes (slice 5i3, TESSERA's decision T52): a
//! deployment of two homes in one group, a replica of each on each of the three nodes; requests
//! at the second home that declare for reading an object of the first, unpublished there, or of a
//! home never issued are staged on the leader's node (fetched, observed, looked up at the
//! authority's process) and commit, one of them through a lost reply and its leader's crash.
//!
//! The drain case is TM6's slice 6k2, §7.3's drain test across processes (L2502–L2510): the
//! three nodes dispatch the example home's outbox to the non-production journal's process
//! (`TesseraJournalMain`, a test journal and an idempotent test recipient over a data directory
//! of its own) under an outbox quota of two items; a sale's item drains, the harness kills the
//! journal's process, sales are admitted until one is refused `NotAdmitted(OutboxBacklogExceeded)`
//! while a mutation without effects, a retry and a read go on, and the harness starts the journal
//! again over its records: the items drain and the refused key commits.
//!
//! The floor's case is TM7's slice 7g, a credential floor that rises while the group works (§6.5.3,
//! 'The size of a floor statement', 'Exclusion'; §6.4.3; §6.5.4, 'Ending'; §6.5.5,
//! 'Re-attestation'): an operator, in processes of its own, revokes three machines, of which the
//! third forces the floor up, then a voter, and provisions that voter again, while a caller
//! commits without a pause. A floor lists two revocations there, for 1,024 in the profile.
//!
//! The backups' case is TM9's slice 9g2: every node makes backups of the group beside its voter
//! (§6.4.3, step 3; §6.5.5) and has them registered, while a caller commits without a pause. Slice
//! 9g3's case brings a group back from such a backup onto new machines, in a new recovery lineage.
//!
//! The caller writes the run as a history in the format of `tessera/docs/history-format.md`: its
//! invocations, replies and lost replies in the order it saw them, then the group's committed
//! log as a node gives it. The checker written apart from the implementation
//! (`crates/mt-conformance/tests/tessera_support`, TESSERA's decision T27) must accept it. A
//! node gives the log because the harness starts it so (`givesEvidence: true`).
//! Standard library and the workspace's own crates only (ADR-007).

mod common;
mod tessera_harness;

/// The checker of TESSERA's gate histories, shared with `mt-conformance`'s `tessera_oracle.rs`.
#[path = "../../mt-conformance/tests/tessera_support/mod.rs"]
mod tessera_support;

use std::net::{IpAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Stdio};
use std::sync::mpsc::{Receiver, Sender};
use std::time::{Duration, Instant};

use tessera_harness::*;

/// How long a process or a group may take to do what comes next, for a case's sake.
const SOON: Duration = Duration::from_secs(180);

/// The tag of the lines of a party that asks for the caller's credential with a copy of its secret.
const THIEF: usize = 6;

/// The outbox quota of the drain case, in bytes, for the home and its group alike: a sale's item
/// is charged 168 bytes, so two pending items fit and a third is refused (TM6's slice 6k2).
const DRAIN_QUOTA: u64 = 420;

/// Decision T21's moment: a caller in one process and a home served by a node in another exchange a
/// request, its retry and a read over a channel. The deployment has one voter; the node and the
/// caller are built from the project where they run, as an operator starts them, and enroll as they
/// start. Then a third party asks with a copy of the caller's secret and a key of its own.
#[test]
fn two_processes_exchange_a_request() {
    let Some((corpus, tessera)) = roots() else {
        return;
    };
    let alice = "{ TesseraTrustRecords caller: 'alice' utf8Encoded }";
    let machines = [("node-1", REPLICA), ("caller", alice)];
    let deployed = Deployed::enrolling(&tessera, &corpus, "exchange-deployment", 1, &machines);
    with_fresh_ports_on_a_taken_port("exchange", |dir| {
        let dir = dir.to_path_buf();
        deployed.equip(&dir);
        let ports = free_ports(3);
        let (peer, client, authority) = (ports[0], ports[1], ports[2]);
        let (lines, received) = std::sync::mpsc::channel();
        let mut seen = Vec::new();
        let mut processes = Processes(Vec::new());
        processes
            .0
            .push(Some(start_authority(&deployed, &dir, authority, &lines)));
        let built = |machine: &str, more: &[&str]| {
            let (data, keys) = directories(&dir, machine);
            let mut command = node(
                &tessera,
                &corpus,
                &dir.join(machine),
                &["--no-step-limit", "--data-dir", data.to_str().unwrap()],
            );
            command
                .args(["--keys-dir", keys.to_str().unwrap()])
                .args(["--secrets-dir", secrets(&dir, machine).to_str().unwrap()])
                .args(more);
            command
        };
        let (client, authority) = (client.to_string(), authority.to_string());
        let run = format!(
            "(TesseraNodeMain node: 1 peerPorts: #({peer}) clientPorts: #({client}) \
             authorityPort: {authority}) root: #TesseraStock classes: #(#TesseraStock); run"
        );
        let mut server = spawned(
            built("node-1", &["--connect", &authority, "--eval", &run])
                .stdout(Stdio::piped())
                .stderr(error_file(&dir, "node-1")),
        );
        forward_lines(&mut server, (&dir, "node-1", 1), &lines);
        processes.0.push(Some(server));
        wait_until_ready(
            &received,
            &mut seen,
            &mut processes.0,
            &[AUTHORITY, 1],
            &dir,
        );
        let exchange = format!(
            "TesseraNodeExample exchangeWithNode: 'node-1' port: {client} \
             authorityPort: {authority}"
        );
        // The caller is granted the two ports (TESSERA's decision T32): without the grants its
        // connects would be refused, the ports being no listeners of its own.
        let caller = output_of(&mut built(
            "caller",
            &[
                "--connect",
                &client,
                "--connect",
                &authority,
                "--eval",
                &exchange,
            ],
        ));
        stop(processes.0[1].take().expect("the node runs"));
        let printed = String::from_utf8_lossy(&caller.stdout);
        assert!(
            caller.status.success(),
            "the caller failed: {printed}\n{}\n{}",
            String::from_utf8_lossy(&caller.stderr),
            errors(&dir)
        );
        assert!(
            printed.contains("'committed 2; retry same receipt true; read 2'"),
            "the caller's line: {printed}\n{}",
            errors(&dir)
        );
        assert!(
            !seen.iter().any(|line| line.contains("contested")),
            "nobody was refused yet: {seen:#?}"
        );
        // §6.5.3, 'What a disclosed secret can do': after the first enrollment, nothing.
        std::fs::create_dir_all(directories(&dir, "thief").0).expect("a data directory");
        copy_directory(&secrets(&dir, "caller"), &secrets(&dir, "thief"));
        std::fs::copy(
            directories(&dir, "caller").0.join("caller.prov"),
            directories(&dir, "thief").0.join("caller.prov"),
        )
        .expect("the public file");
        deployed.step(
            &dir,
            "thief",
            "TesseraTrustSetup here takeIn: 'caller.prov'",
        );
        processes.0.push(Some(start(
            &deployed,
            &dir,
            ("thief", THIEF),
            &[authority.parse().unwrap()],
            &exchange,
            &lines,
        )));
        // Two processes say one line each, and either may be the first.
        let expected = [
            (
                AUTHORITY,
                "tessera authority: the machine caller is contested",
            ),
            (THIEF, "no credential was issued"),
        ];
        let deadline = Instant::now() + Duration::from_secs(20);
        while let Some((tag, said)) = expected.iter().find(|(tag, said)| {
            let from = format!("{tag}: ");
            !seen
                .iter()
                .any(|line| line.starts_with(&from) && line.contains(said))
        }) {
            let left = deadline.saturating_duration_since(Instant::now());
            assert!(
                wait_for_line(&received, left, &mut seen, |_, _| true).is_some(),
                "{tag} did not say: {said}: {seen:#?}\n{}",
                errors(&dir)
            );
        }
        for name in ["node-1", "caller"] {
            assert!(
                dir.join(name).join("Tessera.mtimage").is_file(),
                "the {name} built its own image"
            );
        }
        drop(processes);
        case_ends(&deployed, &dir);
    });
}

/// Starts the identity authority's process obeying the caller `operator` for the acts of an
/// operator (§6.3), a floor listing `bound` revocations at most: a run's scaled value, which it
/// reports.
fn start_obeying_authority(
    deployed: &Deployed,
    dir: &Path,
    port: u16,
    bound: u32,
    lines: &Sender<(usize, String)>,
) -> Child {
    let eval = format!(
        "TesseraAuthorityMain runAuthority: {port} obeying: #('operator') period: 2592000 \
         bound: {bound}"
    );
    start(deployed, dir, ("authority", AUTHORITY), &[], &eval, lines)
}

/// TM3's gate, TESSERA §8's decisive case across processes (the module's second case), in two
/// phases on the caller's lines. Phase 1: a request commits at the leader A, A is killed, and the
/// retry under the same key is answered from the record with the same receipt; A restarts over
/// its files. Phase 2: a sale is sent to the leader X and its reply lost, X is killed at once —
/// before, during or after the sale's commit and application —, the retry sells once, a second
/// buyer takes the last item and a third finds the stock sold out. The checker accepts the run's
/// history, and X comes back over its files.
#[test]
fn a_request_runs_once_across_the_end_of_its_leader() {
    the_decisive_case("group", None);
}

/// The same with every process at an address of this machine on a network (T70, case M1-07), as on
/// loopback; where `TESSERA_NETWORK_ADDRESS` names one ([`common::network_address`]).
#[test]
fn a_request_runs_once_at_a_network_address() {
    if let Some(address) = common::network_address("§8's decisive case (M1-07)") {
        the_decisive_case("network-group", Some(address));
    }
}

/// TM3's gate in the directory `name`, each process at `address`, or on loopback.
fn the_decisive_case(name: &str, address: Option<IpAddr>) {
    let Some((corpus, tessera)) = roots() else {
        return;
    };
    let deployed = Deployed::shared(&tessera, &corpus);
    with_fresh_ports_on_a_taken_port(name, |dir| {
        let dir = dir.to_path_buf();
        deployed.equip(&dir);
        let ports = free_ports(7);
        let (peers, rest) = ports.split_at(3);
        let (clients, authority) = rest.split_at(3);
        let at = Places::at(address, (peers, clients, authority[0]));
        let asked = [&at.clients[..], &[at.authority]].concat();
        let (lines, received) = std::sync::mpsc::channel();
        let mut seen = Vec::new();
        let mut processes = Processes(Vec::new());
        for id in 1..=3 {
            let child = start_node_at(&deployed, &dir, id, &at, Start::default(), &lines);
            processes.0.push(Some(child));
        }
        let child = start_authority_at(&deployed, &dir, at.authority, &lines);
        processes.0.push(Some(child));
        // The authority and the nodes build their images side by side and say they are ready in any
        // order; a node asks the authority for the deployment's facts until it answers.
        wait_until_ready(&received, &mut seen, &mut processes.0, &GROUP, &dir);
        if let Some(lease) = seen
            .iter()
            .find_map(|entry| entry.strip_prefix(&format!("{AUTHORITY}: tessera authority lease ")))
        {
            println!("the authority's lease {lease}");
        }
        // The caller, tagged 0, granted the three client ports and the authority's.
        let eval = format!(
            "TesseraNodeCaller decisiveCaseWithPorts: {} authorityPort: {} \
             root: #TesseraStock classes: #(#TesseraStock)",
            literal_places(&at.clients),
            at.authority.literal()
        );
        let caller = start_caller_at(&deployed, &dir, &asked, &eval, &lines);
        processes.0.push(Some(caller));
        // Phase 1: the leader's process crashes after the commit.
        let Some((_, committed)) = wait_for_line(
            &received,
            Duration::from_secs(300),
            &mut seen,
            |tag, line| tag == 0 && line.starts_with("committed at node "),
        ) else {
            panic!("the caller committed nothing: {seen:#?}\n{}", errors(&dir));
        };
        let first = node_after(&committed, "committed at node ");
        kill_node(&mut processes, first);
        let Some((_, phase1)) = wait_for_line(
            &received,
            Duration::from_secs(180),
            &mut seen,
            |tag, line| tag == 0 && line.starts_with("phase 1: "),
        ) else {
            panic!(
                "the caller's retry was not answered: {seen:#?}\n{}",
                errors(&dir)
            );
        };
        assert!(
            phase1.starts_with(&format!("phase 1: leader {first} ended; retry at node "))
                && phase1.ends_with(": committed, same receipt true; read 2"),
            "the caller's line: {phase1}\n{seen:#?}\n{}",
            errors(&dir)
        );
        println!("the caller, {phase1}");
        // The node that ended restarts over its data directory; the caller waits for its replica. A file
        // that it was replacing as it ended would lie there: the start clears that away, and no other.
        let data = directories(&dir, &format!("node-{first}")).0;
        let [left, other] = [".facts.replacing-7-1", ".facts.mine"].map(|name| data.join(name));
        std::fs::write(&left, b"half")
            .and_then(|()| std::fs::write(&other, b"mine"))
            .unwrap();
        let run = (&*deployed, dir.as_path());
        restart_node(
            run,
            first,
            &at,
            &mut processes,
            &lines,
            &received,
            &mut seen,
        );
        assert_eq!([left.exists(), other.exists()], [false, true]);
        // Phase 2: a sale's reply is lost and its leader killed at once.
        let Some((_, sent)) = wait_for_line(
            &received,
            Duration::from_secs(300),
            &mut seen,
            |tag, line| tag == 0 && line.starts_with("sent at node "),
        ) else {
            panic!("the caller sent no sale: {seen:#?}\n{}", errors(&dir));
        };
        let second = node_after(&sent, "sent at node ");
        kill_node(&mut processes, second);
        let Some((_, answer)) = wait_for_line(
            &received,
            Duration::from_secs(300),
            &mut seen,
            |tag, line| tag == 0 && line.contains("'phase 2: "),
        ) else {
            panic!(
                "the caller's sale was not answered: {seen:#?}\n{}",
                errors(&dir)
            );
        };
        assert!(
            answer.contains(&format!(
                "'phase 2: leader {second} ended after a lost reply; retry at node "
            )) && answer.contains(": committed 1; bob committed 0; carol rejected; read 0'"),
            "the caller's line: {answer}\n{seen:#?}\n{}",
            errors(&dir)
        );
        println!("the caller, {}", answer.trim().trim_matches('\''));
        // The run's history (T27): the checker finds one serial history in which every answer the
        // caller received stands, computed again from the operations over the committed log.
        let Some((name, history)) = caller_history(&seen) else {
            panic!("the caller wrote no history: {seen:#?}\n{}", errors(&dir));
        };
        let file = dir.join(format!("{name}.jsonl"));
        std::fs::write(&file, history.join("\n") + "\n").expect("the history is written");
        match tessera_support::check_file(&file) {
            Ok(verdict) if verdict.accepted() => {
                let verdict = verdict.to_string();
                println!(
                    "the checker: {} ({} lines)",
                    verdict.trim_end(),
                    history.len()
                )
            }
            Ok(verdict) => panic!(
                "the checker rejects the run's history: {verdict}\n{}",
                history.join("\n")
            ),
            Err(error) => panic!("the run's history does not read: {error}"),
        }
        // The second node that ended restarts too, and its replica holds the home again.
        restart_node(
            run,
            second,
            &at,
            &mut processes,
            &lines,
            &received,
            &mut seen,
        );
        // The caller's machine asks it, once its first process has ended: a data directory has one.
        let mut caller = processes.0.pop().flatten().expect("the caller's process");
        assert!(caller.wait().expect("the caller ends").success());
        let eval = format!(
            "TesseraNodeCaller rootAtNode: {second} ports: {} authorityPort: {} within: 120000",
            literal_places(&at.clients),
            at.authority.literal()
        );
        processes.0.push(Some(start_caller_at(
            &deployed, &dir, &asked, &eval, &lines,
        )));
        let known = format!("'root known at node {second}'");
        let said = wait_for_line(
            &received,
            Duration::from_secs(150),
            &mut seen,
            |tag, line| tag == 0 && line.contains(" at node ") && line.contains('\''),
        );
        assert!(
            said.is_some_and(|(_, line)| line.contains(&known)),
            "the restarted node: {seen:#?}\n{}",
            errors(&dir)
        );
        drop(processes);
        case_ends(&deployed, &dir);
    });
}

/// TM4's slice 4f4: the identity authority's outages across processes (§7.2 L2398–L2402), the
/// nodes under its leases of 20 s with a margin of 10 s (T39), a caller in a fifth process
/// committing a new request every 100 ms and asking for a session every 2 s
/// (`TesseraNodeCaller commitsWithPorts:…`), each in a Task of its own, so that no commit waits for
/// a session: a connection to a port where nobody listens is refused at once on macOS and Linux, and
/// on Windows after some two seconds. A: the authority killed and back within 9 s, less
/// than the margin less a renewal's own time — no gap of more than 2 s between commits, less than a
/// node's loop would stand on Windows if it waited for its connection to the dead authority, and a
/// session refused only while it is away. B: the sessions issued after its return are new ones,
/// its journal replayed. C: killed for 30 s — the leases held carry the group for a while, nothing
/// commits once every lease has ended (20 s after the kill at most), and commits resume within
/// 30 s of its return. D: killed with every node, the nodes started again from the facts they
/// keep while it is away — nothing commits until it is back, then within 60 s.
#[test]
fn leases_carry_the_group_across_the_authoritys_outages() {
    let Some((corpus, tessera)) = roots() else {
        return;
    };
    let deployed = Deployed::shared(&tessera, &corpus);
    with_fresh_ports_on_a_taken_port("outages", |dir| {
        let dir = dir.to_path_buf();
        deployed.equip(&dir);
        let ports = free_ports(7);
        let (peers, rest) = ports.split_at(3);
        let (clients, authority) = rest.split_at(3);
        let authority = authority[0];
        let ports: Ports = (peers, clients, authority);
        let (lines, received) = std::sync::mpsc::channel();
        let mut run = Timed {
            received,
            lines: Vec::new(),
        };
        let mut processes = Processes(Vec::new());
        for id in 1..=3 {
            let child = start_node(&deployed, &dir, id, ports, Start::default(), &lines);
            processes.0.push(Some(child));
        }
        let child = start_authority(&deployed, &dir, authority, &lines);
        processes.0.push(Some(child));
        run.ready(&mut processes.0, &GROUP, &dir);
        let eval = format!(
            "TesseraNodeCaller commitsWithPorts: {} authorityPort: {authority}",
            literal(clients)
        );
        let caller = start_caller(
            &deployed,
            &dir,
            &[clients, &[authority]].concat(),
            &eval,
            &lines,
        );
        processes.0.push(Some(caller));
        assert!(
            run.next_commit(Duration::from_secs(300)).is_some(),
            "the caller committed nothing:\n{}\n{}",
            run.tail(),
            errors(&dir)
        );
        run.drain(Duration::from_secs(3));
        if let Some((_, _, lease)) = run.lines.iter().find(|(_, tag, line)| {
            *tag == AUTHORITY && line.starts_with("tessera authority lease ")
        }) {
            println!("{lease}");
        }
        let restart_authority = |processes: &mut Processes| {
            let child = start_authority(&deployed, &dir, authority, &lines);
            processes.0[3] = Some(child);
        };

        // A: an outage shorter than the margin stops nothing (L2398). What is judged by the wall
        // clock needs a machine that has time for it: the authority back within 9 s, less than the
        // margin (10 s) less a renewal's own time, and a caller that gets its turn. Where a process
        // takes long to start, the next outage is made shorter. Up to four outages, one of which has to
        // show it. A pause is measured against the outage: commits that stop with it pause for as long, and
        // here for half of it at most.
        let started = run.lines.first().map(|(at, _, _)| *at).unwrap();
        let mut from = started;
        let mut slow = Vec::new();
        let (killed, back, after, outage, gap, refused) = loop {
            let killed = Instant::now();
            kill_slot(&mut processes, 3);
            let untaken = std::thread::spawn(move || {
                let began = Instant::now();
                let made = TcpStream::connect(("127.0.0.1", authority));
                (made.is_ok(), began.elapsed())
            });
            run.drain(Duration::from_secs([5, 3, 2, 2][slow.len()]));
            let (taken, lasted) = untaken.join().expect("a connection is tried");
            println!("a connection that nobody takes: refused after {lasted:?}");
            assert!(!taken, "somebody listens on the dead authority's port");
            restart_authority(&mut processes);
            let back = run.ready(&mut processes.0[3..4], &[AUTHORITY], &dir);
            let outage = back - killed;
            run.drain(Duration::from_secs(5));
            let after = Instant::now();
            let gap = longest_gap(killed, &run.caller("commit ", killed, after), after);
            let refused = run.caller("no session ", from, after);
            // What was asked while it was away may be refused a little later, on a slow machine too.
            let slack = Duration::from_millis(2500).max(outage / 2);
            assert!(
                refused
                    .iter()
                    .all(|at| *at >= killed && *at <= back + slack),
                "phase A: a session refused while the authority was there:\n{}",
                run.tail()
            );
            if outage < Duration::from_secs(9) && gap <= outage / 2 {
                break (killed, back, after, outage, gap, refused.len());
            }
            slow.push((outage, gap));
            println!("phase A: once more, the authority away {outage:?}, {gap:?} without a commit");
            assert!(
                slow.len() < 4,
                "phase A: no outage under 9 s without a pause of half of it, (outage, longest time without \
                 a commit) {slow:?}:\n{}",
                run.tail()
            );
            assert!(
                run.next_commit(SOON).is_some(),
                "phase A: no commit within {SOON:?} of the authority's return:\n{}",
                run.tail()
            );
            from = Instant::now();
        };
        println!(
            "phase A: the authority away {outage:?}; the longest time without a commit {gap:?}; \
             {refused} sessions refused while it was away"
        );

        // B: the sessions issued after its return are new ones (its journal replayed).
        let before = run.sessions(started, killed);
        while run.sessions(back, Instant::now()).is_empty() && after.elapsed() < SOON {
            run.drain(Duration::from_millis(500));
        }
        let later = run.sessions(back, Instant::now());
        assert!(
            !before.is_empty() && !later.is_empty(),
            "phase B: sessions before {before:?}, after {later:?}:\n{}",
            run.tail()
        );
        let (last_before, first_later) =
            (before.iter().max().unwrap(), later.iter().min().unwrap());
        assert!(
            first_later > last_before,
            "phase B: session {first_later} after the restart, {last_before} before it"
        );
        println!(
            "phase B: the last session before the outage {last_before}, the first after {first_later}"
        );

        // C: an outage longer than a lease stops commits until grants resume (L2402).
        let killed = Instant::now();
        kill_slot(&mut processes, 3);
        run.drain(Duration::from_secs(30));
        let now = Instant::now();
        let ended = killed + Duration::from_millis(LEASE_MILLIS + 1500);
        let carried = run.caller("commit ", killed, ended);
        let late = run.caller("commit ", ended, now);
        let unanswered = run.caller("unanswered ", ended, now);
        assert!(
            !carried.is_empty(),
            "phase C: no commit under the leases held when the authority went:\n{}",
            run.tail()
        );
        assert!(
            late.is_empty() && !unanswered.is_empty(),
            "phase C: {} commits and {} unanswered requests after every lease had ended:\n{}",
            late.len(),
            unanswered.len(),
            run.tail()
        );
        restart_authority(&mut processes);
        let back = run.ready(&mut processes.0[3..4], &[AUTHORITY], &dir);
        let Some(resumed) = run.next_commit(SOON) else {
            panic!(
                "phase C: no commit within {SOON:?} of the authority's return:\n{}\n{}",
                run.tail(),
                errors(&dir)
            );
        };
        println!(
            "phase C: {} commits under the leases held, the last {:?} after the kill; {} unanswered \
             after every lease had ended; commits again {:?} after the authority's return",
            carried.len(),
            carried.last().unwrap().saturating_duration_since(killed),
            unanswered.len(),
            resumed.saturating_duration_since(back)
        );

        // D: every node restarted while the authority is away, from the facts it keeps (L2401).
        kill_slot(&mut processes, 3);
        for id in 1..=3 {
            kill_node(&mut processes, id);
        }
        for id in 1..=3 {
            let child = start_node(&deployed, &dir, id, ports, Start::default(), &lines);
            processes.0[id - 1] = Some(child);
        }
        run.ready(&mut processes.0[..3], &[1, 2, 3], &dir);
        let nodes_back = Instant::now();
        run.drain(Duration::from_secs(5));
        restart_authority(&mut processes);
        let back = run.ready(&mut processes.0[3..4], &[AUTHORITY], &dir);
        assert!(
            run.caller("commit ", nodes_back, back).is_empty(),
            "phase D: a commit before the authority was back:\n{}",
            run.tail()
        );
        let Some(resumed) = run.next_commit(SOON) else {
            panic!(
                "phase D: no commit within {SOON:?} of the authority's return:\n{}\n{}",
                run.tail(),
                errors(&dir)
            );
        };
        println!(
            "phase D: the nodes started again from their facts while the authority was away; \
             commits again {:?} after its return",
            resumed.saturating_duration_since(back)
        );
        drop(processes);
        case_ends(&deployed, &dir);
    });
}

/// A gate run's scaled intervals for the retirement case (Appendix A: `T_retire` no less than 60
/// seconds, the tick interval scaled with it; reported): ticks every 6.4 s, `T_retire` 60 s, an
/// inclusion lag bound of 12.8 s, and a leader's requests for certification every 15 s (Appendix
/// A's 6 hours to 24 hours of `T_retire`; TM6's slice 6k), in microseconds.
const RETIREMENT_SCALE: &str = "#(6400000 60000000 12800000 15000000)";

/// A node that must not start says why on its standard error and ends (`tessera/docs/deploying.md`,
/// "To move a node to another disk" and "Damage stops a node"): first where the identity of its
/// storage was taken away, as from the old disk of a node that was moved, then where one byte of its
/// log is another. With its files as they were it starts and is ready.
#[test]
fn a_node_that_must_not_start_says_why_and_ends() {
    let Some((corpus, tessera)) = roots() else {
        return;
    };
    let deployed = Deployed::shared(&tessera, &corpus);
    with_fresh_ports_on_a_taken_port("must-not-start", |dir| {
        let dir = dir.to_path_buf();
        deployed.equip(&dir);
        let ports = free_ports(7);
        let (peers, rest) = ports.split_at(3);
        let (clients, authority) = rest.split_at(3);
        let ports: Ports = (peers, clients, authority[0]);
        let (lines, received) = std::sync::mpsc::channel();
        let mut seen = Vec::new();
        let mut processes = Processes(Vec::new());
        for id in 1..=3 {
            let child = start_node(&deployed, &dir, id, ports, Start::default(), &lines);
            processes.0.push(Some(child));
        }
        let child = start_authority(&deployed, &dir, authority[0], &lines);
        processes.0.push(Some(child));
        wait_until_ready(&received, &mut seen, &mut processes.0, &GROUP, &dir);
        let data = directories(&dir, "node-2").0;
        let log = data.join("raft/log/000000000001");
        let deadline = Instant::now() + Duration::from_secs(120);
        while std::fs::metadata(&log).map_or(0, |file| file.len()) < 60 {
            assert!(
                Instant::now() < deadline,
                "no log: {seen:#?}\n{}",
                errors(&dir)
            );
            std::thread::sleep(Duration::from_millis(100));
        }
        let mut node = processes.0[1].take().expect("node 2");
        node.kill().expect("node 2 is ended");
        node.wait().expect("node 2 has ended");

        let refused = |words: &str| {
            let mut node = start_node(&deployed, &dir, 2, ports, Start::default(), &lines);
            let deadline = Instant::now() + Duration::from_secs(60);
            let status = loop {
                if let Some(status) = node.try_wait().expect("its state") {
                    break status;
                }
                if Instant::now() > deadline {
                    let _ = node.kill();
                    let _ = node.wait();
                    panic!("the node runs on: {words}\n{}", errors(&dir));
                }
                std::thread::sleep(Duration::from_millis(50));
            };
            let said = std::fs::read_to_string(dir.join("node-2.err")).unwrap_or_default();
            let last = said.lines().rfind(|line| line.starts_with("Unhandled"));
            let last = last.unwrap_or_default().to_string();
            println!("{status:?}: {last}");
            assert!(!status.success(), "{status:?}: {last}");
            assert!(
                last.starts_with("Unhandled TesseraLogFault: ") && last.contains(words),
                "{last}\n{said}"
            );
        };

        let copies = ["raft-begun", "raft/storage"].map(|name| data.join(name));
        for copy in &copies {
            std::fs::rename(copy, copy.with_extension("aside")).expect("a copy of the identity");
        }
        refused("no identity of its storage");
        for copy in &copies {
            std::fs::rename(copy.with_extension("aside"), copy).expect("the copy put back");
        }

        let whole = std::fs::read(&log).expect("the log");
        let mut damaged = whole.clone();
        damaged[40] ^= 1;
        std::fs::write(&log, damaged).expect("the log, one byte another");
        refused("fails its checksum");
        std::fs::write(&log, whole).expect("the log as it was");

        let node = start_node(&deployed, &dir, 2, ports, Start::default(), &lines);
        processes.0[1] = Some(node);
        let ready = wait_for_line(
            &received,
            Duration::from_secs(120),
            &mut seen,
            |tag, line| tag == 2 && line.contains("tessera node 2 ready"),
        );
        assert!(ready.is_some(), "{seen:#?}\n{}", errors(&dir));
        drop(processes);
        case_ends(&deployed, &dir);
    });
}

/// TM4's slice 4g: a key retires across processes (§1.5 'Retirement', §1.4 rule 2). The nodes run
/// with a gate run's scaled intervals; the caller commits a request, keeps the committed log as
/// it runs (the nodes compact theirs once a checkpoint qualifies), retries the key until it is
/// answered `retiredRequest`, retries it under another binding, which a retired key answers the
/// same way without running, and reads the count, which shows the request ran once (3: its 2 and
/// bob's 1). It reports how soon after the commit it saw an inclusion record cover the
/// completion. With it, TM6's slice 6k: bob closes his session at the identity authority's
/// process (§1.5 L834), the home learns of it from its own request for certification, closes the
/// certified range and, `T_retire` after its inclusion, compacts it to a retired range; the
/// profile's difference 21 ends.
#[test]
fn a_key_retires_across_processes() {
    let Some((corpus, tessera)) = roots() else {
        return;
    };
    let deployed = Deployed::shared(&tessera, &corpus);
    with_fresh_ports_on_a_taken_port("retirement", |dir| {
        let dir = dir.to_path_buf();
        deployed.equip(&dir);
        let ports = free_ports(7);
        let (peers, rest) = ports.split_at(3);
        let (clients, authority) = rest.split_at(3);
        let ports: Ports = (peers, clients, authority[0]);
        let (lines, received) = std::sync::mpsc::channel();
        let mut seen = Vec::new();
        let mut processes = Processes(Vec::new());
        let scaled = Start {
            scaled: Some(RETIREMENT_SCALE),
            ..Start::default()
        };
        for id in 1..=3 {
            let child = start_node(&deployed, &dir, id, ports, scaled, &lines);
            processes.0.push(Some(child));
        }
        let child = start_authority(&deployed, &dir, authority[0], &lines);
        processes.0.push(Some(child));
        wait_until_ready(&received, &mut seen, &mut processes.0, &GROUP, &dir);
        let eval = format!(
            "TesseraNodeCaller retirementCaseWithPorts: {} authorityPort: {} \
             root: #TesseraStock classes: #(#TesseraStock) scaled: {RETIREMENT_SCALE}",
            literal(clients),
            authority[0]
        );
        let caller = start_caller(
            &deployed,
            &dir,
            &[clients, authority].concat(),
            &eval,
            &lines,
        );
        processes.0.push(Some(caller));
        let Some((_, answer)) = wait_for_line(
            &received,
            Duration::from_secs(600),
            &mut seen,
            |tag, line| {
                tag == 0
                    && (line.contains("'retirement: ")
                        || line.contains("'no ")
                        || line.contains("'the "))
            },
        ) else {
            panic!("the caller did not finish: {seen:#?}\n{}", errors(&dir));
        };
        assert!(
            answer.contains("retiredRequest #WasCommitted; under another binding: retiredRequest #WasCommitted; read 3;")
                && answer.contains("closed by range and compacted"),
            "the caller's line: {answer}\n{seen:#?}\n{}",
            errors(&dir)
        );
        println!("the caller, {}", answer.trim().trim_matches('\''));
        // The run's history, in the format's version 10 (version 5 from slice 5q until TM6's slice
        // 6k, version 2 from TM4's slice 4g): the checker written apart (T27) finds the retirement
        // after the completion's verified inclusion and `T_retire` credited by the ledger (§1.5),
        // the range's closure on the authority's certification and its compaction (`closeRange`,
        // `compactRange`), and every answer the caller received standing. `TESSERA_KEEP_HISTORIES`,
        // a directory, keeps a copy, and the caller's line beside it (the conformance report's
        // values).
        let Some((name, history)) = caller_history(&seen) else {
            panic!("the caller wrote no history: {seen:#?}\n{}", errors(&dir));
        };
        assert!(
            history
                .iter()
                .any(|line| line.contains("\"type\":\"retirement\"")),
            "the history holds no retirement: {}",
            history.join("\n")
        );
        for control in ["closeRange", "compactRange"] {
            assert!(
                history
                    .iter()
                    .any(|line| line.contains(&format!("\"control\":\"{control}\""))),
                "the history holds no {control}: {}",
                history.join("\n")
            );
        }
        let file = dir.join(format!("{name}.jsonl"));
        std::fs::write(&file, history.join("\n") + "\n").expect("the history is written");
        if let Some(keep) = std::env::var_os("TESSERA_KEEP_HISTORIES") {
            let keep = PathBuf::from(keep);
            std::fs::create_dir_all(&keep).expect("the directory for histories");
            std::fs::copy(&file, keep.join(format!("{name}.jsonl"))).expect("the history is kept");
            std::fs::write(
                keep.join(format!("{name}.caller.txt")),
                answer.trim().trim_matches('\'').to_string() + "\n",
            )
            .expect("the caller's line is kept");
        }
        match tessera_support::check_file(&file) {
            Ok(verdict) if verdict.accepted() => {
                let verdict = verdict.to_string();
                println!("the checker: {}", verdict.trim_end())
            }
            Ok(verdict) => panic!(
                "the checker rejects the run's history: {verdict}\n{}",
                history.join("\n")
            ),
            Err(error) => panic!("the run's history does not read: {error}"),
        }
        println!("the history: {} lines", history.len());
        drop(processes);
        case_ends(&deployed, &dir);
    });
}

/// Why a group did not go on from `from` to `to`, where it committed at `commits` and elected a leader at
/// `elections`, or `None`: thirty seconds without a commit are a standstill, and ten more for each election
/// within them or up to five seconds before, three at the most (four until somebody stands, and the
/// caller's own wait for the one that led); and the lead changes once in ten seconds at most, and once more. Less than thirty would
/// judge the machine: where it had no processor to spare for some of the time, a group went 14 s without a
/// commit and without an election, and needed 0.15 s for one before and after.
fn standstill(
    from: Instant,
    commits: &[Instant],
    to: Instant,
    elections: &[Instant],
) -> Option<String> {
    let moments = [&[from], commits, &[to]].concat();
    for two in moments.windows(2) {
        let near = |at: &&Instant| **at + Duration::from_secs(5) >= two[0] && **at <= two[1];
        let within = u32::try_from(elections.iter().filter(near).count()).expect("a few elections");
        let gap = two[1] - two[0];
        if gap >= Duration::from_secs(30) + Duration::from_secs(10) * within.min(3) {
            return Some(format!(
                "{gap:?} without a commit, {within} elections about it"
            ));
        }
    }
    let later = elections.iter().filter(|at| **at >= from).count();
    let allowed = (to - from).as_secs() / 10 + 1;
    (later as u64 > allowed).then(|| format!("{later} elections in {:?}", to - from))
}

/// [`standstill`]: what it finds and what it lets pass.
#[test]
fn a_standstill_is_told_from_an_election() {
    let from = Instant::now();
    let at = |seconds: &[u64]| -> Vec<Instant> {
        let each = seconds.iter();
        each.map(|each| from + Duration::from_secs(*each)).collect()
    };
    let judge = |commits: &[u64], to: u64, elections: &[u64]| {
        let to = from + Duration::from_secs(to);
        standstill(from, &at(commits), to, &at(elections)).is_some()
    };
    let found = [
        // Between two commits, before the first, and after the last.
        judge(&[1, 31], 32, &[]),
        judge(&[30, 31], 32, &[]),
        judge(&[1, 2], 32, &[]),
        // With an election.
        judge(&[1, 41], 42, &[6]),
        // One long before does not excuse a later standstill.
        judge(&[1, 10, 40], 41, &[4]),
        // Nor do many, one in every ten seconds: a minute is the most.
        judge(&[1, 61], 62, &[10, 20, 30, 40, 50, 60]),
        // Commits go on, and the lead does not stay anywhere.
        judge(&[1, 2, 3, 4, 5, 6, 7, 8, 9], 10, &[2, 5, 8]),
    ];
    assert_eq!(found, [true; 7]);
    let passes = [
        judge(&[1, 30], 31, &[]),
        judge(&[1, 40], 41, &[6]),
        judge(&[1, 60], 61, &[10, 20, 30, 40, 50]),
        judge(&[1, 2, 3, 4, 5, 6, 7, 8, 9], 10, &[2, 5]),
    ];
    assert_eq!(passes, [false; 4]);
    // The leader was elected just before, and its home is made ready.
    let before = from.checked_sub(Duration::from_secs(1));
    let elections = [before.expect("a second ago")];
    let to = from + Duration::from_secs(36);
    assert_eq!(standstill(from, &at(&[35]), to, &elections), None);
}

/// TM9's slice 9g2: every node of a group makes backups of it while it works (§6.4.3, step 3;
/// §6.5.5, "Artifacts that outlive their group"), one every 2 s, which the identity authority
/// registers, and keeps two, while a caller commits a request every 100 ms. A Task beside the
/// voter's loop makes them: the commits go on, whoever leads, and the longest time without one is
/// reported. Then the nodes are killed, and what lies under `backups` on each machine is read as an
/// operator would find it: whole files, the last registered one among them, each comparing with its
/// own description and replayed to its end.
#[test]
fn nodes_back_their_group_up_while_it_works() {
    let Some((corpus, tessera)) = roots() else {
        return;
    };
    let deployed = Deployed::shared(&tessera, &corpus);
    with_fresh_ports_on_a_taken_port("backups", |dir| {
        let dir = dir.to_path_buf();
        deployed.equip(&dir);
        let ports = free_ports(7);
        let (peers, rest) = ports.split_at(3);
        let (clients, authority) = rest.split_at(3);
        let ports: Ports = (peers, clients, authority[0]);
        let (lines, received) = std::sync::mpsc::channel();
        let mut run = Timed {
            received,
            lines: Vec::new(),
        };
        let mut processes = Processes(Vec::new());
        let how = Start {
            scaled: Some(RETIREMENT_SCALE),
            events: true,
            backups: Some((2, 2)),
            ..Start::default()
        };
        for id in 1..=3 {
            let child = start_node(&deployed, &dir, id, ports, how, &lines);
            processes.0.push(Some(child));
        }
        let child = start_authority(&deployed, &dir, authority[0], &lines);
        processes.0.push(Some(child));
        run.ready(&mut processes.0, &GROUP, &dir);
        let eval = format!(
            "TesseraNodeCaller commitsWithPorts: {} authorityPort: {}",
            literal(clients),
            authority[0]
        );
        let caller = start_caller(
            &deployed,
            &dir,
            &[clients, authority].concat(),
            &eval,
            &lines,
        );
        processes.0.push(Some(caller));
        let registered = |run: &Timed, id: usize| -> Vec<Instant> {
            let mine = |tag: usize, line: &str| tag == id && line.ends_with(" is registered");
            let lines = run.lines.iter().filter(|(_, tag, line)| mine(*tag, line));
            lines.map(|(at, _, _)| *at).collect()
        };
        let began = Instant::now();
        while (1..=3).any(|id| registered(&run, id).len() < 5)
            || run.caller("commit ", began, Instant::now()).len() < 6
        {
            assert!(
                began.elapsed() < Duration::from_secs(480),
                "no five backups at every node, or no six commits:\n{}\n{}",
                run.tail(),
                errors(&dir)
            );
            run.drain(Duration::from_secs(1));
        }
        let first = (1..=3).map(|id| registered(&run, id)[0]).min().unwrap();
        let now = Instant::now();
        let commits = run.caller("commit ", first, now);
        // From when the caller is ready on: a slow machine has the first backup before it.
        let from = first.max(run.caller("caller ready", began, now)[0]);
        let gap = longest_gap(from, &commits, now);
        let elected = |(_, _, line): &&(Instant, usize, String)| line.contains(" ms: leader ");
        let elections: Vec<Instant> = run
            .lines
            .iter()
            .filter(elected)
            .map(|(at, _, _)| *at)
            .collect();
        let later = elections.iter().filter(|at| **at >= from).count();
        println!(
            "{:?} backups at the three nodes in {:?}, {} commits meanwhile, {later} elections, \
             the longest time without a commit {gap:?}",
            [1, 2, 3].map(|id| registered(&run, id).len()),
            now - first,
            commits.len()
        );
        // How many commits there are says how busy the machine is: 39 to 62 alone, 16 beside a whole check,
        // 6 with five such groups to a processor. Whoever gets no processor for two seconds loses the lead,
        // with a backup beside the loop or without one (each in one of eight groups that made 3 and 4 commits
        // in 30 s). So the lead may change; that the group goes on is asked all the same.
        if let Some(why) = standstill(from, &commits, now, &elections) {
            panic!("{why}, {} commits:\n{}", commits.len(), run.tail());
        }
        // Node 1 is ended while it writes a backup, if it can be met at that: a few milliseconds. The
        // others are ended wherever they are.
        let backups = directories(&dir, "node-1").0.join("backups");
        let writes = || {
            let name = std::fs::read_to_string(backups.join("g1.n1.l1.writing"));
            name.is_ok_and(|name| backups.join(name).exists())
        };
        let looked = Instant::now();
        while !writes() && looked.elapsed() < Duration::from_secs(20) {
            std::thread::sleep(Duration::from_micros(100));
        }
        kill_node(&mut processes, 1);
        drop(processes);
        for id in 1..=3 {
            // Two are kept, and the last one registered beside them, and one that was just made. What is
            // not whole is the marker that names the one being written, or that one, and where the node was
            // ended as it put the marker there, the file beside it that was to take its place: the next
            // start clears each away (TesseraBackupKeeper dropUnfinished). The last backup holds what was
            // committed before the last but one began, each commit an entry.
            let times = registered(&run, id);
            let held = run.caller("commit ", began, times[times.len() - 3]).len();
            let answer = deployed.step(
                &dir,
                &format!("node-{id}"),
                &format!(
                    "| files facts configuration whole marker marked |
                files := (((SystemData list: 'backups')
                    reject: [ :each | each key beginsWith: '.g1.n{id}.l1.writing.replacing-' ])
                    collect: [ :each | TesseraBackupFile on: SystemData at: 'backups/' , each key ]) asArray.
                marker := 'backups/g1.n{id}.l1.writing'.
                marked := (SystemData sizeOf: marker) ifNotNil: [ :size |
                    'backups/' , (SystemData read: marker from: 0 count: size) utf8Decoded ].
                facts := TesseraNodeMain cachedFactsIn: SystemData.
                configuration := TesseraNodeMain configurationFromFacts: facts
                    root: #TesseraStock classes: #(#TesseraStock).
                whole := files select: [ :each | each isWhole ].
                ({{ whole size between: 2 and: 4.
                  files allSatisfy: [ :each | each isWhole
                    or: [ each path = marker or: [ each path = marked ] ] ].
                  whole anySatisfy: [ :each | each isRegistered ].
                  whole allSatisfy: [ :each | | backup |
                    backup := each backup.
                    ((backup copiesAtMyEndFor: {{ configuration }}) first at: 2)
                        = backup description position first ].
                  whole last description position first > {held} }}) printString"
                ),
            );
            assert!(
                answer.contains("true true true true true") && !answer.contains("false"),
                "node {id}: {answer}"
            );
        }
        case_ends(&deployed, &dir);
    });
}

/// What the caller's machine has `alice` ask in a process of its own: to replenish the stock by
/// `count` under the key `token`, in a session of its own or in the one whose statement `session`
/// holds in hexadecimal, for `seconds` at most. It answers `<outcome>; <receipt>; <statement>`,
/// the outcome that of the last answer it had from a node that leads.
fn replenish(
    (clients, authority): (&[u16], u16),
    (token, count): (&str, u32),
    session: Option<&str>,
    seconds: u32,
) -> String {
    let session = match session {
        None => "[ caller sessionFor: 'alice' ] whileFalse: [ SystemClock sleepMillis: 200 ]"
            .to_string(),
        Some(hex) => format!("sessions at: 'alice' put: (TesseraTce bytesFromHex: '{hex}')"),
    };
    format!(
        "| caller sessions var pair var last var receipt |
        caller := TesseraNodeCaller ports: {} authorityPort: {authority}.
        sessions := caller instVarNamed: 'sessions'.
        (caller factsWithin: 120000)
            ifFalse: [ 'no node told the root' ]
            ifTrue: [
                {session}.
                pair := caller submit: #replenish: with: #({count}) token: '{token}' as: 'alice'
                    within: {seconds}000.
                last := pair isNil
                    ifTrue: [ ((caller instVarNamed: 'history') reversed
                        detect: [ :each | (each at: 2) = #reply
                            and: [ (each at: 4) kind ~= #redirect ] ]) at: 4 ]
                    ifFalse: [ pair last ].
                receipt := pair isNil ifTrue: [ #[] ] ifFalse: [ last receipt ].
                (TesseraNodeCaller outcomeOf: last) , '; ' , (TesseraTce hexOf: receipt) , '; '
                    , (TesseraTce hexOf: (sessions at: 'alice')) ]",
        literal(clients)
    )
}

/// What the voter whose data directory is `data` recorded of its log: the last entry that it vouched
/// for, and the last that it knew to be committed. `None` without such a record.
fn recorded_log(data: &Path) -> Option<(i128, i128)> {
    let fields = voters_record(data, "eligible")?;
    Some(((*fields.first()?)?, (*fields.get(4)?)?))
}

/// TM9's slice 9g3: a group is brought back from a backup onto three new machines (§6.4.3), each step
/// an operator's process. Node 1 made backups, one of which is carried away, and one request was
/// answered after it; then every node is gone. The next lineage is reserved with that backup, its issuer certified by the
/// trust root, and the old one fenced; the operator's machine, the caller's and the three new ones
/// enroll again; and the new nodes, each told where the file is, begin from it, wait out the leases
/// of the old lineage, install the fence, and serve once the baseline is declared. The request of
/// before the backup is answered with the receipt that it had, the later one as unknown, since
/// nothing was reconciled, and a new one commits on the state that the backup held. One of the new
/// nodes is started again without the file; another is killed then, so that the group commits with
/// the one that came back or not at all.
///
/// Restoring is disabled in the profile: the authority is started for a test (T94).
#[test]
fn a_group_is_brought_back_from_a_backup() {
    a_restoration("restoration", false);
}

/// TM9's slice 9g5: [`a_group_is_brought_back_from_a_backup`], and two of the three old machines'
/// directories were found (§6.4.3, step 5). The operator says what became of each, and has the
/// group begin from what those two show beyond the backup: the later request too is answered with
/// the receipt that it had, and a new one commits on top of it. A node that was started with the
/// backup before that ended and said why, and starts with the recovered state then. Once in
/// service, the home is told what the old logs show (§6.4.4), and a request that was never sent is
/// no longer answered as unknown. The old machines' data are not given up while the old group's
/// backups lack that, until the deployment says that it waits for none (finding 53, T109).
#[test]
fn a_group_takes_up_what_its_old_machines_show() {
    a_restoration("reconciliation", true);
}

/// The two cases above, `reading` the old machines or not.
fn a_restoration(name: &str, reading: bool) {
    const OPERATOR: &str = "{ TesseraTrustRecords caller: 'operator' utf8Encoded }";
    let Some((corpus, tessera)) = roots() else {
        return;
    };
    let mut machines: Vec<(&str, &str)> = (MACHINES[..3]).to_vec();
    machines.extend([("caller", CALLERS), ("operator", OPERATOR)]);
    let deployed = Deployed::enrolling(&tessera, &corpus, &format!("{name}-made"), 3, &machines);
    with_fresh_ports_on_a_taken_port(name, |dir| {
        let dir = dir.to_path_buf();
        deployed.equip(&dir);
        for part in ["root-data", "root-keys"] {
            copy_directory(&deployed.dir.join(part), &dir.join(part));
        }
        let ports = free_ports(13);
        let (old, rest) = ports.split_at(6);
        let (new, authority) = rest.split_at(6);
        let authority = authority[0];
        let (old, new): (Ports, Ports) = (
            (&old[..3], &old[3..], authority),
            (&new[..3], &new[3..], authority),
        );
        let (lines, received) = std::sync::mpsc::channel();
        let mut run = Timed {
            received,
            lines: Vec::new(),
        };
        let mut processes = Processes(Vec::new());
        for id in 1..=3 {
            let how = Start {
                scaled: Some(RETIREMENT_SCALE),
                events: true,
                backups: (id == 1).then_some((2, 2)),
                ..Start::default()
            };
            let child = start_node(&deployed, &dir, id, old, how, &lines);
            processes.0.push(Some(child));
        }
        let eval = format!(
            "TesseraAuthorityMain runAuthority: {authority} obeying: #('operator') \
             restoredBy: #('operator') bodiesGivenUpBy: #('operator') lossesDecidedBy: #('operator') \
             oneHolder: true period: 2592000 bound: 1024 testing: true"
        );
        let place = Place::Port(authority);
        let who = ("authority", AUTHORITY);
        let child = start_at(&deployed, &dir, who, (&[place], &[]), &eval, &lines);
        processes.0.push(Some(child));
        run.ready(&mut processes.0, &GROUP, &dir);

        let ask = |ports: Ports, eval: &str| -> Vec<String> {
            let granted = [ports.1, &[authority]].concat();
            let output = asked_over(&deployed, &dir, "caller", &granted, eval);
            let answer = answer_of("caller", &output);
            println!("alice: {}", &answer[..answer.len().min(160)]);
            answer.split("; ").map(str::to_string).collect()
        };
        let before = ask(old, &replenish((old.1, authority), ("before", 5), None, 60));
        assert_eq!(before[0], "committed 5");
        // The second backup to be registered from now on was begun after that answer. The operator
        // carries its file elsewhere.
        run.drain(Duration::from_millis(500));
        for _ in 0..2 {
            let made = run.wait_for(Duration::from_secs(60), |tag, line| {
                tag == 1 && line.ends_with(" is registered")
            });
            assert!(
                made.is_some(),
                "no backup:\n{}\n{}",
                run.tail(),
                errors(&dir)
            );
        }
        let (_, _, line) = run.lines.last().expect("the backup's line");
        let name = line.split(' ').rev().nth(2).expect("its name").to_string();
        let backup = dir.join("carried");
        std::fs::copy(directories(&dir, "node-1").0.join(&name), &backup)
            .expect("the backup carried");
        let entry = name
            .rsplit('.')
            .next()
            .and_then(|digits| digits.parse().ok());
        let entry: u64 = entry.expect("the entry at which it ends");
        let after = ask(old, &replenish((old.1, authority), ("after", 7), None, 60));
        assert_eq!(after[0], "committed 12");
        // The caller has its answer when a majority holds the entry. That may be nodes 1 and 3 before
        // node 2 has it, and node 3 is lost below: what nodes 1 and 2 left would not show then that it
        // was committed, and the answer would rightly be that nobody knows. One of the two is of that
        // majority, so once each has recorded all its log as committed, one of them shows it.
        for id in 1..=2 {
            let data = directories(&dir, &format!("node-{id}")).0;
            let began = Instant::now();
            while !recorded_log(&data).is_some_and(|(last, committed)| committed == last) {
                assert!(
                    began.elapsed() < Duration::from_secs(60),
                    "node {id} records no commit of its last entry: {:?}\n{}\n{}",
                    recorded_log(&data),
                    run.tail(),
                    errors(&dir)
                );
                run.drain(Duration::from_millis(100));
            }
        }
        for slot in 0..3 {
            kill_slot(&mut processes, slot);
        }

        // Steps 1 and 2 (§6.4.3): the lineage reserved, its issuer certified, the old one fenced.
        let operate = |act: &str| {
            let told = ask_authority(&deployed, &dir, "operator", authority, act);
            println!("the operator, {act}: {told}");
            told
        };
        let restore = |act: &str| operate(&format!("(TesseraRestorer at: {authority}) {act}"));
        let stands = || {
            let act = format!(
                "(TesseraRestorer at: {authority}) standing
                    collect: [ :each | each isSeparator ifTrue: [ Character space ] ifFalse: [ each ] ]"
            );
            ask_authority(&deployed, &dir, "operator", authority, &act)
        };
        let standing = stands();
        println!("{standing}");
        assert!(
            standing.contains(&format!(
                ", by node-1, lineage 1, group 1, through entry {entry}, "
            )),
            "no usable backup: {standing}"
        );
        // The operator has the file at hand, asks what it is, and reserves with it.
        let operator = directories(&dir, "operator").0;
        std::fs::create_dir_all(&operator).expect("the operator's directory");
        std::fs::copy(&backup, operator.join("carried")).expect("the backup carried");
        let told = restore("look: 'carried'");
        assert!(
            told.contains(&format!("group 1, through entry {entry}, homes 1; digest "))
                && told.ends_with("; registered"),
            "{told}"
        );
        let told = restore("reserve: #(#(2 #('next-1' 'next-2' 'next-3') 'carried')) lineage: 1");
        assert!(
            told.ends_with("; every home is in a backup named"),
            "{told}"
        );
        let asked = restore("makeIssuer");
        carry(&dir, "issuer.l2.req", "authority", "root");
        let certified = deployed.step(
            &dir,
            "root",
            "TesseraTrustSetup here certifyIssuer: 'issuer.l2.req'",
        );
        assert!(asked.ends_with(&certified), "{asked}, and {certified}");
        carry(&dir, "issuer.l2.cert", "root", "authority");
        restore("beginIssuer");
        let told = restore("endLineage: 1 for: 2");
        assert!(
            told.contains("provisioned operator under number 1"),
            "{told}"
        );
        let enroll = |machine: &str| {
            carry(&dir, &format!("{machine}.prov"), "authority", machine);
            carry_secret(&dir, &format!("{machine}.p1.l2"), machine);
            let eval = format!("TesseraTrustSetup here takeIn: '{machine}.prov'");
            deployed.step(&dir, machine, &eval);
        };
        enroll("operator");
        for (machine, roles) in [
            ("next-1", "{ TesseraTrustRecords replicaOfGroup: 2 }"),
            ("next-2", "{ TesseraTrustRecords replicaOfGroup: 2 }"),
            ("next-3", "{ TesseraTrustRecords replicaOfGroup: 2 }"),
            ("caller", CALLERS),
        ] {
            let act = format!("(TesseraAdministrator at: {authority}) expect: '{machine}'");
            operate(&format!("{act} roles: {roles}"));
            enroll(machine);
        }

        // What the operator's process reads again for each step that needs the old machines.
        let found = format!(
            "2 from: 'carried' reading: {{ 'node-1' -> 'node-1'. 'node-2' -> 'node-2' }} \
             like: ((TesseraNodeMain node: 1 peerPorts: #(1 2 3) clientPorts: #(4 5 6) \
             authorityPort: {authority}) root: #TesseraStock classes: #(#TesseraStock); \
             scaled: {RETIREMENT_SCALE})"
        );
        // Steps 3 and 4: the new machines begin from the file, wait, and install the fence.
        let start_new = |id: usize, beginning: Option<&str>| {
            let how = Start {
                scaled: Some(RETIREMENT_SCALE),
                events: true,
                beginning,
                ..Start::default()
            };
            let machine = format!("next-{id}");
            let places = Places::direct(new);
            start_node_as(&deployed, &dir, (&machine, id), id, &places, how, &lines)
        };
        // A machine that comes with the backup's file before the old ones were looked at would shut
        // out what they show, so its node ends and says why.
        let too_early = |why: &str| {
            let to = directories(&dir, "next-1").0;
            std::fs::create_dir_all(to.join("backups")).expect("a directory for the backup");
            std::fs::copy(&backup, to.join(&name)).expect("the backup carried");
            let ended = start_new(1, Some(&name)).wait().expect("the node ends");
            let told = errors(&dir);
            assert!(!ended.success() && told.contains(why), "{told}");
        };
        let (name, backup) = if reading {
            too_early("nobody said yet what became of node-1 of lineage 1");
            // The old machines may commit until their last lease has run out, by the authority's
            // clock; what they held is read after that.
            let began = Instant::now();
            while stands().contains("a lease of a fenced lineage may last") {
                assert!(began.elapsed() < Duration::from_secs(120), "a lease lasts");
                run.drain(Duration::from_secs(1));
            }
            for old in ["node-1", "node-2"] {
                copy_directory(&directories(&dir, old).0, &operator.join(old));
                let told = restore(&format!(
                    "keep: '{old}' of: 1 lineage: 1 in: '{old}' as: #copiedAfterTheWait"
                ));
                assert!(told.contains(" is kept as a copy: its log from"), "{told}");
            }
            restore("lost: 'node-3' of: 1 lineage: 1");
            too_early(
                "what the old voters of lineage 1 hold beyond the backup was not brought back yet",
            );
            let told = restore(&format!("recover: {found}"));
            let recovered = told
                .split_once("group 2 begins from ")
                .and_then(|(_, rest)| rest.split_once(','))
                .map(|(file, _)| file.to_string())
                .unwrap_or_else(|| panic!("nothing recovered: {told}"));
            let file = operator.join(&recovered);
            (recovered, file)
        } else {
            for old in ["node-1", "node-2", "node-3"] {
                restore(&format!("lost: '{old}' of: 1 lineage: 1"));
            }
            (name, backup)
        };
        let new_began = Instant::now();
        for id in 1..=3 {
            let to = directories(&dir, &format!("next-{id}")).0;
            std::fs::create_dir_all(to.join("backups")).expect("a directory for the backup");
            std::fs::copy(&backup, to.join(&name)).expect("the backup carried");
            processes.0[id - 1] = Some(start_new(id, Some(&name)));
        }
        run.ready(&mut processes.0[..3], &[1, 2, 3], &dir);

        // Step 6: the return to service, asked until every machine runs and the wait is over.
        let began = Instant::now();
        let act = format!("(TesseraRestorer at: {authority}) returnToService: 2 accepting: #()");
        loop {
            let output = asked_over(&deployed, &dir, "operator", &[authority], &act);
            if output.status.success() {
                println!("in service after {:?}", began.elapsed());
                break;
            }
            let why = String::from_utf8_lossy(&output.stderr).to_string();
            assert!(
                began.elapsed() < Duration::from_secs(180),
                "no return to service: {why}\n{}\n{}",
                run.tail(),
                errors(&dir)
            );
            run.drain(Duration::from_secs(2));
        }
        // The nodes hear it one after the other, and what one says is read while another is waited for.
        let hear = |run: &mut Timed, ids: &[usize], from: usize| {
            let told = Instant::now();
            while ids.iter().any(|id| {
                let mut lines = run.lines[from..].iter();
                !lines.any(|(_, tag, line)| tag == id && line.contains(" inService"))
            }) {
                assert!(
                    told.elapsed() < Duration::from_secs(60),
                    "not in service everywhere:\n{}\n{}",
                    run.tail(),
                    errors(&dir)
                );
                run.drain(Duration::from_millis(500));
            }
        };
        hear(&mut run, &[1, 2, 3], 0);
        let again = replenish((new.1, authority), ("before", 5), Some(&before[2]), 60);
        let again = ask(new, &again);
        assert_eq!(again[..2], before[..2], "the outcome and its receipt");
        let later = |patience| {
            let eval = replenish((new.1, authority), ("after", 7), Some(&after[2]), patience);
            ask(new, &eval)
        };
        let count = if reading {
            assert_eq!(later(60)[..2], after[..2], "the later one's receipt");
            // A request that was never sent: unknown, until the homes are told what the logs show.
            let never = |patience| {
                let eval = replenish((new.1, authority), ("never", 3), Some(&after[2]), patience);
                ask(new, &eval)[0].clone()
            };
            assert_eq!(never(5), "outcomeUnknown");
            // What could still tell it is not given up by a slip.
            let act = format!("(TesseraRestorer at: {authority}) giveUpBodyOf: 1");
            let output = asked_over(&deployed, &dir, "operator", &[authority], &act);
            let why = String::from_utf8_lossy(&output.stderr).to_string();
            assert!(
                !output.status.success()
                    && why.contains("(missing: home 1)")
                    && why.contains("what may be left of node-1, node-2 may show it"),
                "{why}"
            );
            let told = restore(&format!("settle: {found}"));
            assert!(
                told.contains("every request of before is answered as what became of it"),
                "{told}"
            );
            // Its session was closed when the new group began, and `T_retire` later, 60 s here, it is
            // retired: a slow machine is here only then.
            let became = never(5);
            let since = new_began.elapsed();
            assert!(
                became == "closedSession"
                    || (since >= Duration::from_secs(60) && became == "sessionRetired"),
                "{became}, {since:?} after the new group began"
            );
            // The home knows everything now, and the old group's backups lack it (finding 53, T109):
            // they hold the old machines' data back, unless the deployment says otherwise, at the
            // authority's machine while its process does not run.
            let output = asked_over(&deployed, &dir, "operator", &[authority], &act);
            let why = String::from_utf8_lossy(&output.stderr).to_string();
            assert!(
                !output.status.success()
                    && why.contains("the requests of lineage 1 is not known to be in ")
                    && why.contains(", group 1 of lineage 1, through entry "),
                "{why}"
            );
            let kept =
                "old data are kept until what they show is settled, and no backup is waited for";
            kill_slot(&mut processes, 3);
            let said = "TesseraTrustSetup here keepOldData: #untilSettled";
            assert_eq!(deployed.step(&dir, "authority", said), kept);
            let places = [Place::Port(authority)];
            let child = start_at(&deployed, &dir, who, (&places, &[]), &eval, &lines);
            processes.0[3] = Some(child);
            run.ready(&mut processes.0[3..4], &[AUTHORITY], &dir);
            let begins: Vec<&str> = (run.lines.iter())
                .filter(|(_, tag, _)| *tag == AUTHORITY)
                .filter_map(|(_, _, line)| line.strip_prefix("tessera authority keeps old data "))
                .collect();
            let words = &kept["old data are kept ".len()..];
            assert_eq!(begins, ["while a backup needs them", words]);
            assert!(stands().contains(kept), "{}", stands());
            let told = restore("giveUpBodyOf: 1");
            assert!(
                told.starts_with(
                    "the body of lineage 1 is given up; what became of the requests of lineage 1 is not \
                     known to be in "
                ),
                "{told}"
            );
            12
        } else {
            assert_eq!(later(5)[0], "outcomeUnknown");
            5
        };
        let anew = replenish((new.1, authority), ("anew", 1), None, 60);
        assert_eq!(ask(new, &anew)[0], format!("committed {}", count + 1));

        kill_slot(&mut processes, 2);
        run.drain(Duration::from_millis(500));
        let from = run.lines.len();
        std::fs::remove_file(directories(&dir, "next-3").0.join(&name)).expect("the file");
        processes.0[2] = Some(start_new(3, None));
        run.ready(&mut processes.0[2..3], &[3], &dir);
        hear(&mut run, &[3], from);
        kill_slot(&mut processes, 1);
        let with_it = replenish((new.1, authority), ("with it", 1), None, 60);
        assert_eq!(ask(new, &with_it)[0], format!("committed {}", count + 2));
        drop(processes);
        case_ends(&deployed, &dir);
    });
}

/// A home is added to a deployment that has run (`tessera/docs/deploying.md`, `beginIssuer:` run
/// again with a higher number): every node kept the deployment's facts from before, which name one
/// home. Started with two, each asks the identity authority again; the first home answers a request
/// of before with the receipt that it had, and the second serves.
#[test]
fn a_home_is_added_to_a_deployment_that_ran() {
    const TWO: &str = "#(#(#TesseraStock #(#TesseraStock)) #(#TesseraStock #(#TesseraStock)))";
    let Some((corpus, tessera)) = roots() else {
        return;
    };
    let deployed = Deployed::shared(&tessera, &corpus);
    with_fresh_ports_on_a_taken_port("a-home-more", |dir| {
        let dir = dir.to_path_buf();
        deployed.equip(&dir);
        let ports = free_ports(7);
        let (peers, rest) = ports.split_at(3);
        let (clients, authority) = rest.split_at(3);
        let authority = authority[0];
        let ports: Ports = (peers, clients, authority);
        let (lines, received) = std::sync::mpsc::channel();
        let mut run = Timed {
            received,
            lines: Vec::new(),
        };
        let start = |homes: Option<&str>| {
            let mut processes = Processes(Vec::new());
            for id in 1..=3 {
                let how = Start {
                    homes,
                    ..Start::default()
                };
                let child = start_node(&deployed, &dir, id, ports, how, &lines);
                processes.0.push(Some(child));
            }
            let child = start_authority(&deployed, &dir, authority, &lines);
            processes.0.push(Some(child));
            processes
        };
        let ask = |eval: &str| -> Vec<String> {
            let granted = [clients, &[authority]].concat();
            let answer = answer_of(
                "caller",
                &asked_over(&deployed, &dir, "caller", &granted, eval),
            );
            println!("alice: {}", &answer[..answer.len().min(160)]);
            answer.split("; ").map(str::to_string).collect()
        };
        let mut processes = start(None);
        run.ready(&mut processes.0, &GROUP, &dir);
        let first = ask(&replenish((clients, authority), ("first", 5), None, 60));
        assert_eq!(first[0], "committed 5");
        for slot in 0..4 {
            kill_slot(&mut processes, slot);
        }
        drop(processes);

        deployed.step(&dir, "authority", &begin_issuer(3, 2));
        let mut processes = start(Some(TWO));
        run.ready(&mut processes.0, &GROUP, &dir);
        let again = replenish((clients, authority), ("first", 5), Some(&first[2]), 60);
        assert_eq!(ask(&again)[..2], first[..2], "the first home's receipt");
        let second = replenish((clients, authority), ("second", 7), None, 60)
            .replace("sessions := caller", "caller atHome: 2. sessions := caller");
        assert_eq!(ask(&second)[0], "committed 7");
        drop(processes);
        case_ends(&deployed, &dir);
    });
}

/// The deployment's two homes in TM5's staging case, as each node runs a replica of each: two
/// shops (`shop-1`, the fixture of the simulated cases), `{ rootName. classNames }` each.
const SHOPS: &str = "#(#(#TesseraShopFixture #(#TesseraShopFixture #TesseraItemFixture \
                     #TesseraShelfFixture)) #(#TesseraShopFixture #(#TesseraShopFixture \
                     #TesseraItemFixture #TesseraShelfFixture)))";

/// TM5's staging across processes (slice 5i3; T52): the identity authority's process makes a
/// deployment of two homes in one group, and three node processes run a replica of each
/// (`TesseraNodeMain homes:`). The caller (`TesseraNodeCaller
/// stagingCaseWithPorts:authorityPort:homes:`), granted the nodes' client ports and
/// the authority's, publishes an item deeply immutable at the first home (§1.1.3), then sends the
/// second home three requests that each declare for reading an object of another home (§1.2
/// rules 2 to 5): the item, which the leader stages from its node's own replica of the first home
/// under the node's machine credential; an OID of the first home under which nothing is
/// published, observed there; and an OID of a home the authority never issued, looked up at the
/// authority's process. None sends to what it declares, so each commits. A fourth request,
/// declaring the item, is sent to the leader and its reply lost, and the harness kills the leader
/// on the caller's line, wherever its staging or its commit stands (§8); the retry commits once.
/// The run's history, in the format's version 5 (version 3 until slice 5q), is accepted by the
/// checker written apart (T27).
#[test]
fn staging_across_homes() {
    let Some((corpus, tessera)) = roots() else {
        return;
    };
    let deployed = Deployed::shared(&tessera, &corpus);
    with_fresh_ports_on_a_taken_port("staging", |dir| {
        let dir = dir.to_path_buf();
        deployed.equip(&dir);
        let ports = free_ports(7);
        let (peers, rest) = ports.split_at(3);
        let (clients, authority) = rest.split_at(3);
        let ports: Ports = (peers, clients, authority[0]);
        let (lines, received) = std::sync::mpsc::channel();
        let mut seen = Vec::new();
        let mut processes = Processes(Vec::new());
        let shops = Start {
            homes: Some(SHOPS),
            ..Start::default()
        };
        for id in 1..=3 {
            let child = start_node(&deployed, &dir, id, ports, shops, &lines);
            processes.0.push(Some(child));
        }
        // The shared deployment has one home: the operator's step, run again, adds the second.
        deployed.step(&dir, "authority", &begin_issuer(3, 2));
        let child = start_authority(&deployed, &dir, authority[0], &lines);
        processes.0.push(Some(child));
        wait_until_ready(&received, &mut seen, &mut processes.0, &GROUP, &dir);
        let eval = format!(
            "TesseraNodeCaller stagingCaseWithPorts: {} authorityPort: {} homes: {SHOPS}",
            literal(clients),
            authority[0]
        );
        let caller = start_caller(
            &deployed,
            &dir,
            &[clients, authority].concat(),
            &eval,
            &lines,
        );
        processes.0.push(Some(caller));
        let ended = |tag: usize, line: &str| {
            tag == 0
                && (line.contains("'staging: ") || line.contains("'no ") || line.contains("'the "))
        };
        // The lost reply: the leader's process is killed at once.
        let Some((_, sent)) = wait_for_line(
            &received,
            Duration::from_secs(600),
            &mut seen,
            |tag, line| ended(tag, line) || (tag == 0 && line.starts_with("sent at node ")),
        ) else {
            panic!("the caller sent nothing: {seen:#?}\n{}", errors(&dir));
        };
        assert!(
            sent.starts_with("sent at node "),
            "the caller's line: {sent}\n{seen:#?}\n{}",
            errors(&dir)
        );
        let leader = node_after(&sent, "sent at node ");
        kill_node(&mut processes, leader);
        let Some((_, answer)) = wait_for_line(
            &received,
            Duration::from_secs(300),
            &mut seen,
            |tag, line| ended(tag, line) || (tag == 0 && line.contains("'node ")),
        ) else {
            panic!("the caller did not finish: {seen:#?}\n{}", errors(&dir));
        };
        let answer = answer.trim().trim_matches('\'').to_string();
        assert!(
            answer.starts_with(&format!(
                "staging: staged read committed 2; observation committed 3; lookup committed 4; \
                 leader {leader} ended after a lost reply; retry at node "
            )) && answer.ends_with(": committed 1; read gadget 1, widget 4"),
            "the caller's line: {answer}\n{seen:#?}\n{}",
            errors(&dir)
        );
        println!("the caller, {answer}");
        // The run's history, in the format's version 5: the checker written apart (T27) finds each
        // home's results from its own operations, the observation of publication at the first home,
        // and the lost reply's key run once. `TESSERA_KEEP_HISTORIES`, a directory, keeps a copy.
        let Some((name, history)) = caller_history(&seen) else {
            panic!("the caller wrote no history: {seen:#?}\n{}", errors(&dir));
        };
        assert!(
            history
                .first()
                .is_some_and(|header| header.contains("\"version\":5")),
            "the history is not of version 5: {}",
            history.join("\n")
        );
        let file = dir.join(format!("{name}.jsonl"));
        std::fs::write(&file, history.join("\n") + "\n").expect("the history is written");
        if let Some(keep) = std::env::var_os("TESSERA_KEEP_HISTORIES") {
            let keep = PathBuf::from(keep);
            std::fs::create_dir_all(&keep).expect("the directory for histories");
            std::fs::copy(&file, keep.join(format!("{name}.jsonl"))).expect("the history is kept");
            std::fs::write(
                keep.join(format!("{name}.caller.txt")),
                answer.clone() + "\n",
            )
            .expect("the caller's line is kept");
        }
        match tessera_support::check_file(&file) {
            Ok(verdict) if verdict.accepted() => {
                let verdict = verdict.to_string();
                println!("the checker: {}", verdict.trim_end())
            }
            Ok(verdict) => panic!(
                "the checker rejects the run's history: {verdict}\n{}",
                history.join("\n")
            ),
            Err(error) => panic!("the run's history does not read: {error}"),
        }
        println!("the history: {} lines", history.len());
        drop(processes);
        case_ends(&deployed, &dir);
    });
}

/// The drain case's group as `start_drain_group` started it: its ports (peers, clients, the
/// authority's and the journal's), its processes (slots 0 to 2 the nodes, 3 the authority, 4 the
/// journal), the lines' channel and every line read so far.
struct DrainGroup {
    ports: Vec<u16>,
    processes: Processes,
    lines: Sender<(usize, String)>,
    received: Receiver<(usize, String)>,
    seen: Vec<String>,
}

/// The drain case's five processes (the module's sixth case), each said ready: the three nodes
/// dispatching to the journal's process, the identity authority's and the journal's, on fresh
/// ports from `free_ports(8)`: peers, clients, the authority's and the journal's.
fn start_drain_group(deployed: &Deployed, dir: &Path) -> DrainGroup {
    deployed.equip(dir);
    let ports = free_ports(8);
    let (lines, received) = std::sync::mpsc::channel();
    let mut seen = Vec::new();
    let mut processes = Processes(Vec::new());
    let (peers, rest) = ports.split_at(3);
    let (clients, rest) = rest.split_at(3);
    let (authority, journal) = (rest[0], rest[1]);
    let group: Ports = (peers, clients, authority);
    let dispatching = Start {
        dispatch: Some((journal, DRAIN_QUOTA)),
        ..Start::default()
    };
    for id in 1..=3 {
        let child = start_node(deployed, dir, id, group, dispatching, &lines);
        processes.0.push(Some(child));
    }
    let child = start_authority(deployed, dir, authority, &lines);
    processes.0.push(Some(child));
    let child = start_journal(deployed, dir, (journal, authority), &lines);
    processes.0.push(Some(child));
    let tags = [1, 2, 3, AUTHORITY, JOURNAL];
    wait_until_ready(&received, &mut seen, &mut processes.0, &tags, dir);
    DrainGroup {
        ports,
        processes,
        lines,
        received,
        seen,
    }
}

/// TM6's slice 6k2: §7.3's drain test across processes (L2502–L2510), its item 4 with the
/// non-production journal's process killed and started again. The three nodes dispatch the
/// example home's outbox to the journal's process under an outbox quota of `DRAIN_QUOTA` bytes;
/// the caller sells once and waits until the sale's item is compacted, and on its line the
/// harness kills the journal's process (`SIGKILL`). The caller sells until a sale is refused
/// `NotAdmitted(OutboxBacklogExceeded)` against no key, while a mutation without effects, a retry
/// of an admitted sale and a strict read go on; on its next line the harness starts the journal
/// again over its data directory, which replays its records. The items drain, the refused key
/// commits under its key, and the count read shows every sale ran once. The checker accepts the
/// run's history, which holds the journal's calls as its process noted them.
#[test]
fn the_outbox_drains_across_the_journals_restart() {
    let Some((corpus, tessera)) = roots() else {
        return;
    };
    let deployed = Deployed::shared(&tessera, &corpus);
    with_fresh_ports_on_a_taken_port("drain", |dir| {
        let dir = dir.to_path_buf();
        let DrainGroup {
            ports,
            mut processes,
            lines,
            received,
            mut seen,
        } = start_drain_group(&deployed, &dir);
        let (_, rest) = ports.split_at(3);
        let (clients, rest) = rest.split_at(3);
        let (authority, journal) = (rest[0], rest[1]);
        let eval = format!(
            "TesseraNodeCaller drainCaseWithPorts: {} authorityPort: {authority} \
             journal: 'journal' port: {journal} root: #TesseraStock classes: #(#TesseraStock) \
             quota: {DRAIN_QUOTA}",
            literal(clients)
        );
        let caller = start_caller(
            &deployed,
            &dir,
            &[clients, &[authority, journal]].concat(),
            &eval,
            &lines,
        );
        processes.0.push(Some(caller));
        let ended = |line: &str| line.contains("'no ") || line.contains("'the ");
        let said = wait_for_line(
            &received,
            Duration::from_secs(300),
            &mut seen,
            |tag, line| tag == 0 && (line.contains("kill the journal") || ended(line)),
        );
        match said {
            Some((_, line)) if line.contains("kill the journal") => {}
            _ => panic!(
                "the caller did not reach the journal's end: {seen:#?}\n{}",
                errors(&dir)
            ),
        }
        kill_slot(&mut processes, 4);
        let said = wait_for_line(
            &received,
            Duration::from_secs(300),
            &mut seen,
            |tag, line| tag == 0 && (line.contains("restart the journal") || ended(line)),
        );
        match said {
            Some((_, line)) if line.contains("restart the journal") => {}
            _ => panic!(
                "the caller did not reach the quota: {seen:#?}\n{}",
                errors(&dir)
            ),
        }
        processes.0[4] = Some(start_journal(&deployed, &dir, (journal, authority), &lines));
        let Some((_, answer)) = wait_for_line(
            &received,
            Duration::from_secs(600),
            &mut seen,
            |tag, line| tag == 0 && (line.contains("'drain: ") || ended(line)),
        ) else {
            panic!("the caller did not finish: {seen:#?}\n{}", errors(&dir));
        };
        assert!(
            answer.contains("refused OutboxBacklogExceeded")
                && answer.contains("the refused key committed"),
            "the caller's line: {answer}\n{seen:#?}\n{}",
            errors(&dir)
        );
        let line = answer.trim().trim_matches('\'');
        let admitted: u64 = line["drain: ".len()..]
            .split(' ')
            .next()
            .and_then(|count| count.parse().ok())
            .expect("the number of sales admitted");
        // The stock: 10, less the first sale, the sales admitted and the refused key's, plus the
        // mutation's 1; a retry sells nothing.
        let read: u64 = line
            .rsplit("read ")
            .next()
            .and_then(|count| count.trim().parse().ok())
            .expect("the count read");
        assert_eq!(read, 10 + 1 - (admitted + 2), "the caller's line: {line}");
        println!("the caller, {line}");
        let Some((name, history)) = caller_history(&seen) else {
            panic!("the caller wrote no history: {seen:#?}\n{}", errors(&dir));
        };
        for wanted in [
            "\"kind\":\"journal\"",
            "\"kind\":\"recipient\"",
            "\"state\":\"compacted\"",
            "OutboxBacklogExceeded",
        ] {
            assert!(
                history.iter().any(|line| line.contains(wanted)),
                "the history holds no {wanted}: {}",
                history.join("\n")
            );
        }
        let file = dir.join(format!("{name}.jsonl"));
        std::fs::write(&file, history.join("\n") + "\n").expect("the history is written");
        if let Some(keep) = std::env::var_os("TESSERA_KEEP_HISTORIES") {
            let keep = PathBuf::from(keep);
            std::fs::create_dir_all(&keep).expect("the directory for histories");
            std::fs::copy(&file, keep.join(format!("{name}.jsonl"))).expect("the history is kept");
            std::fs::write(
                keep.join(format!("{name}.caller.txt")),
                line.to_string() + "\n",
            )
            .expect("the caller's line is kept");
        }
        match tessera_support::check_file(&file) {
            Ok(verdict) if verdict.accepted() => {
                let verdict = verdict.to_string();
                println!("the checker: {}", verdict.trim_end())
            }
            Ok(verdict) => panic!(
                "the checker rejects the run's history: {verdict}\n{}",
                history.join("\n")
            ),
            Err(error) => panic!("the run's history does not read: {error}"),
        }
        println!("the history: {} lines", history.len());
        drop(processes);
        case_ends(&deployed, &dir);
    });
}

/// The machines of the floor's case, which all enroll in band: the group's, the caller's, the
/// operator's, and three that are certified as replicas and never run a node.
const FLOOR_MACHINES: [(&str, &str); 8] = [
    ("node-1", REPLICA),
    ("node-2", REPLICA),
    ("node-3", REPLICA),
    ("caller", CALLERS),
    (
        "operator",
        "{ TesseraTrustRecords caller: 'operator' utf8Encoded }",
    ),
    ("spare-1", REPLICA),
    ("spare-2", REPLICA),
    ("spare-3", REPLICA),
];

/// Waits until the caller has said `count` times more how many commits it made, as it does at every
/// twentieth, and prints the last such line under `what`, for the run's report.
fn wait_for_commits(
    received: &Receiver<(usize, String)>,
    seen: &mut Vec<String>,
    count: usize,
    (what, dir): (&str, &Path),
) {
    for _ in 0..count {
        let said = wait_for_line(received, SOON, seen, |tag, line| {
            tag == 0 && (line.contains(" commits, the longest") || line.starts_with('\''))
        });
        assert!(
            said.is_some_and(|(_, line)| line.contains(" commits, the longest")),
            "the caller's commits stopped: {seen:#?}\n{}",
            errors(dir)
        );
    }
    if let Some(line) = seen.last() {
        println!("{what}: {line}");
    }
}

/// TM7's slice 7g: the credential floor rises under load, and nobody in reach enrolls again.
///
/// The operator revokes three machines, one after the other, while a caller commits. A floor lists
/// two revocations in this run, so the issuer begins its next epoch early, tells every machine that
/// stays on its channel, and lets the floor drop the first epoch at the third revocation (§6.5.3,
/// 'The size of a floor statement'): the credentials that signed every lease and opened every
/// channel at the start are refused from then on, the authority's too. Then the operator revokes a
/// voter, whose peers go on without it; provisions it again, under a higher number; and once it is
/// back, another node is killed, so that every further commit needs the vote of the one that was
/// revoked. The caller's own machine keeps no channel to the issuer's and is passed by the floor: it
/// enrolls by itself. The checker accepts the run's history.
#[test]
fn the_floor_rises_under_load() {
    let Some((corpus, tessera)) = roots() else {
        return;
    };
    let deployed = Deployed::enrolling(&tessera, &corpus, "floor-deployment", 3, &FLOOR_MACHINES);
    with_fresh_ports_on_a_taken_port("floor", |dir| {
        let dir = dir.to_path_buf();
        deployed.equip(&dir);
        let ports = free_ports(8);
        let (peers, rest) = ports.split_at(3);
        let (clients, rest) = rest.split_at(3);
        let (authority, signal) = (rest[0], rest[1]);
        let group: Ports = (peers, clients, authority);
        let (lines, received) = std::sync::mpsc::channel();
        let mut seen = Vec::new();
        let mut processes = Processes(Vec::new());
        for id in 1..=3 {
            let child = start_node(&deployed, &dir, id, group, Start::default(), &lines);
            processes.0.push(Some(child));
        }
        let child = start_obeying_authority(&deployed, &dir, authority, 2, &lines);
        processes.0.push(Some(child));
        wait_until_ready(&received, &mut seen, &mut processes.0, &GROUP, &dir);
        let spares = ["spare-1", "spare-2", "spare-3"];
        std::thread::scope(|scope| {
            for spare in spares {
                let (deployed, dir) = (&deployed, &dir);
                scope.spawn(move || {
                    let eval = format!(
                        "(TesseraCredentialKeeper startOn: SystemData suite: TesseraSignedSuite new \
                         at: {authority} telling: [ :why | why ]) trust machineId utf8Decoded"
                    );
                    assert_eq!(ask_authority(deployed, dir, spare, authority, &eval), spare);
                });
            }
        });
        let eval = format!(
            "TesseraNodeCaller floorCaseWithPorts: {} authorityPort: {authority} \
             signalPort: {signal} root: #TesseraStock classes: #(#TesseraStock)",
            literal(clients)
        );
        let caller = start_caller(
            &deployed,
            &dir,
            &[clients, &[authority, signal]].concat(),
            &eval,
            &lines,
        );
        processes.0.push(Some(caller));
        wait_for_commits(&received, &mut seen, 1, ("at the start", &dir));
        let operate = |act: &str| {
            let eval = format!("(TesseraAdministrator at: {authority}) {act}");
            let told = ask_authority(&deployed, &dir, "operator", authority, &eval);
            println!("the operator, {act}: {told}");
            told
        };
        for spare in spares {
            let told = operate(&format!("revoke: '{spare}'"));
            assert!(
                told.starts_with(&format!(
                    "revoked: machine {spare}, number 1, disabled, credentials 0"
                )),
                "{told}"
            );
        }
        let told = operate("stateOf: 'node-1'");
        assert!(
            told.contains(", enabled, credentials 1;") && told.contains(" at epoch 2, issuing at"),
            "the floor dropped the first epoch, and node 1 is at the next: {told}"
        );
        wait_for_commits(&received, &mut seen, 2, ("after the floor's rise", &dir));

        // §6.5.3, 'Exclusion': a voter's credentials revoked; the others commit without it.
        let told = operate("revoke: 'node-3'");
        assert!(
            told.contains("machine node-3, number 1, disabled, credentials 0"),
            "{told}"
        );
        wait_for_commits(&received, &mut seen, 2, ("without the voter revoked", &dir));
        for id in 1..=3 {
            assert!(
                id == 3
                    || !seen
                        .iter()
                        .any(|line| line.contains(&format!("node {id}: this machine"))),
                "node {id} was in reach, and enrolled again or was refused: {seen:#?}"
            );
        }

        // Provisioned again, under the next number: the operator carries its two files. §7.10, 'A
        // suspected secret', asks a report for the time until it is counted again.
        let provisioned = Instant::now();
        let told = operate("expect: 'node-3' roles: { TesseraTrustRecords replicaOfGroup: 1 }");
        assert!(told.contains("its secret node-3.p2"), "{told}");
        kill_slot(&mut processes, 2);
        carry(&dir, "node-3.prov", "authority", "node-3");
        carry_secret(&dir, "node-3.p2", "node-3");
        let taken = deployed.step(
            &dir,
            "node-3",
            "TesseraTrustSetup here takeIn: 'node-3.prov'",
        );
        let wanted = "the secret node-3.p2 is here; it takes a new key pair";
        assert!(taken.ends_with(wanted), "{taken}");
        seen.push("--- node 3 starts again".to_string());
        processes.0[2] = Some(start_node(
            &deployed,
            &dir,
            3,
            group,
            Start::default(),
            &lines,
        ));
        wait_until_ready(&received, &mut seen, &mut processes.0[2..3], &[3], &dir);
        let held = provisioned.elapsed();
        kill_slot(&mut processes, 1);
        wait_for_commits(
            &received,
            &mut seen,
            2,
            ("with it back and another killed", &dir),
        );
        println!(
            "provisioned again, node 3 was ready after {held:?}, and two commits had its vote after {:?}",
            provisioned.elapsed()
        );
        assert!(
            !seen.iter().any(|line| line.contains("contested")),
            "nobody asked with a secret that was not its own: {seen:#?}"
        );

        let done = std::net::TcpListener::bind(("127.0.0.1", signal)).expect("the signal's port");
        let Some((_, answer)) = wait_for_line(
            &received,
            Duration::from_secs(180),
            &mut seen,
            |tag, line| tag == 0 && line.starts_with('\''),
        ) else {
            panic!("the caller did not finish: {seen:#?}\n{}", errors(&dir));
        };
        drop(done);
        let line = answer.trim().trim_matches('\'').to_string();
        println!("the caller, {line}");
        let number = |after: &str| -> u64 {
            line.split(after)
                .nth(1)
                .and_then(|rest| rest.split([' ', ',']).next())
                .and_then(|count| count.parse().ok())
                .unwrap_or_else(|| panic!("no number after {after:?}: {line}\n{}", errors(&dir)))
        };
        assert_eq!(
            number("the floor rose: "),
            number("read "),
            "every commit once: {line}"
        );
        assert!(
            number("stated anew ") >= 1,
            "the late session was stated anew: {line}"
        );
        let Some((name, history)) = caller_history(&seen) else {
            panic!("the caller wrote no history: {seen:#?}\n{}", errors(&dir));
        };
        let file = dir.join(format!("{name}.jsonl"));
        std::fs::write(&file, history.join("\n") + "\n").expect("the history is written");
        match tessera_support::check_file(&file) {
            Ok(verdict) if verdict.accepted() => {
                println!("the checker: {}", verdict.to_string().trim_end())
            }
            Ok(verdict) => panic!("the checker rejects the run's history: {verdict}"),
            Err(error) => panic!("the run's history does not read: {error}"),
        }
        drop(processes);
        case_ends(&deployed, &dir);
    });
}

/// The machines of the rotation's case, which all enroll in band.
const ROTATING_MACHINES: [(&str, &str); 5] = [
    ("node-1", REPLICA),
    ("node-2", REPLICA),
    ("node-3", REPLICA),
    ("caller", CALLERS),
    (
        "operator",
        "{ TesseraTrustRecords caller: 'operator' utf8Encoded }",
    ),
];

/// The names of the key pairs that `machine` holds under `dir`: a file for each in its keys
/// directory, beside the directory's lock.
fn key_names(dir: &Path, machine: &str) -> std::collections::BTreeSet<String> {
    std::fs::read_dir(directories(dir, machine).1)
        .expect("the machine's keys directory")
        .map(|entry| entry.expect("an entry").file_name())
        .map(|name| name.to_string_lossy().into_owned())
        .filter(|name| !name.starts_with('.'))
        .collect()
}

/// TM7's slice 7h: machines change their key pairs under load (§6.5.3, 'Key rotation'; §7.10).
///
/// The operator orders a rotation for each node in turn, the group's leader among them, while a
/// caller commits, and then for the authority's own machine. Each hears of the order on the channel
/// where it stays, makes a new pair, asks for it to be certified with both signatures and the code
/// of its enrollment secret, and opens its channels again; its old pair is destroyed. A floor lists
/// four revocations in this run, so that the issuer begins its next epoch early on the way. Nobody
/// enrolls again and nobody is contested. What the authority signed under its old key, the leases
/// and the late caller's session, is stated anew. A node that is killed then starts again with its
/// new key. The checker accepts the run's history.
#[test]
fn keys_rotate_under_load() {
    let Some((corpus, tessera)) = roots() else {
        return;
    };
    let deployed = Deployed::enrolling(
        &tessera,
        &corpus,
        "rotation-deployment",
        3,
        &ROTATING_MACHINES,
    );
    with_fresh_ports_on_a_taken_port("rotation", |dir| {
        let dir = dir.to_path_buf();
        deployed.equip(&dir);
        let ports = free_ports(8);
        let (peers, rest) = ports.split_at(3);
        let (clients, rest) = rest.split_at(3);
        let (authority, signal) = (rest[0], rest[1]);
        let group: Ports = (peers, clients, authority);
        let (lines, received) = std::sync::mpsc::channel();
        let mut seen = Vec::new();
        let mut processes = Processes(Vec::new());
        // The nodes say what befalls them, for a commit that takes long.
        let telling = Start {
            events: true,
            ..Start::default()
        };
        for id in 1..=3 {
            let child = start_node(&deployed, &dir, id, group, telling, &lines);
            processes.0.push(Some(child));
        }
        let child = start_obeying_authority(&deployed, &dir, authority, 4, &lines);
        processes.0.push(Some(child));
        wait_until_ready(&received, &mut seen, &mut processes.0, &GROUP, &dir);
        let eval = format!(
            "TesseraNodeCaller rotationCaseWithPorts: {} authorityPort: {authority} \
             signalPort: {signal} root: #TesseraStock classes: #(#TesseraStock)",
            literal(clients)
        );
        let caller = start_caller(
            &deployed,
            &dir,
            &[clients, &[authority, signal]].concat(),
            &eval,
            &lines,
        );
        processes.0.push(Some(caller));
        wait_for_commits(&received, &mut seen, 1, ("at the start", &dir));
        let operate = |act: &str| {
            let eval = format!("(TesseraAdministrator at: {authority}) {act}");
            let told = ask_authority(&deployed, &dir, "operator", authority, &eval);
            println!("the operator, {act}: {told}");
            told
        };
        for id in 1..=3 {
            let machine = format!("node-{id}");
            let before = key_names(&dir, &machine);
            assert_eq!(before.len(), 1, "{machine} has one key pair: {before:?}");
            let told = operate(&format!("rotate: '{machine}'"));
            assert!(
                told.starts_with(&format!("ordered: machine {machine}, number 1, enabled"))
                    && told.contains(", rotation order "),
                "{told}"
            );
            let changed = wait_for_line(
                &received,
                Duration::from_secs(60),
                &mut seen,
                |tag, line| {
                    tag == id && line.contains("this machine's key was changed on the order ")
                },
            );
            assert!(
                changed.is_some(),
                "{machine} did not change its key: {seen:#?}\n{}",
                errors(&dir)
            );
            wait_for_commits(&received, &mut seen, 2, (&machine, &dir));
            let after = key_names(&dir, &machine);
            assert!(
                after.len() == 1 && after.is_disjoint(&before),
                "the old pair is gone and the new one is there: {before:?}, {after:?}"
            );
            let told = operate(&format!("stateOf: '{machine}'"));
            assert!(
                told.contains(", enabled, credentials ") && !told.contains("rotation order"),
                "{told}"
            );
        }

        // §6.5.3, after step 7: the machine that holds the issuer's key rotates its own there.
        let before = key_names(&dir, "authority");
        let told = operate("rotate: 'authority'");
        assert!(told.starts_with("ordered: machine authority, "), "{told}");
        let start = Instant::now();
        while operate("stateOf: 'authority'").contains("rotation order") {
            assert!(
                start.elapsed() < Duration::from_secs(60),
                "the authority did not change its key: {seen:#?}\n{}",
                errors(&dir)
            );
        }
        wait_for_commits(&received, &mut seen, 2, ("the authority", &dir));
        let after = key_names(&dir, "authority");
        assert!(
            after.len() == before.len()
                && after.difference(&before).count() == 1
                && before.difference(&after).count() == 1,
            "one pair in place of another, the issuer's stays: {before:?}, {after:?}"
        );

        // The new pair is what a start finds.
        kill_slot(&mut processes, 0);
        seen.push("--- node 1 starts again".to_string());
        processes.0[0] = Some(start_node(&deployed, &dir, 1, group, telling, &lines));
        wait_until_ready(&received, &mut seen, &mut processes.0[..1], &[1], &dir);
        kill_slot(&mut processes, 1);
        wait_for_commits(
            &received,
            &mut seen,
            2,
            ("node 1 back, node 2 killed", &dir),
        );
        // A node's events, and the ends of its callers' channels, name the floor's refusals: a key
        // that is changed ends the channels under the old one.
        let told = |line: &&String| line.contains(" ms: ") || line.contains(", callers: ended ");
        for wrong in ["contested", "enrolled", "is not changed yet", "refuse"] {
            assert!(
                !seen
                    .iter()
                    .filter(|line| !told(line))
                    .any(|line| line.contains(wrong)),
                "nobody enrolled again, was refused or asked twice ({wrong}): {seen:#?}"
            );
        }

        let done = std::net::TcpListener::bind(("127.0.0.1", signal)).expect("the signal's port");
        let Some((_, answer)) = wait_for_line(
            &received,
            Duration::from_secs(180),
            &mut seen,
            |tag, line| tag == 0 && line.starts_with('\''),
        ) else {
            panic!("the caller did not finish: {seen:#?}\n{}", errors(&dir));
        };
        drop(done);
        let line = answer.trim().trim_matches('\'').to_string();
        println!("the caller, {line}");
        let number = |after: &str| -> u64 {
            line.split(after)
                .nth(1)
                .and_then(|rest| rest.split([' ', ',']).next())
                .and_then(|count| count.parse().ok())
                .unwrap_or_else(|| panic!("no number after {after:?}: {line}\n{}", errors(&dir)))
        };
        assert_eq!(
            number("the floor rose: "),
            number("read "),
            "every commit once: {line}"
        );
        assert!(
            number("stated anew ") >= 1,
            "the late session was stated anew: {line}"
        );
        let Some((name, history)) = caller_history(&seen) else {
            panic!("the caller wrote no history: {seen:#?}\n{}", errors(&dir));
        };
        let file = dir.join(format!("{name}.jsonl"));
        std::fs::write(&file, history.join("\n") + "\n").expect("the history is written");
        match tessera_support::check_file(&file) {
            Ok(verdict) if verdict.accepted() => {
                println!("the checker: {}", verdict.to_string().trim_end())
            }
            Ok(verdict) => panic!("the checker rejects the run's history: {verdict}"),
            Err(error) => panic!("the run's history does not read: {error}"),
        }
        drop(processes);
        case_ends(&deployed, &dir);
    });
}
