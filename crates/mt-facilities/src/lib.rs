//! The concurrency facilities as primitives over heap objects (ADR-011 C, E, F): shared storage
//! as versioned cells behind one access barrier (§4.14), transfer units and endpoints
//! (§4.17–4.20), future observation and `awaitOutcome` (§9), the cancellation capability
//! (§8.11), the preliminary shareability assessment of Companion §5, and the trusted failure
//! encoder with its typed and descriptive delivery (§19.11); the actor primitives of ADR-017
//! (`actors`); and since slice M4.0 the rows of structured execution of ADR-018 J
//! (`structured`), each failing into its method body until its stream lands.
//!
//! Specification: §4.9 (globals are shared managed storage), §4.14 (minimum shared-storage
//! protocol), §4.17–4.20 (transfer units, endpoints, claim, abandonment), §7 (boundary
//! validation), §8.11 (handles and cancellation capabilities), §9 (futures, outcome
//! observation), §19.2–19.11 (failure export and escape schemas), §27.6 (allocation classes,
//! minimal failure), §28.2 (protected runtime objects), §30.1 (effect categories), §33.3
//! (schemaless classes are delivered descriptively); Companion §5 (shareability queries).
//! ADR-011 fixes the layouts (`mt_core::layout`), the primitive contracts (C.4) and the encoder
//! (F.2–F.3).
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
//!   SmallInteger, so a handle's `OUTCOME` slot can hold it without allocating; the first
//!   observation materialises the description lazily (§9.8.4).
//! - **Observation never claims and data never delivers control** (§9.8.2, §4.18.1):
//!   `awaitOutcome` answers an `Outcome`; only `value`/`join`/`claim` deliver a failure or a
//!   cancellation as control.
//! - **Handle authority is checked before inspection** (§8.11.8): `claim`, `abandon` and
//!   `cancellation` compare the handle's principal with the active process first.
//! - **No primitive exposes an address or a worker identity** (ADR-006 hook 10).
//!
//! # Registration
//!
//! [`PRIMITIVES`] is the table the interpreter's `PrimitiveRegistry` takes after the kernel
//! table (`PrimitiveRegistry::with(&[mt_interp::primitives::PRIMITIVES, mt_facilities::PRIMITIVES])`,
//! ADR-011 C.4); `manytalk` assembles the registry for the interpreter and for the image
//! builder's effect categories (`session::primitive_registry`). [`install`] gives the
//! interpreter the failure encoder its settlement runs (ADR-011 F.2): the encoder needs the
//! interpreter and therefore lives above it, so the executor reaches it through
//! `Interpreter::set_failure_encoder`.

mod actors;
mod endpoints;
pub mod failure;
mod futures;
mod projection;
mod structured;
mod support;
mod tasks;

mod assess;
mod shared;
mod transfer;

use mt_bytecode::EffectCategory as E;
use mt_interp::Interpreter;
use mt_interp::primitives::PrimFn;
pub use mt_interp::primitives::{PrimCall, PrimResult, PrimitiveEntry};

/// Installs the facilities' half of settlement into `interp` (ADR-011 F.2, C.3): the trusted
/// encoder that turns a child's unhandled exception into the `FailureDescription` its handle
/// publishes. Called where the primitive registry is assembled (`manytalk`, the kernel-image
/// tests); without it settlement falls back to the slice-1 stand-in (the exception's class).
pub fn install(interp: &mut Interpreter) {
    interp.set_failure_encoder(failure::encode_for_publication);
}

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
    // Future observation (§9.2–9.3, §9.8; ADR-011 F.3)
    entry("futureState", E::ProcessState, futures::future_state),
    entry("futureValue", E::Suspension, futures::future_value),
    entry("futureException", E::Suspension, futures::future_exception),
    entry(
        "futureAwaitOutcome",
        E::Suspension,
        futures::future_await_outcome,
    ),
    // The cancellation capability (§8.11.4–8.11.5) and the scheduling permission (§8.11.6)
    entry("taskCancellation", E::Authority, tasks::task_cancellation),
    entry("taskPriority", E::ProcessState, tasks::task_priority),
    entry("taskSetPriority", E::ProcessState, tasks::task_set_priority),
    entry(
        "cancellationCancel",
        E::ProcessState,
        tasks::cancellation_cancel,
    ),
    entry(
        "cancellationIsActive",
        E::ProcessState,
        tasks::cancellation_is_active,
    ),
    entry(
        "cancellationIsRequested",
        E::ProcessState,
        tasks::cancellation_is_requested,
    ),
    // Transfer-result endpoints (§4.18–4.20)
    entry(
        "transferReceiverCreate",
        E::Authority,
        endpoints::receiver_create,
    ),
    entry("transferState", E::ProcessState, endpoints::state),
    entry("transferClaim", E::Suspension, endpoints::claim),
    entry("transferAbandon", E::Authority, endpoints::abandon),
    entry(
        "transferResultCreate",
        E::ManagedReadWrite,
        endpoints::result_create,
    ),
    // Boundary assessment (Companion §5)
    entry("boundaryAssess", E::ProcessState, assess::boundary_assess),
    // Failure publication (§19.11; ADR-011 F)
    entry("failureEncode", E::ManagedReadWrite, failure::prim_encode),
    entry(
        "failureReconstruct",
        E::ManagedReadWrite,
        failure::prim_reconstruct,
    ),
    // Actors (§13–15, §31.1; ADR-017 G)
    entry("actorSpawn", E::IndependentCreation, actors::SPAWN),
    entry("actorSend", E::IndependentCreation, actors::SEND),
    entry("actorClose", E::Authority, actors::CLOSE),
    entry("actorState", E::ProcessState, actors::STATE),
    entry("actorName", E::ImmutableRead, actors::NAME),
    entry(
        "actorControlReference",
        E::ProcessState,
        actors::CONTROL_REFERENCE,
    ),
    entry("actorCurrent", E::ProcessState, actors::CURRENT),
    entry("actorCurrentControl", E::Authority, actors::CURRENT_CONTROL),
    entry("actorMessageRun", E::Unclassified, actors::MESSAGE_RUN),
    entry("actorsSnapshot", E::Diagnostics, actors::SNAPSHOT),
    entry("actorCounts", E::Diagnostics, actors::COUNTS),
    entry(
        "actorDefaultMailboxCapacity",
        E::Diagnostics,
        actors::DEFAULT_MAILBOX_CAPACITY,
    ),
    entry("waitChainsSnapshot", E::Diagnostics, actors::WAIT_CHAINS),
    // Structured execution (§10–12, §4.15–4.23; ADR-018 J): every row fails into its method
    // body until its stream lands (slice M4.0).
    entry("scopeRun", E::Authority, structured::SCOPE_RUN),
    entry("scopeFork", E::Authority, structured::SCOPE_FORK),
    entry("scopeJoin", E::Suspension, structured::SCOPE_JOIN),
    entry("scopeState", E::ProcessState, structured::SCOPE_STATE),
    entry(
        "scopedResultValue",
        E::Suspension,
        structured::SCOPED_RESULT_VALUE,
    ),
    entry(
        "scopedResultOutcome",
        E::Suspension,
        structured::SCOPED_RESULT_OUTCOME,
    ),
    entry(
        "scopedResultState",
        E::ProcessState,
        structured::SCOPED_RESULT_STATE,
    ),
    entry("collectionRun", E::Suspension, structured::COLLECTION_RUN),
    entry("reductionRun", E::Suspension, structured::REDUCTION_RUN),
    entry(
        "childAuthorityAt",
        E::ProcessState,
        structured::CHILD_AUTHORITY_AT,
    ),
    entry("leaseReturn", E::Authority, structured::LEASE_RETURN),
    entry("leaseState", E::ProcessState, structured::LEASE_STATE),
    entry(
        "leaseTemporaryFootprints",
        E::Authority,
        structured::LEASE_TEMPORARY_FOOTPRINTS,
    ),
    entry(
        "footprintRelease",
        E::Authority,
        structured::FOOTPRINT_RELEASE,
    ),
    entry(
        "regionWholeFootprint",
        E::Authority,
        structured::REGION_WHOLE_FOOTPRINT,
    ),
    entry(
        "sharedStorageFootprint",
        E::Authority,
        structured::SHARED_STORAGE_FOOTPRINT,
    ),
    entry(
        "leasesSnapshot",
        E::Diagnostics,
        structured::LEASES_SNAPSHOT,
    ),
    entry(
        "scopesSnapshot",
        E::Diagnostics,
        structured::SCOPES_SNAPSHOT,
    ),
    entry("regionGrants", E::ProcessState, structured::REGION_GRANTS),
    entry(
        "arrayAsReadOnlyCopy",
        E::ManagedReadWrite,
        structured::ARRAY_AS_READ_ONLY_COPY,
    ),
    // WS-F3.6: a sequential lending's invocations arrive at `#leaseGranted` (ADR-018 B.7, I).
    entry(
        "callbackLeaseGranted",
        E::Suspension,
        structured::CALLBACK_LEASE_GRANTED,
    ),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_joins_the_registry_after_the_kernel_table() {
        let mut names: Vec<&str> = PRIMITIVES.iter().map(|e| e.name).collect();
        let kernel: Vec<&str> = mt_interp::primitives::PRIMITIVES
            .iter()
            .map(|e| e.name)
            .collect();
        for name in &names {
            assert!(
                !kernel.contains(name),
                "{name} is also a kernel primitive (a later table may not redefine one)"
            );
        }
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), PRIMITIVES.len(), "no duplicate names");
        // 39 since M3, the 19 rows of structured execution (ADR-018 J) since M4.0,
        // `callbackLeaseGranted` since WS-F3.6, `scopedResultState` since the scoped results
        // observed per fork (E.7 as amended), and `actorDefaultMailboxCapacity` since slice A14.
        assert_eq!(PRIMITIVES.len(), 61);
        let registry =
            mt_interp::PrimitiveRegistry::with(&[mt_interp::primitives::PRIMITIVES, PRIMITIVES]);
        assert_eq!(registry.len(), kernel.len() + PRIMITIVES.len());
        for entry in PRIMITIVES {
            let index = registry
                .lookup(entry.name.as_bytes())
                .unwrap_or_else(|| panic!("{} is in the registry", entry.name));
            assert_eq!(registry.entry(index).effect, entry.effect);
        }
    }

    #[test]
    fn the_structured_rows_fail_into_their_method_bodies() {
        // ADR-018 A.6, N: slice M4.0 registers the rows of J, each answering `Fail` until its
        // stream lands, so a corpus method's body runs and says so. The rows a stream has
        // implemented fail here on the receiver's kind (a null receiver), except the diagnostics
        // row of WS-F3, which answers for any receiver and is exercised by the kernel tests. The
        // 39 rows of M3 and slice A14's `actorDefaultMailboxCapacity` come first.
        let structured = &PRIMITIVES[40..];
        assert_eq!(structured.first().map(|e| e.name), Some("scopeRun"));
        assert_eq!(
            structured.last().map(|e| e.name),
            Some("callbackLeaseGranted")
        );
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
        // A filled row fails for this malformed receiver as well; a diagnostics row never fails
        // and answers its listing (`leasesSnapshot`, WS-A6; `scopesSnapshot`, WS-F3), so it is not
        // asked here.
        for entry in structured
            .iter()
            .filter(|e| e.name != "leasesSnapshot" && e.name != "scopesSnapshot")
        {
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
    }
}
