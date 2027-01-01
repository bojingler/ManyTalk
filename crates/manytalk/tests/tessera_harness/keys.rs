//! Keys are not state (TESSERA §7.10; §6.5.3, 'Keys are not home state'): what the runtime keeps
//! apart, private keys and secrets, stands nowhere that a run writes. The harness, which plays every
//! machine's administrator, can read their files; at the end of a case it looks for each of them in
//! everything else the case left ([`case_ends`]).
//!
//! A key pair that is made in a run may be gone at its end, so a thread reads the directories of keys
//! and of secrets as long as the case runs ([`Watch`]), [`LOOK`] after it ended the look before. One
//! that came and went between two looks is missed, and on a machine under load they are further apart
//! than that: each case says what its longest time between two looks was. A watch that ended early is
//! an error. The keys of the connections (§6.5.4) are in no file and no harness can know them.
//!
//! What is looked for is each stretch of [`PIECE`] bytes of a private part, so that a whole key, one
//! half of a composite pair and one that a file's structure cuts in two are found alike: as it is, in
//! hexadecimal digits, in base64 and as `ByteArray` prints itself. The public part of a root's
//! private key is not looked for. Nothing here prints a key: a find names the key's file, the form,
//! the file it was found in and where.
//! Standard library only (ADR-007).

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use super::Deployed;

/// How long the directories of keys are left alone between two looks while a case runs.
const LOOK: Duration = Duration::from_millis(50);

/// The length of what is looked for.
const PIECE: usize = 16;

/// The private parts found so far, each with the name of its file (`node-1-keys/node-1`).
pub type Found = BTreeSet<(String, Vec<u8>)>;

/// The private part in the bytes of a key's or a secret's file (`mt_trust::keys`: a magic of eight
/// bytes, a version, a kind, a length, the key and a checksum of 48); `None` for another file.
pub fn private_part(file: &[u8]) -> Option<Vec<u8>> {
    const HEAD: usize = 12;
    const CHECKSUM: usize = 48;
    if file.len() < HEAD + CHECKSUM || &file[..8] != b"MT-TRUST" {
        return None;
    }
    let length = usize::from(u16::from_be_bytes([file[10], file[11]]));
    let key = file.get(HEAD..file.len() - CHECKSUM)?;
    assert_eq!(
        key.len(),
        length,
        "a key's file as `mt_trust::keys` writes it"
    );
    match file[9] {
        // A composite pair, two seeds; a root's, whose second half is its public key; a secret.
        1 | 3 => Some(key.to_vec()),
        2 => Some(key[..length / 2].to_vec()),
        kind => panic!("a key's file of the unknown kind {kind}"),
    }
}

/// Adds the private parts in the directories of keys and secrets under `dir` to `found`.
fn collect(dir: &Path, found: &mut Found) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let machine = entry.file_name().to_string_lossy().into_owned();
        if !holds_keys(&machine) {
            continue;
        }
        let Ok(files) = std::fs::read_dir(entry.path()) else {
            continue;
        };
        for file in files.flatten() {
            // One that goes while it is read is found at another look, or was found before.
            if let Some(key) = std::fs::read(file.path())
                .ok()
                .and_then(|it| private_part(&it))
            {
                found.insert((
                    format!("{machine}/{}", file.file_name().to_string_lossy()),
                    key,
                ));
            }
        }
    }
}

/// Whether the runtime keeps a machine's keys or its secrets in the directory of that name.
pub fn holds_keys(name: &str) -> bool {
    name.ends_with("-keys") || name.ends_with("-secrets")
}

/// The looks that a watch took.
#[derive(Default)]
struct Looks {
    /// How many ended.
    count: u64,
    /// When the last one began, and the longest time between the beginnings of two.
    last: Option<Instant>,
    longest: Duration,
}

/// A thread that reads the directories of keys under a case's directory until it is dropped.
struct Watch {
    found: Arc<Mutex<Found>>,
    looks: Arc<Mutex<Looks>>,
    over: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
    /// The threads that keep the lines of the case's processes, each until its process ends.
    readers: Vec<JoinHandle<()>>,
}

impl Watch {
    fn over(dir: &Path) -> Watch {
        let mut watch = Watch {
            found: Arc::default(),
            looks: Arc::default(),
            over: Arc::default(),
            thread: None,
            readers: Vec::new(),
        };
        let (dir, found) = (dir.to_path_buf(), Arc::clone(&watch.found));
        let (looks, over) = (Arc::clone(&watch.looks), Arc::clone(&watch.over));
        watch.thread = Some(std::thread::spawn(move || {
            while !over.load(SeqCst) {
                let begun = Instant::now();
                collect(
                    &dir,
                    &mut found.lock().unwrap_or_else(PoisonError::into_inner),
                );
                let mut looks = looks.lock().unwrap_or_else(PoisonError::into_inner);
                if let Some(last) = looks.last.replace(begun) {
                    looks.longest = looks.longest.max(begun - last);
                }
                looks.count += 1;
                drop(looks);
                std::thread::sleep(LOOK);
            }
        }));
        watch
    }

    /// How many looks have ended, and the longest time between two, this moment's among them. The
    /// thread ends with the watch and not before: what came after that nobody would have seen.
    fn looks(&self) -> (u64, Duration) {
        let thread = self.thread.as_ref().expect("the watch's thread");
        assert!(!thread.is_finished(), "the watch over the keys ended early");
        let looks = self.looks.lock().unwrap_or_else(PoisonError::into_inner);
        let now = looks.last.map_or(Duration::ZERO, |last| last.elapsed());
        (looks.count, looks.longest.max(now))
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        self.over.store(true, SeqCst);
    }
}

/// The watches of the cases that run, by their directories.
static WATCHED: Mutex<BTreeMap<PathBuf, Watch>> = Mutex::new(BTreeMap::new());

/// From now on the directories of keys under `dir` are read (`Deployed::equip`).
pub fn watch(dir: &Path) {
    let mut watched = WATCHED.lock().unwrap_or_else(PoisonError::into_inner);
    watched
        .entry(dir.to_path_buf())
        .or_insert_with(|| Watch::over(dir));
}

/// Waits for a look at the directories of keys under `dir` that began after this call.
pub fn looked_again(dir: &Path) {
    let count = || {
        let watched = WATCHED.lock().unwrap_or_else(PoisonError::into_inner);
        watched.get(dir).expect("the case was equipped").looks().0
    };
    // One may be under way, and may have passed what is there by now.
    let (until, start) = (count() + 2, Instant::now());
    while count() < until {
        assert!(
            start.elapsed() < Duration::from_secs(120),
            "nobody looked at the keys for two minutes"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// `reader` keeps the lines of a process of the case under `dir`.
pub fn reads(dir: &Path, reader: JoinHandle<()>) {
    let mut watched = WATCHED.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(watch) = watched.get_mut(dir) {
        watch.readers.push(reader);
    }
}

/// Ends the watch over `dir`, if there is one: what it found, and what is there now.
pub fn watched(dir: &Path) -> Option<Found> {
    end_watch(dir).map(|watch| all_found(&watch, dir).0)
}

/// [`watched`], and what the deployment itself holds, the root's among it.
pub fn all_keys(deployed: &Deployed, dir: &Path) -> Found {
    let mut found = watched(dir).expect("the case was equipped");
    collect(&deployed.dir, &mut found);
    found
}

fn end_watch(dir: &Path) -> Option<Watch> {
    let mut watched = WATCHED.lock().unwrap_or_else(PoisonError::into_inner);
    watched.remove(dir)
}

/// What a watch found and what is there now, and the longest time between two looks.
fn all_found(watch: &Watch, dir: &Path) -> (Found, Duration) {
    let (_, longest) = watch.looks();
    let mut found = watch
        .found
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    collect(dir, &mut found);
    (found, longest)
}

/// The end of a case whose processes have ended: no private key and no secret of its machines, nor
/// of the deployment's own, stands in a file that the case left under `dir` nor in the deployment's,
/// the image among them, but in the directories of keys and secrets; and `dir` goes. Where
/// `TESSERA_KEEP_LINES` names a directory, what the processes wrote is kept there under the name of
/// `dir`, for whoever asks what a run was doing at some moment.
pub fn case_ends(deployed: &Deployed, dir: &Path) {
    let watch = end_watch(dir).expect("the case was equipped, and ends once");
    let start = Instant::now();
    while !watch.readers.iter().all(JoinHandle::is_finished) {
        let waited = start.elapsed();
        assert!(
            waited < Duration::from_secs(10),
            "a process outlives its case"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
    let (mut found, longest) = all_found(&watch, dir);
    collect(&deployed.dir, &mut found);
    drop(watch);
    let start = Instant::now();
    let search = Search::of(&found);
    let mut looked = Looked::default();
    for tree in [dir, deployed.dir.as_path()] {
        search.look_in(tree, tree, &mut looked);
    }
    assert!(
        looked.finds.is_empty(),
        "private keys or secrets stand in what the case wrote (§7.10): {:#?}",
        looked.finds
    );
    println!(
        "keys are not state: none of {} private keys and secrets in {} files, {} KiB ({} ms; \
         at most {} ms between two looks at the keys)",
        search.keys,
        looked.files,
        looked.bytes / 1024,
        start.elapsed().as_millis(),
        longest.as_millis()
    );
    if let Some(keep) = std::env::var_os("TESSERA_KEEP_LINES") {
        let to = Path::new(&keep).join(dir.file_name().unwrap());
        std::fs::create_dir_all(&to).expect("a directory for the lines");
        for path in std::fs::read_dir(dir)
            .expect("the case's directory")
            .flatten()
        {
            let path = path.path();
            if path
                .extension()
                .is_some_and(|kind| kind == "out" || kind == "err")
            {
                std::fs::copy(&path, to.join(path.file_name().unwrap())).expect("lines kept");
            }
        }
    }
    let _ = std::fs::remove_dir_all(dir);
}

/// The forms in which a stretch of a key could have been written down.
pub const FORMS: [&str; 4] = [
    "bytes",
    "hexadecimal",
    "base64",
    "a ByteArray's print string",
];

/// `bytes` in one of the [`FORMS`], as a writer would write them: hexadecimal in small digits.
pub fn written(bytes: &[u8], form: &str) -> Vec<u8> {
    match form {
        "bytes" => bytes.to_vec(),
        "hexadecimal" => hexadecimal(bytes).into_bytes(),
        "base64" => base64(bytes, b"+/").into_bytes(),
        "a ByteArray's print string" => decimal(bytes).into_bytes(),
        other => panic!("no form {other}"),
    }
}

fn hexadecimal(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn decimal(bytes: &[u8]) -> String {
    let numbers: Vec<String> = bytes.iter().map(u8::to_string).collect();
    numbers.join(" ")
}

/// RFC 4648's base64, `last` its two last characters, without padding.
fn base64(bytes: &[u8], last: &[u8; 2]) -> String {
    let digit = |value: u32| match value {
        0..=25 => b'A' + value as u8,
        26..=51 => b'a' + (value - 26) as u8,
        52..=61 => b'0' + (value - 52) as u8,
        _ => last[value as usize - 62],
    };
    let mut text = String::new();
    for group in bytes.chunks(3) {
        let bits = (0..3).fold(0u32, |bits, at| {
            bits << 8 | u32::from(group.get(at).copied().unwrap_or(0))
        });
        for at in 0..=group.len() {
            text.push(digit(bits >> (18 - 6 * at) & 63) as char);
        }
    }
    text
}

/// What was looked through, and the finds.
#[derive(Default)]
pub struct Looked {
    pub files: usize,
    pub bytes: u64,
    pub finds: Vec<String>,
}

/// Every form of every piece of the keys looked for.
pub struct Search {
    /// How many keys and secrets, each counted once wherever it is kept.
    pub keys: usize,
    /// By its first two bytes, where a needle begins: the numbers of those that do.
    beginning: Vec<Vec<u32>>,
    /// The needles, each with its key's file and its form.
    needles: Vec<(Vec<u8>, String, &'static str)>,
}

impl Search {
    pub fn of(found: &Found) -> Search {
        let mut search = Search {
            keys: found
                .iter()
                .map(|(_, key)| key)
                .collect::<BTreeSet<_>>()
                .len(),
            beginning: vec![Vec::new(); 1 << 16],
            needles: Vec::new(),
        };
        assert!(search.keys > 0, "a case has keys to look for");
        for (name, key) in found {
            assert!(key.len() >= 32 && key.len() % PIECE == 0, "a key of {name}");
            for piece in key.chunks(PIECE) {
                search.add(piece.to_vec(), name, FORMS[0]);
                let digits = hexadecimal(piece);
                search.add(digits.to_uppercase().into_bytes(), name, FORMS[1]);
                search.add(digits.into_bytes(), name, FORMS[1]);
                // Base64 writes three bytes at a time, and the piece begins at any of the three.
                for skipped in 0..3 {
                    let whole = (PIECE - skipped) / 3 * 3;
                    for last in [b"+/", b"-_"] {
                        let text = base64(&piece[skipped..skipped + whole], last);
                        search.add(text.into_bytes(), name, FORMS[2]);
                    }
                }
                search.add(decimal(piece).into_bytes(), name, FORMS[3]);
            }
        }
        search
    }

    fn add(&mut self, needle: Vec<u8>, name: &str, form: &'static str) {
        let first = usize::from(u16::from_be_bytes([needle[0], needle[1]]));
        self.beginning[first].push(self.needles.len() as u32);
        self.needles.push((needle, name.to_string(), form));
    }

    /// Looks through every file under `tree`, its parts named from `root`, but the directories of
    /// keys and of secrets.
    pub fn look_in(&self, root: &Path, tree: &Path, looked: &mut Looked) {
        for entry in std::fs::read_dir(tree).expect("a directory to look through") {
            let path = entry.expect("an entry").path();
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            if path.is_dir() {
                if !holds_keys(&name) {
                    self.look_in(root, &path, looked);
                }
                continue;
            }
            let bytes = std::fs::read(&path).expect("a file to look through");
            looked.files += 1;
            looked.bytes += bytes.len() as u64;
            let named = path.strip_prefix(root).unwrap_or(&path).display();
            for (at, key, form) in self.look_at(&bytes) {
                let find = format!("{key} as {form} in {named} at {at}");
                looked.finds.push(find);
            }
        }
    }

    /// Where a needle begins in `bytes`: the place, its key's file and its form.
    pub fn look_at(&self, bytes: &[u8]) -> Vec<(usize, &str, &'static str)> {
        let mut finds = Vec::new();
        for (at, pair) in bytes.windows(2).enumerate() {
            for number in &self.beginning[usize::from(pair[0]) << 8 | usize::from(pair[1])] {
                let (needle, name, form) = &self.needles[*number as usize];
                if bytes[at..].starts_with(needle) {
                    finds.push((at, name.as_str(), *form));
                }
            }
        }
        finds
    }
}
