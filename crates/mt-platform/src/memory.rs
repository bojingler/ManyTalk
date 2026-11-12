//! The machine's memory as the heap's default ceiling counts it (ADR-032 E.8, D.8): physical
//! memory, lowered to a container's limit where one is set and lower.
//!
//! - macOS: `hw.memsize` through `sysctlbyname` (D.8's foreign function), else the same value from
//!   `/usr/sbin/sysctl -n hw.memsize` run as a process (D.8's `std`-only fallback).
//! - Linux: `MemTotal` of `/proc/meminfo`, lowered to the process's cgroup `memory.max` (cgroup
//!   v2, the process's group and its parents) or `memory.limit_in_bytes` (v1): files, no foreign
//!   function (D.8's Linux row).
//! - Windows: `GlobalMemoryStatusEx`'s physical total, lowered to the process's Job Object's
//!   process or job memory limit (`QueryInformationJobObject`) where one is set.
//!
//! Where nothing answers, [`physical_memory`] answers `None` and the caller takes its fixed
//! default (E.8: a 4 GiB ceiling).

/// The memory a process may count on (ADR-032 E.8): the machine's physical memory and a limit
/// its container sets, both in bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Memory {
    /// The machine's physical memory.
    pub physical: u64,
    /// A container's limit for this process where one is set: a cgroup's `memory.max` on Linux, a
    /// Job Object's process or job memory limit on Windows; `None` on macOS.
    pub limit: Option<u64>,
}

impl Memory {
    /// The bytes the heap's ceiling counts from: the physical memory, lowered to the limit.
    pub fn bytes(&self) -> u64 {
        match self.limit {
            Some(limit) => limit.min(self.physical),
            None => self.physical,
        }
    }
}

/// The machine's memory and its container's limit ([`Memory`]), or `None` where neither the
/// system's function nor its fallback answers (ADR-032 D.8, E.8).
pub fn memory() -> Option<Memory> {
    imp::memory()
}

/// The bytes of memory this process may count on (ADR-032 E.8): the machine's physical memory,
/// lowered to a cgroup's (Linux) or Job Object's (Windows) memory limit where one is set and
/// lower; `None` where nothing answers. Read afresh at every call; nothing is cached.
pub fn physical_memory() -> Option<u64> {
    memory().map(|memory| memory.bytes())
}

/// `MemTotal` of a `/proc/meminfo` text, in bytes (the file counts kB, 1 024 bytes).
// Compiled everywhere for its tests; read on Linux alone.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub(crate) fn parse_meminfo_total(text: &str) -> Option<u64> {
    let line = text.lines().find(|line| line.starts_with("MemTotal:"))?;
    let mut fields = line["MemTotal:".len()..].split_whitespace();
    let amount: u64 = fields.next()?.parse().ok()?;
    match fields.next() {
        Some("kB") => amount.checked_mul(1024),
        None => Some(amount),
        Some(_) => None,
    }
}

/// A cgroup's memory limit file (`memory.max`: a number of bytes or `max`; v1's
/// `memory.limit_in_bytes`: a number, near 2⁶³ for none), `None` for no limit.
// Compiled everywhere for its tests; read on Linux alone.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub(crate) fn parse_cgroup_limit(text: &str) -> Option<u64> {
    let text = text.trim();
    if text == "max" {
        return None;
    }
    let bytes: u64 = text.parse().ok()?;
    // cgroup v1 writes "no limit" as the largest page-aligned value below 2⁶³.
    (bytes < 1 << 62).then_some(bytes)
}

/// The cgroup paths of `/proc/self/cgroup`: v2's unified group (`0::/path`) and v1's memory
/// controller's (`n:...memory...:/path`), each when present.
// Compiled everywhere for its tests; read on Linux alone.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub(crate) fn parse_self_cgroup(text: &str) -> (Option<&str>, Option<&str>) {
    let mut unified = None;
    let mut v1_memory = None;
    for line in text.lines() {
        let mut parts = line.splitn(3, ':');
        let (Some(id), Some(controllers), Some(path)) = (parts.next(), parts.next(), parts.next())
        else {
            continue;
        };
        if id == "0" && controllers.is_empty() {
            unified = Some(path);
        } else if controllers.split(',').any(|c| c == "memory") {
            v1_memory = Some(path);
        }
    }
    (unified, v1_memory)
}

#[cfg(target_os = "macos")]
mod imp {
    use super::Memory;

    pub(super) fn memory() -> Option<Memory> {
        let physical = crate::macos::sysctl_u64(c"hw.memsize")
            .or_else(|| crate::macos::sysctl_process_u64("hw.memsize"))?;
        Some(Memory {
            physical,
            limit: None,
        })
    }
}

#[cfg(target_os = "linux")]
mod imp {
    use super::{Memory, parse_cgroup_limit, parse_meminfo_total, parse_self_cgroup};
    use std::fs;
    use std::path::Path;

    pub(super) fn memory() -> Option<Memory> {
        let physical = parse_meminfo_total(&fs::read_to_string("/proc/meminfo").ok()?)?;
        Some(Memory {
            physical,
            limit: cgroup_limit(),
        })
    }

    /// The lowest memory limit of the process's cgroup and its parents (v2), else of its v1
    /// memory controller's group.
    fn cgroup_limit() -> Option<u64> {
        let text = fs::read_to_string("/proc/self/cgroup").ok()?;
        let (unified, v1_memory) = parse_self_cgroup(&text);
        let read = |file: &Path| {
            fs::read_to_string(file)
                .ok()
                .and_then(|text| parse_cgroup_limit(&text))
        };
        if let Some(path) = unified {
            let mut lowest: Option<u64> = None;
            let mut group = Path::new("/sys/fs/cgroup").join(path.trim_start_matches('/'));
            loop {
                if let Some(limit) = read(&group.join("memory.max")) {
                    lowest = Some(lowest.map_or(limit, |l| l.min(limit)));
                }
                if group == Path::new("/sys/fs/cgroup") || !group.pop() {
                    break;
                }
            }
            if lowest.is_some() {
                return lowest;
            }
        }
        let path = v1_memory?;
        let group = Path::new("/sys/fs/cgroup/memory").join(path.trim_start_matches('/'));
        read(&group.join("memory.limit_in_bytes"))
            .or_else(|| read(Path::new("/sys/fs/cgroup/memory/memory.limit_in_bytes")))
    }
}

#[cfg(windows)]
mod imp {
    use super::Memory;

    pub(super) fn memory() -> Option<Memory> {
        Some(Memory {
            physical: crate::windows::total_physical_memory()?,
            limit: crate::windows::job_memory_limit(),
        })
    }
}

#[cfg(not(any(target_os = "macos", target_os = "linux", windows)))]
mod imp {
    use super::Memory;

    pub(super) fn memory() -> Option<Memory> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn meminfo_total_in_bytes() {
        let text = "MemTotal:       16318012 kB\nMemFree:         1000 kB\n";
        assert_eq!(parse_meminfo_total(text), Some(16_318_012 * 1024));
        assert_eq!(parse_meminfo_total("MemFree: 1 kB\n"), None);
        assert_eq!(parse_meminfo_total("MemTotal: many kB\n"), None);
    }

    #[test]
    fn cgroup_limits() {
        assert_eq!(parse_cgroup_limit("max\n"), None);
        assert_eq!(parse_cgroup_limit("8589934592\n"), Some(8 << 30));
        // cgroup v1's "no limit".
        assert_eq!(parse_cgroup_limit("9223372036854771712\n"), None);
        assert_eq!(parse_cgroup_limit("garbage"), None);
    }

    #[test]
    fn self_cgroup_paths() {
        let v2 = "0::/user.slice/user-1000.slice/session-2.scope\n";
        assert_eq!(
            parse_self_cgroup(v2),
            (Some("/user.slice/user-1000.slice/session-2.scope"), None)
        );
        let v1 = "12:cpu,cpuacct:/a\n11:memory:/docker/abc\n0::/\n";
        assert_eq!(parse_self_cgroup(v1), (Some("/"), Some("/docker/abc")));
    }

    #[test]
    fn the_limit_lowers_the_physical_memory() {
        let free = Memory {
            physical: 64 << 30,
            limit: None,
        };
        assert_eq!(free.bytes(), 64 << 30);
        let held = Memory {
            limit: Some(8 << 30),
            ..free
        };
        assert_eq!(held.bytes(), 8 << 30);
        let loose = Memory {
            limit: Some(128 << 30),
            ..free
        };
        assert_eq!(loose.bytes(), 64 << 30);
    }

    #[cfg(any(target_os = "macos", target_os = "linux", windows))]
    #[test]
    fn this_machine_has_memory() {
        let bytes = physical_memory().expect("the system answers");
        assert!(bytes >= 1 << 30, "at least 1 GiB: {bytes}");
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn the_fallback_answers_what_sysctlbyname_answers() {
        assert_eq!(
            crate::macos::sysctl_process_u64("hw.memsize"),
            crate::macos::sysctl_u64(c"hw.memsize")
        );
    }
}
