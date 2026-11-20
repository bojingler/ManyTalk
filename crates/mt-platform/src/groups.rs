//! The parallel executor's workers over Windows' processor groups (ADR-024's section "Windows'
//! processor groups for the workers", slice WS-N5; ADR-028 M row 3b): which group each worker is
//! given, and on Windows the group's affinity set through the worker's handle
//! (`SetThreadGroupAffinity`, the function ADR-032 D.8 lists and the administrator's decision D94
//! approved, behind the wrapper the copy threads' placement uses too).
//!
//! **Why.** Since Windows 11 a thread's affinity spans every processor group by default, but its
//! ideal processor lies in its primary group, which every worker inherits from the session's
//! thread, and Windows schedules a thread "preferentially" there (Microsoft's documentation of
//! processor groups). The default 63 workers fit the 64 processors of one group, and slice N2.1
//! read Windows keeping them there, two to a core: 95 to 97 % of their time in one group on the
//! administrator's Windows machine (ADR-024's notes of N2.1, finding 6). The slice's readings of
//! 2026-11-20 found them over both groups, one to a core, with nothing set, and no reading in
//! which the spread below gains (ADR-024's section, item 9). So the administrator's decision D123
//! leaves the workers' placement to Windows at every count: `manytalk` calls this module only in
//! its measuring build `worker-groups`, for later readings; no shipped build gives a worker a
//! group.
//!
//! **What.** A worker is given a group, never a processor (ADR-032 D.3: the workers are not
//! pinned): the affinity of every processor of its group, within which Windows places it. Each
//! group's share of the workers is proportional to its processors, and the workers are dealt by
//! their index so that every prefix of them is spread in proportion ([`assign_groups`]): worker 0,
//! the session's own thread, in the group it runs in, and a secondary pool's workers, numbered
//! after the default pool's, interleaved with them. The spread applies only past what one group
//! holds ([`GroupSpread`]): past its processors, or past its cores (option (c) of the note's item
//! 5), as the measuring build's rule names it. One group, or groups not known, never spread.
//!
//! The assignment is a pure function, tested on every platform; the call is Windows' alone, and
//! macOS and Linux, which have no processor groups, set nothing.

use std::sync::atomic::{AtomicUsize, Ordering};

use crate::topology::Topology;

/// When the workers are spread over the processor groups (ADR-024's section "Windows' processor
/// groups for the workers", items 3 and 5): the threads counted are every worker thread of the
/// parallel executor, the default pool's and a secondary pool's. The shipped rule is
/// [`GroupSpread::Never`] (D123); the others are the measuring build's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GroupSpread {
    /// When the workers outnumber the processors of worker 0's group (on 64 + 64 processors from
    /// 65 workers on), where Windows' preference for one group cannot hold — so the default 63
    /// stay where Windows puts them, and option (b)'s 127 are spread (the measuring build's
    /// `processors`; the rule built before D123).
    PastProcessors,
    /// The administrator's option (c), not applied: when the workers outnumber the cores of worker
    /// 0's group (on 32 + 32 cores from 33 workers on), so that 63 workers spread over both groups
    /// one to a core where the topology allows.
    PastCores,
    /// Never: Windows' own placement at any count — the shipped rule, the administrator's decision
    /// D123, and the measuring build's `none`.
    Never,
}

impl GroupSpread {
    /// The rule a name gives (`processors`, `cores`, `none`), as the measuring build's
    /// `MANYTALK_WORKER_GROUPS` takes it.
    pub fn parse(name: &str) -> Option<GroupSpread> {
        match name.trim() {
            "processors" => Some(GroupSpread::PastProcessors),
            "cores" => Some(GroupSpread::PastCores),
            "none" => Some(GroupSpread::Never),
            _ => None,
        }
    }

    /// The rule's name.
    pub fn name(self) -> &'static str {
        match self {
            GroupSpread::PastProcessors => "processors",
            GroupSpread::PastCores => "cores",
            GroupSpread::Never => "none",
        }
    }
}

/// One processor group as the topology reads it: its number, the mask of its processors (the bits
/// a `GROUP_AFFINITY` names them by; a Windows group holds at most 64), its processors and its
/// cores.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProcessorGroup {
    /// The group's number.
    pub group: u16,
    /// Its processors numbered below 64, one bit each: every one of a Windows group's.
    pub mask: u64,
    /// Its processors (on Linux, whose one group may hold more than 64, more than the mask's).
    pub processors: usize,
    /// Its cores (a core's processors lie in one group).
    pub cores: usize,
}

impl Topology {
    /// The processor groups of the topology's processors, by number (Windows: one or more; one,
    /// group 0, on Linux). Empty where the processors are not known (macOS, the fallback): no
    /// group can be given there.
    pub fn groups(&self) -> Vec<ProcessorGroup> {
        if !self.pinnable() {
            return Vec::new();
        }
        let mut groups: Vec<ProcessorGroup> = Vec::new();
        for core in self.slices.iter().flat_map(|slice| &slice.cores) {
            let mut counted = Vec::new();
            for processor in &core.processors {
                let bit = 1u64.checked_shl(processor.number).unwrap_or(0);
                let at = match groups.iter().position(|g| g.group == processor.group) {
                    Some(at) => at,
                    None => {
                        groups.push(ProcessorGroup {
                            group: processor.group,
                            mask: 0,
                            processors: 0,
                            cores: 0,
                        });
                        groups.len() - 1
                    }
                };
                groups[at].mask |= bit;
                groups[at].processors += 1;
                if !counted.contains(&at) {
                    counted.push(at);
                    groups[at].cores += 1;
                }
            }
        }
        groups.retain(|group| group.processors > 0);
        groups.sort_by_key(|group| group.group);
        groups
    }
}

/// The group of each of `threads` workers (ADR-024's section "Windows' processor groups for the
/// workers", item 3), as indices into `groups`; empty where nothing is spread: `spread` is
/// [`GroupSpread::Never`], fewer than two groups hold processors, fewer than two threads, or the
/// threads do not outnumber what `spread` counts of group `first` (worker 0's: its processors, or
/// its cores).
///
/// Each group holding processors takes a share proportional to its processors (the largest
/// remainders rounded up, group `first` first on a tie, then the groups after it in order), and
/// group `first` at least one; worker 0 is in group `first`, and each later worker goes to the
/// group furthest below its proportional share of the workers so far (ties as above), so that
/// every prefix of the workers is spread in proportion — a smooth weighted round-robin. A `first`
/// that holds no processors reads as the first group that does.
pub fn assign_groups(
    groups: &[ProcessorGroup],
    first: usize,
    threads: usize,
    spread: GroupSpread,
) -> Vec<usize> {
    let live: Vec<usize> = (0..groups.len())
        .filter(|&g| groups[g].processors > 0)
        .collect();
    if live.len() < 2 || threads < 2 {
        return Vec::new();
    }
    let first = if live.contains(&first) {
        first
    } else {
        live[0]
    };
    let holds = match spread {
        GroupSpread::PastProcessors => groups[first].processors,
        GroupSpread::PastCores => groups[first].cores,
        GroupSpread::Never => return Vec::new(),
    };
    if threads <= holds {
        return Vec::new();
    }
    // The groups from `first` on, wrapping: the order of every tie.
    let at = live.iter().position(|&g| g == first).unwrap_or(0);
    let order: Vec<usize> = live[at..].iter().chain(&live[..at]).copied().collect();
    let total: usize = order.iter().map(|&g| groups[g].processors).sum();
    // Shares by the largest remainders.
    let mut share = vec![0usize; groups.len()];
    let mut remainders: Vec<(usize, usize, usize)> = Vec::new();
    for (rank, &g) in order.iter().enumerate() {
        let scaled = threads * groups[g].processors;
        share[g] = scaled / total;
        remainders.push((scaled % total, rank, g));
    }
    let given: usize = share.iter().sum();
    remainders.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    for &(_, _, g) in remainders.iter().take(threads - given) {
        share[g] += 1;
    }
    // Worker 0's group holds at least worker 0: one taken from the largest share if needed.
    if share[first] == 0
        && let Some(&largest) = order.iter().max_by_key(|&&g| (share[g], usize::MAX - g))
    {
        share[largest] -= 1;
        share[first] += 1;
    }
    // Deal: each worker to the group furthest below its share of the workers so far.
    let mut taken = vec![0usize; groups.len()];
    let mut out = Vec::with_capacity(threads);
    out.push(first);
    taken[first] = 1;
    for i in 1..threads {
        let behind = |g: usize| (share[g] * (i + 1)) as i128 - (taken[g] * threads) as i128;
        let mut best = order[0];
        for &g in &order[1..] {
            if behind(g) > behind(best) {
                best = g;
            }
        }
        out.push(best);
        taken[best] += 1;
    }
    out
}

/// The processors of every processor group, the count option (b) of the default worker count
/// takes (ADR-024's section "Windows' processor groups for the workers", item 5): on Windows
/// `GetActiveProcessorCount(ALL_PROCESSOR_GROUPS)`, which ADR-032 D.8 lists; elsewhere
/// `available_parallelism`, which counts every processor already (macOS and Linux have no groups).
pub fn active_processors() -> usize {
    #[cfg(windows)]
    if let Some(count) = crate::windows::active_processor_count() {
        return count;
    }
    std::thread::available_parallelism().map_or(1, |n| n.get())
}

/// The workers' processor groups for one parallel executor: the groups the topology reads, the
/// assignment of [`assign_groups`] around worker 0's group, and the workers given their group so
/// far and refused.
#[derive(Debug)]
pub struct WorkerPlacement {
    spread: GroupSpread,
    groups: Vec<ProcessorGroup>,
    first: usize,
    assignment: Vec<usize>,
    placed: AtomicUsize,
    refused: AtomicUsize,
}

impl WorkerPlacement {
    /// The groups of `threads` workers over `topology` under `spread`, worker 0 in the group of
    /// the processor the calling thread runs on ([`crate::current_processor`]; the first group
    /// where none is known).
    pub fn new(topology: &Topology, threads: usize, spread: GroupSpread) -> WorkerPlacement {
        let group = crate::topology::current_processor().map(|processor| processor.group);
        WorkerPlacement::around(topology, group, threads, spread)
    }

    /// As [`new`](Self::new), worker 0 in group `group` (the first group where `None` or none of
    /// the topology's).
    pub fn around(
        topology: &Topology,
        group: Option<u16>,
        threads: usize,
        spread: GroupSpread,
    ) -> WorkerPlacement {
        let groups = topology.groups();
        let first = group
            .and_then(|number| groups.iter().position(|g| g.group == number))
            .unwrap_or(0);
        let assignment = assign_groups(&groups, first, threads, spread);
        WorkerPlacement {
            spread,
            groups,
            first,
            assignment,
            placed: AtomicUsize::new(0),
            refused: AtomicUsize::new(0),
        }
    }

    /// The rule the placement follows.
    pub fn spread(&self) -> GroupSpread {
        self.spread
    }

    /// Whether the workers are spread: a group is given to every worker but worker 0.
    pub fn spreads(&self) -> bool {
        !self.assignment.is_empty()
    }

    /// The groups the topology read.
    pub fn groups(&self) -> &[ProcessorGroup] {
        &self.groups
    }

    /// Worker 0's group (`None` where the topology names none).
    pub fn first(&self) -> Option<ProcessorGroup> {
        self.groups.get(self.first).copied()
    }

    /// The group worker `index` is given (`None` where nothing is spread).
    pub fn group(&self, index: usize) -> Option<ProcessorGroup> {
        self.assignment
            .get(index)
            .and_then(|&g| self.groups.get(g))
            .copied()
    }

    /// The workers each group holds, by the groups' order (all zero where nothing is spread).
    pub fn shares(&self) -> Vec<usize> {
        let mut out = vec![0; self.groups.len()];
        for &g in &self.assignment {
            out[g] += 1;
        }
        out
    }

    /// The workers given their group so far, and those whose group the system refused.
    pub fn outcomes(&self) -> (usize, usize) {
        (
            self.placed.load(Ordering::Relaxed),
            self.refused.load(Ordering::Relaxed),
        )
    }

    /// Gives worker `index` its group through its handle, just after its creation: Windows'
    /// `SetThreadGroupAffinity` with every processor of the group, which also makes it the
    /// thread's primary group; nothing for worker 0 (the calling thread, which keeps its default
    /// affinity), where nothing is spread, or off Windows. A worker given its group this way may
    /// have run its first steps where Windows put it.
    pub fn on_spawn<T>(&self, index: usize, thread: &std::thread::JoinHandle<T>) {
        #[cfg(windows)]
        if index > 0
            && let Some(group) = self.group(index)
        {
            let took = crate::windows::set_group_affinity(thread, group.group, group.mask);
            let counter = if took { &self.placed } else { &self.refused };
            counter.fetch_add(1, Ordering::Relaxed);
        }
        #[cfg(not(windows))]
        let _ = (index, thread);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::topology::{Core, Processor, Slice};

    fn group(number: u16, processors: u32, cores: usize) -> ProcessorGroup {
        ProcessorGroup {
            group: number,
            mask: if processors >= 64 {
                u64::MAX
            } else {
                (1u64 << processors) - 1
            },
            processors: processors as usize,
            cores,
        }
    }

    /// Each group's workers, and every prefix less than one and a half workers from its
    /// proportional share.
    fn check(groups: &[ProcessorGroup], first: usize, threads: usize, spread: GroupSpread) {
        let out = assign_groups(groups, first, threads, spread);
        assert_eq!(out.len(), threads);
        let total: usize = groups.iter().map(|g| g.processors).sum();
        let mut taken = vec![0usize; groups.len()];
        for (i, &g) in out.iter().enumerate() {
            taken[g] += 1;
            for (h, group) in groups.iter().enumerate() {
                let due = (i + 1) as f64 * group.processors as f64 / total as f64;
                assert!(
                    (taken[h] as f64 - due).abs() < 1.5,
                    "prefix {} group {h}: {} against {due:.2}",
                    i + 1,
                    taken[h]
                );
            }
        }
    }

    fn counts(out: &[usize], groups: usize) -> Vec<usize> {
        let mut c = vec![0; groups];
        out.iter().for_each(|&g| c[g] += 1);
        c
    }

    /// Two groups of 64 processors and 32 cores: the administrator's Windows machine.
    #[test]
    fn two_groups_of_64() {
        let groups = [group(0, 64, 32), group(1, 64, 32)];
        // (a): the default 63 and 64 workers fit a group's processors: nothing spread.
        for n in [1, 2, 33, 63, 64] {
            assert!(assign_groups(&groups, 0, n, GroupSpread::PastProcessors).is_empty());
        }
        // (b): 127 over both, 64 and 63, alternating from worker 0's group.
        let out = assign_groups(&groups, 0, 127, GroupSpread::PastProcessors);
        assert_eq!(counts(&out, 2), vec![64, 63]);
        assert_eq!(&out[..6], &[0, 1, 0, 1, 0, 1]);
        check(&groups, 0, 127, GroupSpread::PastProcessors);
        check(&groups, 0, 65, GroupSpread::PastProcessors);
        check(&groups, 0, 80, GroupSpread::PastProcessors);
        assert_eq!(
            counts(
                &assign_groups(&groups, 0, 80, GroupSpread::PastProcessors),
                2
            ),
            vec![40, 40]
        );
        // Worker 0 in group 1: it starts there and holds the larger share.
        let out = assign_groups(&groups, 1, 127, GroupSpread::PastProcessors);
        assert_eq!((out[0], out[1]), (1, 0));
        assert_eq!(counts(&out, 2), vec![63, 64]);
        // (c): past a group's 32 cores, so 63 spread, 32 and 31; 32 workers fit.
        assert!(assign_groups(&groups, 0, 32, GroupSpread::PastCores).is_empty());
        let out = assign_groups(&groups, 0, 63, GroupSpread::PastCores);
        assert_eq!(counts(&out, 2), vec![32, 31]);
        check(&groups, 0, 63, GroupSpread::PastCores);
        check(&groups, 1, 33, GroupSpread::PastCores);
        // Never: nothing at any count.
        assert!(assign_groups(&groups, 0, 127, GroupSpread::Never).is_empty());
    }

    /// A group of 64 and an empty one (a group kept for processors that may be added): one group.
    #[test]
    fn a_group_without_processors_is_none() {
        let groups = [group(0, 64, 32), group(1, 0, 0)];
        for spread in [GroupSpread::PastProcessors, GroupSpread::PastCores] {
            assert!(assign_groups(&groups, 0, 127, spread).is_empty());
            assert!(assign_groups(&groups, 1, 127, spread).is_empty());
        }
    }

    /// Groups of 48 and 16 processors (24 and 8 cores): three workers to one.
    #[test]
    fn groups_of_48_and_16() {
        let groups = [group(0, 48, 24), group(1, 16, 8)];
        assert!(assign_groups(&groups, 0, 48, GroupSpread::PastProcessors).is_empty());
        let out = assign_groups(&groups, 0, 60, GroupSpread::PastProcessors);
        assert_eq!(counts(&out, 2), vec![45, 15]);
        assert_eq!(&out[..4], &[0, 0, 1, 0]);
        check(&groups, 0, 60, GroupSpread::PastProcessors);
        check(&groups, 0, 63, GroupSpread::PastProcessors);
        // Worker 0 in the small group: past its 16 processors, still three to one, worker 0 there.
        let out = assign_groups(&groups, 1, 20, GroupSpread::PastProcessors);
        assert_eq!(out[0], 1);
        assert_eq!(counts(&out, 2), vec![15, 5]);
        check(&groups, 1, 20, GroupSpread::PastProcessors);
        // Worker 0 in a group whose share rounds to nothing still holds worker 0.
        let tiny = [group(0, 1, 1), group(1, 64, 32)];
        let out = assign_groups(&tiny, 0, 3, GroupSpread::PastProcessors);
        assert_eq!(out[0], 0);
        assert_eq!(counts(&out, 2), vec![1, 2]);
        // (c): past the large group's 24 cores.
        assert!(assign_groups(&groups, 0, 24, GroupSpread::PastCores).is_empty());
        assert_eq!(
            counts(&assign_groups(&groups, 0, 40, GroupSpread::PastCores), 2),
            vec![30, 10]
        );
    }

    /// One group: macOS, Linux and every machine of at most 64 processors.
    #[test]
    fn one_group_never_spreads() {
        let groups = [group(0, 64, 32)];
        for spread in [GroupSpread::PastProcessors, GroupSpread::PastCores] {
            for n in [2, 63, 127, 4096] {
                assert!(assign_groups(&groups, 0, n, spread).is_empty());
            }
        }
        assert!(assign_groups(&[], 0, 127, GroupSpread::PastProcessors).is_empty());
    }

    /// A secondary pool's workers count with the default pool's and interleave with them: 100
    /// default workers and 27 secondary ones, both pools over both groups.
    #[test]
    fn a_secondary_pool_spreads_too() {
        let groups = [group(0, 64, 32), group(1, 64, 32)];
        let out = assign_groups(&groups, 0, 127, GroupSpread::PastProcessors);
        let secondary = counts(&out[100..], 2);
        assert!(secondary[0] >= 13 && secondary[1] >= 13, "{secondary:?}");
    }

    fn two_group_topology() -> Topology {
        // 2 groups × 4 slices × 8 cores, two threads a core (bits 2c and 2c + 1 of its group).
        let mut slices = Vec::new();
        for group in 0..2u16 {
            for slice in 0..4u32 {
                let cores = (0..8u32)
                    .map(|c| {
                        let number = 2 * (8 * slice + c);
                        Core {
                            processors: vec![
                                Processor { group, number },
                                Processor {
                                    group,
                                    number: number + 1,
                                },
                            ],
                        }
                    })
                    .collect();
                slices.push(Slice { cores });
            }
        }
        Topology {
            slices,
            cache_bytes: None,
            source: "test",
        }
    }

    #[test]
    fn a_topologys_groups() {
        let topology = two_group_topology();
        let groups = topology.groups();
        assert_eq!(
            groups,
            vec![
                ProcessorGroup {
                    group: 0,
                    mask: u64::MAX,
                    processors: 64,
                    cores: 32
                },
                ProcessorGroup {
                    group: 1,
                    mask: u64::MAX,
                    processors: 64,
                    cores: 32
                },
            ]
        );
        assert!(Topology::anonymous(16, "test").groups().is_empty());
        // Worker 0 in group 1: 127 workers, 63 given group 0 and 64 group 1, worker 0 untouched.
        let placement =
            WorkerPlacement::around(&topology, Some(1), 127, GroupSpread::PastProcessors);
        assert!(placement.spreads());
        assert_eq!(placement.first().map(|g| g.group), Some(1));
        assert_eq!(placement.shares(), vec![63, 64]);
        assert_eq!(placement.group(0).map(|g| g.group), Some(1));
        assert_eq!(placement.group(1).map(|g| g.group), Some(0));
        let packed = WorkerPlacement::around(&topology, Some(1), 63, GroupSpread::PastProcessors);
        assert!(!packed.spreads());
        assert_eq!(packed.group(1), None);
        assert_eq!(packed.shares(), vec![0, 0]);
        // A group the topology does not name reads as the first.
        let other = WorkerPlacement::around(&topology, Some(7), 63, GroupSpread::PastCores);
        assert_eq!(other.shares(), vec![32, 31]);
        assert_eq!(GroupSpread::parse("cores"), Some(GroupSpread::PastCores));
        assert_eq!(GroupSpread::parse("wide"), None);
        assert_eq!(GroupSpread::PastProcessors.name(), "processors");
    }

    /// On this machine, the mechanism as the measuring build's session calls it (the review's m1;
    /// D123 leaves it to that build): with one group or none nothing is spread and no call is
    /// made; with several (Windows past 64 processors) 127 workers spread under
    /// `PastProcessors`, worker 1 is given its group through its handle (`on_spawn`), counted as
    /// given, and — woken after the call and made to wait once more — reads a processor of that
    /// group back.
    #[test]
    fn this_machine_spreads_where_it_has_groups() {
        let topology = crate::topology::topology();
        let placement = WorkerPlacement::new(&topology, 127, GroupSpread::PastProcessors);
        let several = topology.groups().len() >= 2;
        assert_eq!(placement.spreads(), several);
        let (go, wait) = std::sync::mpsc::channel::<()>();
        let thread = std::thread::spawn(move || {
            wait.recv().ok();
            std::thread::sleep(std::time::Duration::from_millis(1));
            crate::topology::current_processor()
        });
        placement.on_spawn(1, &thread);
        go.send(()).unwrap();
        let processor = thread.join().unwrap();
        if several {
            assert_eq!(placement.outcomes(), (1, 0));
            let group = placement.group(1).expect("worker 1's group");
            let processor = processor.expect("the processor read back");
            assert_eq!(processor.group, group.group, "{processor:?} {group:?}");
            assert!(group.mask >> processor.number & 1 == 1, "{processor:?}");
        } else {
            assert_eq!(placement.outcomes(), (0, 0));
        }
        assert!(active_processors() >= 1);
    }
}
