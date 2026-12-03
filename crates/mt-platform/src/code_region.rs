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
//! **Elsewhere** — Windows (its dual mapping, C.3, is slice J2's), macOS on x86-64, Linux (nothing
//! ships for Linux) — [`CodeRegion::new`] answers [`Refused`] and the JIT stays off with one
//! notice (C.1). A system that refuses the mapping (a hardened runtime without the `allow-jit`
//! entitlement answers `EINVAL`, C.5 item 6) is refused the same way, never retried.

use std::fmt;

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

/// The JIT's code region (ADR-036 C.1): `len` bytes of address space, written once above the
/// published part ([`write`](Self::write)), then published ([`publish`](Self::publish)) and
/// executed, never written again; returned to the system when dropped.
///
/// # The contract (C.1, C.2)
///
/// - **W^X.** The region is never writable and executable for one thread at once: `write`
///   switches the calling thread's protection off for the copy and on again before it returns,
///   and the copy is the standard library's, never code of the region. Other threads execute the
///   region meanwhile, their protection untouched.
/// - **Write-once.** `write` refuses an offset below the published part, so no byte a thread may
///   execute changes.
/// - **Coherence.** `publish` makes the instructions of the range coherent before it returns;
///   code is executed only after its publication (the caller's half: it enters the region only at
///   addresses below [`published`](Self::published), through its own `unsafe`).
pub struct CodeRegion {
    /// The region's first byte.
    base: usize,
    /// Its size in bytes.
    len: usize,
    /// The bytes published so far, from the base.
    published: usize,
}

impl CodeRegion {
    /// A region of `len` bytes of address space (committed by the system as it is touched), or
    /// the reason the system refused it.
    pub fn new(len: usize) -> Result<CodeRegion, Refused> {
        if len == 0 {
            return Err(Refused("an empty code region".to_string()));
        }
        let base = imp::map(len)?;
        Ok(CodeRegion {
            base,
            len,
            published: 0,
        })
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
    /// write protection off for the copy alone (the contract's W^X).
    pub fn write(&mut self, at: usize, bytes: &[u8]) -> Result<(), RegionError> {
        if at < self.published {
            return Err(RegionError::Published);
        }
        if at.checked_add(bytes.len()).is_none_or(|end| end > self.len) {
            return Err(RegionError::Full);
        }
        imp::write(self.base + at, bytes);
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
        if end > self.len {
            return Err(RegionError::Full);
        }
        if end > self.published {
            imp::make_coherent(self.base + self.published, end - self.published);
            self.published = end;
        }
        Ok(())
    }
}

impl Drop for CodeRegion {
    fn drop(&mut self) {
        // The region's own parts, returned once; whoever executes its code keeps the region alive
        // meanwhile (the JIT owns it and drops it after its last entry).
        imp::unmap(self.base, self.len);
    }
}

impl fmt::Debug for CodeRegion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CodeRegion")
            .field("base", &format_args!("{:#x}", self.base))
            .field("len", &self.len)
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

    pub(super) fn map(len: usize) -> Result<usize, Refused> {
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
        Ok(start as usize)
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

    pub(super) fn unmap(base: usize, len: usize) {
        // SAFETY: `base` and `len` are the mapping `map` made, returned once, from the region's
        // drop; nothing executes or reads the region afterwards (the JIT that owns it is gone).
        // A failure leaves the pages mapped, which nothing reaches: ignored, as `Mapping`'s is.
        let _ = unsafe { munmap(base as *mut c_void, len) };
    }
}

#[cfg(not(all(target_os = "macos", target_arch = "aarch64")))]
mod imp {
    use super::Refused;

    pub(super) fn map(_len: usize) -> Result<usize, Refused> {
        Err(Refused(if cfg!(windows) {
            "Windows' executable memory comes with slice J2".to_string()
        } else {
            "the JIT compiles for arm64 on macOS alone".to_string()
        }))
    }

    pub(super) fn write(_at: usize, _bytes: &[u8]) {
        unreachable!("no region is made off macOS on arm64")
    }

    pub(super) fn make_coherent(_at: usize, _len: usize) {
        unreachable!("no region is made off macOS on arm64")
    }

    pub(super) fn unmap(_base: usize, _len: usize) {
        unreachable!("no region is made off macOS on arm64")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    fn writes_go_above_the_published_part_and_within_the_region() {
        let mut region = CodeRegion::new(1 << 16).expect("a MAP_JIT region (ADR-036 C.5 item 2)");
        assert_eq!(region.published(), 0);
        // `mov w0, #42; ret`, little-endian.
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

    #[test]
    #[cfg(not(all(target_os = "macos", target_arch = "aarch64")))]
    fn the_region_is_refused_off_macos_on_arm64() {
        assert!(CodeRegion::new(1 << 16).is_err());
    }
}
