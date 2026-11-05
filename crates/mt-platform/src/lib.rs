//! Windows' foreign calls behind safe wrappers (ADR-024 B; the owner's decision D52).
//!
//! ManyTalk's crates are `std` only (ADR-007), and `std` leaves five things of Windows out of
//! reach, which this crate wraps:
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
//!   heap's semispaces, which on macOS a lazily mapped zeroed allocation gives (B.6).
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
//! # The rule (ADR-007, as amended by D52)
//!
//! The workspace denies `unsafe`; `mt-core`, `mt-heap` and this crate opt in at crate level. Here
//! every foreign function is declared by hand in an `unsafe extern "system"` block and linked with
//! `kind = "raw-dylib"`, so no import library is needed on either Windows architecture; each call
//! stands in one `unsafe` block with its `// SAFETY:` comment, inside a safe wrapper whose contract
//! its documentation states, and so does the slice a reservation lends over its committed words.
//! `mt-net`, `mt-heap`, `mt-sched` and `manytalk` depend on this crate for Windows alone
//! (`[target.'cfg(windows)'.dependencies]`) and call the wrappers without `unsafe` of their own.
//! The crate stays `std` only: no `windows-sys`, no normal dependency.
//!
//! Off Windows the crate is empty but for this documentation: nothing of it compiles for macOS,
//! whose code paths stay as they are (ADR-024 B.0). `scripts/check.sh` compiles and lints it for
//! `x86_64-pc-windows-msvc` and `aarch64-pc-windows-msvc` on every run (A.5).
// ADR-007 as amended by D52: the third crate that opts in to `unsafe`, for Windows' foreign calls
// alone; every block carries its `// SAFETY:` comment.
#![allow(unsafe_code)]

#[cfg(windows)]
mod windows;

#[cfg(windows)]
pub use windows::{FileType, Readiness, file_type, fill_random, wait_readable};

// ADR-026 B.4 (the owner's decision D62): the wait of the scheduler's timer thread.
#[cfg(windows)]
pub use windows::{HighResolutionTimer, Woken};

#[cfg(all(windows, not(feature = "placement")))]
pub use windows::Reservation;

// The measuring build `placement` (ADR-025 H.4; slice WS-P3.7; never shipped): the reservation lent
// from an offset past a 2 MiB boundary while one is set, the same calls made; the default build's
// reservation beside it under its own name.
#[cfg(all(windows, feature = "placement"))]
pub use windows::Reservation as DefaultReservation;
#[cfg(all(windows, feature = "placement"))]
pub use windows::placement::{Reservation, set_reservation_offset};

#[cfg(all(windows, feature = "timer-period"))]
pub use windows::TimerPeriod;
