//! The change journal's content store (ADR-035 J.3): what the source files of the kept units hold,
//! each content once, under the SHA-256 of its bytes.
//!
//! # Two forms
//!
//! | In `store/` | What |
//! |---|---|
//! | `<sha256>` | one content, a file of its own: where a single one is new, as with nearly every save |
//! | `pack-<sha256>` | many contents in one file: where several are new at once, as at a project's first start. Its name is the hash of the hashes in it |
//!
//! A pack is there for what the disk has to do. A content has to be on the device before anything says that the
//! store holds it, and with a file for each that took a forced write for each: 20,000 source files took 90
//! seconds on a Mac, before the first call was answered. A pack is forced once, however many contents it
//! has. It also makes one file where there were 20,000.
//!
//! A pack is a line `ManyTalk pack 1`, and then for each content a line with its hash and its length in
//! bytes, the bytes, and a line feed.
//!
//! # What counts as held
//!
//! Only what was read and has its hash. That is asked once for each content and process, not for every
//! unit: a power cut, a full disk or a person may have left anything here, and a name proves nothing. Each content of a pack counts
//! by itself: of a pack that is torn or was changed, what is whole counts, as far as its lines read. The rest is not
//! held, and is written anew with the next snapshot that needs it. When a content is used its bytes are checked
//! once more, for they may have changed since.
//!
//! # What is never removed
//!
//! What can't be read: a pack or a directory with no permission or a fault of the disk, or a pack of a later
//! version. It may hold what nothing else does, and may be read the next time. Nor is a pack that is torn or
//! changed, as long as some content is missing that a kept unit names: it may be in there, and a person may
//! get it out. Each start names what it could not read ([`Store::unread`]).

use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::SystemTime;

use mt_boot::sha256::{hex, sha256};

use super::read::is_hash;
use super::{MAX_FILE, read_limited, write_private};

/// What a pack's name begins with.
const PACK: &str = "pack-";
/// A pack's first line.
const HEAD: &[u8] = b"ManyTalk pack 1\n";
/// How many bytes of contents a snapshot gathers before it puts them into a pack, which is in memory whole
/// when it is written and when it is read.
pub(crate) const PACK_BYTES: usize = 64 << 20;

/// Where a pack has a content.
#[derive(Clone, Debug)]
struct Place {
    pack: String,
    offset: u64,
    length: usize,
}

/// A pack as it was when it was read.
#[derive(Clone, Debug)]
struct Pack {
    length: u64,
    modified: Option<SystemTime>,
    /// Whether all of it was read: nothing torn, nothing changed.
    is_whole: bool,
    /// Why it could not be read, or not to its end.
    unread: Option<String>,
}

#[derive(Debug, Default)]
struct State {
    packs: BTreeMap<String, Pack>,
    /// The contents of the packs that have their hashes.
    places: BTreeMap<String, Place>,
    /// The contents in files of their own that were read and have their hashes.
    checked: BTreeSet<String>,
    /// Why the directory could not be listed.
    unlisted: Option<String>,
}

/// The store in one directory.
#[derive(Debug)]
pub(crate) struct Store {
    dir: PathBuf,
    state: Mutex<State>,
}

impl Store {
    /// The store in `dir`, of which nothing is read yet.
    pub(crate) fn new(dir: PathBuf) -> Store {
        Store {
            dir,
            state: Mutex::default(),
        }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Reads the packs that are new or other than they were, and forgets those that are gone. Once before a
    /// snapshot, and where a content is looked for in vain.
    pub(crate) fn refresh(&self) {
        let mut state = self.state();
        state.unlisted = None;
        let mut there = BTreeSet::new();
        let entries = fs::read_dir(&self.dir).and_then(Iterator::collect::<Result<Vec<_>, _>>);
        let entries = match entries {
            Ok(entries) => entries,
            Err(error) => {
                // What is known of the packs stays: nothing says that they are gone.
                state.unlisted = Some(error.to_string());
                return;
            }
        };
        for entry in entries {
            let name = entry.file_name().to_string_lossy().into_owned();
            if !name.strip_prefix(PACK).is_some_and(is_hash) {
                continue;
            }
            there.insert(name.clone());
            let (length, modified, read) = match fs::symlink_metadata(entry.path()) {
                Ok(meta) if meta.file_type().is_file() => {
                    let modified = meta.modified().ok();
                    if (state.packs.get(&name)).is_some_and(|pack| {
                        pack.length == meta.len()
                            && pack.modified == modified
                            && pack.unread.is_none()
                    }) {
                        continue;
                    }
                    let read = contents_of(&entry.path(), meta.len());
                    (meta.len(), modified, read)
                }
                Ok(_) => (0, None, Contents::unread("it is no file".to_string())),
                Err(error) => (0, None, Contents::unread(error.to_string())),
            };
            state.places.retain(|_, place| place.pack != name);
            for (hash, offset, length) in read.contents {
                let pack = name.clone();
                state.places.entry(hash).or_insert(Place {
                    pack,
                    offset,
                    length,
                });
            }
            let pack = Pack {
                length,
                modified,
                is_whole: read.is_whole,
                unread: read.unread,
            };
            state.packs.insert(name, pack);
        }
        state.packs.retain(|name, _| there.contains(name));
        state.places.retain(|_, place| there.contains(&place.pack));
    }

    /// What of the store could not be read at the last [`refresh`](Self::refresh), a sentence for each.
    pub(crate) fn unread(&self) -> Vec<String> {
        let state = self.state();
        let unlisted = state.unlisted.iter().map(|why| {
            format!(
                "the change journal's store, {}, could not be listed ({why}): what it holds is not known, and nothing of it is removed",
                self.dir.display()
            )
        });
        let packs = state.packs.iter().filter_map(|(name, pack)| {
            let path = self.dir.join(name);
            match &pack.unread {
                Some(why) => Some(format!(
                    "{} could not be read ({why}): it stays, and what it alone holds can't be put back until it can be read again",
                    path.display()
                )),
                None if !pack.is_whole => Some(format!(
                    "{} is torn or was changed: what is whole in it is used, and it stays as long as a kept unit names something that is missing",
                    path.display()
                )),
                None => None,
            }
        });
        unlisted.chain(packs).collect()
    }

    /// Whether the store holds the content `hash`, whole. Of the packs as they were at the last
    /// [`refresh`](Self::refresh).
    pub(crate) fn holds(&self, hash: &str) -> bool {
        let path = self.dir.join(hash);
        let is_file = fs::symlink_metadata(&path).is_ok_and(|meta| meta.file_type().is_file());
        let mut state = self.state();
        if is_file {
            if state.checked.contains(hash) {
                return true;
            }
            if own_file(&path, hash).is_ok() {
                state.checked.insert(hash.to_string());
                return true;
            }
        }
        state.checked.remove(hash);
        state.places.contains_key(hash)
    }

    /// Puts `contents`, each with the hash of its bytes, into the store, which holds none of them. They are on
    /// the device when this returns.
    pub(crate) fn put(&self, contents: &[(String, Vec<u8>)]) -> Result<(), String> {
        self.put_named(contents).map(|_| ())
    }

    /// [`put`](Self::put), and the name of the pack, if it took one.
    fn put_named(&self, contents: &[(String, Vec<u8>)]) -> Result<Option<String>, String> {
        let (hash, bytes) = match contents {
            [] => return Ok(None),
            [(hash, bytes)] => (hash, bytes),
            _ => return self.put_pack(contents).map(Some),
        };
        let path = self.dir.join(hash);
        match fs::symlink_metadata(&path) {
            Ok(meta) if !meta.file_type().is_file() => {
                return Err("the store holds something that is no file under that hash".to_string());
            }
            _ => write_private(&path, bytes)?,
        }
        self.state().checked.insert(hash.clone());
        Ok(None)
    }

    fn put_pack(&self, contents: &[(String, Vec<u8>)]) -> Result<String, String> {
        let mut text = HEAD.to_vec();
        let mut hashes = Vec::new();
        let mut places = Vec::new();
        for (hash, bytes) in contents {
            text.extend_from_slice(format!("{hash} {}\n", bytes.len()).as_bytes());
            places.push((hash, text.len() as u64, bytes.len()));
            text.extend_from_slice(bytes);
            text.push(b'\n');
            hashes.extend_from_slice(hash.as_bytes());
        }
        let name = format!("{PACK}{}", hex(&sha256(&hashes)));
        let path = self.dir.join(&name);
        write_private(&path, &text)?;
        // So many contents hang on this one name that the directory is forced too, where a system can.
        #[cfg(unix)]
        if let Ok(dir) = File::open(&self.dir) {
            let _ = super::force(&dir);
        }
        let meta = fs::symlink_metadata(&path).map_err(|error| error.to_string())?;
        let mut state = self.state();
        for (hash, offset, length) in places {
            let pack = name.clone();
            state.places.insert(
                hash.clone(),
                Place {
                    pack,
                    offset,
                    length,
                },
            );
        }
        state.packs.insert(
            name.clone(),
            Pack {
                length: meta.len(),
                modified: meta.modified().ok(),
                is_whole: true,
                unread: None,
            },
        );
        Ok(name)
    }

    /// The bytes of the content `hash`, checked against it (J.3: a store file is untrusted too).
    pub(crate) fn get(&self, hash: &str) -> Result<Vec<u8>, String> {
        let own = own_file(&self.dir.join(hash), hash);
        if own.is_ok() {
            return own;
        }
        let mut packed = self.packed(hash);
        if packed.is_none() {
            self.refresh();
            packed = self.packed(hash);
        }
        packed.unwrap_or(own)
    }

    /// The content `hash` as a pack has it, if one has.
    fn packed(&self, hash: &str) -> Option<Result<Vec<u8>, String>> {
        let place = self.state().places.get(hash).cloned()?;
        let read = || -> std::io::Result<Vec<u8>> {
            let mut file = File::open(self.dir.join(&place.pack))?;
            file.seek(SeekFrom::Start(place.offset))?;
            let mut bytes = vec![0; place.length];
            file.read_exact(&mut bytes)?;
            Ok(bytes)
        };
        Some(match read() {
            Ok(bytes) if hex(&sha256(&bytes)) == hash => Ok(bytes),
            Ok(_) => Err(format!(
                "the store's copy {hash} in {} does not match its hash",
                place.pack
            )),
            Err(error) => Err(format!(
                "the store's copy {hash} in {}: {error}",
                place.pack
            )),
        })
    }

    /// Removes the contents that are not among `named`, and what a write that did not end left here. A pack of
    /// which a part is still named is written anew with that part, and removed once that is on the device; if
    /// that fails it stays as it is. So does what can't be read, and a pack that is not whole while anything is
    /// missing that is named (the module's documentation).
    ///
    /// Relies on the lock (the journal's documentation, item 7): nobody else writes here.
    pub(crate) fn collect(&self, named: &BTreeSet<String>) {
        let mut own = BTreeSet::new();
        for entry in fs::read_dir(&self.dir).into_iter().flatten().flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let is_left = name.starts_with('.') && name.contains(".writing-");
            if is_left || is_hash(&name) && !named.contains(&name) {
                let _ = fs::remove_file(entry.path());
                self.state().checked.remove(&name);
            } else if is_hash(&name) {
                own.insert(name);
            }
        }
        self.refresh();
        let (packs, places, is_listed) = {
            let state = self.state();
            (
                state.packs.clone(),
                state.places.clone(),
                state.unlisted.is_none(),
            )
        };
        // Asked for only where a pack is hurt: it reads every file of the store once.
        let is_hurt = (packs.values()).any(|pack| !pack.is_whole && pack.unread.is_none());
        let is_missing = !is_listed
            || is_hurt
                && (named.iter()).any(|hash| {
                    !places.contains_key(hash) && !(own.contains(hash) && self.holds(hash))
                });
        let mut of_pack: BTreeMap<&String, (Vec<&String>, usize)> = BTreeMap::new();
        for (hash, place) in &places {
            let (kept, gone) = of_pack.entry(&place.pack).or_default();
            if named.contains(hash) {
                kept.push(hash);
            } else {
                *gone += 1;
            }
        }
        for (name, pack) in &packs {
            let (kept, gone) = of_pack.remove(name).unwrap_or_default();
            if pack.unread.is_some()
                || !pack.is_whole && is_missing
                || pack.is_whole && gone == 0 && !kept.is_empty()
            {
                continue;
            }
            let contents: Result<Vec<_>, String> = (kept.into_iter())
                .map(|hash| match self.packed(hash) {
                    Some(Ok(bytes)) => Ok((hash.clone(), bytes)),
                    Some(Err(reason)) => Err(reason),
                    None => Err(format!("{hash} is gone")),
                })
                .collect();
            // It has the same name where the same contents stay, of a pack that was torn behind them.
            if let Ok(new) = contents.and_then(|contents| self.put_named(&contents))
                && new.as_ref() != Some(name)
            {
                let _ = fs::remove_file(self.dir.join(name));
            }
        }
        self.refresh();
    }
}

/// The bytes of the file `path` of its own that has the content `hash`.
fn own_file(path: &Path, hash: &str) -> Result<Vec<u8>, String> {
    let bytes =
        read_limited(path).map_err(|reason| format!("the store's copy {hash}: {reason}"))?;
    if hex(&sha256(&bytes)) != hash {
        return Err(format!("the store's copy {hash} does not match its hash"));
    }
    Ok(bytes)
}

/// What a pack was found to have.
struct Contents {
    /// The contents that have their hashes, each with its place.
    contents: Vec<(String, u64, usize)>,
    /// Whether that is all of the pack.
    is_whole: bool,
    /// Why it could not be read, or not to its end.
    unread: Option<String>,
}

impl Contents {
    fn unread(why: String) -> Contents {
        Contents {
            contents: Vec::new(),
            is_whole: false,
            unread: Some(why),
        }
    }
}

/// Reads the pack `path`. What is no line of a pack ends the reading: where a length is wrong nothing behind it
/// has a place. What the disk gives before it fails counts as the rest does.
fn contents_of(path: &Path, length: u64) -> Contents {
    if length > PACK_BYTES as u64 * 2 {
        return Contents::unread(format!("it has {length} bytes, more than any pack"));
    }
    let mut bytes = Vec::new();
    let read = File::open(path).and_then(|mut file| file.read_to_end(&mut bytes));
    let unread = read.err().map(|error| error.to_string());
    let mut found = Contents {
        contents: Vec::new(),
        is_whole: false,
        unread,
    };
    if !bytes.starts_with(HEAD) {
        // Cut within the line, or another kind of pack, as a later version may write it.
        if !HEAD.starts_with(&bytes) && found.unread.is_none() {
            found.unread = Some("its first line is none that this version knows".to_string());
        }
        return found;
    }
    let mut is_whole = true;
    let mut at = HEAD.len();
    while at < bytes.len() {
        let Some((hash, start, length)) = header_at(&bytes, at) else {
            return found;
        };
        let end = start + length;
        if bytes[end] != b'\n' {
            return found;
        }
        if hex(&sha256(&bytes[start..end])) == hash {
            found.contents.push((hash, start as u64, length));
        } else {
            is_whole = false;
        }
        at = end + 1;
    }
    found.is_whole = is_whole && found.unread.is_none();
    found
}

/// The line `<hash> <length>` at `at`: the hash, where the bytes begin, and how many they are.
fn header_at(bytes: &[u8], at: usize) -> Option<(String, usize, usize)> {
    let rest = bytes.get(at..)?;
    let line = &rest[..rest.iter().take(90).position(|b| *b == b'\n')?];
    let (hash, length) = std::str::from_utf8(line).ok()?.split_once(' ')?;
    let length: usize = length.parse().ok()?;
    let start = at + line.len() + 1;
    (is_hash(hash) && length as u64 <= MAX_FILE && start + length < bytes.len())
        .then(|| (hash.to_string(), start, length))
}

#[cfg(test)]
mod tests {
    use super::super::tests::FORCED;
    use super::*;

    /// An empty store in a directory of its own, removed with it.
    struct Scratch(PathBuf);

    impl Scratch {
        fn new(name: &str) -> Scratch {
            let thread = std::thread::current().id();
            let pid = std::process::id();
            let dir = std::env::temp_dir().join(format!("manytalk-store-{name}-{pid}-{thread:?}"));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            Scratch(dir)
        }

        /// The store as another process finds it.
        fn open(&self) -> Store {
            let store = Store::new(self.0.clone());
            store.refresh();
            store
        }

        fn names(&self) -> Vec<String> {
            let entries = fs::read_dir(&self.0).unwrap().flatten();
            let mut names: Vec<String> = entries
                .map(|entry| entry.file_name().into_string().unwrap())
                .collect();
            names.sort();
            names
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn of(text: &str) -> (String, Vec<u8>) {
        (hex(&sha256(text.as_bytes())), text.as_bytes().to_vec())
    }

    /// Contents that could be taken for the pack's own lines, and an empty one.
    fn some() -> Vec<(String, Vec<u8>)> {
        let first = of("first\n");
        let line = format!("{} 6\nfirst\n\n", first.0);
        vec![
            first,
            of(""),
            of(&line),
            of("ManyTalk pack 1\n"),
            of("last"),
        ]
    }

    #[test]
    fn many_contents_are_one_file_and_one_forced_write() {
        let scratch = Scratch::new("many");
        let many: Vec<_> = (0..500).map(|n| of(&format!("content {n}"))).collect();
        let store = scratch.open();
        assert!(!store.holds(&many[0].0));
        FORCED.set(0);
        store.put(&many).unwrap();
        // The pack, and where a system can, the directory.
        assert_eq!(FORCED.get(), if cfg!(unix) { 2 } else { 1 });
        assert_eq!(scratch.names().len(), 1);
        for store in [&store, &scratch.open()] {
            for (hash, bytes) in &many {
                assert!(store.holds(hash));
                assert_eq!(&store.get(hash).unwrap(), bytes);
            }
        }
        // A single one has a file of its own.
        let one = of("one");
        store.put(std::slice::from_ref(&one)).unwrap();
        assert!(scratch.0.join(&one.0).is_file());
        store.put(&[]).unwrap();
        assert_eq!(scratch.names().len(), 2);
    }

    /// Cut at every byte: what is held is right, and is all that is whole before the cut; the next write makes
    /// the rest good; and what another pack and a file of its own have is there as before.
    #[test]
    fn a_torn_pack_holds_what_is_whole_in_it() {
        let scratch = Scratch::new("torn");
        let before = [of("before 1"), of("before 2")];
        let own = of("own");
        scratch.open().put(&before).unwrap();
        scratch.open().put(std::slice::from_ref(&own)).unwrap();
        let other: BTreeSet<String> = scratch.names().into_iter().collect();
        let some = some();
        scratch.open().put(&some).unwrap();
        let name = (scratch.names().into_iter())
            .find(|name| !other.contains(name))
            .unwrap();
        let pack = scratch.0.join(name);
        let whole = fs::read(&pack).unwrap();
        for cut in 0..whole.len() {
            fs::write(&pack, &whole[..cut]).unwrap();
            let store = scratch.open();
            let held: Vec<bool> = some.iter().map(|(hash, _)| store.holds(hash)).collect();
            let count = held.iter().filter(|held| **held).count();
            assert!(count < some.len(), "{cut}");
            assert!(held[..count].iter().all(|held| *held), "{cut}: {held:?}");
            for ((hash, bytes), held) in some.iter().zip(&held) {
                assert_eq!(
                    store.get(hash).ok().as_ref(),
                    held.then_some(bytes),
                    "{cut}"
                );
            }
            for (hash, bytes) in before.iter().chain([&own]) {
                assert!(store.holds(hash), "{cut}");
                assert_eq!(&store.get(hash).unwrap(), bytes, "{cut}");
            }
            let missing: Vec<_> = (some.iter().zip(&held))
                .filter(|(_, held)| !**held)
                .map(|(content, _)| content.clone())
                .collect();
            store.put(&missing).unwrap();
            let store = scratch.open();
            for (hash, bytes) in &some {
                assert!(store.holds(hash), "{cut}");
                assert_eq!(&store.get(hash).unwrap(), bytes, "{cut}");
            }
            for name in scratch.names() {
                if !other.contains(&name) && scratch.0.join(&name) != pack {
                    fs::remove_file(scratch.0.join(name)).unwrap();
                }
            }
        }
    }

    /// One byte changed by hand, each in turn, before a process reads the pack and after it: no wrong content is ever
    /// answered, and at most the changed one and, where a line is hurt, those behind it are gone.
    #[test]
    fn a_changed_pack_gives_no_wrong_content() {
        let scratch = Scratch::new("changed");
        let some = some();
        let reader = scratch.open();
        reader.put(&some).unwrap();
        let pack = scratch.0.join(&scratch.names()[0]);
        let whole = fs::read(&pack).unwrap();
        for at in 0..whole.len() {
            let mut bytes = whole.clone();
            bytes[at] ^= 1;
            fs::write(&pack, &bytes).unwrap();
            let store = scratch.open();
            let mut gone = 0;
            for (hash, bytes) in &some {
                match store.get(hash) {
                    Ok(found) => assert_eq!(&found, bytes, "{at}"),
                    Err(_) => gone += 1,
                }
                assert_eq!(store.holds(hash), store.get(hash).is_ok(), "{at}");
                // The process that had read it before.
                assert!(
                    reader.get(hash).is_ok_and(|found| &found == bytes)
                        || reader.get(hash).is_err()
                );
            }
            assert!(gone > 0, "{at}");
        }
        fs::write(&pack, &whole).unwrap();
        // A file of its own under the name of a content that it has not.
        let (hash, bytes) = &some[0];
        fs::remove_file(&pack).unwrap();
        fs::write(scratch.0.join(hash), "torn").unwrap();
        let store = scratch.open();
        assert!(!store.holds(hash));
        assert!(
            store
                .get(hash)
                .unwrap_err()
                .contains("does not match its hash")
        );
        store.put(&some[..1]).unwrap();
        assert!(store.holds(hash));
        assert_eq!(&store.get(hash).unwrap(), bytes);
    }

    /// The store keeps what is named and nothing else, as with a file for each: a pack goes with the last content
    /// that is named, and before that it is written anew without the others.
    #[test]
    fn a_pack_keeps_what_is_named_and_nothing_else() {
        let scratch = Scratch::new("collect");
        let some = some();
        scratch.open().put(&some).unwrap();
        let named = |count: usize| -> BTreeSet<String> {
            some[..count].iter().map(|(hash, _)| hash.clone()).collect()
        };
        let first = scratch.names();
        fs::write(scratch.0.join(".pack.writing-1-2"), "left").unwrap();
        scratch.open().collect(&named(some.len()));
        assert_eq!(scratch.names(), first, "all are named");
        for count in (0..some.len()).rev() {
            scratch.open().collect(&named(count));
            let store = scratch.open();
            for (n, (hash, bytes)) in some.iter().enumerate() {
                assert_eq!(store.holds(hash), n < count, "{count}");
                assert_eq!(store.get(hash).ok().as_ref(), (n < count).then_some(bytes));
            }
            assert_eq!(scratch.names().len(), count.min(1), "{count}");
            if count == 1 {
                assert_eq!(scratch.names()[0], some[0].0, "one has a file of its own");
            }
        }
        // Torn behind what is named, and written anew for it.
        scratch.open().put(&some).unwrap();
        let pack = scratch.0.join(&scratch.names()[0]);
        let whole = fs::read(&pack).unwrap();
        fs::write(&pack, &whole[..whole.len() - 3]).unwrap();
        scratch.open().collect(&named(some.len() - 1));
        let store = scratch.open();
        assert_eq!(
            some.iter().filter(|(hash, _)| store.holds(hash)).count(),
            some.len() - 1
        );
        assert!(store.state().packs.values().all(|pack| pack.is_whole));
        assert_eq!(scratch.names().len(), 1);
    }

    /// Nothing that can't be read is removed, whatever is named: it may hold what nothing else does.
    #[cfg(unix)]
    #[test]
    fn what_cannot_be_read_stays_and_is_named() {
        use std::os::unix::fs::PermissionsExt;
        let mode = |path: &Path, mode: u32| {
            fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
        };
        let scratch = Scratch::new("unread");
        let some = some();
        scratch.open().put(&some).unwrap();
        let pack = scratch.0.join(&scratch.names()[0]);
        let all: BTreeSet<String> = some.iter().map(|(hash, _)| hash.clone()).collect();
        mode(&pack, 0o000);
        if File::open(&pack).is_ok() {
            return; // Nothing is closed to this user.
        }
        let store = scratch.open();
        assert!(some.iter().all(|(hash, _)| !store.holds(hash)));
        for named in [&all, &BTreeSet::new()] {
            store.collect(named);
            assert!(pack.is_file());
            let said = store.unread();
            assert_eq!(said.len(), 1);
            assert!(said[0].contains(&*pack.to_string_lossy()), "{said:?}");
        }
        // It can be read again, and this process finds it so.
        mode(&pack, 0o600);
        store.refresh();
        assert!(some.iter().all(|(hash, _)| store.holds(hash)));
        assert!(store.unread().is_empty());
        // A directory that can't be listed: nothing is known, and nothing is removed or forgotten.
        mode(&scratch.0, 0o300);
        store.refresh();
        assert!(store.holds(&some[0].0));
        let other = Store::new(scratch.0.clone());
        other.collect(&BTreeSet::new());
        assert!(other.unread()[0].contains("could not be listed"));
        mode(&scratch.0, 0o700);
        assert!(pack.is_file());
        assert!(some.iter().all(|(hash, _)| scratch.open().holds(hash)));
    }

    /// A pack of another kind, as a later version may write it, is none of ours to remove.
    #[test]
    fn a_pack_of_another_version_stays() {
        let scratch = Scratch::new("version");
        let pack = scratch.0.join(format!("{PACK}{}", "0".repeat(64)));
        fs::write(&pack, "ManyTalk pack 2\nwhatever").unwrap();
        let store = scratch.open();
        store.collect(&BTreeSet::new());
        assert!(pack.is_file());
        assert_eq!(store.unread().len(), 1);
        // Cut within its first line it is one that holds nothing.
        fs::write(&pack, "ManyTalk").unwrap();
        scratch.open().collect(&BTreeSet::new());
        assert!(!pack.exists());
    }

    /// A torn pack stays as long as something is missing that is named, and goes once it is there again.
    #[test]
    fn a_torn_pack_stays_while_a_content_is_missing() {
        let scratch = Scratch::new("missing");
        let some = some();
        scratch.open().put(&some).unwrap();
        let pack = scratch.0.join(&scratch.names()[0]);
        let whole = fs::read(&pack).unwrap();
        fs::write(&pack, &whole[..whole.len() - 3]).unwrap();
        let named = some[1..].iter().map(|(hash, _)| hash.clone()).collect();
        scratch.open().collect(&named);
        assert_eq!(fs::read(&pack).unwrap(), &whole[..whole.len() - 3]);
        let said = scratch.open().unread();
        assert!(
            said.len() == 1 && said[0].contains("is torn or was changed"),
            "{said:?}"
        );
        scratch.open().put(&some[some.len() - 1..]).unwrap();
        scratch.open().collect(&named);
        assert!(!pack.exists());
        let store = scratch.open();
        assert!(some[1..].iter().all(|(hash, _)| store.holds(hash)));
        assert!(!store.holds(&some[0].0));
    }

    /// Where the new pack can't be written, a full disk for instance, the old one stays.
    #[cfg(unix)]
    #[test]
    fn a_pack_that_cannot_be_written_anew_stays() {
        use std::os::unix::fs::PermissionsExt;
        let scratch = Scratch::new("full");
        let some = some();
        scratch.open().put(&some).unwrap();
        let named = some[..2].iter().map(|(hash, _)| hash.clone()).collect();
        fs::set_permissions(&scratch.0, fs::Permissions::from_mode(0o500)).unwrap();
        let can_write = fs::write(scratch.0.join("probe"), "").is_ok();
        scratch.open().collect(&named);
        fs::set_permissions(&scratch.0, fs::Permissions::from_mode(0o700)).unwrap();
        if !can_write {
            let store = scratch.open();
            assert!(some.iter().all(|(hash, _)| store.holds(hash)));
        }
    }
}
