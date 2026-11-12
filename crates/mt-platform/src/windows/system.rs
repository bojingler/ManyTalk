//! The machine as Windows describes it, for the copy threads and the heap's ceiling (ADR-032 D.8;
//! the owner's decision D94, question 13): `GlobalMemoryStatusEx` and `QueryInformationJobObject`
//! for the default ceiling (E.8), each call in one `unsafe` block behind a safe wrapper.

use std::ffi::c_void;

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
}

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_structures_have_windows_sizes() {
        assert_eq!(size_of::<MemoryStatusEx>(), 64);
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
}
