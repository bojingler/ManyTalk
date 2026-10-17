//! Clocks.
//!
//! Observing a clock is an external input (§30.1 external effect; §32 replay records it), so
//! the primitives `clockMonotonicMillis` and `clockWallMillis` are tagged as external effects
//! in [`PRIMITIVES`](crate::PRIMITIVES). The functions here are the direct implementations;
//! the pool wraps them for uniform delivery through the completion queue.

use std::sync::OnceLock;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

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
}
