//! `Dir` on real files (on the branch TESSERA: ADR-T01 F row H5, its decision T48; slice
//! tessera-hood-nofollow): what is opened through an open directory is an entry of that very
//! directory, and no link is followed, at whatever moment it is put there.

use std::fs;
use std::io::{self, Read, Write};
use std::path::PathBuf;

use mt_platform::{Dir, DirError, EntryKind, FileAccess, Standing};

/// A fresh, canonical directory of the test's own.
fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("mt-platform-dir-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir.canonicalize().unwrap()
}

fn contents(mut file: fs::File) -> String {
    let mut text = String::new();
    file.read_to_string(&mut text).unwrap();
    text
}

/// A listing, sorted.
fn listed(dir: &Dir) -> Vec<(String, EntryKind)> {
    let mut entries: Vec<_> = dir
        .entries()
        .unwrap()
        .into_iter()
        .map(|(name, kind)| (name.into_string().unwrap(), kind))
        .collect();
    entries.sort_by(|a, b| a.0.cmp(&b.0));
    entries
}

fn entry(name: &str, kind: EntryKind) -> (String, EntryKind) {
    (name.to_string(), kind)
}

#[test]
fn files_and_directories_are_made_opened_renamed_and_removed_by_name() {
    let root = scratch("operations");
    let top = Dir::open(&root).unwrap();
    assert!(top.file("a", FileAccess::Read).unwrap_err().is_missing());
    assert!(top.file("a", FileAccess::Write).unwrap_err().is_missing());
    assert!(top.dir("d").unwrap_err().is_missing());
    for part in ["one ", "two"] {
        let mut file = top.file("a", FileAccess::Append).unwrap();
        file.write_all(part.as_bytes()).unwrap();
    }
    assert_eq!(
        contents(top.file("a", FileAccess::Read).unwrap()),
        "one two"
    );
    let mut file = top.file("a", FileAccess::Write).unwrap();
    file.write_all(b"ONE").unwrap();
    assert_eq!(
        fs::read(root.join("a")).unwrap(),
        b"ONE two",
        "not truncated"
    );
    let taken = top.file("a", FileAccess::CreateNew).unwrap_err();
    assert!(
        matches!(&taken, DirError::Io(e) if e.kind() == io::ErrorKind::AlreadyExists),
        "{taken:?}"
    );
    let mut file = top.file("b", FileAccess::CreateNew).unwrap();
    file.write_all(b"new").unwrap();
    drop(file);
    top.rename("b", "a").unwrap();
    assert_eq!(contents(top.file("a", FileAccess::Read).unwrap()), "new");
    let mut both = top.file("c", FileAccess::ReadWrite).unwrap();
    both.write_all(b"c").unwrap();
    drop(both);
    assert_eq!(contents(top.file("c", FileAccess::ReadWrite).unwrap()), "c");
    top.make_dir("d").unwrap();
    assert_eq!(
        top.make_dir("d").unwrap_err().kind(),
        io::ErrorKind::AlreadyExists
    );
    let below = top.dir("d").unwrap();
    below.file("x", FileAccess::Append).unwrap();
    assert_eq!(listed(&below), [entry("x", EntryKind::File)]);
    assert_eq!(
        listed(&top),
        [
            entry("a", EntryKind::File),
            entry("c", EntryKind::File),
            entry("d", EntryKind::Directory)
        ]
    );
    // A second listing begins at the first entry again.
    assert_eq!(listed(&top).len(), 3);
    // An entry of the other kind.
    assert!(matches!(top.dir("a"), Err(DirError::NotDirectory)));
    for access in [
        FileAccess::Read,
        FileAccess::Write,
        FileAccess::Append,
        FileAccess::ReadWrite,
    ] {
        let refused = top.file("d", access);
        assert!(matches!(refused, Err(DirError::NotFile)), "{refused:?}");
    }
    assert!(top.remove_file("d").is_err(), "no directory");
    top.remove_file("a").unwrap();
    assert_eq!(
        top.remove_file("a").unwrap_err().kind(),
        io::ErrorKind::NotFound
    );
    top.sync().unwrap();
    below.sync().unwrap();
    drop((top, below));
    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn a_name_is_one_entrys() {
    let root = scratch("names");
    fs::create_dir(root.join("d")).unwrap();
    fs::write(root.join("d/f"), b"").unwrap();
    let top = Dir::open(&root).unwrap();
    for name in ["", ".", "..", "d/f", "/", "a\0b"] {
        let refused = top.file(name, FileAccess::Read).unwrap_err();
        assert!(
            matches!(&refused, DirError::Io(e) if e.kind() == io::ErrorKind::InvalidInput),
            "{name:?}: {refused:?}"
        );
        assert!(top.dir(name).is_err(), "{name:?}");
        for result in [
            top.make_dir(name),
            top.remove_file(name),
            top.rename(name, "x"),
            top.rename("d", name),
        ] {
            assert_eq!(result.unwrap_err().kind(), io::ErrorKind::InvalidInput);
        }
    }
    drop(top);
    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn only_a_directory_is_opened_as_one() {
    let root = scratch("open");
    fs::write(root.join("f"), b"").unwrap();
    assert!(matches!(
        Dir::open(&root.join("f")),
        Err(DirError::NotDirectory)
    ));
    assert!(Dir::open(&root.join("missing")).unwrap_err().is_missing());
    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn a_private_file_is_new_and_its_owners_alone() {
    let root = scratch("private");
    let top = Dir::open(&root).unwrap();
    let mut file = top.file("key", FileAccess::CreatePrivate).unwrap();
    file.write_all(b"key").unwrap();
    drop(file);
    let again = top.file("key", FileAccess::CreatePrivate);
    assert!(
        matches!(&again, Err(DirError::Io(error)) if error.kind() == io::ErrorKind::AlreadyExists),
        "{again:?}"
    );
    assert_eq!(contents(top.file("key", FileAccess::Read).unwrap()), "key");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = |name| fs::metadata(root.join(name)).unwrap().permissions().mode() & 0o7777;
        assert_eq!(mode("key"), 0o600);
        // The others are as the process's umask leaves them, as `std`'s are.
        fs::write(root.join("std"), b"").unwrap();
        drop(top.file("plain", FileAccess::CreateNew).unwrap());
        assert_eq!(mode("plain"), mode("std"));
    }
    fs::remove_dir_all(&root).unwrap();
}

#[cfg(windows)]
#[test]
fn the_standing_of_a_directory_is_not_told_on_windows() {
    let root = scratch("standing");
    assert_eq!(
        Dir::open(&root).unwrap().standing().unwrap(),
        Standing::NotTold
    );
    fs::remove_dir_all(&root).unwrap();
}

#[cfg(unix)]
mod unix {
    use std::os::unix::fs::{MetadataExt, PermissionsExt, symlink};

    use super::*;

    #[test]
    fn the_standing_is_the_open_directorys_and_not_its_paths() {
        let root = scratch("standing");
        fs::create_dir(root.join("d")).unwrap();
        let set = |mode| fs::set_permissions(root.join("d"), fs::Permissions::from_mode(mode));
        set(0o700).unwrap();
        let dir = Dir::open(&root.join("d")).unwrap();
        assert_eq!(dir.standing().unwrap(), Standing::OwnerOnly);
        // It is read afresh, and one bit for the group or for others is told.
        for mode in [0o701, 0o710, 0o740, 0o704, 0o755, 0o1777] {
            set(mode).unwrap();
            assert_eq!(dir.standing().unwrap(), Standing::Open(mode));
        }
        // Another directory at the path changes nothing of the open one.
        fs::rename(root.join("d"), root.join("moved")).unwrap();
        fs::create_dir(root.join("d")).unwrap();
        set(0o700).unwrap();
        assert_eq!(dir.standing().unwrap(), Standing::Open(0o1777));
        // The file system's root is root's; whoever runs this is root or another.
        let top = Dir::open(std::path::Path::new("/")).unwrap();
        let mine = fs::metadata(&root).unwrap().uid() == fs::metadata("/").unwrap().uid();
        assert_eq!(top.standing().unwrap() == Standing::AnotherUsers, !mine);
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_link_is_refused_wherever_it_leads() {
        let root = scratch("links");
        let outside = scratch("links-outside");
        fs::write(outside.join("secret"), b"outside").unwrap();
        fs::create_dir(root.join("inside")).unwrap();
        symlink(&outside, root.join("out")).unwrap();
        symlink(outside.join("secret"), root.join("file")).unwrap();
        symlink(root.join("inside"), root.join("in")).unwrap();
        symlink(outside.join("nothing"), root.join("dangling")).unwrap();
        let top = Dir::open(&root).unwrap();
        for name in ["out", "file", "in", "dangling"] {
            let refused = top.dir(name);
            assert!(
                matches!(refused, Err(DirError::Link)),
                "{name}: {refused:?}"
            );
            for access in [
                FileAccess::Read,
                FileAccess::Write,
                FileAccess::Append,
                FileAccess::ReadWrite,
            ] {
                let refused = top.file(name, access);
                assert!(
                    matches!(refused, Err(DirError::Link)),
                    "{name}: {refused:?}"
                );
            }
            assert!(top.file(name, FileAccess::CreateNew).is_err());
            assert!(top.make_dir(name).is_err());
            assert!(matches!(Dir::open(&root.join(name)), Err(DirError::Link)));
        }
        assert!(!outside.join("nothing").exists(), "nothing made through it");
        let links = listed(&top);
        assert_eq!(links.len(), 5);
        assert!(links.contains(&entry("out", EntryKind::Other)));
        assert!(links.contains(&entry("inside", EntryKind::Directory)));
        // A rename and a removal concern the link itself.
        fs::write(root.join("new"), b"new").unwrap();
        top.rename("new", "file").unwrap();
        top.remove_file("out").unwrap();
        assert_eq!(fs::read(root.join("file")).unwrap(), b"new");
        assert_eq!(fs::read(outside.join("secret")).unwrap(), b"outside");
        fs::remove_dir_all(&root).unwrap();
        fs::remove_dir_all(&outside).unwrap();
    }

    #[test]
    fn a_directory_swapped_for_a_link_after_it_was_opened_is_still_itself() {
        // What a look before the open could not promise: the directory is open, then its name is
        // given to a link that leads elsewhere. Everything below goes to the directory that was
        // opened; a new look at the name meets the link.
        let root = scratch("swap");
        let outside = scratch("swap-outside");
        fs::write(outside.join("log"), b"outside").unwrap();
        fs::create_dir(root.join("node")).unwrap();
        fs::write(root.join("node/log"), b"inside").unwrap();
        let top = Dir::open(&root).unwrap();
        let node = top.dir("node").unwrap();
        fs::rename(root.join("node"), root.join("moved")).unwrap();
        symlink(&outside, root.join("node")).unwrap();
        assert_eq!(
            contents(node.file("log", FileAccess::Read).unwrap()),
            "inside"
        );
        let mut log = node.file("log", FileAccess::Append).unwrap();
        log.write_all(b"+").unwrap();
        node.file("new", FileAccess::CreateNew).unwrap();
        node.make_dir("d").unwrap();
        node.rename("new", "newer").unwrap();
        assert_eq!(listed(&node).len(), 3);
        node.remove_file("newer").unwrap();
        assert!(matches!(top.dir("node"), Err(DirError::Link)));
        assert_eq!(fs::read(root.join("moved/log")).unwrap(), b"inside+");
        assert_eq!(fs::read(outside.join("log")).unwrap(), b"outside");
        assert_eq!(fs::read_dir(&outside).unwrap().count(), 1);
        // The first directory too: its own name may lead elsewhere by now.
        fs::rename(&root, root.with_extension("moved")).unwrap();
        symlink(&outside, &root).unwrap();
        assert_eq!(top.entries().unwrap().len(), 2);
        assert!(top.file("log", FileAccess::Read).unwrap_err().is_missing());
        fs::remove_file(&root).unwrap();
        fs::remove_dir_all(root.with_extension("moved")).unwrap();
        fs::remove_dir_all(&outside).unwrap();
    }

    #[test]
    fn a_swap_in_a_loop_never_leads_an_open_outside() {
        // One thread gives the name `d` in turn to a directory and to a link that leads outside,
        // while another opens `d/f` through the handle: each open answers the file inside, or that
        // a link or nothing stands there, whatever happens between its steps. (That a look before
        // the open would not do is the test above: a race seldom meets so short a moment.)
        let root = scratch("race");
        let outside = scratch("race-outside");
        fs::write(outside.join("f"), b"outside").unwrap();
        fs::create_dir(root.join("real")).unwrap();
        fs::write(root.join("real/f"), b"inside").unwrap();
        symlink(&outside, root.join("link")).unwrap();
        let top = Dir::open(&root).unwrap();
        let done = std::sync::atomic::AtomicBool::new(false);
        let (mut inside, mut refused) = (0, 0);
        std::thread::scope(|threads| {
            threads.spawn(|| {
                while !done.load(std::sync::atomic::Ordering::Relaxed) {
                    for name in ["real", "link"] {
                        fs::rename(root.join(name), root.join("d")).unwrap();
                        fs::rename(root.join("d"), root.join(name)).unwrap();
                    }
                }
            });
            // Both answers often, however the threads are scheduled; far below the limit.
            let limit = std::time::Instant::now() + std::time::Duration::from_secs(60);
            while (inside < 1000 || refused < 1000) && std::time::Instant::now() < limit {
                match top.dir("d").and_then(|d| d.file("f", FileAccess::Read)) {
                    Ok(file) => {
                        assert_eq!(contents(file), "inside");
                        inside += 1;
                    }
                    Err(DirError::Link | DirError::NotDirectory) => refused += 1,
                    Err(error) => assert!(error.is_missing(), "{error:?}"),
                }
            }
            done.store(true, std::sync::atomic::Ordering::Relaxed);
        });
        assert!(
            inside >= 1000 && refused >= 1000,
            "{inside} inside, {refused} refused"
        );
        fs::remove_dir_all(&root).unwrap();
        fs::remove_dir_all(&outside).unwrap();
    }

    #[test]
    fn a_pipe_in_a_files_place_is_refused_at_once() {
        let root = scratch("pipe");
        let made = std::process::Command::new("mkfifo")
            .arg(root.join("p"))
            .status()
            .unwrap();
        assert!(made.success());
        let top = Dir::open(&root).unwrap();
        for access in [FileAccess::Read, FileAccess::Append, FileAccess::Write] {
            let refused = top.file("p", access);
            assert!(matches!(refused, Err(DirError::NotFile)), "{refused:?}");
        }
        assert_eq!(listed(&top), [entry("p", EntryKind::Other)]);
        fs::remove_dir_all(&root).unwrap();
    }
}

#[cfg(windows)]
mod windows {
    use super::*;

    #[test]
    fn a_junction_is_refused_and_an_open_directory_keeps_its_name() {
        let root = scratch("junction");
        let outside = scratch("junction-outside");
        fs::write(outside.join("f"), b"outside").unwrap();
        fs::create_dir(root.join("node")).unwrap();
        // `cmd` takes no verbatim path (`\\?\C:\…`), which `canonicalize` answers.
        let plain = |path: &std::path::Path| {
            let text = path.to_str().unwrap();
            text.strip_prefix(r"\\?\").unwrap_or(text).to_string()
        };
        let made = std::process::Command::new("cmd")
            .args(["/c", "mklink", "/J"])
            .arg(plain(&root.join("out")))
            .arg(plain(&outside))
            .status()
            .unwrap();
        assert!(made.success());
        let top = Dir::open(&root).unwrap();
        assert!(matches!(top.dir("out"), Err(DirError::Link)));
        assert!(matches!(Dir::open(&root.join("out")), Err(DirError::Link)));
        let node = top.dir("node").unwrap();
        assert!(
            fs::rename(root.join("node"), root.join("moved")).is_err(),
            "held by its name while it is open"
        );
        drop(node);
        fs::rename(root.join("node"), root.join("moved")).unwrap();
        drop(top);
        fs::remove_dir_all(&root).unwrap();
        fs::remove_dir_all(&outside).unwrap();
    }

    #[test]
    fn a_first_directory_is_removed_while_it_is_open() {
        // `manytalk test` removes its scratch directory while its session still holds it.
        let root = scratch("removed");
        let top = Dir::open(&root).unwrap();
        fs::write(root.join("f"), b"").unwrap();
        fs::remove_dir_all(&root).unwrap();
        assert!(!root.exists());
        drop(top);
    }
}
