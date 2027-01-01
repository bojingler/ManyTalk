//! The JIT's executable memory (ADR-036 C.1, C.2, C.4; the administrator's decision D164 (5);
//! slice WS-J1a): one region of code, written above the part already published and published by
//! ranges, under a contract that keeps W^X — no thread writes and executes one address at once —
//! and makes the instructions coherent before they first run.
//!
//! **macOS on arm64** (C.2): an anonymous private mapping with `MAP_JIT` (`mmap` readable,
//! writable and executable, which Apple silicon never grants a thread at once), written by the
//! calling thread with its write protection switched off for the copy alone
//! (`pthread_jit_write_protect_np(0)`, then `(1)` — the switch is the thread's: the other threads
//! go on executing the region meanwhile), made coherent with `sys_icache_invalidate` when a range
//! is published, returned by `munmap` when dropped. `pthread_jit_write_protect_supported_np`
//! answers first whether the switch exists. Each function is declared by hand in an
//! `unsafe extern "C"` block from `libSystem`, which every executable links, and called in one
//! `unsafe` block with its `// SAFETY:` comment (ADR-007's amendment of slice WS-J1a).
//!
//! **Windows** (C.3, C.4; slice WS-J2a): one section backed by the paging file
//! (`CreateFileMappingW` with `PAGE_EXECUTE_READWRITE`), mapped twice by `MapViewOfFileEx` —
//! writable (`FILE_MAP_WRITE`) for the compiler and executable (`FILE_MAP_READ |
//! FILE_MAP_EXECUTE`) for the workers — and its handle closed: no view is both writable and
//! executable, for any thread. Since slice WS-K80 the section is reserved (`SEC_RESERVE`, until
//! then `SEC_COMMIT`, charged to the commit limit whole) and its pages committed as the region
//! grows ([`CodeRegion::commit`]: `VirtualAlloc` with `MEM_COMMIT` on both views), so that the
//! commit charge follows the region's usable size, never its reservation; committed pages are never
//! decommitted (a section's cannot be). Run on Windows since slice WS-K80W: a page committed
//! through one view is the section's, committed in the other with that view's protection, and a
//! growth is charged to the system's commit charge by its size, not to the process's private
//! bytes (shared commit); the views' page tables, about a 256th of the reservation, are the
//! process's. Code is written through the writable
//! view, `FlushInstructionCache` makes each published range of the executable one coherent, both
//! views are unmapped when dropped (`UnmapViewOfFile`). First the ACG test: a process whose
//! `ProcessDynamicCodePolicy` prohibits dynamic code (`GetProcessMitigationPolicy`), or a call
//! that answers `ERROR_DYNAMIC_CODE_BLOCKED` (1655), is refused. The functions are kernel32's,
//! declared by hand with `raw-dylib` as `windows.rs`'s are (ADR-024). **Windows on arm64** is
//! refused before any call (ADR-036 B.9's choice of slice WS-J2a: no machine runs its tests),
//! while the same calls compile for it. On x86-64 the JIT registers the region's unwind data
//! ([`CodeRegion::register_unwind`]: `RtlAddFunctionTable`, removed by `RtlDeleteFunctionTable`
//! before the views are unmapped), so that Windows' stack walks pass through compiled code
//! (ADR-036's notes of slice WS-J2b).
//!
//! **Linux on x86-64** (ADR-036 C.6; slice WS-JL): a file in memory (`memfd_create`, closed in a child
//! process), as long as the region (`ftruncate`; it takes no memory yet) and mapped twice and shared:
//! readable and writable for the compiler, readable and executable for the workers. No view is both, for
//! any thread, as on Windows. Its pages are taken by `fallocate`, a megabyte at a time,
//! before the first write to them: a system without memory then refuses the write, and doesn't end the
//! process with `SIGBUS` at a store. A dump of the process leaves both views out (`madvise`), since reading
//! them would take memory for the whole limit. `getrlimit` is asked first whether the process may make a file of that
//! length, since `ftruncate` past the limit is a signal. x86-64 keeps its instruction caches coherent
//! itself, and a worker's own instruction stream is B.6's `cpuid`, so a publication calls nothing. The
//! functions are the C library's.
//!
//! **Elsewhere** — macOS on x86-64 (no target), Linux on arm64 —
//! [`CodeRegion::new`] answers [`Refused`] and the JIT stays off, with one notice where the session
//! asked for it (C.1; [`JIT_BUILT`] false, slice WS-J5a). A system that refuses the mapping (a
//! hardened runtime without the `allow-jit` entitlement answers `EINVAL`, C.5 item 6) is refused
//! the same way, never retried, with the notice under the default too.

use std::fmt;

/// Whether this build makes code regions at all (ADR-036 C.1, B.9): macOS on arm64, Windows and Linux on
/// x86-64. Elsewhere [`CodeRegion::new`] always answers [`Refused`], a property of the build and
/// not a system's refusal; where this is true a [`Refused`] is the system's (a hardened runtime
/// without `allow-jit`, Arbitrary Code Guard, SELinux). The session's notice that the JIT is off tells the
/// two apart since the JIT is on by default under the parallel executor (D164 (2), (5); slice
/// WS-J5a): silent under the default where no region is built, said wherever a system refuses.
pub const JIT_BUILT: bool = cfg!(any(
    all(target_os = "macos", target_arch = "aarch64"),
    all(any(windows, target_os = "linux"), target_arch = "x86_64")
));

/// Why the system gave no executable region: the JIT is off for the session, with one notice
/// (ADR-036 C.1).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refused(pub String);

impl fmt::Display for Refused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Where a write or a publication fell outside the contract ([`CodeRegion::write`],
/// [`CodeRegion::publish`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RegionError {
    /// The bytes would reach past the region's end: the region is full.
    Full,
    /// The write starts below the published part, which is never written again (ADR-036 A.3).
    Published,
}

/// The JIT's code region (ADR-036 C.1): `len` bytes of address space, of which the first
/// [`committed`](Self::committed) are usable (since slice WS-K80 the region grows within its
/// reservation, [`commit`](Self::commit), never moving), written once above the published part
/// ([`write`](Self::write)), then published ([`publish`](Self::publish)) and executed, never
/// written again; returned to the system when dropped.
///
/// # The contract (C.1, C.2)
///
/// - **W^X.** The region is never writable and executable for one thread at once: on macOS
///   `write` switches the calling thread's protection off for the copy and on again before it
///   returns, and the copy is the standard library's, never code of the region, other threads
///   executing the region meanwhile, their protection untouched; on Windows and Linux `write` copies through
///   a view that is not executable, and the view that executes is never writable.
/// - **Write-once.** `write` refuses an offset below the published part, so no byte a thread may
///   execute changes.
/// - **Coherence.** `publish` makes the instructions of the range coherent before it returns;
///   code is executed only after its publication (the caller's half: it enters the region only at
///   addresses below [`published`](Self::published), through its own `unsafe`).
pub struct CodeRegion {
    /// The region's first byte, where its code executes.
    base: usize,
    /// Where its bytes are written: `base` on macOS, the writable view's first byte on Windows and Linux.
    write_base: usize,
    /// Its size in bytes: the address space reserved.
    len: usize,
    /// The bytes usable from the base (slice WS-K80): writes and publications stay below.
    committed: usize,
    /// The bytes published so far, from the base.
    published: usize,
    /// The address of the function table registered for the region's unwind data, 0 for none
    /// (Windows on x86-64: [`register_unwind`](Self::register_unwind)).
    #[cfg(all(windows, target_arch = "x86_64"))]
    unwind: usize,
    /// The file that both views show, and how far its pages are there.
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    file: imp::File,
}

impl CodeRegion {
    /// A region of `len` bytes of address space, all of it usable ([`reserve`](Self::reserve)
    /// with `len` committed), or the reason the system refused it.
    pub fn new(len: usize) -> Result<CodeRegion, Refused> {
        CodeRegion::reserve(len, len)
    }

    /// A region of `len` bytes of address space whose first `commit` bytes are usable (slice
    /// WS-K80): on macOS and Linux the pages are taken as they are written, so only the
    /// limit moves; on Windows the reservation is a `SEC_RESERVE` section whose first `commit`
    /// bytes are committed in both views. The rest is made usable by [`commit`](Self::commit),
    /// at the same addresses.
    pub fn reserve(len: usize, commit: usize) -> Result<CodeRegion, Refused> {
        if len == 0 || commit == 0 || commit > len {
            return Err(Refused(format!(
                "no code region of {len} bytes with {commit} usable"
            )));
        }
        #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
        let file = imp::File::new(len)?;
        #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
        let (base, write_base) = imp::map(&file, len)?;
        #[cfg(not(all(target_os = "linux", target_arch = "x86_64")))]
        let (base, write_base) = imp::map(len)?;
        let mut region = CodeRegion {
            base,
            write_base,
            len,
            committed: 0,
            published: 0,
            #[cfg(all(windows, target_arch = "x86_64"))]
            unwind: 0,
            #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
            file,
        };
        region
            .commit(commit)
            .map_err(|_| imp::commit_refused(commit))?;
        // The first pages here, so that a system that refuses them is asked before anything is written and
        // the refusal says why.
        #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
        region
            .file
            .back(1, len)
            .map_err(|error| imp::failed_with("fallocate", &error))?;
        Ok(region)
    }

    /// Makes the region usable up to offset `end` (slice WS-K80: the JIT's region grows, its
    /// code never moving): on Windows the pages from the usable part's end up to `end`, rounded up
    /// to whole pages, committed in both views; on macOS and Linux nothing but the limit. `Err` where `end`
    /// lies past the reservation or the system refused the commitment (its commit limit), the
    /// usable part unchanged. Nothing changes where `end` is not above the usable part.
    pub fn commit(&mut self, end: usize) -> Result<(), RegionError> {
        if end > self.len {
            return Err(RegionError::Full);
        }
        if end <= self.committed {
            return Ok(());
        }
        let to = end.next_multiple_of(imp::PAGE).min(self.len);
        if !imp::commit(self.base, self.write_base, self.committed, to) {
            return Err(RegionError::Full);
        }
        self.committed = to;
        Ok(())
    }

    /// The bytes usable from the base ([`commit`](Self::commit)).
    pub fn committed(&self) -> usize {
        self.committed
    }

    /// The region's first address.
    pub fn base(&self) -> usize {
        self.base
    }

    /// The region's size in bytes.
    pub fn len(&self) -> usize {
        self.len
    }

    /// Whether the region has no bytes (never: `new` refuses an empty region).
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// The bytes published so far: addresses `base..base + published` hold code that may run.
    pub fn published(&self) -> usize {
        self.published
    }

    /// Whether `address` lies in the published part.
    pub fn is_published(&self, address: usize) -> bool {
        address >= self.base && address - self.base < self.published
    }

    /// Writes `bytes` at offset `at`, at or above the published part, with the calling thread's
    /// write protection off for the copy alone on macOS, through the writable view on Windows and Linux (the
    /// contract's W^X). On Linux the region is also full where the system has no memory for the bytes.
    pub fn write(&mut self, at: usize, bytes: &[u8]) -> Result<(), RegionError> {
        if at < self.published {
            return Err(RegionError::Published);
        }
        if at
            .checked_add(bytes.len())
            .is_none_or(|end| end > self.committed)
        {
            return Err(RegionError::Full);
        }
        #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
        if self.file.back(at + bytes.len(), self.len).is_err() {
            return Err(RegionError::Full);
        }
        imp::write(self.write_base + at, bytes);
        Ok(())
    }

    /// Takes the published part back to its first `keep` bytes (ADR-036 A.4, the region's flush;
    /// slice WS-J1b): the bytes above may be written and published again. Nothing changes where
    /// `keep` is not below the published part.
    ///
    /// # Safety
    ///
    /// No thread executes, or executes again, any byte at or above offset `keep` until it has been
    /// written and published anew: the write-once contract holds for the bytes that may run. The
    /// JIT calls it once every worker's flag "executing compiled code" reads clear after the flush
    /// count advanced — at the flush itself, which `mt-interp` makes in a world stop, or, where a
    /// worker was still in compiled code then, at the next lookup or compilation that finds none
    /// there —, a worker coming back reading the new count and entering no code of the old one,
    /// nor returning into it from a helper (ADR-036's notes of slice WS-J1b).
    pub unsafe fn rewind(&mut self, keep: usize) {
        self.published = self.published.min(keep);
    }

    /// Publishes the bytes from the published part's end up to offset `end`: their instructions
    /// made coherent (the contract's coherence), the published part grown to `end`.
    pub fn publish(&mut self, end: usize) -> Result<(), RegionError> {
        if end > self.committed {
            return Err(RegionError::Full);
        }
        if end > self.published {
            imp::make_coherent(self.base + self.published, end - self.published);
            self.published = end;
        }
        Ok(())
    }

    /// Registers the region's unwind data with Windows (ADR-036's notes of slice WS-J2b): the
    /// function table of `count` `RUNTIME_FUNCTION`s at offset `table`, their offsets from the
    /// region's base (`RtlAddFunctionTable`), removed before the region is unmapped
    /// (`RtlDeleteFunctionTable`, at the drop). Once a region; refused where the table does not lie
    /// in the published part or the system refuses it.
    ///
    /// # Safety
    ///
    /// The table's entries are sorted and disjoint, each names a range inside the region and an
    /// `UNWIND_INFO` in the published part, and the infos describe the frames of the code at those
    /// addresses truly: Windows' unwinder trusts them when it walks a stack through the region.
    /// The table and the infos are never rewound ([`rewind`](Self::rewind) keeps them) while the
    /// region lives.
    #[cfg(all(windows, target_arch = "x86_64"))]
    pub unsafe fn register_unwind(&mut self, table: usize, count: u32) -> Result<(), Refused> {
        let end = (count as usize)
            .checked_mul(12)
            .and_then(|bytes| table.checked_add(bytes));
        if self.unwind != 0
            || count == 0
            || !table.is_multiple_of(4)
            || end.is_none_or(|e| e > self.published)
        {
            return Err(Refused(
                "the code region's unwind table lies outside its published part".to_string(),
            ));
        }
        // SAFETY: the function's contract; the table lies in the published part, readable through
        // the executable view, and stays there until the drop removes it.
        if !unsafe { imp::add_function_table(self.base + table, count, self.base) } {
            return Err(Refused(
                "the system refused the code region's unwind table (RtlAddFunctionTable)"
                    .to_string(),
            ));
        }
        self.unwind = self.base + table;
        Ok(())
    }
}

impl Drop for CodeRegion {
    fn drop(&mut self) {
        // The region's own parts, returned once; whoever executes its code keeps the region alive
        // meanwhile (the JIT owns it and drops it after its last entry). Its unwind data first, so
        // that no stack walk reads the table once the views are gone.
        #[cfg(all(windows, target_arch = "x86_64"))]
        if self.unwind != 0 {
            imp::delete_function_table(self.unwind);
        }
        imp::unmap(self.base, self.write_base, self.len);
    }
}

impl fmt::Debug for CodeRegion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CodeRegion")
            .field("base", &format_args!("{:#x}", self.base))
            .field("write_base", &format_args!("{:#x}", self.write_base))
            .field("len", &self.len)
            .field("committed", &self.committed)
            .field("published", &self.published)
            .finish()
    }
}

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
mod imp {
    use std::ffi::{c_int, c_void};

    use super::Refused;

    /// `PROT_READ | PROT_WRITE | PROT_EXEC` (1, 2, 4; `sys/mman.h`).
    const PROT_READ_WRITE_EXEC: c_int = 1 | 2 | 4;
    /// `MAP_PRIVATE | MAP_ANON | MAP_JIT` (0x2, 0x1000, 0x800; `sys/mman.h`).
    const MAP_PRIVATE_ANON_JIT: c_int = 0x0002 | 0x1000 | 0x0800;
    /// `MAP_FAILED`: `(void *) -1`.
    const MAP_FAILED: *mut c_void = usize::MAX as *mut c_void;

    unsafe extern "C" {
        /// `void *mmap(void *addr, size_t len, int prot, int flags, int fd, off_t offset)`, as
        /// `mapping.rs` declares it (`off_t` 64 bits on macOS).
        fn mmap(
            addr: *mut c_void,
            len: usize,
            prot: c_int,
            flags: c_int,
            fd: c_int,
            offset: i64,
        ) -> *mut c_void;
        /// `int munmap(void *addr, size_t len)`.
        fn munmap(addr: *mut c_void, len: usize) -> c_int;
        /// `int pthread_jit_write_protect_supported_np(void)`: 1 where the per-thread switch
        /// exists.
        fn pthread_jit_write_protect_supported_np() -> c_int;
        /// `void pthread_jit_write_protect_np(int enabled)`: "sets whether MAP_JIT region write
        /// protection is enabled for this thread" (its manual page).
        fn pthread_jit_write_protect_np(enabled: c_int);
        /// `void sys_icache_invalidate(void *start, size_t len)` (`libkern/OSCacheControl.h`).
        fn sys_icache_invalidate(start: *mut c_void, len: usize);
    }

    /// The mapping's first byte, where its code both executes and is written.
    pub(super) fn map(len: usize) -> Result<(usize, usize), Refused> {
        // SAFETY: a call without arguments that answers whether the switch exists.
        if unsafe { pthread_jit_write_protect_supported_np() } != 1 {
            return Err(Refused(
                "the system offers no per-thread switch of MAP_JIT's write protection".to_string(),
            ));
        }
        // SAFETY: an anonymous private mapping (`fd` -1, offset 0) at an address the system
        // chooses (null hint, no `MAP_FIXED`): it replaces no existing mapping and reads no memory
        // of this process.
        let start = unsafe {
            mmap(
                std::ptr::null_mut(),
                len,
                PROT_READ_WRITE_EXEC,
                MAP_PRIVATE_ANON_JIT,
                -1,
                0,
            )
        };
        if start == MAP_FAILED || start.is_null() {
            return Err(Refused(format!(
                "the system refused a MAP_JIT region ({})",
                std::io::Error::last_os_error()
            )));
        }
        Ok((start as usize, start as usize))
    }

    /// The page the system commits by (16 KiB on Apple silicon).
    pub(super) const PAGE: usize = 1 << 14;

    /// Nothing to do (slice WS-K80): `MAP_JIT`'s pages are committed by the system as they are
    /// first touched, so a region grows by its limit alone.
    pub(super) fn commit(_base: usize, _write_base: usize, _from: usize, _to: usize) -> bool {
        true
    }

    /// The refusal of a region's first `bytes` (never made here: [`commit`] cannot fail).
    pub(super) fn commit_refused(bytes: usize) -> Refused {
        Refused(format!(
            "the system refused the code region's first {bytes} bytes"
        ))
    }

    pub(super) fn write(at: usize, bytes: &[u8]) {
        // SAFETY: `CodeRegion::write` checked that `at..at + bytes.len()` lies inside the mapping
        // `map` made and above its published part, so no thread executes those bytes; the switch
        // is the calling thread's alone and is on again before this returns; between the two
        // calls this thread runs `copy_nonoverlapping`, the standard library's code, never code of
        // the region; the source is a borrowed slice of ordinary memory, which cannot overlap the
        // mapping.
        unsafe {
            pthread_jit_write_protect_np(0);
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), at as *mut u8, bytes.len());
            pthread_jit_write_protect_np(1);
        }
    }

    pub(super) fn make_coherent(at: usize, len: usize) {
        // SAFETY: `at..at + len` lies inside the mapping (`CodeRegion::publish` checked its end);
        // the call reads and changes no memory, only the caches' view of it.
        unsafe { sys_icache_invalidate(at as *mut c_void, len) };
    }

    pub(super) fn unmap(base: usize, _write_base: usize, len: usize) {
        // SAFETY: `base` and `len` are the mapping `map` made, returned once, from the region's
        // drop; nothing executes or reads the region afterwards (the JIT that owns it is gone).
        // A failure leaves the pages mapped, which nothing reaches: ignored, as `Mapping`'s is.
        let _ = unsafe { munmap(base as *mut c_void, len) };
    }
}

#[cfg(windows)]
mod imp {
    use std::ffi::c_void;
    use std::ptr;

    use super::Refused;

    #[link(name = "kernel32", kind = "raw-dylib")]
    unsafe extern "system" {
        /// `HANDLE GetCurrentProcess(void)`: the process's pseudo-handle, never closed.
        fn GetCurrentProcess() -> *mut c_void;
        /// `BOOL GetProcessMitigationPolicy(HANDLE hProcess, PROCESS_MITIGATION_POLICY
        /// MitigationPolicy, PVOID lpBuffer, SIZE_T dwLength)`.
        fn GetProcessMitigationPolicy(
            h_process: *mut c_void,
            mitigation_policy: i32,
            lp_buffer: *mut c_void,
            dw_length: usize,
        ) -> i32;
        /// `HANDLE CreateFileMappingW(HANDLE hFile, LPSECURITY_ATTRIBUTES
        /// lpFileMappingAttributes, DWORD flProtect, DWORD dwMaximumSizeHigh, DWORD
        /// dwMaximumSizeLow, LPCWSTR lpName)`: null on failure.
        fn CreateFileMappingW(
            h_file: *mut c_void,
            lp_file_mapping_attributes: *const c_void,
            fl_protect: u32,
            dw_maximum_size_high: u32,
            dw_maximum_size_low: u32,
            lp_name: *const u16,
        ) -> *mut c_void;
        /// `LPVOID MapViewOfFileEx(HANDLE hFileMappingObject, DWORD dwDesiredAccess, DWORD
        /// dwFileOffsetHigh, DWORD dwFileOffsetLow, SIZE_T dwNumberOfBytesToMap, LPVOID
        /// lpBaseAddress)`: null on failure.
        fn MapViewOfFileEx(
            h_file_mapping_object: *mut c_void,
            dw_desired_access: u32,
            dw_file_offset_high: u32,
            dw_file_offset_low: u32,
            dw_number_of_bytes_to_map: usize,
            lp_base_address: *mut c_void,
        ) -> *mut c_void;
        /// `BOOL UnmapViewOfFile(LPCVOID lpBaseAddress)`.
        fn UnmapViewOfFile(lp_base_address: *const c_void) -> i32;
        /// `BOOL CloseHandle(HANDLE hObject)`.
        fn CloseHandle(h_object: *mut c_void) -> i32;
        /// `LPVOID VirtualAlloc(LPVOID lpAddress, SIZE_T dwSize, DWORD flAllocationType, DWORD
        /// flProtect)`: null on failure.
        fn VirtualAlloc(
            lp_address: *mut c_void,
            dw_size: usize,
            fl_allocation_type: u32,
            fl_protect: u32,
        ) -> *mut c_void;
        /// `BOOL FlushInstructionCache(HANDLE hProcess, LPCVOID lpBaseAddress, SIZE_T dwSize)`.
        fn FlushInstructionCache(
            h_process: *mut c_void,
            lp_base_address: *const c_void,
            dw_size: usize,
        ) -> i32;
    }

    // The region's unwind data on x86-64 (slice WS-J2b): kernel32's exports, forwarded to ntdll.
    #[cfg(target_arch = "x86_64")]
    #[link(name = "kernel32", kind = "raw-dylib")]
    unsafe extern "system" {
        /// `BOOLEAN RtlAddFunctionTable(PRUNTIME_FUNCTION FunctionTable, DWORD EntryCount,
        /// DWORD64 BaseAddress)`.
        fn RtlAddFunctionTable(
            function_table: *const c_void,
            entry_count: u32,
            base_address: u64,
        ) -> u8;
        /// `BOOLEAN RtlDeleteFunctionTable(PRUNTIME_FUNCTION FunctionTable)`.
        fn RtlDeleteFunctionTable(function_table: *const c_void) -> u8;
    }

    /// `ProcessDynamicCodePolicy` (`PROCESS_MITIGATION_POLICY`'s 2).
    const PROCESS_DYNAMIC_CODE_POLICY: i32 = 2;
    /// `PROCESS_MITIGATION_DYNAMIC_CODE_POLICY`'s first flag, `ProhibitDynamicCode`: ACG.
    const PROHIBIT_DYNAMIC_CODE: u32 = 1;
    /// `INVALID_HANDLE_VALUE`: a section backed by the paging file.
    const INVALID_HANDLE_VALUE: *mut c_void = usize::MAX as *mut c_void;
    const PAGE_EXECUTE_READWRITE: u32 = 0x40;
    /// A section whose pages are reserved, committed by `VirtualAlloc` (slice WS-K80).
    const SEC_RESERVE: u32 = 0x0400_0000;
    const MEM_COMMIT: u32 = 0x1000;
    const PAGE_READWRITE: u32 = 0x04;
    const PAGE_EXECUTE_READ: u32 = 0x20;
    const FILE_MAP_WRITE: u32 = 0x0002;
    const FILE_MAP_READ: u32 = 0x0004;
    const FILE_MAP_EXECUTE: u32 = 0x0020;
    /// `ERROR_DYNAMIC_CODE_BLOCKED`: the process's ACG refused executable memory.
    const ERROR_DYNAMIC_CODE_BLOCKED: i32 = 1655;

    fn acg() -> Refused {
        Refused(
            "the process prohibits dynamic code (Windows' Arbitrary Code Guard, \
             ProcessDynamicCodePolicy)"
                .to_string(),
        )
    }

    /// A refusal for the call `what`, which failed with the thread's last error.
    fn failed(what: &str) -> Refused {
        let error = std::io::Error::last_os_error();
        if error.raw_os_error() == Some(ERROR_DYNAMIC_CODE_BLOCKED) {
            acg()
        } else {
            Refused(format!(
                "the system refused a code region: {what} failed ({error})"
            ))
        }
    }

    /// The executable view's first byte and the writable view's.
    pub(super) fn map(len: usize) -> Result<(usize, usize), Refused> {
        map_reading_policy(len, true)
    }

    /// [`map`], the ACG test's policy read skipped where `read_policy` is false: the ACG child
    /// test's way to the mapping's own refusal, error 1655 (the review's note 4, slice WS-J2b).
    pub(super) fn map_reading_policy(
        len: usize,
        read_policy: bool,
    ) -> Result<(usize, usize), Refused> {
        // ADR-036 B.9 (slice WS-J2a): no machine runs Windows on arm64's tests; what follows
        // compiles for it all the same.
        if cfg!(target_arch = "aarch64") {
            return Err(Refused(
                "the JIT is not built for Windows on arm64 in this release".to_string(),
            ));
        }
        let mut policy = 0u32;
        let read = if read_policy {
            // SAFETY: the process's pseudo-handle, and a buffer of the 4 bytes
            // `PROCESS_MITIGATION_DYNAMIC_CODE_POLICY` is (one `DWORD` of flags), which the call
            // writes and nothing else reads meanwhile.
            let answer = unsafe {
                GetProcessMitigationPolicy(
                    GetCurrentProcess(),
                    PROCESS_DYNAMIC_CODE_POLICY,
                    ptr::from_mut(&mut policy).cast(),
                    size_of::<u32>(),
                )
            };
            answer != 0
        } else {
            false
        };
        // A call that fails tells nothing: the mapping's own answer says it then.
        if read && policy & PROHIBIT_DYNAMIC_CODE != 0 {
            return Err(acg());
        }
        let size = len as u64;
        // SAFETY: a new unnamed section backed by the paging file (no file handle, no security
        // attributes, no name): it touches no memory of the process.
        let section = unsafe {
            CreateFileMappingW(
                INVALID_HANDLE_VALUE,
                ptr::null(),
                PAGE_EXECUTE_READWRITE | SEC_RESERVE,
                (size >> 32) as u32,
                size as u32,
                ptr::null(),
            )
        };
        if section.is_null() {
            return Err(failed("CreateFileMappingW"));
        }
        // SAFETY: views of the whole section just made, at addresses the system chooses (null
        // hint): they replace no mapping of the process. Its pages are reserved, none committed:
        // `CodeRegion::reserve` commits the usable part next.
        let writable =
            unsafe { MapViewOfFileEx(section, FILE_MAP_WRITE, 0, 0, len, ptr::null_mut()) };
        let refusal = writable
            .is_null()
            .then(|| failed("MapViewOfFileEx (writable)"));
        let executable = if refusal.is_none() {
            // SAFETY: as above.
            unsafe {
                MapViewOfFileEx(
                    section,
                    FILE_MAP_READ | FILE_MAP_EXECUTE,
                    0,
                    0,
                    len,
                    ptr::null_mut(),
                )
            }
        } else {
            ptr::null_mut()
        };
        let refusal = refusal.or_else(|| {
            executable
                .is_null()
                .then(|| failed("MapViewOfFileEx (executable)"))
        });
        // SAFETY: the section's handle, closed once: the views keep the section alive. A failure
        // leaves a handle nothing uses: ignored.
        let _ = unsafe { CloseHandle(section) };
        if let Some(refusal) = refusal {
            if !writable.is_null() {
                // SAFETY: the view just made, which nothing else knows of.
                let _ = unsafe { UnmapViewOfFile(writable) };
            }
            return Err(refusal);
        }
        Ok((executable as usize, writable as usize))
    }

    /// The page `VirtualAlloc` commits by.
    pub(super) const PAGE: usize = 1 << 12;

    /// The refusal of the section's first `bytes` in [`commit`] (slice WS-K80): the process's
    /// Arbitrary Code Guard where the system answered 1655 for the executable view's commitment,
    /// as [`map`] reports it (the review of b3decb83, Windows note), else the system's error.
    pub(super) fn commit_refused(bytes: usize) -> Refused {
        failed(&format!("committing the section's first {bytes} bytes"))
    }

    /// Commits the section's pages from offset `from` to `to` in both views (slice WS-K80):
    /// readable and writable in the writable view, readable and executable in the executable one,
    /// each view's own protection (C.3's W^X unchanged). The section is `SEC_RESERVE`'s, so a
    /// committed page is charged to the commit limit from then on and never decommitted. The
    /// first commitment commits the section's pages, which the second finds committed with its
    /// view's protection already (slice WS-K80W:
    /// `a_page_committed_through_one_view_is_committed_in_the_other`); it is made all the same.
    pub(super) fn commit(base: usize, write_base: usize, from: usize, to: usize) -> bool {
        let len = to - from;
        // SAFETY: `from..to` lies inside both views of the section `map` made
        // (`CodeRegion::commit` checked `to` against the reservation); committing pages of a
        // `SEC_RESERVE` section's view changes no byte any thread reads or executes (the pages
        // were inaccessible, and read zero once committed).
        unsafe {
            !VirtualAlloc(
                (write_base + from) as *mut c_void,
                len,
                MEM_COMMIT,
                PAGE_READWRITE,
            )
            .is_null()
                && !VirtualAlloc(
                    (base + from) as *mut c_void,
                    len,
                    MEM_COMMIT,
                    PAGE_EXECUTE_READ,
                )
                .is_null()
        }
    }

    pub(super) fn write(at: usize, bytes: &[u8]) {
        // SAFETY: `CodeRegion::write` checked that the range lies inside the writable view `map`
        // made and above its published part, whose bytes in the executable view no thread
        // executes; the source is a borrowed slice of ordinary memory, which cannot overlap the
        // view.
        unsafe { ptr::copy_nonoverlapping(bytes.as_ptr(), at as *mut u8, bytes.len()) };
    }

    pub(super) fn make_coherent(at: usize, len: usize) {
        // SAFETY: `at..at + len` lies inside the executable view (`CodeRegion::publish` checked
        // its end); the call changes no memory, only the processor's view of the instructions. A
        // failure (never seen) leaves the bytes as written, which x86-64 executes coherently.
        let _ = unsafe { FlushInstructionCache(GetCurrentProcess(), at as *const c_void, len) };
    }

    /// Registers the function table at `table` for the code at and above `base`.
    ///
    /// # Safety
    ///
    /// [`CodeRegion::register_unwind`]'s contract.
    #[cfg(target_arch = "x86_64")]
    pub(super) unsafe fn add_function_table(table: usize, count: u32, base: usize) -> bool {
        // SAFETY: the caller's contract: a table of `count` sorted entries describing the region's
        // frames truly, readable until `delete_function_table` removes it.
        unsafe { RtlAddFunctionTable(table as *const c_void, count, base as u64) != 0 }
    }

    /// Removes the function table `add_function_table` registered at `table`.
    #[cfg(target_arch = "x86_64")]
    pub(super) fn delete_function_table(table: usize) {
        // SAFETY: the table registered once by `add_function_table`, still readable (the region's
        // drop removes it before unmapping); a failure leaves nothing to undo: ignored.
        let _ = unsafe { RtlDeleteFunctionTable(table as *const c_void) };
    }

    pub(super) fn unmap(base: usize, write_base: usize, _len: usize) {
        // SAFETY: the two views `map` made, unmapped once, from the region's drop; nothing executes
        // or writes them afterwards (the JIT that owns the region is gone). A failure leaves a view
        // mapped that nothing reaches: ignored, as the macOS arm's is.
        unsafe {
            let _ = UnmapViewOfFile(base as *const c_void);
            let _ = UnmapViewOfFile(write_base as *const c_void);
        }
    }
}

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
mod imp {
    use std::ffi::{CStr, c_char, c_int, c_uint, c_void};
    use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};

    use super::Refused;

    unsafe extern "C" {
        /// `int memfd_create(const char *name, unsigned int flags)`: -1 with `errno` set on failure.
        fn memfd_create(name: *const c_char, flags: c_uint) -> c_int;
        /// `int ftruncate(int fd, off_t length)`.
        fn ftruncate(fd: c_int, length: i64) -> c_int;
        /// `int fallocate(int fd, int mode, off_t offset, off_t len)`.
        fn fallocate(fd: c_int, mode: c_int, offset: i64, len: i64) -> c_int;
        /// `int getrlimit(int resource, struct rlimit *rlim)`.
        fn getrlimit(resource: c_int, rlim: *mut Limit) -> c_int;
        /// `void *mmap(void *addr, size_t len, int prot, int flags, int fd, off_t offset)`.
        fn mmap(
            addr: *mut c_void,
            len: usize,
            prot: c_int,
            flags: c_int,
            fd: c_int,
            offset: i64,
        ) -> *mut c_void;
        /// `int munmap(void *addr, size_t len)`.
        fn munmap(addr: *mut c_void, len: usize) -> c_int;
        /// `int madvise(void *addr, size_t length, int advice)`.
        fn madvise(addr: *mut c_void, len: usize, advice: c_int) -> c_int;
    }

    /// `struct rlimit`: the limit that holds, and the one it can be raised to.
    #[repr(C)]
    struct Limit {
        current: u64,
        maximum: u64,
    }

    /// The name that `/proc/self/maps` shows for both views.
    const NAME: &CStr = c"manytalk-code";
    const MFD_CLOEXEC: c_uint = 0x1;
    /// Since Linux 6.3 a file in memory says whether it may be executed; before, the flag is unknown.
    const MFD_EXEC: c_uint = 0x10;
    const EINVAL: i32 = 22;
    /// Left out of a dump of the process.
    const MADV_DONTDUMP: c_int = 16;
    const RLIMIT_FSIZE: c_int = 1;
    const PROT_READ: c_int = 0x1;
    const PROT_WRITE: c_int = 0x2;
    const PROT_EXEC: c_int = 0x4;
    const MAP_SHARED: c_int = 0x1;
    /// `(void *)-1`.
    const MAP_FAILED: *mut c_void = usize::MAX as *mut c_void;

    /// How much of the file gets its pages at once. One call for some hundred methods, and no more than that
    /// for a program that compiles ten.
    const BACKING_STEP: usize = 1 << 20;

    /// A refusal for the call `what`, which failed with the thread's last error.
    fn failed(what: &str) -> Refused {
        failed_with(what, &std::io::Error::last_os_error())
    }

    /// A refusal for the call `what`, which failed with `error`.
    pub(super) fn failed_with(what: &str, error: &std::io::Error) -> Refused {
        Refused(format!(
            "the system refused a code region: {what} failed ({error})"
        ))
    }

    /// Makes `call`, which answers 0 or fails with the thread's last error, until no signal interrupts it.
    fn uninterrupted(mut call: impl FnMut() -> c_int) -> std::io::Result<()> {
        loop {
            if call() == 0 {
                return Ok(());
            }
            let error = std::io::Error::last_os_error();
            if error.kind() != std::io::ErrorKind::Interrupted {
                return Err(error);
            }
        }
    }

    /// The region's file in memory, kept open for [`back`](Self::back).
    pub(super) struct File {
        fd: OwnedFd,
        /// The bytes from its start whose pages are there.
        backed: usize,
    }

    impl File {
        /// A file of `len` bytes that takes no memory yet.
        pub(super) fn new(len: usize) -> Result<File, Refused> {
            let mut limit = Limit {
                current: u64::MAX,
                maximum: u64::MAX,
            };
            // SAFETY: the call writes the two words of `limit`, a live `struct rlimit` of this frame, and
            // keeps no pointer to it.
            let read = unsafe { getrlimit(RLIMIT_FSIZE, &raw mut limit) };
            if read == 0 && limit.current < len as u64 {
                return Err(Refused(format!(
                    "the process may not make a file of {len} bytes (its file size limit, ulimit -f)"
                )));
            }
            // SAFETY: a name that ends with its zero byte, which the call reads and doesn't keep; it makes a
            // new descriptor and touches nothing else of the process.
            let mut fd = unsafe { memfd_create(NAME.as_ptr(), MFD_CLOEXEC | MFD_EXEC) };
            if fd < 0 && std::io::Error::last_os_error().raw_os_error() == Some(EINVAL) {
                // SAFETY: as above.
                fd = unsafe { memfd_create(NAME.as_ptr(), MFD_CLOEXEC) };
            }
            if fd < 0 {
                return Err(failed("memfd_create"));
            }
            // SAFETY: the descriptor just made, which nothing else owns.
            let fd = unsafe { OwnedFd::from_raw_fd(fd) };
            // SAFETY: a call on this descriptor alone, before anything maps the file.
            uninterrupted(|| unsafe { ftruncate(fd.as_raw_fd(), len as i64) })
                .map_err(|error| failed_with("ftruncate", &error))?;
            Ok(File { fd, backed: 0 })
        }

        /// Takes the file's pages up to offset `end`, at most its length `len`, from the system, where they
        /// are not there yet.
        pub(super) fn back(&mut self, end: usize, len: usize) -> std::io::Result<()> {
            if end <= self.backed {
                return Ok(());
            }
            let to = end.next_multiple_of(BACKING_STEP).min(len);
            let (from, more) = (self.backed as i64, (to - self.backed) as i64);
            // SAFETY: a call on the region's own file, inside its length: pages that were not there come to
            // be, all zero, which is what the views showed before. Pages that are there keep their bytes.
            uninterrupted(|| unsafe { fallocate(self.fd.as_raw_fd(), 0, from, more) })?;
            self.backed = to;
            Ok(())
        }
    }

    fn view(file: &File, len: usize, prot: c_int) -> *mut c_void {
        // SAFETY: a shared mapping of the region's own file, whole, at an address that the system chooses
        // (null hint, no `MAP_FIXED`): it replaces no mapping of the process.
        unsafe {
            mmap(
                std::ptr::null_mut(),
                len,
                prot,
                MAP_SHARED,
                file.fd.as_raw_fd(),
                0,
            )
        }
    }

    /// The executable view's first byte and the writable view's.
    pub(super) fn map(file: &File, len: usize) -> Result<(usize, usize), Refused> {
        let writable = view(file, len, PROT_READ | PROT_WRITE);
        if writable == MAP_FAILED {
            return Err(failed("mmap (writable)"));
        }
        let executable = view(file, len, PROT_READ | PROT_EXEC);
        if executable == MAP_FAILED {
            let refusal = failed("mmap (executable)");
            // SAFETY: the view just made, which nothing else knows of.
            let _ = unsafe { munmap(writable, len) };
            return Err(refusal);
        }
        // Who dumps the process reads every page of a shared mapping, and the file would get them all, twice
        // over. A failure leaves the views in the dump: ignored.
        for view in [writable, executable] {
            // SAFETY: a view just made, whole; the advice changes what a dump holds and no byte of it.
            let _ = unsafe { madvise(view, len, MADV_DONTDUMP) };
        }
        Ok((executable as usize, writable as usize))
    }

    /// The smallest page of x86-64.
    pub(super) const PAGE: usize = 1 << 12;

    /// Nothing to do: the pages are taken when code is written ([`File::back`]).
    pub(super) fn commit(_base: usize, _write_base: usize, _from: usize, _to: usize) -> bool {
        true
    }

    /// The refusal of a region's first `bytes` (never made here: [`commit`] cannot fail).
    pub(super) fn commit_refused(bytes: usize) -> Refused {
        Refused(format!(
            "the system refused the code region's first {bytes} bytes"
        ))
    }

    pub(super) fn write(at: usize, bytes: &[u8]) {
        // SAFETY: `CodeRegion::write` checked that the range lies inside the writable view `map` made, above
        // its published part, whose bytes in the executable view no thread executes, and where the file has
        // its pages; the source is a borrowed slice of ordinary memory, which cannot overlap the view.
        unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), at as *mut u8, bytes.len()) };
    }

    /// Nothing to do: the processor sees its own caches' stores as instructions, and what a thread has
    /// already fetched is thrown away by the `cpuid` it executes before it runs new code (ADR-036 B.6).
    pub(super) fn make_coherent(_at: usize, _len: usize) {}

    pub(super) fn unmap(base: usize, write_base: usize, len: usize) {
        // SAFETY: the two views `map` made, returned once, from the region's drop; nothing executes, reads or
        // writes them afterwards (the JIT that owns the region is gone). A failure leaves a view that nothing
        // reaches: ignored, as the macOS arm's is.
        unsafe {
            let _ = munmap(base as *mut c_void, len);
            let _ = munmap(write_base as *mut c_void, len);
        }
    }
}

#[cfg(not(any(
    all(target_os = "macos", target_arch = "aarch64"),
    windows,
    all(target_os = "linux", target_arch = "x86_64")
)))]
mod imp {
    use super::Refused;

    pub(super) fn map(_len: usize) -> Result<(usize, usize), Refused> {
        Err(Refused(
            "the JIT compiles for macOS on arm64, Windows and Linux on x86-64 alone".to_string(),
        ))
    }

    pub(super) const PAGE: usize = 1 << 12;

    pub(super) fn commit(_base: usize, _write_base: usize, _from: usize, _to: usize) -> bool {
        unreachable!("no region is made here")
    }

    pub(super) fn commit_refused(_bytes: usize) -> Refused {
        unreachable!("no region is made here")
    }

    pub(super) fn write(_at: usize, _bytes: &[u8]) {
        unreachable!("no region is made here")
    }

    pub(super) fn make_coherent(_at: usize, _len: usize) {
        unreachable!("no region is made here")
    }

    pub(super) fn unmap(_base: usize, _write_base: usize, _len: usize) {
        unreachable!("no region is made here")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[cfg(any(
        all(target_os = "macos", target_arch = "aarch64"),
        all(any(windows, target_os = "linux"), target_arch = "x86_64")
    ))]
    fn writes_go_above_the_published_part_and_within_the_region() {
        const { assert!(JIT_BUILT, "this build makes regions (slice WS-J5a)") };
        let mut region = CodeRegion::new(1 << 16).expect("a code region (ADR-036 C.5 item 2)");
        assert_eq!(region.published(), 0);
        // arm64's `mov w0, #42; ret`, little-endian (never executed here).
        let code = [0x40, 0x05, 0x80, 0x52, 0xC0, 0x03, 0x5F, 0xD6];
        region.write(0, &code).unwrap();
        region.publish(code.len()).unwrap();
        assert!(region.is_published(region.base()));
        assert!(!region.is_published(region.base() + code.len()));
        assert_eq!(region.write(0, &code), Err(RegionError::Published));
        assert_eq!(region.write((1 << 16) - 4, &code), Err(RegionError::Full));
        assert_eq!(region.publish((1 << 16) + 1), Err(RegionError::Full));
        region.write(16, &code).unwrap();
        region.publish(24).unwrap();
        assert_eq!(region.published(), 24);
        // The flush (slice WS-J1b): the part above `keep` is written and published again.
        // SAFETY: no thread runs the region's code in this test.
        unsafe { region.rewind(16) };
        assert_eq!(region.published(), 16);
        assert_eq!(region.write(8, &code), Err(RegionError::Published));
        region.write(16, &code).unwrap();
        region.publish(24).unwrap();
        // SAFETY: as above; a rewind above the published part changes nothing.
        unsafe { region.rewind(1 << 12) };
        assert_eq!(region.published(), 24);
    }

    /// A region grows within its reservation (slice WS-K80): writes stop at the usable part's
    /// end until [`CodeRegion::commit`] moves it, at the same base, and a reservation larger than
    /// 1 GiB — the JIT's default limit, which `--jit-code-limit` raises — is granted and made
    /// usable past its first GiB, one page written there (on macOS the pages are committed as they
    /// are touched; on Windows the section's pages as `commit` asks, and the 2 GiB reservation is
    /// grown by a megabyte alone, not to charge a GiB beside the other test threads).
    #[test]
    #[cfg(any(
        all(target_os = "macos", target_arch = "aarch64"),
        all(any(windows, target_os = "linux"), target_arch = "x86_64")
    ))]
    fn a_region_grows_within_its_reservation_past_one_gib() {
        let mut region = CodeRegion::reserve(1 << 20, 1 << 16).expect("a reservation");
        let base = region.base();
        assert_eq!(region.committed(), 1 << 16);
        let code = [0xC0, 0x03, 0x5F, 0xD6];
        assert_eq!(region.write(1 << 16, &code), Err(RegionError::Full));
        assert_eq!(region.publish((1 << 16) + 4), Err(RegionError::Full));
        region.commit(1 << 17).unwrap();
        assert_eq!((region.base(), region.committed()), (base, 1 << 17));
        region.write(1 << 16, &code).unwrap();
        region.publish((1 << 16) + 4).unwrap();
        assert_eq!(region.commit((1 << 20) + 1), Err(RegionError::Full));
        assert_eq!(
            region.committed(),
            1 << 17,
            "a refused commit changes nothing"
        );
        // Past 1 GiB: 2 GiB reserved, 64 MiB usable, then 1 GiB and a page more. On Windows, where
        // every page committed is charged to the commit limit beside the other test threads, the
        // reservation and a small growth (the review of b3decb83, Windows note): the run there
        // checks the commitment through both views, not its size.
        let gib = 1usize << 30;
        let (first, far) = if cfg!(windows) {
            (1 << 16, 1 << 20)
        } else {
            (64 << 20, gib)
        };
        let mut big = CodeRegion::reserve(2 * gib, first).expect("a reservation of 2 GiB");
        assert_eq!(big.write(far, &code), Err(RegionError::Full));
        big.commit(far + (1 << 16)).unwrap();
        big.write(far, &code).unwrap();
        // SAFETY: the bytes just written, inside the usable part, read through the view that
        // executes (readable on both systems); nothing executes them.
        let read = unsafe { std::slice::from_raw_parts((big.base() + far) as *const u8, 4) };
        assert_eq!(read, &code);
    }

    #[test]
    #[cfg(not(any(
        all(target_os = "macos", target_arch = "aarch64"),
        all(any(windows, target_os = "linux"), target_arch = "x86_64")
    )))]
    fn the_region_is_refused_where_the_jit_does_not_compile() {
        const { assert!(!JIT_BUILT, "this build makes no region (slice WS-J5a)") };
        assert!(CodeRegion::new(1 << 16).is_err());
    }

    /// On Windows and Linux the two views are distinct, and what is written through the writable one reads
    /// back through the executable one (C.3's dual mapping, C.6's; slices WS-J2a, WS-JL).
    #[test]
    #[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
    fn the_writable_view_writes_what_the_executable_view_reads() {
        let mut region = CodeRegion::new(1 << 16).expect("a dual-mapped region (ADR-036 C.3)");
        assert_ne!(region.base, region.write_base);
        // `mov eax, 42; ret`.
        let code = [0xB8, 0x2A, 0x00, 0x00, 0x00, 0xC3];
        region.write(0, &code).unwrap();
        region.publish(code.len()).unwrap();
        // SAFETY: the executable view is mapped readable and `publish` covered these bytes.
        let read = unsafe { std::slice::from_raw_parts(region.base() as *const u8, code.len()) };
        assert_eq!(read, &code);
    }

    /// A dump of the process leaves both views out (`dd` among a mapping's flags). It would read a page of
    /// each for every page of the limit, and a region of 24 KiB would take 2 GiB.
    #[test]
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    fn a_dump_leaves_both_views_out() {
        let region = CodeRegion::reserve(1 << 30, 1 << 16).expect("a dual-mapped region");
        let maps = std::fs::read_to_string("/proc/self/smaps").expect("the process's own mappings");
        for start in [region.base, region.write_base] {
            let from = maps
                .find(&format!("{start:x}-{:x} ", start + region.len))
                .unwrap_or_else(|| panic!("no mapping at {start:x}:\n{maps}"));
            let flags = maps[from..]
                .lines()
                .find(|line| line.starts_with("VmFlags:"));
            let flags = flags.expect("the mapping's flags");
            assert!(flags.split_whitespace().any(|flag| flag == "dd"), "{flags}");
        }
    }

    /// kernel32's calls the Windows tests of slice WS-K80W read the memory's state with.
    #[cfg(all(windows, target_arch = "x86_64"))]
    mod state {
        use std::ffi::c_void;

        /// `MEMORY_BASIC_INFORMATION` on x86-64 (48 bytes).
        #[repr(C)]
        #[derive(Default)]
        pub struct Basic {
            pub base_address: usize,
            pub allocation_base: usize,
            pub allocation_protect: u32,
            pub partition_id: u16,
            pub region_size: usize,
            pub state: u32,
            pub protect: u32,
            pub kind: u32,
        }

        /// `PROCESS_MEMORY_COUNTERS_EX`.
        #[repr(C)]
        #[derive(Default)]
        struct Counters {
            cb: u32,
            page_fault_count: u32,
            peak_working_set_size: usize,
            working_set_size: usize,
            quota_peak_paged_pool_usage: usize,
            quota_paged_pool_usage: usize,
            quota_peak_non_paged_pool_usage: usize,
            quota_non_paged_pool_usage: usize,
            pagefile_usage: usize,
            peak_pagefile_usage: usize,
            private_usage: usize,
        }

        /// `PERFORMANCE_INFORMATION`.
        #[repr(C)]
        #[derive(Default)]
        struct Performance {
            cb: u32,
            commit_total: usize,
            commit_limit: usize,
            commit_peak: usize,
            physical_total: usize,
            physical_available: usize,
            system_cache: usize,
            kernel_total: usize,
            kernel_paged: usize,
            kernel_nonpaged: usize,
            page_size: usize,
            handle_count: u32,
            process_count: u32,
            thread_count: u32,
        }

        #[link(name = "kernel32", kind = "raw-dylib")]
        unsafe extern "system" {
            /// `SIZE_T VirtualQuery(LPCVOID lpAddress, PMEMORY_BASIC_INFORMATION lpBuffer, SIZE_T
            /// dwLength)`.
            fn VirtualQuery(address: *const c_void, buffer: *mut Basic, length: usize) -> usize;
            /// `LPVOID VirtualAlloc(LPVOID lpAddress, SIZE_T dwSize, DWORD flAllocationType,
            /// DWORD flProtect)`.
            fn VirtualAlloc(
                address: *mut c_void,
                size: usize,
                kind: u32,
                protect: u32,
            ) -> *mut c_void;
            /// `HANDLE GetCurrentProcess(void)`.
            fn GetCurrentProcess() -> *mut c_void;
            /// `BOOL K32GetProcessMemoryInfo(HANDLE Process, PPROCESS_MEMORY_COUNTERS
            /// ppsmemCounters, DWORD cb)`.
            fn K32GetProcessMemoryInfo(
                process: *mut c_void,
                counters: *mut Counters,
                cb: u32,
            ) -> i32;
            /// `BOOL K32GetPerformanceInfo(PPERFORMANCE_INFORMATION pPerformanceInformation, DWORD
            /// cb)`.
            fn K32GetPerformanceInfo(information: *mut Performance, cb: u32) -> i32;
        }

        pub const MEM_COMMIT: u32 = 0x1000;
        pub const MEM_RESERVE: u32 = 0x2000;
        pub const PAGE_READWRITE: u32 = 0x04;
        pub const PAGE_EXECUTE_READ: u32 = 0x20;

        /// The state of the page at `address`.
        pub fn query(address: usize) -> Basic {
            let mut basic = Basic::default();
            // SAFETY: a query of the process's own address space into a buffer of the size given.
            let n =
                unsafe { VirtualQuery(address as *const c_void, &mut basic, size_of::<Basic>()) };
            assert_eq!(n, size_of::<Basic>(), "{}", std::io::Error::last_os_error());
            basic
        }

        /// Commits `len` bytes at `address` of one view alone.
        pub fn commit_one_view(address: usize, len: usize, protect: u32) -> bool {
            // SAFETY: the caller's range lies in a view of a `SEC_RESERVE` section it made; the
            // commitment changes no byte anybody reads.
            !unsafe { VirtualAlloc(address as *mut c_void, len, MEM_COMMIT, protect) }.is_null()
        }

        /// The process's private bytes (`PrivateUsage`) and the system's commit charge in bytes
        /// (`CommitTotal` times the page size).
        pub fn charges() -> (usize, usize) {
            let mut counters = Counters {
                cb: size_of::<Counters>() as u32,
                ..Counters::default()
            };
            let mut performance = Performance {
                cb: size_of::<Performance>() as u32,
                ..Performance::default()
            };
            // SAFETY: the process's pseudo-handle and buffers of the sizes their `cb` give.
            unsafe {
                assert_ne!(
                    K32GetProcessMemoryInfo(GetCurrentProcess(), &mut counters, counters.cb),
                    0
                );
                assert_ne!(K32GetPerformanceInfo(&mut performance, performance.cb), 0);
            }
            (
                counters.private_usage,
                performance.commit_total * performance.page_size,
            )
        }
    }

    /// ADR-036's notes of slice WS-K80, the assumption it left to confirm (slice WS-K80W, on the
    /// administrator's Windows machine): a page committed through one view of a `SEC_RESERVE`
    /// section is the section's, so the other view finds it committed, with that view's own
    /// protection — `PAGE_READWRITE` in the writable view, `PAGE_EXECUTE_READ` in the executable
    /// one — whichever view committed it; `imp::commit`'s second commitment finds the pages
    /// committed and keeps each view's protection (C.3's W^X), and the pages above stay reserved.
    #[test]
    #[cfg(all(windows, target_arch = "x86_64"))]
    fn a_page_committed_through_one_view_is_committed_in_the_other() {
        const CHUNK: usize = 1 << 16;
        let len = 1 << 20;
        let (base, write_base) = imp::map(len).expect("a reserved section");
        let read = |at: usize| {
            let basic = state::query(at);
            (basic.state, basic.protect)
        };
        let writable = (state::MEM_COMMIT, state::PAGE_READWRITE);
        let executable = (state::MEM_COMMIT, state::PAGE_EXECUTE_READ);
        assert_eq!(read(write_base).0, state::MEM_RESERVE);
        assert_eq!(read(base).0, state::MEM_RESERVE);
        // The writable view alone commits the first 64 KiB, the executable view alone the next.
        assert!(state::commit_one_view(
            write_base,
            CHUNK,
            state::PAGE_READWRITE
        ));
        assert!(state::commit_one_view(
            base + CHUNK,
            CHUNK,
            state::PAGE_EXECUTE_READ
        ));
        let both = |when: &str| {
            for at in [0, CHUNK] {
                assert_eq!(
                    read(write_base + at),
                    writable,
                    "{when}: writable view, {at:#x}"
                );
                assert_eq!(
                    read(base + at),
                    executable,
                    "{when}: executable view, {at:#x}"
                );
            }
            assert_eq!(
                read(write_base + 2 * CHUNK).0,
                state::MEM_RESERVE,
                "{when}: above"
            );
            assert_eq!(
                read(base + 2 * CHUNK).0,
                state::MEM_RESERVE,
                "{when}: above"
            );
        };
        both("each view alone");
        assert!(imp::commit(base, write_base, 0, 2 * CHUNK));
        both("both views");
        imp::write(write_base + CHUNK, &[0xC3]);
        // SAFETY: the byte just written, committed and readable in the executable view.
        assert_eq!(unsafe { *((base + CHUNK) as *const u8) }, 0xC3);
        imp::unmap(base, write_base, len);
    }

    /// The region's commit charge on Windows (ADR-036 A.4's memory; slice WS-K80W, on the
    /// administrator's Windows machine): a growth is charged to the system's commit charge by its
    /// size and not to the process's private bytes — the section's pages are shared commit, as a
    /// paging-file section's are. Both readings see more than the region: the private bytes are the
    /// whole process's and the commit charge is the whole system's, and this binary's other tests
    /// reserve and commit gigabytes beside this one. So the test reads in a child process, this
    /// test binary run again for it alone, and the child reads until one growth shows both at once,
    /// for up to a minute: the siblings end within seconds. The reservation's own charge, printed
    /// beside and not asserted, is its views' page tables (the process's) and the section's page
    /// entries.
    #[test]
    #[cfg(all(windows, target_arch = "x86_64"))]
    fn a_growth_is_charged_to_the_system_by_its_size_and_not_to_private_bytes() {
        const NAME: &str = "code_region::tests::\
                            a_growth_is_charged_to_the_system_by_its_size_and_not_to_private_bytes";
        if std::env::var_os("MT_PLATFORM_CHARGE_CHILD").is_none() {
            let out = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", NAME, "--nocapture", "--test-threads", "1"])
                .env("MT_PLATFORM_CHARGE_CHILD", "1")
                .output()
                .unwrap();
            let stdout = String::from_utf8_lossy(&out.stdout);
            assert!(
                out.status.success() && stdout.contains("1 passed"),
                "the child: {:?}\n{stdout}\n{}",
                out.status,
                String::from_utf8_lossy(&out.stderr)
            );
            println!("{stdout}");
            return;
        }
        let mib = 1usize << 20;
        let growth = 128 * mib;
        let delta = |a: usize, b: usize| b as isize - a as isize;
        let mut seen = Vec::new();
        let start = std::time::Instant::now();
        while start.elapsed() < std::time::Duration::from_secs(60) {
            let (p0, s0) = state::charges();
            let mut region = CodeRegion::reserve(1 << 30, 64 * mib).expect("1 GiB reserved");
            let (p1, s1) = state::charges();
            region.commit(64 * mib + growth).unwrap();
            let (p2, s2) = state::charges();
            println!(
                "1 GiB reserved, 64 MiB committed: private bytes {:+} KiB, system commit {:+} KiB; \
                 grown by 128 MiB: private bytes {:+} KiB, system commit {:+} KiB",
                delta(p0, p1) >> 10,
                delta(s0, s1) >> 10,
                delta(p1, p2) >> 10,
                delta(s1, s2) >> 10
            );
            let (private, system) = (delta(p1, p2), delta(s1, s2));
            seen.push((private, system));
            if private.unsigned_abs() < mib && system.abs_diff(growth as isize) < 4 * mib {
                return;
            }
            drop(region);
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        panic!("private bytes and system commit at a growth of {growth} bytes: {seen:?}");
    }

    /// A process whose Arbitrary Code Guard prohibits dynamic code is refused the region, with
    /// the reason C.1's notice prints (C.3; slice WS-J2a), in a child process: this test binary
    /// run again, which turns the guard on for itself (`SetProcessMitigationPolicy`, irreversible
    /// for the process) and asks for a region — refused at the policy read —, then (the review's
    /// note 4, slice WS-J2b) asks for the mapping with the policy read skipped, so that the
    /// system's own refusal, error 1655 (`ERROR_DYNAMIC_CODE_BLOCKED`), gives the same reason.
    #[test]
    #[cfg(all(windows, target_arch = "x86_64"))]
    fn a_process_that_prohibits_dynamic_code_is_refused_the_region() {
        const NAME: &str =
            "code_region::tests::a_process_that_prohibits_dynamic_code_is_refused_the_region";
        if std::env::var_os("MT_PLATFORM_ACG_CHILD").is_some() {
            #[link(name = "kernel32", kind = "raw-dylib")]
            unsafe extern "system" {
                /// `BOOL SetProcessMitigationPolicy(PROCESS_MITIGATION_POLICY MitigationPolicy,
                /// PVOID lpBuffer, SIZE_T dwLength)`: the calling process's own policy.
                fn SetProcessMitigationPolicy(
                    mitigation_policy: i32,
                    lp_buffer: *const std::ffi::c_void,
                    dw_length: usize,
                ) -> i32;
            }
            // `ProcessDynamicCodePolicy` with `ProhibitDynamicCode`, its first flag.
            let flags = 1u32;
            // SAFETY: a buffer of the 4 bytes `PROCESS_MITIGATION_DYNAMIC_CODE_POLICY` is, read
            // by the call alone; the policy binds this child process, which exists for it.
            let set = unsafe {
                SetProcessMitigationPolicy(2, std::ptr::from_ref(&flags).cast(), size_of::<u32>())
            };
            assert_ne!(set, 0, "{}", std::io::Error::last_os_error());
            let refusal = CodeRegion::new(1 << 16).expect_err("the guard refuses the region");
            assert!(refusal.0.contains("Arbitrary Code Guard"), "{refusal}");
            // The mapping itself, the policy unread: the system answers 1655.
            let refusal = imp::map_reading_policy(1 << 16, false)
                .expect_err("the guard refuses the mapping itself");
            assert!(refusal.0.contains("Arbitrary Code Guard"), "{refusal}");
            let notice = format!("manytalk: the JIT is off: {refusal} (ADR-036 C.1)");
            println!("the notice: {notice}");
            return;
        }
        let exe = std::env::current_exe().unwrap();
        let out = std::process::Command::new(exe)
            .args(["--exact", NAME, "--nocapture", "--test-threads", "1"])
            .env("MT_PLATFORM_ACG_CHILD", "1")
            .output()
            .unwrap();
        let stdout = String::from_utf8_lossy(&out.stdout);
        assert!(
            out.status.success()
                && stdout.contains("1 passed")
                && stdout.contains(
                    "the notice: manytalk: the JIT is off: the process prohibits dynamic code"
                ),
            "the child: {:?}\n{stdout}\n{}",
            out.status,
            String::from_utf8_lossy(&out.stderr)
        );
    }
}
