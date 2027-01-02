//! What the harnesses of TESSERA across processes share (`tessera_nodes.rs`, `tessera_relay.rs`): a
//! deployment that the operator's steps gave its keys and credentials ([`Deployed`]), the processes
//! of a group, its identity authority, its journal and its caller, started as an operator starts
//! them, their lines, and their ends. Where a process listens and whom it connects to are places
//! ([`Place`]), a port of loopback or an address with its port (decision T70). [`relay`] stands in
//! the path between two of them; [`keys`] looks, when a case ends, for private keys and secrets in
//! what it wrote (§7.10); and [`waits`] says how long the machine made it wait.
//! Standard library only (ADR-007). Unix only: the processes are stopped by signals.

// Each test binary takes what it needs.
#![allow(dead_code)]

pub mod keys;
pub mod relay;
pub mod waits;

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::fs::OpenOptions;
use std::io::{BufRead, Write};
use std::net::{IpAddr, SocketAddr, UdpSocket};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Condvar, Mutex, PoisonError, Weak};
use std::time::{Duration, Instant};

use crate::common;
#[allow(unused_imports)] // not every binary of the harness ends its cases so
pub use keys::case_ends;

/// The tag of the identity authority's lines (the nodes' are 1 to 3, the caller's 0).
pub const AUTHORITY: usize = 4;

/// A gate run's scaled lease in milliseconds (TESSERA's decision T39): 20 s, a margin of 10 s.
pub const LEASE_MILLIS: u64 = 20_000;

/// The tag of the non-production journal's lines (TM6's slice 6k2).
pub const JOURNAL: usize = 5;

/// The tags of a group's processes: its three nodes' and the identity authority's.
pub const GROUP: [usize; 4] = [1, 2, 3, AUTHORITY];

pub fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The kernel's corpus and the TESSERA project, `None` (the test skipped) without them.
pub fn roots() -> Option<(PathBuf, PathBuf)> {
    let corpus = repo_root().join("corpus");
    let tessera = repo_root().join("tessera");
    if corpus.is_dir() && tessera.join("project.st").is_file() {
        Some((
            corpus.canonicalize().unwrap(),
            tessera.canonicalize().unwrap(),
        ))
    } else {
        println!("skipped: no corpus or no tessera project");
        None
    }
}

/// Held while a process starts, so that the cases of a test binary start one at a time.
///
/// A pipe for a child's output must not pass to another child. macOS has no call that makes such a
/// pipe in one step: the standard library makes it and then marks it, and a process that another
/// case starts in between inherits its end and holds it open as long as it runs. The reader of the
/// first process's lines then finds no end when that process has ended.
static STARTING: Mutex<()> = Mutex::new(());

/// Starts `command`'s process, one at a time ([`STARTING`]).
pub fn spawned(command: &mut Command) -> Child {
    let _one = STARTING.lock().unwrap_or_else(PoisonError::into_inner);
    command.spawn().expect("the manytalk binary runs")
}

/// What `command`'s process wrote and how it ended: `Command::output`, started as [`spawned`] does.
pub fn output_of(command: &mut Command) -> Output {
    let piped = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    spawned(piped)
        .wait_with_output()
        .expect("the process's output is read")
}

/// A fresh scratch directory for `name`.
pub fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("manytalk-tessera-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir.canonicalize().unwrap()
}

/// `manytalk run --project <tessera> --kernel <corpus> --build-dir <dir>` and `more`.
pub fn node(tessera: &Path, corpus: &Path, dir: &Path, more: &[&str]) -> Command {
    let mut command = common::manytalk_command();
    command
        .args([
            "run",
            "--project",
            tessera.to_str().unwrap(),
            "--kernel",
            corpus.to_str().unwrap(),
            "--build-dir",
            dir.to_str().unwrap(),
        ])
        .args(more);
    command
}

/// The roles of a deployment's machines, as the operator admits them (`TesseraTrustSetup
/// admit:roles:`): a replica of the one group, the test journal with the test recipient, and the
/// callers that the harness's caller speaks for.
pub const REPLICA: &str = "{ TesseraTrustRecords replicaOfGroup: 1 }";
pub const JOURNAL_ROLES: &str = "{ TesseraTrustRecords journal. TesseraTrustRecords recipient }";
pub const CALLERS: &str = "{ TesseraTrustRecords caller: 'alice' utf8Encoded. TesseraTrustRecords \
                       caller: 'bob' utf8Encoded. TesseraTrustRecords caller: 'carol' utf8Encoded }";

/// The machines beside the root's and the authority's in the deployment that the cases share, by
/// name, each with its roles.
pub const MACHINES: [(&str, &str); 5] = [
    ("node-1", REPLICA),
    ("node-2", REPLICA),
    ("node-3", REPLICA),
    ("journal", JOURNAL_ROLES),
    ("caller", CALLERS),
];

/// A deployment to which the operator's steps gave its keys and credentials, in a directory of its
/// own: the image that every step ran from, and for every machine `<machine>-data`, its data
/// directory, `<machine>-keys`, that of its private keys, and `<machine>-secrets`, that of its
/// enrollment secrets, empty but where machines enroll. Removed when the last case that uses it has
/// ended.
pub struct Deployed {
    pub dir: PathBuf,
}

impl Deployed {
    /// The deployment of three voters and one home that the cases share, made by the first case
    /// that asks for it.
    pub fn shared(tessera: &Path, corpus: &Path) -> Arc<Deployed> {
        Deployed::shared_with(tessera, corpus, &MACHINES)
    }

    /// The same with other machines, which are the same in every case of a test binary.
    pub fn shared_with(tessera: &Path, corpus: &Path, machines: &[(&str, &str)]) -> Arc<Deployed> {
        Deployed::shared_as(|name| Deployed::new(tessera, corpus, name, 3, machines))
    }

    /// The deployment that `make` makes for the first case that asks for it, given its name; every
    /// case of a test binary gives the same.
    pub fn shared_as(make: impl Fn(&str) -> Deployed) -> Arc<Deployed> {
        static SHARED: Mutex<(Weak<Deployed>, usize)> = Mutex::new((Weak::new(), 0));
        let mut shared = SHARED
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(deployed) = shared.0.upgrade() {
            return deployed;
        }
        // Another number each time: the last one's directory may just be going.
        shared.1 += 1;
        let name = format!("deployment-{}", shared.1);
        let deployed = Arc::new(make(&name));
        shared.0 = Arc::downgrade(&deployed);
        deployed
    }

    /// The root's first step, which builds the image, and the authority's: the deployment, and the
    /// digest of the root's public key, which the operator compares by eye wherever it is carried,
    /// and so does the harness; and that of the issuer's request.
    pub fn begin(tessera: &Path, corpus: &Path, name: &str) -> (Deployed, String, String) {
        let deployed = Deployed { dir: scratch(name) };
        let dir = deployed.dir.as_path();
        let (data, keys) = directories(dir, "root");
        let made = output_of(&mut node(
            tessera,
            corpus,
            &dir.join("build"),
            &[
                "--data-dir",
                data.to_str().unwrap(),
                "--keys-dir",
                keys.to_str().unwrap(),
                "--eval",
                "TesseraTrustSetup here makeRoot",
            ],
        ));
        let root = answer_of("root", &made);
        carry(dir, "root.pub", "root", "authority");
        let begun = deployed.step(
            dir,
            "authority",
            "TesseraTrustSetup here makeIssuerFor: 'tessera-tm3' machine: 'authority' \
             root: 'root.pub'",
        );
        let (seen, request) = begun.split_once("; ").expect("two digests");
        assert_eq!(seen, root, "the trust root's digest at the authority");
        carry(dir, "issuer.req", "authority", "root");
        let request = request.to_string();
        (deployed, root, request)
    }

    /// A deployment whose machines enroll in band (§6.5.3, 'Provisioning'; TM7's slice 7f): the
    /// authority's process holds the enrollment master secret, and the operator carries to each
    /// machine its provisioning, which is public, and its secret, which is not, and which leaves the
    /// authority's directory then. No machine holds a credential before its process starts.
    pub fn enrolling(
        tessera: &Path,
        corpus: &Path,
        name: &str,
        voters: usize,
        machines: &[(&str, &str)],
    ) -> Deployed {
        let (deployed, root, request) = Deployed::begin(tessera, corpus, name);
        let dir = deployed.dir.as_path();
        let certified = deployed.step(
            dir,
            "root",
            "TesseraTrustSetup here certifyIssuer: 'issuer.req'",
        );
        assert_eq!(certified, request, "the request's digest");
        carry(dir, "issuer.cert", "root", "authority");
        let expected: String = machines
            .iter()
            .map(|(machine, roles)| format!("; expect: '{machine}' roles: {roles}"))
            .collect();
        deployed.step(
            dir,
            "authority",
            &format!(
                "{}; makeEnrollmentSecret{expected}",
                begin_issuer(voters, 1)
            ),
        );
        std::thread::scope(|scope| {
            for (machine, _) in machines {
                let (steps, root) = (&deployed, &root);
                scope.spawn(move || {
                    carry(dir, &format!("{machine}.prov"), "authority", machine);
                    carry_secret(dir, &format!("{machine}.p1"), machine);
                    let taken = steps.step(
                        dir,
                        machine,
                        &format!("TesseraTrustSetup here takeIn: '{machine}.prov'"),
                    );
                    let wanted = format!("{root}; the secret {machine}.p1 is here");
                    assert_eq!(taken, wanted, "the provisioning at {machine}");
                });
            }
        });
        let forgotten: Vec<String> = machines
            .iter()
            .map(|(machine, _)| format!("forget: '{machine}.p1'"))
            .collect();
        deployed.step(
            dir,
            "authority",
            &format!("TesseraTrustSetup here {}", forgotten.join("; ")),
        );
        deployed
    }

    /// The steps in the order of `TesseraTrustSetup`'s class comment, for a group of `voters`, every
    /// credential given out of band; what one machine does not depend on another for runs side by
    /// side.
    pub fn new(
        tessera: &Path,
        corpus: &Path,
        name: &str,
        voters: usize,
        machines: &[(&str, &str)],
    ) -> Deployed {
        let (deployed, root, request) = Deployed::begin(tessera, corpus, name);
        let dir = deployed.dir.as_path();
        let steps = &deployed;
        std::thread::scope(|scope| {
            let certified = scope.spawn(|| {
                steps.step(
                    dir,
                    "root",
                    "TesseraTrustSetup here certifyIssuer: 'issuer.req'",
                )
            });
            for (machine, _) in machines {
                let root = &root;
                scope.spawn(move || {
                    carry(dir, "root.pub", "root", machine);
                    let made = steps.step(
                        dir,
                        machine,
                        &format!(
                            "TesseraTrustSetup here makeMachine: '{machine}' \
                             deployment: 'tessera-tm3' issuerMachine: 'authority' root: 'root.pub'"
                        ),
                    );
                    assert_eq!(&made, root, "the trust root's digest at {machine}");
                    carry(dir, &format!("{machine}.req"), machine, "authority");
                });
            }
            assert_eq!(certified.join().unwrap(), request, "the request's digest");
        });
        carry(dir, "issuer.cert", "root", "authority");
        let admissions: String = machines
            .iter()
            .map(|(machine, roles)| format!("; admit: '{machine}.req' roles: {roles}"))
            .collect();
        deployed.step(
            dir,
            "authority",
            &format!("{}{admissions}", begin_issuer(voters, 1)),
        );
        std::thread::scope(|scope| {
            for (machine, _) in machines {
                scope.spawn(move || {
                    carry(dir, &format!("{machine}.cred"), "authority", machine);
                    steps.step(
                        dir,
                        machine,
                        &format!("TesseraTrustSetup here install: '{machine}.cred'"),
                    )
                });
            }
        });
        deployed
    }

    /// The image that the first step built.
    pub fn image(&self) -> PathBuf {
        self.dir.join("build").join("Tessera.mtimage")
    }

    /// `manytalk run --image` over the directories of `machine` under `dir`, and `more`.
    pub fn launch(&self, dir: &Path, machine: &str, more: &[&str]) -> Command {
        self.launch_under(None, dir, machine, more)
    }

    /// [`launch`](Self::launch) under a soft limit of `files` open files and connections, where
    /// given (`common::manytalk_with_descriptors`).
    pub fn launch_under(
        &self,
        files: Option<u32>,
        dir: &Path,
        machine: &str,
        more: &[&str],
    ) -> Command {
        let (data, keys) = directories(dir, machine);
        let mut command =
            files.map_or_else(common::manytalk_command, common::manytalk_with_descriptors);
        command
            .args(["run", "--image", self.image().to_str().unwrap()])
            .args(["--no-step-limit", "--data-dir", data.to_str().unwrap()])
            .args(["--keys-dir", keys.to_str().unwrap()])
            .args(["--secrets-dir", secrets(dir, machine).to_str().unwrap()])
            .args(more);
        command
    }

    /// One of the operator's steps on `machine`'s directories under `dir`: what it answers.
    pub fn step(&self, dir: &Path, machine: &str, eval: &str) -> String {
        let output = output_of(&mut self.launch(dir, machine, &["--eval", eval]));
        answer_of(machine, &output)
    }

    /// Copies every machine's directories into `dir`, for one case, which [`case_ends`] ends; the
    /// root's stay behind.
    pub fn equip(&self, dir: &Path) {
        keys::watch(dir);
        for entry in std::fs::read_dir(&self.dir).expect("the deployment's directory") {
            let from = entry.expect("an entry").path();
            let name = from.file_name().unwrap().to_str().unwrap();
            if name != "build" && !name.starts_with("root-") {
                copy_directory(&from, &dir.join(name));
            }
        }
    }
}

impl Drop for Deployed {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// The data directory and the keys directory of `machine` under `dir`.
pub fn directories(dir: &Path, machine: &str) -> (PathBuf, PathBuf) {
    (
        dir.join(format!("{machine}-data")),
        dir.join(format!("{machine}-keys")),
    )
}

/// The directory of enrollment secrets of `machine` under `dir`.
pub fn secrets(dir: &Path, machine: &str) -> PathBuf {
    dir.join(format!("{machine}-secrets"))
}

/// Makes the directory `path`, which its user alone may enter, as `run` wants one for keys and for
/// secrets: mode 0700, and on Windows the access rights that say the same.
pub fn private_directory(path: &Path) {
    std::fs::create_dir(path).expect("a directory for keys or secrets");
    owner_only(path);
}

fn owner_only(path: &Path) {
    let access = mt_platform::make_owner_only_dir(path).expect("a directory of its user's alone");
    assert_eq!(access, mt_platform::Access::OwnerOnly, "{}", path.display());
}

/// The operator carries the enrollment secret `name` from the authority's machine to `machine`, into
/// a directory of its user's alone: `run` refuses any other.
pub fn carry_secret(dir: &Path, name: &str, machine: &str) {
    let to = secrets(dir, machine);
    if !to.is_dir() {
        private_directory(&to);
    }
    std::fs::copy(secrets(dir, "authority").join(name), to.join(name)).expect("a secret to carry");
}

/// The authority's step that begins its journal, with the genesis of a group of `voters` and of
/// `homes` homes; run again with more homes, it adds them.
pub fn begin_issuer(voters: usize, homes: usize) -> String {
    format!(
        "TesseraTrustSetup here beginIssuer: 'issuer.cert' voters: {voters} \
         leaseMillis: {LEASE_MILLIS} homes: {homes}"
    )
}

/// The operator carries the public file `name` from one machine's data directory to another's.
pub fn carry(dir: &Path, name: &str, from: &str, to: &str) {
    let (to, _) = directories(dir, to);
    std::fs::create_dir_all(&to).expect("a data directory");
    std::fs::copy(directories(dir, from).0.join(name), to.join(name)).expect("a file to carry");
}

/// What a step answered, a string's print string on the last line of its standard output.
pub fn answer_of(machine: &str, output: &std::process::Output) -> String {
    let printed = String::from_utf8_lossy(&output.stdout);
    let errors = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.status.success(),
        "a step on {machine} failed: {printed}\n{errors}"
    );
    printed
        .lines()
        .rev()
        .find_map(|line| line.trim().strip_prefix('\'')?.strip_suffix('\''))
        .unwrap_or_else(|| panic!("a step on {machine} answered nothing: {printed}\n{errors}"))
        .to_string()
}

/// Copies the directory `from` to `to`, with every permission: `run` refuses a directory of keys
/// that others may enter. On Windows a copy has the access rights of the directory it is made in,
/// so that one of keys or of secrets is given its own again.
pub fn copy_directory(from: &Path, to: &Path) {
    try_copy(from, to).unwrap_or_else(|why| panic!("{why}"));
}

/// [`copy_directory`] of a machine that runs. A file may go between the look at its directory and
/// its copy: one of a temporary name that takes its own, or a part of the log that a checkpoint
/// covers. What was copied until then may lack what came in its place, so the copy is made anew; the
/// answer is how many times.
pub fn copy_of_running(from: &Path, to: &Path) -> usize {
    let mut whys = Vec::new();
    while whys.len() < 50 {
        match try_copy(from, to) {
            Ok(()) => return whys.len(),
            Err(why) => whys.push(why),
        }
        std::fs::remove_dir_all(to).expect("half a copy goes");
    }
    panic!("no copy in fifty tries: {whys:#?}");
}

/// The fields of a record that the voter with the data directory `data` keeps in the file `name` of its
/// log's directory (`TesseraFileStore class >> recordOf:`), the numbers among them: of `eligible` the
/// first is the last entry that it vouched for, and the fifth the last that it knew to be committed; of
/// `base` the first is the entry after which its log begins. `None` without such a record.
pub fn voters_record(data: &Path, name: &str) -> Option<Vec<Option<i128>>> {
    use crate::tessera_support::tce::{Tce, decode};
    let record = std::fs::read(data.join("raft").join(name)).ok()?;
    // A header of 12 bytes before the body, and a checksum of 16 after it.
    let body = record.get(12..record.len().checked_sub(16)?)?;
    let record = decode(body).ok()?;
    let Tce::Array(fields) = &record else {
        return None;
    };
    let number = |field: &Tce| match field {
        Tce::Int(number) => Some(*number),
        _ => None,
    };
    Some(fields.iter().map(number).collect())
}

/// Copies the directory `from` to `to`, or says which file could not be copied, and why.
fn try_copy(from: &Path, to: &Path) -> Result<(), String> {
    let said = |path: &Path, error: std::io::Error| format!("{}: {error}", path.display());
    std::fs::create_dir_all(to).map_err(|error| said(to, error))?;
    for entry in std::fs::read_dir(from).map_err(|error| said(from, error))? {
        let entry = entry.map_err(|error| said(from, error))?.path();
        let target = to.join(entry.file_name().unwrap());
        if entry.is_dir() {
            try_copy(&entry, &target)?;
        } else {
            std::fs::copy(&entry, &target).map_err(|error| said(&entry, error))?;
        }
    }
    let permissions = std::fs::metadata(from).unwrap().permissions();
    std::fs::set_permissions(to, permissions).expect("a directory's permissions");
    if cfg!(windows) && keys::holds_keys(&to.file_name().unwrap().to_string_lossy()) {
        owner_only(to);
    }
    Ok(())
}

/// Stops a node as its operator does and waits for it, at most ten seconds: with `SIGTERM`, which
/// it must have ended by. Windows asks no process gently that has no window: there it is ended.
pub fn stop(mut child: Child) {
    #[cfg(unix)]
    {
        let killed = Command::new("/bin/kill")
            .arg("-TERM")
            .arg(child.id().to_string())
            .status()
            .unwrap();
        assert!(killed.success());
    }
    #[cfg(not(unix))]
    child.kill().expect("the node is ended");
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        if let Some(status) = child.try_wait().unwrap() {
            #[cfg(unix)]
            {
                use std::os::unix::process::ExitStatusExt;
                assert_eq!(status.signal(), Some(15), "the node: {status:?}");
            }
            #[cfg(not(unix))]
            assert!(!status.success(), "the node: {status:?}");
            return;
        }
        if Instant::now() > deadline {
            let _ = child.kill();
            panic!("the node did not stop");
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

thread_local! {
    /// What reserves the ports of the case that this thread runs, until the thread ends.
    static RESERVED: RefCell<Vec<UdpSocket>> = const { RefCell::new(Vec::new()) };
}

/// The number `port` for one case among all test binaries, for as long as the answer is held, or
/// `None` where another has it: a UDP socket at that number, which no process here uses otherwise
/// and which the system gives back whatever becomes of the binary. That a port is free to listen on
/// does not tell that nobody has it: a case listens on some of its ports late, and on the one that
/// signals its caller to finish only at its end. Another binary's node listened there meanwhile, and
/// the caller took it for the signal (a full check of 2026-12-25).
pub fn reserve(port: u16) -> Option<UdpSocket> {
    UdpSocket::bind(("127.0.0.1", port)).ok()
}

/// `count` loopback ports free now, for the processes started next: drawn from 20000 to 31999,
/// below the ephemeral ranges of macOS (49152 on) and Linux (32768 on), whose ports a machine gives
/// to the outgoing connections its processes open. A port that binding port 0 chose and let go
/// lies in that range, and on a loaded machine another process's connection took one before the
/// node it was chosen for listened on it ("cannot listen", in a full check of 2026-12-17). Each
/// port drawn is bound once to see it free, and none is given out twice in this process, whose
/// cases run side by side; nor is one that a case of another process has ([`reserve`]).
pub fn free_ports(count: usize) -> Vec<u16> {
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicU64, Ordering};
    static GIVEN: Mutex<BTreeSet<u16>> = Mutex::new(BTreeSet::new());
    static DRAWS: AtomicU64 = AtomicU64::new(0);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_nanos() as u64);
    let seed = nanos ^ (u64::from(std::process::id()) << 32);
    let mut given = GIVEN
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let mut ports = Vec::with_capacity(count);
    for _ in 0..100_000 {
        if ports.len() == count {
            break;
        }
        // splitmix64 over the seed and the draw's number: a spread of ports, std alone (ADR-007)
        let mut x = seed.wrapping_add(
            DRAWS
                .fetch_add(1, Ordering::Relaxed)
                .wrapping_mul(0x9E37_79B9_7F4A_7C15),
        );
        x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        x ^= x >> 31;
        let port = 20_000 + (x % 12_000) as u16;
        if !given.contains(&port)
            && let Some(held) = reserve(port)
            && std::net::TcpListener::bind(("127.0.0.1", port)).is_ok()
        {
            RESERVED.with_borrow_mut(|all| all.push(held));
            given.insert(port);
            ports.push(port);
        }
    }
    assert_eq!(
        ports.len(),
        count,
        "free loopback ports from 20000 to 31999"
    );
    ports
}

/// A case's leave to run: a group is some five processes, each with a loop that polls, and a test
/// binary would start as many cases at once as the machine has cores. Under `scripts/check.sh`,
/// which runs the three binaries of this harness side by side, that came to 200 processes on 16
/// cores, a commit took 1.3 s, and waits of a minute ran out. So a quarter of the cores is how many
/// cases of a binary run at once, two at least; the others wait before they start anything.
struct Turn;

static RUNNING: (Mutex<usize>, Condvar) = (Mutex::new(0), Condvar::new());

impl Turn {
    fn take() -> Turn {
        let cores = std::thread::available_parallelism().map_or(1, usize::from);
        let most = (cores / 4).max(2);
        let mut running = RUNNING.0.lock().unwrap_or_else(PoisonError::into_inner);
        while *running >= most {
            running = RUNNING
                .1
                .wait(running)
                .unwrap_or_else(PoisonError::into_inner);
        }
        *running += 1;
        Turn
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        *RUNNING.0.lock().unwrap_or_else(PoisonError::into_inner) -= 1;
        RUNNING.1.notify_one();
    }
}

/// Runs a case of this module in a fresh scratch directory named after `name`. Its processes
/// listen on ports that `free_ports` chose, and such a port may be taken by another process before
/// the one it was chosen for listens on it: the test binaries run side by side, and a node builds
/// its image first (a full check of 2026-12-18 on a second build machine, a node's client port in
/// `staging_across_homes`). That process then ends saying it cannot listen, and the case fails. A
/// run that fails so runs again on fresh ports, in a fresh directory, at most three times in all;
/// a failure of any other kind is the case's own, and stands. Every run says at its end how long the
/// machine made it wait ([`waits`]).
pub fn with_fresh_ports_on_a_taken_port(name: &str, case: impl Fn(&Path)) {
    let _turn = Turn::take();
    for attempt in 1..=3 {
        let dir = scratch(name);
        let waits = waits::Waits::at(&dir.with_extension("waits"));
        let run = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| case(&dir)));
        println!("{}", waits.told(began()));
        drop(waits);
        let unsearched = keys::watched(&dir).is_some();
        let Err(failure) = run else {
            if unsearched {
                println!("the case did not look for keys in what it wrote (`case_ends`)");
            }
            return;
        };
        if attempt < 3 && errors(&dir).contains("cannot listen") {
            println!("a port was taken before its process listened; the case runs again");
            continue;
        }
        std::panic::resume_unwind(failure);
    }
}

/// Ports as a ManyTalk literal array, `#(7401 7402 7403)`.
pub fn literal(ports: &[u16]) -> String {
    let names: Vec<String> = ports.iter().map(u16::to_string).collect();
    format!("#({})", names.join(" "))
}

/// Sends every line that `child`, the process `name` under `dir`, writes on standard output to
/// `lines`, tagged with `tag`, and appends it to `<dir>/<name>.out`, received or not, behind the
/// seconds that the test binary has run by then ([`case_ends`]).
pub fn forward_lines(
    child: &mut Child,
    (dir, name, tag): (&Path, &str, usize),
    lines: &Sender<(usize, String)>,
) {
    began();
    let out = child.stdout.take().expect("piped standard output");
    let mut kept = OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join(format!("{name}.out")))
        .expect("a file for the lines");
    let lines = lines.clone();
    let reader = std::thread::spawn(move || {
        for line in std::io::BufReader::new(out).lines() {
            let Ok(line) = line else { break };
            let at = began().elapsed().as_secs_f64();
            writeln!(kept, "{at:9.3} {line}").expect("a line is kept");
            let _ = lines.send((tag, line));
        }
    });
    keys::reads(dir, reader);
}

/// When this test binary started its first process.
fn began() -> Instant {
    static BEGAN: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    *BEGAN.get_or_init(Instant::now)
}

/// Standard error of a process, appended to `<dir>/<name>.err` for the failure's message.
pub fn error_file(dir: &Path, name: &str) -> Stdio {
    let file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join(format!("{name}.err")))
        .expect("a file for standard error");
    Stdio::from(file)
}

/// The processes of a test, killed when it ends however it ends, so that none outlives it.
pub struct Processes(pub Vec<Option<Child>>);

impl Drop for Processes {
    fn drop(&mut self) {
        for child in self.0.iter_mut().flatten() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

/// The first line `wanted` accepts within `limit`, as `(tag, line)`; every line read is kept in
/// `seen`, for the failure's message.
pub fn wait_for_line(
    received: &Receiver<(usize, String)>,
    limit: Duration,
    seen: &mut Vec<String>,
    wanted: impl Fn(usize, &str) -> bool,
) -> Option<(usize, String)> {
    let deadline = Instant::now() + limit;
    loop {
        let left = deadline.checked_duration_since(Instant::now())?;
        let (tag, line) = received.recv_timeout(left).ok()?;
        seen.push(format!("{tag}: {line}"));
        if wanted(tag, &line) {
            return Some((tag, line));
        }
    }
}

/// The ports of a run: the nodes' peer ports and client ports, by node id, and the identity
/// authority's port.
pub type Ports<'a> = (&'a [u16], &'a [u16], u16);

/// Where a process listens, as `run --listen` and `--connect` and TESSERA's processes take it
/// (decision T70): a port of loopback, or an address with its port.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Port(u16),
    At(SocketAddr),
}

impl Place {
    /// As an argument of a command line: `7401`, `192.0.2.7:7401`, `[2001:db8::7]:7401`.
    pub fn argument(&self) -> String {
        match self {
            Place::Port(port) => port.to_string(),
            Place::At(address) => address.to_string(),
        }
    }

    /// As a ManyTalk literal: `7401`, `'192.0.2.7:7401'`.
    pub fn literal(&self) -> String {
        match self {
            Place::Port(port) => port.to_string(),
            Place::At(address) => format!("'{address}'"),
        }
    }
}

/// Places as a ManyTalk literal array, `#(7401 '192.0.2.7:7402')`.
pub fn literal_places(places: &[Place]) -> String {
    let names: Vec<String> = places.iter().map(Place::literal).collect();
    format!("#({})", names.join(" "))
}

/// `port` at `address`, or on loopback where none is given.
pub fn place(address: Option<IpAddr>, port: u16) -> Place {
    address.map_or(Place::Port(port), |address| {
        Place::At(SocketAddr::new(address, port))
    })
}

/// [`place`] for each of `ports`.
pub fn places(address: Option<IpAddr>, ports: &[u16]) -> Vec<Place> {
    ports.iter().map(|port| place(address, *port)).collect()
}

/// Where one process of a run finds the others: the nodes' places for their peers and for callers,
/// by node id, and the identity authority's. A node finds its own two among them, where it listens;
/// the others' may be a relay's, and differ from process to process ([`relay`]).
#[derive(Clone, Debug)]
pub struct Places {
    pub peers: Vec<Place>,
    pub clients: Vec<Place>,
    pub authority: Place,
}

impl Places {
    /// Everyone at its own port of loopback.
    pub fn direct(ports: Ports) -> Places {
        Places::at(None, ports)
    }

    /// Everyone at its own port of `address`, or of loopback where none is given.
    pub fn at(address: Option<IpAddr>, (peers, clients, authority): Ports) -> Places {
        Places {
            peers: places(address, peers),
            clients: places(address, clients),
            authority: place(address, authority),
        }
    }
}

/// How a node starts: with a gate run's scaled intervals (`scaled:`, `{ tickMicros. retireMicros.
/// inclusionLagMicros. certificationMicros }` as a literal array) or the profile's; with one home,
/// the example's stock, or the replicas of the deployment's homes that a literal array names
/// (`homes:`, `{ rootName. classNames }` each, TM5's slice 5i1); and, where told, dispatching its
/// outbox to the non-production journal's process on a port under an outbox quota
/// (`journal:port:outboxQuota:`, TM6's slice 6k2); with a gate run's bound on the channels of
/// callers (`callerChannels:`), and saying each event of its loop (`tellsEvents:`; TM7's slice 7z);
/// and making a backup of its group every so many seconds, of which it keeps so many
/// (`backsUpEvery:keeping:testing:`; TM9's slice 9g2); and from which file its group begins in a
/// later recovery lineage (`beginningFrom:`; slice 9g3).
#[derive(Clone, Copy, Default)]
pub struct Start<'a> {
    pub scaled: Option<&'a str>,
    pub homes: Option<&'a str>,
    pub dispatch: Option<(u16, u64)>,
    pub caller_channels: Option<u32>,
    pub events: bool,
    pub backups: Option<(u32, u32)>,
    pub beginning: Option<&'a str>,
    /// The soft limit on the files and connections that the process may have open.
    pub files: Option<u32>,
}

/// Starts the process of `machine` under `dir` on `eval`, granted the ports `connect`, its lines
/// tagged `tag` and its standard error kept (`error_file`).
pub fn start(
    deployed: &Deployed,
    dir: &Path,
    who: (&str, usize),
    connect: &[u16],
    eval: &str,
    lines: &Sender<(usize, String)>,
) -> Child {
    start_at(
        deployed,
        dir,
        who,
        (&[], &places(None, connect)),
        eval,
        lines,
    )
}

/// [`start`] with places in place of ports: `listen` are the process's own, of which those beyond
/// loopback are granted (`--listen`), and `connect` those it may connect to.
pub fn start_at(
    deployed: &Deployed,
    dir: &Path,
    (machine, tag): (&str, usize),
    (listen, connect): (&[Place], &[Place]),
    eval: &str,
    lines: &Sender<(usize, String)>,
) -> Child {
    let command = deployed.launch(dir, machine, &[]);
    start_from(command, dir, (machine, tag), (listen, connect), eval, lines)
}

/// [`start_at`] on `command`, which [`Deployed::launch`] made.
fn start_from(
    mut command: Command,
    dir: &Path,
    (machine, tag): (&str, usize),
    (listen, connect): (&[Place], &[Place]),
    eval: &str,
    lines: &Sender<(usize, String)>,
) -> Child {
    for place in listen {
        if let Place::At(address) = place {
            command.arg("--listen").arg(address.to_string());
        }
    }
    for place in connect {
        command.arg("--connect").arg(place.argument());
    }
    let mut child = spawned(
        command
            .args(["--eval", eval])
            .stdout(Stdio::piped())
            .stderr(error_file(dir, machine)),
    );
    forward_lines(&mut child, (dir, machine, tag), lines);
    child
}

/// Starts the identity authority's process (TM4's slice 4f4), listening on `port`, its lines tagged
/// `AUTHORITY`. Its journal is in its data directory, so that a restart replays it.
pub fn start_authority(
    deployed: &Deployed,
    dir: &Path,
    port: u16,
    lines: &Sender<(usize, String)>,
) -> Child {
    start_authority_at(deployed, dir, Place::Port(port), lines)
}

/// [`start_authority`] at a place.
pub fn start_authority_at(
    deployed: &Deployed,
    dir: &Path,
    place: Place,
    lines: &Sender<(usize, String)>,
) -> Child {
    let eval = format!("TesseraAuthorityMain runAuthority: {}", place.literal());
    let who = ("authority", AUTHORITY);
    start_at(deployed, dir, who, (&[place], &[]), &eval, lines)
}

/// Starts the non-production journal's process (TM6's slice 6k2; TESSERA §6.4.5 L1789), a test
/// journal and an idempotent test recipient, listening on `port`, its lines tagged `JOURNAL`; its
/// machine renews its credential at the authority's port. Its records are in its data directory, so
/// that a restart replays them.
pub fn start_journal(
    deployed: &Deployed,
    dir: &Path,
    (port, authority): (u16, u16),
    lines: &Sender<(usize, String)>,
) -> Child {
    let eval = format!(
        "TesseraJournalMain runJournal: {port} recipient: #idempotent authorityPort: {authority}"
    );
    start(
        deployed,
        dir,
        ("journal", JOURNAL),
        &[authority],
        &eval,
        lines,
    )
}

/// Starts node `id` (1 to 3) of the group, granted the other nodes' peer ports and the identity
/// authority's port (T32), and the journal's where it dispatches there; it gives the checker's
/// evidence (T27).
pub fn start_node(
    deployed: &Deployed,
    dir: &Path,
    id: usize,
    ports: Ports,
    how: Start,
    lines: &Sender<(usize, String)>,
) -> Child {
    start_node_at(deployed, dir, id, &Places::direct(ports), how, lines)
}

/// [`start_node`] where the node finds the others at `places`, listening itself at its own two.
pub fn start_node_at(
    deployed: &Deployed,
    dir: &Path,
    id: usize,
    places: &Places,
    how: Start,
    lines: &Sender<(usize, String)>,
) -> Child {
    let machine = format!("node-{id}");
    start_node_as(deployed, dir, (&machine, id), id, places, how, lines)
}

/// [`start_node_at`] over the directories of `machine`, its lines tagged `tag`.
pub fn start_node_as(
    deployed: &Deployed,
    dir: &Path,
    who: (&str, usize),
    id: usize,
    places: &Places,
    how: Start,
    lines: &Sender<(usize, String)>,
) -> Child {
    let mut connect: Vec<Place> = Vec::new();
    for (index, place) in places.peers.iter().enumerate() {
        if index + 1 != id {
            connect.push(*place);
        }
    }
    connect.push(places.authority);
    let mut eval = format!(
        "(TesseraNodeMain node: {id} peerPorts: {} clientPorts: {} authorityPort: {}) ",
        literal_places(&places.peers),
        literal_places(&places.clients),
        places.authority.literal(),
    );
    match how.homes {
        Some(homes) => eval.push_str(&format!("homes: {homes}")),
        None => eval.push_str("root: #TesseraStock classes: #(#TesseraStock)"),
    }
    if let Some(intervals) = how.scaled {
        eval.push_str(&format!("; scaled: {intervals}"));
    }
    if let Some((journal, quota)) = how.dispatch {
        connect.push(Place::Port(journal));
        eval.push_str(&format!(
            "; journal: 'journal' port: {journal} outboxQuota: {quota}"
        ));
    }
    if let Some(bound) = how.caller_channels {
        eval.push_str(&format!("; callerChannels: {bound}"));
    }
    if how.events {
        eval.push_str("; tellsEvents: true");
    }
    if let Some((seconds, count)) = how.backups {
        eval.push_str(&format!(
            "; backsUpEvery: {seconds} keeping: {count} testing: true"
        ));
    }
    if let Some(path) = how.beginning {
        eval.push_str(&format!("; beginningFrom: '{path}'"));
    }
    eval.push_str("; givesEvidence: true; run");
    start_from(
        deployed.launch_under(how.files, dir, who.0, &[]),
        dir,
        who,
        (&[places.peers[id - 1], places.clients[id - 1]], &connect),
        &eval,
        lines,
    )
}

/// Starts the caller's process on `eval`, its lines tagged 0, granted `connect`.
pub fn start_caller(
    deployed: &Deployed,
    dir: &Path,
    connect: &[u16],
    eval: &str,
    lines: &Sender<(usize, String)>,
) -> Child {
    start_caller_at(deployed, dir, &places(None, connect), eval, lines)
}

/// [`start_caller`] with places.
pub fn start_caller_at(
    deployed: &Deployed,
    dir: &Path,
    connect: &[Place],
    eval: &str,
    lines: &Sender<(usize, String)>,
) -> Child {
    start_at(deployed, dir, ("caller", 0), (&[], connect), eval, lines)
}

/// Every process's standard error under `dir` (`<name>.err`), for a failure's message: a node that
/// ended on an error says why there.
pub fn errors(dir: &Path) -> String {
    let mut names: Vec<PathBuf> = std::fs::read_dir(dir)
        .map(|entries| entries.flatten().map(|entry| entry.path()).collect())
        .unwrap_or_default();
    names.retain(|path| path.extension().is_some_and(|extension| extension == "err"));
    names.sort();
    names
        .iter()
        .map(|path| {
            let text = std::fs::read_to_string(path).unwrap_or_default();
            format!("--- {}\n{text}", path.display())
        })
        .collect()
}

/// What the process whose lines are tagged `tag` says once it is ready.
fn ready_line(tag: usize) -> String {
    match tag {
        AUTHORITY => "tessera authority ready".to_string(),
        JOURNAL => "tessera journal ready".to_string(),
        id => format!("tessera node {id} ready"),
    }
}

/// Waits until the processes whose lines are tagged `tags` have each said that they are ready, 300 s
/// at most, while all of `children`, those processes, run. A process that has ended says nothing
/// more, and one that cannot listen on its port ends at once: the wait is over then, so that
/// [`with_fresh_ports_on_a_taken_port`] tries other ports without waiting for the rest of the 300 s.
/// `next` answers the next line that comes within the time it is given. Otherwise why, with what
/// every process under `dir` wrote on standard error.
pub fn wait_for_starts(
    children: &mut [Option<Child>],
    tags: &[usize],
    dir: &Path,
    mut next: impl FnMut(Duration) -> Option<(usize, String)>,
) -> Result<(), String> {
    let deadline = Instant::now() + Duration::from_secs(300);
    let mut missing: BTreeSet<usize> = tags.iter().copied().collect();
    loop {
        if let Some((tag, line)) = next(Duration::from_millis(100))
            && line.trim() == ready_line(tag)
        {
            missing.remove(&tag);
        }
        if missing.is_empty() {
            return Ok(());
        }
        let ended = children.iter_mut().flatten().find_map(|child| {
            let status = child.try_wait().ok()??;
            Some(format!("process {} ended ({status})", child.id()))
        });
        let late = (Instant::now() > deadline).then(|| "300 s passed".to_string());
        if let Some(why) = ended.or(late) {
            let words: Vec<String> = missing.into_iter().map(ready_line).collect();
            return Err(format!(
                "{why} before \"{}\"\n{}",
                words.join("\", \""),
                errors(dir)
            ));
        }
    }
}

/// [`wait_for_starts`] over the lines of `received`, each kept in `seen`; a failure is the case's.
pub fn wait_until_ready(
    received: &Receiver<(usize, String)>,
    seen: &mut Vec<String>,
    children: &mut [Option<Child>],
    tags: &[usize],
    dir: &Path,
) {
    let next = |limit: Duration| wait_for_line(received, limit, seen, |_, _| true);
    if let Err(why) = wait_for_starts(children, tags, dir, next) {
        panic!("{why}\n{seen:#?}");
    }
}

/// The history the caller wrote, tagged 0 in `seen`, between a line `>>> tessera-history <name>`
/// and a line `<<< tessera-history`: its name and its lines.
pub fn caller_history(seen: &[String]) -> Option<(String, Vec<String>)> {
    let mut name = None;
    let mut lines = Vec::new();
    for entry in seen {
        let Some(line) = entry.strip_prefix("0: ") else {
            continue;
        };
        if let Some(rest) = line.strip_prefix(">>> tessera-history ") {
            name = Some(rest.trim().to_string());
            lines.clear();
        } else if line.trim() == "<<< tessera-history" {
            return name.map(|name| (name, lines));
        } else if name.is_some() {
            lines.push(line.to_string());
        }
    }
    None
}

/// The node id at the end of `line` after `prefix` (`committed at node 2`), checked to be one of
/// the group's three.
pub fn node_after(line: &str, prefix: &str) -> usize {
    let id: usize = line[prefix.len()..].trim().parse().expect("a node id");
    assert!((1..=3).contains(&id), "{line}");
    id
}

/// Kills node `id`'s process (`SIGKILL`: a crash) and waits for its end.
pub fn kill_node(processes: &mut Processes, id: usize) {
    kill_slot(processes, id - 1);
}

/// Kills the process in `slot` (`SIGKILL`: a crash) and waits for its end: the nodes are in slots 0
/// to 2, the identity authority in slot 3, the drain case's journal in slot 4.
pub fn kill_slot(processes: &mut Processes, slot: usize) {
    let mut ended = processes.0[slot].take().expect("the process runs");
    ended.kill().expect("SIGKILL");
    ended.wait().expect("the process ends");
}

/// Restarts node `id` over its data directory and waits until it says it is ready.
pub fn restart_node(
    run: (&Deployed, &Path),
    id: usize,
    places: &Places,
    processes: &mut Processes,
    lines: &Sender<(usize, String)>,
    received: &Receiver<(usize, String)>,
    seen: &mut Vec<String>,
) {
    let (deployed, dir) = run;
    let child = start_node_at(deployed, dir, id, places, Start::default(), lines);
    processes.0[id - 1] = Some(child);
    wait_until_ready(received, seen, &mut processes.0[id - 1..id], &[id], dir);
}

/// The lines of a run, each with the moment the harness received it: the clock of the phased
/// case, whose processes keep clocks of their own.
pub struct Timed {
    pub received: Receiver<(usize, String)>,
    pub lines: Vec<(Instant, usize, String)>,
}

impl Timed {
    /// Reads lines until `wanted` accepts one or `limit` passes: when that line came and whose it
    /// is.
    pub fn wait_for(
        &mut self,
        limit: Duration,
        wanted: impl Fn(usize, &str) -> bool,
    ) -> Option<(Instant, usize)> {
        let deadline = Instant::now() + limit;
        loop {
            let left = deadline.checked_duration_since(Instant::now())?;
            let (tag, line) = self.received.recv_timeout(left).ok()?;
            let at = Instant::now();
            let found = wanted(tag, &line);
            self.lines.push((at, tag, line));
            if found {
                return Some((at, tag));
            }
        }
    }

    /// Reads every line that comes within `limit`.
    pub fn drain(&mut self, limit: Duration) {
        let _ = self.wait_for(limit, |_, _| false);
    }

    /// When the caller (tag 0) wrote a line beginning with `prefix`, from `from` to `to`.
    pub fn caller(&self, prefix: &str, from: Instant, to: Instant) -> Vec<Instant> {
        self.lines
            .iter()
            .filter(|(at, tag, line)| {
                *tag == 0 && line.starts_with(prefix) && *at >= from && *at <= to
            })
            .map(|(at, _, _)| *at)
            .collect()
    }

    /// The numbers of the sessions the caller was issued from `from` to `to` (`session <ms> <id>`).
    pub fn sessions(&self, from: Instant, to: Instant) -> Vec<u64> {
        self.lines
            .iter()
            .filter(|(at, tag, _)| *tag == 0 && *at >= from && *at <= to)
            .filter_map(|(_, _, line)| line.strip_prefix("session "))
            .filter_map(|rest| rest.split_whitespace().nth(1)?.parse().ok())
            .collect()
    }

    /// The last lines of the run, for a failure's message.
    pub fn tail(&self) -> String {
        let from = self.lines.len().saturating_sub(120);
        self.lines[from..]
            .iter()
            .map(|(_, tag, line)| format!("{tag}: {line}\n"))
            .collect()
    }

    /// Waits until the processes `children`, whose lines are tagged `tags`, say that they are ready
    /// ([`wait_for_starts`]): when the last one did.
    pub fn ready(&mut self, children: &mut [Option<Child>], tags: &[usize], dir: &Path) -> Instant {
        let mut last = Instant::now();
        let started = wait_for_starts(children, tags, dir, |limit| {
            let (at, tag) = self.wait_for(limit, |_, _| true)?;
            last = at;
            let (.., line) = self.lines.last()?;
            Some((tag, line.clone()))
        });
        if let Err(why) = started {
            panic!("{why}\n{}", self.tail());
        }
        last
    }

    /// What the processes said in the longest time between two of the caller's lines that begin with
    /// `prefix`, from `from` until now, and in the second before it, each line with its time from the
    /// gap's beginning.
    pub fn at_longest_gap(&self, prefix: &str, from: Instant) -> String {
        let now = Instant::now();
        let mut moments = vec![from];
        moments.extend(self.caller(prefix, from, now));
        let gap = |pair: &[Instant]| pair[1] - pair[0];
        let Some(pair) = moments.windows(2).max_by_key(|pair| gap(pair)) else {
            return "no commits".to_string();
        };
        let mut told = format!("the longest time between two commits, {:?}:\n", gap(pair));
        for (at, tag, line) in &self.lines {
            if *at + Duration::from_secs(1) >= pair[0] && *at <= pair[1] {
                let since = if *at < pair[0] {
                    -(pair[0] - *at).as_secs_f64()
                } else {
                    (*at - pair[0]).as_secs_f64()
                };
                told.push_str(&format!("  {since:+.3} s {tag}: {line}\n"));
            }
        }
        told
    }

    /// When the group's nodes told of a leader that was elected.
    pub fn elections(&self) -> Vec<Instant> {
        let elected = |(_, _, line): &&(Instant, usize, String)| line.contains(" ms: leader ");
        self.lines
            .iter()
            .filter(elected)
            .map(|(at, ..)| *at)
            .collect()
    }

    /// Waits for the caller's next commit: when.
    pub fn next_commit(&mut self, limit: Duration) -> Option<Instant> {
        self.wait_for(limit, |tag, line| tag == 0 && line.starts_with("commit "))
            .map(|(at, _)| at)
    }
}

/// The longest time between two of `moments`, `from` and `to` counted as moments too.
pub fn longest_gap(from: Instant, moments: &[Instant], to: Instant) -> Duration {
    let mut all = vec![from];
    all.extend_from_slice(moments);
    all.push(to);
    all.windows(2)
        .map(|pair| pair[1].saturating_duration_since(pair[0]))
        .max()
        .unwrap_or_default()
}

/// Why a group did not go on from `from` to `to`, where it committed at `commits` and elected a leader at
/// `elections`, or `None`: `bare` without a commit is a standstill, and ten seconds more for each election
/// within it or up to five seconds before, three at the most (four until somebody stands, and the caller's
/// own wait for the one that led); and the lead changes once in ten seconds at most, and once more.
pub fn standstill(
    (from, to): (Instant, Instant),
    commits: &[Instant],
    elections: &[Instant],
    bare: Duration,
) -> Option<String> {
    let moments = [&[from], commits, &[to]].concat();
    for two in moments.windows(2) {
        let near = |at: &&Instant| **at + Duration::from_secs(5) >= two[0] && **at <= two[1];
        let within = u32::try_from(elections.iter().filter(near).count()).expect("a few elections");
        let gap = two[1] - two[0];
        if gap >= bare + Duration::from_secs(10) * within.min(3) {
            return Some(format!(
                "{gap:?} without a commit, {within} elections about it"
            ));
        }
    }
    let later = elections.iter().filter(|at| **at >= from).count();
    let allowed = (to - from).as_secs() / 10 + 1;
    (later as u64 > allowed).then(|| format!("{later} elections in {:?}", to - from))
}

/// One process of `machine` under `dir`, granted the authority's port, that evaluates `eval`: what
/// it answered.
pub fn ask_authority(
    deployed: &Deployed,
    dir: &Path,
    machine: &str,
    authority: u16,
    eval: &str,
) -> String {
    answer_of(
        machine,
        &asked_over(deployed, dir, machine, &[authority], eval),
    )
}

/// One process of `machine` under `dir`, granted `ports`, that evaluates `eval`, once it has ended.
pub fn asked_over(
    deployed: &Deployed,
    dir: &Path,
    machine: &str,
    ports: &[u16],
    eval: &str,
) -> Output {
    let ports: Vec<String> = ports.iter().map(u16::to_string).collect();
    let mut more = Vec::new();
    for port in &ports {
        more.extend(["--connect", port.as_str()]);
    }
    more.extend(["--eval", eval]);
    output_of(&mut deployed.launch(dir, machine, &more))
}
