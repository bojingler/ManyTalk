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
//!   attempts since WS-T1.1; since WS-T1.3 `transactionIsActive` answers whether the process
//!   runs in an attempt, `afterCommit` registers a deferred block inside one (its
//!   `fun_in_attempt`; outside one the method body evaluates the block at once) and
//!   `attemptsSnapshot` answers `RuntimeDiagnostics attempts` (ADR-019 B.1, H.4, N).
//! - [`install`]: sets the hooks ([`HOOKS`]). WS-T1.1 gave them interim bodies; slice WS-X1.1
//!   wrote the final ones in [`export`]: the reservation with its reuse rule, the export through
//!   the trusted encoder with `Recipient::AbortBoundary` — no reference into the attempt's
//!   chunks, values copied out, every allocation outside them —, the reconstruction (typed, or a
//!   `TransactionFailure` with its `origin`), and the delivery of the reserved failure under
//!   exhaustion without allocating (ADR-019 L.3–L.7).
//!
//! # Slice M6.0 (ADR-020 A.6–A.7, O)
//!
//! - [`PRIMITIVES`] registers `atomicNestedRun` (`Transaction class >> privateAtomicNested:`),
//!   `Transactional`; slice M6.0's row failed into its method body, and since WS-T3.1 it opens a
//!   layer inside a transaction and is `atomicRun`'s entry outside one (G), the layer's
//!   reservation secured by [`export::reserve_failure`] with `ReservationSite::NestedEntry`.
//! - [`HOOKS`]' two new signatures (F.5): [`export::reserve_failure`] answers the reservation it
//!   secured for the boundary its `mt_interp::ReservationSite` names instead of writing
//!   `Process.reserved_failure` — `atomicRun`'s entry keeps it there as before —, and
//!   [`export::reconstruct`] takes the reservation it spends. The bodies changed with the
//!   signatures only.
//!
//! # Slice WS-X2.1 (ADR-020 F.2, F.5, F.6, G.4)
//!
//! The hooks' bodies place a closed child's failure where it belongs after the child's abort
//! (§19.9): a layer's reservation in the enclosing label's chunks, an export at a layer's or a
//! member's boundary in the worker's current allocation frame (the enclosing label, the member's
//! report label), a member's recipient receiving in the invoker's domain, a reconstruction after a
//! layer's discard in the enclosing label; and the reservation is armed only when
//! [`export::reconstruct`] delivers it, with the `mt_interp::Arming` [`export::export`] answered.
//!
//! # TESSERA's slice tessera-hood-tx-float (ADR-T01 F row H2; TESSERA's decision T11)
//!
//! [`PRIMITIVES`] registers `transactionWrittenObjects` (`Transaction class >> writtenObjects`),
//! process state and transactional: the distinct objects the running attempt has written, read
//! from its undo log and redo buffer (`mt_interp::transactions::prim_transaction_written_objects`),
//! an empty Array outside a transaction.
//!
//! # TESSERA's slice tessera-hood-steplimit (ADR-T01 F row H3; ADR-019 B.12 as amended)
//!
//! [`PRIMITIVES`] registers `transactionStepLimit` (`Transaction class >> stepLimit: aCount
//! during: aBlock`), process state and transactional: `aBlock` evaluated with at most `aCount`
//! further steps of the attempt's process, whose attempt ends at the limit with the reserved
//! `TransactionFailure` (reason `#stepLimit`, `mt_ledger::Reason::StepLimit`), delivered by
//! [`export::reconstruct`] as F.6's exhaustion is; outside a transaction's attempt the row fails
//! into its body (`mt_interp::transactions::prim_transaction_step_limit`).
//!
//! # TESSERA's slice tessera-hood-stepcharge (ADR-T01 F row H3, second part; T47)
//!
//! `transactionStepLimit` also serves `stepLimit: aCount key: aKey during: aBlock`, a meter only
//! the key's holder pauses or charges, and [`PRIMITIVES`] registers `transactionStepPause` and
//! `transactionStepResume` (`uncounted: aBlock key: aKey`'s bracket: the live meters carrying the
//! key count none of the block's steps) and `transactionStepCharge` (`chargeSteps: aCount key:
//! aKey`: a count of further steps, which ends the attempt at the charge when it reaches a limit),
//! process state and transactional (ADR-019 B.12 as amended again).
//!
//! `transactionAllocationLimit` and `transactionLimitsRead` (`allocationLimit: aByteCount during: aBlock`
//! and its form with a key) are the same for what the process allocates (B.12's amendment "a limit on
//! what a run allocates"), ending with the reason `#allocationLimit`.
//!
//! # TESSERA's slice tessera-hood-readset (ADR-T01 F row H14; ADR-019 B.3 and C.12 as amended)
//!
//! [`PRIMITIVES`] registers `transactionRecordReads` (`Transaction class >> recordReads`: from
//! now until the attempt ends, the attempt records the distinct objects of owner-only storage its
//! code reads) and `transactionReadObjects` (`Transaction class >> readObjects`: those objects,
//! each once, in the order of their first read), process state and transactional
//! (`mt_interp::transactions::prim_transaction_record_reads`,
//! `mt_interp::transactions::prim_transaction_read_objects`); outside a transaction's attempt
//! the one answers nil and the other an empty Array.
//!
//! # Slice NF1 (§18.5; ADR-040 F.1, F.7)
//!
//! [`transfer::extract`]: what a handler completion carries out of a transaction that the handler
//! has entered, or the choice of a restart out of one that it lies outside of, made fit to leave it
//! before anything unwinds.
//!
//! The acceptor loop, witnesses and closed children are built by M6's round-1 streams (§20,
//! ADR-006 "Closed children", ADR-020): the families in `mt_interp::families`, the layers in
//! `mt_interp::transactions`.

use mt_bytecode::EffectCategory as E;
use mt_interp::transactions;
use mt_interp::{Interpreter, PrimitiveEntry, TxHooks};

pub mod export;
pub mod transfer;

/// The hooks [`install`] sets (ADR-019 A.6): [`export::reserve_failure`], [`export::export`],
/// [`export::reconstruct`], [`export::value_lost`] and [`transfer::extract`].
pub const HOOKS: TxHooks = TxHooks {
    reserve_failure: export::reserve_failure,
    export: export::export,
    reconstruct: export::reconstruct,
    value_lost: export::value_lost,
    extract: transfer::extract,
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
    )
    .safe(),
    // Outside an attempt the row fails into its body, which evaluates the block at once; inside
    // one its attempt instantiation registers the block (ADR-019 H.4, C.1).
    PrimitiveEntry::new(
        "afterCommit",
        E::ProcessState,
        transactions::prim_after_commit,
    )
    .in_attempt(transactions::prim_after_commit_in_attempt),
    PrimitiveEntry::new(
        "attemptsSnapshot",
        E::Diagnostics,
        transactions::prim_attempts_snapshot,
    )
    .safe(),
    // ADR-020 O, A.7 (slice M6.0): `Transaction atomicNested:`'s primitive — a layer of the
    // attempt inside a transaction, `atomicRun`'s entry outside one (G; WS-T3.1).
    PrimitiveEntry::new(
        "atomicNestedRun",
        E::ProcessState,
        transactions::prim_atomic_nested_run,
    ),
    // ADR-020 J.2, N.1 (slice WS-F4.2): the session's speculation window, a diagnostic.
    PrimitiveEntry::new(
        "speculationWindow",
        E::Diagnostics,
        transactions::prim_speculation_window,
    ),
    // ADR-T01 F row H2 (T11; slice tessera-hood-tx-float): the running attempt's written
    // objects, read from its undo log and redo buffer; process state, so transactional and a
    // guard inside a speculative attempt.
    PrimitiveEntry::new(
        "transactionWrittenObjects",
        E::ProcessState,
        transactions::prim_transaction_written_objects,
    ),
    // ADR-T01 F row H3, ADR-019 B.12 as amended (slice tessera-hood-steplimit): a step limit
    // inside the running attempt; process state, so transactional and a guard inside a
    // speculative attempt. Outside a transaction's attempt it fails into its body, which signals.
    PrimitiveEntry::new(
        "transactionStepLimit",
        E::ProcessState,
        transactions::prim_transaction_step_limit,
    ),
    // ADR-T01 F row H3, ADR-019 B.12 as amended again (T47; slice tessera-hood-stepcharge): the
    // pause's beginning and end — `uncounted:key:`'s bracket — and the charge of a keyed meter;
    // process state, so transactional and guards inside a speculative attempt. Outside a
    // transaction's attempt they answer nil and change nothing.
    PrimitiveEntry::new(
        "transactionStepPause",
        E::ProcessState,
        transactions::prim_transaction_step_pause,
    ),
    PrimitiveEntry::new(
        "transactionStepResume",
        E::ProcessState,
        transactions::prim_transaction_step_resume,
    ),
    PrimitiveEntry::new(
        "transactionStepCharge",
        E::ProcessState,
        transactions::prim_transaction_step_charge,
    ),
    // ADR-019 B.12's amendment "a limit on what a run allocates": a limit of words inside the running
    // attempt, and the look at the limits in force where its block has ended; process state, so
    // transactional and guards inside a speculative attempt.
    PrimitiveEntry::new(
        "transactionAllocationLimit",
        E::ProcessState,
        transactions::prim_transaction_allocation_limit,
    ),
    PrimitiveEntry::new(
        "transactionLimitsRead",
        E::ProcessState,
        transactions::prim_transaction_limits_read,
    ),
    // ADR-T01 F row H14, ADR-019 B.3 and C.12 as amended (slice tessera-hood-readset): the
    // attempt's owned reads, begun and answered; process state, so transactional and guards
    // inside a speculative attempt. Outside a transaction's attempt `recordReads` answers nil and
    // `readObjects` an empty Array.
    PrimitiveEntry::new(
        "transactionRecordReads",
        E::ProcessState,
        transactions::prim_transaction_record_reads,
    ),
    PrimitiveEntry::new(
        "transactionReadObjects",
        E::ProcessState,
        transactions::prim_transaction_read_objects,
    ),
    // ADR-T01 B.4 and C.8, ADR-019 B.12 as amended: the value that outlives an attempt which a step
    // limit ends, kept and answered under the limit's key; process state, so transactional and
    // guards inside a speculative attempt.
    PrimitiveEntry::new(
        "transactionKeep",
        E::ProcessState,
        transactions::prim_transaction_keep,
    ),
    PrimitiveEntry::new(
        "transactionKept",
        E::ProcessState,
        transactions::prim_transaction_kept,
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
        // ADR-019 A.6-A.7: without a block, outside an attempt, without hooks, the rows fail into
        // their method bodies — atomicRun takes a block of no argument; afterCommit: outside an
        // attempt is its body's, which evaluates the block at once (H.4); stepLimit:during:
        // outside an attempt is its body's, which signals (B.12 as amended for ADR-T01 H3), and
        // the pause's bracket and the charge fail for a call of the wrong arity (T47) —;
        // isActive answers false outside an attempt (B.1, WS-T1.3). attemptsSnapshot is checked
        // over an image.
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
        for entry in PRIMITIVES.iter().filter(|e| {
            [
                "atomicRun",
                "afterCommit",
                "atomicNestedRun",
                "transactionStepLimit",
                "transactionStepPause",
                "transactionStepResume",
                "transactionStepCharge",
                "transactionAllocationLimit",
                "transactionKeep",
                "transactionKept",
            ]
            .contains(&e.name)
        }) {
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
        let is_active = PRIMITIVES
            .iter()
            .find(|e| e.name == "transactionIsActive")
            .unwrap();
        let call = PrimCall {
            name: is_active.name,
            method_slot: 0,
            selector_slot: 0,
            base: 1,
            arity: 0,
        };
        let false_object = interp.boolean(false);
        assert_eq!(
            (is_active.fun)(&mut interp, &mut heap, &mut process, &call),
            Ok(PrimResult::Return(false_object))
        );
        assert!(interp.tx_hooks().is_none());
        install(&mut interp);
        let hooks = interp.tx_hooks().expect("installed");
        // The reservation (L.7): a heap without the TransactionFailure class cannot reserve, and an
        // entry then signals ResourceExhausted before any effect. Since slice M6.0 the hook answers
        // the reservation (ADR-020 F.5), for an outer entry and a layer's alike, and writes no slot.
        for site in [
            mt_interp::ReservationSite::Entry,
            mt_interp::ReservationSite::NestedEntry,
        ] {
            assert_eq!(
                (hooks.reserve_failure)(
                    &mut interp,
                    &mut heap,
                    &mut process,
                    site,
                    mt_core::Oop::NULL
                ),
                Ok(None)
            );
        }
        assert!(process.reserved_failure.is_null());
    }

    #[test]
    fn the_registry_carries_the_classification_of_h2() {
        // ADR-019 H.1-H.2: the 217 rows of M4 and M5's eight, each in its category's class but
        // for the exceptions H.2's table lists. C.1 (slice WS-T1.1): the rows whose behaviour
        // depends on the access mode have a second function, the attempt's — since WS-A9.2b the
        // waiting forms' too (I.3), since WS-T1.3 the observations of another process and
        // `outer`, which refuse inside an attempt (H.1, L.1), and `afterCommit`, which registers
        // there (H.4), since WS-T1.4 the reads and stores C.11's audit routes through the mode.
        // ADR-020 A.6-A.7, O (slice M6.0): `atomicNestedRun` joins M5's rows, transactional, and
        // `collectionRun` and `reductionRun` declare their attempt functions; since WS-F4.1 (H.1,
        // O) they are transactional, and `callbackLeaseGranted` too, with an attempt function that
        // passes a member's start and refuses anywhere else in an attempt; since WS-A10.2 (H.5,
        // O) `leaseTemporaryFootprints` too — footprints over the transaction's own leases —, so
        // no row is `Staged` any more. `leaseReturn` is forbidden, its category's class: no lease
        // is returned inside a transaction (§4.16.1).
        // ADR-021 (slice M7.0): seventeen rows join the kernel table in their categories' classes
        // — `compilerCompile` built, and the placeholders of B.2, C.3, D.3, E.1 and E.4 (h):
        // seven reflective modifications (forbidden), seven immutable reads (transactional) and
        // three diagnostics; slice WS-B6.2 built B.2's six in their classes and added
        // `primitiveEffect`, pure (transactional); slice WS-B6.3 added `classSideDeclarations`,
        // an immutable read (transactional); slice WS-A11.1 built the ten of C.3, D.3, E.1 and
        // E.4 (h) in the classes M7.0 gave them, so the counts stay; slice WS-E8.4 added
        // `behaviorInstanceShape`, an immutable read (transactional), and `fileWrite`, an
        // external effect (forbidden: refused inside a transaction before effect, ADR-021 D.6);
        // slice WS-A11.3 added `valueIsAscii`, the ASCII kind's diagnostic (ADR-021 E.4 b).
        // ADR-022 N.1 (slice M8.0): three diagnostics of restricted Level 0 join the kernel table —
        // `level0Mode` and `level0Stats` built, `level0WithoutDo` a placeholder —, each a guard
        // inside a speculative attempt (`L0Class`). Since slice WS-L1.1 (C.4) 70 rows of the
        // kernel table have a `fun_speculative` and are admitted there; no row of this crate's
        // table (or of the facilities') has one. Slice WS-E9.2 (ADR-022 J row 9) added
        // `workersSnapshot`, the scheduler's workers by number, a diagnostic, and slice WS-W2.1
        // (ADR-023 D.5) `weakStats`, the weak references' counts behind `RuntimeDiagnostics
        // weakReferences`, a diagnostic. ADR-028 R.1 (slice M9.0): `level0ResetPredictor`, a
        // diagnostic of broader Level 0 and a guard, a placeholder until slice WS-L2.3 built it.
        // ADR-032 D.3 to D.5 (slice WS-R1P.4): `copyThreadStats`, the copy threads' count-up
        // behind `RuntimeDiagnostics copyThreads`, a diagnostic. ADR-034 B.4 (slice WS-RC2):
        // `collectGarbageCompacting` and `compactionStats`, diagnostics as `collectGarbage` is.
        // Slice WS-E10.2: `heapStats`, `schedulerSeed`, `copyThreadsSet` and `compactionSet`,
        // the System reporter's diagnostics. Slice WS-MC1b (ADR-035 C.3): `stdioReadLine` and
        // `stdioWriteLine`, `manytalk mcp`'s line channel, external effects (forbidden). Slice
        // WS-MC2 (ADR-035 E.3): `scheduleInstalled` and `faultClear`, the test runner's hygiene in
        // the image, diagnostics. Slice WS-FC1 (ADR-033 H.1): `frozenCodeStats`, the frozen code
        // region's record behind `RuntimeDiagnostics frozenCode`, a diagnostic. Slice WS-FC3
        // (ADR-033 G.7, H.9): `collectCodeGarbage`, the region's re-form on request, a diagnostic
        // as `collectGarbage` is. Slice WS-RJ1 (ADR-035 J.3, J.4, J.7): the change journal's six,
        // `fileAppend`, `sourcesSnapshot`, `sourcesCompare`, `sourcesWritten`, `journalRecovery`
        // and `journalEntry`, external effects (forbidden). Slice WS-MV5 (ADR-035 K.8): the
        // sources root's poll, `sourcesDiverged` and `sourcesRebase`, external effects (forbidden).
        // Slice WS-MV3b (ADR-035 K.4; D142, D143): `objectClassOf`, an object's class read
        // without a send (transactional); `netHandOver` and `netClaim`, a socket handed on by a
        // one-time key, and `actorDeclareEnvironment`, an actor's declared environment in its
        // init turn (forbidden). Slice WS-K43 (ADR-021 C.5, C.6): `behaviorNameOf`,
        // `behaviorPackageOf`, `behaviorCategoryOf` and `behaviorCommentOf`, a class's own state
        // read without a send, and `methodsHoldingBindingsNamed`, the code holding a name's
        // bindings (transactional). Slice WS-K44: `behaviorReadOf`, the rest of a class's state
        // read without a send (transactional), and `behaviorModifyOf`, its code changed without
        // one (forbidden).
        // Slice WS-MV6 (ADR-017's amendment "an actor's protocol"):
        // `actorMessageSelector`, the turn's selector read before its method runs (transactional,
        // as an immutable read; a turn never begins inside an attempt). Slice WS-L1a (D174 (3)):
        // `objectIsOwned`, `deepCopy`'s test of the caller's ownership — since slice WS-K75
        // `objectIsInRegion` in its row, whether the receiver is an object of a region, a header
        // read (D180), transactional still —, `exceptionEnclosingSelectors`, `isNested`'s walk of
        // the handler frames, and `exceptionResumeEvaluating`, `resignalAs:`'s resumption
        // (transactional). Slice WS-K72 (D178): `objectIsShared`, the test of `copy` and
        // `deepCopy` for a receiver another execution may write (transactional, as an immutable
        // read).
        // Slice WS-K76 (the size audit's F7, F17): `globalBoundClasses`, the classes bound
        // to their names in one pass, `linkedClassesByName` and `linkedClassNamed`, the linked
        // classes sorted by name, managed reads (transactional), each admitted inside a
        // speculative attempt, the first with its `InAttempt` function. Slice WS-K92 (ADR-032
        // E.10): `idleTriggerStats`, the idle trigger's counts, a diagnostic. Slice WS-K89
        // (ADR-011's amendment): the six rows of a process's events — `sharedWatchCell`,
        // `sharedUnwatchCell`, `processUnwatchAll`, `processEventCount`, `futureWatch` (process
        // state) and `processAwaitEvent` (a suspension) —, every one forbidden.
        // For TESSERA, slice tessera-hood-tx-float (ADR-T01 F rows H2, H9):
        // `transactionWrittenObjects`, process state, and `floatIeeeBytes` and
        // `floatFromIeeeBytes`, pure — all three transactional —, the two of H9 in the kernel
        // table's third column; slice tessera-hood-standin (ADR-T01 D.1-D.3): `standInNew`,
        // `standInOid` and `standInTimeline`, transactional; slice tessera-hood-blocks (ADR-T01
        // F row H10): `blockCleanRefusal`, `blockCleanParts` and `methodCleanBlockAtCopying`,
        // transactional; slice tessera-hood-sha384 (ADR-T01 F row H6): `sha384Digest`, pure
        // (transactional), in the kernel table's third column; slice tessera-hood-bytes (ADR-T01
        // F row H11): `byteBufferReplaceFrom`, a managed write with its attempt's function, and
        // `byteArrayCopyFrom`, pure — both transactional, both in the third column; slice
        // tessera-hood-connect (ADR-T01 F row H4): `netConnect`, an outgoing connection to a
        // loopback port, an external effect (forbidden); slice tessera-hood-data (ADR-T01 F row
        // H5): the data directory's seven, `dataAppend`, `dataRead`, `dataSize`, `dataList`,
        // `dataDelete`, `dataReplace` and `dataTruncate`, external effects (forbidden); slice
        // tessera-hood-steplimit (ADR-T01 F row H3): `transactionStepLimit`, process state
        // (transactional); slice tessera-hood-clock (ADR-T01 F row H13): `clockContinuousMicros`,
        // a clock that counts through sleep, an external effect (forbidden) as
        // `clockMonotonicMillis` is; slice tessera-hood-stepcharge (H3's second part, T47):
        // `transactionStepPause`, `transactionStepResume` and `transactionStepCharge`, process
        // state (transactional); slice tessera-hood-readset (ADR-T01 F row H14):
        // `transactionRecordReads` and `transactionReadObjects`, process state (transactional);
        // slice tessera-hood-trust (ADR-T01 F row H8): the trust suite's nine on a key or a secret
        // by name, `trustKeyGenerate` to `trustSecretDerive`, external effects (forbidden), and
        // `trustVerify`, the check of a signature, pure (transactional), in the third column;
        // slice tessera-carrier (ADR-T01 F rows H7 and H8): the seven on secured connections, on
        // many connections and on pending places, `netSecure`, `netCarrier`, `netExporter`,
        // `netRekey`, `netReady`, `netPending` and `netOpened`, external effects (forbidden);
        // slice tessera-network (row H4's amendment): `netConnectBegin`, likewise; and
        // `netDescriptorLimit` (row H18), the process's limit on open descriptors, likewise.
        // Slice WS-Y3 (ADR-037 D, E.3): `collectLocalGarbage` and `localSpaceStats`, the
        // process-local young space's collection on request and its counters, diagnostics.
        // Slice WS-E11 (ADR-019 N, ADR-036 as amended): `transactionStats` and `jitStats`, the
        // session's transaction totals and the JIT's reading behind `RuntimeDiagnostics
        // transactions` and `jit`, diagnostics.
        // Slice WS-LS1 (ADR-032 E.11): `lowSpaceStats`, the heap's low-space levels, a diagnostic.
        // Slice WS-LS2 (E.11.4 part 2, E.11.10): `lowSpaceAwait` (a suspension), `lowSpaceWatch`
        // and `lowSpaceUnwatch` (process state), forbidden as the events' rows are, and
        // `lowSpaceChanges`, a diagnostic. Slice WS-M2 (ADR-039 I): `methodCacheStats`, the method
        // cache's sets in force, a diagnostic. Slice WS-RG: `allocationDomainAdmits`, whether the
        // selected domain admits an allocation (transactional, as `allocationDomainCurrent`).
        // 0.10.0: `writeOnceRuleValue` and `processLocalRuleValue`, the evaluation of an
        // initialization rule, and `effectsRestricted`, whether one restricts the running code
        // (transactional); `restartMarker` and the four rows of restarts and of a signal's value,
        // `exceptionRestarts`, `restartInvoke`, `exceptionPass`, `exceptionAnswer` (ADR-040 G), the
        // process's own state (transactional); `restartDeclaration` (ADR-041 D), the checked copy of
        // what an offerable restart declares (transactional, as a managed read and an allocation);
        // `planMarker` and `answerPlanMake`, answer plans (ADR-041 M), an activation's mark and a
        // construction (transactional); `exceptionIsResumable` (ADR-040 G), an immutable read
        // (transactional); `numberAsFloat`, the nearest Float of a Fraction or a ScaledDecimal
        // (transactional, as every arithmetic row).
        // `deliveryMarker` (ADR-041 J.2, M), the marker of an offer's handling, is a placeholder as
        // the other markers are (transactional); `offerAwait` (a suspension), `offerAnswer` and
        // `offerDecline` (the state of another process), are forbidden (§19.12.9); `offerDescription`,
        // a handle's own slot, is transactional.
        // `behaviorFieldConstraintsOf` (§1.9.2), an immutable read of a class, is transactional.
        // `scopeCancel` (§10.5, §10.6), a task scope's cancellation by its owner, is forbidden as
        // the scope's other rows are, `scopeKeepSettled` and `scopeNextSettled` (§10.3) among
        // them. `identityEqual` and `identityHash` are gone (§1.7.4): the send
        // of `==` or `identityHash` is the runtime's own. The registration of a shared storage's
        // ranges and its end (§4.14.1, three rows) are forbidden, as every change of an authority;
        // `sharedStorageRegisteredFootprints`, `footprintTarget` and `footprintMembers`, observations,
        // are transactional.
        // For TESSERA (ADR-T01 B.4, C.8): `residentNew`, a remote object with its OID's identity hash,
        // a managed write as `standInNew`, and `transactionKeep` and `transactionKept`, the value that
        // outlives an attempt which a step limit ends, process state (all three transactional).
        // `leasesIssued`, how many leases a process has issued (§31; D243), is a diagnostic.
        // `exceptionIsNested`, the search that asks the enclosing handlers (ADR-040 C), is the process's
        // own state (transactional).
        // `classReshape` (§28.3), a class's layout changed under its instances, is forbidden as every
        // change of code; `layoutEpoch`, the epoch of the last one, is a diagnostic.
        // `characterProperty`, `characterCase` and `stringCase` (§1.11), letters and case by Unicode, are
        // pure (transactional); `unicodeVersion`, by which one, is a diagnostic.
        // `actorSenderBinding` (ADR-017), who sent the running turn's message, is read as its selector is
        // (transactional).
        // `elementAt` and `elementAtPut`, a collection's element, are transactional as `basicAt` is.
        // `ownedRegionContaining`, `regionUnit`, `transferRegion` and `arrayRegionAt` (§4.17.5), which observe
        // who owns a region, are transactional; so are `transferArgumentCreate` and `transferArgumentPart`
        // (§15.11.2). `transferArgumentIsAccepted`, a lifecycle observation, is forbidden,
        // and so are the two creations of §15.12.1, `actorCreateWith` and `actorCreateFrom`.
        // `transactionAllocationLimit` and `transactionLimitsRead`, the limit on what an attempt
        // allocates (ADR-019 B.12), are process state (transactional), and so is
        // `sharedRegionAwaitAccess`, whether the process waits for borrows (§4.14.5, §4.11.5).
        let registry = registry();
        let entries: Vec<&PrimitiveEntry> = (0..registry.len())
            .map(|i| registry.entry(i as u16))
            .collect();
        // ADR-011's amendment "who else holds an object of a unit": `transferStopStats`, the stops that transfers
        // have taken, a diagnostic.
        // `objectIsProtected` (§28.2), an immutable read, is transactional. So are `contextIsLive`, `contextProcess`,
        // `blockHome` and `blockVariableAt` (§28.1, §6.8.11), process state.
        // `netDescriptorLimit` (ADR-T01 F row H18), an external effect, is forbidden.
        assert_eq!(entries.len(), 422);
        let mut classes = BTreeMap::new();
        for entry in &entries {
            *classes.entry(entry.tx.symbol()).or_insert(0) += 1;
        }
        assert_eq!(
            classes,
            BTreeMap::from([
                ("diagnostic", 54),
                ("forbidden", 139),
                ("transactional", 229),
            ])
        );
        let mut exceptions: Vec<(&str, TxClass)> = entries
            .iter()
            .filter(|e| e.tx != TxClass::of(e.effect))
            .map(|e| (e.name, e.tx))
            .collect();
        exceptions.sort_unstable_by_key(|(name, _)| *name);
        use TxClass::{Diagnostic as D, Forbidden as F, Transactional as T};
        assert_eq!(
            exceptions,
            [
                ("actorCurrentControl", T),
                ("actorMessageRun", F),
                ("actorState", F),
                ("allocationDomainSelect", T),
                ("basicResize", F),
                ("callbackLeaseGranted", T),
                ("cancellationCancel", F),
                ("cancellationIsActive", F),
                ("cancellationIsRequested", F),
                ("checkpointAwait", D),
                ("checkpointReach", D),
                ("collectionRun", T),
                ("footprintUnion", F),
                ("futureState", F),
                ("futureWatch", F),
                ("leaseState", F),
                ("leaseTemporaryFootprints", T),
                ("lowSpaceUnwatch", F),
                ("lowSpaceWatch", F),
                ("offerAnswer", F),
                ("offerDecline", F),
                ("processEventCount", F),
                ("processUnwatchAll", F),
                ("processYield", T),
                ("reductionRun", T),
                ("regionGrants", F),
                ("scopeState", F),
                ("scopedResultState", F),
                ("sharedAwaitAt", T),
                ("sharedAwaitAtPut", T),
                ("sharedRegionAwaitAccess", T),
                ("sharedStorageCreate", F),
                ("sharedUnwatchCell", F),
                ("sharedWatchCell", F),
                ("taskCancel", F),
                ("taskPriority", F),
                ("taskSetPriority", F),
                ("transferArgumentIsAccepted", F),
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
            "atomicNestedRun",
            "transactionWrittenObjects",
            "transactionStepLimit",
            "transactionStepPause",
            "transactionStepResume",
            "transactionStepCharge",
            "transactionAllocationLimit",
            "transactionLimitsRead",
            "transactionRecordReads",
            "transactionReadObjects",
            "transactionKeep",
            "transactionKept",
        ] {
            assert_eq!(class(name), T, "{name}");
        }
        assert_eq!(class("sharedRegionCreate"), F);
        assert_eq!(class("attemptsSnapshot"), D);
        assert_eq!(class("speculationWindow"), D);
        for name in [
            "level0Mode",
            "level0Stats",
            "level0WithoutDo",
            "level0ResetPredictor",
        ] {
            assert_eq!(class(name), D, "{name}");
        }
        let admitted: Vec<&str> = entries
            .iter()
            .filter(|e| mt_interp::L0Class::of_entry(e) == mt_interp::L0Class::Admitted)
            .map(|e| e.name)
            .collect();
        assert_eq!(
            admitted.len(),
            85,
            "the kernel table's third column (WS-L1.1; WS-K76 three; TESSERA's H9 two, H6 one, H11 two, H8 one; WS-LY5 two; letters and case three; WS-SP1 two)"
        );
        assert!(
            PRIMITIVES.iter().all(|e| e.fun_speculative.is_none()),
            "a transaction's row is a guard inside a speculative attempt (WS-L1.1: no column)"
        );
        let with_second: Vec<&str> = entries
            .iter()
            .filter(|e| e.fun_in_attempt.is_some())
            .map(|e| e.name)
            .collect();
        // Since WS-T1.4 (C.5, C.11) the reflective reads, the completion of construction storage
        // (refused inside an attempt for storage older than it), the signal's store of its
        // context and `Smalltalk at:`'s read of a binding too.
        assert_eq!(
            with_second,
            [
                "instVarAt",
                "instVarAtPut",
                "basicAt",
                "basicAtPut",
                "elementAt",
                "elementAtPut",
                "valueComplete",
                "byteBufferReplaceFrom",
                "stringBuilderNextPut",
                "stringBuilderNextPutAll",
                "processName",
                "processPriority",
                "processIsTerminated",
                "exceptionSignal",
                "globalAt",
                "globalBoundClasses",
                "instVarNamed",
                "instVarNamedPut",
                "namedSlots",
                "namedSlotsReplace",
                "sharedAt",
                "sharedAtPut",
                "sharedAwaitAt",
                "sharedAwaitAtPut",
                "collectionRun",
                "reductionRun",
                "leaseTemporaryFootprints",
                "callbackLeaseGranted",
                "afterCommit"
            ]
        );
    }

    #[test]
    fn the_hooks_refuse_what_they_cannot_serve() {
        // ADR-019 L.3, L.7 over a hand-built heap without an image: an export outside an attempt
        // and an exhausted delivery without a reservation are layout errors rather than
        // inventions; the hooks leave the stack and the pinned set as they found them. The
        // kernel-image tests (`tests/hooks.rs`, mt-interp's) drive them for real.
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
        let nil = interp.nil();
        let pinned = interp.pinned().len();
        assert!(export::export(&mut interp, &mut heap, &mut process, int.into()).is_err());
        assert!(
            export::reconstruct(
                &mut interp,
                &mut heap,
                &mut process,
                mt_interp::Export::Minimal {
                    minimal: mt_ledger::MinimalFailure::new(
                        mt_ledger::Reason::EncodingExhaustion,
                        1
                    ),
                    arming: mt_interp::Arming {
                        tag: nil,
                        origin: nil
                    },
                },
                mt_core::Oop::NULL
            )
            .is_err(),
            "no reserved failure to answer"
        );
        assert!(
            process.stack.is_empty(),
            "the hooks leave the stack as they found it"
        );
        assert_eq!(interp.pinned().len(), pinned, "and the pinned set");
    }
}
