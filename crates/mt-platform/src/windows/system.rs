//! The machine as Windows describes it, for the copy threads and the heap's ceiling (ADR-032 D.8;
//! the owner's decision D94, question 13), each call in one `unsafe` block behind a safe wrapper:
//! `GlobalMemoryStatusEx` and `QueryInformationJobObject` for the default ceiling (E.8);
//! `GetLogicalProcessorInformationEx` and `GetActiveProcessorCount` for the cores and L3 slices of
//! every processor group, which the count-up adds slice by slice (D.4); `SetThreadGroupAffinity`
//! for a copy thread's placement in either group (D.3); since the owner's decision D98
//! (2026-11-13: "Ok for GetCurrentProcessorNumberEx on Windows.") `GetCurrentProcessorNumberEx`
//! for the processor of the thread that leads the copies, around which the copy threads' order is
//! made (D.3's amendment; slice WS-R1P.6). Since slice WS-N5 `SetThreadGroupAffinity` also gives a
//! parallel executor's worker its whole processor group (ADR-024's section "Windows' processor
//! groups for the workers"): the same function, a second wrapper.

use std::ffi::c_void;
use std::os::windows::io::AsRawHandle;

use crate::topology::Processor;

#[link(name = "kernel32", kind = "raw-dylib")]
unsafe extern "system" {
    /// `BOOL GlobalMemoryStatusEx(LPMEMORYSTATUSEX lpBuffer)`.
    fn GlobalMemoryStatusEx(lp_buffer: *mut MemoryStatusEx) -> i32;
    /// `BOOL QueryInformationJobObject(HANDLE hJob, JOBOBJECTINFOCLASS
    /// JobObjectInformationClass, LPVOID lpJobObjectInformation, DWORD
    /// cbJobObjectInformationLength, LPDWORD lpReturnLength)`.
    fn QueryInformationJobObject(
        h_job: *mut c_void,
        information_class: i32,
        information: *mut c_void,
        length: u32,
        return_length: *mut u32,
    ) -> i32;
    /// `BOOL GetLogicalProcessorInformationEx(LOGICAL_PROCESSOR_RELATIONSHIP RelationshipType,
    /// PSYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX Buffer, PDWORD ReturnedLength)`.
    fn GetLogicalProcessorInformationEx(
        relationship: u32,
        buffer: *mut c_void,
        returned_length: *mut u32,
    ) -> i32;
    /// `DWORD GetActiveProcessorCount(WORD GroupNumber)`.
    fn GetActiveProcessorCount(group_number: u16) -> u32;
    /// `BOOL SetThreadGroupAffinity(HANDLE hThread, const GROUP_AFFINITY *GroupAffinity,
    /// PGROUP_AFFINITY PreviousGroupAffinity)`.
    fn SetThreadGroupAffinity(
        thread: *mut c_void,
        group_affinity: *const GroupAffinity,
        previous: *mut GroupAffinity,
    ) -> i32;
    /// `void GetCurrentProcessorNumberEx(PPROCESSOR_NUMBER ProcNumber)` (D98).
    fn GetCurrentProcessorNumberEx(proc_number: *mut ProcessorNumber);
}

/// `GROUP_AFFINITY`: `KAFFINITY Mask; WORD Group; WORD Reserved[3];`.
#[repr(C)]
struct GroupAffinity {
    mask: usize,
    group: u16,
    reserved: [u16; 3],
}

/// `PROCESSOR_NUMBER`: `WORD Group; BYTE Number; BYTE Reserved;` — a logical processor by its
/// group and its number relative to the group (D98).
#[repr(C)]
#[derive(Default)]
struct ProcessorNumber {
    group: u16,
    number: u8,
    reserved: u8,
}

/// `RelationAll`: every relationship's records.
const RELATION_ALL: u32 = 0xFFFF;
/// `ALL_PROCESSOR_GROUPS`.
const ALL_PROCESSOR_GROUPS: u16 = 0xFFFF;

/// `MEMORYSTATUSEX`: `DWORD dwLength; DWORD dwMemoryLoad;` and seven `DWORDLONG`s.
#[repr(C)]
#[derive(Default)]
struct MemoryStatusEx {
    length: u32,
    memory_load: u32,
    total_phys: u64,
    avail_phys: u64,
    total_page_file: u64,
    avail_page_file: u64,
    total_virtual: u64,
    avail_virtual: u64,
    avail_extended_virtual: u64,
}

/// `JOBOBJECT_BASIC_LIMIT_INFORMATION`.
#[repr(C)]
#[derive(Default)]
struct JobBasicLimits {
    per_process_user_time_limit: i64,
    per_job_user_time_limit: i64,
    limit_flags: u32,
    minimum_working_set_size: usize,
    maximum_working_set_size: usize,
    active_process_limit: u32,
    affinity: usize,
    priority_class: u32,
    scheduling_class: u32,
}

/// `IO_COUNTERS`: six `ULONGLONG`s.
#[repr(C)]
#[derive(Default)]
struct IoCounters {
    counts: [u64; 6],
}

/// `JOBOBJECT_EXTENDED_LIMIT_INFORMATION`.
#[repr(C)]
#[derive(Default)]
struct JobExtendedLimits {
    basic: JobBasicLimits,
    io: IoCounters,
    process_memory_limit: usize,
    job_memory_limit: usize,
    peak_process_memory_used: usize,
    peak_job_memory_used: usize,
}

/// `JobObjectExtendedLimitInformation`.
const JOB_OBJECT_EXTENDED_LIMIT_INFORMATION: i32 = 9;
/// `JOB_OBJECT_LIMIT_PROCESS_MEMORY`: `ProcessMemoryLimit` holds.
const JOB_OBJECT_LIMIT_PROCESS_MEMORY: u32 = 0x0000_0100;
/// `JOB_OBJECT_LIMIT_JOB_MEMORY`: `JobMemoryLimit` holds.
const JOB_OBJECT_LIMIT_JOB_MEMORY: u32 = 0x0000_0200;

/// The machine's physical memory in bytes (`GlobalMemoryStatusEx`'s `ullTotalPhys`), `None` when
/// the call fails.
pub(crate) fn total_physical_memory() -> Option<u64> {
    let mut status = MemoryStatusEx {
        length: size_of::<MemoryStatusEx>() as u32,
        ..MemoryStatusEx::default()
    };
    // SAFETY: `status` is a `MEMORYSTATUSEX` on this frame with `dwLength` set to its size, as the
    // function requires; the call writes that structure alone and keeps no pointer to it.
    let succeeded = unsafe { GlobalMemoryStatusEx(&mut status) };
    (succeeded != 0 && status.total_phys > 0).then_some(status.total_phys)
}

/// The memory limit of the Job Object the process runs in, the lower of its per-process and its
/// whole job's limit where either is set (`QueryInformationJobObject` of the null handle: the
/// calling process's job); `None` when no limit is set, the process is in no job, or the call
/// fails.
pub(crate) fn job_memory_limit() -> Option<u64> {
    let mut limits = JobExtendedLimits::default();
    let mut written = 0u32;
    // SAFETY: a null job handle asks for the calling process's own job; `limits` is a
    // `JOBOBJECT_EXTENDED_LIMIT_INFORMATION` on this frame and the length passed is its size, so
    // the call writes at most that structure and `written`, both live for the call, and keeps no
    // pointer to either.
    let succeeded = unsafe {
        QueryInformationJobObject(
            std::ptr::null_mut(),
            JOB_OBJECT_EXTENDED_LIMIT_INFORMATION,
            (&raw mut limits).cast::<c_void>(),
            size_of::<JobExtendedLimits>() as u32,
            &mut written,
        )
    };
    if succeeded == 0 {
        return None;
    }
    let flags = limits.basic.limit_flags;
    let process = (flags & JOB_OBJECT_LIMIT_PROCESS_MEMORY != 0)
        .then_some(limits.process_memory_limit as u64);
    let job = (flags & JOB_OBJECT_LIMIT_JOB_MEMORY != 0).then_some(limits.job_memory_limit as u64);
    [process, job]
        .into_iter()
        .flatten()
        .filter(|&bytes| bytes > 0)
        .min()
}

/// The records of `GetLogicalProcessorInformationEx(RelationAll)` over every processor group, in
/// a buffer aligned for them (`crate::topology` parses it); `None` when the call fails.
pub(crate) fn processor_information() -> Option<Vec<u8>> {
    let mut length = 0u32;
    // SAFETY: a null buffer with a length of 0 asks for the length alone: the call writes
    // `length`, a live local, and fails with ERROR_INSUFFICIENT_BUFFER, as expected here.
    unsafe { GetLogicalProcessorInformationEx(RELATION_ALL, std::ptr::null_mut(), &mut length) };
    for _ in 0..4 {
        if length == 0 {
            return None;
        }
        // Words, so that the records' 8-byte fields are aligned.
        let mut words = vec![0u64; (length as usize).div_ceil(8)];
        let mut written = (words.len() * 8) as u32;
        // SAFETY: `words` is a live buffer of `written` bytes this frame owns, aligned for the
        // records; the call writes at most that many bytes and the length into `written`, and
        // keeps no pointer to either.
        let succeeded = unsafe {
            GetLogicalProcessorInformationEx(
                RELATION_ALL,
                words.as_mut_ptr().cast::<c_void>(),
                &mut written,
            )
        };
        if succeeded != 0 {
            let bytes: Vec<u8> = words.iter().flat_map(|word| word.to_le_bytes()).collect();
            return Some(bytes[..(written as usize).min(bytes.len())].to_vec());
        }
        // The processors changed between the calls (a hot add): ask again with the new length.
        if written <= length {
            return None;
        }
        length = written;
    }
    None
}

/// The active processors of every processor group
/// (`GetActiveProcessorCount(ALL_PROCESSOR_GROUPS)`); `None` when the call answers 0.
pub(crate) fn active_processor_count() -> Option<usize> {
    // SAFETY: the call takes a number and reads no memory of this process.
    let count = unsafe { GetActiveProcessorCount(ALL_PROCESSOR_GROUPS) };
    usize::try_from(count).ok().filter(|&n| n > 0)
}

/// Pins `thread` to `processor`, in its processor group (`SetThreadGroupAffinity`; ADR-032 D.3):
/// whether Windows took it. A thread may be placed in either group, so that the copy threads reach
/// the group the default workers leave nearly idle.
pub(crate) fn pin_thread<T>(thread: &std::thread::JoinHandle<T>, processor: Processor) -> bool {
    if processor.number >= u64::BITS {
        return false;
    }
    set_group_affinity(thread, processor.group, 1u64 << processor.number)
}

/// Restricts `thread` to the processors of `mask` in processor group `group`
/// (`SetThreadGroupAffinity`), which also makes `group` the thread's primary group (Microsoft's
/// remarks for Windows 11): whether Windows took it. A worker of the parallel executor is given its
/// whole group this way (ADR-024's section "Windows' processor groups for the workers"), a copy
/// thread one processor ([`pin_thread`]). An empty mask, or one wider than the system's
/// `KAFFINITY`, is refused without a call.
pub(crate) fn set_group_affinity<T>(
    thread: &std::thread::JoinHandle<T>,
    group: u16,
    mask: u64,
) -> bool {
    let Ok(mask) = usize::try_from(mask) else {
        return false;
    };
    if mask == 0 {
        return false;
    }
    let affinity = GroupAffinity {
        mask,
        group,
        reserved: [0; 3],
    };
    // SAFETY: the handle is the thread's own, which `thread` keeps open while it is borrowed for
    // the call; `affinity` is a valid `GROUP_AFFINITY` on this frame with its reserved words zero,
    // as the function requires, and the previous affinity is not asked for (null).
    let succeeded =
        unsafe { SetThreadGroupAffinity(thread.as_raw_handle(), &affinity, std::ptr::null_mut()) };
    succeeded != 0
}

/// The processor the calling thread runs on (`GetCurrentProcessorNumberEx`; ADR-032 D.3's
/// amendment, D.8; the owner's decision D98): its group and its number relative to the group,
/// which is the bit of the group's `GROUP_AFFINITY` mask — the bit
/// `GetLogicalProcessorInformationEx`'s records name a core's processors by and the bit
/// [`pin_thread`] sets, so the answer is one of the topology's processors (this module's tests
/// read every processor back through a thread pinned to it). The call cannot fail; an unpinned
/// thread may move as soon as it has read.
pub(crate) fn current_processor_number() -> Processor {
    let mut number = ProcessorNumber::default();
    // SAFETY: `number` is a `PROCESSOR_NUMBER` on this frame; the call writes that structure alone
    // and keeps no pointer to it.
    unsafe { GetCurrentProcessorNumberEx(&mut number) };
    Processor {
        group: number.group,
        number: u32::from(number.number),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_structures_have_windows_sizes() {
        assert_eq!(size_of::<MemoryStatusEx>(), 64);
        assert_eq!(size_of::<ProcessorNumber>(), 4);
        #[cfg(target_pointer_width = "64")]
        assert_eq!(size_of::<GroupAffinity>(), 16);
        #[cfg(target_pointer_width = "64")]
        {
            assert_eq!(size_of::<JobBasicLimits>(), 64);
            assert_eq!(size_of::<JobExtendedLimits>(), 144);
        }
    }

    #[test]
    fn the_physical_memory_answers() {
        assert!(total_physical_memory().expect("GlobalMemoryStatusEx") >= 1 << 30);
    }

    #[test]
    fn the_processors_answer_and_a_thread_is_pinned() {
        let count = active_processor_count().expect("GetActiveProcessorCount");
        let topology = crate::topology::windows_topology(
            &processor_information().expect("GetLogicalProcessorInformationEx"),
        )
        .expect("cores");
        assert_eq!(topology.processors(), count);
        let first = topology.order(crate::topology::Placement::Compact)[0];
        let (go, wait) = std::sync::mpsc::channel::<()>();
        let thread = std::thread::spawn(move || wait.recv().ok());
        assert!(pin_thread(&thread, first));
        go.send(()).unwrap();
        thread.join().unwrap();
    }

    /// Slice WS-N5: a thread given a whole group (`set_group_affinity`, the group's mask as
    /// `Topology::groups` reads it), woken after the call and made to wait once more, runs in that
    /// group — in every group the machine has; an empty mask is refused without a call.
    #[test]
    fn a_thread_given_a_group_runs_in_it() {
        let topology = crate::topology::windows_topology(
            &processor_information().expect("GetLogicalProcessorInformationEx"),
        )
        .expect("cores");
        let groups = topology.groups();
        assert_eq!(
            groups.iter().map(|g| g.processors).sum::<usize>(),
            topology.processors()
        );
        for group in &groups {
            assert_eq!(group.mask.count_ones() as usize, group.processors);
            let (go, wait) = std::sync::mpsc::channel::<()>();
            let thread = std::thread::spawn(move || {
                wait.recv().ok();
                std::thread::sleep(std::time::Duration::from_millis(1));
                current_processor_number()
            });
            assert!(
                set_group_affinity(&thread, group.group, group.mask),
                "{group:?}"
            );
            go.send(()).unwrap();
            let processor = thread.join().unwrap();
            assert_eq!(processor.group, group.group);
            assert!(group.mask >> processor.number & 1 == 1, "{processor:?}");
        }
        let thread = std::thread::spawn(|| ());
        assert!(!set_group_affinity(&thread, 0, 0));
        thread.join().unwrap();
        println!("{} group(s) given to a thread", groups.len());
    }

    /// D98: `GetCurrentProcessorNumberEx`'s number is the topology's. A thread pinned to each of
    /// the topology's processors (`pin_thread`, the processor's bit of its group's mask), woken
    /// after the pin and made to wait once more so that the system schedules it under the new
    /// affinity, reads that processor back — in every group the machine has.
    #[test]
    fn a_pinned_thread_reads_its_processor_back_in_every_group() {
        let topology = crate::topology::windows_topology(
            &processor_information().expect("GetLogicalProcessorInformationEx"),
        )
        .expect("cores");
        let processors = topology.order(crate::topology::Placement::Compact);
        assert_eq!(processors.len(), topology.processors());
        let threads: Vec<_> = processors
            .iter()
            .map(|&processor| {
                let (go, wait) = std::sync::mpsc::channel::<()>();
                let thread = std::thread::spawn(move || {
                    wait.recv().ok();
                    // A wait after the pin: the thread runs again where its affinity allows.
                    std::thread::sleep(std::time::Duration::from_millis(1));
                    current_processor_number()
                });
                assert!(pin_thread(&thread, processor), "{processor:?}");
                (processor, go, thread)
            })
            .collect();
        threads.iter().for_each(|(_, go, _)| go.send(()).unwrap());
        let mut groups = std::collections::BTreeSet::new();
        for (processor, _, thread) in threads {
            assert_eq!(thread.join().unwrap(), processor);
            groups.insert(processor.group);
        }
        println!(
            "{} processors read back in {} group(s)",
            processors.len(),
            groups.len()
        );
    }
}
