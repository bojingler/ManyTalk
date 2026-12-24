//! The data directory's operations on real files (ADR-T01 F row H5; slice tessera-hood-data, on
//! the branch TESSERA): through the synchronous façade and a submission to the pool, as a host
//! runs them, against a canonical directory of the test's own.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use mt_net::data::{MAX_READ_BYTES, execute};
use mt_net::{
    DataKind, DataOperation, DataPath, DataRoot, NetError, NetErrorKind, Operation, Outcome,
    ServicePool, SyncNet,
};

/// A fresh, canonical directory of the test's own, removed first if a run before left it.
fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("mt-net-data-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir.canonicalize().unwrap()
}

/// `kind` on `path` under `root`, executed as a pool thread executes it.
fn run(root: &Path, path: &str, kind: DataKind) -> Result<Outcome, NetError> {
    execute(&DataOperation::new(
        DataRoot::open(root)?,
        DataPath::parse(path)?,
        kind,
    )?)
}

fn append(root: &Path, path: &str, bytes: &[u8], sync: bool) -> Result<Outcome, NetError> {
    run(
        root,
        path,
        DataKind::Append {
            bytes: bytes.to_vec(),
            sync,
        },
    )
}

fn read(root: &Path, path: &str, offset: u64, count: usize) -> Result<Outcome, NetError> {
    run(root, path, DataKind::Read { offset, count })
}

fn list(root: &Path, path: &str) -> Vec<(String, bool)> {
    match run(root, path, DataKind::List).unwrap() {
        Outcome::DataEntries(entries) => entries,
        other => panic!("{other:?}"),
    }
}

fn entry(name: &str, directory: bool) -> (String, bool) {
    (name.to_string(), directory)
}

fn refused(result: Result<Outcome, NetError>) -> NetErrorKind {
    result.expect_err("refused").kind
}

#[test]
fn appends_make_the_file_and_its_directories_and_answer_the_new_size() {
    let root = scratch("append");
    assert_eq!(
        append(&root, "log/a/0001.seg", b"one", false).unwrap(),
        Outcome::DataWritten(3)
    );
    assert_eq!(
        append(&root, "log/a/0001.seg", b"-two", true).unwrap(),
        Outcome::DataWritten(7)
    );
    // A file it made, with sync: its directory entries synced too (nothing to observe but success).
    assert_eq!(
        append(&root, "log/b/c/fresh", b"x", true).unwrap(),
        Outcome::DataWritten(1)
    );
    // An empty append makes the file and answers its size.
    assert_eq!(
        append(&root, "empty", b"", true).unwrap(),
        Outcome::DataWritten(0)
    );
    assert_eq!(fs::read(root.join("log/a/0001.seg")).unwrap(), b"one-two");
    assert!(root.join("log/b/c").is_dir());
    assert_eq!(fs::read(root.join("empty")).unwrap(), b"");
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn reads_answer_a_range_shorter_at_the_end_and_a_missing_file_fails() {
    let root = scratch("read");
    append(&root, "f", b"0123456789", false).unwrap();
    let bytes = |offset, count| match read(&root, "f", offset, count).unwrap() {
        Outcome::FileContents(bytes) => bytes,
        other => panic!("{other:?}"),
    };
    assert_eq!(bytes(0, 10), b"0123456789");
    assert_eq!(bytes(3, 4), b"3456");
    assert_eq!(bytes(8, 100), b"89", "shorter at the end");
    assert_eq!(bytes(10, 5), b"", "empty at the end");
    assert_eq!(bytes(1_000, 5), b"", "empty past it");
    assert_eq!(bytes(2, 0), b"");
    assert_eq!(
        refused(read(&root, "missing", 0, 1)),
        NetErrorKind::Io(std::io::ErrorKind::NotFound)
    );
    assert_eq!(
        refused(read(&root, "no/such/dir", 0, 1)),
        NetErrorKind::Io(std::io::ErrorKind::NotFound)
    );
    // At most 16 MiB a call, refused before any I/O.
    assert_eq!(
        refused(read(&root, "f", 0, MAX_READ_BYTES + 1)),
        NetErrorKind::InvalidArgument
    );
    // A larger file is read in parts: the bound is a call's, not the file's.
    let large = vec![7u8; MAX_READ_BYTES + 5];
    run(&root, "large", DataKind::Replace { bytes: large }).unwrap();
    assert_eq!(
        bytes_of(read(&root, "large", 0, MAX_READ_BYTES)).len(),
        MAX_READ_BYTES
    );
    assert_eq!(
        bytes_of(read(&root, "large", MAX_READ_BYTES as u64, MAX_READ_BYTES)),
        [7u8; 5]
    );
    let _ = fs::remove_dir_all(&root);
}

fn bytes_of(result: Result<Outcome, NetError>) -> Vec<u8> {
    match result.unwrap() {
        Outcome::FileContents(bytes) => bytes,
        other => panic!("{other:?}"),
    }
}

#[test]
fn sizes_listings_and_deletes() {
    let root = scratch("list");
    assert_eq!(
        run(&root, "f", DataKind::Size).unwrap(),
        Outcome::DataSize(None)
    );
    assert_eq!(
        run(&root, "no/f", DataKind::Size).unwrap(),
        Outcome::DataSize(None)
    );
    append(&root, "f", b"abc", false).unwrap();
    assert_eq!(
        run(&root, "f", DataKind::Size).unwrap(),
        Outcome::DataSize(Some(3))
    );
    // Sorted bytewise: upper case before lower case, `-` and `.` before digits. (Names that differ
    // in case alone are one file on macOS's and Windows' file systems.)
    for name in ["b", "C", "a.x", "a-x", "a0"] {
        append(&root, &format!("d/{name}"), b"", false).unwrap();
    }
    fs::create_dir(root.join("d/sub")).unwrap();
    assert_eq!(
        list(&root, "d"),
        [
            entry("C", false),
            entry("a-x", false),
            entry("a.x", false),
            entry("a0", false),
            entry("b", false),
            entry("sub", true),
        ]
    );
    assert_eq!(list(&root, ""), [entry("d", true), entry("f", false)]);
    assert_eq!(list(&root, "missing"), [], "a missing directory is empty");
    assert_eq!(list(&root, "d/sub"), []);
    // A name the rules refuse is left out: the image could not name it.
    fs::write(root.join("d/with space"), b"").unwrap();
    assert!(!list(&root, "d").contains(&entry("with space", false)));
    // Deletes: a file removed, a missing one no error.
    assert_eq!(
        run(&root, "d/b", DataKind::Delete).unwrap(),
        Outcome::DataDeleted(true)
    );
    assert_eq!(
        run(&root, "d/b", DataKind::Delete).unwrap(),
        Outcome::DataDeleted(false)
    );
    assert_eq!(
        run(&root, "nothing/here", DataKind::Delete).unwrap(),
        Outcome::DataDeleted(false)
    );
    assert!(!root.join("d/b").exists());
    // A directory is no file: neither sized, deleted, read, appended to, replaced nor truncated.
    for kind in [
        DataKind::Size,
        DataKind::Delete,
        DataKind::Read {
            offset: 0,
            count: 1,
        },
        DataKind::Append {
            bytes: vec![1],
            sync: false,
        },
        DataKind::Replace { bytes: vec![1] },
        DataKind::Truncate { size: 0 },
    ] {
        assert_eq!(
            refused(run(&root, "d/sub", kind.clone())),
            NetErrorKind::InvalidArgument,
            "{kind:?}"
        );
    }
    assert!(root.join("d/sub").is_dir());
    // A file is no directory on the way.
    assert_eq!(
        refused(append(&root, "f/inner", b"x", false)),
        NetErrorKind::InvalidArgument
    );
    assert_eq!(
        refused(run(&root, "f", DataKind::List)),
        NetErrorKind::InvalidArgument
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn a_replace_is_whole_and_leaves_no_temporary_file() {
    let root = scratch("replace");
    assert_eq!(
        run(
            &root,
            "state/term",
            DataKind::Replace {
                bytes: b"term 1".to_vec()
            }
        )
        .unwrap(),
        Outcome::DataWritten(6)
    );
    assert_eq!(
        run(
            &root,
            "state/term",
            DataKind::Replace {
                bytes: b"t2".to_vec()
            }
        )
        .unwrap(),
        Outcome::DataWritten(2)
    );
    assert_eq!(fs::read(root.join("state/term")).unwrap(), b"t2");
    // Nothing but the file beside it: the temporary file was renamed over it.
    assert_eq!(list(&root, "state"), [entry("term", false)]);
    let names: Vec<_> = fs::read_dir(root.join("state"))
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(names, ["term"]);
    // An empty replace leaves an empty file.
    run(&root, "state/term", DataKind::Replace { bytes: Vec::new() }).unwrap();
    assert_eq!(fs::read(root.join("state/term")).unwrap(), b"");
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn a_truncate_shortens_a_file_and_never_lengthens_one() {
    let root = scratch("truncate");
    append(&root, "log/seg", b"record-1record-2torn", true).unwrap();
    assert_eq!(
        run(&root, "log/seg", DataKind::Truncate { size: 16 }).unwrap(),
        Outcome::DataWritten(16)
    );
    assert_eq!(fs::read(root.join("log/seg")).unwrap(), b"record-1record-2");
    // To its own size: nothing changes.
    assert_eq!(
        run(&root, "log/seg", DataKind::Truncate { size: 16 }).unwrap(),
        Outcome::DataWritten(16)
    );
    assert_eq!(
        refused(run(&root, "log/seg", DataKind::Truncate { size: 17 })),
        NetErrorKind::InvalidArgument
    );
    assert_eq!(fs::metadata(root.join("log/seg")).unwrap().len(), 16);
    assert_eq!(
        refused(run(&root, "log/missing", DataKind::Truncate { size: 0 })),
        NetErrorKind::Io(std::io::ErrorKind::NotFound)
    );
    assert_eq!(
        run(&root, "log/seg", DataKind::Truncate { size: 0 }).unwrap(),
        Outcome::DataWritten(0)
    );
    // An append after it continues at the new end.
    assert_eq!(
        append(&root, "log/seg", b"x", false).unwrap(),
        Outcome::DataWritten(1)
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn the_operations_run_on_the_pool_as_a_host_submits_them() {
    // ADR-011 B.3: a host submits the operation and takes its completion; `SyncNet` runs it as a
    // process outside the scheduler does.
    let root = scratch("pool");
    let pool = ServicePool::new(2);
    let granted = DataRoot::open(&root).unwrap();
    let operation = DataOperation::new(
        granted.clone(),
        DataPath::parse("log/1").unwrap(),
        DataKind::Append {
            bytes: b"abc".to_vec(),
            sync: true,
        },
    )
    .unwrap();
    let id = pool.submit(Operation::Data(operation)).unwrap();
    let completion = pool
        .completions()
        .wait_for(id, Some(Duration::from_secs(5)))
        .unwrap();
    assert_eq!(completion.result, Ok(Outcome::DataWritten(3)));
    pool.shutdown();
    let net = SyncNet::new(1);
    let listed = net
        .data(DataOperation::new(granted, DataPath::default(), DataKind::List).unwrap())
        .unwrap();
    assert_eq!(listed, Outcome::DataEntries(vec![entry("log", true)]));
    let _ = fs::remove_dir_all(&root);
}

/// No symbolic link is followed out of the directory, nor inside it: a link where a directory of
/// the path stands, or where the file stands, is refused, whatever it points at; the target is
/// left as it was, and a listing leaves links out.
#[cfg(unix)]
#[test]
fn a_symbolic_link_is_never_followed() {
    use std::os::unix::fs::symlink;
    let root = scratch("links");
    let outside = scratch("links-outside");
    fs::write(outside.join("secret"), b"outside").unwrap();
    symlink(&outside, root.join("out")).unwrap();
    symlink(outside.join("secret"), root.join("file-link")).unwrap();
    fs::create_dir(root.join("inside")).unwrap();
    symlink(root.join("inside"), root.join("in")).unwrap();
    for (path, kind) in [
        (
            "out/secret",
            DataKind::Read {
                offset: 0,
                count: 7,
            },
        ),
        (
            "out/secret",
            DataKind::Append {
                bytes: b"!".to_vec(),
                sync: false,
            },
        ),
        (
            "out/new",
            DataKind::Replace {
                bytes: b"!".to_vec(),
            },
        ),
        ("out/secret", DataKind::Delete),
        ("out/secret", DataKind::Size),
        ("out/secret", DataKind::Truncate { size: 0 }),
        ("out", DataKind::List),
        (
            "file-link",
            DataKind::Read {
                offset: 0,
                count: 7,
            },
        ),
        (
            "file-link",
            DataKind::Append {
                bytes: b"!".to_vec(),
                sync: false,
            },
        ),
        (
            "file-link",
            DataKind::Replace {
                bytes: b"!".to_vec(),
            },
        ),
        ("file-link", DataKind::Delete),
        ("file-link", DataKind::Size),
        ("file-link", DataKind::Truncate { size: 0 }),
        (
            "in/x",
            DataKind::Append {
                bytes: b"!".to_vec(),
                sync: false,
            },
        ),
    ] {
        assert_eq!(
            refused(run(&root, path, kind.clone())),
            NetErrorKind::InvalidArgument,
            "{path} {kind:?}"
        );
    }
    assert_eq!(fs::read(outside.join("secret")).unwrap(), b"outside");
    assert_eq!(fs::read_dir(&outside).unwrap().count(), 1);
    assert_eq!(fs::read_dir(root.join("inside")).unwrap().count(), 0);
    assert!(root.join("file-link").is_symlink());
    assert_eq!(list(&root, ""), [entry("inside", true)]);
    let _ = fs::remove_dir_all(&root);
    let _ = fs::remove_dir_all(&outside);
}

/// ADR-T01 F row H5, the branch's decision T48: the granted directory is the one that was opened.
/// Its path given to a link afterwards, or a directory of a file's path swapped for one, leads no
/// operation elsewhere.
#[cfg(unix)]
#[test]
fn an_operation_stays_in_the_directory_that_was_granted() {
    use std::os::unix::fs::symlink;
    let root = scratch("granted");
    let outside = scratch("granted-outside");
    fs::create_dir(outside.join("log")).unwrap();
    fs::write(outside.join("log/1"), b"outside").unwrap();
    append(&root, "log/1", b"inside", true).unwrap();
    let granted = DataRoot::open(&root).unwrap();
    let on = |path: &str, kind| {
        execute(&DataOperation::new(granted.clone(), DataPath::parse(path).unwrap(), kind).unwrap())
    };
    let moved = root.with_extension("moved");
    let _ = fs::remove_dir_all(&moved);
    fs::rename(&root, &moved).unwrap();
    symlink(&outside, &root).unwrap();
    let whole = DataKind::Read {
        offset: 0,
        count: 100,
    };
    assert_eq!(
        on("log/1", whole.clone()).unwrap(),
        Outcome::FileContents(b"inside".to_vec())
    );
    on("log/2", DataKind::Replace { bytes: vec![1] }).unwrap();
    assert!(moved.join("log/2").is_file());
    // A new grant of the path that is a link now.
    assert_eq!(
        DataRoot::open(&root).unwrap_err().kind,
        NetErrorKind::InvalidArgument
    );
    // A directory of the path swapped.
    fs::rename(moved.join("log"), moved.join("old")).unwrap();
    symlink(outside.join("log"), moved.join("log")).unwrap();
    for kind in [whole, DataKind::Delete, DataKind::Size] {
        assert_eq!(refused(on("log/1", kind)), NetErrorKind::InvalidArgument);
    }
    assert_eq!(fs::read(outside.join("log/1")).unwrap(), b"outside");
    assert_eq!(fs::read_dir(outside.join("log")).unwrap().count(), 1);
    fs::remove_file(&root).unwrap();
    let _ = fs::remove_dir_all(&moved);
    let _ = fs::remove_dir_all(&outside);
}
