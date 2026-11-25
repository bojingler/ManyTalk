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

/// The soft limit on this process's open descriptors, or `None` where there is none or it cannot
/// be read (the module documentation).
pub fn descriptor_limit() -> Option<u64> {
    imp::descriptor_limit()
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
