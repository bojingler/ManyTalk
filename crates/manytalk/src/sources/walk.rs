//! The walk over the source files that a tool call begins with: every Tonel file of the root with what its
//! directory says of it, without reading one.
//!
//! # One walk for two questions
//!
//! Before each call two things are asked of all files: which differ from what the image last read or wrote there
//! ([`super::Sources::diverged`]), and whether they are still what the last unit and the writes since left
//! ([`crate::journal::Journal::compare`]). Each went over all files by itself. Each walk has a number now, which the first
//! answers with, and the call that asked gives it to the second: that takes the walk with this number if no later poll has
//! replaced it and this process has begun or ended no write since ([`crate::journal::Journal::leave`]). Without a
//! number, as before a unit closes, or after an approval that took its time, it makes its own. So each answer is as fresh
//! as the call is: what somebody has changed before the call began is in the walk.
//!
//! # What a file's directory says
//!
//! Size and time come with the name where the system gives them so ([`std::fs::DirEntry::metadata`]): on
//! Windows in the listing itself, where opening each file took most of the time. NTFS renews them there when the
//! file is closed, so a file that an editor still has open counts once it is closed, and one with a second name (a hard
//! link) that was written through the other counts as unchanged. A save is not decided by that: the host looks at the
//! file itself before it writes it.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::time::SystemTime;

use super::Stamp;
use crate::journal::is_listed_path;

/// A Tonel file of the root.
#[derive(Clone, Debug)]
pub(crate) struct Found {
    /// Its path relative to the root, `Package/File.st`.
    pub(crate) rel: String,
    pub(super) stamp: Stamp,
}

impl Found {
    pub(crate) fn size(&self) -> u64 {
        self.stamp.size
    }

    pub(crate) fn modified(&self) -> Option<SystemTime> {
        self.stamp.modified
    }
}

/// What a walk found.
#[derive(Debug)]
pub(crate) struct Walk {
    /// Which one it is, of this process.
    pub(crate) number: u64,
    /// Before the first file was looked at.
    pub(crate) started: SystemTime,
    /// The files in the order of their paths.
    pub(crate) files: Vec<Found>,
}

/// How many threads a walk takes at most, and for how many directories it takes another one. Over 20,000 files in
/// 200 directories one took 49 ms on macOS, four 23; eight took 20, for half as much processor time again.
const THREADS: usize = 4;
const DIRECTORIES_A_THREAD: usize = 8;

static NUMBER: AtomicU64 = AtomicU64::new(0);

#[cfg(test)]
thread_local! {
    /// The walks that this thread made.
    pub(crate) static MADE: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

impl Walk {
    /// The directories that a build reads: those with a `package.st`.
    pub(crate) fn packages(&self) -> HashSet<&str> {
        (self.files.iter())
            .filter_map(|file| file.rel.strip_suffix("/package.st"))
            .collect()
    }

    /// The class and extension files in the other directories, which no build reads.
    pub(crate) fn unread(&self) -> Vec<String> {
        let packages = self.packages();
        (self.files.iter())
            .filter(|file| is_code(&file.rel) && !packages.contains(directory(&file.rel)))
            .map(|file| file.rel.clone())
            .collect()
    }
}

/// The directory of the file `rel`.
pub(crate) fn directory(rel: &str) -> &str {
    rel.split_once('/').map_or("", |(directory, _)| directory)
}

fn is_code(rel: &str) -> bool {
    rel.ends_with(".class.st") || rel.ends_with(".extension.st")
}

/// The class and extension files in the directory `package` of `root`, which has no `package.st`; none where it
/// has one.
pub(crate) fn unread_in(root: &Path, package: &str) -> Vec<String> {
    let path = root.join(package);
    let mut files = Vec::new();
    if !path.join("package.st").is_file() {
        files_of(package, &path, &mut files);
    }
    let mut files: Vec<String> = (files.into_iter().map(|file| file.rel))
        .filter(|rel| is_code(rel))
        .collect();
    files.sort();
    files
}

/// The Tonel files of `root` as the build reads them, and those in directories without a `package.st`, which it passes over: every regular `*.st` file in a directory one level below it,
/// no link followed, whose path a manifest takes. A directory that can't be read has none.
pub(crate) fn walk(root: &Path) -> Result<Walk, String> {
    #[cfg(test)]
    MADE.with(|count| count.set(count.get() + 1));
    let started = SystemTime::now();
    let entries =
        fs::read_dir(root).map_err(|error| format!("cannot read the sources root: {error}"))?;
    let packages: Vec<(String, PathBuf)> = entries
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
        .filter_map(|entry| Some((entry.file_name().to_str()?.to_string(), entry.path())))
        .collect();
    let most = std::thread::available_parallelism().map_or(1, usize::from);
    let threads = (packages.len() / DIRECTORIES_A_THREAD).clamp(1, most.min(THREADS));
    let next = AtomicUsize::new(0);
    let some = || {
        let mut files = Vec::new();
        while let Some((package, path)) = packages.get(next.fetch_add(1, Ordering::Relaxed)) {
            files_of(package, path, &mut files);
        }
        files
    };
    let mut files = if threads == 1 {
        some()
    } else {
        std::thread::scope(|scope| {
            let others: Vec<_> = (1..threads).map(|_| scope.spawn(some)).collect();
            let mut files = some();
            for other in others {
                files.extend(
                    other
                        .join()
                        .unwrap_or_else(|panic| std::panic::resume_unwind(panic)),
                );
            }
            files
        })
    };
    files.sort_by(|a, b| a.rel.cmp(&b.rel));
    Ok(Walk {
        number: NUMBER.fetch_add(1, Ordering::Relaxed) + 1,
        started,
        files,
    })
}

/// Adds the Tonel files of the directory `path` of `package`.
fn files_of(package: &str, path: &Path, files: &mut Vec<Found>) {
    for file in fs::read_dir(path).into_iter().flatten().flatten() {
        crate::supervisor::host_step();
        let name = file.file_name();
        let (Some(name), Ok(meta)) = (name.to_str(), file.metadata()) else {
            continue;
        };
        let rel = format!("{package}/{name}");
        if meta.file_type().is_file() && is_listed_path(&rel) {
            let stamp = Stamp::of(&meta);
            files.push(Found { rel, stamp });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The same files whether one thread goes over the directories or several, in the order of their paths, and
    /// none that the build doesn't read.
    #[test]
    fn a_walk_finds_what_the_build_reads_with_one_thread_and_with_several() {
        for directories in [1, 3, DIRECTORIES_A_THREAD * 3] {
            let root = mt_scratch::path(&format!("manytalk-walk-{directories}"));
            let mut expected = Vec::new();
            for number in 0..directories {
                let package = format!("P{number}");
                let inner = root.join(&package).join("Inner");
                fs::create_dir_all(&inner).unwrap();
                fs::write(inner.join("Deep.class.st"), "deep").unwrap();
                for name in [
                    "package.st",
                    "A.class.st",
                    "notes.txt",
                    ".A.class.st.writing-1-0",
                ] {
                    fs::write(root.join(&package).join(name), format!("{number}")).unwrap();
                    if name.ends_with(".st") {
                        expected.push((format!("{package}/{name}"), number.to_string().len()));
                    }
                }
            }
            fs::write(root.join("Loose.class.st"), "loose").unwrap();
            expected.sort();
            let walk = walk(&root).unwrap();
            let found: Vec<_> = (walk.files.iter())
                .map(|file| (file.rel.clone(), file.size() as usize))
                .collect();
            assert_eq!(found, expected);
            // What the directory says is what the file itself says.
            for file in &walk.files {
                let meta =
                    fs::symlink_metadata(super::super::path_under(&root, &file.rel)).unwrap();
                assert_eq!(file.stamp, Stamp::of(&meta), "{}", file.rel);
            }
            fs::remove_dir_all(&root).unwrap();
        }
        assert!(walk(Path::new("no such directory")).is_err());
    }
}
