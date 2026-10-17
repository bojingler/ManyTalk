//! The safepoint handshake primitive (ADR-002 quiescence handshake, ADR-003 `attention` word).

use std::sync::atomic::{AtomicU64, Ordering};

/// A request–acknowledge counter pair for stopping every worker at a safepoint.
///
/// Intended protocol (M2 and later, N workers; M1 drives the single worker from the collector):
///
/// 1. The requester (collector, authority quiescence, image save) calls [`Safepoint::request`]
///    and gets the new epoch. Only one requester is active at a time; a higher layer serialises
///    requesters.
/// 2. Each worker polls [`Safepoint::pending`] with the last epoch it acknowledged, at every
///    send, backward branch and allocation (the ADR-003 `attention` word). On a new epoch it
///    spills its state so that every oop it holds is reachable through its [`crate::Roots`],
///    calls [`Safepoint::acknowledge`] and parks until [`Safepoint::released`] answers `true`.
/// 3. The requester waits until [`Safepoint::all_acknowledged`], does its work (nothing moves
///    before this point), and calls [`Safepoint::release`].
///
/// Workers that are parked in a managed wait count as acknowledged for every epoch; the
/// scheduler acknowledges on their behalf when it parks them and re-checks on wake-up.
#[derive(Debug, Default)]
pub struct Safepoint {
    workers: AtomicU64,
    requested: AtomicU64,
    acknowledged: AtomicU64,
    released: AtomicU64,
}

impl Safepoint {
    /// A handshake for `workers` participants; no epoch has been requested.
    pub fn new(workers: u64) -> Safepoint {
        Safepoint {
            workers: AtomicU64::new(workers),
            ..Safepoint::default()
        }
    }

    /// Changes the number of participants (workers are added outside any handshake).
    pub fn set_workers(&self, workers: u64) {
        self.workers.store(workers, Ordering::SeqCst);
    }

    /// Number of participants.
    pub fn workers(&self) -> u64 {
        self.workers.load(Ordering::SeqCst)
    }

    /// Opens a new epoch and returns it; resets the acknowledgement count.
    pub fn request(&self) -> u64 {
        self.acknowledged.store(0, Ordering::SeqCst);
        self.requested.fetch_add(1, Ordering::SeqCst) + 1
    }

    /// The current epoch (number of requests so far).
    pub fn epoch(&self) -> u64 {
        self.requested.load(Ordering::SeqCst)
    }

    /// Worker side: is there a request newer than `seen_epoch`?
    pub fn pending(&self, seen_epoch: u64) -> bool {
        self.requested.load(Ordering::SeqCst) != seen_epoch
    }

    /// Worker side: acknowledges the current epoch; returns the acknowledgements so far.
    pub fn acknowledge(&self) -> u64 {
        self.acknowledged.fetch_add(1, Ordering::SeqCst) + 1
    }

    /// Requester side: have all participants acknowledged the current epoch?
    pub fn all_acknowledged(&self) -> bool {
        self.acknowledged.load(Ordering::SeqCst) >= self.workers.load(Ordering::SeqCst)
    }

    /// Requester side: the work is done, workers may resume.
    pub fn release(&self) {
        self.released
            .store(self.requested.load(Ordering::SeqCst), Ordering::SeqCst);
    }

    /// Worker side: has `epoch` been released?
    pub fn released(&self, epoch: u64) -> bool {
        self.released.load(Ordering::SeqCst) >= epoch
    }

    /// `true` while an epoch is requested but not released.
    pub fn in_progress(&self) -> bool {
        self.released.load(Ordering::SeqCst) < self.requested.load(Ordering::SeqCst)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn single_threaded_handshake_round() {
        let sp = Safepoint::new(2);
        assert!(!sp.pending(0) && !sp.in_progress());
        let e = sp.request();
        assert_eq!(e, 1);
        assert!(sp.pending(0) && !sp.pending(1) && sp.in_progress() && !sp.all_acknowledged());
        assert_eq!(sp.acknowledge(), 1);
        assert!(!sp.all_acknowledged());
        assert_eq!(sp.acknowledge(), 2);
        assert!(sp.all_acknowledged() && !sp.released(e));
        sp.release();
        assert!(sp.released(e) && !sp.in_progress());
        sp.set_workers(1);
        let e2 = sp.request();
        assert!(!sp.all_acknowledged() && !sp.released(e2) && sp.released(e));
        sp.acknowledge();
        assert!(sp.all_acknowledged());
        sp.release();
        assert_eq!((sp.epoch(), sp.workers()), (2, 1));
    }

    #[test]
    fn two_threads_meet_at_the_safepoint() {
        let sp = std::sync::Arc::new(Safepoint::new(1));
        let worker = {
            let sp = sp.clone();
            std::thread::spawn(move || {
                let mut seen = 0;
                while !sp.pending(seen) {
                    std::thread::yield_now();
                }
                seen += 1;
                sp.acknowledge();
                while !sp.released(seen) {
                    std::thread::yield_now();
                }
                seen
            })
        };
        let e = sp.request();
        while !sp.all_acknowledged() {
            std::thread::yield_now();
        }
        sp.release();
        assert_eq!(worker.join().unwrap(), e);
    }
}
