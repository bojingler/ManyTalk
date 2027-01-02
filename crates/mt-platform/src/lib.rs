//! The platforms' foreign calls behind safe wrappers: Windows' since the owner's decision D52
//! (ADR-024 B), macOS's and Linux's since D94 (ADR-032 D.8, question 13).
//!
//! ManyTalk's crates are `std` only (ADR-007), and `std` leaves some of each platform out of
//! reach, which this crate wraps. On every platform:
//!
//! - [`physical_memory`] (and [`memory`]): the memory the heap's default ceiling counts from
//!   (ADR-032 E.8) — macOS's `hw.memsize` through `sysctlbyname`, else `/usr/sbin/sysctl -n` run as
//!   a process; Linux's `/proc/meminfo` and the process's cgroup limit, read as files;
//!   `GlobalMemoryStatusEx` and the Job Object's limit (`QueryInformationJobObject`) on Windows.
//! - [`topology`]: the cores, grouped by L3 slice with their SMT siblings, and the largest cache,
//!   which the copy threads' count-up counts by and copies beyond (ADR-032 D.4) — `sysctlbyname`'s
//!   `hw.physicalcpu` and cache sizes on macOS, `/sys` read as files on Linux,
//!   `GetLogicalProcessorInformationEx` and `GetActiveProcessorCount` on Windows.
//! - [`ThreadPlacement`]: a copy thread placed on the processor its placement's order gives it
//!   (D.3) — `pthread_set_qos_class_self_np`'s `QOS_CLASS_USER_INTERACTIVE` on macOS,
//!   `sched_setaffinity` on Linux, `SetThreadGroupAffinity` over both processor groups on Windows
//!   —, the order around the processor of the thread that makes the pool, which leads the
//!   count-up's copies ([`current_processor`]: Linux's `/proc/thread-self/stat`, read as a file;
//!   Windows' `GetCurrentProcessorNumberEx`, since the owner's decision D98 of 2026-11-13).
//! - [`WorkerPlacement`]: the parallel executor's workers given Windows' processor groups when
//!   they outnumber what one group holds ([`assign_groups`], [`GroupSpread`]; ADR-024's section
//!   "Windows' processor groups for the workers", slice WS-N5) — a worker's whole group through
//!   `SetThreadGroupAffinity`, the copy threads' function; nothing on macOS and Linux, which have
//!   no processor groups —, and [`active_processors`], every group's processors
//!   (`GetActiveProcessorCount` on Windows), the count the default worker count's option (b)
//!   takes.
//! - [`give_back`] and [`take_back`]: pages of the heap's idle semispace given back to the system
//!   and taken back before their reuse (ADR-032 E.3) — `madvise` on macOS and Linux, nothing
//!   elsewhere; on Windows the reservation's `decommit_from` (`VirtualFree` with
//!   `MEM_DECOMMIT`) gives its pages back instead.
//! - [`Mapping`]: the heap's semispaces as fresh anonymous memory, returned to the system when
//!   dropped (the administrator's decision D130; ADR-032 D.8's amendment of 2026-11-21; slice
//!   WS-K30) — `mmap` (anonymous, private) and `munmap` on macOS and Linux; elsewhere the global
//!   allocator's zeroed allocation, which on Windows only the measuring build `zeroed-semispaces`
//!   takes.
//! - [`advise_huge_pages`]: huge pages over the count-up's scratch heap alone (ADR-032 D.4, D.8;
//!   the owner's decision D97) — the same `madvise` with `MADV_HUGEPAGE`, on Linux alone; nothing
//!   elsewhere, and a refusal leaves the pages small.
//! - [`on_termination`]: `SIGINT` and `SIGTERM` — since slice WS-K38 `SIGHUP` too, the terminal
//!   closed — set a flag instead of ending the process, so that
//!   `manytalk mcp` stops cleanly (ADR-035 C.3; the administrator's decision D127) — `signal` from
//!   the C library on macOS and Linux, its handler two atomic stores; on Windows, where Claude
//!   Code closes a stdio server's standard input instead, a console's Ctrl-C, Ctrl-Break and
//!   closed window set it since slice WS-MC4 (the administrator's decision D139:
//!   `SetConsoleCtrlHandler`). [`last_termination_signal`]
//!   answers which signal it was, [`on_termination_unless_ignored`] leaves an ignored signal
//!   ignored, and [`end_by`] ends the process as that signal ends one that
//!   does not catch it — `signal` with `SIG_DFL`, then `/bin/kill` run as a process; on Windows an
//!   exit with [`CONTROL_C_EXIT`] —, what `manytalk serve` does once it has removed its token files
//!   (the administrator's decision D134).
//! - [`CodeRegion`]: the JIT's executable memory (ADR-036 C.1, C.2, C.4; the administrator's
//!   decision D164 (5); slice WS-J1a) — on macOS on arm64 one `MAP_JIT` region (`mmap`, `munmap`),
//!   written with the calling thread's write protection off for the copy alone
//!   (`pthread_jit_write_protect_np`, after `pthread_jit_write_protect_supported_np`) and made
//!   coherent when published (`sys_icache_invalidate`), under a contract that keeps W^X; on
//!   Windows on x86-64 (C.3; slice WS-J2a) one section mapped twice, writable and executable
//!   (`CreateFileMappingW`, `MapViewOfFileEx`, `CloseHandle`, `FlushInstructionCache`,
//!   `UnmapViewOfFile`), after the ACG test (`GetProcessMitigationPolicy`, `GetCurrentProcess`);
//!   elsewhere — Windows on arm64 too (B.9) — refused ([`Refused`]), the JIT then off with one
//!   notice.
//! - [`descriptor_limit`]: the soft limit on the process's open descriptors, which bounds the
//!   connections a served port lets wait for their request (ADR-035 C.5, D.3; slice WS-RJ3) — no
//!   foreign function: `/proc/self/limits` read as a file on Linux, `ulimit -n` of `/bin/sh -c`
//!   run as a process elsewhere on POSIX, none on Windows, which counts no socket against such a
//!   limit.
//! - [`make_room_for_descriptors`]: the process's table of open descriptors made large before its
//!   first thread, on Linux, where every thread that needs a place waits while it grows — no
//!   foreign function: the standard input duplicated and the duplicates closed.
//! - [`make_owner_only_dir`]: a directory made its user's alone, the change journal's wherever a
//!   project lies (ADR-035 J.8; slice WS-W2) — no foreign function: mode 0700 on POSIX; on Windows
//!   exactly a protected ACL of the user, `SYSTEM` and the Administrators, inherited alone by what
//!   it holds, the user the owner of it all, checked and repaired by `icacls` run as a process with
//!   the SID `whoami /user` prints; a file system without ACLs (FAT, exFAT) answered
//!   [`Access::Unprotected`].
//! - [`continuous_micros`]: microseconds since the machine's boot on a monotonic clock that keeps
//!   counting while the machine sleeps, the timer of a lease holder
//!   (ADR-T01 F row H13, TESSERA's decisions T43 and T46) — `clock_gettime` with `CLOCK_MONOTONIC` on
//!   macOS, with `CLOCK_BOOTTIME` on 64-bit Linux, `QueryInterruptTime` on Windows; `None`
//!   elsewhere and where the call fails, the primitive then failing.
//! - [`Dir`]: an open directory, whose entries are opened, made, renamed, removed and listed one
//!   name at a time and never through a link — the data directory's files
//!   (ADR-T01 F row H5, TESSERA's decision T48) — `openat`, `mkdirat`, `renameat`, `unlinkat`,
//!   `fdopendir`, `readdir` and `closedir` on macOS and 64-bit Linux; on Windows no foreign
//!   function: directories held open so that none is renamed.
//! - [`SocketSet`]: one wait for the first of many sockets, up to a thousand and more on one thread
//!   (ADR-T01 F row H7, slice tessera-carrier) — `poll` on macOS, Linux and
//!   the other Unixes, `WSAPoll` on Windows.
//!
//! On Windows (ADR-024 B; D52):
//!
//! - `fill_random`: operating-system entropy from `ProcessPrng` (§30.4: external entropy is an
//!   external-effect interface; ADR-024 B.1). The Unix arm of `mt_net::entropy` reads
//!   `/dev/urandom`; `std::random` is still nightly-only in Rust 1.99.
//! - `file_type`: a handle's file type from `GetFileType`, which tells a pipe or a socket from the
//!   `NUL` device, a file and a console: what `manytalk serve`'s standard input is (B.2).
//! - `wait_readable`: a socket's readability from `WSAPoll`, so that the blocking-service pool
//!   waits for a read in bounded slices without a receive timeout, which Windows documents as
//!   leaving the connection indeterminate when it fires (§27.1; B.12).
//! - `Reservation`: address space reserved with `VirtualAlloc(MEM_RESERVE)`, committed from its
//!   start as it fills and lent as atomic words, released with `VirtualFree` when dropped: the
//!   heap's semispaces, which on macOS a lazily mapped zeroed allocation gives (B.6). Since D94
//!   its pages above a bound can be decommitted (`decommit_from`, `VirtualFree` with
//!   `MEM_DECOMMIT`; ADR-032 E.3), an `unsafe` method whose contract the caller keeps.
//! - `ReservedTable`: a `Reservation` lent as a table of [`Atomics`] values by its committed
//!   prefix, committed and decommitted by the reservation's own calls: the sliding compaction's
//!   side tables on the heap's reservation arm (ADR-034 A.9, C.4, C.5; slice WS-RC3).
//! - `HighResolutionTimer`: a waitable timer made with `CREATE_WAITABLE_TIMER_HIGH_RESOLUTION`
//!   and an auto-reset event, waited for together — the timer armed for a due time
//!   (`SetWaitableTimer`), the first of the two answered (`WaitForMultipleObjects`), the event set
//!   from another thread (`SetEvent`), both closed when dropped (`CloseHandle`): the wait of the
//!   scheduler's timer thread, which ends a runtime sleep on time where `park_timeout` and
//!   `Condvar::wait_timeout` end on the 15.6 ms tick (ADR-026 B.4; the owner's decision D62,
//!   question 5, added its six `kernel32` functions to D52's list).
//!
//! In the measuring build `placement` (ADR-025 H.4; slice WS-P3.7) `Reservation` lends its words
//! from an offset past a 2 MiB boundary while one is set (`set_reservation_offset`), reserving that
//! much more with the same two calls; no foreign function is added for it.
//!
//! `timeBeginPeriod` joins them in a measuring build alone (ADR-025 V3; ADR-007's note of slice
//! WS-P3.1): behind the feature `timer-period`, `TimerPeriod` asks Windows for a 1 ms system timer
//! for the process's life and ends the request when dropped — for the platform study's variant
//! that prices the 15.6 ms tick in the timed waits, the idle workers' park and the parallel suite.
//! No shipped build compiles it: D52's condition for a shipped call, slice WS-N2.1's probe, asked
//! for none (ADR-024 B.8).
//!
//! # The rule (ADR-007, as amended by D52, D94, D127 and D130)
//!
//! The workspace denies `unsafe`; `mt-core`, `mt-heap` and this crate opt in at crate level. Here
//! every foreign function is declared by hand in an `unsafe extern` block — `"system"` with
//! `kind = "raw-dylib"` on Windows, so no import library is needed on either Windows architecture;
//! `"C"` from the C library every Unix executable links already on macOS and Linux —; each call
//! stands in one `unsafe` block with its `// SAFETY:` comment, inside a safe wrapper whose contract
//! its documentation states, and so does the slice a reservation lends over its committed words.
//! Every function D94 added is optional: where a call fails, its wrapper answers what D.8's table
//! names as the `std`-only fallback (a process run, a file read, `None`, or nothing done). D130's
//! `mmap` is the exception: a mapping the system refuses is the caller's refused reservation
//! (ADR-032 E.9), the fallback, the allocator's zeroed path, serving only the systems without it.
//! `mt-sched` depends on this crate for Windows alone (`[target.'cfg(windows)'.dependencies]`),
//! `mt-heap`, `manytalk` and, since TESSERA's H13 (T46), `mt-net` on every platform; all call the
//! wrappers without `unsafe` of their own. The crate stays `std` only: no `windows-sys`, no
//! `libc`, no normal dependency.
//!
//! `scripts/check.sh` compiles and lints it for macOS, `x86_64-pc-windows-msvc` and
//! `aarch64-pc-windows-msvc` on every run (ADR-024 A.5); the Linux arm — `sched_setaffinity`, the
//! file reads, since D130 the semispaces' mapping and since TESSERA's H13 the clock — is compiled
//! where it runs, its parsers tested everywhere on fixtures.
// ADR-007 as amended by D52 and D94: the third crate that opts in to `unsafe`, for the platforms'
// foreign calls alone; every block carries its `// SAFETY:` comment.
#![allow(unsafe_code)]

mod code_region;
mod descriptors;
mod groups;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
mod mapping;
mod memory;
mod owner_only;
mod pages;
mod placement;
mod signals;
mod topology;

pub use code_region::{CodeRegion, JIT_BUILT, Refused, RegionError};
pub use descriptors::{
    descriptor_limit, limit_of_proc_limits, limit_of_ulimit, make_room_for_descriptors,
};
pub use groups::{GroupSpread, ProcessorGroup, WorkerPlacement, active_processors, assign_groups};
pub use mapping::Mapping;
pub use memory::{Memory, memory, physical_memory};
pub use owner_only::{
    Access, Dacl, decode_console, holds_no_acl, icacls_arguments, make_owner_only_dir,
    owner_of_sddl, saved_entries, sid_of_whoami,
};
#[cfg(windows)]
pub use owner_only::{dacl_of, security_of, user_sid, verbatim};
pub use pages::{Atomics, GRANULE, advise_huge_pages, give_back, take_back};
pub use placement::ThreadPlacement;
pub use signals::{
    CONTROL_C_EXIT, TerminationSignal, end_by, last_termination_signal, on_termination,
    on_termination_unless_ignored,
};
pub use topology::{Core, Placement, Processor, Slice, Topology, current_processor, topology};

// For TESSERA (ADR-T01 F row H13; T43, T46): a clock that counts through sleep, in a
// module of its own.
mod clock;
pub use clock::continuous_micros;

// For TESSERA (ADR-T01 F row H5; T48): files reached from an open directory, never
// through a link, in a module of its own.
mod dir;
pub use dir::{Dir, DirError, EntryKind, FileAccess, Standing};

// For TESSERA (ADR-T01 F row H7; slice tessera-carrier): one wait for many sockets.
mod sockets;
pub use sockets::SocketSet;
#[cfg(unix)]
pub use sockets::reader_gone;

#[cfg(windows)]
mod windows;

#[cfg(windows)]
pub use windows::{FileType, Readiness, file_type, fill_random, wait_readable};

// ADR-026 B.4 (the owner's decision D62): the wait of the scheduler's timer thread.
#[cfg(windows)]
pub use windows::{HighResolutionTimer, Woken};

#[cfg(all(windows, not(feature = "placement")))]
pub use windows::Reservation;

// ADR-034 A.9, C.4, C.5 (slice WS-RC3): the compaction's side tables on the heap's reservation
// arm, each a reservation of its own lent as a table, in every build (the default reservation
// beneath, the measuring build `placement` included).
#[cfg(windows)]
pub use windows::ReservedTable;

// The measuring build `placement` (ADR-025 H.4; slice WS-P3.7; never shipped): the reservation lent
// from an offset past a 2 MiB boundary while one is set, the same calls made; the default build's
// reservation beside it under its own name.
#[cfg(all(windows, feature = "placement"))]
pub use windows::Reservation as DefaultReservation;
#[cfg(all(windows, feature = "placement"))]
pub use windows::placement::{Reservation, set_reservation_offset};

#[cfg(all(windows, feature = "timer-period"))]
pub use windows::TimerPeriod;
