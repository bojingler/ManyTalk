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
//!   `mt_facilities::structured` registers `mt_interp::structured`'s rows. `atomicRun` runs
//!   attempts over owner-only state since WS-T1.1; the others fail into their method bodies
//!   until WS-T1.3.
//! - [`install`]: sets the hooks. Their bodies ([`hooks`]) are WS-T1.1's interim ones — the
//!   reservation, an export of the crossing exception's class and text, and its reconstruction
//!   — until WS-X1.1 writes the export's, reconstruction's and reservation's of L.3–L.7.
//!
//! The acceptor loop, witnesses and closed children are M6's (§20, ADR-006 "Closed children").

use mt_bytecode::EffectCategory as E;
use mt_interp::transactions;
use mt_interp::{Interpreter, PrimitiveEntry, TxHooks};

pub mod hooks {
    //! The bodies of [`mt_interp::TxHooks`] (ADR-019 A.6, L.3–L.7). **Interim bodies of slice
    //! WS-T1.1, all of them here**: the minimum the attempts over owner-only state need, which
    //! WS-X1.1 replaces with the export through `mt_facilities::failure::encode` and
    //! `Recipient::AbortBoundary`, the reconstruction through `mt_facilities::failure::
    //! reconstruct` and L.7's reservation and exhaustion. As they stand:
    //!
    //! - [`reserve_failure`] keeps a `TransactionFailure` (well-known 73) in
    //!   `Process.reserved_failure`, allocated with `Interpreter::runtime_tag`'s tag outside any
    //!   attempt (`AllocationClass::Reporting`) after the fault hook `(BeforeCompoundAcceptance,
    //!   Reporting, AttemptEntry)`, and reuses one of the same tag (B.4 step 1).
    //! - [`export`] describes the crossing exception by its class and a copy of its `messageText`,
    //!   a two-slot runtime-protected Array allocated outside the attempt's chunks — no encoder,
    //!   no schema, no payload, no reference into the attempt — read before the rollback.
    //! - [`reconstruct`] builds a fresh instance of that class with the text — no `new`, no
    //!   `initialize` — marked non-resumable (`Interpreter::mark_non_resumable`; L.5's
    //!   `TransactionBoundaryError` kind is WS-X1.1's), with `runtime_tag`'s tag; a minimal export
    //!   (never produced here) answers the reserved failure, spent.

    use mt_core::layout::{exception_object, well_known_classes};
    use mt_core::{AllocationClass, FaultOperation, Format, InjectionPoint, Oop, Tag};
    use mt_heap::{AllocRequest, Heap};
    use mt_interp::{Export, Interpreter, VmError};
    use mt_process::Process;

    /// The reporting reservation of an attempt's entry (B.4 step 1, L.7): `Ok(false)` when the
    /// fault hook fires or the heap refuses, and the entry signals `ResourceExhausted` before any
    /// effect.
    pub fn reserve_failure(
        interp: &mut Interpreter,
        heap: &mut Heap,
        process: &mut Process,
    ) -> Result<bool, VmError> {
        let tag = interp.runtime_tag(process)?;
        let held = process.reserved_failure;
        if held.is_reference() && heap.tag(held) == tag {
            return Ok(true);
        }
        if interp
            .ledger
            .check(
                InjectionPoint::BeforeCompoundAcceptance,
                AllocationClass::Reporting,
                FaultOperation::AttemptEntry,
            )
            .is_err()
        {
            return Ok(false);
        }
        let Some(class) = interp.well_known_class(well_known_classes::TRANSACTION_FAILURE) else {
            return Ok(false);
        };
        let Some(record) = heap.classes().get(class) else {
            return Ok(false);
        };
        let request = AllocRequest {
            class,
            format: record.format,
            branch: record.branch,
            tag,
            len: record.instance_size as usize,
            alloc_class: AllocationClass::Reporting,
            runtime: true,
            outside_attempt: true,
        };
        match interp.alloc(heap, process, request) {
            Ok(failure) => {
                process.reserved_failure = failure;
                Ok(true)
            }
            Err(VmError::Allocation(_) | VmError::AllocFault(_)) => Ok(false),
            Err(e) => Err(e),
        }
    }

    /// The text of the exception's `messageText` slot, if it holds a String or Symbol.
    fn message_text(interp: &Interpreter, heap: &Heap, exception: Oop) -> Option<Vec<u8>> {
        let has_text_slot = exception.is_reference()
            && heap.format(exception).holds_oops()
            && heap.len(exception) > exception_object::MESSAGE_TEXT;
        if !has_text_slot {
            return None;
        }
        let text = heap.slot(exception, exception_object::MESSAGE_TEXT);
        let is_text = interp.is_instance_of_well_known(heap, text, well_known_classes::STRING)
            || interp.is_instance_of_well_known(heap, text, well_known_classes::SYMBOL);
        (is_text && heap.format(text) == Format::Bytes).then(|| heap.bytes(text).to_vec())
    }

    /// The export of the exception crossing an abort boundary (L.3), before the rollback: its
    /// class and a copy of its text, outside the attempt's chunks. The exception, its class and
    /// the copy ride on the process's stack across the allocations.
    pub fn export(
        interp: &mut Interpreter,
        heap: &mut Heap,
        process: &mut Process,
        exception: Oop,
    ) -> Result<Export, VmError> {
        let base = process.stack.len();
        let text = message_text(interp, heap, exception);
        let class = interp.class_of(heap, exception)?;
        process.stack.push(class);
        let result = (|| -> Result<Export, VmError> {
            let copy = match text {
                Some(bytes) => interp.new_byte_value_for(
                    heap,
                    process,
                    well_known_classes::STRING,
                    &bytes,
                    AllocationClass::Reporting,
                    true,
                )?,
                None => interp.nil(),
            };
            process.stack.push(copy);
            let array = interp.require_class(well_known_classes::ARRAY)?;
            let description = interp.alloc(
                heap,
                process,
                AllocRequest::pointers(array, 2)
                    .with_tag(Tag::RUNTIME)
                    .in_class(AllocationClass::Reporting)
                    .for_runtime()
                    .outside_attempt(),
            )?;
            heap.set_slot(description, 0, process.stack[base]);
            heap.set_slot(description, 1, process.stack[base + 1]);
            Ok(Export::Description(description))
        })();
        process.stack.truncate(base);
        result
    }

    /// The reconstruction after the rollback (L.4): a fresh instance of the exported class with
    /// the exported text, marked non-resumable; the boundary signals it at the `atomic:` send.
    pub fn reconstruct(
        interp: &mut Interpreter,
        heap: &mut Heap,
        process: &mut Process,
        export: Export,
    ) -> Result<Oop, VmError> {
        let description = match export {
            Export::Description(description) => description,
            Export::Minimal(_) | Export::Retry => {
                let reserved = std::mem::replace(&mut process.reserved_failure, Oop::NULL);
                return if reserved.is_reference() {
                    Ok(reserved)
                } else {
                    Err(VmError::Layout(
                        "a minimal export without a reserved TransactionFailure (ADR-019 L.7)",
                    ))
                };
            }
        };
        let base = process.stack.len();
        process.stack.push(description);
        let result = (|| -> Result<Oop, VmError> {
            let class = interp.class_index_of_class(heap, heap.slot(description, 0))?;
            let exception = interp.alloc_runtime_instance(heap, process, class, 0)?;
            let text = heap.slot(process.stack[base], 1);
            if text != interp.nil() && heap.len(exception) > exception_object::MESSAGE_TEXT {
                heap.set_slot(exception, exception_object::MESSAGE_TEXT, text);
            }
            interp.mark_non_resumable(heap, process, exception)
        })();
        process.stack.truncate(base);
        result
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
        // ADR-019 A.6-A.7: without a block, without hooks or before their slice, every row fails
        // into its method body (atomicRun takes a block of no argument; isActive, afterCommit:
        // and attemptsSnapshot are WS-T1.3's).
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
        // The interim reservation (WS-T1.1): a heap without the TransactionFailure class cannot
        // reserve, and an entry then signals ResourceExhausted before any effect.
        assert_eq!(
            (hooks.reserve_failure)(&mut interp, &mut heap, &mut process),
            Ok(false)
        );
        assert!(process.reserved_failure.is_null());
    }

    #[test]
    fn the_registry_carries_the_classification_of_h2() {
        // ADR-019 H.1-H.2: the 217 rows of M4 and M5's eight, each in its category's class but
        // for the exceptions H.2's table lists. C.1 (slice WS-T1.1): the rows whose behaviour
        // depends on the access mode have a second function, the attempt's — since WS-A9.2b the
        // waiting forms' too (I.3).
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
        let with_second: Vec<&str> = entries
            .iter()
            .filter(|e| e.fun_in_attempt.is_some())
            .map(|e| e.name)
            .collect();
        assert_eq!(
            with_second,
            [
                "instVarAtPut",
                "basicAtPut",
                "stringBuilderNextPut",
                "stringBuilderNextPutAll",
                "contextTempAtPut",
                "sharedAt",
                "sharedAtPut",
                "sharedAwaitAt",
                "sharedAwaitAtPut"
            ]
        );
    }

    #[test]
    fn the_interim_hooks_describe_and_reconstruct_a_crossing_error() {
        // ADR-019 L.3-L.4 through the interim bodies (WS-T1.1; WS-X1.1 replaces them): the export
        // keeps the crossing exception's class and a copy of its text outside the attempt, and the
        // reconstruction is a fresh instance of the class with that text, marked non-resumable.
        // Over a hand-built heap without an image, both answer a layout error rather than
        // inventing a class: the kernel-image tests of mt-interp drive them for real.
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
        let int = mt_core::Oop::small_integer(3).unwrap();
        assert!(hooks::export(&mut interp, &mut heap, &mut process, int).is_err());
        assert!(
            hooks::reconstruct(
                &mut interp,
                &mut heap,
                &mut process,
                mt_interp::Export::Minimal(mt_ledger::MinimalFailure::new(
                    mt_ledger::Reason::EncodingExhaustion,
                    1
                ))
            )
            .is_err(),
            "no reserved failure to answer"
        );
        assert!(
            process.stack.is_empty(),
            "the hooks leave the stack as they found it"
        );
    }
}
