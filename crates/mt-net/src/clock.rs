//! Clocks.
//!
//! Observing a clock is an external input (§30.1 external effect; §32 replay records it), so
//! the primitives `clockMonotonicMillis` and `clockWallMillis` are tagged as external effects
//! in [`PRIMITIVES`](crate::PRIMITIVES), and so is `clockContinuousMicros` (on the branch
//! TESSERA: ADR-T01 F row H13, its decisions T43 and T46). The functions here are the direct
//! implementations; the pool wraps them for uniform delivery through the completion queue.
//!
//! The monotonic clock is `Instant`, which stops while the machine sleeps on macOS
//! (`CLOCK_UPTIME_RAW`) and on Linux (`CLOCK_MONOTONIC`), anchored at the process's first
//! reading. The continuous clock, [`continuous_micros`], counts on while the machine sleeps and
//! from the machine's boot, so that readings of two processes compare: a lease holder's timer
//! (TESSERA's Appendix A), read through `mt_platform::continuous_micros`, the one platform call
//! here.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::error::{NetError, NetErrorKind};

fn anchor() -> Instant {
    static ANCHOR: OnceLock<Instant> = OnceLock::new();
    *ANCHOR.get_or_init(Instant::now)
}

/// Time elapsed on the monotonic clock since its first observation in this process.
///
/// The zero point is arbitrary but fixed for the life of the process; differences between two
/// observations are meaningful, absolute values are not.
pub fn monotonic_now() -> Duration {
    anchor().elapsed()
}

/// [`monotonic_now`] in whole milliseconds, saturating.
pub fn monotonic_millis() -> u64 {
    duration_millis(monotonic_now())
}

/// Microseconds since the machine's boot on a monotonic clock that keeps counting while the
/// machine sleeps (`clockContinuousMicros`; ADR-T01 F row H13): `mt_platform::continuous_micros`,
/// never answered below a reading this process answered before, so that it never decreases
/// within the process even should the system's clock step back. Fails with
/// [`NetErrorKind::Unsupported`] where the platform has no such clock or its call fails: the
/// primitive fails, and no lease rests on a clock that is not there (T46).
pub fn continuous_micros() -> Result<u64, NetError> {
    static LATEST: AtomicU64 = AtomicU64::new(0);
    let reading = mt_platform::continuous_micros().ok_or_else(|| {
        NetError::new(
            NetErrorKind::Unsupported,
            "no clock that counts through sleep on this platform",
        )
    })?;
    let latest = LATEST.fetch_max(reading, Ordering::Relaxed);
    Ok(reading.max(latest))
}

/// Whole milliseconds since the Unix epoch on the wall clock; `0` if the clock is set before
/// the epoch. The wall clock may jump; it is for timestamps, not for measuring.
pub fn wall_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, duration_millis)
}

fn duration_millis(duration: Duration) -> u64 {
    u64::try_from(duration.as_millis()).unwrap_or(u64::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn monotonic_never_decreases_and_wall_is_after_2020() {
        let a = monotonic_millis();
        let b = monotonic_millis();
        assert!(b >= a);
        assert!(monotonic_now() >= Duration::from_millis(a));
        // 2020-01-01T00:00:00Z in milliseconds.
        assert!(wall_millis() > 1_577_836_800_000);
    }

    #[test]
    fn continuous_never_decreases_and_counts_from_the_boot() {
        let first = continuous_micros().unwrap();
        let second = continuous_micros().unwrap();
        assert!(second >= first);
        // The process started a moment ago; the machine was booted before it, so the continuous
        // reading exceeds the monotonic clock's, which counts from this process's first reading.
        assert!(Duration::from_micros(second) >= monotonic_now());
    }
}
