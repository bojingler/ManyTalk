//! The quiescence handshake the authority tables consume (ADR-002 "Suspension through retained
//! aliases"): grant acceptance, registration, sealing and transfer run after every worker
//! executing an affected principal has flushed its authority caches at a safepoint.

use crate::tables::Domain;

/// Implemented by the scheduler (`mt_sched::Scheduler`, ADR-011 A.1); `mt-authority` only
/// calls it. The method takes `&self` because the scheduler is shared state behind interior
/// mutability (one `Arc` shared by every worker). Under the parallel executor the world stop
/// itself is `mt_heap::Heap::quiesce`, which needs the calling worker's heap handle and roots:
/// `mt_interp::Interpreter::quiesce` runs it — every running process's caches are flushed at
/// its worker's safepoint — and then calls this method for the processes nobody was running
/// (ADR-011 A.2 implementation notes).
pub trait Quiescer {
    /// Returns once every process executing one of the affected domains has flushed its
    /// authority caches (with the world stop of the parallel executor done by the caller).
    fn quiesce(&self, affected: &[Domain]);
}

/// The M1 quiescer: one worker, which is the caller and therefore already at a safepoint.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SingleWorker;

impl Quiescer for SingleWorker {
    fn quiesce(&self, _affected: &[Domain]) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn single_worker_quiesces_immediately() {
        let q = SingleWorker;
        q.quiesce(&[Domain::Process(1), Domain::Shared]);
        assert_eq!(q, SingleWorker);
    }
}
