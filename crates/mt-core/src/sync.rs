//! A mutex acquisition that tries before it blocks (ADR-021 E.4 d's contention, slice WS-A11.2).
//!
//! Under many workers a short, hot critical section — the scope slab's, the chunk table's, a
//! family's slot stripe — is held for a fraction of a microsecond, but a thread that blocks on it
//! sleeps in the kernel and is woken by the holder's unlock: the platform's mutex hands the lock
//! over through a wake-up whose latency is many times the section's length, and the lock then
//! convoys — each holder in turn waiting for a wake. [`lock`] first tries the lock a few times
//! without blocking, backing off between tries, and only then blocks, so a section released a
//! moment later is taken by the spinning thread at once.

use std::sync::{Mutex, MutexGuard, PoisonError, TryLockError};

/// The tries before blocking; the backoff between them doubles up to [`MAX_BACKOFF`] spins.
const TRIES: u32 = 12;

/// The most spin hints between two tries.
const MAX_BACKOFF: u32 = 64;

/// Locks `mutex` — a poisoned one as well, as every caller here treats poisoning (the data are
/// kept consistent by each section, never by unwinding) —, trying it without blocking first.
#[inline]
pub fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    let mut backoff = 1;
    for _ in 0..TRIES {
        match mutex.try_lock() {
            Ok(guard) => return guard,
            Err(TryLockError::Poisoned(poisoned)) => return poisoned.into_inner(),
            Err(TryLockError::WouldBlock) => {
                for _ in 0..backoff {
                    std::hint::spin_loop();
                }
                backoff = (backoff * 2).min(MAX_BACKOFF);
            }
        }
    }
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    #[test]
    fn a_poisoned_mutex_is_locked_as_every_caller_treats_it() {
        let mutex = Arc::new(Mutex::new(7));
        let poisoner = Arc::clone(&mutex);
        let _ = std::thread::spawn(move || {
            let _guard = poisoner.lock().unwrap();
            panic!("poisons the mutex");
        })
        .join();
        assert!(mutex.is_poisoned());
        assert_eq!(*lock(&mutex), 7);
    }

    #[test]
    fn contended_increments_are_all_counted() {
        // Many threads on one short section: the tries, the backoff and the blocking fallback
        // together lose no increment.
        let mutex = Arc::new(Mutex::new(0u64));
        let threads: Vec<_> = (0..8)
            .map(|_| {
                let mutex = Arc::clone(&mutex);
                std::thread::spawn(move || {
                    for _ in 0..10_000 {
                        *lock(&mutex) += 1;
                    }
                })
            })
            .collect();
        for thread in threads {
            thread.join().unwrap();
        }
        assert_eq!(*lock(&mutex), 80_000);
    }
}
