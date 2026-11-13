//! The machine's processors as the copy threads' count-up and placement see them (ADR-032 D.3,
//! D.4, D.8; the owner's decision D94): the cores, grouped by the last-level cache (L3) slice they
//! share, each core's logical processors (SMT siblings after its first), and the largest cache.
//!
//! - macOS: `hw.physicalcpu` and the caches' sizes through `sysctlbyname` (D.8), else
//!   `/usr/sbin/sysctl -n` run as a process; no processor numbers (macOS gives a user process no
//!   affinity), so one slice of anonymous cores. The performance cores
//!   (`hw.perflevel0.physicalcpu`) are not read since the review's m3 (2026-11-13): nothing counted
//!   them, the QoS class places the copy threads on them first (D.3).
//! - Linux: `/sys/devices/system/cpu` read as files (D.8: no foreign function) — the online
//!   processors, each one's core (`topology/core_cpus_list`, else `thread_siblings_list`) and its
//!   L3 (`cache/index*/level` 3, `shared_cpu_list`) —, restricted to the processors the process may
//!   use (`Cpus_allowed_list` of `/proc/self/status`), as `tools/machine.py topology` reads them.
//! - Windows: `GetLogicalProcessorInformationEx(RelationAll)`'s cores and L3 caches over every
//!   processor group, `GetActiveProcessorCount(ALL_PROCESSOR_GROUPS)` where that fails.
//!
//! Where nothing answers, [`topology`] answers `available_parallelism`'s count as one slice of
//! anonymous cores, which no thread can be placed on: D.8's `std`-only fallback (a count-up over
//! the processors, unpinned).
//!
//! [`current_processor`] answers the processor the calling thread runs on — Linux's
//! `/proc/thread-self/stat`, read as a file; Windows' `GetCurrentProcessorNumberEx` since the
//! owner's decision D98 —, around which [`Topology::order_around`] orders the copy threads so that
//! none is pinned onto the core of the thread that leads their copies (slice WS-R1P.4's fix of
//! 2026-11-13 on Linux, slice WS-R1P.6's on Windows the same day).

/// One logical processor: its processor group (Windows; 0 elsewhere) and its number in the group
/// (Linux's CPU number, Windows' bit of the group's affinity mask).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Processor {
    /// The processor group (Windows); 0 elsewhere.
    pub group: u16,
    /// The processor's number in its group.
    pub number: u32,
}

/// A core: its logical processors, the first its primary thread, the others its SMT siblings.
/// Anonymous (no processor known) where the platform gives none (macOS, the fallback).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Core {
    /// The core's logical processors, ascending; empty for an anonymous core.
    pub processors: Vec<Processor>,
}

/// The cores that share one last-level cache: an L3 slice (a chiplet's on the Threadripper
/// machines), or all cores where the platform names none.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Slice {
    /// The slice's cores, by their first processor.
    pub cores: Vec<Core>,
}

/// Where the copy threads go (ADR-032 D.3, D.4; `--gc-placement`): the order in which the count-up
/// adds cores and in which the copy threads are placed on them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Placement {
    /// One thread a core, round-robin over the L3 slices, SMT siblings last.
    Spread,
    /// Fill one slice's cores, then the next slice's, SMT siblings last: the count-up's order on
    /// the Threadripper machines (D.4), "eventually pinned to chiplets".
    Compact,
    /// No placement: the system places the copy threads; no QoS class on macOS.
    None,
}

impl Placement {
    /// The placement a name gives (`spread`, `compact`, `none`), as `--gc-placement` and
    /// `MANYTALK_GC_PLACEMENT` take it.
    pub fn parse(name: &str) -> Option<Placement> {
        match name.trim() {
            "spread" => Some(Placement::Spread),
            "compact" => Some(Placement::Compact),
            "none" => Some(Placement::None),
            _ => None,
        }
    }

    /// The placement's name.
    pub fn name(self) -> &'static str {
        match self {
            Placement::Spread => "spread",
            Placement::Compact => "compact",
            Placement::None => "none",
        }
    }
}

/// The machine's processors as [`topology`] read them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Topology {
    /// The L3 slices and their cores (one slice where the platform names none).
    pub slices: Vec<Slice>,
    /// The size in bytes of one instance of the largest cache level the machine reports — an L3
    /// slice on Linux and Windows, the larger of `hw.l3cachesize` and the performance cores' L2
    /// (`hw.perflevel0.l2cachesize`, else `hw.l2cachesize`) on macOS —, beyond which the count-up
    /// copies (ADR-032 D.4 as D95 asks); `None` where nothing reports one.
    pub cache_bytes: Option<u64>,
    /// Where the description came from (`sysctlbyname`, `sysctl`, `/sys`,
    /// `GetLogicalProcessorInformationEx`, `GetActiveProcessorCount`, `available_parallelism`).
    pub source: &'static str,
}

impl Topology {
    /// `cores` anonymous cores in one slice: the fallback, and macOS's form.
    pub fn anonymous(cores: usize, source: &'static str) -> Topology {
        Topology {
            slices: vec![Slice {
                cores: vec![
                    Core {
                        processors: Vec::new()
                    };
                    cores.max(1)
                ],
            }],
            cache_bytes: None,
            source,
        }
    }

    /// The cores, every slice's.
    pub fn cores(&self) -> usize {
        self.slices.iter().map(|slice| slice.cores.len()).sum()
    }

    /// The logical processors (at least one a core).
    pub fn processors(&self) -> usize {
        self.slices
            .iter()
            .flat_map(|slice| &slice.cores)
            .map(|core| core.processors.len().max(1))
            .sum()
    }

    /// The most cores one slice holds: the depth of [`Placement::Spread`]'s round-robin over the
    /// slices.
    pub fn slice_cores(&self) -> usize {
        self.slices
            .iter()
            .map(|slice| slice.cores.len())
            .max()
            .unwrap_or(1)
    }

    /// Whether threads can be pinned to the processors: every core's processors are known.
    pub fn pinnable(&self) -> bool {
        self.slices
            .iter()
            .flat_map(|slice| &slice.cores)
            .all(|core| !core.processors.is_empty())
    }

    /// The processors in `placement`'s order (D.3): every core's primary thread first — for
    /// [`Placement::Compact`] slice by slice, for [`Placement::Spread`] round-robin over the slices
    /// —, then the SMT siblings in the same order. Empty for [`Placement::None`] and where the
    /// processors are not known.
    pub fn order(&self, placement: Placement) -> Vec<Processor> {
        if placement == Placement::None || !self.pinnable() {
            return Vec::new();
        }
        let cores: Vec<&Core> = match placement {
            Placement::Compact => self.slices.iter().flat_map(|slice| &slice.cores).collect(),
            Placement::Spread | Placement::None => {
                let mut out = Vec::new();
                let deepest = self.slice_cores();
                for rank in 0..deepest {
                    for slice in &self.slices {
                        if let Some(core) = slice.cores.get(rank) {
                            out.push(core);
                        }
                    }
                }
                out
            }
        };
        let siblings = cores
            .iter()
            .map(|core| core.processors.len())
            .max()
            .unwrap_or(0);
        let mut order: Vec<Processor> = Vec::new();
        for level in 0..siblings {
            for core in &cores {
                // No processor twice (the review's n3: `/sys` lists that disagree can put one
                // processor in two cores); its first place kept.
                if let Some(&processor) = core.processors.get(level)
                    && !order.contains(&processor)
                {
                    order.push(processor);
                }
            }
        }
        order
    }
}

impl Topology {
    /// The processors in `placement`'s order around the processor `leader` of the thread that
    /// leads the copies (ADR-032 D.3, D.4; slice WS-R1P.4's fix of 2026-11-13, on Windows slice
    /// WS-R1P.6's by D98): the leader's core, both its SMT threads, left out — the leader copies
    /// there itself, unpinned, and a copy thread pinned to that core would wait there while the
    /// leader runs, Linux keeping the leader on it (on Windows, a leader held there) —, and the
    /// slices taken from the leader's own for [`Placement::Compact`] (D.4's 1, 2, 4 and 8 threads
    /// on one slice's cores, the leader one of them) and up to it for [`Placement::Spread`] (the
    /// leader's slice last: one of its cores holds the leader). The plain [`order`](Self::order)
    /// where `leader` is `None` or none of the processors.
    pub fn order_around(&self, placement: Placement, leader: Option<Processor>) -> Vec<Processor> {
        let Some(leader) = leader else {
            return self.order(placement);
        };
        let holds = |slice: &Slice| {
            slice
                .cores
                .iter()
                .any(|core| core.processors.contains(&leader))
        };
        let Some(at) = self.slices.iter().position(holds) else {
            return self.order(placement);
        };
        let mut around = self.clone();
        around.slices[at]
            .cores
            .retain(|core| !core.processors.contains(&leader));
        match placement {
            Placement::Compact => around.slices.rotate_left(at),
            Placement::Spread | Placement::None => around.slices.rotate_left(at + 1),
        }
        around.slices.retain(|slice| !slice.cores.is_empty());
        around.order(placement)
    }
}

/// The processor the calling thread runs on (ADR-032 D.3, D.8; slices WS-R1P.4 and WS-R1P.6): on
/// Linux the 39th field of `/proc/thread-self/stat` (the processor it last ran on, its own while it
/// reads), read as a file — D.8's Linux row, no foreign function —; on Windows
/// `GetCurrentProcessorNumberEx`'s group and number relative to the group, the bit of the group's
/// affinity mask that the topology's records and the placement use (the owner's decision D98,
/// 2026-11-13: "Ok for GetCurrentProcessorNumberEx on Windows."). `None` where the file cannot be
/// read, and on macOS, which names no processors to a user process. An unpinned thread may run
/// elsewhere as soon as it has read.
pub fn current_processor() -> Option<Processor> {
    #[cfg(target_os = "linux")]
    {
        let stat = std::fs::read_to_string("/proc/thread-self/stat").ok()?;
        stat_processor(&stat).map(|number| Processor { group: 0, number })
    }
    #[cfg(windows)]
    {
        Some(crate::windows::current_processor_number())
    }
    #[cfg(not(any(target_os = "linux", windows)))]
    None
}

/// The processor field of a `/proc/<pid>/task/<tid>/stat` line: the 39th, counted past the
/// command's closing parenthesis (the command may hold spaces and parentheses of its own).
#[cfg_attr(not(any(target_os = "linux", test)), allow(dead_code))]
pub(crate) fn stat_processor(stat: &str) -> Option<u32> {
    let (_, after) = stat.rsplit_once(')')?;
    // Fields 3 (the state) onwards follow the command; the processor is field 39.
    after.split_whitespace().nth(39 - 3)?.parse().ok()
}

/// The machine's processors (ADR-032 D.4, D.8), read afresh at every call: see the module's
/// documentation for each platform's source and the fallback.
pub fn topology() -> Topology {
    imp::topology().unwrap_or_else(fallback)
}

/// `available_parallelism`'s processors as anonymous cores (D.8's `std`-only fallback).
fn fallback() -> Topology {
    let processors = std::thread::available_parallelism().map_or(1, |n| n.get());
    Topology::anonymous(processors, "available_parallelism")
}

/// The processors of a list in `/sys`'s syntax (`0-7,64-71`), ascending, duplicates dropped;
/// `None` for a malformed list.
#[cfg_attr(not(any(target_os = "linux", test)), allow(dead_code))]
pub(crate) fn parse_cpu_list(text: &str) -> Option<Vec<u32>> {
    let mut out = Vec::new();
    for part in text.trim().split(',').filter(|part| !part.is_empty()) {
        match part.split_once('-') {
            Some((a, b)) => {
                let (a, b): (u32, u32) = (a.trim().parse().ok()?, b.trim().parse().ok()?);
                if b < a || b - a > 1 << 16 {
                    return None;
                }
                out.extend(a..=b);
            }
            None => out.push(part.trim().parse().ok()?),
        }
    }
    out.sort_unstable();
    out.dedup();
    Some(out)
}

/// A cache's size in `/sys`'s form (`32768K`, `16M`, `512`), in bytes.
#[cfg_attr(not(any(target_os = "linux", test)), allow(dead_code))]
pub(crate) fn parse_cache_size(text: &str) -> Option<u64> {
    let text = text.trim();
    let (digits, unit) = match text.char_indices().find(|(_, c)| !c.is_ascii_digit()) {
        Some((at, _)) => (&text[..at], text[at..].trim()),
        None => (text, ""),
    };
    let amount: u64 = digits.parse().ok()?;
    let scale = match unit {
        "" | "B" => 1,
        "K" | "KB" => 1 << 10,
        "M" | "MB" => 1 << 20,
        "G" | "GB" => 1 << 30,
        _ => return None,
    };
    amount.checked_mul(scale)
}

/// One online processor of `/sys`: its number, its core's processors and its L3's processors
/// (`None` where no cache of level 3 is named).
#[cfg_attr(not(any(target_os = "linux", test)), allow(dead_code))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SysCpu {
    pub(crate) cpu: u32,
    pub(crate) core: Vec<u32>,
    pub(crate) l3: Option<Vec<u32>>,
}

/// The topology of the processors `/sys` describes, restricted to `allowed` (`None`: all): cores
/// by their processors, slices by their L3's processors (one slice where no L3 is named), each
/// ascending by its first processor.
#[cfg_attr(not(any(target_os = "linux", test)), allow(dead_code))]
pub(crate) fn sys_topology(cpus: &[SysCpu], allowed: Option<&[u32]>) -> Option<Topology> {
    let allowed_cpu = |cpu: u32| allowed.is_none_or(|list| list.contains(&cpu));
    let mut cores: Vec<(Option<Vec<u32>>, Vec<u32>)> = Vec::new();
    for cpu in cpus.iter().filter(|cpu| allowed_cpu(cpu.cpu)) {
        let mut core: Vec<u32> = cpu
            .core
            .iter()
            .copied()
            .filter(|&c| allowed_cpu(c) && cpus.iter().any(|x| x.cpu == c))
            .collect();
        if !core.contains(&cpu.cpu) {
            core.push(cpu.cpu);
        }
        core.sort_unstable();
        if !cores.iter().any(|(_, known)| known == &core) {
            let l3 = cpu.l3.as_ref().map(|list| {
                list.iter()
                    .copied()
                    .filter(|&c| allowed_cpu(c))
                    .collect::<Vec<u32>>()
            });
            cores.push((l3, core));
        }
    }
    if cores.is_empty() {
        return None;
    }
    let mut slices: Vec<(Option<Vec<u32>>, Vec<Core>)> = Vec::new();
    cores.sort_by_key(|(_, core)| core[0]);
    for (l3, core) in cores {
        let core = Core {
            processors: core
                .into_iter()
                .map(|number| Processor { group: 0, number })
                .collect(),
        };
        match slices.iter_mut().find(|(key, _)| key == &l3) {
            Some((_, members)) => members.push(core),
            None => slices.push((l3, vec![core])),
        }
    }
    Some(Topology {
        slices: slices
            .into_iter()
            .map(|(_, cores)| Slice { cores })
            .collect(),
        cache_bytes: None,
        source: "/sys",
    })
}

/// The cores and L3 caches of a `GetLogicalProcessorInformationEx(RelationAll)` buffer, the
/// records' layout as `tools/machine.py` parses it: a record's `Relationship` and `Size`, then for
/// a core (`RelationProcessorCore`, 0) `Flags` at 0, `GroupCount` at 22 and its `GROUP_AFFINITY`s
/// (a mask of 8 bytes and a group of 2, 16 bytes each) from 24; for a cache (`RelationCache`, 2)
/// `Level` at 0, `Type` at 8, `GroupCount` at 30 (0 read as 1) and its masks from 32. Cores are
/// grouped by the unified caches of level 3 that hold them; one slice where none is named.
#[cfg_attr(not(any(windows, test)), allow(dead_code))]
pub(crate) fn windows_topology(buffer: &[u8]) -> Option<Topology> {
    let u16_at = |at: usize| -> Option<u16> {
        Some(u16::from_le_bytes(buffer.get(at..at + 2)?.try_into().ok()?))
    };
    let u32_at = |at: usize| -> Option<u32> {
        Some(u32::from_le_bytes(buffer.get(at..at + 4)?.try_into().ok()?))
    };
    let u64_at = |at: usize| -> Option<u64> {
        Some(u64::from_le_bytes(buffer.get(at..at + 8)?.try_into().ok()?))
    };
    let processors_of = |at: usize, count: usize| -> Option<Vec<Processor>> {
        let mut out = Vec::new();
        for k in 0..count {
            let mask = u64_at(at + 16 * k)?;
            let group = u16_at(at + 16 * k + 8)?;
            out.extend(
                (0..64)
                    .filter(|bit| mask >> bit & 1 == 1)
                    .map(|number| Processor { group, number }),
            );
        }
        Some(out)
    };
    let mut cores: Vec<Vec<Processor>> = Vec::new();
    let mut caches: Vec<Vec<Processor>> = Vec::new();
    // The largest cache level reported and one instance's size there.
    let mut largest: Option<(u8, u64)> = None;
    let mut offset = 0;
    while offset + 8 <= buffer.len() {
        let relationship = u32_at(offset)?;
        let size = u32_at(offset + 4)? as usize;
        if size < 8 || offset + size > buffer.len() {
            return None;
        }
        let body = offset + 8;
        match relationship {
            0 => {
                let count = usize::from(u16_at(body + 22)?);
                let processors = processors_of(body + 24, count)?;
                if !processors.is_empty() {
                    cores.push(processors);
                }
            }
            2 => {
                let level = *buffer.get(body)?;
                let size = u64::from(u32_at(body + 4)?);
                let kind = u32_at(body + 8)?;
                let count = usize::from(u16_at(body + 30)?).max(1);
                if level == 3 && kind == 0 {
                    caches.push(processors_of(body + 32, count)?);
                }
                if largest.is_none_or(|(l, b)| (level, size) > (l, b)) {
                    largest = Some((level, size));
                }
            }
            _ => {}
        }
        offset += size;
    }
    if cores.is_empty() {
        return None;
    }
    cores.iter_mut().for_each(|core| core.sort_unstable());
    cores.sort_by_key(|core| core[0]);
    let mut slices: Vec<(Option<usize>, Vec<Core>)> = Vec::new();
    for core in cores {
        let cache = caches.iter().position(|cache| cache.contains(&core[0]));
        let core = Core { processors: core };
        match slices.iter_mut().find(|(key, _)| *key == cache) {
            Some((_, members)) => members.push(core),
            None => slices.push((cache, vec![core])),
        }
    }
    Some(Topology {
        slices: slices
            .into_iter()
            .map(|(_, cores)| Slice { cores })
            .collect(),
        cache_bytes: largest.map(|(_, bytes)| bytes).filter(|&bytes| bytes > 0),
        source: "GetLogicalProcessorInformationEx",
    })
}

#[cfg(target_os = "macos")]
mod imp {
    use super::Topology;
    use crate::macos::{sysctl_process_u64, sysctl_u64};

    pub(super) fn topology() -> Option<Topology> {
        let (cores, source) = match sysctl_u64(c"hw.physicalcpu") {
            Some(cores) => (cores, "sysctlbyname"),
            None => (sysctl_process_u64("hw.physicalcpu")?, "sysctl"),
        };
        let cores = usize::try_from(cores).ok().filter(|&n| n > 0)?;
        let mut topology = Topology::anonymous(cores, source);
        // The largest cache: an L3 where one is reported, else the performance cores' L2.
        let size = |name: &std::ffi::CStr, text: &str| match source {
            "sysctlbyname" => sysctl_u64(name),
            _ => sysctl_process_u64(text),
        };
        topology.cache_bytes = size(c"hw.l3cachesize", "hw.l3cachesize")
            .filter(|&b| b > 0)
            .or_else(|| size(c"hw.perflevel0.l2cachesize", "hw.perflevel0.l2cachesize"))
            .filter(|&b| b > 0)
            .or_else(|| size(c"hw.l2cachesize", "hw.l2cachesize"))
            .filter(|&b| b > 0);
        Some(topology)
    }
}

#[cfg(target_os = "linux")]
mod imp {
    use super::{SysCpu, Topology, parse_cache_size, parse_cpu_list, sys_topology};
    use std::fs;

    const ROOT: &str = "/sys/devices/system/cpu";

    fn read(path: &str) -> Option<String> {
        fs::read_to_string(path).ok()
    }

    /// The processors sharing the L3 of the processor at `base`: its cache of level 3, the
    /// index x86's kernels give it (3) looked at first.
    fn l3_of(base: &str) -> Option<Vec<u32>> {
        for index in [3, 2, 4, 1, 0, 5, 6, 7] {
            let Some(level) = read(&format!("{base}/cache/index{index}/level")) else {
                continue;
            };
            if level.trim() == "3" {
                return read(&format!("{base}/cache/index{index}/shared_cpu_list"))
                    .and_then(|text| parse_cpu_list(&text));
            }
        }
        None
    }

    pub(super) fn topology() -> Option<Topology> {
        let online = parse_cpu_list(&read(&format!("{ROOT}/online"))?)?;
        // Two files a core and a slice's cache files, not every processor's: a sibling of a core
        // read already takes its lists, and a processor an L3 list holds already takes that
        // list, so a start reads about a hundred files on a 64-core machine, not eight hundred.
        let mut cpus: Vec<SysCpu> = Vec::new();
        for cpu in online {
            if let Some(known) = cpus.iter().find(|known| known.core.contains(&cpu)) {
                let (core, l3) = (known.core.clone(), known.l3.clone());
                cpus.push(SysCpu { cpu, core, l3 });
                continue;
            }
            let base = format!("{ROOT}/cpu{cpu}");
            let core = read(&format!("{base}/topology/core_cpus_list"))
                .or_else(|| read(&format!("{base}/topology/thread_siblings_list")))
                .and_then(|text| parse_cpu_list(&text))
                .unwrap_or_else(|| vec![cpu]);
            let shared = cpus
                .iter()
                .find_map(|known| known.l3.as_ref().filter(|list| list.contains(&cpu)))
                .cloned();
            let l3 = shared.or_else(|| l3_of(&base));
            cpus.push(SysCpu { cpu, core, l3 });
        }
        let allowed = read("/proc/self/status").and_then(|status| {
            status
                .lines()
                .find_map(|line| line.strip_prefix("Cpus_allowed_list:"))
                .and_then(parse_cpu_list)
        });
        let mut topology = sys_topology(&cpus, allowed.as_deref())?;
        topology.cache_bytes = cpus.first().and_then(|first| largest_cache(first.cpu));
        Some(topology)
    }

    /// The size of the largest cache level of processor `cpu` (`cache/index*/level`, `size`).
    fn largest_cache(cpu: u32) -> Option<u64> {
        let base = format!("{ROOT}/cpu{cpu}/cache");
        (0..8)
            .filter_map(|index| {
                let level: u32 = read(&format!("{base}/index{index}/level"))?
                    .trim()
                    .parse()
                    .ok()?;
                let size = parse_cache_size(&read(&format!("{base}/index{index}/size"))?)?;
                Some((level, size))
            })
            .max()
            .map(|(_, size)| size)
    }
}

#[cfg(windows)]
mod imp {
    use super::Topology;

    pub(super) fn topology() -> Option<Topology> {
        crate::windows::processor_information()
            .and_then(|buffer| super::windows_topology(&buffer))
            .or_else(|| {
                let processors = crate::windows::active_processor_count()?;
                Some(Topology::anonymous(processors, "GetActiveProcessorCount"))
            })
    }
}

#[cfg(not(any(target_os = "macos", target_os = "linux", windows)))]
mod imp {
    use super::Topology;

    pub(super) fn topology() -> Option<Topology> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(number: u32) -> Processor {
        Processor { group: 0, number }
    }

    #[test]
    fn cache_sizes() {
        assert_eq!(parse_cache_size("32768K\n"), Some(32 << 20));
        assert_eq!(parse_cache_size("16M"), Some(16 << 20));
        assert_eq!(parse_cache_size("512"), Some(512));
        assert_eq!(parse_cache_size("x"), None);
        assert_eq!(parse_cache_size("3Q"), None);
    }

    #[test]
    fn cpu_lists() {
        assert_eq!(
            parse_cpu_list("0-3,8,10-11\n"),
            Some(vec![0, 1, 2, 3, 8, 10, 11])
        );
        assert_eq!(parse_cpu_list("5"), Some(vec![5]));
        assert_eq!(parse_cpu_list(""), Some(vec![]));
        assert_eq!(parse_cpu_list("3-1"), None);
        assert_eq!(parse_cpu_list("a"), None);
    }

    /// A Threadripper-like machine in `/sys`'s form: `slices` L3 slices of `per` cores, two SMT
    /// threads a core, the siblings numbered `cores` above (cpu c and c + cores share a core).
    fn threadripper(slices: u32, per: u32) -> Vec<SysCpu> {
        let cores = slices * per;
        (0..2 * cores)
            .map(|cpu| {
                let core = cpu % cores;
                let slice = core / per;
                let l3: Vec<u32> = (slice * per..(slice + 1) * per)
                    .flat_map(|c| [c, c + cores])
                    .collect();
                SysCpu {
                    cpu,
                    core: vec![core, core + cores],
                    l3: Some(l3),
                }
            })
            .collect()
    }

    #[test]
    fn sys_slices_and_siblings() {
        let topology = sys_topology(&threadripper(8, 8), None).unwrap();
        assert_eq!(topology.slices.len(), 8);
        assert_eq!(topology.cores(), 64);
        assert_eq!(topology.processors(), 128);
        assert_eq!(topology.slice_cores(), 8);
        assert_eq!(topology.slices[1].cores[0].processors, vec![p(8), p(72)]);
        // Compact: slice 0's eight cores, then slice 1's; siblings after all 64 cores.
        let compact = topology.order(Placement::Compact);
        assert_eq!(compact.len(), 128);
        assert_eq!(&compact[..9], &[0, 1, 2, 3, 4, 5, 6, 7, 8].map(p));
        assert_eq!(compact[64], p(64));
        // Spread: one core of each slice in turn.
        let spread = topology.order(Placement::Spread);
        assert_eq!(&spread[..9], &[0, 8, 16, 24, 32, 40, 48, 56, 1].map(p));
        assert_eq!(spread[64], p(64));
        assert!(topology.order(Placement::None).is_empty());
    }

    #[test]
    fn the_order_leaves_the_leaders_core_out() {
        let topology = sys_topology(&threadripper(8, 8), None).unwrap();
        // Unknown or absent: the plain order.
        assert_eq!(
            topology.order_around(Placement::Compact, None),
            topology.order(Placement::Compact)
        );
        assert_eq!(
            topology.order_around(Placement::Compact, Some(p(999))),
            topology.order(Placement::Compact)
        );
        // The leader on processor 0, or on its sibling 64: copy thread 0 goes to 1, and neither
        // 0 nor 64 is in the order.
        for leader in [0, 64] {
            let compact = topology.order_around(Placement::Compact, Some(p(leader)));
            assert_eq!(compact.len(), 126);
            assert_eq!(&compact[..8], &[1, 2, 3, 4, 5, 6, 7, 8].map(p));
            assert!(!compact.contains(&p(0)) && !compact.contains(&p(64)));
        }
        // On processor 45 (slice 5's sixth core, the sibling 109): compact fills slice 5's seven
        // other cores, then slices 6, 7, 0 and on; spread takes slices 6, 7, 0, …, 5 last.
        let compact = topology.order_around(Placement::Compact, Some(p(45)));
        assert_eq!(&compact[..9], &[40, 41, 42, 43, 44, 46, 47, 48, 49].map(p));
        assert_eq!(compact[7 + 8 + 8], p(0));
        assert!(!compact.contains(&p(109)));
        assert_eq!(
            compact[63],
            p(104),
            "siblings after every core, from slice 5's"
        );
        let spread = topology.order_around(Placement::Spread, Some(p(45)));
        assert_eq!(&spread[..9], &[48, 56, 0, 8, 16, 24, 32, 40, 49].map(p));
        // One slice of one core, the leader's: nothing left to place.
        let single = sys_topology(&threadripper(1, 1), None).unwrap();
        assert!(
            single
                .order_around(Placement::Compact, Some(p(0)))
                .is_empty()
        );
    }

    #[test]
    fn a_threads_processor_from_its_stat_line() {
        let fields: Vec<String> = (3..=52).map(|n| n.to_string()).collect();
        let line = format!("4711 (mt (copy) 0) {}\n", fields.join(" "));
        assert_eq!(stat_processor(&line), Some(39));
        assert_eq!(stat_processor("4711 (short) R 1 2"), None);
        assert_eq!(stat_processor("no parenthesis"), None);
    }

    /// The calling thread's processor is one of the topology's (D.3's amendment, D98): answered on
    /// Linux and Windows, where the topology names its processors; none on macOS.
    #[test]
    fn the_calling_threads_processor_is_one_of_the_topologys() {
        let topology = topology();
        let processor = current_processor();
        #[cfg(any(target_os = "linux", windows))]
        {
            let processor = processor.expect("the calling thread's processor");
            #[cfg(windows)]
            assert!(topology.pinnable(), "{topology:?}");
            if topology.pinnable() {
                let known = topology
                    .slices
                    .iter()
                    .flat_map(|slice| &slice.cores)
                    .any(|core| core.processors.contains(&processor));
                assert!(known, "{processor:?} in {topology:?}");
            }
        }
        #[cfg(not(any(target_os = "linux", windows)))]
        {
            assert_eq!(processor, None);
            assert!(!topology.pinnable());
        }
    }

    #[test]
    fn no_processor_twice_in_an_order() {
        // Lists that disagree: cpu 0 names only itself, cpu 2 names 0 and 2 as one core.
        let cpus = vec![
            SysCpu {
                cpu: 0,
                core: vec![0],
                l3: None,
            },
            SysCpu {
                cpu: 1,
                core: vec![1],
                l3: None,
            },
            SysCpu {
                cpu: 2,
                core: vec![0, 2],
                l3: None,
            },
        ];
        let topology = sys_topology(&cpus, None).unwrap();
        for placement in [Placement::Compact, Placement::Spread] {
            let order = topology.order(placement);
            let mut sorted = order.clone();
            sorted.sort_unstable();
            sorted.dedup();
            assert_eq!(sorted.len(), order.len(), "{placement:?}: {order:?}");
            assert_eq!(sorted, vec![p(0), p(1), p(2)]);
        }
    }

    #[test]
    fn sys_allowed_processors_restrict() {
        let allowed: Vec<u32> = (0..4).chain(64..68).collect();
        let topology = sys_topology(&threadripper(8, 8), Some(&allowed)).unwrap();
        assert_eq!(topology.slices.len(), 1);
        assert_eq!(topology.cores(), 4);
        assert_eq!(topology.slices[0].cores[3].processors, vec![p(3), p(67)]);
        // No L3 named: one slice; no SMT: one processor a core.
        let flat: Vec<SysCpu> = (0..4)
            .map(|cpu| SysCpu {
                cpu,
                core: vec![cpu],
                l3: None,
            })
            .collect();
        let topology = sys_topology(&flat, None).unwrap();
        assert_eq!((topology.slices.len(), topology.cores()), (1, 4));
        assert_eq!(sys_topology(&flat, Some(&[9])), None);
    }

    /// A `GetLogicalProcessorInformationEx` record: relationship, size, body.
    fn record(out: &mut Vec<u8>, relationship: u32, body: &[u8]) {
        out.extend_from_slice(&relationship.to_le_bytes());
        out.extend_from_slice(&(8 + body.len() as u32).to_le_bytes());
        out.extend_from_slice(body);
    }

    fn group_affinity(mask: u64, group: u16) -> [u8; 16] {
        let mut out = [0u8; 16];
        out[..8].copy_from_slice(&mask.to_le_bytes());
        out[8..10].copy_from_slice(&group.to_le_bytes());
        out
    }

    fn core_record(out: &mut Vec<u8>, mask: u64, group: u16) {
        let mut body = vec![0u8; 24];
        body[0] = u8::from(mask.count_ones() > 1);
        body[22..24].copy_from_slice(&1u16.to_le_bytes());
        body.extend_from_slice(&group_affinity(mask, group));
        record(out, 0, &body);
    }

    fn l3_record(out: &mut Vec<u8>, mask: u64, group: u16) {
        let mut body = vec![0u8; 32];
        body[0] = 3;
        body[4..8].copy_from_slice(&(32u32 << 20).to_le_bytes());
        body[30..32].copy_from_slice(&1u16.to_le_bytes());
        body.extend_from_slice(&group_affinity(mask, group));
        record(out, 2, &body);
    }

    #[test]
    fn windows_records_over_two_groups() {
        // Two groups of 64 processors: 32 cores a group, two threads a core (bits 2c, 2c + 1),
        // four L3 slices of eight cores in each group; a group record (relationship 4) skipped.
        let mut buffer = Vec::new();
        record(&mut buffer, 4, &[0u8; 40]);
        for group in 0..2u16 {
            for core in 0..32u64 {
                core_record(&mut buffer, 0b11 << (2 * core), group);
            }
            for slice in 0..4u64 {
                l3_record(&mut buffer, 0xFFFF << (16 * slice), group);
            }
        }
        let topology = windows_topology(&buffer).unwrap();
        assert_eq!(topology.slices.len(), 8);
        assert_eq!(topology.cache_bytes, Some(32 << 20), "an L3 slice's");
        assert_eq!(topology.cores(), 64);
        assert_eq!(topology.processors(), 128);
        let w = |group, number| Processor { group, number };
        assert_eq!(
            topology.slices[4].cores[0].processors,
            vec![w(1, 0), w(1, 1)]
        );
        let compact = topology.order(Placement::Compact);
        assert_eq!(&compact[..3], &[w(0, 0), w(0, 2), w(0, 4)]);
        assert_eq!(compact[32], w(1, 0));
        assert_eq!(compact[64], w(0, 1), "siblings last");
        let spread = topology.order(Placement::Spread);
        assert_eq!(
            &spread[..5],
            &[w(0, 0), w(0, 16), w(0, 32), w(0, 48), w(1, 0)]
        );
        // A truncated record is refused.
        assert_eq!(windows_topology(&buffer[..buffer.len() - 1]), None);
    }

    #[test]
    fn anonymous_cores_cannot_be_placed() {
        let topology = Topology::anonymous(16, "test");
        assert_eq!((topology.cores(), topology.processors()), (16, 16));
        assert!(!topology.pinnable());
        assert!(topology.order(Placement::Compact).is_empty());
        assert_eq!(Placement::parse("spread"), Some(Placement::Spread));
        assert_eq!(Placement::parse("wide"), None);
        assert_eq!(Placement::Compact.name(), "compact");
    }

    #[test]
    fn this_machine_has_cores() {
        let topology = topology();
        assert!(topology.cores() >= 1);
        #[cfg(target_os = "macos")]
        {
            assert_eq!(topology.source, "sysctlbyname");
            assert!(
                topology.cache_bytes.is_some_and(|b| b >= 1 << 20),
                "{topology:?}"
            );
        }
    }
}
