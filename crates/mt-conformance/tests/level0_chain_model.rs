//! The model check of broader Level 0's chain (ADR-028 N.3; ADR-015 §6's practice), an exit test of
//! milestone M9 that is not a row (K.5, N.4 step 5; N.5 runs it at a small bound in
//! `scripts/check.sh`, the stage-8 gate at its full bound in release). Slice WS-D9.1 wrote it as a
//! skeleton: the tests are ignored, naming WS-L2.1, whose slice writes the model (`stateright`, as
//! `level0_model` and `family_model`) and removes the `ignore`.
//!
//! # The model to be written
//!
//! One chain of up to three segments over two shared locations: the owner's issue (a slot and a
//! layer pushed, the rewind point taken), the segment's owned stores (undo entries) and shared
//! accesses (read entries with their versions, buffered writes, `first_write`), the resolution —
//! the whole-chain validation, each slot accepted or dropped in issue order, each segment
//! released (D.3: lock each distinct orec once, validate the reads above `first_write`, write back,
//! release at an ordinary version) or recovered (D.4: the undo entries replayed, the logs truncated
//! to the layer's marks, the later slots dropped, the continuation restored) —, against an
//! interfering ordinary writer of either location, a cancellation of the owner (D.8) and a
//! transactional reader of both locations.
//!
//! Its properties: the projection is sequentially consistent (every read explained by one history
//! of the ordinary events, §23.7.2); no released write is repeated or retracted (§23.7.3); a
//! recovery never selects a checkpoint behind the frontier (D.5); every orec a release locks is
//! released; an ordinary writer meeting a held orec waits and then writes with no ownership failure
//! (`F-34.3-130`'s progress leg, which no script can order: no checkpoint lies inside the one-step
//! release, and the reference executor has one worker; the review's finding 14); and the
//! transactional reader sees a release's writes all or none — an implementation property of the
//! coordinated release, not a guarantee (§23.7.1's last sentence; E.2's first bullet: a segment is
//! no atomic region), checked to catch a release that breaks its own protocol and dropped with the
//! coordination under O.6's off-ramp 2 (the re-check's finding 18).
//!
//! Its seeded defects, each of which the check must catch: a release without step 2's validation;
//! the empty-buffer shortcut (a segment that wrote nothing placing its reads at `rv`); a recovery
//! to slot 1 after slot 1's release; and the read set's filter left uncleared at the chain's first
//! buffered write.

/// The chain's protocol holds at a small bound, the one `scripts/check.sh` runs (N.5).
#[test]
#[ignore = "needs WS-L2.1 (ADR-028 O): the chain's model (N.3)"]
fn the_chain_protocol_holds_in_the_bounded_configuration() {
    todo!("WS-L2.1: the model of N.3 at a small bound")
}

/// The chain's protocol holds at its full bound, the stage-8 gate's step 5 in release (N.4).
#[test]
#[ignore = "needs WS-L2.1 (ADR-028 O): the chain's model at its full bound (N.4 step 5)"]
fn the_chain_protocol_holds_at_its_full_bound() {
    todo!("WS-L2.1: the model of N.3 at its full bound")
}

/// Every seeded defect of N.3 breaks the property it names.
#[test]
#[ignore = "needs WS-L2.1 (ADR-028 O): the chain's model with its seeded defects (N.3)"]
fn every_seeded_defect_is_caught() {
    todo!("WS-L2.1: the four seeded defects of N.3, each caught")
}
