//! The key directories (TESSERA §6.5.3 "Keys are not home state"; ADR-T01 F row H8): a name is
//! never overwritten, a file that is not whole is refused, nothing is left half written, and what
//! a user must not be told is in no text.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};

use mt_trust::keys::{KeyPairs, LOCK_NAME, Secrets};
use mt_trust::{Scheme, TrustError, verify};

/// A directory of the test's own, removed at its end.
struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Scratch {
        let path = std::env::temp_dir().join(format!("mt-trust-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir(&path).unwrap();
        Scratch(path)
    }

    fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn files(directory: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(directory)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .filter(|name| name != LOCK_NAME)
        .collect();
    names.sort();
    names
}

const CONTEXT: &[u8] = b"TESSERA-TS1:machine";

#[test]
fn a_pair_is_made_used_kept_and_destroyed() {
    let scratch = Scratch::new("pairs");
    let path = scratch.path("made/with/those/above");
    let keys = KeyPairs::open(&path).unwrap();
    assert_eq!(keys.names(), Ok(vec![]));
    assert_eq!(keys.public_key("machine"), Ok(None));
    assert_eq!(
        keys.sign("machine", CONTEXT, b"m"),
        Err(TrustError::Missing)
    );
    let machine = keys.generate("machine", Scheme::Composite).unwrap();
    let root = keys.generate("a-root", Scheme::Root).unwrap();
    assert_eq!((machine.len(), root.len()), (1984, 48));
    assert_eq!(keys.names().unwrap(), ["a-root", "machine"]);
    // Kept: another process, or this one later, has the same keys.
    drop(keys);
    let keys = KeyPairs::open(&path).unwrap();
    for (name, scheme, public) in [
        ("machine", Scheme::Composite, &machine),
        ("a-root", Scheme::Root, &root),
    ] {
        assert_eq!(keys.public_key(name).unwrap().as_ref(), Some(public));
        let signature = keys.sign(name, CONTEXT, b"message").unwrap();
        assert_eq!(
            verify(scheme, public, CONTEXT, b"message", &signature),
            Ok(true)
        );
        assert_eq!(
            verify(scheme, public, CONTEXT, b"messages", &signature),
            Ok(false)
        );
    }
    // Two pairs are two.
    assert_ne!(keys.generate("other", Scheme::Composite).unwrap(), machine);
    keys.destroy("machine").unwrap();
    assert_eq!(keys.public_key("machine"), Ok(None));
    assert_eq!(
        keys.sign("machine", CONTEXT, b"m"),
        Err(TrustError::Missing)
    );
    // Already gone is done; the name is free again, for another key.
    keys.destroy("machine").unwrap();
    assert_ne!(
        keys.generate("machine", Scheme::Composite).unwrap(),
        machine
    );
    assert_eq!(files(&path), ["a-root", "machine", "other"]);
}

#[test]
fn a_secret_codes_and_is_answered_by_nothing() {
    let scratch = Scratch::new("secrets");
    let secrets = Secrets::open(&scratch.path("secrets")).unwrap();
    secrets.generate("master").unwrap();
    secrets
        .derive("master", b"machine 3, number 1", "machine-3")
        .unwrap();
    // The machine's code, by its own secret and by the issuer's master with the same info.
    let code = secrets.mac("machine-3", None, b"request").unwrap();
    let info = Some(&b"machine 3, number 1"[..]);
    assert_eq!(secrets.mac("master", info, b"request"), Ok(code));
    assert_eq!(
        secrets.mac_matches("master", info, b"request", &code),
        Ok(true)
    );
    for (info, bytes, code) in [
        (
            Some(&b"machine 3, number 2"[..]),
            &b"request"[..],
            &code[..],
        ),
        (None, b"request", &code),
        (info, b"requesT", &code),
        (info, b"request", &code[..47]),
        (info, b"request", b""),
    ] {
        assert_eq!(secrets.mac_matches("master", info, bytes, code), Ok(false));
    }
    // An empty info is an error rather than the master's own code.
    assert!(matches!(
        secrets.mac("master", Some(b""), b"request"),
        Err(TrustError::Argument(_))
    ));
    assert_eq!(secrets.mac("absent", None, b""), Err(TrustError::Missing));
    assert_eq!(
        secrets.derive("absent", b"i", "new"),
        Err(TrustError::Missing)
    );
    assert_eq!(secrets.names().unwrap(), ["machine-3", "master"]);
    secrets.destroy("machine-3").unwrap();
    assert_eq!(secrets.names().unwrap(), ["master"]);
}

#[test]
fn nothing_is_overwritten() {
    let scratch = Scratch::new("overwrite");
    let path = scratch.path("keys");
    let keys = KeyPairs::open(&path).unwrap();
    let public = keys.generate("one", Scheme::Composite).unwrap();
    let before = fs::read(path.join("one")).unwrap();
    for scheme in [Scheme::Composite, Scheme::Root] {
        assert_eq!(keys.generate("one", scheme), Err(TrustError::Exists));
    }
    assert_eq!(fs::read(path.join("one")).unwrap(), before);
    assert_eq!(keys.public_key("one"), Ok(Some(public)));
    // Neither is a damaged key, nor a directory.
    fs::write(path.join("one"), b"").unwrap();
    fs::create_dir(path.join("two")).unwrap();
    for name in ["one", "two"] {
        assert_eq!(
            keys.generate(name, Scheme::Composite),
            Err(TrustError::Exists)
        );
    }
    // Of many at once for one name, one makes it.
    let made = std::thread::scope(|scope| {
        let runs: Vec<_> = (0..8)
            .map(|_| scope.spawn(|| keys.generate("raced", Scheme::Composite)))
            .collect();
        runs.into_iter()
            .filter_map(|run| run.join().unwrap().ok())
            .collect::<Vec<_>>()
    });
    assert_eq!(made.len(), 1);
    assert_eq!(keys.public_key("raced").unwrap().as_ref(), Some(&made[0]));
    assert_eq!(files(&path), ["one", "raced", "two"]);
    let secrets = Secrets::open(&scratch.path("secrets")).unwrap();
    secrets.generate("master").unwrap();
    let code = secrets.mac("master", None, b"").unwrap();
    assert_eq!(secrets.generate("master"), Err(TrustError::Exists));
    assert_eq!(
        secrets.derive("master", b"i", "master"),
        Err(TrustError::Exists)
    );
    assert_eq!(secrets.mac("master", None, b""), Ok(code));
}

#[test]
fn a_file_that_is_not_whole_is_refused_and_left_as_it_is() {
    let scratch = Scratch::new("damaged");
    let path = scratch.path("keys");
    let keys = KeyPairs::open(&path).unwrap();
    keys.generate("key", Scheme::Composite).unwrap();
    let file = path.join("key");
    let whole = fs::read(&file).unwrap();
    assert_eq!(whole.len(), 8 + 4 + 64 + 48);
    let damaged = Err(TrustError::Damaged("key".to_string()));
    for length in [0, 1, 8, 11, 12, 47, 48, 60, 75, 123] {
        fs::write(&file, &whole[..length]).unwrap();
        assert_eq!(keys.sign("key", b"", b""), damaged, "{length} bytes");
    }
    for at in 0..whole.len() {
        let mut changed = whole.clone();
        changed[at] ^= 0x10;
        fs::write(&file, &changed).unwrap();
        assert_eq!(
            keys.public_key("key").err(),
            damaged.clone().err(),
            "byte {at}"
        );
    }
    for longer in [&[0][..], &[0; 200]] {
        fs::write(&file, [&whole, longer].concat()).unwrap();
        assert_eq!(keys.sign("key", b"", b""), damaged);
    }
    // It is not repaired, and can be destroyed.
    assert_eq!(fs::read(&file).unwrap().len(), whole.len() + 200);
    fs::write(&file, &whole).unwrap();
    assert!(keys.sign("key", b"", b"").is_ok());
    fs::write(&file, b"garbage").unwrap();
    keys.destroy("key").unwrap();
    assert_eq!(keys.public_key("key"), Ok(None));
}

#[test]
fn a_file_carried_in_is_a_key_of_its_kind_alone() {
    // The operator's way: the file made in one directory, copied to another.
    let scratch = Scratch::new("carried");
    let (issuer, machine) = (scratch.path("issuer"), scratch.path("machine"));
    let secrets = Secrets::open(&issuer).unwrap();
    secrets.generate("master").unwrap();
    secrets.derive("master", b"m1", "for-m1").unwrap();
    let theirs = Secrets::open(&machine).unwrap();
    fs::copy(issuer.join("for-m1"), machine.join("mine")).unwrap();
    assert_eq!(
        theirs.mac("mine", None, b"request"),
        secrets.mac("master", Some(b"m1"), b"request")
    );
    // A secret is no pair, and a pair no secret.
    let keys = KeyPairs::open(&scratch.path("keys")).unwrap();
    fs::copy(issuer.join("master"), scratch.path("keys").join("wrong")).unwrap();
    assert_eq!(keys.public_key("wrong"), Err(TrustError::WrongKind));
    assert_eq!(keys.sign("wrong", b"", b""), Err(TrustError::WrongKind));
    keys.generate("pair", Scheme::Composite).unwrap();
    fs::copy(scratch.path("keys").join("pair"), machine.join("wrong")).unwrap();
    assert_eq!(theirs.mac("wrong", None, b""), Err(TrustError::WrongKind));
}

#[test]
fn a_name_is_one_file_of_the_directory() {
    let scratch = Scratch::new("names");
    let path = scratch.path("keys");
    let keys = KeyPairs::open(&path).unwrap();
    let long = "n".repeat(129);
    for name in [
        "", ".", "..", "a/b", "../a", "/a", "a\\b", "a b", "a+b", "a\0", "ä", LOCK_NAME, &long,
    ] {
        let argument = |result: Result<(), TrustError>| {
            assert!(matches!(result, Err(TrustError::Argument(_))), "{name:?}");
        };
        argument(keys.generate(name, Scheme::Composite).map(drop));
        argument(keys.public_key(name).map(drop));
        argument(keys.sign(name, b"", b"").map(drop));
        argument(keys.destroy(name));
    }
    keys.generate(&long[..128], Scheme::Composite).unwrap();
    // What is no key's name is not listed.
    fs::write(path.join("a+b"), b"").unwrap();
    fs::create_dir(path.join("directory")).unwrap();
    assert_eq!(keys.names().unwrap(), [&long[..128]]);
}

#[test]
fn what_an_interrupted_key_left_is_removed() {
    let scratch = Scratch::new("leftovers");
    let path = scratch.path("keys");
    let keys = KeyPairs::open(&path).unwrap();
    keys.generate("key", Scheme::Composite).unwrap();
    drop(keys);
    fs::write(path.join(".other+new-1234"), b"half a key").unwrap();
    fs::write(path.join("another+file"), b"not ours").unwrap();
    let keys = KeyPairs::open(&path).unwrap();
    assert_eq!(files(&path), ["another+file", "key"]);
    assert_eq!(keys.names().unwrap(), ["key"]);
}

#[test]
fn a_directory_is_one_openers() {
    let scratch = Scratch::new("lock");
    let path = scratch.path("keys");
    let keys = KeyPairs::open(&path).unwrap();
    let why = Secrets::open(&path).err().unwrap();
    assert!(
        why.starts_with("in use by another process, or given twice"),
        "{why}"
    );
    drop(keys);
    Secrets::open(&path).unwrap();
    // A file is no directory.
    fs::write(scratch.path("file"), b"").unwrap();
    assert!(KeyPairs::open(&scratch.path("file")).is_err());
}

/// A process that is being started has, until its program runs, a copy of every open file of the
/// one that starts it, the lock file among them. A directory given back is free nevertheless.
#[test]
fn a_directory_given_back_is_free_while_a_process_is_being_started() {
    let scratch = Scratch::new("given-back");
    let path = scratch.path("keys");
    let done = AtomicBool::new(false);
    std::thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| {
                while !done.load(Ordering::Relaxed) {
                    let started = Command::new(std::env::current_exe().unwrap())
                        .arg("--list")
                        .stdout(Stdio::null())
                        .status();
                    assert!(started.unwrap().success());
                }
            });
        }
        let refused = (0..400).find_map(|_| KeyPairs::open(&path).err());
        done.store(true, Ordering::Relaxed);
        assert_eq!(refused, None);
    });
}

#[cfg(unix)]
#[test]
fn a_directory_and_its_files_are_their_users_alone() {
    use std::os::unix::fs::{PermissionsExt, symlink};
    let scratch = Scratch::new("modes");
    let path = scratch.path("above/keys");
    let keys = KeyPairs::open(&path).unwrap();
    keys.generate("key", Scheme::Composite).unwrap();
    let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o7777;
    assert_eq!(mode(&path), 0o700);
    assert_eq!(mode(path.parent().unwrap()), 0o700);
    assert_eq!(mode(&path.join("key")), 0o600);
    drop(keys);
    // One bit for anyone else is one too many.
    for open in [0o701, 0o710, 0o750, 0o755, 0o777, 0o704, 0o720] {
        fs::set_permissions(&path, fs::Permissions::from_mode(open)).unwrap();
        let why = KeyPairs::open(&path).err().unwrap();
        assert!(
            why.contains(&format!("mode {open:04o}")) && why.contains("chmod 700"),
            "{why}"
        );
        assert!(!why.contains("above"), "{why}");
    }
    fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap();
    // A link to the directory is followed at the start; one in a key's place is not.
    symlink(&path, scratch.path("link")).unwrap();
    let keys = KeyPairs::open(&scratch.path("link")).unwrap();
    symlink(path.join("key"), path.join("linked")).unwrap();
    assert_eq!(
        keys.public_key("linked"),
        Err(TrustError::Damaged("linked".to_string()))
    );
    assert_eq!(keys.names().unwrap(), ["key"]);
    assert_eq!(
        keys.generate("linked", Scheme::Composite),
        Err(TrustError::Exists)
    );
    // The root directory is another user's, or root's own and open to all.
    let why = KeyPairs::open(Path::new("/")).err().unwrap();
    assert!(
        why.starts_with("it belongs to another user") || why.contains("chmod 700"),
        "{why}"
    );
}

#[test]
fn no_text_holds_a_path_or_a_key() {
    let scratch = Scratch::new("texts");
    let path = scratch.path("keys");
    let keys = KeyPairs::open(&path).unwrap();
    keys.generate("key", Scheme::Composite).unwrap();
    fs::write(path.join("bad"), b"private text").unwrap();
    let errors = [
        keys.generate("key", Scheme::Root).unwrap_err(),
        keys.sign("absent", b"", b"").unwrap_err(),
        keys.sign("bad", b"", b"").unwrap_err(),
        keys.sign("key", &[0; 256], b"").unwrap_err(),
        keys.sign("/etc/passwd", b"", b"").unwrap_err(),
    ];
    for error in errors {
        let text = format!("{error} {error:?}");
        for private in ["private text", "mt-trust-", "/", "texts"] {
            let about_names = matches!(error, TrustError::Argument(_)) && private == "/";
            assert!(about_names || !text.contains(private), "{text}");
        }
        assert!(!text.contains("passwd"), "{text}");
    }
}
