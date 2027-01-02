//! The process's descriptor limit (ADR-035 C.5, D.3; slice WS-RJ3): the soft limit on its open
//! files, which bounds how many connections a served port may hold (`mt_net::admission`). No
//! foreign function (ADR-007):
//!
//! - Linux: the soft column of the `Max open files` row of `/proc/self/limits`, read as a file.
//! - macOS and every other POSIX system: `ulimit -n` of `/bin/sh -c`, run as a process — a child
//!   inherits its parent's limits, so the shell prints this process's own.
//! - Windows: none. Windows counts no socket against a descriptor limit (the C runtime's limit
//!   holds its own file descriptors alone), so the caller takes its default.
//!
//! `unlimited`, a process that cannot run and a file that cannot be read answer `None`.
//!
//! And room for them, on Linux ([`make_room_for_descriptors`]).

/// The soft limit on this process's open descriptors, or `None` where there is none or it cannot
/// be read (the module documentation).
pub fn descriptor_limit() -> Option<u64> {
    imp::descriptor_limit()
}

/// The descriptor that [`make_room_for_descriptors`] reaches under the soft limit `limit`: the
/// largest power of two below it, since the table doubles there and then holds all that the limit
/// allows, with the places above left to whoever needs one meanwhile. At most 1,024, for a table of
/// 2,048: a TESSERA node has 1,024 callers at most, and some hundred descriptors more.
#[cfg(any(target_os = "linux", test))]
fn room_within(limit: Option<u64>) -> u64 {
    const MOST: u64 = 1_024;
    limit.map_or(MOST, |limit| {
        let below = limit.saturating_sub(1).checked_ilog2();
        below.map_or(0, |power| (1 << power).min(MOST))
    })
}

/// Makes this process's table of open descriptors large, before its first thread: on Linux alone,
/// and as far as the soft limit allows.
///
/// Linux begins with room for 64 and enlarges the table at 64, 128, 256, 512 and 1,024
/// (`expand_fdtable` in the kernel's `fs/file.c`). Where several threads share the table it waits
/// then, in `synchronize_rcu`, until the others "have finished their rcu_read_lock_sched()
/// section", which means for a pass of every processor of the machine; and each thread that needs a
/// place beyond the old table waits for that. On a busy machine with 128 processors this took up
/// to five seconds, in which a server took no connection. A single thread doesn't wait, and the
/// table never shrinks. So this is called before the process has a second thread; later it is right
/// too, and waits itself.
///
/// It duplicates the standard input, which the runtime of Rust keeps open, and closes the
/// duplicates again: at most 0.2 ms, where opening `/dev/null` as often takes 1 ms.
pub fn make_room_for_descriptors() {
    #[cfg(target_os = "linux")]
    {
        use std::os::fd::{AsFd, AsRawFd};
        let room = room_within(descriptor_limit());
        let stdin = std::io::stdin();
        let mut held = Vec::new();
        while let Ok(next) = stdin.as_fd().try_clone_to_owned() {
            let enough = u64::try_from(next.as_raw_fd()).is_ok_and(|number| number >= room);
            held.push(next);
            if enough {
                break;
            }
        }
    }
}

/// The soft limit in the text of `/proc/self/limits` (Linux): the first number after `Max open
/// files`; `None` for `unlimited` or no such row.
pub fn limit_of_proc_limits(text: &str) -> Option<u64> {
    text.lines()
        .find_map(|line| line.strip_prefix("Max open files"))
        .and_then(|rest| rest.split_whitespace().next())
        .and_then(|soft| soft.parse().ok())
}

/// The limit `ulimit -n` printed: a number, or `None` for `unlimited` or anything else.
pub fn limit_of_ulimit(text: &str) -> Option<u64> {
    text.trim().parse().ok()
}

#[cfg(target_os = "linux")]
mod imp {
    pub(super) fn descriptor_limit() -> Option<u64> {
        super::limit_of_proc_limits(&std::fs::read_to_string("/proc/self/limits").ok()?)
    }
}

#[cfg(all(unix, not(target_os = "linux")))]
mod imp {
    pub(super) fn descriptor_limit() -> Option<u64> {
        let output = std::process::Command::new("/bin/sh")
            .args(["-c", "ulimit -n"])
            .stdin(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .output()
            .ok()?;
        if !output.status.success() {
            return None;
        }
        super::limit_of_ulimit(std::str::from_utf8(&output.stdout).ok()?)
    }
}

#[cfg(not(unix))]
mod imp {
    pub(super) fn descriptor_limit() -> Option<u64> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_limit_is_read_from_both_forms() {
        let proc = "Limit                     Soft Limit           Hard Limit           Units     \n\
                    Max cpu time              unlimited            unlimited            seconds   \n\
                    Max open files            1024                 524288               files     \n";
        assert_eq!(limit_of_proc_limits(proc), Some(1024));
        assert_eq!(
            limit_of_proc_limits("Max open files            unlimited            unlimited  files"),
            None
        );
        assert_eq!(limit_of_proc_limits("Max processes 10 10 processes"), None);
        assert_eq!(limit_of_ulimit("256\n"), Some(256));
        assert_eq!(limit_of_ulimit("unlimited\n"), None);
        assert_eq!(limit_of_ulimit(""), None);
    }

    #[test]
    fn room_is_made_for_what_the_limit_allows_and_places_stay_free() {
        let room = [
            (Some(1_024), 512),
            (Some(1_025), 1_024),
            (Some(524_288), 1_024),
            (None, 1_024),
            (Some(1_000), 512),
            (Some(256), 128),
            (Some(65), 64),
            (Some(2), 1),
            (Some(1), 0),
            (Some(0), 0),
        ];
        for (limit, reached) in room {
            assert_eq!(room_within(limit), reached, "{limit:?}");
        }
    }

    /// Each doubles at a power of two, so that a table that holds descriptor 512 holds 1,023.
    #[cfg(target_os = "linux")]
    #[test]
    fn the_table_of_descriptors_is_made_large_once() {
        let size = || -> u64 {
            let status = std::fs::read_to_string("/proc/self/status").expect("its own status");
            let row = status.lines().find_map(|line| line.strip_prefix("FDSize:"));
            row.and_then(|size| size.trim().parse().ok())
                .expect("a size")
        };
        make_room_for_descriptors();
        let made = size();
        assert!(made > room_within(descriptor_limit()), "{made}");
        make_room_for_descriptors();
        assert_eq!(size(), made);
    }

    #[test]
    fn this_process_has_a_limit_on_posix() {
        let limit = descriptor_limit();
        if cfg!(unix) {
            // The test's own limit, unless it is unlimited.
            assert!(limit.is_none_or(|limit| limit > 0), "{limit:?}");
        } else {
            assert_eq!(limit, None);
        }
    }
}
