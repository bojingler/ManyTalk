//! Error categories (§4.11.4) and allocation classes (§27.6, ADR-003) as plain data.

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

impl std::fmt::Display for ErrorCategory {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.name())
    }
}

/// The class of resource an allocation serves (§27.6.1, ADR-003). Every runtime allocation
/// carries one so that accounting and fault injection can tell them apart.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum AllocationClass {
    /// Ordinary application execution.
    Application = 0,
    /// Resources required to admit an operation (ledger records, reservations).
    Admission = 1,
    /// Resources required for mandatory settlement and disposition.
    Settlement = 2,
    /// Optional detailed reporting.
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
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
