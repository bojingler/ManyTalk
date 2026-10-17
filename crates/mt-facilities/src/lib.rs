//! The concurrency facilities as primitives over heap objects (ADR-011 C, E, F): shared storage
//! as versioned cells behind one access barrier (§4.14), transfer units (§4.17), the preliminary
//! shareability assessment of Companion §5, and the trusted failure encoder with its typed and
//! descriptive delivery (§19.11).
//!
//! Specification: §4.9 (globals are shared managed storage), §4.14 (minimum shared-storage
//! protocol), §4.17 (transfer units), §7 (boundary validation), §19.2–19.11 (failure export and
//! escape schemas), §27.6 (allocation classes, minimal failure), §28.2 (protected runtime
//! objects), §30.1 (effect categories), §33.3 (schemaless classes are delivered descriptively);
//! Companion §5 (shareability queries). ADR-011 fixes the layouts (`mt_core::layout`), the
//! primitive contracts (C.4) and the encoder (F.2–F.3).
//!
//! # Invariants maintained
//!
//! - **Every write into shared storage is boundary validated before the cell is touched**
//!   (F-34.3-017): `sharedAtPut` checks the reference's mode, the bounds and then
//!   `mt_authority::boundary::validate` of the value with `Recipient::Shared`; only then does
//!   `mt_authority::shared::write_cell` run. A refused write leaves the cell unchanged.
//! - **The storage object is never answered to Smalltalk**: primitives answer `SharedReference`s
//!   and `SharedStorageControl`s, both runtime-protected; the cells are reached through the
//!   `shared*` primitives alone (ADR-006 hook 1).
//! - **The encoder reads by position and runs no method of the exception** (§19.11.5): field
//!   values are taken through trusted slot access, judged against the declared representation
//!   kind, and a violation makes the whole export descriptive with `OMITTED` set — never a
//!   silently unfaithful typed description (§19.8, §19.11.6).
//! - **Reporting allocations may fail into the minimal representation** (§27.6.4): every
//!   allocation of the encoder carries `AllocationClass::Reporting`; when one fails,
//!   [`failure::Encoded::Minimal`] carries a [`failure::MinimalFailure`] that packs into a
//!   SmallInteger, so a handle's `OUTCOME` slot can hold it without allocating.
//! - **No primitive exposes an address or a worker identity** (ADR-006 hook 10).
//!
//! # Registration
//!
//! [`PRIMITIVES`] is the table the interpreter's `PrimitiveRegistry` takes
//! (`PrimitiveRegistry::with(&[&mt_interp::primitives::PRIMITIVES, &mt_facilities::PRIMITIVES])`,
//! ADR-011 C.4). Until the registry lands, [`install`] hands the table to the interpreter's
//! stand-in dispatch (`mt_interp::primitives::facilities`); the `manytalk` binary calls it at
//! start-up. The child, future, task, cancellation and endpoint primitives of C.4 arrive with
//! the second round of this crate, after the scheduler and ledger exist; the modules here are
//! laid out so that they slot in beside [`shared`](self) and [`transfer`](self).

pub mod failure;
mod support;

mod assess;
mod shared;
mod transfer;

use mt_bytecode::EffectCategory as E;
use mt_interp::primitives::PrimFn;
use mt_interp::primitives::facilities::AlreadyInstalled;
pub use mt_interp::primitives::{PrimCall, PrimResult, PrimitiveEntry};

const fn entry(name: &'static str, effect: E, fun: PrimFn) -> PrimitiveEntry {
    PrimitiveEntry { name, effect, fun }
}

/// The facility primitives (ADR-011 C.4), in `corpus/PRIMITIVES.md` order. The names are the
/// `<primitive: #name>` symbols of the corpus; the effects are those of §30.1.
pub static PRIMITIVES: &[PrimitiveEntry] = &[
    // Shared storage (§4.14; ADR-011 E)
    entry(
        "sharedStorageCreate",
        E::ManagedReadWrite,
        shared::storage_create,
    ),
    entry("sharedAt", E::ManagedReadWrite, shared::at),
    entry("sharedAtPut", E::ManagedReadWrite, shared::at_put),
    entry("sharedReadOnly", E::ManagedReadWrite, shared::read_only),
    entry("sharedSize", E::ImmutableRead, shared::size),
    entry("sharedMode", E::ImmutableRead, shared::mode),
    entry(
        "sharedControlReference",
        E::ManagedReadWrite,
        shared::control_reference,
    ),
    // Transfer units (§4.17)
    entry("transferUnitDefine", E::Authority, transfer::unit_define),
    entry("transferUnitUnseal", E::Authority, transfer::unit_unseal),
    // Boundary assessment (Companion §5)
    entry("boundaryAssess", E::ProcessState, assess::boundary_assess),
    // Failure publication (§19.11; ADR-011 F)
    entry("failureEncode", E::ManagedReadWrite, failure::prim_encode),
    entry(
        "failureReconstruct",
        E::ManagedReadWrite,
        failure::prim_reconstruct,
    ),
];

/// Installs [`PRIMITIVES`] into the interpreter's stand-in dispatch (once per process). Replaced
/// by the `PrimitiveRegistry` of ADR-011 when it lands; see `mt_interp::primitives::facilities`.
pub fn install() -> Result<(), AlreadyInstalled> {
    mt_interp::primitives::facilities::install(PRIMITIVES)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_names_match_the_interpreter_rows() {
        let mut names: Vec<&str> = PRIMITIVES.iter().map(|e| e.name).collect();
        let interp: Vec<&str> = mt_interp::primitives::PRIMITIVES
            .iter()
            .map(|e| e.name)
            .collect();
        for name in &names {
            assert!(
                interp.contains(name),
                "{name} has no row in the interpreter table"
            );
            let (_, effect) = mt_interp::primitive_table()
                .iter()
                .find(|(n, _)| n == name)
                .unwrap();
            let ours = PRIMITIVES.iter().find(|e| e.name == *name).unwrap().effect;
            assert_eq!(*effect, ours, "{name}: effect categories agree");
        }
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), PRIMITIVES.len(), "no duplicate names");
        assert_eq!(PRIMITIVES.len(), 12);
    }
}
