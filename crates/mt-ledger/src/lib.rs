//! Admission slabs and records, minimal failure representation, settlement walkers, fault
//! injection.
//!
//! Specification: §27.6 (admission ledger, minimal failure representation, settlement without
//! allocation), §27.6.10 (required exhaustion tests); ADR-003 (ledger shape), ADR-011 C.3 (the
//! records: `ChildRecord`, `EndpointRecord`, `MinimalFailure`, `Slab`, `Ledger` with
//! `reserve`/`accept_child`/`accept_endpoint`/`settle_child`/`abandon_endpoints_of`) and G (the
//! fault hook).
//!
//! Milestone M2 slice 0 (ADR-011 I) lands the vocabulary that the implementation streams share:
//! the fault hook of ADR-011 G — [`FaultGovernor`], [`check`], [`InjectedFailure`] and, under the
//! `fault-injection` cargo feature, `set_governor` — and [`WaitList`], the waiter list a record
//! embeds (ADR-011 B.1). The records themselves are WS-A's slice 1.
//!
//! # Invariants maintained
//!
//! - Without the `fault-injection` feature [`check`] is a constant `Ok(())` and no governor can
//!   be installed: a production image carries no injection state, and the corpus primitive
//!   `faultInject` answers `#notAvailable`.
//! - With the feature, one process-wide governor is consulted on every [`check`]; `set_governor
//!   (None)` disables injection again. Governors are `Send + Sync` because the worker performing
//!   the operation calls them. Installation is a test-time action, never on the hot path.
//! - [`WaitList::drain`] allocates nothing: settlement wakes waiters from a vector that keeps its
//!   capacity (§27.6.8); only `push` at park may grow it.

use std::fmt;
#[cfg(feature = "fault-injection")]
use std::sync::{Arc, Mutex, PoisonError};

use mt_core::Pid;
pub use mt_core::{AllocationClass, FaultOperation, InjectionPoint};

/// Decides whether a runtime allocation or admission step must fail (ADR-011 G).
///
/// The runtime asks before every allocation it makes on behalf of an obligation, naming the
/// §27.6.10 point, the class of the allocation and the operation it serves; `true` means the
/// step behaves exactly as if the allocator had failed, and the test checks the required result
/// of the table row. [`fired`](Self::fired) lets a test assert that the injection happened, so an
/// injection test can never pass vacuously (`faultInject` answers it).
pub trait FaultGovernor: Send + Sync {
    /// `true` when the allocation of `class` at `point` during `operation` must fail.
    fn should_fail(
        &self,
        point: InjectionPoint,
        class: AllocationClass,
        operation: FaultOperation,
    ) -> bool;

    /// Whether this governor has made a step fail.
    fn fired(&self) -> bool;
}

/// An allocator failure a governor injected.
///
/// The runtime converts it into the facility's resource failure through the minimal
/// representation of §27.6.4; the class tells the reason code apart (`ApplicationExhaustion`
/// versus `AdmissionExhaustion` or `EncodingExhaustion`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct InjectedFailure {
    /// Where the allocation was attempted.
    pub point: InjectionPoint,
    /// What kind of allocation failed.
    pub class: AllocationClass,
    /// The operation the allocation served (`Any` when the call site is not
    /// operation-specific).
    pub operation: FaultOperation,
}

impl fmt::Display for InjectedFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "injected allocation failure: {} allocation at #{}",
            self.class, self.point
        )?;
        if self.operation != FaultOperation::Any {
            write!(f, " during #{}", self.operation)?;
        }
        Ok(())
    }
}

impl std::error::Error for InjectedFailure {}

#[cfg(feature = "fault-injection")]
static GOVERNOR: Mutex<Option<Arc<dyn FaultGovernor>>> = Mutex::new(None);

/// Installs the process-wide governor that [`check`] consults, or removes it with `None`.
///
/// Available with the `fault-injection` cargo feature only (development images); the corpus
/// primitive `faultInject` installs a `CountingGovernor` for the dynamic extent of a block and
/// removes it on every exit.
#[cfg(feature = "fault-injection")]
pub fn set_governor(governor: Option<Arc<dyn FaultGovernor>>) {
    *GOVERNOR.lock().unwrap_or_else(PoisonError::into_inner) = governor;
}

/// The installed governor, if any (`fault-injection` feature only).
#[cfg(feature = "fault-injection")]
pub fn governor() -> Option<Arc<dyn FaultGovernor>> {
    GOVERNOR
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
}

/// Whether this build can inject faults (the `fault-injection` feature is enabled).
pub const fn is_available() -> bool {
    cfg!(feature = "fault-injection")
}

/// Asks before an allocation of `class` at `point` on behalf of `operation`; `Err` means the
/// step must behave as an allocator failure. A no-op without the `fault-injection` feature.
#[inline]
pub fn check(
    point: InjectionPoint,
    class: AllocationClass,
    operation: FaultOperation,
) -> Result<(), InjectedFailure> {
    #[cfg(feature = "fault-injection")]
    {
        if let Some(governor) = governor()
            && governor.should_fail(point, class, operation)
        {
            return Err(InjectedFailure {
                point,
                class,
                operation,
            });
        }
    }
    #[cfg(not(feature = "fault-injection"))]
    let _ = (point, class, operation);
    Ok(())
}

/// The processes waiting on a ledger record (ADR-011 B.1, B.3): pushed at park, drained at
/// settlement by the scheduler's `wake_all`. Draining allocates nothing (the vector keeps its
/// capacity) and wakers never remove entries: a stale pid is harmless because waking a process
/// that is not waiting is a no-op, and a process woken for another reason re-parks on whatever
/// it now waits for (B.2).
#[derive(Debug, Default)]
pub struct WaitList(Vec<Pid>);

impl WaitList {
    /// An empty list.
    pub const fn new() -> WaitList {
        WaitList(Vec::new())
    }

    /// Records `pid` as a waiter (at park; may grow the vector).
    pub fn push(&mut self, pid: Pid) {
        self.0.push(pid);
    }

    /// Removes and yields every waiter, keeping the capacity; allocates nothing.
    pub fn drain(&mut self) -> std::vec::Drain<'_, Pid> {
        self.0.drain(..)
    }

    /// Number of recorded waiters.
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// Whether nobody waits.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The recorded waiters, oldest first.
    pub fn as_slice(&self) -> &[Pid] {
        &self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wait_list_drains_without_reallocating() {
        let mut waiters = WaitList::new();
        assert!(waiters.is_empty());
        waiters.push(Pid(3));
        waiters.push(Pid(1));
        waiters.push(Pid(3));
        assert_eq!(waiters.len(), 3);
        assert_eq!(waiters.as_slice(), &[Pid(3), Pid(1), Pid(3)]);
        let capacity = waiters.0.capacity();
        let drained: Vec<Pid> = waiters.drain().collect();
        assert_eq!(drained, vec![Pid(3), Pid(1), Pid(3)]);
        assert!(waiters.is_empty());
        assert_eq!(waiters.0.capacity(), capacity, "drain keeps the capacity");
        for _ in 0..capacity {
            waiters.push(Pid(9));
        }
        assert_eq!(
            waiters.0.capacity(),
            capacity,
            "refilling allocates nothing"
        );
        assert_eq!(WaitList::default().len(), 0);
    }

    #[test]
    fn injected_failure_names_point_class_and_operation() {
        let failure = InjectedFailure {
            point: InjectionPoint::BeforeCompoundAcceptance,
            class: AllocationClass::Admission,
            operation: FaultOperation::Any,
        };
        assert_eq!(
            failure.to_string(),
            "injected allocation failure: admission allocation at #beforeCompoundAcceptance"
        );
        let specific = InjectedFailure {
            operation: FaultOperation::EscrowPublish,
            ..failure
        };
        assert_eq!(
            specific.to_string(),
            "injected allocation failure: admission allocation at #beforeCompoundAcceptance during #escrowPublish"
        );
    }

    #[cfg(not(feature = "fault-injection"))]
    #[test]
    fn without_the_feature_check_never_fails() {
        assert!(!is_available());
        for point in InjectionPoint::ALL {
            for class in AllocationClass::ALL {
                for operation in FaultOperation::ALL {
                    assert_eq!(check(point, class, operation), Ok(()));
                }
            }
        }
    }

    #[cfg(feature = "fault-injection")]
    mod with_feature {
        use super::*;
        use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

        struct FailEscrowOnce {
            seen: AtomicU64,
            fired: AtomicBool,
        }

        impl FaultGovernor for FailEscrowOnce {
            fn should_fail(
                &self,
                point: InjectionPoint,
                class: AllocationClass,
                operation: FaultOperation,
            ) -> bool {
                self.seen.fetch_add(1, Ordering::AcqRel);
                let fail = point == InjectionPoint::BeforeCompoundAcceptance
                    && class == AllocationClass::Admission
                    && operation == FaultOperation::EscrowPublish
                    && !self.fired.swap(true, Ordering::AcqRel);
                fail
            }

            fn fired(&self) -> bool {
                self.fired.load(Ordering::Acquire)
            }
        }

        #[test]
        fn the_installed_governor_decides_and_uninstalling_disables() {
            assert!(is_available());
            set_governor(None);
            assert_eq!(
                check(
                    InjectionPoint::BeforeCompoundAcceptance,
                    AllocationClass::Admission,
                    FaultOperation::EscrowPublish
                ),
                Ok(())
            );
            let fail_once = Arc::new(FailEscrowOnce {
                seen: AtomicU64::new(0),
                fired: AtomicBool::new(false),
            });
            set_governor(Some(fail_once.clone()));
            assert!(governor().is_some());
            assert_eq!(
                check(
                    InjectionPoint::BeforeCompoundAcceptance,
                    AllocationClass::Admission,
                    FaultOperation::ChildCreate
                ),
                Ok(()),
                "another operation is not targeted"
            );
            assert!(!fail_once.fired());
            assert_eq!(
                check(
                    InjectionPoint::BeforeCompoundAcceptance,
                    AllocationClass::Admission,
                    FaultOperation::EscrowPublish
                ),
                Err(InjectedFailure {
                    point: InjectionPoint::BeforeCompoundAcceptance,
                    class: AllocationClass::Admission,
                    operation: FaultOperation::EscrowPublish,
                })
            );
            assert!(fail_once.fired());
            assert_eq!(
                check(
                    InjectionPoint::BeforeCompoundAcceptance,
                    AllocationClass::Admission,
                    FaultOperation::EscrowPublish
                ),
                Ok(()),
                "exactly once"
            );
            assert_eq!(fail_once.seen.load(Ordering::Acquire), 3);
            set_governor(None);
            assert!(governor().is_none());
            assert_eq!(
                check(
                    InjectionPoint::BeforeCompoundAcceptance,
                    AllocationClass::Admission,
                    FaultOperation::EscrowPublish
                ),
                Ok(())
            );
        }
    }
}
