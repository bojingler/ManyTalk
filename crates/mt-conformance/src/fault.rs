//! Fault injection at the resource-exhaustion points of §27.6.10.
//!
//! Before every allocation it makes on behalf of an accepted obligation the runtime asks its
//! [`FaultInjection`] handle, which defers to a [`Governor`]: `should_fail(point, class)`.
//! `true` means the allocation must behave exactly as if the allocator had failed, and the test
//! then checks the required result of that table row (no partial acceptance, safe failure and
//! settlement, allocation-free lease return, ...). Tests must distinguish application allocation
//! failure from failure of admission bookkeeping (§27.6.10), which is why every decision carries
//! an [`AllocationClass`].
//!
//! The corpus-facing form is `RuntimeFaultInjection failAt: #beforeCompoundAcceptance
//! class: #admission nth: 1 during: [...]`; the symbol names are those of
//! [`InjectionPoint::symbol`] and [`AllocationClass::symbol`].

use std::fmt;
use std::str::FromStr;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

/// The injection points of §27.6.10, one per table row (matrix IDs `X-27.6.10-01` to `-07`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum InjectionPoint {
    /// Row 1, immediately before compound acceptance. Required: no child, lease, endpoint or
    /// partial authority change is established.
    BeforeCompoundAcceptance,
    /// Row 2, after child acceptance but before application execution. Required: the accepted
    /// child records a safe failure, settles, and returns its authority.
    AfterChildAcceptance,
    /// Row 3, during failure encoding or reconstruction. Required: correct rollback and
    /// settlement; minimal safe failure without rejected references.
    DuringFailureEncoding,
    /// Row 4, during transfer-result collection assembly. Required: no partial claim; all
    /// unclaimed escrowed units undergo required abandonment and managed discard.
    DuringTransferCollectionAssembly,
    /// Row 5, during nested lease return. Required: complete descendant-first return and
    /// consolidation without new bookkeeping allocation.
    DuringNestedLeaseReturn,
    /// Row 6, after an ordinary Level 0 effect is published. Required: preserve the irrevocable
    /// prefix; do not repeat or retract the effect.
    AfterLevel0EffectPublished,
    /// Row 7, during aggregate construction. Required: deliver a bounded, explicitly truncated
    /// aggregate preserving failure-over-cancellation arbitration.
    DuringAggregateConstruction,
}

impl InjectionPoint {
    /// Every injection point, in table order.
    pub const ALL: [InjectionPoint; 7] = [
        InjectionPoint::BeforeCompoundAcceptance,
        InjectionPoint::AfterChildAcceptance,
        InjectionPoint::DuringFailureEncoding,
        InjectionPoint::DuringTransferCollectionAssembly,
        InjectionPoint::DuringNestedLeaseReturn,
        InjectionPoint::AfterLevel0EffectPublished,
        InjectionPoint::DuringAggregateConstruction,
    ];

    /// The 1-based row of the §27.6.10 table.
    pub const fn row(self) -> u8 {
        match self {
            InjectionPoint::BeforeCompoundAcceptance => 1,
            InjectionPoint::AfterChildAcceptance => 2,
            InjectionPoint::DuringFailureEncoding => 3,
            InjectionPoint::DuringTransferCollectionAssembly => 4,
            InjectionPoint::DuringNestedLeaseReturn => 5,
            InjectionPoint::AfterLevel0EffectPublished => 6,
            InjectionPoint::DuringAggregateConstruction => 7,
        }
    }

    /// The conformance-matrix requirement ID of the row, e.g. `X-27.6.10-01`.
    pub const fn requirement_id(self) -> &'static str {
        match self {
            InjectionPoint::BeforeCompoundAcceptance => "X-27.6.10-01",
            InjectionPoint::AfterChildAcceptance => "X-27.6.10-02",
            InjectionPoint::DuringFailureEncoding => "X-27.6.10-03",
            InjectionPoint::DuringTransferCollectionAssembly => "X-27.6.10-04",
            InjectionPoint::DuringNestedLeaseReturn => "X-27.6.10-05",
            InjectionPoint::AfterLevel0EffectPublished => "X-27.6.10-06",
            InjectionPoint::DuringAggregateConstruction => "X-27.6.10-07",
        }
    }

    /// The Smalltalk symbol naming the point (`failAt: #beforeCompoundAcceptance`).
    pub const fn symbol(self) -> &'static str {
        match self {
            InjectionPoint::BeforeCompoundAcceptance => "beforeCompoundAcceptance",
            InjectionPoint::AfterChildAcceptance => "afterChildAcceptance",
            InjectionPoint::DuringFailureEncoding => "duringFailureEncoding",
            InjectionPoint::DuringTransferCollectionAssembly => "duringTransferCollectionAssembly",
            InjectionPoint::DuringNestedLeaseReturn => "duringNestedLeaseReturn",
            InjectionPoint::AfterLevel0EffectPublished => "afterLevel0EffectPublished",
            InjectionPoint::DuringAggregateConstruction => "duringAggregateConstruction",
        }
    }

    /// The "Required result" cell of the row, verbatim from the specification.
    pub const fn required_result(self) -> &'static str {
        match self {
            InjectionPoint::BeforeCompoundAcceptance => {
                "No child, lease, endpoint, or partial authority change is established"
            }
            InjectionPoint::AfterChildAcceptance => {
                "Accepted child records a safe failure, settles, and returns its authority"
            }
            InjectionPoint::DuringFailureEncoding => {
                "Correct rollback and settlement; minimal safe failure without rejected references"
            }
            InjectionPoint::DuringTransferCollectionAssembly => {
                "No partial claim; all unclaimed escrowed units undergo required abandonment and managed discard"
            }
            InjectionPoint::DuringNestedLeaseReturn => {
                "Complete descendant-first return and consolidation without new bookkeeping allocation"
            }
            InjectionPoint::AfterLevel0EffectPublished => {
                "Preserve the irrevocable prefix; do not repeat or retract the effect"
            }
            InjectionPoint::DuringAggregateConstruction => {
                "Deliver a bounded, explicitly truncated aggregate preserving failure-over-cancellation arbitration"
            }
        }
    }
}

impl fmt::Display for InjectionPoint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.symbol())
    }
}

/// A symbol that names no [`InjectionPoint`] or [`AllocationClass`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnknownSymbol {
    /// What was being parsed: `"injection point"` or `"allocation class"`.
    pub kind: &'static str,
    /// The rejected input.
    pub symbol: String,
}

impl fmt::Display for UnknownSymbol {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "unknown {} #{}", self.kind, self.symbol)
    }
}

impl std::error::Error for UnknownSymbol {}

impl FromStr for InjectionPoint {
    type Err = UnknownSymbol;

    /// Parses a [`symbol`](Self::symbol), with or without a leading `#`.
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let name = s.strip_prefix('#').unwrap_or(s);
        InjectionPoint::ALL
            .into_iter()
            .find(|p| p.symbol() == name)
            .ok_or_else(|| UnknownSymbol {
                kind: "injection point",
                symbol: name.to_owned(),
            })
    }
}

/// The class of a runtime allocation (§27.6.1, ADR-003).
///
/// Declared here for the M1 slice so that the governor API has a type to speak about; it moves
/// to `mt-core` once WS-A lands the ledger's allocation plumbing, and this definition becomes a
/// re-export. Do not add logic to it here.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum AllocationClass {
    /// Ordinary application execution resources (objects the program allocates).
    Application,
    /// Resources required to admit an operation: ledger records secured before acceptance.
    Admission,
    /// Resources for mandatory settlement and disposition. Settlement must never allocate
    /// (§27.6.8); an allocation of this class is a runtime bug that debug builds assert on.
    Settlement,
    /// Optional detailed reporting: failure encoding, reconstruction, aggregate detail.
    Reporting,
}

impl AllocationClass {
    /// Every class, in the order of §27.6.1.
    pub const ALL: [AllocationClass; 4] = [
        AllocationClass::Application,
        AllocationClass::Admission,
        AllocationClass::Settlement,
        AllocationClass::Reporting,
    ];

    /// The Smalltalk symbol naming the class (`class: #admission`).
    pub const fn symbol(self) -> &'static str {
        match self {
            AllocationClass::Application => "application",
            AllocationClass::Admission => "admission",
            AllocationClass::Settlement => "settlement",
            AllocationClass::Reporting => "reporting",
        }
    }
}

impl fmt::Display for AllocationClass {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.symbol())
    }
}

impl FromStr for AllocationClass {
    type Err = UnknownSymbol;

    /// Parses a [`symbol`](Self::symbol), with or without a leading `#`.
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let name = s.strip_prefix('#').unwrap_or(s);
        AllocationClass::ALL
            .into_iter()
            .find(|c| c.symbol() == name)
            .ok_or_else(|| UnknownSymbol {
                kind: "allocation class",
                symbol: name.to_owned(),
            })
    }
}

/// Decides whether an allocation must fail.
///
/// The runtime calls `should_fail` on the worker performing the allocation, so implementations
/// are shared between threads (`Send + Sync`) and keep any state behind interior mutability.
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

/// Fails the `nth` allocation (1-based) of one class at one point, exactly once.
///
/// Allocations of other classes or at other points are never counted. [`seen`](Self::seen) and
/// [`fired`](Self::fired) let a test assert that the injection point was actually reached, so a
/// test cannot pass vacuously because the scenario never allocated.
#[derive(Debug)]
pub struct CountingGovernor {
    point: InjectionPoint,
    class: AllocationClass,
    nth: u64,
    seen: AtomicU64,
    fired: AtomicBool,
}

impl CountingGovernor {
    /// A governor failing the `nth` allocation of `class` at `point`.
    ///
    /// # Panics
    ///
    /// When `nth == 0`: the count is 1-based and a zeroth allocation would never fire.
    pub fn new(point: InjectionPoint, class: AllocationClass, nth: u64) -> Self {
        assert!(
            nth >= 1,
            "CountingGovernor: nth is 1-based, 0 would never fire"
        );
        CountingGovernor {
            point,
            class,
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
}

impl Governor for CountingGovernor {
    fn should_fail(&self, point: InjectionPoint, class: AllocationClass) -> bool {
        if point != self.point || class != self.class {
            return false;
        }
        let n = self.seen.fetch_add(1, Ordering::AcqRel) + 1;
        if n == self.nth {
            self.fired.store(true, Ordering::Release);
            true
        } else {
            false
        }
    }
}

/// An allocator failure a governor injected.
///
/// The runtime converts it into the facility's resource failure through the minimal
/// representation of §27.6.4; the class tells the reason code apart (application resource
/// exhaustion versus admission or reporting exhaustion).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct InjectedFailure {
    /// Where the allocation was attempted.
    pub point: InjectionPoint,
    /// What kind of allocation failed.
    pub class: AllocationClass,
}

impl fmt::Display for InjectedFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "injected allocation failure: {} allocation at #{}",
            self.class, self.point
        )
    }
}

impl std::error::Error for InjectedFailure {}

/// The runtime's handle on fault injection: disabled in production, a governor under test.
///
/// Cloning shares the governor, so one handle per worker is cheap.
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
            Some(governor) if governor.should_fail(point, class) => {
                Err(InjectedFailure { point, class })
            }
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
    use std::collections::HashSet;
    use std::thread;

    #[test]
    fn the_seven_rows_are_distinct_and_numbered_in_table_order() {
        let rows: Vec<u8> = InjectionPoint::ALL.iter().map(|p| p.row()).collect();
        assert_eq!(rows, vec![1, 2, 3, 4, 5, 6, 7]);
        let ids: HashSet<&str> = InjectionPoint::ALL
            .iter()
            .map(|p| p.requirement_id())
            .collect();
        assert_eq!(ids.len(), 7);
        for point in InjectionPoint::ALL {
            assert_eq!(
                point.requirement_id(),
                format!("X-27.6.10-{:02}", point.row())
            );
            assert!(!point.required_result().is_empty());
        }
    }

    #[test]
    fn injection_point_symbols_round_trip() {
        for point in InjectionPoint::ALL {
            assert_eq!(point.symbol().parse::<InjectionPoint>(), Ok(point));
            assert_eq!(format!("#{point}").parse::<InjectionPoint>(), Ok(point));
        }
        assert_eq!(
            "#duringCoffeeBreak".parse::<InjectionPoint>(),
            Err(UnknownSymbol {
                kind: "injection point",
                symbol: "duringCoffeeBreak".to_owned()
            })
        );
        assert_eq!(
            "#duringCoffeeBreak"
                .parse::<InjectionPoint>()
                .unwrap_err()
                .to_string(),
            "unknown injection point #duringCoffeeBreak"
        );
    }

    #[test]
    fn allocation_class_symbols_round_trip() {
        for class in AllocationClass::ALL {
            assert_eq!(class.symbol().parse::<AllocationClass>(), Ok(class));
            assert_eq!(format!("#{class}").parse::<AllocationClass>(), Ok(class));
        }
        assert!("#bookkeeping".parse::<AllocationClass>().is_err());
        assert_eq!(AllocationClass::Admission.to_string(), "admission");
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
                governor.should_fail(
                    InjectionPoint::BeforeCompoundAcceptance,
                    AllocationClass::Admission,
                )
            })
            .collect();
        assert_eq!(decisions, vec![false, false, true, false, false]);
        assert_eq!(governor.seen(), 5);
        assert!(governor.fired());
        assert_eq!(
            (governor.point(), governor.class(), governor.nth()),
            (
                InjectionPoint::BeforeCompoundAcceptance,
                AllocationClass::Admission,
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
        assert!(!governor.should_fail(
            InjectionPoint::DuringNestedLeaseReturn,
            AllocationClass::Application
        ));
        assert!(!governor.should_fail(
            InjectionPoint::AfterChildAcceptance,
            AllocationClass::Admission
        ));
        assert_eq!(governor.seen(), 0);
        assert!(!governor.fired());
        assert!(governor.should_fail(
            InjectionPoint::DuringNestedLeaseReturn,
            AllocationClass::Admission
        ));
        assert!(governor.fired());
    }

    #[test]
    fn counting_governor_reset_arms_it_again() {
        let governor = CountingGovernor::new(
            InjectionPoint::AfterChildAcceptance,
            AllocationClass::Application,
            1,
        );
        assert!(governor.should_fail(
            InjectionPoint::AfterChildAcceptance,
            AllocationClass::Application
        ));
        assert!(!governor.should_fail(
            InjectionPoint::AfterChildAcceptance,
            AllocationClass::Application
        ));
        governor.reset();
        assert_eq!((governor.seen(), governor.fired()), (0, false));
        assert!(governor.should_fail(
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
                            governor.should_fail(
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
}
