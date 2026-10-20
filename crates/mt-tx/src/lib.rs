//! Transaction attempts, undo and redo logs, read-sets, the closed-child acceptor loop, witnesses
//! and failure export.
//!
//! Specification: §16–20 (atomicity and isolation, rollback coverage, the abort boundary, failure
//! export, closed children); ADR-006 (the transaction design, its hooks) and ADR-019 (M5's runtime
//! interfaces: attempts, rollback coverage, the shared-memory protocol, failure export).
//!
//! # Place in the dependency graph
//!
//! This crate sits above the interpreter and the facilities: the attempt's machinery lives beside
//! the interpreter loop it switches (`mt_interp::transactions`, `mt_process::attempt`,
//! `mt_authority::tm`), and the parts that need the facilities' trusted encoder and
//! reconstructor — the export at the abort boundary, the reconstruction after the rollback, the
//! reserved failure — reach the interpreter as [`mt_interp::TxHooks`], which [`install`] sets,
//! as `mt_facilities::install` sets the failure encoder (ADR-019 A.6, L).
//!
//! # Slice M5.0 (ADR-019 A.6–A.7)
//!
//! - [`PRIMITIVES`]: the registration table of the primitives of ADR-019 O implemented in
//!   `mt_interp::transactions` — `atomicRun`, `transactionIsActive`, `afterCommit`,
//!   `attemptsSnapshot` —, joined to the registry after the facilities' table
//!   (`PrimitiveRegistry::with(&[kernel, facilities, mt_tx::PRIMITIVES])`), as
//!   `mt_facilities::structured` registers `mt_interp::structured`'s rows. Each fails into its
//!   method body until its slice lands (WS-T1.1, WS-T1.3).
//! - [`install`]: sets the hooks. Their bodies ([`hooks`]) are placeholders that no path calls:
//!   WS-T1.1 writes the interim bodies its tests need, WS-X1.1 the export's, reconstruction's and
//!   reservation's (L.3–L.7).
//!
//! The acceptor loop, witnesses and closed children are M6's (§20, ADR-006 "Closed children").

use mt_bytecode::EffectCategory as E;
use mt_interp::transactions;
use mt_interp::{Interpreter, PrimitiveEntry, TxHooks};

pub mod hooks {
    //! The bodies of [`mt_interp::TxHooks`] (ADR-019 A.6, L.3–L.7). **Placeholders in slice
    //! M5.0**: no attempt exists, so nothing calls them; each answers a fatal error naming the
    //! slice that writes it — WS-T1.1 the interim bodies its tests need, WS-X1.1 the export
    //! through `mt_facilities::failure::encode` with `Recipient::AbortBoundary`, the
    //! reconstruction through `mt_facilities::failure::reconstruct` and the reservation of L.7.

    use mt_core::Oop;
    use mt_heap::Heap;
    use mt_interp::{Export, Interpreter, VmError};
    use mt_process::Process;

    /// The reporting reservation of an attempt's entry (B.4 step 1, L.7).
    pub fn reserve_failure(
        _: &mut Interpreter,
        _: &mut Heap,
        _: &mut Process,
    ) -> Result<bool, VmError> {
        Err(VmError::Layout(
            "the reserved TransactionFailure (ADR-019 L.7, WS-X1.1)",
        ))
    }

    /// The export of the exception crossing an abort boundary (L.3).
    pub fn export(
        _: &mut Interpreter,
        _: &mut Heap,
        _: &mut Process,
        _: Oop,
    ) -> Result<Export, VmError> {
        Err(VmError::Layout(
            "the export at an abort boundary (ADR-019 L.3, WS-X1.1)",
        ))
    }

    /// The reconstruction after the rollback (L.4).
    pub fn reconstruct(
        _: &mut Interpreter,
        _: &mut Heap,
        _: &mut Process,
        _: Export,
    ) -> Result<Oop, VmError> {
        Err(VmError::Layout(
            "the reconstruction after a rollback (ADR-019 L.4, WS-X1.1)",
        ))
    }
}

/// The hooks [`install`] sets.
pub const HOOKS: TxHooks = TxHooks {
    reserve_failure: hooks::reserve_failure,
    export: hooks::export,
    reconstruct: hooks::reconstruct,
};

/// Installs the transaction hooks into `interp` (ADR-019 A.6): called where the primitive
/// registry is assembled (`manytalk`), after `mt_facilities::install` and before the sibling
/// interpreters of the parallel executor are created, which share them.
pub fn install(interp: &mut Interpreter) {
    interp.set_tx_hooks(HOOKS);
}

/// The primitives of ADR-019 O that `mt_interp::transactions` implements, in `corpus/PRIMITIVES.md`
/// order, with their effect categories (§30.1) and transaction classes (H.2: each its category's).
pub static PRIMITIVES: &[PrimitiveEntry] = &[
    PrimitiveEntry::new("atomicRun", E::ProcessState, transactions::prim_atomic_run),
    PrimitiveEntry::new(
        "transactionIsActive",
        E::ProcessState,
        transactions::prim_transaction_is_active,
    ),
    PrimitiveEntry::new(
        "afterCommit",
        E::ProcessState,
        transactions::prim_after_commit,
    ),
    PrimitiveEntry::new(
        "attemptsSnapshot",
        E::Diagnostics,
        transactions::prim_attempts_snapshot,
    ),
];

#[cfg(test)]
mod tests {
    use super::*;
    use mt_interp::{PrimCall, PrimResult, PrimitiveRegistry, TxClass};
    use std::collections::BTreeMap;

    fn registry() -> PrimitiveRegistry {
        PrimitiveRegistry::with(&[
            mt_interp::primitives::PRIMITIVES,
            mt_facilities::PRIMITIVES,
            PRIMITIVES,
        ])
    }

    #[test]
    fn the_table_joins_the_registry_after_the_facilities() {
        let kernel = mt_interp::primitives::PRIMITIVES.len();
        let facilities = mt_facilities::PRIMITIVES.len();
        let registry = registry();
        assert_eq!(registry.len(), kernel + facilities + PRIMITIVES.len());
        for (i, entry) in PRIMITIVES.iter().enumerate() {
            assert_eq!(
                registry.lookup(entry.name.as_bytes()),
                Some((kernel + facilities + i) as u16),
                "{} is registered after the facilities",
                entry.name
            );
            assert!(registry.is_implemented(entry.name));
        }
    }

    #[test]
    fn the_rows_fail_into_their_bodies_and_the_hooks_are_installed() {
        // ADR-019 A.6-A.7 (slice M5.0): every row fails into its method body until its slice.
        let mut heap = mt_heap::Heap::new(mt_heap::HeapConfig::default());
        let mut interp = Interpreter::new(&heap);
        let mut process = mt_process::Process::new(
            1,
            mt_core::Oop::NULL,
            mt_authority::AuthorityContext::new(
                1,
                mt_authority::RegionId(1),
                mt_authority::SubdivisionId(3),
            ),
        );
        process.stack.push(mt_core::Oop::NULL);
        for entry in PRIMITIVES {
            let call = PrimCall {
                name: entry.name,
                method_slot: 0,
                selector_slot: 0,
                base: 1,
                arity: 0,
            };
            assert_eq!(
                (entry.fun)(&mut interp, &mut heap, &mut process, &call),
                Ok(PrimResult::Fail),
                "{} fails into its body",
                entry.name
            );
        }
        assert!(interp.tx_hooks().is_none());
        install(&mut interp);
        let hooks = interp.tx_hooks().expect("installed");
        assert!((hooks.reserve_failure)(&mut interp, &mut heap, &mut process).is_err());
    }

    #[test]
    fn the_registry_carries_the_classification_of_h2() {
        // ADR-019 H.1-H.2: the 217 rows of M4 and M5's eight, each in its category's class but
        // for the exceptions H.2's table lists; no row has a second function in slice M5.0.
        let registry = registry();
        let entries: Vec<&PrimitiveEntry> = (0..registry.len())
            .map(|i| registry.entry(i as u16))
            .collect();
        assert_eq!(entries.len(), 225);
        let mut classes = BTreeMap::new();
        for entry in &entries {
            *classes.entry(entry.tx.symbol()).or_insert(0) += 1;
        }
        assert_eq!(
            classes,
            BTreeMap::from([
                ("diagnostic", 20),
                ("forbidden", 68),
                ("staged", 3),
                ("transactional", 134),
            ])
        );
        let mut exceptions: Vec<(&str, TxClass)> = entries
            .iter()
            .filter(|e| e.tx != TxClass::of(e.effect))
            .map(|e| (e.name, e.tx))
            .collect();
        exceptions.sort_unstable_by_key(|(name, _)| *name);
        use TxClass::{Diagnostic as D, Forbidden as F, Staged as S, Transactional as T};
        assert_eq!(
            exceptions,
            [
                ("actorCurrentControl", T),
                ("actorMessageRun", F),
                ("actorState", F),
                ("allocationDomainSelect", T),
                ("basicResize", F),
                ("cancellationCancel", F),
                ("cancellationIsActive", F),
                ("cancellationIsRequested", F),
                ("checkpointAwait", D),
                ("checkpointReach", D),
                ("collectionRun", S),
                ("footprintUnion", F),
                ("futureState", F),
                ("leaseState", F),
                ("leaseTemporaryFootprints", S),
                ("processYield", T),
                ("reductionRun", S),
                ("regionGrants", F),
                ("scopeState", F),
                ("scopedResultState", F),
                ("sharedAwaitAt", T),
                ("sharedAwaitAtPut", T),
                ("sharedStorageCreate", F),
                ("taskCancel", F),
                ("taskPriority", F),
                ("taskSetPriority", F),
                ("transferResultCreate", F),
                ("transferState", F),
            ]
        );
        // M5's own rows (H.2's last line).
        let class = |name: &str| {
            entries
                .iter()
                .find(|e| e.name == name)
                .map(|e| e.tx)
                .unwrap()
        };
        for name in [
            "atomicRun",
            "transactionIsActive",
            "afterCommit",
            "sharedRegionControl",
        ] {
            assert_eq!(class(name), T, "{name}");
        }
        assert_eq!(class("sharedRegionCreate"), F);
        assert_eq!(class("attemptsSnapshot"), D);
        assert!(entries.iter().all(|e| e.fun_in_attempt.is_none()));
    }
}
