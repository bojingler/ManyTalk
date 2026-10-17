//! The quiescence handshake the authority tables consume (ADR-002 "Suspension through retained
//! aliases"): grant acceptance, registration, sealing and transfer run after every worker
//! executing an affected principal has flushed its authority caches at a safepoint.

use crate::tables::Domain;

/// Implemented by the scheduler (`mt-sched`, M2). `mt-authority` only calls it.
pub trait Quiescer {
    /// Runs the safepoint handshake with every worker executing one of the affected domains
    /// and returns once all of them have flushed their authority caches.
    fn quiesce(&mut self, affected: &[Domain]);
}

/// The M1 quiescer: one worker, which is the caller and therefore already at a safepoint.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SingleWorker;

impl Quiescer for SingleWorker {
    fn quiesce(&mut self, _affected: &[Domain]) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn single_worker_quiesces_immediately() {
        let mut q = SingleWorker;
        q.quiesce(&[Domain::Process(1), Domain::Shared]);
        assert_eq!(q, SingleWorker);
    }
}
