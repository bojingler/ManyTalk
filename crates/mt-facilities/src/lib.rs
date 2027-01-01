//! The concurrency facilities as primitives over heap objects (ADR-011 C, E, F): shared storage
//! as versioned cells behind one access barrier (§4.14), transfer units and endpoints
//! (§4.17–4.20), future observation and `awaitOutcome` (§9), the cancellation capability
//! (§8.11), the preliminary shareability assessment of Companion §5, and the trusted failure
//! encoder with its typed and descriptive delivery (§19.11); the actor primitives of ADR-017
//! (`actors`); and since slice M4.0 the rows of structured execution of ADR-018 J
//! (`structured`), each failing into its method body until its stream lands. Slice M5.0 (ADR-019
//! A.5, A.7, O; §4.14.2, §4.14.5, §16) routes `sharedAt` and `sharedAtPut` through the access mode
//! (`mt_authority::AccessMode`, `Plain` in ordinary execution: unchanged behaviour) and registers
//! the waiting forms `sharedAwaitAt` and `sharedAwaitAtPut` and the shared-region rows
//! `sharedRegionCreate` and `sharedRegionControl`, failing into their bodies until WS-A9.2 and
//! WS-A9.4 filled them;
//! every row carries its transaction class (`PrimitiveEntry::tx`, H.2). Since slice WS-T1.2 the
//! rows of `sharedAt` and `sharedAtPut` carry their attempt instantiations (TL2 inside a
//! transaction, D.3–D.4) as `fun_in_attempt`, and since WS-A9.2b so do the waiting forms (I.3:
//! performed in the attempt's view, `AccessSuspended` under the at-once rule, or a retry that
//! waits at its retry point, the wait [`install`] installs).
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
mod carry;
mod children;
mod endpoints;
mod events;
pub mod failure;
mod futures;
mod offer_wait;
mod offers;
mod projection;
mod structured;
mod support;
mod tasks;

mod assess;
mod shared;
mod transfer;

use mt_bytecode::EffectCategory as E;
use mt_interp::primitives::{EscapeClass, PrimFn};
pub use mt_interp::primitives::{PrimCall, PrimResult, PrimitiveEntry};
use mt_interp::transactions::InAttempt;
use mt_interp::{Interpreter, TxClass, channels};

/// Installs the facilities' half of settlement into `interp` (ADR-011 F.2, C.3): the trusted
/// encoder that turns a child's unhandled exception into the `FailureDescription` its handle
/// publishes. Called where the primitive registry is assembled (`manytalk`, the kernel-image
/// tests); without it settlement falls back to the slice-1 stand-in (the exception's class).
/// Since slice WS-A9.2b it also installs the wait at a transaction's retry point for the grants
/// that suspended a waiting access inside its attempt (ADR-019 I.3; `shared::retry_wait` as the
/// interpreter's `transactions::RetryWaitHook`).
pub fn install(interp: &mut Interpreter) {
    interp.set_failure_encoder(failure::encode_for_publication);
    interp.set_retry_wait(shared::retry_wait);
}

const fn entry(name: &'static str, effect: E, fun: PrimFn) -> PrimitiveEntry {
    PrimitiveEntry::new(name, effect, fun)
}

/// A row of one of ADR-019 H.2's exceptions to its category's transaction class.
const fn entry_tx(name: &'static str, effect: E, tx: TxClass, fun: PrimFn) -> PrimitiveEntry {
    PrimitiveEntry::classified(name, effect, tx, fun)
}

/// The facility primitives (ADR-011 C.4), in `corpus/PRIMITIVES.md` order. The names are the
/// `<primitive: #name>` symbols of the corpus; the effects are those of §30.1, the transaction
/// classes those of ADR-019 H.2 (the category's, or the exception the row names).
pub static PRIMITIVES: &[PrimitiveEntry] = &[
    // Shared storage (§4.14; ADR-011 E)
    // ADR-037 B.2 (slice WS-Y3b): a handover — the initial value fills cells every holder of
    // the storage reads.
    entry_tx(
        "sharedStorageCreate",
        E::ManagedReadWrite,
        TxClass::Forbidden,
        shared::storage_create,
    )
    .escape(EscapeClass::Handover),
    // Inside an attempt the cells go through TL2 (ADR-019 D.3–D.4; slice WS-T1.2): the
    // attempt's instantiations read in its view and buffer the write for its commit.
    entry("sharedAt", E::ManagedReadWrite, shared::at)
        .in_attempt(shared::at_in::<InAttempt>)
        .safe(),
    entry("sharedAtPut", E::ManagedReadWrite, shared::at_put)
        .in_attempt(shared::at_put_in::<InAttempt>)
        .escape(EscapeClass::EscapeArgs),
    // The waiting forms (ADR-019 I.2–I.3; WS-A9.2). Inside an attempt they never wait in it:
    // performed in the attempt's view when nothing suspends them, else the at-once rule, else a
    // retry that waits at the retry point (I.3, WS-A9.2b).
    entry_tx(
        "sharedAwaitAt",
        E::Suspension,
        TxClass::Transactional,
        shared::await_at,
    )
    .in_attempt(shared::await_at_in::<InAttempt>),
    entry_tx(
        "sharedAwaitAtPut",
        E::Suspension,
        TxClass::Transactional,
        shared::await_at_put,
    )
    .in_attempt(shared::await_at_put_in::<InAttempt>),
    entry("sharedReadOnly", E::ManagedReadWrite, shared::read_only),
    entry("sharedSize", E::ImmutableRead, shared::size).safe(),
    entry("sharedMode", E::ImmutableRead, shared::mode).safe(),
    entry(
        "sharedControlReference",
        E::ManagedReadWrite,
        shared::control_reference,
    )
    .safe(),
    // A process's events (slice WS-K89; ADR-011 B.1, C.4 as amended): watched cells, the event
    // count and the wait for an event or a deadline, each forbidden inside a transaction.
    entry_tx(
        "sharedWatchCell",
        E::ProcessState,
        TxClass::Forbidden,
        events::watch_cell,
    ),
    entry_tx(
        "sharedUnwatchCell",
        E::ProcessState,
        TxClass::Forbidden,
        events::unwatch_cell,
    ),
    entry_tx(
        "processUnwatchAll",
        E::ProcessState,
        TxClass::Forbidden,
        events::unwatch_all,
    ),
    entry_tx(
        "processEventCount",
        E::ProcessState,
        TxClass::Forbidden,
        events::event_count,
    )
    .safe(),
    entry_tx(
        "processAwaitEvent",
        E::Suspension,
        TxClass::Forbidden,
        events::await_event,
    )
    .safe(),
    // Low space (ADR-032 E.11.4 part 2, E.11.10; slice WS-LS2): the watcher's wait for a signal,
    // the registration of a process's events with the level changes, and their count.
    entry_tx(
        "lowSpaceAwait",
        E::Suspension,
        TxClass::Forbidden,
        events::await_low_space,
    ),
    entry_tx(
        "lowSpaceWatch",
        E::ProcessState,
        TxClass::Forbidden,
        events::watch_low_space,
    ),
    entry_tx(
        "lowSpaceUnwatch",
        E::ProcessState,
        TxClass::Forbidden,
        events::unwatch_low_space,
    ),
    entry("lowSpaceChanges", E::Diagnostics, events::low_space_changes),
    // Transfer units (§4.17)
    entry("transferUnitDefine", E::Authority, transfer::unit_define),
    entry("transferUnitUnseal", E::Authority, transfer::unit_unseal),
    // The argument by which a message hands a unit over (§15.11.2): making one changes no authority, and its
    // state is a lifecycle observation as `transferState` is.
    entry(
        "transferArgumentCreate",
        E::ManagedReadWrite,
        transfer::argument_create,
    ),
    entry(
        "transferArgumentPart",
        E::ManagedReadWrite,
        transfer::argument_part,
    ),
    entry_tx(
        "transferArgumentIsAccepted",
        E::ProcessState,
        TxClass::Forbidden,
        transfer::argument_is_accepted,
    ),
    // Future observation (§9.2–9.3, §9.8; ADR-011 F.3)
    // ADR-019: a lifecycle observation of another execution (H.2).
    entry_tx(
        "futureState",
        E::ProcessState,
        TxClass::Forbidden,
        futures::future_state,
    )
    .safe(),
    entry("futureValue", E::Suspension, futures::future_value).safe(),
    // Slice WS-K89: a settlement that signals the watching process (forbidden in a transaction,
    // as the lifecycle observations are).
    entry_tx(
        "futureWatch",
        E::ProcessState,
        TxClass::Forbidden,
        futures::future_watch,
    ),
    entry("futureException", E::Suspension, futures::future_exception),
    entry(
        "futureAwaitOutcome",
        E::Suspension,
        futures::future_await_outcome,
    ),
    // Restart offers (§19.12.9; ADR-041 M): the wait for one, and the two ways to end it, forbidden
    // inside a transaction; and the description that a live offer holds.
    entry("offerAwait", E::Suspension, offer_wait::offer_await),
    entry(
        "offerDescription",
        E::ProcessState,
        channels::live_offer_description,
    ),
    entry_tx(
        "offerAnswer",
        E::ProcessState,
        TxClass::Forbidden,
        channels::offer_answer,
    ),
    entry_tx(
        "offerDecline",
        E::ProcessState,
        TxClass::Forbidden,
        channels::offer_decline,
    ),
    // The cancellation capability (§8.11.4–8.11.5) and the scheduling permission (§8.11.6)
    entry("taskCancellation", E::Authority, tasks::task_cancellation),
    // ADR-019: a lifecycle observation of another execution (H.2).
    entry_tx(
        "taskPriority",
        E::ProcessState,
        TxClass::Forbidden,
        tasks::task_priority,
    ),
    // ADR-019: process control of another execution (H.2).
    entry_tx(
        "taskSetPriority",
        E::ProcessState,
        TxClass::Forbidden,
        tasks::task_set_priority,
    ),
    // ADR-019: the cancellation of an external activity (H.2).
    entry_tx(
        "cancellationCancel",
        E::ProcessState,
        TxClass::Forbidden,
        tasks::cancellation_cancel,
    ),
    // ADR-019: a lifecycle observation of another execution (H.2).
    entry_tx(
        "cancellationIsActive",
        E::ProcessState,
        TxClass::Forbidden,
        tasks::cancellation_is_active,
    ),
    // ADR-019: a lifecycle observation of another execution (H.2).
    entry_tx(
        "cancellationIsRequested",
        E::ProcessState,
        TxClass::Forbidden,
        tasks::cancellation_is_requested,
    ),
    // Transfer-result endpoints (§4.18–4.20)
    entry(
        "transferReceiverCreate",
        E::Authority,
        endpoints::receiver_create,
    ),
    // ADR-019: a lifecycle observation of another execution (H.2).
    entry_tx(
        "transferState",
        E::ProcessState,
        TxClass::Forbidden,
        endpoints::state,
    )
    .safe(),
    entry("transferClaim", E::Suspension, endpoints::claim),
    entry("endpointAwaitOffer", E::Suspension, endpoints::await_offer),
    entry("transferAbandon", E::Authority, endpoints::abandon),
    // An observation of authority, transactional (§4.19.2, §4.17.5), as the two queries on a region are.
    entry("transferRegion", E::ManagedReadWrite, endpoints::region),
    // ADR-019: transfer publication (H.2, H.3).
    entry_tx(
        "transferResultCreate",
        E::ManagedReadWrite,
        TxClass::Forbidden,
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
    // ADR-037 B.2, G (slice WS-Y3b): a handover — its spec and the spawner's bindings escape.
    entry("actorSpawn", E::IndependentCreation, actors::SPAWN).escape(EscapeClass::Handover),
    // The creations that answer a handle for the initialization (§15.12.1), handovers alike.
    entry(
        "actorCreateWith",
        E::IndependentCreation,
        actors::CREATE_WITH,
    )
    .escape(EscapeClass::Handover),
    entry(
        "actorCreateFrom",
        E::IndependentCreation,
        actors::CREATE_FROM,
    )
    .escape(EscapeClass::Handover),
    entry("actorSend", E::IndependentCreation, actors::SEND).escape(EscapeClass::EscapeArgs),
    // ADR-037 B.2 (slice WS-Y3b): a handover — the drained requests' failure description and the
    // reports it allocates go to other processes.
    entry("actorClose", E::Authority, actors::CLOSE).escape(EscapeClass::Handover),
    // ADR-019: a lifecycle observation of another execution (H.2).
    entry_tx(
        "actorState",
        E::ProcessState,
        TxClass::Forbidden,
        actors::STATE,
    )
    .safe(),
    entry("actorName", E::ImmutableRead, actors::NAME).safe(),
    entry(
        "actorControlReference",
        E::ProcessState,
        actors::CONTROL_REFERENCE,
    )
    .safe(),
    entry("actorCurrent", E::ProcessState, actors::CURRENT).safe(),
    // ADR-019: the turn's own control (H.2).
    entry_tx(
        "actorCurrentControl",
        E::Authority,
        TxClass::Transactional,
        actors::CURRENT_CONTROL,
    ),
    // ADR-019: a turn never begins inside an attempt (H.2).
    entry_tx(
        "actorMessageRun",
        E::Unclassified,
        TxClass::Forbidden,
        actors::MESSAGE_RUN,
    )
    .safe(),
    entry("actorsSnapshot", E::Diagnostics, actors::SNAPSHOT).safe(),
    // Slice WS-MV3b: §13.3's declared initialization environment, from the init turn; a turn
    // never begins inside an attempt, and its environment is no attempt's to roll back.
    entry_tx(
        "actorDeclareEnvironment",
        E::Authority,
        TxClass::Forbidden,
        actors::DECLARE_ENVIRONMENT,
    ),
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
    // ADR-037 B.2, G (slice WS-Y3b): a handover — its blocks and the owner's bindings escape.
    entry("scopeFork", E::Authority, structured::SCOPE_FORK).escape(EscapeClass::Handover),
    entry("scopeJoin", E::Suspension, structured::SCOPE_JOIN),
    // 0.10.0 (§10.5): the owner's cancellation of its own scope.
    entry("scopeCancel", E::Authority, structured::SCOPE_CANCEL),
    // D246 (§10.3): the owner's wait for the next settled child, and what makes the scope keep them.
    entry(
        "scopeKeepSettled",
        E::Authority,
        structured::SCOPE_KEEP_SETTLED,
    ),
    entry(
        "scopeNextSettled",
        E::Suspension,
        structured::SCOPE_NEXT_SETTLED,
    ),
    // ADR-019: a lifecycle observation (H.2).
    entry_tx(
        "scopeState",
        E::ProcessState,
        TxClass::Forbidden,
        structured::SCOPE_STATE,
    ),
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
    // ADR-019: a lifecycle observation (H.2).
    entry_tx(
        "scopedResultState",
        E::ProcessState,
        TxClass::Forbidden,
        structured::SCOPED_RESULT_STATE,
    ),
    // ADR-020 H.1, O (slice WS-F4.1): transaction-compatible inside an attempt, where its
    // attempt function admits a family of closed children (`#collectTransfer` stays refused with
    // §11.9.6's message, H.7).
    entry_tx(
        "collectionRun",
        E::Suspension,
        TxClass::Transactional,
        structured::COLLECTION_RUN,
    )
    .in_attempt(mt_interp::families::prim_collection_run_in_attempt),
    // ADR-020 H.1, O as above: a reduction's nodes are members established in postorder.
    entry_tx(
        "reductionRun",
        E::Suspension,
        TxClass::Transactional,
        structured::REDUCTION_RUN,
    )
    .in_attempt(mt_interp::families::prim_reduction_run_in_attempt),
    entry(
        "childAuthorityAt",
        E::ProcessState,
        structured::CHILD_AUTHORITY_AT,
    ),
    // §4.16.1, §4.11.5: every explicit return inside a transaction is refused before effect — of an
    // ordinary lease and a transaction-local one, a returned one too — by the gate, as ADR-019
    // H.3 has it (its category's class; ADR-020 H.7 as amended).
    entry("leaseReturn", E::Authority, structured::LEASE_RETURN),
    // ADR-019: a lifecycle observation of a grant (H.2).
    entry_tx(
        "leaseState",
        E::ProcessState,
        TxClass::Forbidden,
        structured::LEASE_STATE,
    ),
    // ADR-019 H.2, H.3; ADR-020 H.5, O (slice WS-A10.2): transaction-compatible through
    // collections — over a lease of the current transaction only (D35, question 8), refused over
    // an ordinary lease in the attempt function. The last `Staged` row: the class is unused now.
    entry_tx(
        "leaseTemporaryFootprints",
        E::Authority,
        TxClass::Transactional,
        structured::LEASE_TEMPORARY_FOOTPRINTS,
    )
    .in_attempt(mt_interp::primitives::lease_temporary_footprints_in_attempt),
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
    // The ranges of a shared storage (§4.14.1), beside a region's: forbidden in a transaction, but
    // for the observation.
    entry(
        "sharedStorageRegisterRange",
        E::Authority,
        structured::SHARED_STORAGE_REGISTER_RANGE,
    ),
    entry(
        "sharedStorageRegisterDisjointRanges",
        E::Authority,
        structured::SHARED_STORAGE_REGISTER_DISJOINT_RANGES,
    ),
    entry(
        "sharedStorageUnregister",
        E::Authority,
        structured::SHARED_STORAGE_UNREGISTER,
    ),
    entry(
        "sharedStorageRegisteredFootprints",
        E::ManagedReadWrite,
        structured::SHARED_STORAGE_REGISTERED_FOOTPRINTS,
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
    // ADR-019: a lifecycle observation of grants (H.2).
    entry_tx(
        "regionGrants",
        E::ProcessState,
        TxClass::Forbidden,
        structured::REGION_GRANTS,
    ),
    entry(
        "arrayRegionAt",
        E::ManagedReadWrite,
        structured::ARRAY_REGION_AT,
    ),
    entry(
        "arrayAsReadOnlyCopy",
        E::ManagedReadWrite,
        structured::ARRAY_AS_READ_ONLY_COPY,
    )
    .safe(),
    // WS-F3.6: a sequential lending's invocations arrive at `#leaseGranted` (ADR-018 B.7, I).
    // ADR-020 H.1, O (slice WS-F4.1): transactional for a family member, whose corpus entry sends
    // it inside its attempt; refused elsewhere inside an attempt, as the category's class was.
    entry_tx(
        "callbackLeaseGranted",
        E::Suspension,
        TxClass::Transactional,
        structured::CALLBACK_LEASE_GRANTED,
    )
    .in_attempt(mt_interp::families::prim_callback_lease_granted_in_attempt),
    // Shared regions of ordinary objects (§4.14.5; ADR-019 J, O): implemented beside the
    // ownership primitives (declared by slice M5.0, filled by WS-A9.4). Creation is forbidden in
    // a transaction (the category's class), the control is not.
    entry(
        "sharedRegionCreate",
        E::Authority,
        mt_interp::primitives::shared_region_create,
    ),
    entry(
        "sharedRegionControl",
        E::ProcessState,
        mt_interp::primitives::shared_region_control,
    ),
    // Slice WS-MV6 (ADR-017's amendment "an actor's protocol"; ADR-035 K.4 item 6, D143): the
    // turn's selector, read before the behaviour's method runs so that a service refuses a turn
    // outside its protocol. Last, so that no other row's index moves; a turn never begins inside
    // an attempt.
    entry(
        "actorMessageSelector",
        E::ImmutableRead,
        actors::MESSAGE_SELECTOR,
    )
    .safe(),
    // Who sent the running turn's message, as the sender's process had it bound (ADR-017's note of
    // 2027-01-01). Last, for the same reason.
    entry(
        "actorSenderBinding",
        E::ImmutableRead,
        actors::SENDER_BINDING,
    )
    .safe(),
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
        // observed per fork (E.7 as amended), `actorDefaultMailboxCapacity` since slice A14, and
        // the four rows of shared storage's waiting forms and shared regions since slice M5.0
        // (ADR-019 O), since slice WS-MV6 `actorMessageSelector`, the turn's selector, and since
        // slice WS-K89 the six rows of a process's events (ADR-011's amendment): `futureWatch`,
        // `sharedWatchCell`, `sharedUnwatchCell`, `processUnwatchAll`, `processEventCount`,
        // `processAwaitEvent`, and since slice WS-LS2 the four rows of low space (ADR-032 E.11.4
        // part 2, E.11.10): `lowSpaceAwait`, `lowSpaceWatch`, `lowSpaceUnwatch`,
        // `lowSpaceChanges`, `scopeCancel`, a scope's cancellation by its owner (§10.5), the
        // four rows of restart offers (§19.12.9), the four of a shared storage's ranges
        // (§4.14.1), the two of a scope's next settled child (§10.3), `actorSenderBinding`, and
        // `transferRegion` and `arrayRegionAt`, the region of a received unit (§4.17.5), and the
        // three rows of a transfer argument (§15.11.2); and the two creations of §15.12.1.
        assert_eq!(PRIMITIVES.len(), 97);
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

    /// What a transaction refuses for an effect that could not be undone, and what it refuses for an answer
    /// that it could not keep consistent (`PrimitiveEntry::outlasts_a_rollback`): the refusal says the
    /// one or the other, and where the operation belongs instead.
    #[test]
    fn the_lasting_effects_are_rows_that_a_transaction_refuses() {
        use mt_interp::primitives::LASTING_EFFECTS;
        let registry =
            mt_interp::PrimitiveRegistry::with(&[mt_interp::primitives::PRIMITIVES, PRIMITIVES]);
        let row = |name: &str| {
            let index = registry.lookup(name.as_bytes());
            registry.entry(index.unwrap_or_else(|| panic!("no primitive {name}")))
        };
        for name in LASTING_EFFECTS {
            assert_eq!(row(name).tx, mt_interp::TxClass::Forbidden, "{name}");
            assert!(row(name).outlasts_a_rollback(), "{name}");
        }
        for (name, lasting) in [
            ("childCreate", true),
            ("actorSend", true),
            ("classDefine", true),
            ("compilerEvaluate", false),
            ("clockWallMillis", false),
            ("clockSleepMillis", false),
            ("entropyBytes", false),
            ("fileRead", false),
            ("futureValue", false),
            ("futureState", false),
            ("sharedStorageCreate", false),
        ] {
            assert_eq!(row(name).tx, mt_interp::TxClass::Forbidden, "{name}");
            assert_eq!(row(name).outlasts_a_rollback(), lasting, "{name}");
        }
    }

    #[test]
    fn the_structured_rows_fail_into_their_method_bodies() {
        // ADR-018 A.6, N: slice M4.0 registers the rows of J, each answering `Fail` until its
        // stream lands, so a corpus method's body runs and says so. The rows a stream has
        // implemented fail here on the receiver's kind (a null receiver), except the diagnostics
        // row of WS-F3, which answers for any receiver and is exercised by the kernel tests. The
        // 39 rows of M3, slice A14's `actorDefaultMailboxCapacity` and M5.0's waiting forms come
        // first, M5.0's shared-region rows after. The four rows of a shared storage's ranges
        // (§4.14.1) lie among them, the two of the next settled child (§10.3), and `arrayRegionAt`
        // (§11.9.3).
        let position = |name: &str| PRIMITIVES.iter().position(|e| e.name == name).unwrap();
        let structured = &PRIMITIVES[position("scopeRun")..=position("callbackLeaseGranted")];
        assert_eq!(structured.len(), 29);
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

    #[test]
    fn the_rows_of_transactions_fail_into_their_bodies_and_carry_their_classes() {
        // ADR-019 A.7, H.2, O (slice M5.0): the waiting forms and the shared-region rows are
        // registered failing into their method bodies; the facilities' rows carry the classes
        // of H.2's table, the category's or the exception it lists; four rows have a second
        // function, `sharedAt`'s and `sharedAtPut`'s attempt instantiations over TL2 (slice
        // WS-T1.2) and the waiting forms' in-attempt form (I.3, slice WS-A9.2b).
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
        for name in [
            "sharedAwaitAt",
            "sharedAwaitAtPut",
            "sharedRegionCreate",
            "sharedRegionControl",
        ] {
            let entry = PRIMITIVES.iter().find(|e| e.name == name).unwrap();
            let call = PrimCall {
                name,
                method_slot: 0,
                selector_slot: 0,
                base: 1,
                arity: 0,
            };
            assert_eq!(
                (entry.fun)(&mut interp, &mut heap, &mut process, &call),
                Ok(PrimResult::Fail),
                "{name} fails into its body"
            );
        }
        let class = |name: &str| PRIMITIVES.iter().find(|e| e.name == name).unwrap().tx;
        assert_eq!(class("sharedAwaitAt"), TxClass::Transactional);
        assert_eq!(class("sharedRegionCreate"), TxClass::Forbidden);
        assert_eq!(class("sharedRegionControl"), TxClass::Transactional);
        // ADR-020 H.1, O (slice WS-F4.1): the collections and reductions are transaction-compatible.
        assert_eq!(class("collectionRun"), TxClass::Transactional);
        assert_eq!(class("callbackLeaseGranted"), TxClass::Transactional);
        assert_eq!(class("leaseTemporaryFootprints"), TxClass::Transactional);
        assert_eq!(class("leaseReturn"), TxClass::Forbidden, "the category's");
        assert_eq!(class("actorCurrentControl"), TxClass::Transactional);
        assert_eq!(class("actorMessageRun"), TxClass::Forbidden);
        assert_eq!(class("futureState"), TxClass::Forbidden);
        assert_eq!(class("futureValue"), TxClass::Forbidden, "the category's");
        let with_second: Vec<&str> = PRIMITIVES
            .iter()
            .filter(|e| e.fun_in_attempt.is_some())
            .map(|e| e.name)
            .collect();
        // ADR-020 A.6, H.1 (slices M6.0, WS-F4.1): `collectionRun` and `reductionRun` admit a
        // family inside an attempt, `callbackLeaseGranted` passes a member's start there; H.5
        // (slice WS-A10.2): `leaseTemporaryFootprints` describes the transaction's own leases
        // only.
        assert_eq!(
            with_second,
            [
                "sharedAt",
                "sharedAtPut",
                "sharedAwaitAt",
                "sharedAwaitAtPut",
                "collectionRun",
                "reductionRun",
                "leaseTemporaryFootprints",
                "callbackLeaseGranted"
            ]
        );
        assert_eq!(class("reductionRun"), TxClass::Transactional);
        // The attempt instantiations fail into their bodies on a malformed receiver too; without
        // an attempt record the collections' attempt functions are their ordinary ones.
        for name in [
            "sharedAwaitAt",
            "sharedAwaitAtPut",
            "collectionRun",
            "reductionRun",
        ] {
            let entry = PRIMITIVES.iter().find(|e| e.name == name).unwrap();
            let call = PrimCall {
                name,
                method_slot: 0,
                selector_slot: 0,
                base: 1,
                arity: 0,
            };
            let in_attempt = entry.fun_in_attempt.expect("the in-attempt form");
            assert_eq!(
                in_attempt(&mut interp, &mut heap, &mut process, &call),
                Ok(PrimResult::Fail),
                "{name} in an attempt fails into its body"
            );
        }
    }
}
