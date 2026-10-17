//! Fault injection at the resource-exhaustion points of §27.6.10.
//!
//! The vocabulary is `mt-core`'s — [`InjectionPoint`] (the seven table rows),
//! [`AllocationClass`] and the operation discriminator [`FaultOperation`] — and the runtime-side
//! hook is `mt-ledger`'s ([`FaultGovernor`], `mt_ledger::check`, [`InjectedFailure`]; ADR-011 G).
//! Both are re-exported here. This module holds the test side: the allocator-level [`Governor`]
//! decision and the [`FaultInjection`] handle the heap's allocation path consults before every
//! allocation it makes on behalf of an accepted obligation, and the [`CountingGovernor`] ("fail
//! the n-th allocation of class C at point P during operation O"), which implements both traits
//! so one governor can be installed runtime-wide with `mt_ledger::set_governor` under the
//! `fault-injection` feature and asked whether it [`fired`](CountingGovernor::fired).
//!
//! `true` from a governor means the allocation must behave exactly as if the allocator had
//! failed, and the test then checks the required result of that table row (no partial
//! acceptance, safe failure and settlement, allocation-free lease return, ...). Tests must
//! distinguish application allocation failure from failure of admission bookkeeping (§27.6.10),
//! which is why every decision carries an [`AllocationClass`]; the operation lets F-34.3-027
//! target a publication's compound acceptance rather than the creation's (harness requirement 9).
//!
//! The corpus-facing form is `RuntimeFaultInjection failAt: #beforeCompoundAcceptance
//! class: #admission operation: #escrowPublish nth: 1 during: [...]` (and the form without
//! `operation:`, meaning any); the symbol names are those of [`InjectionPoint::symbol`],
//! [`AllocationClass::symbol`] and [`FaultOperation::symbol`].

use std::fmt;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

pub use mt_core::{AllocationClass, FaultOperation, InjectionPoint, UnknownSymbol};
pub use mt_ledger::{FaultGovernor, InjectedFailure};

/// Decides whether an allocation must fail, at the allocator level where no operation is known.
///
/// The runtime calls `should_fail` on the worker performing the allocation, so implementations
/// are shared between threads (`Send + Sync`) and keep any state behind interior mutability.
/// The operation-aware form is [`FaultGovernor`]; the governors of this module implement both.
pub trait Governor: Send + Sync {
    /// `true` when the allocation of `class` at `point` must behave as an allocator failure.
    fn should_fail(&self, point: InjectionPoint, class: AllocationClass) -> bool;
}

/// The production governor: never fails anything.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NeverFail;

impl Governor for NeverFail {
    fn should_fail(&self, _point: InjectionPoint, _class: AllocationClass) -> bool {
        false
    }
}

impl FaultGovernor for NeverFail {
    fn should_fail(
        &self,
        _point: InjectionPoint,
        _class: AllocationClass,
        _operation: FaultOperation,
    ) -> bool {
        false
    }

    fn fired(&self) -> bool {
        false
    }
}

/// Fails the `nth` allocation (1-based) of one class at one point, during one operation (or
/// any), exactly once.
///
/// Allocations of other classes, at other points or during other operations are never counted.
/// [`seen`](Self::seen) and [`fired`](Self::fired) let a test assert that the injection point
/// was actually reached, so a test cannot pass vacuously because the scenario never allocated.
#[derive(Debug)]
pub struct CountingGovernor {
    point: InjectionPoint,
    class: AllocationClass,
    operation: FaultOperation,
    nth: u64,
    seen: AtomicU64,
    fired: AtomicBool,
}

impl CountingGovernor {
    /// A governor failing the `nth` allocation of `class` at `point`, whatever the operation
    /// ([`FaultOperation::Any`]).
    ///
    /// # Panics
    ///
    /// When `nth == 0`: the count is 1-based and a zeroth allocation would never fire.
    pub fn new(point: InjectionPoint, class: AllocationClass, nth: u64) -> Self {
        Self::for_operation(point, class, FaultOperation::Any, nth)
    }

    /// A governor failing the `nth` allocation of `class` at `point` during `operation`
    /// (`Any` matches every operation; a specific operation is matched only by call sites
    /// naming it).
    ///
    /// # Panics
    ///
    /// When `nth == 0`.
    pub fn for_operation(
        point: InjectionPoint,
        class: AllocationClass,
        operation: FaultOperation,
        nth: u64,
    ) -> Self {
        assert!(
            nth >= 1,
            "CountingGovernor: nth is 1-based, 0 would never fire"
        );
        CountingGovernor {
            point,
            class,
            operation,
            nth,
            seen: AtomicU64::new(0),
            fired: AtomicBool::new(false),
        }
    }

    /// The point this governor watches.
    pub const fn point(&self) -> InjectionPoint {
        self.point
    }

    /// The allocation class this governor watches.
    pub const fn class(&self) -> AllocationClass {
        self.class
    }

    /// The operation filter (`Any` for every operation).
    pub const fn operation(&self) -> FaultOperation {
        self.operation
    }

    /// Which matching allocation fails (1-based).
    pub const fn nth(&self) -> u64 {
        self.nth
    }

    /// Matching allocations observed so far, including the one that failed.
    pub fn seen(&self) -> u64 {
        self.seen.load(Ordering::Acquire)
    }

    /// Whether the injection has happened.
    pub fn fired(&self) -> bool {
        self.fired.load(Ordering::Acquire)
    }

    /// Forgets every observation so the governor fires again on the next `nth` match.
    pub fn reset(&self) {
        self.seen.store(0, Ordering::Release);
        self.fired.store(false, Ordering::Release);
    }

    fn count_match(&self) -> bool {
        let n = self.seen.fetch_add(1, Ordering::AcqRel) + 1;
        if n == self.nth {
            self.fired.store(true, Ordering::Release);
            true
        } else {
            false
        }
    }
}

impl Governor for CountingGovernor {
    /// The allocator-level form: the call site names no operation, so only a governor whose
    /// filter is `Any` can match.
    fn should_fail(&self, point: InjectionPoint, class: AllocationClass) -> bool {
        FaultGovernor::should_fail(self, point, class, FaultOperation::Any)
    }
}

impl FaultGovernor for CountingGovernor {
    fn should_fail(
        &self,
        point: InjectionPoint,
        class: AllocationClass,
        operation: FaultOperation,
    ) -> bool {
        if point != self.point || class != self.class || !self.operation.matches(operation) {
            return false;
        }
        self.count_match()
    }

    fn fired(&self) -> bool {
        CountingGovernor::fired(self)
    }
}

/// The runtime's allocator-level handle on fault injection: disabled in production, a governor
/// under test.
///
/// Cloning shares the governor, so one handle per worker is cheap. Operation-specific checks go
/// through `mt_ledger::check` (ADR-011 G); this handle reports [`FaultOperation::Any`].
#[derive(Clone, Default)]
pub struct FaultInjection {
    governor: Option<Arc<dyn Governor>>,
}

impl FaultInjection {
    /// No governor: every [`check`](Self::check) succeeds.
    pub const fn disabled() -> Self {
        FaultInjection { governor: None }
    }

    /// Consult `governor` on every check.
    pub fn with_governor(governor: Arc<dyn Governor>) -> Self {
        FaultInjection {
            governor: Some(governor),
        }
    }

    /// Whether a governor is installed.
    pub fn is_enabled(&self) -> bool {
        self.governor.is_some()
    }

    /// Ask before an allocation of `class` at `point`; `Err` means the allocation must fail.
    pub fn check(
        &self,
        point: InjectionPoint,
        class: AllocationClass,
    ) -> Result<(), InjectedFailure> {
        match &self.governor {
            Some(governor) if governor.should_fail(point, class) => Err(InjectedFailure {
                point,
                class,
                operation: FaultOperation::Any,
            }),
            _ => Ok(()),
        }
    }
}

impl fmt::Debug for FaultInjection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FaultInjection")
            .field("enabled", &self.is_enabled())
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::thread;

    #[test]
    fn the_vocabulary_is_mt_core_s() {
        // The re-exports are the single definitions: a conformance governor and the ledger hook
        // speak about the same types.
        let point: mt_core::InjectionPoint = InjectionPoint::BeforeCompoundAcceptance;
        let class: mt_core::AllocationClass = AllocationClass::Admission;
        let operation: mt_core::FaultOperation = FaultOperation::EscrowPublish;
        assert_eq!(point.requirement_id(), "X-27.6.10-01");
        assert_eq!(class.symbol(), "admission");
        assert_eq!(operation.symbol(), "escrowPublish");
        assert_eq!(
            "#afterChildAcceptance".parse::<InjectionPoint>(),
            Ok(InjectionPoint::AfterChildAcceptance)
        );
        assert_eq!(
            "#nowhere"
                .parse::<InjectionPoint>()
                .unwrap_err()
                .to_string(),
            "unknown injection point #nowhere"
        );
    }

    #[test]
    fn counting_governor_fires_exactly_on_the_nth_match() {
        let governor = CountingGovernor::new(
            InjectionPoint::BeforeCompoundAcceptance,
            AllocationClass::Admission,
            3,
        );
        let decisions: Vec<bool> = (0..5)
            .map(|_| {
                Governor::should_fail(
                    &governor,
                    InjectionPoint::BeforeCompoundAcceptance,
                    AllocationClass::Admission,
                )
            })
            .collect();
        assert_eq!(decisions, vec![false, false, true, false, false]);
        assert_eq!(governor.seen(), 5);
        assert!(governor.fired());
        assert_eq!(
            (
                governor.point(),
                governor.class(),
                governor.operation(),
                governor.nth()
            ),
            (
                InjectionPoint::BeforeCompoundAcceptance,
                AllocationClass::Admission,
                FaultOperation::Any,
                3
            )
        );
    }

    #[test]
    fn counting_governor_ignores_other_points_and_classes() {
        let governor = CountingGovernor::new(
            InjectionPoint::DuringNestedLeaseReturn,
            AllocationClass::Admission,
            1,
        );
        assert!(!Governor::should_fail(
            &governor,
            InjectionPoint::DuringNestedLeaseReturn,
            AllocationClass::Application
        ));
        assert!(!Governor::should_fail(
            &governor,
            InjectionPoint::AfterChildAcceptance,
            AllocationClass::Admission
        ));
        assert_eq!(governor.seen(), 0);
        assert!(!governor.fired());
        assert!(Governor::should_fail(
            &governor,
            InjectionPoint::DuringNestedLeaseReturn,
            AllocationClass::Admission
        ));
        assert!(governor.fired());
    }

    #[test]
    fn counting_governor_filters_by_operation() {
        // F-34.3-027: target the publication's compound acceptance, not the creation's.
        let governor = CountingGovernor::for_operation(
            InjectionPoint::BeforeCompoundAcceptance,
            AllocationClass::Admission,
            FaultOperation::EscrowPublish,
            1,
        );
        assert_eq!(governor.operation(), FaultOperation::EscrowPublish);
        assert!(!FaultGovernor::should_fail(
            &governor,
            InjectionPoint::BeforeCompoundAcceptance,
            AllocationClass::Admission,
            FaultOperation::ChildCreate
        ));
        assert!(
            !Governor::should_fail(
                &governor,
                InjectionPoint::BeforeCompoundAcceptance,
                AllocationClass::Admission
            ),
            "an allocator-level check names no operation and cannot match a specific filter"
        );
        assert_eq!(
            governor.seen(),
            0,
            "non-matching operations are not counted"
        );
        assert!(FaultGovernor::should_fail(
            &governor,
            InjectionPoint::BeforeCompoundAcceptance,
            AllocationClass::Admission,
            FaultOperation::EscrowPublish
        ));
        assert!(FaultGovernor::fired(&governor));
        assert!(!FaultGovernor::should_fail(
            &governor,
            InjectionPoint::BeforeCompoundAcceptance,
            AllocationClass::Admission,
            FaultOperation::EscrowPublish
        ));
        assert_eq!(governor.seen(), 2);

        // `Any` matches every operation, including an unspecific call site.
        let any = CountingGovernor::new(
            InjectionPoint::AfterChildAcceptance,
            AllocationClass::Application,
            2,
        );
        assert!(!FaultGovernor::should_fail(
            &any,
            InjectionPoint::AfterChildAcceptance,
            AllocationClass::Application,
            FaultOperation::ChildCreate
        ));
        assert!(Governor::should_fail(
            &any,
            InjectionPoint::AfterChildAcceptance,
            AllocationClass::Application
        ));
        assert_eq!(any.seen(), 2);
    }

    #[test]
    fn governors_are_fault_governor_trait_objects() {
        let counting: Arc<dyn FaultGovernor> = Arc::new(CountingGovernor::for_operation(
            InjectionPoint::DuringFailureEncoding,
            AllocationClass::Reporting,
            FaultOperation::FailureEncode,
            1,
        ));
        assert!(!counting.fired());
        assert!(counting.should_fail(
            InjectionPoint::DuringFailureEncoding,
            AllocationClass::Reporting,
            FaultOperation::FailureEncode
        ));
        assert!(counting.fired());
        let never: Arc<dyn FaultGovernor> = Arc::new(NeverFail);
        for operation in FaultOperation::ALL {
            assert!(!never.should_fail(
                InjectionPoint::BeforeCompoundAcceptance,
                AllocationClass::Admission,
                operation
            ));
        }
        assert!(!never.fired());
    }

    #[test]
    fn counting_governor_reset_arms_it_again() {
        let governor = CountingGovernor::new(
            InjectionPoint::AfterChildAcceptance,
            AllocationClass::Application,
            1,
        );
        assert!(Governor::should_fail(
            &governor,
            InjectionPoint::AfterChildAcceptance,
            AllocationClass::Application
        ));
        assert!(!Governor::should_fail(
            &governor,
            InjectionPoint::AfterChildAcceptance,
            AllocationClass::Application
        ));
        governor.reset();
        assert_eq!((governor.seen(), governor.fired()), (0, false));
        assert!(Governor::should_fail(
            &governor,
            InjectionPoint::AfterChildAcceptance,
            AllocationClass::Application
        ));
    }

    #[test]
    #[should_panic(expected = "nth is 1-based")]
    fn counting_governor_rejects_zero() {
        let _ = CountingGovernor::new(
            InjectionPoint::AfterChildAcceptance,
            AllocationClass::Application,
            0,
        );
    }

    #[test]
    fn counting_governor_counts_across_threads() {
        let governor = Arc::new(CountingGovernor::new(
            InjectionPoint::DuringAggregateConstruction,
            AllocationClass::Reporting,
            50,
        ));
        let handles: Vec<_> = (0..4)
            .map(|_| {
                let governor = Arc::clone(&governor);
                thread::spawn(move || {
                    (0..25)
                        .filter(|_| {
                            Governor::should_fail(
                                &*governor,
                                InjectionPoint::DuringAggregateConstruction,
                                AllocationClass::Reporting,
                            )
                        })
                        .count()
                })
            })
            .collect();
        let fired: usize = handles.into_iter().map(|h| h.join().unwrap()).sum();
        assert_eq!(fired, 1);
        assert_eq!(governor.seen(), 100);
        assert!(governor.fired());
    }

    #[test]
    fn disabled_injection_never_fails() {
        let injection = FaultInjection::disabled();
        assert!(!injection.is_enabled());
        for point in InjectionPoint::ALL {
            for class in AllocationClass::ALL {
                assert_eq!(injection.check(point, class), Ok(()));
            }
        }
        assert!(!FaultInjection::default().is_enabled());
        assert_eq!(
            format!("{injection:?}"),
            "FaultInjection { enabled: false }"
        );
    }

    #[test]
    fn injection_reports_point_and_class_once() {
        let governor = Arc::new(CountingGovernor::new(
            InjectionPoint::DuringTransferCollectionAssembly,
            AllocationClass::Application,
            2,
        ));
        let injection = FaultInjection::with_governor(governor.clone());
        let worker_copy = injection.clone();
        assert!(injection.is_enabled());
        assert_eq!(
            injection.check(
                InjectionPoint::DuringTransferCollectionAssembly,
                AllocationClass::Application
            ),
            Ok(())
        );
        let failure = worker_copy
            .check(
                InjectionPoint::DuringTransferCollectionAssembly,
                AllocationClass::Application,
            )
            .unwrap_err();
        assert_eq!(
            failure,
            InjectedFailure {
                point: InjectionPoint::DuringTransferCollectionAssembly,
                class: AllocationClass::Application,
                operation: FaultOperation::Any,
            }
        );
        assert_eq!(
            failure.to_string(),
            "injected allocation failure: application allocation at #duringTransferCollectionAssembly"
        );
        assert_eq!(
            injection.check(
                InjectionPoint::DuringTransferCollectionAssembly,
                AllocationClass::Application
            ),
            Ok(())
        );
        assert_eq!(governor.seen(), 3);
    }

    #[test]
    fn never_fail_is_a_governor() {
        let injection = FaultInjection::with_governor(Arc::new(NeverFail));
        assert!(injection.is_enabled());
        assert_eq!(
            injection.check(
                InjectionPoint::BeforeCompoundAcceptance,
                AllocationClass::Admission
            ),
            Ok(())
        );
    }

    #[cfg(feature = "fault-injection")]
    #[test]
    fn a_counting_governor_can_be_installed_runtime_wide() {
        let governor = Arc::new(CountingGovernor::for_operation(
            InjectionPoint::BeforeCompoundAcceptance,
            AllocationClass::Admission,
            FaultOperation::EscrowPublish,
            1,
        ));
        mt_ledger::set_governor(Some(governor.clone()));
        assert_eq!(
            mt_ledger::check(
                InjectionPoint::BeforeCompoundAcceptance,
                AllocationClass::Admission,
                FaultOperation::ChildCreate
            ),
            Ok(())
        );
        assert_eq!(
            mt_ledger::check(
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
        assert!(governor.fired());
        mt_ledger::set_governor(None);
    }
}
