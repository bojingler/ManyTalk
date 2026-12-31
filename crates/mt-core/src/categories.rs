//! Error categories (§4.11.4), allocation classes (§27.6, ADR-003) and the fault-injection
//! vocabulary (§27.6.10, ADR-011 G) as plain data.

use std::fmt;
use std::str::FromStr;

/// The programmatically distinguishable failure categories of the minimum ownership protocol
/// (§4.11.4). Exact exception class names are a corpus choice; this enum is what the runtime
/// reports.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ErrorCategory {
    /// Missing or revoked authority.
    OwnershipError,
    /// Unsupported, malformed, stale or overlapping registration.
    InvalidFootprint,
    /// Incompatible live grant.
    BorrowConflict,
    /// Attempted structural change to a sealed unit.
    RegionSealed,
    /// Inadmissible crossing or stored reference.
    BoundaryViolation,
    /// Operation invalid for the endpoint's state.
    TransferStateError,
    /// A second claim.
    AlreadyClaimed,
    /// Operation unavailable in the current transaction.
    TransactionEffectError,
    /// Resource failure under the implementation's declared resource protocol.
    ResourceFailure,
}

impl ErrorCategory {
    /// Every category, in specification order.
    pub const ALL: [ErrorCategory; 9] = [
        ErrorCategory::OwnershipError,
        ErrorCategory::InvalidFootprint,
        ErrorCategory::BorrowConflict,
        ErrorCategory::RegionSealed,
        ErrorCategory::BoundaryViolation,
        ErrorCategory::TransferStateError,
        ErrorCategory::AlreadyClaimed,
        ErrorCategory::TransactionEffectError,
        ErrorCategory::ResourceFailure,
    ];

    /// The specification's name of the category.
    pub const fn name(self) -> &'static str {
        match self {
            ErrorCategory::OwnershipError => "OwnershipError",
            ErrorCategory::InvalidFootprint => "InvalidFootprint",
            ErrorCategory::BorrowConflict => "BorrowConflict",
            ErrorCategory::RegionSealed => "RegionSealed",
            ErrorCategory::BoundaryViolation => "BoundaryViolation",
            ErrorCategory::TransferStateError => "TransferStateError",
            ErrorCategory::AlreadyClaimed => "AlreadyClaimed",
            ErrorCategory::TransactionEffectError => "TransactionEffectError",
            ErrorCategory::ResourceFailure => "ResourceFailure",
        }
    }
}

impl fmt::Display for ErrorCategory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// A symbol that names no [`InjectionPoint`], [`AllocationClass`] or [`FaultOperation`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnknownSymbol {
    /// What was being parsed: `"injection point"`, `"allocation class"` or `"fault operation"`.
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

/// The class of resource an allocation serves (§27.6.1, ADR-003). Every runtime allocation
/// carries one so that accounting and fault injection can tell them apart: tests must
/// distinguish application allocation failure from failure of admission bookkeeping (§27.6.10).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub enum AllocationClass {
    /// Ordinary application execution (objects the program allocates).
    Application = 0,
    /// Resources required to admit an operation (ledger records, reservations secured before
    /// acceptance).
    Admission = 1,
    /// Resources required for mandatory settlement and disposition. Settlement must never
    /// allocate (§27.6.8); an allocation of this class is a runtime bug that debug builds assert
    /// on.
    Settlement = 2,
    /// Optional detailed reporting: failure encoding, reconstruction, aggregate detail.
    Reporting = 3,
}

impl AllocationClass {
    /// Every class, in numeric order.
    pub const ALL: [AllocationClass; 4] = [
        AllocationClass::Application,
        AllocationClass::Admission,
        AllocationClass::Settlement,
        AllocationClass::Reporting,
    ];

    /// The numeric value, usable as an array index.
    pub const fn index(self) -> usize {
        self as usize
    }

    /// The Smalltalk symbol naming the class (`RuntimeFaultInjection failAt:class:nth:during:`
    /// takes `class: #admission`).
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

/// The injection points of §27.6.10, one per table row (matrix IDs `X-27.6.10-01` to `-07`).
///
/// Before every allocation it makes on behalf of an accepted obligation the runtime asks the
/// fault hook (`mt_ledger::check`, ADR-011 G) with the point, the [`AllocationClass`] and the
/// [`FaultOperation`]; a positive answer means the allocation must behave exactly as if the
/// allocator had failed, and the test then checks the required result of that table row.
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

/// The runtime operation on whose behalf an allocation or admission step is attempted
/// (ADR-011 G): the operation discriminator of the fault hook, which lets a test target the
/// compound acceptance of a publication rather than that of the creation before it
/// (F-34.3-027; harness requirement 9 of `docs/maintain/conformance.md`). M4.0 adds the operations of
/// structured execution (ADR-018 A.3), whose call sites are D.4's: scopes, collections and
/// reductions, sequential-lending grants, lease returns, temporary footprints and aggregates.
/// M5.0 adds the three of transactions (ADR-019 A.3): the reporting reservation at an attempt's
/// entry, the reconstruction after a rollback — the encoder at the abort boundary keeps
/// [`FailureEncode`](Self::FailureEncode) — and a shared region's creation (§27.6.10 rows 1 and
/// 3; X-27.6.10-03, F-34.3-184). Slice M5.0 declares them; the streams call them (WS-T1.1,
/// WS-X1.1, WS-A9.4).
///
/// `Any` plays two roles: as a governor's filter it matches every operation; as the operation
/// a call site passes it means "not operation-specific" and is matched only by an `Any` filter
/// (see [`matches`](Self::matches)).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum FaultOperation {
    /// Independent creation (`childCreate`): reservation, handle allocation, materialisation.
    ChildCreate,
    /// Endpoint creation (`transferReceiverCreate`).
    EndpointCreate,
    /// Escrow publication of a transfer result inside settlement (ADR-011 C.3).
    EscrowPublish,
    /// Claim acceptance (`transferClaim`).
    Claim,
    /// Abandonment (`transferAbandon`).
    Abandon,
    /// Region creation (`regionCreate`).
    RegionCreate,
    /// Shared-storage creation (`sharedStorageCreate`).
    SharedStorageCreate,
    /// Safe-callable construction (`safeCallableCreate`).
    SafeCallableCreate,
    /// Failure encoding by the trusted encoder (ADR-011 F.2).
    FailureEncode,
    /// Actor spawning (`actorSpawn`, ADR-017 E.1): the actor record, the init message.
    ActorSpawn,
    /// Message acceptance (`actorSend`, ADR-017 B.2 step 4): the message's record and objects.
    ActorSend,
    /// Turn start (ADR-017 C.1): the materialisation of the turn's process after acceptance.
    ActorTurn,
    /// A task scope's admission (`scopeRun`, ADR-018 E.2): the scope record and its aggregate.
    ScopeRun,
    /// A fork's compound acceptance and materialisation (`scopeFork`, ADR-018 E.3).
    ScopeFork,
    /// A parallel collection's or a reduction's admission (`collectionRun`, `reductionRun`,
    /// ADR-018 F.2).
    CollectionAdmit,
    /// The materialisation of one callback invocation (ADR-018 F.3; row 2 of §27.6.10).
    CollectionInvoke,
    /// A transfer-result collection's handoff (ADR-018 F.5; row 4 of §27.6.10).
    CollectionHandoff,
    /// A sequential-lending grant (ADR-018 B.7).
    LeaseGrant,
    /// A lease return (ADR-018 B.6; row 5's probe of a nested return, D.4).
    LeaseReturn,
    /// The establishment of temporary footprints (ADR-018 C.7).
    TemporaryFootprint,
    /// The delivered aggregate failure of a structured operation (ADR-018 D.5; row 7).
    AggregateBuild,
    /// The reporting reservation at an attempt's entry (ADR-019 B.4 step 1, L.7): the
    /// receiving domain's `TransactionFailure`, `(BeforeCompoundAcceptance, Reporting,
    /// AttemptEntry)`; a failure signals `ResourceExhausted` before any effect.
    AttemptEntry,
    /// The reconstruction after an attempt's rollback (ADR-019 L.4), `(DuringFailureEncoding,
    /// Reporting, FailureReconstruct)`: the receiving domain then gets the reserved failure.
    FailureReconstruct,
    /// A shared region's creation (`sharedRegionCreate`, ADR-019 J.1), `(BeforeCompoundAcceptance,
    /// Admission, SharedRegionCreate)`.
    SharedRegionCreate,
    /// The reporting reservation at a nested abort boundary's entry (ADR-020 F.5, A.4; §20.14,
    /// §27.6.10 row 3): an `atomicNested:` layer's own receiving-domain `TransactionFailure`,
    /// `(BeforeCompoundAcceptance, Reporting, NestedEntry)`; a failure signals
    /// `ResourceExhausted` before any effect. Declared by slice M6.0; WS-T3.1 reserves under it.
    NestedEntry,
    /// The extraction of what a handler's completion or a restart carries out of a transaction
    /// (§18.5; ADR-040 F.1), at its send: `(BeforeCompoundAcceptance, Application,
    /// TransferExtract)`, each allocation of it; a failure signals `ResourceExhausted` there, with
    /// nothing unwound.
    TransferExtract,
    /// Any allocation of a process between the first rollback of such a transfer and the start of
    /// what it leads to: `(DuringFailureEncoding, Application, TransferPerform)`. The transfer itself
    /// makes none (ADR-040 F.3; F-34.3-689).
    TransferPerform,
    /// The copy of what a restart declares of its parameters (§19.12.2; ADR-041 D):
    /// `(BeforeCompoundAcceptance, Application, RestartDeclare)`, each array literal of it; a failure
    /// signals `ResourceExhausted` at the send, and the protected block does not run.
    RestartDeclare,
    /// The posting of a live restart offer, before its description is built and its record reserved:
    /// `(BeforeCompoundAcceptance, Reporting, OfferPost)` (§19.12.8; ADR-041 I.2). The offer lapses
    /// then, and the failure says that one was omitted.
    OfferPost,
    /// The registration of ranges of a shared storage's slots, one or a batch, before anything is
    /// established: `(BeforeCompoundAcceptance, Admission, RangeRegister)` (§4.13.3, §4.14.1; ADR-018's
    /// amendment on the ranges of a shared storage).
    RangeRegister,
    /// Every operation (filter), or no specific operation (call site).
    Any,
}

impl FaultOperation {
    /// Every operation, `Any` last.
    pub const ALL: [FaultOperation; 31] = [
        FaultOperation::ChildCreate,
        FaultOperation::EndpointCreate,
        FaultOperation::EscrowPublish,
        FaultOperation::Claim,
        FaultOperation::Abandon,
        FaultOperation::RegionCreate,
        FaultOperation::SharedStorageCreate,
        FaultOperation::SafeCallableCreate,
        FaultOperation::FailureEncode,
        FaultOperation::ActorSpawn,
        FaultOperation::ActorSend,
        FaultOperation::ActorTurn,
        FaultOperation::ScopeRun,
        FaultOperation::ScopeFork,
        FaultOperation::CollectionAdmit,
        FaultOperation::CollectionInvoke,
        FaultOperation::CollectionHandoff,
        FaultOperation::LeaseGrant,
        FaultOperation::LeaseReturn,
        FaultOperation::TemporaryFootprint,
        FaultOperation::AggregateBuild,
        FaultOperation::AttemptEntry,
        FaultOperation::FailureReconstruct,
        FaultOperation::SharedRegionCreate,
        FaultOperation::NestedEntry,
        FaultOperation::TransferExtract,
        FaultOperation::TransferPerform,
        FaultOperation::RestartDeclare,
        FaultOperation::OfferPost,
        FaultOperation::RangeRegister,
        FaultOperation::Any,
    ];

    /// The Smalltalk symbol naming the operation (`operation: #escrowPublish`; `#any` is the
    /// value of the form without `operation:`).
    pub const fn symbol(self) -> &'static str {
        match self {
            FaultOperation::ChildCreate => "childCreate",
            FaultOperation::EndpointCreate => "endpointCreate",
            FaultOperation::EscrowPublish => "escrowPublish",
            FaultOperation::Claim => "claim",
            FaultOperation::Abandon => "abandon",
            FaultOperation::RegionCreate => "regionCreate",
            FaultOperation::SharedStorageCreate => "sharedStorageCreate",
            FaultOperation::SafeCallableCreate => "safeCallableCreate",
            FaultOperation::FailureEncode => "failureEncode",
            FaultOperation::ActorSpawn => "actorSpawn",
            FaultOperation::ActorSend => "actorSend",
            FaultOperation::ActorTurn => "actorTurn",
            FaultOperation::ScopeRun => "scopeRun",
            FaultOperation::ScopeFork => "scopeFork",
            FaultOperation::CollectionAdmit => "collectionAdmit",
            FaultOperation::CollectionInvoke => "collectionInvoke",
            FaultOperation::CollectionHandoff => "collectionHandoff",
            FaultOperation::LeaseGrant => "leaseGrant",
            FaultOperation::LeaseReturn => "leaseReturn",
            FaultOperation::TemporaryFootprint => "temporaryFootprint",
            FaultOperation::AggregateBuild => "aggregateBuild",
            FaultOperation::AttemptEntry => "attemptEntry",
            FaultOperation::FailureReconstruct => "failureReconstruct",
            FaultOperation::SharedRegionCreate => "sharedRegionCreate",
            FaultOperation::NestedEntry => "nestedEntry",
            FaultOperation::TransferExtract => "transferExtract",
            FaultOperation::TransferPerform => "transferPerform",
            FaultOperation::RestartDeclare => "restartDeclare",
            FaultOperation::OfferPost => "offerPost",
            FaultOperation::RangeRegister => "rangeRegister",
            FaultOperation::Any => "any",
        }
    }

    /// Whether this filter accepts a call site's `operation`: an `Any` filter accepts
    /// everything, a specific filter only the same operation (so a call site passing `Any` is
    /// accepted by an `Any` filter alone).
    pub const fn matches(self, operation: FaultOperation) -> bool {
        matches!(self, FaultOperation::Any) || (self as u8) == (operation as u8)
    }
}

impl fmt::Display for FaultOperation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.symbol())
    }
}

impl FromStr for FaultOperation {
    type Err = UnknownSymbol;

    /// Parses a [`symbol`](Self::symbol), with or without a leading `#`.
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let name = s.strip_prefix('#').unwrap_or(s);
        FaultOperation::ALL
            .into_iter()
            .find(|o| o.symbol() == name)
            .ok_or_else(|| UnknownSymbol {
                kind: "fault operation",
                symbol: name.to_owned(),
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn categories_and_classes_are_distinct_plain_data() {
        assert_eq!(ErrorCategory::ALL.len(), 9);
        for (i, c) in ErrorCategory::ALL.iter().enumerate() {
            assert!(ErrorCategory::ALL[i + 1..].iter().all(|d| d != c));
            assert_eq!(c.to_string(), c.name());
        }
        assert_eq!(
            AllocationClass::ALL.map(AllocationClass::index),
            [0, 1, 2, 3]
        );
        assert_eq!(ErrorCategory::ResourceFailure.name(), "ResourceFailure");
    }

    #[test]
    fn allocation_class_symbols_round_trip() {
        for class in AllocationClass::ALL {
            assert_eq!(class.symbol().parse::<AllocationClass>(), Ok(class));
            assert_eq!(format!("#{class}").parse::<AllocationClass>(), Ok(class));
        }
        assert_eq!(
            "#bookkeeping".parse::<AllocationClass>(),
            Err(UnknownSymbol {
                kind: "allocation class",
                symbol: "bookkeeping".to_owned()
            })
        );
        assert_eq!(AllocationClass::Admission.to_string(), "admission");
    }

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
    fn fault_operations_round_trip_and_any_is_the_wildcard_filter() {
        let symbols: HashSet<&str> = FaultOperation::ALL.iter().map(|o| o.symbol()).collect();
        assert_eq!(symbols.len(), FaultOperation::ALL.len());
        for operation in FaultOperation::ALL {
            assert_eq!(operation.symbol().parse::<FaultOperation>(), Ok(operation));
            assert_eq!(
                format!("#{operation}").parse::<FaultOperation>(),
                Ok(operation)
            );
            assert!(
                FaultOperation::Any.matches(operation),
                "Any matches {operation}"
            );
            assert!(operation.matches(operation));
        }
        assert!(!FaultOperation::EscrowPublish.matches(FaultOperation::ChildCreate));
        // ADR-018 A.3: the nine operations of structured execution, by their corpus symbols,
        // ADR-019 A.3's three of transactions, ADR-020 A.4's nested entry (slice M6.0) and
        // ADR-040 F's two of a transfer out of a transaction, ADR-041's of a declaration (D) and of
        // an offer's posting (I.2), and the registration of a shared storage's ranges (§4.14.1).
        assert_eq!(FaultOperation::ALL.len(), 31);
        for (symbol, operation) in [
            ("#attemptEntry", FaultOperation::AttemptEntry),
            ("#failureReconstruct", FaultOperation::FailureReconstruct),
            ("#sharedRegionCreate", FaultOperation::SharedRegionCreate),
            ("#nestedEntry", FaultOperation::NestedEntry),
            ("#transferExtract", FaultOperation::TransferExtract),
            ("#transferPerform", FaultOperation::TransferPerform),
            ("#restartDeclare", FaultOperation::RestartDeclare),
            ("#offerPost", FaultOperation::OfferPost),
            ("#rangeRegister", FaultOperation::RangeRegister),
        ] {
            assert_eq!(symbol.parse::<FaultOperation>(), Ok(operation));
        }
        assert!(
            !FaultOperation::FailureEncode.matches(FaultOperation::FailureReconstruct),
            "the encoder and the reconstruction are told apart (X-27.6.10-03)"
        );
        assert!(
            !FaultOperation::AttemptEntry.matches(FaultOperation::NestedEntry),
            "an outer entry's reservation and a layer's are told apart (ADR-020 F.5)"
        );
        for (symbol, operation) in [
            ("#scopeRun", FaultOperation::ScopeRun),
            ("#scopeFork", FaultOperation::ScopeFork),
            ("#collectionAdmit", FaultOperation::CollectionAdmit),
            ("#collectionInvoke", FaultOperation::CollectionInvoke),
            ("#collectionHandoff", FaultOperation::CollectionHandoff),
            ("#leaseGrant", FaultOperation::LeaseGrant),
            ("#leaseReturn", FaultOperation::LeaseReturn),
            ("#temporaryFootprint", FaultOperation::TemporaryFootprint),
            ("#aggregateBuild", FaultOperation::AggregateBuild),
        ] {
            assert_eq!(symbol.parse::<FaultOperation>(), Ok(operation));
        }
        assert!(!FaultOperation::LeaseGrant.matches(FaultOperation::LeaseReturn));
        assert!(
            !FaultOperation::EscrowPublish.matches(FaultOperation::Any),
            "a call site that is not operation-specific is matched by an Any filter only"
        );
        assert_eq!(
            "#teleport"
                .parse::<FaultOperation>()
                .unwrap_err()
                .to_string(),
            "unknown fault operation #teleport"
        );
        assert_eq!(FaultOperation::ALL.last(), Some(&FaultOperation::Any));
    }
}
