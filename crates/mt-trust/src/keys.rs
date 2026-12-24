//! Private keys and secrets by name, in two directories of their user's alone (TESSERA §6.5.3
//! "Keys are not home state"; the branch TESSERA's decision T69).
//!
//! [`KeyPairs`] is the directory of the key pairs, [`Secrets`] the directory of the enrollment
//! secrets and of an issuer's master secret. They are two so that a deployment may keep them where
//! one disclosure does not reach both (§6.5.3 "A key and its secret together"). A key is made here
//! or carried here as a file by an operator, is used here, and leaves by no function: a pair
//! answers its public key and signatures, a secret codes.
//!
//! # Names and files
//!
//! A name is one component of the data directory's rule ([`mt_net::data::is_data_name`]): 1 to 128
//! bytes of ASCII letters, digits, `.`, `_` and `-`, neither `.` nor `..`, and on Windows no device
//! name. The key is the regular file of that name:
//!
//! | Bytes | What |
//! |---|---|
//! | 8 | the magic `MT-TRUST` |
//! | 1 | the format's version, 1 |
//! | 1 | the kind: 1 a composite pair, 2 a root pair, 3 a secret |
//! | 2 | the key's length, big-endian |
//! | 64, 96 or 48 | the key: `mldsaSeed`, `edSeed`; `SK.seed`, `SK.prf`, `PK.seed`, `PK.root`; the secret |
//! | 48 | SHA-384 of all before it |
//!
//! It is **not encrypted** (T69): who reads the file has the key. The checksum guards against a
//! fault and a cut copy, not against an adversary. A file that does not read back whole is refused
//! by its name and never repaired.
//!
//! A new key is complete or absent: it is written under a name no key can have
//! (`.<name>+new-<pid>`), for its owner alone, synced, renamed, and the directory synced. Nothing is
//! overwritten; the process that holds the directory's lock is its only writer, so that a name
//! found free stays free until the rename. What a crash left under a temporary name is removed when
//! the directory is opened next. Destroying a key removes its file and syncs the directory; what the
//! disk or a snapshot of the file system keeps of it is out of reach, which is one reason to encrypt
//! the disk.
//!
//! # The directory
//!
//! It is made when it is missing, with those above it, for its user alone; an existing one is
//! refused unless it is the process's user's own and closed to its group and to others. The look is
//! at the open directory, which every later operation starts from ([`mt_platform::Dir`]), so no
//! change of its path matters afterwards. **Not looked at:** an access control list beside the mode,
//! the directories above it, and who else may become this user or is the administrator. **On
//! Windows** a directory made here is given the access of its user, `SYSTEM` and the Administrators
//! alone ([`mt_platform::make_owner_only_dir`]); an existing one is taken as it is and nothing of
//! its access is checked.
//!
//! The directory is one process's: its lock file, [`LOCK_NAME`], is held exclusively while it is
//! open, as `manytalk run --data-dir`'s is (T48).
//!
//! A key is read for each operation and zeroized after it, so that a destroyed key is gone at once
//! and none stays in memory between two signatures.

use std::fs::{File, TryLockError};
use std::io::{Read, Write};
use std::path::Path;
use std::sync::{Mutex, MutexGuard, PoisonError};

use mt_net::data::is_data_name;
use mt_net::sources::is_windows_device_name;
use mt_platform::{Dir, DirError, EntryKind, FileAccess, Standing};
use sha2::{Digest, Sha384};
use zeroize::Zeroizing;

use crate::code::{self, SECRET_BYTES, Secret};
use crate::{Scheme, TrustError, check_bounds, composite, fill, root};

/// The lock file's name, the data directory's: `+` is no character of a key's name.
pub const LOCK_NAME: &str = ".manytalk+lock";

const MAGIC: &[u8; 8] = b"MT-TRUST";
const VERSION: u8 = 1;
const HEAD: usize = MAGIC.len() + 4;
const CHECKSUM: usize = 48;
/// The longest key of the three kinds.
const LONGEST: usize = root::PRIVATE_KEY_BYTES;
const LONGEST_FILE: usize = HEAD + LONGEST + CHECKSUM;

/// A key as its file holds it.
enum Key {
    Composite(Zeroizing<[u8; composite::PRIVATE_KEY_BYTES]>),
    Root(Zeroizing<[u8; root::PRIVATE_KEY_BYTES]>),
    Secret(Secret),
}

impl Key {
    fn kind(&self) -> u8 {
        match self {
            Key::Composite(_) => 1,
            Key::Root(_) => 2,
            Key::Secret(_) => 3,
        }
    }

    fn bytes(&self) -> &[u8] {
        match self {
            Key::Composite(key) => key.as_slice(),
            Key::Root(key) => key.as_slice(),
            Key::Secret(key) => key.as_slice(),
        }
    }

    /// The key's file, whole.
    fn encode(&self) -> Zeroizing<Vec<u8>> {
        let key = self.bytes();
        // Never grown past its first allocation, which would leave a copy behind.
        let mut out = Zeroizing::new(Vec::with_capacity(LONGEST_FILE));
        out.extend_from_slice(MAGIC);
        out.extend_from_slice(&[VERSION, self.kind()]);
        out.extend_from_slice(&u16::try_from(key.len()).expect("a short key").to_be_bytes());
        out.extend_from_slice(key);
        let checksum = Sha384::digest(out.as_slice());
        out.extend_from_slice(&checksum);
        out
    }

    /// The key of a whole file; `None` for anything else.
    fn decode(file: &[u8]) -> Option<Key> {
        fn exact<const N: usize>(key: &[u8]) -> Option<Zeroizing<[u8; N]>> {
            let mut out = Zeroizing::new([0; N]);
            (key.len() == N).then(|| out.copy_from_slice(key))?;
            Some(out)
        }
        let (body, checksum) = file.split_at_checked(file.len().checked_sub(CHECKSUM)?)?;
        let (head, key) = body.split_at_checked(HEAD)?;
        let whole = Sha384::digest(body).as_slice() == checksum
            && head.starts_with(MAGIC)
            && head[8] == VERSION
            && usize::from(u16::from_be_bytes([head[10], head[11]])) == key.len();
        if !whole {
            return None;
        }
        match head[9] {
            1 => exact(key).map(Key::Composite),
            2 => exact(key).map(Key::Root),
            3 => exact(key).map(Key::Secret),
            _ => None,
        }
    }
}

/// An open key directory, locked for this process.
struct Directory {
    dir: Dir,
    /// Held while a key is made, so that two of one name do not both find it free.
    making: Mutex<()>,
    lock: File,
}

/// Given back here and not by closing the file: a process that is being started has a copy of it
/// until its program runs, and the lock would stay as long.
impl Drop for Directory {
    fn drop(&mut self) {
        let _ = self.lock.unlock();
    }
}

impl Directory {
    /// The module's documentation. The error is a sentence that says what to do; it names no path,
    /// which the caller knows.
    fn open(path: &Path) -> Result<Directory, String> {
        if let Err(error) = path.symlink_metadata() {
            if error.kind() != std::io::ErrorKind::NotFound {
                return Err(error.to_string());
            }
            make(path)?;
        }
        let canonical = path.canonicalize().map_err(|error| error.to_string())?;
        let dir = Dir::open(&canonical).map_err(|error| error.to_string())?;
        match dir.standing().map_err(|error| error.to_string())? {
            Standing::OwnerOnly | Standing::NotTold => {}
            Standing::AnotherUsers => {
                return Err(
                    "it belongs to another user: private keys are kept in a directory of the user the process runs as"
                        .to_string(),
                );
            }
            Standing::Open(mode) => {
                return Err(format!(
                    "others than its user may enter it (mode {mode:04o}): private keys are kept in a directory closed to them, chmod 700 closes it"
                ));
            }
        }
        let lock = dir
            .file(LOCK_NAME, FileAccess::ReadWrite)
            .map_err(|error| format!("its lock file {LOCK_NAME}: {error}"))?;
        match lock.try_lock() {
            Ok(()) => {}
            Err(TryLockError::WouldBlock) => {
                return Err("in use by another process, or given twice: one process and one use per key directory".to_string());
            }
            Err(TryLockError::Error(error)) => return Err(format!("cannot lock it: {error}")),
        }
        let directory = Directory {
            dir,
            making: Mutex::new(()),
            lock,
        };
        directory
            .remove_leftovers()
            .map_err(|error| format!("cannot remove what an interrupted key left: {error}"))?;
        Ok(directory)
    }

    /// Removes the temporary files a crash left; the lock is held, so none is being written.
    fn remove_leftovers(&self) -> std::io::Result<()> {
        let mut any = false;
        for (name, kind) in self.dir.entries()? {
            if let Some(name) = name.to_str()
                && kind == EntryKind::File
                && name.starts_with('.')
                && name.contains(TEMPORARY)
            {
                self.dir.remove_file(name)?;
                any = true;
            }
        }
        if any { self.dir.sync() } else { Ok(()) }
    }

    /// The key `name`, or `None` when nothing stands at the name.
    fn read(&self, name: &str) -> Result<Option<Key>, TrustError> {
        let mut file = match self.dir.file(key_name(name)?, FileAccess::Read) {
            Ok(file) => file,
            Err(error) if error.is_missing() => return Ok(None),
            Err(DirError::Io(error)) => return Err(error.into()),
            Err(_) => return Err(TrustError::Damaged(name.to_string())),
        };
        // One byte more than the longest file, so that a longer one is seen to be longer.
        let mut buffer = Zeroizing::new([0u8; LONGEST_FILE + 1]);
        let mut length = 0;
        while length < buffer.len() {
            match file.read(&mut buffer[length..]) {
                Ok(0) => break,
                Ok(count) => length += count,
                Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
                Err(error) => return Err(error.into()),
            }
        }
        Key::decode(&buffer[..length])
            .map(Some)
            .ok_or_else(|| TrustError::Damaged(name.to_string()))
    }

    /// Refuses a name at which anything stands; the answered guard keeps it free.
    fn claim(&self, name: &str) -> Result<MutexGuard<'_, ()>, TrustError> {
        let name = key_name(name)?;
        let guard = self.making.lock().unwrap_or_else(PoisonError::into_inner);
        match self.dir.file(name, FileAccess::Read) {
            Err(error) if error.is_missing() => Ok(guard),
            Err(DirError::Io(error)) => Err(error.into()),
            _ => Err(TrustError::Exists),
        }
    }

    /// Writes `key` under the name `_claimed` keeps free.
    fn write(
        &self,
        _claimed: &MutexGuard<'_, ()>,
        name: &str,
        key: &Key,
    ) -> Result<(), TrustError> {
        let temporary = format!(".{name}{TEMPORARY}{}", std::process::id());
        let mut file = self
            .dir
            .file(&temporary, FileAccess::CreatePrivate)
            .map_err(|error| match error {
                DirError::Io(error) => TrustError::from(error),
                _ => TrustError::Exists,
            })?;
        let written = file.write_all(&key.encode()).and_then(|()| file.sync_all());
        drop(file);
        if let Err(error) = written.and_then(|()| self.dir.rename(&temporary, name)) {
            let _ = self.dir.remove_file(&temporary);
            return Err(error.into());
        }
        Ok(self.dir.sync()?)
    }

    fn destroy(&self, name: &str) -> Result<(), TrustError> {
        let name = key_name(name)?;
        let _guard = self.making.lock().unwrap_or_else(PoisonError::into_inner);
        match self.dir.remove_file(name) {
            Ok(()) => Ok(self.dir.sync()?),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(error.into()),
        }
    }

    fn names(&self) -> Result<Vec<String>, TrustError> {
        let mut names: Vec<String> = self
            .dir
            .entries()?
            .into_iter()
            .filter(|(_, kind)| *kind == EntryKind::File)
            .filter_map(|(name, _)| name.into_string().ok())
            .filter(|name| key_name(name).is_ok())
            .collect();
        names.sort();
        Ok(names)
    }
}

/// What a temporary name holds between the key's name and the process's number.
const TEMPORARY: &str = "+new-";

/// `name` when it may name a key.
fn key_name(name: &str) -> Result<&str, TrustError> {
    let device = cfg!(windows) && name.split('.').next().is_some_and(is_windows_device_name);
    if is_data_name(name) && !device {
        Ok(name)
    } else {
        Err(TrustError::Argument(
            "the name of a key is 1 to 128 of the characters A-Z, a-z, 0-9, `.`, `_` and `-`, not `.` or `..`, and on Windows no device name",
        ))
    }
}

/// Makes the directory `path` and those above it that are missing, for their user alone.
#[cfg(unix)]
fn make(path: &Path) -> Result<(), String> {
    use std::os::unix::fs::DirBuilderExt;
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(path)
        .map_err(|error| error.to_string())
}

/// Makes the directory `path` and those above it that are missing; `path` for its user, `SYSTEM`
/// and the Administrators alone.
#[cfg(not(unix))]
fn make(path: &Path) -> Result<(), String> {
    std::fs::create_dir_all(path).map_err(|error| error.to_string())?;
    match mt_platform::make_owner_only_dir(path)? {
        mt_platform::Access::OwnerOnly => Ok(()),
        mt_platform::Access::Unprotected(system) => Err(format!(
            "its file system, {system}, holds no access rights: private keys are kept where others are shut out"
        )),
    }
}

/// The directory of the key pairs: of machines and issuers, and of the trust root where one is
/// made or used.
pub struct KeyPairs(Directory);

impl KeyPairs {
    /// Opens the directory at `path` and locks it for this process, made when it is missing. The
    /// error is a sentence that says what to do and names no path.
    pub fn open(path: &Path) -> Result<KeyPairs, String> {
        Directory::open(path).map(KeyPairs)
    }

    /// Makes a pair under a new name and answers its public key.
    pub fn generate(&self, name: &str, scheme: Scheme) -> Result<Vec<u8>, TrustError> {
        let claimed = self.0.claim(name)?;
        let (key, public_key) = match scheme {
            Scheme::Composite => {
                let mut seeds = Zeroizing::new([0; composite::PRIVATE_KEY_BYTES]);
                fill(seeds.as_mut_slice())?;
                let public_key = composite::KeyPair::from_private(&seeds).public_key();
                (Key::Composite(seeds), public_key)
            }
            Scheme::Root => {
                let pair = root::KeyPair::generate()?;
                (Key::Root(pair.to_private()), pair.public_key())
            }
        };
        self.0.write(&claimed, name, &key)?;
        Ok(public_key)
    }

    /// The public key of the pair `name`, or `None` when there is none.
    pub fn public_key(&self, name: &str) -> Result<Option<Vec<u8>>, TrustError> {
        match self.0.read(name)? {
            None => Ok(None),
            Some(Key::Composite(key)) => {
                Ok(Some(composite::KeyPair::from_private(&key).public_key()))
            }
            Some(Key::Root(key)) => Ok(Some(root::KeyPair::from_private(&key).public_key())),
            Some(Key::Secret(_)) => Err(TrustError::WrongKind),
        }
    }

    /// The signature of `message` with `context` by the pair `name`, of the pair's own scheme.
    pub fn sign(&self, name: &str, context: &[u8], message: &[u8]) -> Result<Vec<u8>, TrustError> {
        check_bounds(context, message)?;
        match self.0.read(name)? {
            None => Err(TrustError::Missing),
            Some(Key::Composite(key)) => {
                composite::KeyPair::from_private(&key).sign(context, message)
            }
            Some(Key::Root(key)) => root::KeyPair::from_private(&key).sign(context, message),
            Some(Key::Secret(_)) => Err(TrustError::WrongKind),
        }
    }

    /// Destroys the pair `name`, whatever its file holds; that none stands there is no error.
    pub fn destroy(&self, name: &str) -> Result<(), TrustError> {
        self.0.destroy(name)
    }

    /// The names of the files that may be keys, sorted bytewise.
    pub fn names(&self) -> Result<Vec<String>, TrustError> {
        self.0.names()
    }
}

/// The directory of the enrollment secrets: a machine's own, or an issuer's master secret.
pub struct Secrets(Directory);

impl Secrets {
    /// As [`KeyPairs::open`].
    pub fn open(path: &Path) -> Result<Secrets, String> {
        Directory::open(path).map(Secrets)
    }

    /// Makes a secret of 48 random bytes under a new name: an issuer's master secret.
    pub fn generate(&self, name: &str) -> Result<(), TrustError> {
        let claimed = self.0.claim(name)?;
        let mut secret = Zeroizing::new([0; SECRET_BYTES]);
        fill(secret.as_mut_slice())?;
        self.0.write(&claimed, name, &Key::Secret(secret))
    }

    /// Derives the secret that `info` names from the master secret `master` (R9.5) and keeps it
    /// under the new name `name`, for an operator to carry its file to its machine.
    pub fn derive(&self, master: &str, info: &[u8], name: &str) -> Result<(), TrustError> {
        let claimed = self.0.claim(name)?;
        let secret = code::derive(&self.secret(master)?, info)?;
        self.0.write(&claimed, name, &Key::Secret(secret))
    }

    /// The code of `bytes` under the secret `name`, or, with an `info`, under the one derived by it
    /// from `name`, which is kept nowhere.
    pub fn mac(
        &self,
        name: &str,
        info: Option<&[u8]>,
        bytes: &[u8],
    ) -> Result<[u8; SECRET_BYTES], TrustError> {
        Ok(code::mac(&self.keyed_by(name, info, bytes)?, bytes))
    }

    /// Whether `mac` is that code, compared in constant time; one of another length is not.
    pub fn mac_matches(
        &self,
        name: &str,
        info: Option<&[u8]>,
        bytes: &[u8],
        mac: &[u8],
    ) -> Result<bool, TrustError> {
        Ok(code::matches(
            &self.keyed_by(name, info, bytes)?,
            bytes,
            mac,
        ))
    }

    /// Destroys the secret `name`, as [`KeyPairs::destroy`] does a pair.
    pub fn destroy(&self, name: &str) -> Result<(), TrustError> {
        self.0.destroy(name)
    }

    /// The names of the files that may be secrets, sorted bytewise.
    pub fn names(&self) -> Result<Vec<String>, TrustError> {
        self.0.names()
    }

    fn secret(&self, name: &str) -> Result<Secret, TrustError> {
        match self.0.read(name)? {
            None => Err(TrustError::Missing),
            Some(Key::Secret(secret)) => Ok(secret),
            Some(_) => Err(TrustError::WrongKind),
        }
    }

    fn keyed_by(
        &self,
        name: &str,
        info: Option<&[u8]>,
        bytes: &[u8],
    ) -> Result<Secret, TrustError> {
        check_bounds(&[], bytes)?;
        let secret = self.secret(name)?;
        match info {
            None => Ok(secret),
            Some(info) => code::derive(&secret, info),
        }
    }
}
