//! The oracle of TESSERA §7.2 on fixtures, and on a directory of gate histories (slice
//! tessera-checker; TESSERA's decision T27).
//!
//! Each fixture under `tests/fixtures/tessera/` is a small history in the format of
//! `tessera/docs/history-format.md`, written for one case of §7.2's oracle paragraph (L2146–L2162)
//! or one of the broken variants of L2466–L2493 that one home in Phase 0a can show, (`*-v2-*`,
//! slice tessera-history-v2) for each check that the format's version 2 adds from §1.5 and §1.1.1,
//! and (slice tessera-history-v2b) for the operation specification `shop-1` (`*-shop-1*`), the
//! invocation `close` (§1.4, §1.5) and stale reads (`*-stale-*`, §2.3), and (`*-v3-*`, slice
//! tessera-checker-v3) for what version 3, several homes in one group (§1.1.2), lets it check,
//! its observations of publication (§2.3) among it from TM5's slice 5e1 and from slice 5e2 the
//! rejections at another home that rest on them (§1.2 rule 5), (`*-v4-*`, slice 5j) for several
//! groups and `shop-2`, (`*-v5-*`, slice tessera-oracle-v5) for version 5's dependency set
//! (TESSERA v1.6 §1.3 L582, §2.1 L923), and (`*-v6-*`, slice tessera-checker-gaps) for version
//! 6's reservations as events (§1.1.1, §1.1.2, §1.2 rule 5) and `shop-2`'s `republish:`
//! (§1.1.3), (`*-v7-*`, slice tessera-checker-v7) for version 7's closure of a certified range
//! of sessions (§1.5 L832, L865 to L867), (`*-v8-*`, slice tessera-checker-v8) for version 8's
//! compaction of a run of sessions to a retired range (§1.5 L857, L868 to L870, L875 to L878),
//! (`*-v9-*`, slice tessera-checker-v9) for version 9's outbox lifecycle against the test
//! journal and recipient (§6.4.1, §6.4.2, §6.4.5) and the refusal OutboxBacklogExceeded (§2.4),
//! (`*-v10-*`, slice tessera-checker-v10) for version 10's two sales in one request and a key
//! whose association holds two items (§6.4.1 L1607 to L1609, §7.6 L2674 and L2675),
//! (`*-v11-*`, slice tessera-checker-v11) for version 11's journal that does not know an item
//! (§6.4.1 L1627, L1631), (`*-v12-*`, slice tessera-checker-v12) for version 12's attempt
//! and time of sending of a call to the recipient (§6.4.2 L1649, L1651) and `shop-2`'s three
//! requests, and (`*-v13-*`, TM9) for version 13's groups of several recovery lineages (§6.4.3,
//! §6.4.4, §1.4, §2.3); each test asserts that
//! the oracle accepts it, or rejects it naming the check and the event
//! (`seq`) the case states, and for an `m-*` history that the reader refuses it naming its line.
//! `generate.py` beside them writes them (receipts need edition 18's encoding). `gate/` holds
//! histories that gate runs wrote and the checker accepts, kept as they were written.
//!
//! `histories_in_tessera_histories` checks every `*.jsonl` under the directory named by the
//! environment variable `TESSERA_HISTORIES`, so that the image's gate runs can be checked; with it
//! unset the test passes with a note.

mod tessera_support;

use std::path::{Path, PathBuf};

use tessera_support::check_file;
use tessera_support::oracle::{Check, Verdict};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/tessera")
        .join(name)
}

fn verdict(name: &str) -> Verdict {
    check_file(&fixture(name)).unwrap_or_else(|e| panic!("{e}"))
}

#[track_caller]
fn accepts(name: &str) {
    let v = verdict(name);
    assert!(v.accepted(), "{name} must be accepted:\n{v}");
}

#[track_caller]
fn rejects(name: &str, check: Check, seq: u64) {
    let v = verdict(name);
    assert!(
        v.rejects(check, seq),
        "{name} must be rejected by {} at seq {seq}:\n{v}",
        check.name()
    );
}

/// One test per fixture the oracle must accept.
macro_rules! accept {
    ($($test:ident: $file:literal,)*) => {$(
        #[test]
        fn $test() {
            accepts($file);
        }
    )*};
}

/// One test per fixture the oracle must reject, naming the check and the event (`seq`).
macro_rules! reject {
    ($($test:ident: $file:literal => $check:ident at $seq:literal,)*) => {$(
        #[test]
        fn $test() {
            rejects($file, Check::$check, $seq);
        }
    )*};
}

accept! {
    // §7.2 L2142, L2166-L2168: the race, a joined retry, a read, a rejection, a replenishment.
    race_and_retry: "a-race-and-retry.jsonl",
    // §0.2's legal uncertainty schedule (L2168).
    uncertainty_of_0_2: "a-uncertainty-0-2.jsonl",
    // L2148.
    unknown_full_then_committed: "a-l2135-unknown-full-committed.jsonl",
    // L2149.
    unknown_after_closed_retired_and_session_retired: "a-l2136-unknown-after-statuses.jsonl",
    // L2150, both outcomes of the later attempt, and HadAdmissions of another key.
    excluded_entry_then_committed: "a-l2137-excluded-then-committed.jsonl",
    excluded_entry_then_rejected: "a-l2137-excluded-then-rejected.jsonl",
    had_admissions_of_another_key: "a-l2137-had-admissions-of-another-key.jsonl",
    // L2154, both histories.
    closed_then_session_retired: "a-l2141-closed-then-session-retired.jsonl",
    session_retired_first: "a-l2141-only-session-retired.jsonl",
    // L2156.
    overlapping_lookups: "a-l2143-overlapping-lookups.jsonl",
    // L2158.
    unrecorded_then_committed: "a-l2145-unrecorded-then-committed.jsonl",
    // L2161: a refused delivery and an admitted one with another attempt ID.
    refused_and_committed: "a-l2148-refused-and-committed.jsonl",
    // §1.2's home batches at maxBatch = 2.
    batch_of_two: "a-batch-of-two.jsonl",
    // Version 2: §1.5's retirement with the ledger across a change of leader, §1.4 rule 2.
    v2_retirement_across_terms: "a-v2-retirement-across-terms.jsonl",
    // Version 2: §1.1.1's further reservations, a repeat that changes nothing, a block in them.
    v2_reservations: "a-v2-reservations.jsonl",
    // Version 2: the gate run across processes in which a key retires (TM4's slice 4g).
    gate_tm4_retirement: "gate/tm4-retirement.jsonl",
    // shop-1: stock, shipments (one rejected for want of stock, one of an absent label), a new
    // object's reference, a price list, zero bytes, a read and a failing query of a count.
    shop_1: "a-shop-1.jsonl",
    // Version 2, §1.4 'A caller's close', §1.5 'Closing a session': a caller's close of its recorded
    // session, its gap token ClosedSession, a close found already committed, the authority's
    // certified close, an unverified close refused.
    v2_close: "a-v2-close.jsonl",
    // §2.3 'Stale reads': an older state without a minimum, NoCachedValue below it and in another
    // lineage, the state at the minimum, MutationRequiresRequest, Unavailable.
    stale_reads: "a-stale-reads.jsonl",
    // Version 3, §1.1.2: two homes each committing its own from its own state, interleaved in the
    // log; declared dependencies in a binding and its receipt, a retry with others answered
    // RequestIdConflict (BIND-09); §1.2's refusals UnstagedDependency and
    // LimitExceeded(stagedBytes); a strict read at each home.
    v3_two_homes: "a-v3-two-homes.jsonl",
    // Version 3, R6: one caller's same session and token at both homes, two keys, both committed.
    v3_same_key_at_two_homes: "a-v3-same-key-two-homes.jsonl",
    // Version 3, §1.5: a retirement and a close at one home leave the other home's keys alone.
    v3_retirement_and_close_at_one_home: "a-v3-retire-close-one-home.jsonl",
    // Version 3, §2.3 'Observations of publication' (TM5's slice 5e1): observations of
    // publication between a home's completion and strict read, two in a row, none answering a
    // caller; a tick and the other home's entries not counted (L966), each home's slot its own.
    v3_publication_observations: "a-v3-publication-observations.jsonl",
    // Version 3, TESSERA v1.6 §2.3 L966 'Within two entries', §7.2 L2306: two observations of
    // publication in a row where nothing waits for the slot, a tick and another home's completion
    // between them; a request reaching an idle home just after its observation began, answered
    // by the next; a NoOp of a failing query between two, work that waited; a ready attempt that
    // perhaps waited, on a channel of its own (a note).
    v3_observations_in_a_row: "a-v3-observations-in-a-row.jsonl",
    v3_request_after_an_observation: "a-v3-request-after-an-observation.jsonl",
    v3_query_failure_between_observations: "a-v3-query-failure-between-observations.jsonl",
    v3_observations_while_perhaps_ready: "a-v3-observations-while-perhaps-ready.jsonl",
    // Version 3, TESSERA v1.6 §1.2 rule 5 'An OID that no home holds', §1.1.1, §1.1.2: an OID in
    // another home's first reservation, named for it; OIDs in no range reserved to any home,
    // named for the turn's own home; an OID of a range reserved later, named for either home;
    // one of a range already reserved, named for its home; a flag tested in no range (shop-2).
    v3_unpublished_by_range: "a-v3-unpublished-by-range.jsonl",
    v3_unpublished_in_a_later_range: "a-v3-unpublished-in-a-later-range.jsonl",
    v4_shop_2_flag_in_no_range: "a-v4-shop-2-flag-in-no-range.jsonl",
    // Version 3, §1.2 rule 5 (TM5's slice 5e2), L2280-L2283 across homes: NotYetPublished at one
    // home naming the other home and its observation of publication, a retry and a delayed
    // delivery answered alike after the OID is published; NotYetPublished before the other home's
    // change of leader and ObjectGone after (§1.1.1 'Spent OIDs'), one declared for testing alone;
    // both kinds on one observation, beside a rejection naming the home itself.
    v3_not_yet_published_at_the_other_home: "a-v3-not-yet-published-elsewhere.jsonl",
    v3_object_gone_at_the_other_home: "a-v3-object-gone-elsewhere.jsonl",
    v3_both_kinds_beside_the_homes_own: "a-v3-unpublished-beside-own-home.jsonl",
    // Version 4 (slice 5j), the format's 'Several groups': histories of version 3 written with
    // one group mean what they mean there; two groups, each with its own index sequence and term,
    // interleaved, a rejection at one resting on an observation at the other whose index, of
    // another log, is higher.
    v4_one_group: "a-v4-one-group.jsonl",
    v4_one_group_unpublished_elsewhere: "a-v4-one-group-unpublished-elsewhere.jsonl",
    v4_two_groups: "a-v4-two-groups.jsonl",
    // shop-2 (slice 5j), §1.1.3, §1.1.4, §1.2 rules 2, 5 and 7: reads across groups of a
    // catalogue, a chain, a blob and a holder, through closures and declared alone; what a shop
    // keeps; and each refusal recorded rightly, as a request and as a query.
    v4_shop_2_reads_across_groups: "a-v4-shop-2-reads-across-groups.jsonl",
    v4_shop_2_chain_blob_holder: "a-v4-shop-2-chain-blob-holder.jsonl",
    v4_shop_2_kept: "a-v4-shop-2-kept.jsonl",
    v4_shop_2_refusals: "a-v4-shop-2-refusals.jsonl",
    // What the format leaves open: which object of a graph an OID no result has named is.
    v4_shop_2_unnamed_objects: "a-v4-shop-2-unnamed-objects.jsonl",
    // The reads of what is kept as requests, beside queries; shop-2 in version 2, a home alone in
    // its group, its own objects read without declarations and its kept shelf relabelled.
    v4_shop_2_kept_reads_as_requests: "a-v4-shop-2-kept-reads-as-requests.jsonl",
    v2_shop_2: "a-v2-shop-2.jsonl",
    // The publications of slices 5e5c and 5e6 (slice 5j's second round): a chain of links
    // alternating between two homes of two groups, summed along through its closure; leaves, a
    // holder of them at another home and a holder of the holder, summed and their first entry
    // answered; each refusal of a holder and a link recorded rightly (reasons 3, 4, 9 and 10).
    v4_shop_2_chain_of_links: "a-v4-shop-2-chain-of-links.jsonl",
    v4_shop_2_leaves_and_holders: "a-v4-shop-2-leaves-and-holders.jsonl",
    v4_shop_2_holder_and_link_refusals: "a-v4-shop-2-holder-and-link-refusals.jsonl",
    // Version 5 (TM5's slice 5q; TESSERA v1.6 §1.3 L582, §2.1 L923): one home in one group, each
    // completion naming the root with the version it read, which changes after a completion that
    // changes it; two read-only rejections naming one version (L583: as a commit does).
    v5_one_home: "a-v5-one-home.jsonl",
    // Version 5: two groups, a rejection at one of a send to the other's object naming no
    // dependency; observations of publication typed publicationObservation (L918).
    v5_two_groups: "a-v5-two-groups.jsonl",
    v5_publication_observations: "a-v5-publication-observations.jsonl",
    // Version 5, shop-2: what a shop reads, tests and stores into of its own in each dependency
    // set (a blob, what is kept, a kept shelf relabelled), its own publication not among them.
    v5_shop_2_own_objects: "a-v5-shop-2-own-objects.jsonl",
    // The format's responses (every version; written by the port since its slice 5q): a detail of
    // reasons 5, 10 and 11 is R7's array, the reference written as one, in a rejection and in a
    // query failure alike.
    v5_unpublished_details: "a-v5-unpublished-details.jsonl",
    // Version 6 (slice tessera-checker-gaps; the format's 'OIDs and reservations'): an OID of a
    // range only the identity authority's event reserves to home 3, its log never holding it,
    // NotYetPublished naming home 3 (TESSERA v1.6 §1.2 rule 5, §7.2 L2293 'Looked up at once');
    // a later range the log takes, passing one over; a range reserved while two attempts stage,
    // named for home 3 by one and for the turn's own home by the other ('The lookup', 'The
    // decision'); a_v4_two_groups written as version 6, its first ranges the header's.
    v6_unpublished_reserved_elsewhere: "a-v6-unpublished-reserved-elsewhere.jsonl",
    v6_reserved_during_the_attempt: "a-v6-reserved-during-the-attempt.jsonl",
    v6_two_groups: "a-v6-two-groups.jsonl",
    // shop-2's republish: (version 6; §1.1.3 'No in-place conversion', L324-L325, L342; §7.2
    // L2239, L2380-L2383): a deeply immutable object of either home answered unchanged, a
    // published mutable one ImmutabilityViolation in every home, undeclared UndeclaredRead, and
    // NotYetPublished at the other home and at the turn's own.
    v6_shop_2_republish: "a-v6-shop-2-republish.jsonl",
    // Version 7 (slice tessera-checker-v7; TESSERA v1.6 §1.5 L832, L865 to L867, §1.4 rule 4):
    // a range of sessions the home never saw closed with no close invoked, its keys ClosedSession
    // at its bounds and a key outside it Unrecorded, a closed answer standing at the range, a range
    // of one; a session closed alone before a range compacted from its own close's inclusion (L866:
    // it keeps that closure); the same range again and a wider one, which restart nothing; a
    // range closed at one home, the other admitting a key of it (§1.1.2).
    v7_close_range_unseen: "a-v7-close-range-unseen.jsonl",
    v7_compaction_from_own_close: "a-v7-compaction-from-own-close.jsonl",
    v7_same_range_again: "a-v7-same-range-again.jsonl",
    v7_range_at_one_home: "a-v7-range-at-one-home.jsonl",
    // Version 8 (slice tessera-checker-v8; TESSERA v1.6 §1.5 L857, L868 to L870, L875 to L879,
    // §1.4 rule 1, §7.3 steps 6, 7 and 12): a range of sessions the home never saw compacted, its
    // keys SessionRetired with NoAdmissions and a recorded session's HadAdmissions, then one with
    // none; a range that absorbs a session's marker, which keeps its own record's HadAdmissions;
    // two runs compacted apart beside an open session, then joined once it is certified closed
    // and its delay has passed.
    v8_compact_range_unseen: "a-v8-compact-range-unseen.jsonl",
    v8_range_absorbs_a_marker: "a-v8-range-absorbs-a-marker.jsonl",
    v8_runs_joined: "a-v8-runs-joined.jsonl",
    // Version 9 (slice tessera-checker-v9; TESSERA v1.6 §6.4.1 L1613, L1618, L1627, §6.4.2 L1641
    // to L1649, §6.4.5, §2.4 L1031 to L1034, §7.3 items 2 to 4): the whole lifecycle of two items
    // of an idempotent recipient, the journal unavailable at first, both registered in one entry,
    // a lost reply retried under the same effect ID; a recipient without idempotency, a leader
    // that crashes before it sends and a lost reply, each unresolved and reconciled (another
    // attempt only where no call reached the recipient), the key retired meanwhile; the outbox
    // quota, a sale refused and a reorder above its threshold committed, the refused key
    // committing once the item is compacted; stock-1's replenish:reorderingBelow:, below and
    // above; Phase 0a's dispatch none; every lost answer found by a lookup.
    v9_whole_lifecycle: "a-v9-whole-lifecycle.jsonl",
    v9_unresolved_reconciled: "a-v9-unresolved-reconciled.jsonl",
    v9_outbox_backlog: "a-v9-outbox-backlog.jsonl",
    v9_reorder_below: "a-v9-reorder-below.jsonl",
    v9_no_dispatch: "a-v9-no-dispatch.jsonl",
    v9_answers_by_lookup: "a-v9-answers-by-lookup.jsonl",
    // Version 10 (slice tessera-checker-v10; the format's stock-1, TESSERA v1.6 §6.4.1 L1607 to
    // L1627, §6.4.2 L1649, §7.6 L2674 and L2675, §2.4 L1033): two sales in one request committed,
    // sold out below 2 as a request and as a query; a key of two items through the whole
    // lifecycle, its two more sales refused OutboxBacklogExceeded while they are held; §7.6's two
    // effects in one request, registered after retirement, compaction and a change of leader; an
    // attempt to replace the key's association quarantined, the same one registered again; the
    // two items of one key dispatched, resolved and compacted apart.
    v10_two_sales: "a-v10-two-sales.jsonl",
    v10_two_effects_lifecycle: "a-v10-two-effects-lifecycle.jsonl",
    v10_l2650_two_effects_in_one_request: "a-v10-l2650-two-effects-in-one-request.jsonl",
    v10_replacement_quarantined: "a-v10-replacement-quarantined.jsonl",
    v10_items_apart: "a-v10-items-apart.jsonl",
    // Version 11 (slice tessera-checker-v11; TESSERA v1.6's third draft, §6.4.1 L1627 to L1631,
    // §6.3; the format's `forget`): a registered item the journal forgets, found unknown and
    // committed unresolvedDelivery under attempt 0, and one dispatching under attempt 1, under 1,
    // each with another key's item dispatched, resolved and compacted beside it; the journal's
    // answers for an effect it does not know, a lost reconciliation allowing nothing; a resolved
    // item forgotten before its acknowledgement and never compacted, one forgotten after it and
    // compacted, and a pending item forgotten and registered as any pending item is.
    v11_forgotten_registered: "a-v11-forgotten-registered.jsonl",
    v11_forgotten_dispatching: "a-v11-forgotten-dispatching.jsonl",
    v11_forgotten_resolved_and_pending: "a-v11-forgotten-resolved-and-pending.jsonl",
    // TESSERA v1.6's fifth draft, §6.4.2 L1649 ("A worker lease expiring does not prove its
    // earlier packet cannot arrive"): at a recipient without idempotency, attempt 1's packet on
    // its way when its leader crashes, its outcome reported unknown by the next, and the packet
    // arriving late, after the report, with the one order; reconciled resolved and compacted.
    v11_late_packet: "a-v11-late-packet.jsonl",
    // The ninth draft, §6.4.1 L1631: at an idempotent recipient a packet arriving after another
    // attempt was allowed, and one after the item was resolved on an order made.
    v11_late_after_reconciliation: "a-v11-late-after-reconciliation.jsonl",

    // Version 12 (slice tessera-checker-v12; §6.4.1 L1613, L1631, §6.4.2 L1641 to L1651): a call to
    // the recipient by the attempt it was sent under and the time it was sent. An idempotent
    // recipient handles an earlier attempt's call late, or a second one under one attempt; one
    // without idempotency a late first call, and a second after a refusal; equal times are taken as
    // the specification allows them. And what a resolution rests on (the eighth draft, L1651), an
    // order found, a call sent in time arriving after it at an idempotent recipient, and no order
    // where none is ever made; at an idempotent recipient also another attempt with one in flight
    // or held by a deposed leader (§6.4.1 L1631), and a call again while the item is unresolved;
    // and a resolution that stands after the journal lost it (L1631).
    v12_deposed_packet: "a-v12-deposed-packet.jsonl",
    v12_repeated_and_late: "a-v12-repeated-and-late.jsonl",
    v12_late_without_idempotency: "a-v12-late-without-idempotency.jsonl",
    v12_resolved_on_the_order_found: "a-v12-resolved-on-the-order-found.jsonl",
    v12_late_after_the_order_found: "a-v12-late-after-the-order-found.jsonl",
    v12_no_order_made: "a-v12-no-order-made.jsonl",
    v12_another_at_an_idempotent_recipient: "a-v12-another-at-an-idempotent-recipient.jsonl",
    v12_let_stand_arrives_before_the_finding:
        "a-v12-let-stand-arrives-before-the-finding.jsonl",
    v12_repeated_while_unresolved: "a-v12-repeated-while-unresolved.jsonl",
    v12_resolution_stands: "a-v12-resolution-stands.jsonl",
    v12_again_after_a_refusal: "a-v12-again-after-a-refusal.jsonl",
    v12_equal_times: "a-v12-equal-times.jsonl",
    v12_attempt_by_lookup: "a-v12-attempt-by-lookup.jsonl",
    v12_loss_unknown_to_the_sender: "a-v12-loss-unknown-to-the-sender.jsonl",
    // Version 12's requests of `shop-2` (the format; Appendix A L3336), and the objects of a price
    // list, `c` through version 11 and `c + 1` from version 12.
    v12_count_of: "a-v12-count-of.jsonl",
    v12_sixteen_effects: "a-v12-sixteen-effects.jsonl",
    v12_keep_items: "a-v12-keep-items.jsonl",
    v12_price_list: "a-v12-price-list.jsonl",
    v12_price_list_of_shop_1: "a-v12-price-list-of-shop-1.jsonl",
    v11_price_list: "a-v11-price-list.jsonl",

    // Version 13 (TM9; TESSERA v1.6 §6.4.3, §6.4.4, §2.3, §1.4; findings 42 to 50): a group restored
    // from a backup in a new lineage while the old one goes on; what reconciliation finds; two
    // restorations in a row, from the second lineage's backup and from the first's; a home that
    // begins in the later lineage; a fence and an inService again; the OIDs of an abandoned range;
    // one item in the outboxes of two lineages; and what a shop keeps of an object that its
    // lineage has not.
    v13_restored: "a-v13-restored.jsonl",
    v13_reconciled: "a-v13-reconciled.jsonl",
    v13_proof_for_one_key: "a-v13-proof-for-one-key.jsonl",
    v13_late_rejection: "a-v13-late-rejection.jsonl",
    v13_restored_twice: "a-v13-restored-twice.jsonl",
    v13_first_backup_again: "a-v13-first-backup-again.jsonl",
    v13_new_home: "a-v13-new-home.jsonl",
    v13_lost_home: "a-v13-lost-home.jsonl",
    v13_again_changes_nothing: "a-v13-again-changes-nothing.jsonl",
    v13_abandoned_oids: "a-v13-abandoned-oids.jsonl",
    v13_outbox_of_two_lineages: "a-v13-outbox-of-two-lineages.jsonl",
    v13_shop_2_kept: "a-v13-shop-2-kept.jsonl",
    v13_complete_in_the_backup: "a-v13-complete-in-the-backup.jsonl",
    v13_new_home_restored: "a-v13-new-home-restored.jsonl",
    v13_complete_written_again: "a-v13-complete-written-again.jsonl",
    v13_proof_written_again: "a-v13-proof-written-again.jsonl",
    v13_first_checkpoint: "a-v13-first-checkpoint.jsonl",
    v13_retried_across_observations_in_a_row: "a-v13-retried-across-observations-in-a-row.jsonl",
    v13_new_group: "a-v13-new-group.jsonl",
    v13_backup_at_an_idle_fence: "a-v13-backup-at-an-idle-fence.jsonl",
    v13_compacted_on_the_fence: "a-v13-compacted-on-the-fence.jsonl",
    v13_decided_twice: "a-v13-decided-twice.jsonl",
    v13_unreconciled_after_service: "a-v13-unreconciled-after-service.jsonl",
    v13_sent_after_service: "a-v13-sent-after-service.jsonl",
    v13_old_leader_sends_late: "a-v13-old-leader-sends-late.jsonl",
}

reject! {
    // L2151.
    closed_session_after_committed: "r-l2138-closed-after-committed.jsonl" => StatusOrder at 9,
    committed_after_closed_session: "r-l2138-committed-after-closed.jsonl" => Admission at 8,
    // L2152.
    committed_after_retired_request: "r-l2139-committed-after-retired.jsonl" => StatusOrder at 12,
    changed_receipt: "r-l2139-changed-receipt.jsonl" => Receipt at 8,
    changed_reason: "r-l2139-changed-reason.jsonl" => Response at 11,
    disposition_not_the_completions: "r-l2139-wrong-disposition.jsonl" => Disposition at 12,
    // L2153.
    closed_session_after_session_retired: "r-l2140-closed-after-session-retired.jsonl" => StatusOrder at 13,
    no_admissions_answered_where_one_was: "r-l2140-no-admissions-answered.jsonl" => Disposition at 17,
    no_admissions_recorded_where_one_was: "r-l2140-no-admissions-recorded.jsonl" => Disposition at 14,
    disposition_after_none: "r-l2140-disposition-after-none.jsonl" => Disposition at 13,
    // L2155.
    refused_attempt_executes: "r-l2142-refused-attempt-executes.jsonl" => Admission at 8,
    // L2157.
    committed_after_retired_request_received: "r-l2144-committed-after-retired-received.jsonl" => StatusOrder at 16,
    // L2159.
    unrecorded_after_committed_received: "r-l2146-unrecorded-after-committed.jsonl" => StatusOrder at 8,
    lookup_executes_its_request: "r-l2146-lookup-executes.jsonl" => Admission at 4,
    mutating_attempt_answered_unrecorded: "r-l2146-mutating-unrecorded.jsonl" => Unrecorded at 5,
    // L2161.
    every_delivery_refused_and_recorded: "r-l2148-every-delivery-refused.jsonl" => Admission at 10,
    // L2162.
    object_gone_not_spent: "r-l2149-gone-not-spent.jsonl" => Spent at 4,
    not_yet_published_but_spent: "r-l2149-not-yet-published-spent.jsonl" => Spent at 5,
    not_yet_published_but_published: "r-l2149-not-yet-published-published.jsonl" => Spent at 7,
    // §7.2's requirements L2166-L2170.
    both_buyers_win: "r-both-buyers-win.jsonl" => Outcome at 9,
    read_sees_the_original_stock: "r-read-sees-original-stock.jsonl" => RealTime at 12,
    retry_reserves_twice: "r-duplicate-application.jsonl" => DuplicateApplication at 10,
    sale_without_its_instruction: "r-outbox-missing-instruction.jsonl" => Outbox at 7,
    rejection_that_enqueues: "r-rejection-enqueues.jsonl" => Outcome at 4,
    // The broken variants of L2466-L2493 that one home in Phase 0a can show.
    variant_read_evaluated_too_early: "r-v-read-too-early.jsonl" => Read at 11,
    variant_validated_before_the_inherited_prefix: "r-v-inherited-prefix.jsonl" => Outcome at 12,
    variant_transient_refusal_recorded: "r-v-transient-recorded.jsonl" => Outcome at 7,
    variant_read_without_a_logged_observation: "r-v-read-without-observation.jsonl" => Unexplained at 7,
    variant_closed_session_while_open: "r-v-closed-while-open.jsonl" => StatusOrder at 5,
    variant_refusal_of_work_that_allocates_nothing: "r-v-allocation-refuses-nothing.jsonl" => NotAdmitted at 4,
    variant_completion_read_again: "r-v-reread-completion.jsonl" => StatusOrder at 12,
    variant_high_water_mark: "r-v-high-water-mark.jsonl" => Allocation at 12,
    variant_no_block_of_its_own: "r-v-no-block-of-its-own.jsonl" => Allocation at 9,
    variant_answered_on_another_connection: "r-v-wrong-connection.jsonl" => Delivery at 5,
    variant_answered_from_an_earlier_observation: "r-v-answered-from-earlier-observation.jsonl" => RealTime at 7,
    // Version 2, §1.4 rule 2 and §1.5 'Retirement': RetiredRequest from an observation before the
    // retirement; a retirement recording the other disposition; a retired key run again; no
    // verified inclusion before it (condition 2); T_retire not credited, the time between terms
    // not counted (condition 3); a digest of no completed key (condition 1).
    v2_retired_request_before_the_retirement: "r-v2-retired-before-retirement.jsonl" => StatusOrder at 8,
    v2_retirement_records_the_other_disposition: "r-v2-retirement-records-wrong-disposition.jsonl" => Disposition at 9,
    v2_retired_key_completes_again: "r-v2-completes-after-retirement.jsonl" => Retirement at 11,
    v2_retired_without_inclusion: "r-v2-retired-without-inclusion.jsonl" => Retirement at 8,
    v2_retired_before_t_retire: "r-v2-retired-before-t-retire.jsonl" => Retirement at 13,
    v2_retirement_of_an_unknown_digest: "r-v2-retirement-of-an-unknown-digest.jsonl" => Retirement at 9,
    // Version 2, §1.5 'Compacting a closed session', condition 4.
    v2_compacted_before_t_retire: "r-v2-compacted-before-t-retire.jsonl" => Compaction at 7,
    // Version 2, §1.5 'Ticks': a committed position not below the tick's index; a timer run back.
    v2_tick_committed_not_below_its_index: "r-v2-tick-committed-not-below.jsonl" => Ledger at 3,
    v2_tick_reading_runs_back: "r-v2-tick-reading-runs-back.jsonl" => Ledger at 4,
    // Version 2, §1.5 'Inclusion lag', Appendix A: an inclusion of no cut entry; on one voter.
    v2_inclusion_without_a_cut: "r-v2-inclusion-without-cut.jsonl" => Checkpoint at 6,
    v2_inclusion_on_one_voter: "r-v2-inclusion-on-one-voter.jsonl" => Checkpoint at 7,
    // Version 2, §1.1.1: a block outside every reservation; a range number out of order; a held
    // reservation given again with another range.
    v2_block_outside_every_reservation: "r-v2-block-outside-reservations.jsonl" => Reservation at 7,
    v2_range_number_out_of_order: "r-v2-range-number-out-of-order.jsonl" => Reservation at 3,
    v2_range_given_again: "r-v2-range-given-again.jsonl" => Reservation at 4,
    // shop-1: a stock:count: whose result is off; a ship:of: that ships more than is held; a new
    // object's reference to an OID outside the reservations held when it commits (§1.1.1).
    shop_1_stock_result_off: "r-shop-1-stock-result-off.jsonl" => Outcome at 7,
    shop_1_ships_more_than_held: "r-shop-1-ships-more-than-held.jsonl" => Outcome at 7,
    shop_1_reference_outside_reservations: "r-shop-1-reference-outside-reservations.jsonl" => Outcome at 4,
    // Version 2, §1.5 'Closing a session', §0.1: a key of a session runs after a caller saw it
    // closed; §1.4 'A caller's close': another caller's uncertified close; closed with no close.
    v2_completes_after_closed_received: "r-v2-completes-after-closed-received.jsonl" => RealTime at 10,
    v2_close_by_another_caller: "r-v2-close-by-another-caller.jsonl" => Closure at 8,
    v2_closed_without_close: "r-v2-closed-without-close.jsonl" => Unexplained at 7,
    // §2.3: a stale read answering a state its revision does not have; one below its minimum; one
    // of a query that would store, answered with the stored state.
    stale_read_wrong_state: "r-stale-read-wrong-state.jsonl" => StaleRead at 10,
    stale_read_below_minimum: "r-stale-read-below-minimum.jsonl" => StaleRead at 10,
    stale_read_that_stores: "r-stale-read-that-stores.jsonl" => StaleRead at 10,
    // Version 3: a revision counted across homes; a result explained only by the other home's
    // state; a retry at one home answered with the other home's receipt; a completion publishing
    // an OID of another home (§1.1.1, §1.1.2); an entry and an invocation naming a home the header
    // does not list; a completion of a home before its homeCreate; a retry with other declared
    // dependencies answered Committed (BIND-09); ClosedSession at a home the session is open at.
    v3_revision_counted_across_homes: "r-v3-revision-across-homes.jsonl" => LogOrder at 3,
    v3_result_of_the_other_homes_state: "r-v3-state-of-other-home.jsonl" => Outcome at 9,
    v3_receipt_of_the_other_home: "r-v3-receipt-of-other-home.jsonl" => Receipt at 10,
    v3_oid_of_another_home: "r-v3-oid-of-other-home.jsonl" => Allocation at 9,
    v3_entry_of_an_unlisted_home: "r-v3-entry-of-unlisted-home.jsonl" => LogOrder at 5,
    v3_invocation_of_an_unlisted_home: "r-v3-invoke-of-unlisted-home.jsonl" => Delivery at 5,
    v3_completion_before_home_create: "r-v3-completion-before-create.jsonl" => Placement at 5,
    v3_other_declared_answered_committed: "r-v3-conflict-answered-committed.jsonl" => Binding at 13,
    v3_closed_session_at_the_other_home: "r-v3-closed-at-other-home.jsonl" => StatusOrder at 13,
    // Version 3, TESSERA v1.6 §2.3 L966 'Within two entries': two observations of publication of
    // one home in a row while an attempt of the home that reached the leader first, on one
    // channel (§6.5.4), was ready; a NoOp between two that confirms no query, made to make room
    // (§7.2 L2306).
    v3_observations_while_ready: "r-v3-observations-while-ready.jsonl" => Publication at 14,
    v3_entry_to_make_room: "r-v3-entry-to-make-room.jsonl" => Publication at 9,
    // Version 3, §1.2 rule 5 (TM5's slice 5e2): a rejection naming the other home that rests on
    // no observation of publication there, on one after it in the log, or on one committed
    // before its delivery was invoked; for an OID published at or before the observation, spent
    // and named NotYetPublished, not spent and named ObjectGone (§1.1.1, L2162); for an OID the
    // binding does not declare (rule 7: UndeclaredRead) or in no range reserved to the home
    // named (TESSERA v1.6 §1.2 rule 5 'The decision'); an OID found spent and published
    // afterwards (L2281); a home the header does not list. Naming the turn's own home: for an
    // OID of a range that another home's entry showed reserved before the delivery, or ObjectGone
    // for an OID of no range that the home's state holds.
    v3_rests_on_no_observation: "r-v3-rests-on-no-observation.jsonl" => Observed at 7,
    v3_observation_after_the_rejection: "r-v3-observation-after-rejection.jsonl" => Observed at 6,
    v3_observation_before_the_request: "r-v3-observation-before-request.jsonl" => Observed at 7,
    v3_published_at_the_observation: "r-v3-published-at-observation.jsonl" => Spent at 10,
    v3_not_yet_published_but_spent: "r-v3-not-yet-published-but-spent.jsonl" => Spent at 10,
    v3_gone_but_not_spent: "r-v3-gone-but-not-spent.jsonl" => Spent at 7,
    v3_unpublished_and_undeclared: "r-v3-unpublished-undeclared.jsonl" => Outcome at 7,
    v3_unpublished_naming_the_wrong_home: "r-v3-unpublished-names-wrong-home.jsonl" => Range at 7,
    v3_unpublished_outside_every_range: "r-v3-unpublished-outside-every-range.jsonl" => Range at 7,
    v3_own_home_for_reserved_range: "r-v3-own-home-for-reserved-range.jsonl" => Range at 7,
    v3_object_gone_in_no_range: "r-v3-object-gone-in-no-range.jsonl" => Spent at 9,
    v3_published_after_gone: "r-v3-published-after-object-gone.jsonl" => NeverPublished at 13,
    v3_unlisted_home_named: "r-v3-unpublished-at-unlisted-home.jsonl" => Unsupported at 6,
    // Version 4 (slice 5j): within a group the observation still precedes the rejection; an
    // entry of a group the header lacks; a home's entry in another group's log; an index of a
    // group's log given twice.
    v4_one_group_observation_after_the_rejection:
        "r-v4-one-group-observation-after-rejection.jsonl" => Observed at 6,
    v4_entry_of_an_unlisted_group: "r-v4-entry-of-unlisted-group.jsonl" => LogOrder at 5,
    v4_home_in_another_groups_log: "r-v4-home-in-another-groups-log.jsonl" => LogOrder at 5,
    v4_index_twice_in_a_group: "r-v4-index-twice-in-a-group.jsonl" => LogOrder at 7,
    // shop-2 (slice 5j): a result the values contradict; reasons 3 and 9 swapped; a store into a
    // staged deeply immutable object committed; a query that stores answered; one object under
    // two OIDs; a read of the same group's object before its publication; a flag recorded
    // wrong; a publication's result outside its publications; NotYetPublished for an object of
    // another group published before the observation; a query's reason 3 recorded as 9.
    v4_shop_2_sum_contradicted: "r-v4-shop-2-sum-contradicted.jsonl" => Outcome at 9,
    v4_shop_2_mutable_recorded_undeclared:
        "r-v4-shop-2-mutable-recorded-undeclared.jsonl" => Outcome at 6,
    v4_shop_2_undeclared_recorded_cross_home:
        "r-v4-shop-2-undeclared-recorded-cross-home.jsonl" => Outcome at 6,
    v4_shop_2_store_into_immutable_committed:
        "r-v4-shop-2-store-into-immutable-committed.jsonl" => Outcome at 9,
    v4_shop_2_query_that_stores_read: "r-v4-shop-2-query-that-stores-read.jsonl" => Read at 10,
    v4_shop_2_first_entry_two_oids: "r-v4-shop-2-first-entry-two-oids.jsonl" => Outcome at 12,
    v4_shop_2_read_before_publication:
        "r-v4-shop-2-read-before-publication.jsonl" => Outcome at 6,
    v4_shop_2_flag_recorded_false: "r-v4-shop-2-flag-recorded-false.jsonl" => Outcome at 9,
    v4_shop_2_catalogue_result_unpublished:
        "r-v4-shop-2-catalogue-result-unpublished.jsonl" => Outcome at 6,
    v4_shop_2_unpublished_but_published:
        "r-v4-shop-2-unpublished-but-published.jsonl" => Spent at 10,
    v4_shop_2_count_of_kept_undeclared_read:
        "r-v4-shop-2-count-of-kept-undeclared-read.jsonl" => Unexplained at 10,
    // The reads of what is kept as requests: countOfKept: undeclared recorded 3 (it is 9);
    // relabelKept of a kept deeply immutable object committed (it is 4); in version 2, a kept
    // shelf's old label read after relabelKept.
    v4_shop_2_count_of_kept_undeclared_recorded_3:
        "r-v4-shop-2-count-of-kept-undeclared-recorded-3.jsonl" => Outcome at 9,
    v4_shop_2_relabel_kept_committed:
        "r-v4-shop-2-relabel-kept-committed.jsonl" => Outcome at 12,
    v2_shop_2_label_after_relabel: "r-v2-shop-2-label-after-relabel.jsonl" => Outcome at 10,
    // The publications of slices 5e5c and 5e6: a sum along links the labels contradict; a
    // holder's first entry answered with an OID of the holder's own publication; a link holding
    // a staged mutable object committed (it is 4); a holder of a declared mutable object recorded
    // 4 (it is 3, as the reads give it).
    v4_shop_2_sum_along_links_contradicted:
        "r-v4-shop-2-sum-along-links-contradicted.jsonl" => Outcome at 15,
    v4_shop_2_holder_first_its_own: "r-v4-shop-2-holder-first-its-own.jsonl" => Outcome at 12,
    v4_shop_2_link_holding_mutable_committed:
        "r-v4-shop-2-link-holding-mutable-committed.jsonl" => Outcome at 6,
    v4_shop_2_holder_of_mutable_recorded_4:
        "r-v4-shop-2-holder-of-mutable-recorded-4.jsonl" => Outcome at 6,
    // Version 5, the dependency set (§1.3 L582, §2.1 L923 and L925; the format): an object
    // changed and not named; an object the completion publishes, one of another home and an OID
    // under which nothing is published named; an object named twice, and out of order; a version
    // that differs with no change between; a sale that reads the count naming nothing; shop-2's
    // labelOf: not naming its own blob; and LimitExceeded(dependencySet) at a home of one object
    // (Appendix A L3332, §2.5 row 1).
    v5_changed_not_a_dependency: "r-v5-changed-not-a-dependency.jsonl" => Dependencies at 4,
    v5_dependency_it_publishes: "r-v5-dependency-it-publishes.jsonl" => Dependencies at 4,
    v5_dependency_of_another_home:
        "r-v5-dependency-of-another-home.jsonl" => Dependencies at 6,
    v5_dependency_not_published: "r-v5-dependency-not-published.jsonl" => Dependencies at 4,
    v5_dependency_twice: "r-v5-dependency-twice.jsonl" => Dependencies at 4,
    v5_dependencies_out_of_order: "r-v5-dependencies-out-of-order.jsonl" => Dependencies at 4,
    v5_versions_differ_without_change:
        "r-v5-versions-differ-without-change.jsonl" => Dependencies at 7,
    v5_sale_without_dependencies: "r-v5-sale-without-dependencies.jsonl" => Dependencies at 4,
    v5_shop_2_read_without_its_shelf:
        "r-v5-shop-2-read-without-its-shelf.jsonl" => Dependencies at 7,
    v5_dependency_set_refusal_unfounded:
        "r-v5-dependency-set-refusal-unfounded.jsonl" => NotAdmitted at 4,
    // Edition 18 R7: a query failure NotYetPublished whose detail is the reference alone.
    v5_query_failure_detail_a_reference:
        "r-v5-query-failure-detail-a-reference.jsonl" => Unexplained at 8,
    // Version 6, the format's 'OIDs and reservations' (TESSERA v1.6 §1.2 rule 5, §1.1.2): an OID
    // no event reserves named for home 3; one whose range is reserved after the reply recording
    // the decision; the turn's own home named for an OID of home 3's range reserved, by an event
    // alone, before the request.
    v6_unpublished_unreserved: "r-v6-unpublished-unreserved.jsonl" => Range at 7,
    v6_reserved_after_the_reply: "r-v6-reserved-after-the-reply.jsonl" => Range at 7,
    v6_own_home_for_reserved_range: "r-v6-own-home-for-reserved-range.jsonl" => Range at 7,
    // Version 6, the format's 'Events', §1.1.1: a rangeReservation before the event reserving its
    // range; a further reservation numbered out of order, one overlapping the header's first,
    // and one range given two events.
    v6_range_reservation_without_event:
        "r-v6-range-reservation-without-event.jsonl" => Reservation at 5,
    v6_reservation_out_of_order: "r-v6-reservation-out-of-order.jsonl" => Reservation at 5,
    v6_reservation_overlaps: "r-v6-reservation-overlaps.jsonl" => Reservation at 5,
    v6_reservation_given_twice: "r-v6-reservation-given-twice.jsonl" => Reservation at 6,
    // shop-2's republish: (version 6): a published mutable object answered unchanged (§1.1.3,
    // it is 4); one of another home recorded CrossHomeTransaction (L325: it is 4, not 3); a
    // deeply immutable one answered unchanged that publishes an object (it publishes nothing).
    v6_shop_2_republish_mutable_committed:
        "r-v6-shop-2-republish-mutable-committed.jsonl" => Outcome at 6,
    v6_shop_2_republish_cross_home_recorded_3:
        "r-v6-shop-2-republish-cross-home-recorded-3.jsonl" => Outcome at 6,
    v6_shop_2_republish_publishes: "r-v6-shop-2-republish-publishes.jsonl" => Outcome at 9,
    // Version 7, §1.5 condition 4 and L868: a session the range first closed compacted on an
    // inclusion before the range's, and one the wider range first closed on the narrower one's.
    v7_compaction_before_the_range_delay:
        "r-v7-compaction-before-the-range-delay.jsonl" => Compaction at 13,
    v7_compaction_from_the_narrower_range:
        "r-v7-compaction-from-the-narrower-range.jsonl" => Compaction at 12,
    // Version 7, §1.5 'Closing a session', §1.4 rule 4 and its order: a key admitted under a
    // session after a range that holds it; ClosedSession and closed for a session outside the
    // range; ClosedSession for a compacted session that a later range holds.
    v7_admitted_after_the_range: "r-v7-admitted-after-the-range.jsonl" => Admission at 5,
    v7_closed_outside_the_range: "r-v7-closed-outside-the-range.jsonl" => StatusOrder at 6,
    v7_close_answered_outside_the_range:
        "r-v7-close-answered-outside-the-range.jsonl" => Unexplained at 5,
    v7_closed_after_compaction: "r-v7-closed-after-compaction.jsonl" => StatusOrder at 13,
    // Version 8, §1.5 conditions 1, 2 and 4, 'Pinned sessions' (L875, L877), L2884: a run that
    // holds a session open at the home; a range outside the certified coverage; a run compacted
    // before T_retire since the inclusion of the wider range that first closed two of its
    // sessions; a run with a completion not retired.
    v8_compact_range_holds_an_open_session:
        "r-v8-compact-range-holds-an-open-session.jsonl" => Compaction at 15,
    v8_range_without_certification:
        "r-v8-range-without-certification.jsonl" => Compaction at 11,
    v8_compact_range_before_t_retire:
        "r-v8-compact-range-before-t-retire.jsonl" => Compaction at 11,
    v8_completion_not_retired: "r-v8-completion-not-retired.jsonl" => Compaction at 10,
    // Version 8, the record of dispositions (§1.5 L851, L852, L857, L860; §7.3 step 12): an
    // admitted session left out, named without an admission, or named outside the run (a marker's
    // session the range absorbed); a key of an absorbed marker's session answered NoAdmissions.
    v8_admitted_leaves_out_an_admission:
        "r-v8-admitted-leaves-out-an-admission.jsonl" => Disposition at 14,
    v8_admitted_without_admission: "r-v8-admitted-without-admission.jsonl" => Disposition at 7,
    v8_admitted_outside_the_run: "r-v8-admitted-outside-the-run.jsonl" => Disposition at 18,
    v8_absorbed_marker_answered_no_admissions:
        "r-v8-absorbed-marker-answered-no-admissions.jsonl" => Disposition at 21,
    // Version 8, §1.5 'Compacting a closed session', L869: a key admitted under a session that a
    // retired range holds.
    v8_admitted_after_the_compaction:
        "r-v8-admitted-after-the-compaction.jsonl" => Admission at 9,
    // Version 9, the home's changes (§6.4.1 L1613, L1618, L1627; §6.4.5 L1800; the format): out
    // of the lifecycle's order; naming no item; naming a compacted item again; registered before
    // the journal registered it, dispatching before it authorized the attempt, resolved before it
    // resolved the effect, compacted before it acknowledged it; unresolvedDelivery left with no
    // reconciliation; an unresolved item compacted (no discard); a journal call where the profile
    // dispatches nothing.
    v9_change_out_of_order: "r-v9-change-out-of-order.jsonl" => Outbox at 11,
    v9_change_names_no_item: "r-v9-change-names-no-item.jsonl" => Outbox at 9,
    v9_compacted_named_again: "r-v9-compacted-named-again.jsonl" => Outbox at 18,
    v9_registered_before_registration:
        "r-v9-registered-before-registration.jsonl" => Outbox at 10,
    v9_dispatching_before_authorized:
        "r-v9-dispatching-before-authorized.jsonl" => Outbox at 11,
    v9_resolved_before_report: "r-v9-resolved-before-report.jsonl" => Outbox at 14,
    v9_compacted_before_acknowledged:
        "r-v9-compacted-before-acknowledged.jsonl" => Outbox at 17,
    v9_unresolved_left_without_reconciliation:
        "r-v9-unresolved-left-without-reconciliation.jsonl" => Outbox at 16,
    v9_compacted_unresolved: "r-v9-compacted-unresolved.jsonl" => Outbox at 16,
    v9_no_dispatch_journal: "r-v9-no-dispatch-journal.jsonl" => Outbox at 9,
    // Version 9, the journal (§6.4.1 L1607 to L1618, §6.4.2 L1649, §7.6 L2674): a registration
    // of other than the key's complete association; an attempt authorized for an unregistered
    // effect, after the effect is resolved, under a number given already; for a recipient
    // without idempotency, a second attempt while one is outstanding and after an unknown
    // outcome with no reconciliation.
    v9_register_not_the_association:
        "r-v9-register-not-the-association.jsonl" => Journal at 12,
    v9_authorized_unregistered: "r-v9-authorized-unregistered.jsonl" => Journal at 9,
    v9_authorized_after_resolved: "r-v9-authorized-after-resolved.jsonl" => Journal at 16,
    v9_attempt_given_again: "r-v9-attempt-given-again.jsonl" => Journal at 13,
    v9_second_attempt_outstanding: "r-v9-second-attempt-outstanding.jsonl" => Journal at 14,
    v9_attempt_after_unknown_outcome:
        "r-v9-attempt-after-unknown-outcome.jsonl" => Journal at 16,
    // Version 9, the recipient (§6.4.1 L1637, §6.4.2 L1641 to L1649, §7.6 L2673): a dispatch with
    // no authorization, and a blind retry after an unknown outcome; a second order under one
    // attempt without idempotency; an idempotent recipient's second order, and the defect's
    // exists with no order; an instruction's revision not its item's; create to an idempotent
    // recipient; crashed from one that is not the defect.
    v9_dispatch_without_authorization:
        "r-v9-dispatch-without-authorization.jsonl" => Recipient at 12,
    v9_dispatch_after_unknown_outcome:
        "r-v9-dispatch-after-unknown-outcome.jsonl" => Recipient at 15,
    // TESSERA v1.6's fifth draft, §6.4.2 L1649: a reconciliation allows another attempt at a
    // recipient without idempotency after an ambiguous call made the order.
    v9_another_after_an_order: "r-v9-another-after-an-order.jsonl" => Journal at 16,
    v9_second_order_under_one_attempt:
        "r-v9-second-order-under-one-attempt.jsonl" => Recipient at 14,
    v9_created_twice: "r-v9-created-twice.jsonl" => Recipient at 17,
    v9_seen_before_create: "r-v9-seen-before-create.jsonl" => Recipient at 17,
    v9_order_not_the_item: "r-v9-order-not-the-item.jsonl" => Recipient at 13,
    v9_create_to_an_idempotent_recipient:
        "r-v9-create-to-an-idempotent-recipient.jsonl" => Recipient at 13,
    v9_crashed_not_the_defect: "r-v9-crashed-not-the-defect.jsonl" => Recipient at 13,
    // Version 9, the refusal OutboxBacklogExceeded (§2.4 L1033, L1034, §7.3 item 3): a sale sold
    // out and a reorder above its threshold, which enqueue nothing; a sale with the group's
    // outbox empty; a lookup.
    v9_backlog_sold_out: "r-v9-backlog-sold-out.jsonl" => NotAdmitted at 10,
    v9_backlog_reorder_not_below: "r-v9-backlog-reorder-not-below.jsonl" => NotAdmitted at 10,
    v9_backlog_empty_outbox: "r-v9-backlog-empty-outbox.jsonl" => NotAdmitted at 19,
    v9_backlog_to_a_lookup: "r-v9-backlog-to-a-lookup.jsonl" => NotAdmitted at 10,
    // The format: stock-1's replenish:reorderingBelow: is version 9's, unsupported in version 8.
    v8_reordering_before_version_9:
        "r-v8-reordering-before-version-9.jsonl" => Unsupported at 4,
    // Version 10, the format's stock-1 (§7.2 L2144): two sales in one request recorded sold out
    // at a count of 2, committed below 2, the count falling by 1, the two instructions the other
    // way round, one instruction, and ordinals 2 and 1; refused OutboxBacklogExceeded while sold
    // out (§2.4 L1034); and in a version 9 history, unsupported.
    v10_two_sales_not_sold_out: "r-v10-two-sales-not-sold-out.jsonl" => Outcome at 7,
    v10_two_sales_below_two_committed:
        "r-v10-two-sales-below-two-committed.jsonl" => Outcome at 7,
    v10_two_sales_count_off: "r-v10-two-sales-count-off.jsonl" => Outcome at 7,
    v10_two_sales_instructions_swapped:
        "r-v10-two-sales-instructions-swapped.jsonl" => Outcome at 7,
    v10_two_sales_one_instruction: "r-v10-two-sales-one-instruction.jsonl" => Outbox at 7,
    v10_two_sales_ordinals_reversed: "r-v10-two-sales-ordinals-reversed.jsonl" => Outbox at 7,
    v10_backlog_two_sales_sold_out:
        "r-v10-backlog-two-sales-sold-out.jsonl" => NotAdmitted at 10,
    v9_two_sales_before_version_10:
        "r-v9-two-sales-before-version-10.jsonl" => Unsupported at 7,
    // Version 10, one key and two items (§6.4.1 L1607, L1609, L1613, L1637, §7.6 L2674, L2675;
    // the format: "The items of one key are registered together, in one entry"): a first
    // registration that takes effect with one of the two items, with both the other way round,
    // and with an item of another key; another association answered registered where the journal
    // holds the first; the same association again, and one of a key it holds none of, answered
    // quarantined; an item named only by a quarantined association authorized; one item of the
    // key registered without the other; the second item compacted on the first's compaction
    // evidence, dispatching on the first's authorization, resolved on the first's report, and
    // dispatched naming the first's ordinal.
    v10_register_one_of_two: "r-v10-register-one-of-two.jsonl" => Journal at 9,
    v10_register_out_of_order: "r-v10-register-out-of-order.jsonl" => Journal at 9,
    v10_register_item_of_another_key:
        "r-v10-register-item-of-another-key.jsonl" => Journal at 12,
    v10_replacement_registered: "r-v10-replacement-registered.jsonl" => Journal at 10,
    v10_re_registration_quarantined:
        "r-v10-re-registration-quarantined.jsonl" => Journal at 10,
    v10_quarantined_without_registration:
        "r-v10-quarantined-without-registration.jsonl" => Journal at 10,
    v10_quarantined_cannot_authorize:
        "r-v10-quarantined-cannot-authorize.jsonl" => Journal at 14,
    v10_registered_one_without_the_other:
        "r-v10-registered-one-without-the-other.jsonl" => Outbox at 10,
    v10_compacted_on_the_others_evidence:
        "r-v10-compacted-on-the-others-evidence.jsonl" => Outbox at 23,
    v10_dispatching_on_the_others_authorization:
        "r-v10-dispatching-on-the-others-authorization.jsonl" => Outbox at 12,
    v10_resolved_on_the_others_report:
        "r-v10-resolved-on-the-others-report.jsonl" => Outbox at 18,
    v10_order_of_the_other_ordinal:
        "r-v10-order-of-the-other-ordinal.jsonl" => Recipient at 13,
    // Version 11 (§6.4.1 L1627, L1629, L1631; the format's `forget`, "The change's evidence is a
    // lookup of it answered unknown after a forget of it"): registered to unresolvedDelivery on a
    // lookup answered unknown with no forget, on a forget with no lookup, on a lookup before the
    // forget, from pending, and under attempt 1; a resolved item to unresolvedDelivery; the item
    // registered again by its home, answered registered, and while dispatching, unavailable; a
    // resolved item compacted after the journal forgot it unacknowledged; left on a lost
    // reconciliation; and the journal's answers after a forget: a lookup registered, an
    // authorize authorized, a report resolved, an acknowledge acknowledged, a reconcile
    // retryable; a forget answered forgotten for an effect never registered and unknown for one
    // registered; an authorize answered unknown for an effect registered.
    v11_registered_unresolved_without_forget:
        "r-v11-registered-unresolved-without-forget.jsonl" => Outbox at 17,
    v11_registered_unresolved_without_lookup:
        "r-v11-registered-unresolved-without-lookup.jsonl" => Outbox at 17,
    v11_lookup_before_the_forget: "r-v11-lookup-before-the-forget.jsonl" => Outbox at 18,
    v11_pending_unresolved: "r-v11-pending-unresolved.jsonl" => Outbox at 12,
    v11_unresolved_under_another_attempt:
        "r-v11-unresolved-under-another-attempt.jsonl" => Outbox at 18,
    v11_resolved_to_unresolved: "r-v11-resolved-to-unresolved.jsonl" => Outbox at 23,
    v11_registered_again: "r-v11-registered-again.jsonl" => Journal at 18,
    v11_registered_again_while_dispatching:
        "r-v11-registered-again-while-dispatching.jsonl" => Journal at 19,
    v11_compacted_after_forget: "r-v11-compacted-after-forget.jsonl" => Outbox at 23,
    v11_left_on_a_lost_reconcile: "r-v11-left-on-a-lost-reconcile.jsonl" => Outbox at 20,
    v11_lookup_known_after_forget: "r-v11-lookup-known-after-forget.jsonl" => Journal at 17,
    v11_authorized_after_forget: "r-v11-authorized-after-forget.jsonl" => Journal at 17,
    v11_report_resolved_after_forget:
        "r-v11-report-resolved-after-forget.jsonl" => Journal at 20,
    v11_acknowledged_after_forget: "r-v11-acknowledged-after-forget.jsonl" => Journal at 22,
    v11_reconciled_after_forget: "r-v11-reconciled-after-forget.jsonl" => Journal at 19,
    v11_forgotten_never_registered:
        "r-v11-forgotten-never-registered.jsonl" => Journal at 10,
    v11_forget_of_a_known_effect_unknown:
        "r-v11-forget-of-a-known-effect-unknown.jsonl" => Journal at 16,
    v11_authorize_unknown_while_known:
        "r-v11-authorize-unknown-while-known.jsonl" => Journal at 16,
    // The fifth draft, §6.4.2 L1649, §6.4.1 L1631: a call that reaches the recipient after a
    // reconciliation answered its attempt cannot be that attempt's late packet.
    v11_packet_after_reconciliation:
        "r-v11-packet-after-reconciliation.jsonl" => Recipient at 16,

    // Version 12 (slice tessera-checker-v12), a call to the recipient: authorized by no answer, or
    // only after it was sent (§6.4.1 L1613), or resumed without idempotency after a lookup (§6.4.2
    // L1649, §7.8 L2874); sent after its leader found the registration lost (§6.4.1 L1631); without
    // idempotency, still to arrive when a reconciliation allows another attempt, the reconciliation
    // rejected, or sent after it; a second under one attempt; sent for the first time by the leader
    // whose home holds the item unresolved (L1651, §7.8 L2877), or sent again after a refusal
    // (L1649); after a definite outcome (L1649); and at an idempotent recipient a late packet that
    // makes a second order (L1647).
    v12_attempt_never_authorized:
        "r-v12-attempt-never-authorized.jsonl" => Recipient at 13,
    v12_authorized_after_sent: "r-v12-authorized-after-sent.jsonl" => Recipient at 13,
    v12_resumed_by_lookup: "r-v12-resumed-by-lookup.jsonl" => Recipient at 13,
    v12_sent_after_the_loss: "r-v12-sent-after-the-loss.jsonl" => Recipient at 17,
    v12_held_attempt_after_the_loss:
        "r-v12-held-attempt-after-the-loss.jsonl" => Recipient at 16,
    v12_another_in_flight: "r-v12-another-in-flight.jsonl" => Journal at 17,
    v12_another_at_the_time_of_sending:
        "r-v12-another-at-the-time-of-sending.jsonl" => Journal at 17,
    v12_held_unsent_at_another: "r-v12-held-unsent-at-another.jsonl" => Recipient at 21,
    v12_second_call_of_an_attempt:
        "r-v12-second-call-of-an-attempt.jsonl" => Recipient at 14,
    v12_second_call_before_the_refusal:
        "r-v12-second-call-before-the-refusal.jsonl" => Recipient at 14,
    v12_retry_while_unresolved: "r-v12-retry-while-unresolved.jsonl" => Recipient at 17,
    v12_sent_while_unresolved: "r-v12-sent-while-unresolved.jsonl" => Recipient at 16,
    v12_sent_before_the_answer: "r-v12-sent-before-the-answer.jsonl" => Recipient at 17,
    // What a resolution rests on (§6.4.2 L1651, §7.8 L2876): stating that no order was made with a
    // call in flight, or one held unsent and sent after it, or after an order was made; on an order
    // found where none was made; and a second order after the one found.
    v12_no_order_in_flight: "r-v12-no-order-in-flight.jsonl" => Journal at 15,
    v12_held_unsent_at_no_order: "r-v12-held-unsent-at-no-order.jsonl" => Recipient at 21,
    v12_no_order_after_one_made: "r-v12-no-order-after-one-made.jsonl" => Journal at 16,
    v12_order_found_where_none: "r-v12-order-found-where-none.jsonl" => Journal at 15,
    v12_order_found_after_a_refusal:
        "r-v12-order-found-after-a-refusal.jsonl" => Journal at 16,
    v12_second_order_after_the_one_found:
        "r-v12-second-order-after-the-one-found.jsonl" => Recipient at 20,
    // The two rules at an idempotent recipient (L1651), and what no reconciliation releases.
    v12_idempotent_sent_while_unresolved:
        "r-v12-idempotent-sent-while-unresolved.jsonl" => Recipient at 16,
    v12_given_up_sent_beside_another:
        "r-v12-given-up-sent-beside-another.jsonl" => Recipient at 19,
    v12_given_up_sent_after_the_order_found:
        "r-v12-given-up-sent-after-the-order-found.jsonl" => Recipient at 19,
    v12_given_up_in_flight_at_no_order:
        "r-v12-given-up-in-flight-at-no-order.jsonl" => Recipient at 17,
    v12_idempotent_no_order_in_flight:
        "r-v12-idempotent-no-order-in-flight.jsonl" => Journal at 17,
    v12_idempotent_held_unsent_at_no_order:
        "r-v12-idempotent-held-unsent-at-no-order.jsonl" => Recipient at 21,
    v12_idempotent_no_order_after_one_made:
        "r-v12-idempotent-no-order-after-one-made.jsonl" => Journal at 16,
    // An attempt let stand on idempotency alone is not answered (§6.4.1 L1631, §7.8 L2880).
    v12_let_stand_in_flight_at_no_order:
        "r-v12-let-stand-in-flight-at-no-order.jsonl" => Journal at 23,
    // A resolution stands (§6.4.1 L1618, L1631, §7.8 L2878): another attempt allowed after it,
    // before and after the journal lost it, and one authorized after.
    v12_another_after_a_resolution:
        "r-v12-another-after-a-resolution.jsonl" => Journal at 16,
    v12_another_after_a_lost_resolution:
        "r-v12-another-after-a-lost-resolution.jsonl" => Journal at 18,
    v12_authorized_after_a_lost_resolution:
        "r-v12-authorized-after-a-lost-resolution.jsonl" => Journal at 19,
    v12_after_a_definite_outcome:
        "r-v12-after-a-definite-outcome.jsonl" => Recipient at 15,
    v12_late_packet_created_again:
        "r-v12-late-packet-created-again.jsonl" => Recipient at 19,
    // Version 12's requests of `shop-2` and the price list; before it they are unsupported.
    v12_count_of_wrong: "r-v12-count-of-wrong.jsonl" => Outcome at 4,
    v12_count_of_absent_label: "r-v12-count-of-absent-label.jsonl" => Outcome at 4,
    v12_count_of_changes_the_root: "r-v12-count-of-changes-the-root.jsonl" => Outcome at 4,
    v12_count_of_without_a_dependency:
        "r-v12-count-of-without-a-dependency.jsonl" => Dependencies at 4,
    v12_count_of_allocation_exhausted:
        "r-v12-count-of-allocation-exhausted.jsonl" => NotAdmitted at 4,
    v12_fifteen_of_sixteen: "r-v12-fifteen-of-sixteen.jsonl" => Outbox at 4,
    v12_enqueued_out_of_order: "r-v12-enqueued-out-of-order.jsonl" => Outcome at 4,
    v12_enqueued_and_changed: "r-v12-enqueued-and-changed.jsonl" => Outcome at 4,
    v12_seventeen_effects: "r-v12-seventeen-effects.jsonl" => Unsupported at 4,
    v12_fifteen_registered: "r-v12-fifteen-registered.jsonl" => Journal at 6,
    v12_backlog_of_no_effect: "r-v12-backlog-of-no-effect.jsonl" => NotAdmitted at 7,
    v12_keep_items_without_the_list:
        "r-v12-keep-items-without-the-list.jsonl" => Outcome at 4,
    v12_keep_items_root_unchanged: "r-v12-keep-items-root-unchanged.jsonl" => Outcome at 4,
    v12_kept_item_immutable: "r-v12-kept-item-immutable.jsonl" => Observation at 7,
    v12_price_list_without_the_list:
        "r-v12-price-list-without-the-list.jsonl" => Outcome at 4,
    v11_price_list_with_the_list: "r-v11-price-list-with-the-list.jsonl" => Outcome at 4,
    v11_count_of_request: "r-v11-count-of-request.jsonl" => Unsupported at 4,
    v11_enqueue_many: "r-v11-enqueue-many.jsonl" => Unsupported at 4,
    v11_keep_items: "r-v11-keep-items.jsonl" => Unsupported at 4,

    // Version 13. The identity authority's steps (§6.4.3, §6.4.1), and a machine of a fenced
    // lineage that answers or runs a key once a later one is in service.
    v13_fence_falls: "r-v13-fence-falls.jsonl" => Lineage at 17,
    v13_fenced_twice: "r-v13-fenced-twice.jsonl" => Lineage at 17,
    v13_service_of_a_fenced_lineage: "r-v13-service-of-a-fenced-lineage.jsonl" => Lineage at 14,
    v13_old_lineage_answers_after_service: "r-v13-old-lineage-answers-after-service.jsonl" => Lineage at 19,
    v13_old_lineage_runs_after_service: "r-v13-old-lineage-runs-after-service.jsonl" => Lineage at 18,

    // Version 13. The home's fence (§6.4.3 step 3; §7.6 L2688, finding 49): what it holds, and
    // what comes before it.
    v13_fence_not_the_authoritys: "r-v13-fence-not-the-authoritys.jsonl" => Fence at 13,
    v13_fence_leaves_a_lineage_out: "r-v13-fence-leaves-a-lineage-out.jsonl" => Fence at 18,
    v13_fence_new_at_a_restored_home: "r-v13-fence-new-at-a-restored-home.jsonl" => Fence at 13,
    v13_fence_new_at_a_lost_home: "r-v13-fence-new-at-a-lost-home.jsonl" => Fence at 22,
    v13_lost_home_says_closed: "r-v13-lost-home-says-closed.jsonl" => Incomplete at 27,
    v13_lost_home_sheds_an_old_session: "r-v13-lost-home-sheds-an-old-session.jsonl" => Incomplete at 27,
    v13_lost_home_compacts_an_old_session: "r-v13-lost-home-compacts-an-old-session.jsonl" => Compaction at 29,
    v13_lost_home_restored_again: "r-v13-lost-home-restored-again.jsonl" => Incomplete at 33,
    v13_fence_with_other_ranges: "r-v13-fence-with-other-ranges.jsonl" => Fence at 13,
    v13_fence_before_the_authoritys: "r-v13-fence-before-the-authoritys.jsonl" => Fence at 12,
    v13_entry_before_the_fence: "r-v13-entry-before-the-fence.jsonl" => Fence at 13,
    v13_refused_before_the_fence: "r-v13-refused-before-the-fence.jsonl" => Fence at 13,
    v13_stale_before_the_fence: "r-v13-stale-before-the-fence.jsonl" => Fence at 15,

    // Version 13. The return to service (§6.4.3 steps 4 and 6; finding 44).
    v13_in_service_before_the_authority: "r-v13-in-service-before-the-authority.jsonl" => Service at 14,
    v13_in_service_never_declared: "r-v13-in-service-never-declared.jsonl" => Service at 14,
    v13_in_service_again_advances: "r-v13-in-service-again-advances.jsonl" => Service at 17,
    v13_admitted_before_service: "r-v13-admitted-before-service.jsonl" => Service at 17,
    v13_observed_before_service: "r-v13-observed-before-service.jsonl" => Service at 16,
    v13_answered_before_the_authority: "r-v13-answered-before-the-authority.jsonl" => Service at 15,
    v13_shed_before_service: "r-v13-shed-before-service.jsonl" => Service at 15,
    v13_unreconciled_lookup: "r-v13-unreconciled-lookup.jsonl" => Service at 15,
    v13_unreconciled_at_the_first_lineage: "r-v13-unreconciled-at-the-first-lineage.jsonl" => Service at 13,

    // Version 13. What runs: once across lineages (§1.4), under a session of its own lineage
    // (§6.4.3, §6.4.1), on the state of the backup, which a late finding leaves as it is (finding
    // 43).
    v13_runs_twice: "r-v13-runs-twice.jsonl" => DuplicateApplication at 18,
    v13_old_session_admitted: "r-v13-old-session-admitted.jsonl" => FencedSession at 18,
    v13_old_session_admitted_when_complete: "r-v13-old-session-admitted-when-complete.jsonl" => FencedSession at 20,
    v13_later_session_in_the_old_lineage: "r-v13-later-session-in-the-old-lineage.jsonl" => FencedSession at 15,
    v13_state_beyond_the_position: "r-v13-state-beyond-the-position.jsonl" => Outcome at 18,
    v13_late_changes_the_state: "r-v13-late-changes-the-state.jsonl" => Observation at 20,

    // Version 13. What a restored home does not know (§1.4 'What a restored table does not
    // determine', rules 4 to 6; §6.4.4; §1.5, condition 5).
    v13_unknown_key_observed_closed: "r-v13-unknown-key-observed-closed.jsonl" => Incomplete at 18,
    v13_unknown_key_answered_closed: "r-v13-unknown-key-answered-closed.jsonl" => Incomplete at 18,
    v13_unknown_key_unrecorded: "r-v13-unknown-key-unrecorded.jsonl" => Incomplete at 18,
    v13_closed_before_the_backup: "r-v13-closed-before-the-backup.jsonl" => Incomplete at 10,
    v13_shed_under_the_fence: "r-v13-shed-under-the-fence.jsonl" => Incomplete at 18,
    v13_shed_after_a_proof_for_one_key: "r-v13-shed-after-a-proof-for-one-key.jsonl" => Incomplete at 19,
    v13_incomplete_run_compacted: "r-v13-incomplete-run-compacted.jsonl" => Compaction at 26,
    v13_incomplete_session_compacted: "r-v13-incomplete-session-compacted.jsonl" => Compaction at 21,
    v13_range_leaves_out_the_late: "r-v13-range-leaves-out-the-late.jsonl" => Disposition at 32,

    // Version 13. Proofs (§6.4.4): true of the issuing lineage's whole log, and about a session of
    // it.
    v13_complete_lacks_a_completion: "r-v13-complete-lacks-a-completion.jsonl" => Proof at 17,
    v13_complete_by_the_later_lineage: "r-v13-complete-by-the-later-lineage.jsonl" => Proof at 27,
    v13_complete_beyond_the_fence: "r-v13-complete-beyond-the-fence.jsonl" => Proof at 18,
    v13_complete_by_the_serving_lineage: "r-v13-complete-by-the-serving-lineage.jsonl" => Proof at 17,
    v13_not_admitted_but_ran: "r-v13-not-admitted-but-ran.jsonl" => Proof at 17,
    v13_not_admitted_of_another_session: "r-v13-not-admitted-of-another-session.jsonl" => Proof at 19,
    v13_not_admitted_by_a_lineage_without_the_session: "r-v13-not-admitted-by-a-lineage-without-the-session.jsonl" => Proof at 27,
    v13_late_never_completed: "r-v13-late-never-completed.jsonl" => Proof at 17,
    v13_late_in_the_state: "r-v13-late-in-the-state.jsonl" => Proof at 17,
    v13_late_with_another_outcome: "r-v13-late-with-another-outcome.jsonl" => Proof at 17,
    v13_late_with_another_binding: "r-v13-late-with-another-binding.jsonl" => Proof at 17,
    v13_late_without_its_effect: "r-v13-late-without-its-effect.jsonl" => Proof at 17,
    v13_late_with_another_receipt: "r-v13-late-with-another-receipt.jsonl" => Proof at 16,
    v13_late_receipt_not_the_one_given: "r-v13-late-receipt-not-the-one-given.jsonl" => Proof at 17,
    v13_late_by_another_lineage: "r-v13-late-by-another-lineage.jsonl" => Proof at 16,
    v13_decided_of_no_finding: "r-v13-decided-of-no-finding.jsonl" => Proof at 17,

    // Version 13. What an earlier lineage carried out or gave, denied or changed (§1.4 'Across
    // restoration').
    v13_committed_request_denied: "r-v13-committed-request-denied.jsonl" => Denial at 18,
    v13_committed_request_answered_closed: "r-v13-committed-request-answered-closed.jsonl" => Denial at 18,
    v13_session_answered_without_admissions: "r-v13-session-answered-without-admissions.jsonl" => Denial at 18,
    v13_receipt_changed_across: "r-v13-receipt-changed-across.jsonl" => Receipt at 19,

    // Version 13. What stands beside an answer (§2.3; findings 43 and 48).
    v13_answer_without_lineages: "r-v13-answer-without-lineages.jsonl" => AnswerLineages at 21,
    v13_answer_names_the_serving_lineage_twice: "r-v13-answer-names-the-serving-lineage-twice.jsonl" => AnswerLineages at 21,
    v13_read_names_the_old_lineage: "r-v13-read-names-the-old-lineage.jsonl" => AnswerLineages at 19,
    v13_first_lineage_names_lineages: "r-v13-first-lineage-names-lineages.jsonl" => AnswerLineages at 14,
    v13_late_missing: "r-v13-late-missing.jsonl" => Late at 21,
    v13_late_names_the_old_revision: "r-v13-late-names-the-old-revision.jsonl" => Late at 21,
    v13_late_beside_a_restored_key: "r-v13-late-beside-a-restored-key.jsonl" => Late at 21,
    v13_retired_without_late: "r-v13-retired-without-late.jsonl" => Late at 25,
    v13_late_rejection_over_the_receipt: "r-v13-late-rejection-over-the-receipt.jsonl" => Late at 23,

    // Version 13. Allocation (§1.1.1), elapsed time (§1.5) and the log.
    v13_block_of_the_abandoned_range: "r-v13-block-of-the-abandoned-range.jsonl" => Reservation at 16,
    v13_effect_of_the_abandoned_block: "r-v13-effect-of-the-abandoned-block.jsonl" => Allocation at 18,
    v13_range_given_again: "r-v13-range-given-again.jsonl" => Reservation at 13,
    v13_event_reserves_an_old_range: "r-v13-event-reserves-an-old-range.jsonl" => Reservation at 17,
    v13_abandoned_oid_not_yet_published: "r-v13-abandoned-oid-not-yet-published.jsonl" => Spent at 18,
    v13_time_across_the_restoration: "r-v13-time-across-the-restoration.jsonl" => Retirement at 14,
    v13_begins_at_another_index: "r-v13-begins-at-another-index.jsonl" => LogOrder at 13,

    // Version 13. Deliveries (the format), stale reads (§2.3) and effects (§6.4.1 L1637; finding
    // 43).
    v13_connection_of_two_lineages: "r-v13-connection-of-two-lineages.jsonl" => Delivery at 17,
    v13_lineage_not_listed: "r-v13-lineage-not-listed.jsonl" => Delivery at 12,
    v13_stale_names_the_old_lineage: "r-v13-stale-names-the-old-lineage.jsonl" => StaleRead at 18,
    v13_stale_at_the_old_lineages_position: "r-v13-stale-at-the-old-lineages-position.jsonl" => StaleRead at 18,
    v13_late_effect_in_the_outbox: "r-v13-late-effect-in-the-outbox.jsonl" => Outbox at 17,
    v13_late_effect_authorized: "r-v13-late-effect-authorized.jsonl" => RestoredDispatch at 20,

    // Version 13, more of the same.
    v13_fenced_by_an_earlier_lineage: "r-v13-fenced-by-an-earlier-lineage.jsonl" => Lineage at 17,
    v13_service_declared_twice: "r-v13-service-declared-twice.jsonl" => Lineage at 17,
    v13_fence_in_the_first_lineage: "r-v13-fence-in-the-first-lineage.jsonl" => Fence at 12,
    v13_fence_again_advances: "r-v13-fence-again-advances.jsonl" => Fence at 14,
    v13_in_service_of_another_lineage: "r-v13-in-service-of-another-lineage.jsonl" => Service at 15,
    v13_abandoned_oid_at_another_home: "r-v13-abandoned-oid-at-another-home.jsonl" => Spent at 23,
    v13_stale_failure_at_the_old_lineages_position: "r-v13-stale-failure-at-the-old-lineages-position.jsonl" => StaleRead at 18,
    v13_stale_failure_of_an_inherited_state: "r-v13-stale-failure-of-an-inherited-state.jsonl" => StaleRead at 18,
    v13_reservation_of_an_unlisted_home: "r-v13-reservation-of-an-unlisted-home.jsonl" => Reservation at 17,
    v13_reply_to_nobody: "r-v13-reply-to-nobody.jsonl" => Delivery at 19,
    v13_entry_of_an_unlisted_group: "r-v13-entry-of-an-unlisted-group.jsonl" => LogOrder at 17,
    v13_term_below_the_position: "r-v13-term-below-the-position.jsonl" => LogOrder at 15,
    v13_root_given_out_again: "r-v13-root-given-out-again.jsonl" => Allocation at 21,
    v13_read_before_service: "r-v13-read-before-service.jsonl" => Service at 16,
    v13_late_answered_at_the_old_revision: "r-v13-late-answered-at-the-old-revision.jsonl" => Response at 21,
    v13_closed_as_before_the_backup: "r-v13-closed-as-before-the-backup.jsonl" => Incomplete at 13,
    v13_block_of_abandoned_effect_ids: "r-v13-block-of-abandoned-effect-ids.jsonl" => Reservation at 16,
    v13_object_of_two_oids: "r-v13-object-of-two-oids.jsonl" => Observation at 15,
    v13_complete_after_the_backup: "r-v13-complete-after-the-backup.jsonl" => Incomplete at 25,
    v13_new_homes_own_session: "r-v13-new-homes-own-session.jsonl" => Incomplete at 28,
    v13_restored_home_dispatches: "r-v13-restored-home-dispatches.jsonl" => RestoredDispatch at 15,
    v13_unresolved_beyond_the_position: "r-v13-unresolved-beyond-the-position.jsonl" => RestoredDispatch at 15,
    v13_unresolved_under_another_attempt: "r-v13-unresolved-under-another-attempt.jsonl" => RestoredDispatch at 15,
    v13_registered_again_in_the_old_lineage: "r-v13-registered-again-in-the-old-lineage.jsonl" => Journal at 17,
    v13_restored_item_registered: "r-v13-restored-item-registered.jsonl" => RestoredDispatch at 20,
    v13_restored_item_authorized: "r-v13-restored-item-authorized.jsonl" => RestoredDispatch at 20,
    v13_restored_item_sent: "r-v13-restored-item-sent.jsonl" => RestoredDispatch at 20,
    v13_checkpoint_before_the_first: "r-v13-checkpoint-before-the-first.jsonl" => Checkpoint at 17,
    v13_checkpoint_of_the_old_group: "r-v13-checkpoint-of-the-old-group.jsonl" => Checkpoint at 15,
    v13_late_not_in_the_first_checkpoint: "r-v13-late-not-in-the-first-checkpoint.jsonl" => Retirement at 21,
    v13_new_home_created_before_its_fence: "r-v13-new-home-created-before-its-fence.jsonl" => Fence at 17,
    v13_new_home_takes_a_block_before_its_fence: "r-v13-new-home-takes-a-block-before-its-fence.jsonl" => Fence at 17,
    v13_new_home_created_before_service: "r-v13-new-home-created-before-service.jsonl" => Service at 19,
    v13_close_shed_before_service: "r-v13-close-shed-before-service.jsonl" => Service at 15,
    v13_close_of_an_old_session_refused: "r-v13-close-of-an-old-session-refused.jsonl" => Service at 15,
    v13_close_unavailable_before_service: "r-v13-close-unavailable-before-service.jsonl" => Service at 15,
    v13_closed_before_service: "r-v13-closed-before-service.jsonl" => Service at 15,
    v13_close_of_an_old_session_unreconciled_later: "r-v13-close-of-an-old-session-unreconciled-later.jsonl" => Service at 18,
    v13_new_home_without_lineages: "r-v13-new-home-without-lineages.jsonl" => AnswerLineages at 23,
    v13_new_home_names_the_old_lineage: "r-v13-new-home-names-the-old-lineage.jsonl" => AnswerLineages at 26,
    v13_lineages_from_a_group_from_nothing: "r-v13-lineages-from-a-group-from-nothing.jsonl" => AnswerLineages at 21,
    v13_in_service_in_a_group_from_nothing: "r-v13-in-service-in-a-group-from-nothing.jsonl" => Fence at 19,
}

/// One test per history the reader must refuse, naming the line.
macro_rules! malformed {
    ($($test:ident: $file:literal at line $line:literal,)*) => {$(
        #[test]
        fn $test() {
            let err = check_file(&fixture($file)).expect_err($file);
            let at = format!(": line {}: ", $line);
            assert!(err.contains(&at), "{} at line {}: {err}", $file, $line);
        }
    )*};
}

malformed! {
    // Version 3 writes a home's creation as placementControl homeCreate, and has no installation.
    v3_installation: "m-v3-installation.jsonl" at line 5,
    // A field of version 3, an invocation's home, in a version 2 history.
    v2_with_an_invocations_home: "m-v2-invocation-home.jsonl" at line 4,
    // A record of version 3, an observation of publication (§2.3, slice 5e1), in version 2.
    v2_with_an_observation_of_publication: "m-v2-publication-observation.jsonl" at line 7,
    // Version 4 (slice 5j), §1.1.2: a home listed in two groups.
    v4_home_in_two_groups: "m-v4-home-in-two-groups.jsonl" at line 1,
    // Version 5 (slice 5q): an observation of publication typed strictObservation (TESSERA v1.6
    // L918), and a completion without its dependencies.
    v5_publication_as_strict_observation:
        "m-v5-publication-as-strict-observation.jsonl" at line 4,
    v5_completion_without_dependencies: "m-v5-completion-without-dependencies.jsonl" at line 5,
    // Version 6's event reservation in a version 5 history.
    v5_reservation_event: "m-v5-reservation-event.jsonl" at line 4,
    // Version 7's session control closeRange in a version 6 history.
    v6_close_range: "m-v6-close-range.jsonl" at line 4,
    // Version 8's session control compactRange in a version 7 history.
    v7_compact_range: "m-v7-compact-range.jsonl" at line 5,
    // Version 9's outboxControl, journal and recipient events and the profile's dispatch in a
    // version 8 history.
    v8_outbox_control: "m-v8-outbox-control.jsonl" at line 10,
    v8_journal_event: "m-v8-journal-event.jsonl" at line 10,
    v8_recipient_event: "m-v8-recipient-event.jsonl" at line 10,
    v8_dispatch_in_the_profile: "m-v8-dispatch-in-the-profile.jsonl" at line 1,
    // Version 11's journal call forget and authorize's answer unknown in a version 10 history.
    v10_forget_event: "m-v10-forget-event.jsonl" at line 12,
    v10_authorize_unknown: "m-v10-authorize-unknown.jsonl" at line 12,
    // Version 12's attempt and sent of a recipient event: in a version 11 history, missing in a
    // version 12 one, and sent later than handled.
    v11_recipient_attempt: "m-v11-recipient-attempt.jsonl" at line 14,
    v11_recipient_sent: "m-v11-recipient-sent.jsonl" at line 14,
    v12_recipient_without_attempt: "m-v12-recipient-without-attempt.jsonl" at line 14,
    v12_recipient_without_sent: "m-v12-recipient-without-sent.jsonl" at line 14,
    v12_sent_after_handled: "m-v12-sent-after-handled.jsonl" at line 14,
    v12_resolve_without_finding: "m-v12-resolve-without-finding.jsonl" at line 14,
    v12_another_with_finding: "m-v12-another-with-finding.jsonl" at line 16,
    v11_finding: "m-v11-finding.jsonl" at line 17,
}

/// Appendix A: a gate run scales `T_retire` to no less than 60 seconds; the header's finding names
/// no event.
#[test]
fn v2_header_t_retire_too_short() {
    let v = verdict("r-v2-header-t-retire-too-short.jsonl");
    assert!(
        v.rejections
            .iter()
            .any(|f| f.check == Check::Header && f.seq.is_none() && f.message.contains("T_retire")),
        "the header's T_retire must be rejected:\n{v}"
    );
}

/// The header names an operation specification the checker does not know: the history is read,
/// and refused as one it cannot decide, at no event (§7.2, L2144: the results are computed again).
#[test]
fn an_unknown_operation_specification_is_unsupported() {
    use tessera_support::history::History;
    use tessera_support::oracle::check;
    let text = std::fs::read_to_string(fixture("a-race-and-retry.jsonl"))
        .expect("a fixture")
        .replace(
            "\"operations\": \"stock-1\", \"timeline\": 1, \"home\": 2, \"initial\": {\"count\": 0}",
            "\"operations\": \"vending-3\", \"timeline\": 1, \"home\": 2, \"initial\": {\"coins\": [1, 2]}",
        );
    assert!(text.contains("vending-3"), "the header was rewritten");
    let h = History::parse(&text).unwrap_or_else(|e| panic!("{e}"));
    let v = check(&h);
    assert!(
        v.rejections.iter().any(|f| f.check == Check::Unsupported
            && f.seq.is_none()
            && f.message.contains("vending-3")),
        "an unknown specification must be refused as unsupported:\n{v}"
    );
}

/// L2161, L2208: one envelope with one attempt ID on two connections — the key runs once, and the
/// oracle reports the sender's reuse and nothing against the home.
#[test]
fn reused_attempt_id_is_the_senders_fault() {
    let v = verdict("a-l2148-reused-attempt.jsonl");
    assert!(v.accepted(), "{v}");
    assert!(
        v.notes
            .iter()
            .any(|n| n.check == Check::Delivery && n.message.contains("reused attempt ID")),
        "the reuse must be reported as the sender's:\n{v}"
    );
}

/// TESSERA v1.6 §2.3 L966: two observations of publication in a row while an attempt of the
/// home, sent before a key decided earlier but on a channel of its own, perhaps waited ready —
/// accepted, with a note, since the format shows no delivery's arrival.
#[test]
fn perhaps_ready_attempt_is_a_note() {
    let v = verdict("a-v3-observations-while-perhaps-ready.jsonl");
    assert!(v.accepted(), "{v}");
    assert!(
        v.notes
            .iter()
            .any(|n| n.check == Check::Publication && n.message.contains("reached the leader")),
        "the attempt that perhaps waited must be noted:\n{v}"
    );
}

/// L2162, L2281: from two runs with one committed prefix — an evaluation took and burned X in one
/// of them and not in the other — the same answers about X, NotYetPublished before the change of
/// leader and ObjectGone after.
#[test]
fn two_runs_with_one_committed_prefix() {
    let entries = |name: &str| -> Vec<String> {
        let text = std::fs::read_to_string(fixture(name)).expect("a fixture");
        text.lines()
            .filter(|l| l.contains("\"kind\": \"entry\""))
            .map(|l| l.split_once(", ").expect("a seq").1.to_string())
            .collect()
    };
    assert_eq!(
        entries("a-l2149-two-runs-burned.jsonl"),
        entries("a-l2149-two-runs-not-burned.jsonl"),
        "one committed prefix"
    );
    accepts("a-l2149-two-runs-burned.jsonl");
    accepts("a-l2149-two-runs-not-burned.jsonl");
}

/// Malformed input is an error naming the line.
#[test]
fn malformed_input_names_its_line() {
    use tessera_support::history::History;
    let header = std::fs::read_to_string(fixture("a-race-and-retry.jsonl"))
        .expect("a fixture")
        .lines()
        .next()
        .expect("a header")
        .to_string();
    let cases = [
        (format!("{header}\n{{\"seq\": 1, \"kind\": \"fault\"\n"), 2),
        (
            format!("{header}\n{{\"seq\": 2, \"kind\": \"fault\"}}\n"),
            2,
        ),
        (
            format!("{header}\n\n{{\"seq\": 1, \"kind\": \"nonsense\"}}\n"),
            3,
        ),
        (
            format!(
                "{header}\n{{\"seq\": 1, \"kind\": \"reply\", \"connection\": 1, \"attempt\": \"a\", \"response\": {{\"kind\": \"committed\"}}}}\n"
            ),
            2,
        ),
        (
            header.replace("stock-1\", \"timeline\": 1", "stock-1\", \"timeline\": 1.5"),
            1,
        ),
        (format!("{header}\n[1, 2]\n"), 2),
        // A stale read names its minimum position or null.
        (
            format!(
                "{header}\n{{\"seq\": 1, \"kind\": \"invoke\", \"caller\": \"r\", \"connection\": 1, \"attempt\": \"a\", \
                 \"op\": \"readStale\", \"query\": {{\"receiver\": \"{oid}\", \"selector\": \"count\", \"args\": []}}}}\n",
                oid = "00000000000000020000000000000001"
            ),
            2,
        ),
        // A stale answer names the state it read: revision, timeline and lineage.
        (
            format!(
                "{header}\n{{\"seq\": 1, \"kind\": \"reply\", \"connection\": 1, \"attempt\": \"a\", \"response\": \
                 {{\"kind\": \"stale\", \"result\": 1, \"revision\": 3, \"timeline\": 1}}}}\n"
            ),
            2,
        ),
        // shop-1's initial counts are non-negative Integers.
        (
            header
                .replace("stock-1", "shop-1")
                .replace("{\"count\": 0}", "{\"items\": {\"widget\": -1}}"),
            1,
        ),
        (header.replace("stock-1", "shop-1"), 1),
    ];
    for (text, line) in cases {
        let err = History::parse(&text).expect_err(&text);
        assert_eq!(err.line, line, "{err}");
    }
}

/// What a history's version does not know is an error naming its line: version 2's entries and
/// status answers in a version 1 history, a version 2 header without its fields, a version neither
/// knows, the version 1 reader's proposed records, and a malformed retirement.
#[test]
fn what_the_version_does_not_know_names_its_line() {
    use tessera_support::history::History;
    let first = |name: &str| -> String {
        std::fs::read_to_string(fixture(name))
            .expect("a fixture")
            .lines()
            .next()
            .expect("a header")
            .to_string()
    };
    let v1 = first("a-race-and-retry.jsonl");
    let v2 = first("a-v2-retirement-across-terms.jsonl");
    let entry = |n: u64, kind: &str, record: &str| {
        format!(
            "{{\"seq\": {n}, \"kind\": \"entry\", \"index\": {n}, \"term\": 1, \"home\": 2, \"type\": \"{kind}\", \
             \"revision\": {n}, \"record\": {record}}}"
        )
    };
    let key = r#"{"caller": "alice", "session": 5, "token": "t"}"#;
    let status = |answer: u32| {
        entry(
            1,
            "strictObservation",
            &format!(r#"{{"observation": "status", "key": {key}, "answer": {answer}}}"#),
        )
    };
    let tick = entry(1, "tick", r#"{"committed": 0, "reading": 5}"#);
    let close = "{\"seq\": 1, \"kind\": \"invoke\", \"caller\": \"authority\", \"connection\": 5, \"attempt\": \"c\", \
                 \"op\": \"close\", \"session\": 5, \"certified\": true}";
    let cases = [
        (format!("{v1}\n{tick}\n"), 2),
        (format!("{v1}\n{}\n", status(8)), 2),
        (format!("{v2}\n{}\n", status(10)), 2),
        (v2.replace("\"oids\": [1, 1048576], ", ""), 1),
        (v2.replace("\"retireMicros\": 60000000, ", ""), 1),
        (v1.replace("\"version\": 1", "\"version\": 5"), 1),
        (
            format!("{v2}\n{}\n", entry(1, "sessionClose", r#"{"session": 5}"#)),
            2,
        ),
        (
            format!(
                "{v2}\n{}\n",
                entry(1, "retirement", &format!(r#"{{"key": {key}}}"#))
            ),
            2,
        ),
        (
            format!(
                "{v2}\n{}\n",
                entry(
                    1,
                    "retirement",
                    r#"{"keys": [{"keyDigest": "abcd", "disposition": "wasCommitted"}]}"#
                )
            ),
            2,
        ),
        (
            format!(
                "{v2}\n{}\n",
                entry(
                    1,
                    "sessionControl",
                    r#"{"control": "reopen", "session": 5}"#
                )
            ),
            2,
        ),
        // Version 2's invocation close and its reply closed, in a version 1 history; a close
        // without its certified.
        (format!("{v1}\n{close}\n"), 2),
        (
            format!(
                "{v1}\n{{\"seq\": 1, \"kind\": \"reply\", \"connection\": 5, \"attempt\": \"c\", \"response\": \
                 {{\"kind\": \"closed\"}}}}\n"
            ),
            2,
        ),
        (
            format!("{v2}\n{}\n", close.replace(", \"certified\": true", "")),
            2,
        ),
    ];
    for (text, line) in cases {
        let err = History::parse(&text).expect_err(&text);
        assert_eq!(err.line, line, "{err}");
    }
    for answer in [8, 9] {
        History::parse(&format!("{v2}\n{}\n", status(answer)))
            .unwrap_or_else(|e| panic!("answer {answer} in version 2: {e}"));
    }
    History::parse(&format!("{v2}\n{close}\n"))
        .unwrap_or_else(|e| panic!("a close in version 2: {e}"));
}

/// Version 3 and the versions before it, each refusing the other's fields, naming the line: a
/// version 1 or 2 history with an observation of publication (§2.3, TM5's slice 5e1); a version 2
/// history with the header's `homes`, a binding's `declared`, a `placementControl` or
/// version 3's refusals of §1.2; a version 3 header with the header's `home` or the profile's
/// `oids`, without `homes`, with none or with one home twice; a version 3 invocation without its
/// `home`, a binding or a query without its `declared`, a declared dependency of another mode or a
/// test of a version, and a placement control other than `homeCreate`.
#[test]
fn what_version_3_and_the_others_do_not_know_names_its_line() {
    use tessera_support::history::History;
    let first = |name: &str| -> String {
        std::fs::read_to_string(fixture(name))
            .expect("a fixture")
            .lines()
            .next()
            .expect("a header")
            .to_string()
    };
    let v1 = first("a-race-and-retry.jsonl");
    let v2 = first("a-v2-retirement-across-terms.jsonl");
    let v3 = first("a-v3-two-homes.jsonl");
    let root = "00000000000000020000000000000001";
    let invoke = |home: &str, declared: &str| {
        format!(
            "{{\"seq\": 1, \"kind\": \"invoke\", \"caller\": \"alice\", \"connection\": 1, \
             \"attempt\": \"a\", \"op\": \"request\",{home} \"key\": {{\"caller\": \"alice\", \
             \"session\": 5, \"token\": \"t\"}}, \"binding\": {{\"receiver\": \"{root}\", \
             \"selector\": \"replenish:\", \"args\": [1]{declared}}}}}"
        )
    };
    let query = |declared: &str| {
        format!(
            "{{\"seq\": 1, \"kind\": \"invoke\", \"caller\": \"dave\", \"connection\": 1, \
             \"attempt\": \"q\", \"op\": \"query\", \"home\": 2, \"query\": {{\"receiver\": \
             \"{root}\", \"selector\": \"count\", \"args\": []{declared}}}}}"
        )
    };
    let placement = |control: &str| {
        format!(
            "{{\"seq\": 1, \"kind\": \"entry\", \"index\": 1, \"term\": 1, \"home\": 2, \
             \"type\": \"placementControl\", \"revision\": 1, \"record\": {{\"control\": \
             \"{control}\", \"root\": \"{root}\", \"published\": [\"{root}\"]}}}}"
        )
    };
    let refusal = |reason: &str| {
        format!(
            "{{\"seq\": 1, \"kind\": \"reply\", \"connection\": 1, \"attempt\": \"a\", \
             \"response\": {{\"kind\": \"notAdmitted\", \"reason\": \"{reason}\"}}}}"
        )
    };
    // §2.1 L921: "An observation of publication records its revision alone".
    let publication = "{\"seq\": 1, \"kind\": \"entry\", \"index\": 1, \"term\": 1, \"home\": 2, \
                       \"type\": \"strictObservation\", \"revision\": 1, \"record\": \
                       {\"observation\": \"publication\"}}";
    let homes_at = v3.find(", \"homes\": ").expect("the homes");
    let read = |extra: &str| {
        format!(
            ", \"declared\": [{{\"mode\": \"read\", \"ref\": \"{root}\", \"timeline\": 1{extra}}}]"
        )
    };
    let cases = [
        (format!("{v1}\n{publication}\n"), 2),
        (format!("{v2}\n{publication}\n"), 2),
        (v2.replacen('{', "{\"homes\": [], ", 1), 1),
        (format!("{v2}\n{}\n", invoke("", ", \"declared\": []")), 2),
        (format!("{v2}\n{}\n", invoke(" \"home\": 2,", "")), 2),
        (format!("{v2}\n{}\n", placement("homeCreate")), 2),
        (format!("{v2}\n{}\n", refusal("UnstagedDependency")), 2),
        (
            format!("{v2}\n{}\n", refusal("LimitExceeded(stagedBytes)")),
            2,
        ),
        (
            v3.replacen("\"timeline\": 1", "\"home\": 2, \"timeline\": 1", 1),
            1,
        ),
        (
            v3.replacen("\"blockSerials\"", "\"oids\": [1, 2], \"blockSerials\"", 1),
            1,
        ),
        (format!("{}}}", &v3[..homes_at]), 1),
        (format!("{}, \"homes\": []}}", &v3[..homes_at]), 1),
        (v3.replacen("\"home\": 3", "\"home\": 2", 1), 1),
        (format!("{v3}\n{}\n", invoke("", ", \"declared\": []")), 2),
        (format!("{v3}\n{}\n", invoke(" \"home\": 2,", "")), 2),
        (format!("{v3}\n{}\n", query("")), 2),
        (
            format!(
                "{v3}\n{}\n",
                invoke(" \"home\": 2,", &read("").replace("read", "write"))
            ),
            2,
        ),
        (
            format!(
                "{v3}\n{}\n",
                invoke(
                    " \"home\": 2,",
                    &read(", \"revision\": 2").replace("read", "test")
                )
            ),
            2,
        ),
        (format!("{v3}\n{}\n", placement("sourceRelease")), 2),
    ];
    for (text, line) in cases {
        let err = History::parse(&text).expect_err(&text);
        assert_eq!(err.line, line, "{err}");
    }
    for ok in [
        invoke(" \"home\": 2,", ", \"declared\": []"),
        invoke(" \"home\": 2,", &read(", \"revision\": 2")),
        query(", \"declared\": []"),
        placement("homeCreate"),
        refusal("UnstagedDependency"),
        refusal("LimitExceeded(stagedBytes)"),
        publication.to_string(),
    ] {
        History::parse(&format!("{v3}\n{ok}\n")).unwrap_or_else(|e| panic!("{ok}: {e}"));
    }
}

/// The reader (slice 5j): version 4's header lists its groups (the format's 'Several groups'),
/// each once, in the order of their IDs, a home in one group alone (§1.1.2), without version 3's
/// `homes` and `voters`; each of its entries names a group, which no entry of version 3 does, and
/// a header before version 4 has no `groups`. `shop-2` is a specification from version 2 on.
#[test]
fn what_version_4_and_the_others_do_not_know_names_its_line() {
    use tessera_support::history::History;
    let first_two = |name: &str| -> (String, String) {
        let text = std::fs::read_to_string(fixture(name)).expect("a fixture");
        let mut lines = text.lines().map(str::to_string);
        (
            lines.next().expect("a header"),
            lines.next().expect("an entry"),
        )
    };
    let (v1, _) = first_two("a-race-and-retry.jsonl");
    let (v2, _) = first_two("a-v2-retirement-across-terms.jsonl");
    let (v3, v3_entry) = first_two("a-v3-two-homes.jsonl");
    let (v4, v4_entry) = first_two("a-v4-two-groups.jsonl");
    let ungrouped = v4_entry.replacen("\"group\": 2, ", "", 1);
    assert_ne!(ungrouped, v4_entry);
    // The format: `shop-2` "from version 2", a home alone in its group.
    let shop_2 = |header: &str| {
        let text = header.replacen("\"stock-1\"", "\"shop-2\"", 1).replacen(
            "{\"count\": 0}",
            "{\"items\": {}}",
            1,
        );
        assert_ne!(text, header);
        text
    };
    let grouped = v3_entry.replacen("\"term\": 1, ", "\"term\": 1, \"group\": 1, ", 1);
    assert_ne!(grouped, v3_entry);
    let cases = [
        (format!("{v3}\n{grouped}\n"), 2),
        (v3.replacen('{', "{\"groups\": [], ", 1), 1),
        (format!("{v4}\n{ungrouped}\n"), 2),
        (v4.replacen('{', "{\"homes\": [], ", 1), 1),
        (v4.replacen('{', "{\"voters\": 3, ", 1), 1),
        (v4.replacen("\"group\": 1", "\"group\": 9", 1), 1),
        (v4.replacen("\"group\": 2", "\"group\": 1", 1), 1),
        (v4.replacen("\"home\": 3", "\"home\": 2", 1), 1),
        (
            format!(
                "{}\"groups\": []}}",
                &v4[..v4.find("\"groups\"").expect("groups")]
            ),
            1,
        ),
        (shop_2(&v1), 1),
    ];
    for (text, line) in cases {
        let err = History::parse(&text).expect_err(&text);
        assert_eq!(err.line, line, "{err}");
    }
    History::parse(&format!("{v4}\n{v4_entry}\n")).unwrap_or_else(|e| panic!("{e}"));
    History::parse(&shop_2(&v2)).unwrap_or_else(|e| panic!("{e}"));
}

/// The reader (slice 5q): version 5 writes version 4's layout for every shape, with no header's
/// `home`, `homes`, `voters`, `operations` or `initial` and no `installation`; its completions
/// carry `dependencies`, each an OID and a version of 16 bytes (`C`, edition 18 R0); an
/// observation of publication is a `publicationObservation` whose record is version 3's. Version 4
/// knows neither the entry type, nor `dependencies`, nor the refusal
/// `LimitExceeded(dependencySet)`; no version is above 7.
#[test]
fn what_version_5_and_the_others_do_not_know_names_its_line() {
    use tessera_support::history::History;
    let lines = |name: &str| -> Vec<String> {
        std::fs::read_to_string(fixture(name))
            .expect("a fixture")
            .lines()
            .map(str::to_string)
            .collect()
    };
    let v5_lines = lines("a-v5-one-home.jsonl");
    let v5 = &v5_lines[0];
    let completion = v5_lines
        .iter()
        .find(|l| l.contains("\"mutationCompletion\""))
        .expect("a completion")
        .replacen("\"seq\": 4", "\"seq\": 1", 1);
    let v4_lines = lines("a-v4-two-groups.jsonl");
    let (v4, v4_entry) = (&v4_lines[0], &v4_lines[1]);
    let deps_at = completion.find(", \"dependencies\"").expect("dependencies");
    let without_deps = format!("{}}}}}", &completion[..deps_at]);
    let with_deps =
        |deps: &str| format!("{}, \"dependencies\": {deps}}}}}", &completion[..deps_at]);
    let root = "00000000000000020000000000000001";
    let entry = |group: &str, kind: &str, record: &str| {
        format!(
            "{{\"seq\": 1, \"kind\": \"entry\", \"index\": 1, \"term\": 1,{group} \"home\": 2, \
             \"type\": \"{kind}\", \"revision\": 1, \"record\": {record}}}"
        )
    };
    let publication = r#"{"observation": "publication"}"#;
    let refusal = "{\"seq\": 1, \"kind\": \"reply\", \"connection\": 1, \"attempt\": \"a\", \
                   \"response\": {\"kind\": \"notAdmitted\", \"reason\": \
                   \"LimitExceeded(dependencySet)\"}}";
    let at_top = |field: &str| v5.replacen('{', &format!("{{{field}, "), 1);
    let cases = [
        (at_top("\"home\": 2"), 1),
        (at_top("\"homes\": []"), 1),
        (at_top("\"voters\": 3"), 1),
        (at_top("\"operations\": \"stock-1\""), 1),
        (at_top("\"initial\": {\"count\": 0}"), 1),
        (v5.replacen("\"version\": 5", "\"version\": 13", 1), 1),
        (
            format!("{}}}", &v5[..v5.find(", \"groups\"").expect("groups")]),
            1,
        ),
        (
            format!(
                "{v5}\n{}\n",
                entry(
                    " \"group\": 1,",
                    "installation",
                    &format!("{{\"root\": \"{root}\", \"published\": [\"{root}\"]}}")
                )
            ),
            2,
        ),
        (
            format!(
                "{v5}\n{}\n",
                entry(
                    " \"group\": 1,",
                    "publicationObservation",
                    r#"{"observation": "read"}"#
                )
            ),
            2,
        ),
        (format!("{v5}\n{without_deps}\n"), 2),
        (format!("{v5}\n{}\n", with_deps("{}")), 2),
        (
            format!("{v5}\n{}\n", with_deps(&format!("[\"{root}\"]"))),
            2,
        ),
        (
            format!(
                "{v5}\n{}\n",
                with_deps(&format!("[{{\"oid\": \"{root}\", \"version\": \"00ff\"}}]"))
            ),
            2,
        ),
        (
            format!(
                "{v5}\n{}\n",
                with_deps(&format!("[{{\"oid\": \"{root}\"}}]"))
            ),
            2,
        ),
        (
            format!(
                "{v4}\n{}\n",
                entry(" \"group\": 1,", "publicationObservation", publication)
            ),
            2,
        ),
        (
            format!(
                "{v4}\n{}\n",
                with_deps("[]").replacen("\"group\": 1", "\"group\": 2", 1)
            ),
            2,
        ),
        (format!("{v4}\n{refusal}\n"), 2),
    ];
    for (text, line) in cases {
        let err = History::parse(&text).expect_err(&text);
        assert_eq!(err.line, line, "{err}");
    }
    for ok in [
        entry(" \"group\": 1,", "publicationObservation", publication),
        with_deps("[]"),
        refusal.to_string(),
    ] {
        History::parse(&format!("{v5}\n{ok}\n")).unwrap_or_else(|e| panic!("{ok}: {e}"));
    }
    History::parse(&format!("{v4}\n{v4_entry}\n")).unwrap_or_else(|e| panic!("{e}"));
    History::parse(&format!(
        "{v4}\n{}\n",
        without_deps.replacen("\"group\": 1", "\"group\": 2", 1)
    ))
    .unwrap_or_else(|e| panic!("a completion of version 4 without dependencies: {e}"));
}

/// The reader (slice tessera-checker-gaps): version 6 is version 5 with the event `reservation`,
/// `{"home", "what": "oids" | "effectIds", "number", "range": [low, high]}`, a further range, its
/// number 2 or more (the first is the header's) and `low` ≤ `high` (the format's 'Events');
/// version 5 knows no such event, and every version 5 history reads as before; no version is above
/// 7.
#[test]
fn what_version_6_and_the_others_do_not_know_names_its_line() {
    use tessera_support::history::{Body, History};
    let text = std::fs::read_to_string(fixture("a-v6-unpublished-reserved-elsewhere.jsonl"))
        .expect("a fixture");
    let v6 = text.lines().next().expect("a header");
    let v5 = v6.replacen("\"version\": 6", "\"version\": 5", 1);
    let event = |fields: &str| {
        format!("{{\"seq\": 1, \"time\": 0, \"kind\": \"reservation\", \"home\": 2{fields}}}")
    };
    let good = event(", \"what\": \"oids\", \"number\": 2, \"range\": [1048577, 2097152]");
    let with = |what: &str, number: u64, range: &str| {
        event(&format!(
            ", \"what\": \"{what}\", \"number\": {number}, \"range\": {range}"
        ))
    };
    let cases = [
        (format!("{v5}\n{good}\n"), 2),
        (format!("{v6}\n{}\n", with("blocks", 2, "[1, 2]")), 2),
        (format!("{v6}\n{}\n", with("oids", 1, "[1, 1048576]")), 2),
        (format!("{v6}\n{}\n", with("effectIds", 0, "[1, 2]")), 2),
        (format!("{v6}\n{}\n", with("oids", 2, "[5, 4]")), 2),
        (format!("{v6}\n{}\n", with("oids", 2, "[]")), 2),
        (
            format!("{v6}\n{}\n", event(", \"what\": \"oids\", \"number\": 2")),
            2,
        ),
        (
            format!("{v6}\n{}\n", good.replacen(", \"home\": 2", "", 1)),
            2,
        ),
        (v6.replacen("\"version\": 6", "\"version\": 13", 1), 1),
    ];
    for (text, line) in cases {
        let err = History::parse(&text).expect_err(&text);
        assert_eq!(err.line, line, "{err}");
    }
    let h = History::parse(&format!("{v6}\n{good}\n")).unwrap_or_else(|e| panic!("{e}"));
    assert!(matches!(
        h.events[0].body,
        Body::Reservation {
            home: 2,
            number: 2,
            range: (1_048_577, 2_097_152),
            ..
        }
    ));
}

/// The reader (slice tessera-checker-v7): version 7 is version 6 with the `sessionControl`
/// record `{"control": "closeRange", "range": [low, high]}`, `low` ≤ `high` (the format's 'What
/// version 7 changes from version 6'); version 6 knows no such record, and every version 6
/// history reads as before.
#[test]
fn what_version_7_and_the_others_do_not_know_names_its_line() {
    use tessera_support::history::{Body, History, Record};
    let header = |name: &str| -> String {
        std::fs::read_to_string(fixture(name))
            .expect("a fixture")
            .lines()
            .next()
            .expect("a header")
            .to_string()
    };
    let v7 = header("a-v7-close-range-unseen.jsonl");
    let v6 = header("a-v6-unpublished-reserved-elsewhere.jsonl");
    let control = |record: &str| {
        format!(
            "{{\"seq\": 1, \"kind\": \"entry\", \"index\": 1, \"term\": 1, \"group\": 1, \
             \"home\": 2, \"type\": \"sessionControl\", \"revision\": 1, \"record\": {record}}}"
        )
    };
    let range = |r: &str| control(&format!("{{\"control\": \"closeRange\"{r}}}"));
    let good = range(", \"range\": [5, 9]");
    let cases = [
        (format!("{v6}\n{good}\n"), 2),
        (format!("{v7}\n{}\n", range(", \"range\": [9, 5]")), 2),
        (format!("{v7}\n{}\n", range(", \"range\": []")), 2),
        (format!("{v7}\n{}\n", range(", \"range\": [5]")), 2),
        (format!("{v7}\n{}\n", range(", \"range\": [-1, 5]")), 2),
        (format!("{v7}\n{}\n", range(", \"session\": 5")), 2),
    ];
    for (text, line) in cases {
        let err = History::parse(&text).expect_err(&text);
        assert_eq!(err.line, line, "{err}");
    }
    for (ok, record) in [
        (good.clone(), Record::SessionCloseRange { range: (5, 9) }),
        (
            range(", \"range\": [12, 12]"),
            Record::SessionCloseRange { range: (12, 12) },
        ),
        (
            control("{\"control\": \"close\", \"session\": 5}"),
            Record::SessionClose { session: 5 },
        ),
    ] {
        let h = History::parse(&format!("{v7}\n{ok}\n")).unwrap_or_else(|e| panic!("{ok}: {e}"));
        assert!(
            matches!(&h.events[0].body, Body::Entry(e) if e.record == record),
            "{ok}"
        );
    }
    let reservation = "{\"seq\": 1, \"time\": 0, \"kind\": \"reservation\", \"home\": 2, \
                       \"what\": \"oids\", \"number\": 2, \"range\": [1048577, 2097152]}";
    History::parse(&format!("{v7}\n{reservation}\n")).unwrap_or_else(|e| panic!("{e}"));
    History::parse(&format!(
        "{v6}\n{}\n",
        control("{\"control\": \"close\", \"session\": 5}")
    ))
    .unwrap_or_else(|e| panic!("{e}"));
}

/// Version 7 (§1.5 L866, §7.3 step 10, L2550): the same range closed again changes nothing and is
/// accepted, with a note naming the entry, since the format says the port does not commit it; a
/// range that adds to the coverage, the wider one and a range of one, is not noted.
#[test]
fn v7_the_same_range_again_is_noted() {
    let v = verdict("a-v7-same-range-again.jsonl");
    let noted: Vec<Option<u64>> = v
        .notes
        .iter()
        .filter(|f| f.check == Check::Closure)
        .map(|f| f.seq)
        .collect();
    assert_eq!(noted, vec![Some(7)], "{v}");
    let v = verdict("a-v7-close-range-unseen.jsonl");
    assert!(v.accepted() && v.notes.is_empty(), "{v}");
}

/// The reader (slice tessera-checker-v8): version 8 is version 7 with the `sessionControl`
/// record `{"control": "compactRange", "range": [low, high], "admitted": [s, ...]}`, `low` ≤
/// `high`, `admitted` ascending, each session once (the format's 'What version 8 changes from
/// version 7'); version 7 knows no such record, every version 7 record reads as before in version
/// 8, and no version is above 12 (the own tests of versions 9, 10 and 11 follow).
#[test]
fn what_version_8_and_the_others_do_not_know_names_its_line() {
    use tessera_support::history::{Body, History, Record};
    let header = |name: &str| -> String {
        std::fs::read_to_string(fixture(name))
            .expect("a fixture")
            .lines()
            .next()
            .expect("a header")
            .to_string()
    };
    let v8 = header("a-v8-compact-range-unseen.jsonl");
    let v7 = header("a-v7-close-range-unseen.jsonl");
    let control = |record: &str| {
        format!(
            "{{\"seq\": 1, \"kind\": \"entry\", \"index\": 1, \"term\": 1, \"group\": 1, \
             \"home\": 2, \"type\": \"sessionControl\", \"revision\": 1, \"record\": {record}}}"
        )
    };
    let compact = |r: &str| control(&format!("{{\"control\": \"compactRange\"{r}}}"));
    let good = compact(", \"range\": [5, 9], \"admitted\": [6, 8]");
    let in_v8 = |r: &str| (format!("{v8}\n{}\n", compact(r)), 2);
    let cases = [
        (format!("{v7}\n{good}\n"), 2),
        in_v8(", \"range\": [9, 5], \"admitted\": []"),
        in_v8(", \"range\": [], \"admitted\": []"),
        in_v8(", \"admitted\": []"),
        in_v8(", \"range\": [5, 9]"),
        in_v8(", \"range\": [5, 9], \"admitted\": 6"),
        in_v8(", \"range\": [5, 9], \"admitted\": [8, 6]"),
        in_v8(", \"range\": [5, 9], \"admitted\": [6, 6]"),
        in_v8(", \"range\": [5, 9], \"admitted\": [-6]"),
        in_v8(", \"range\": [5, 9], \"admitted\": [\"6\"]"),
        (v8.replacen("\"version\": 8", "\"version\": 13", 1), 1),
    ];
    for (text, line) in cases {
        let err = History::parse(&text).expect_err(&text);
        assert_eq!(err.line, line, "{err}");
    }
    for (ok, record) in [
        (
            good.clone(),
            Record::SessionCompactRange {
                range: (5, 9),
                admitted: vec![6, 8],
            },
        ),
        (
            compact(", \"range\": [12, 12], \"admitted\": []"),
            Record::SessionCompactRange {
                range: (12, 12),
                admitted: Vec::new(),
            },
        ),
        (
            control("{\"control\": \"closeRange\", \"range\": [5, 9]}"),
            Record::SessionCloseRange { range: (5, 9) },
        ),
        (
            control(
                "{\"control\": \"compact\", \"session\": 6, \
                 \"disposition\": \"noAdmissions\"}",
            ),
            Record::SessionCompact {
                session: 6,
                disposition: tessera_support::history::Disposition::NoAdmissions,
            },
        ),
    ] {
        let h = History::parse(&format!("{v8}\n{ok}\n")).unwrap_or_else(|e| panic!("{ok}: {e}"));
        assert!(
            matches!(&h.events[0].body, Body::Entry(e) if e.record == record),
            "{ok}"
        );
    }
}

/// Version 8 (§1.5 conditions 1, 2 and 4, L857, L875, L877, L2884): each rejected compaction of a
/// run is rejected for its own rule, the range outside the certified coverage for that alone,
/// and an `admitted` that leaves out an admission at the entry, at the logged observation and at
/// the reply that answer NoAdmissions.
#[test]
fn v8_compactions_name_their_rule() {
    for (name, seq, words) in [
        (
            "r-v8-compact-range-holds-an-open-session.jsonl",
            15,
            "while open at the home",
        ),
        (
            "r-v8-range-without-certification.jsonl",
            11,
            "certified coverage",
        ),
        (
            "r-v8-compact-range-before-t-retire.jsonl",
            11,
            "condition 4",
        ),
        ("r-v8-completion-not-retired.jsonl", 10, "condition 2"),
    ] {
        let v = verdict(name);
        let found = v.rejections.iter().any(|f| {
            f.check == Check::Compaction && f.seq == Some(seq) && f.message.contains(words)
        });
        assert!(
            found,
            "{name} must be rejected for {words:?} at seq {seq}:\n{v}"
        );
    }
    let v = verdict("r-v8-range-without-certification.jsonl");
    assert!(
        v.rejections.len() == 1 && v.rejections[0].message.contains("certified coverage"),
        "{v}"
    );
    let v = verdict("r-v8-compact-range-before-t-retire.jsonl");
    assert!(
        v.rejections.len() == 1 && v.rejections[0].message.contains("session 8 "),
        "only sessions 8 and 9, which the wider range first closed, are inside their delay:\n{v}"
    );
    let v = verdict("r-v8-admitted-leaves-out-an-admission.jsonl");
    assert!(
        v.rejects(Check::Disposition, 14)
            && v.rejects(Check::Observation, 16)
            && v.rejects(Check::Disposition, 17),
        "{v}"
    );
}

/// The reader (slice tessera-checker-v9): version 9 is version 8 with the profile's `dispatch`
/// (`"none"`, or `"nonProduction"` with the `recipient`'s kind), the entry `outboxControl` (one
/// change or more, each `{"effectId", "state", "attempt"}`, the state the lifecycle's), and the
/// events `journal` (each op with the answers the format gives it, or a fault; a `reconcile`
/// names no home) and `recipient` (`createIfAbsent` or `create`, `order` `[homeId, revision,
/// ordinal]`); version 8 knows none of them, and no version is above 12. The refusal
/// `OutboxBacklogExceeded` is read in every version, as the version 1 reader read it.
#[test]
fn what_version_9_and_the_others_do_not_know_names_its_line() {
    use tessera_support::history::{
        Body, Dispatch, Fault, History, ItemState, JournalAnswer, RecipientAnswer, RecipientKind,
        Record, Response,
    };
    let header = |name: &str| -> String {
        std::fs::read_to_string(fixture(name))
            .expect("a fixture")
            .lines()
            .next()
            .expect("a header")
            .to_string()
    };
    let v9 = header("a-v9-whole-lifecycle.jsonl");
    let v8 = header("a-v8-compact-range-unseen.jsonl");
    let e = "00000000000000020000000000000001";
    let profile = "\"dispatch\": \"nonProduction\", \"recipient\": \"idempotent\"";
    assert!(v9.contains(profile), "{v9}");
    let with = |p: &str| v9.replacen(profile, p, 1);
    let obc = |changes: &str| {
        format!(
            "{{\"seq\": 1, \"kind\": \"entry\", \"index\": 1, \"term\": 1, \"group\": 1, \
             \"home\": 2, \"type\": \"outboxControl\", \"revision\": 1, \"record\": \
             {{\"changes\": {changes}}}}}"
        )
    };
    let journal = |fields: &str| {
        format!("{{\"seq\": 1, \"time\": 0, \"kind\": \"journal\", \"home\": 2, {fields}}}")
    };
    let recipient = |fields: &str| {
        format!(
            "{{\"seq\": 1, \"time\": 0, \"kind\": \"recipient\", \"home\": 2, \"effectId\": \
             \"{e}\", {fields}}}"
        )
    };
    let good_obc = obc(&format!(
        "[{{\"effectId\": \"{e}\", \"state\": \"registered\", \"attempt\": 0}}]"
    ));
    let authorize = journal(&format!(
        "\"op\": \"authorize\", \"effectId\": \"{e}\", \"answer\": \"authorized\", \"attempt\": 1"
    ));
    let deliver =
        recipient("\"op\": \"createIfAbsent\", \"order\": [2, 4, 1], \"answer\": \"created\"");
    let in_v9 = |line: String| (format!("{v9}\n{line}\n"), 2);
    let cases = [
        // The profile.
        (with("\"recipient\": \"idempotent\""), 1),
        (with("\"dispatch\": \"nonProduction\""), 1),
        (
            with("\"dispatch\": \"none\", \"recipient\": \"idempotent\""),
            1,
        ),
        (
            with("\"dispatch\": \"nonProduction\", \"recipient\": \"atMostOnce\""),
            1,
        ),
        (
            with("\"dispatch\": \"production\", \"recipient\": \"idempotent\""),
            1,
        ),
        (v9.replacen("\"version\": 9", "\"version\": 13", 1), 1),
        // The entry outboxControl.
        in_v9(obc("[]")),
        in_v9(obc(&format!(
            "[{{\"effectId\": \"{e}\", \"state\": \"discarded\", \"attempt\": 0}}]"
        ))),
        in_v9(obc(&format!(
            "[{{\"effectId\": \"{e}\", \"state\": \"registered\"}}]"
        ))),
        in_v9(obc("[{\"state\": \"registered\", \"attempt\": 0}]")),
        // The event journal.
        in_v9(journal(&format!(
            "\"op\": \"register\", \"key\": {{\"caller\": \"alice\", \"session\": 5, \"token\": \
             \"o-1\"}}, \"effectIds\": [\"{e}\"], \"answer\": \"authorized\""
        ))),
        in_v9(journal(
            "\"op\": \"register\", \"key\": {\"caller\": \"alice\", \"session\": 5, \"token\": \
             \"o-1\"}, \"effectIds\": [], \"answer\": \"registered\"",
        )),
        in_v9(journal(&format!(
            "\"op\": \"authorize\", \"effectId\": \"{e}\", \"answer\": \"authorized\""
        ))),
        in_v9(journal(&format!(
            "\"op\": \"authorize\", \"effectId\": \"{e}\", \"answer\": \"authorized\", \
             \"attempt\": 0"
        ))),
        in_v9(journal(&format!(
            "\"op\": \"report\", \"effectId\": \"{e}\", \"attempt\": 1, \"answer\": \"resolved\""
        ))),
        in_v9(journal(&format!(
            "\"op\": \"lookup\", \"effectId\": \"{e}\", \"answer\": \"authorized\""
        ))),
        in_v9(journal(&format!(
            "\"op\": \"reconcile\", \"effectId\": \"{e}\", \"resolution\": \"maybe\", \
             \"answer\": \"resolved\""
        ))),
        in_v9(journal(&format!(
            "\"op\": \"withdraw\", \"effectId\": \"{e}\", \"answer\": \"refused\""
        ))),
        in_v9(authorize.replacen("\"home\": 2, ", "", 1)),
        // The event recipient.
        in_v9(recipient(
            "\"op\": \"send\", \"order\": [2, 4, 1], \"answer\": \"created\"",
        )),
        in_v9(recipient(
            "\"op\": \"create\", \"order\": [2, 4], \"answer\": \"created\"",
        )),
        in_v9(recipient(
            "\"op\": \"create\", \"order\": [2, 4, 1], \"answer\": \"duplicate\"",
        )),
        // Version 8 knows none of them.
        (format!("{v8}\n{good_obc}\n"), 2),
        (format!("{v8}\n{authorize}\n"), 2),
        (format!("{v8}\n{deliver}\n"), 2),
    ];
    for (text, line) in cases {
        let err = History::parse(&text).expect_err(&text);
        assert_eq!(err.line, line, "{err}");
    }
    let h = History::parse(&format!("{v9}\n{good_obc}\n")).expect("an outboxControl");
    assert!(
        matches!(&h.events[0].body, Body::Entry(x) if matches!(&x.record,
            Record::OutboxControl { changes } if changes.len() == 1
                && changes[0].state == ItemState::Registered && changes[0].attempt == 0)),
        "{good_obc}"
    );
    assert_eq!(
        h.header.profile.dispatch,
        Some(Dispatch::NonProduction(RecipientKind::Idempotent))
    );
    let none = with("\"dispatch\": \"none\"");
    let h = History::parse(&format!("{none}\n")).expect("dispatch none");
    assert_eq!(h.header.profile.dispatch, Some(Dispatch::None));
    let reconcile = format!(
        "{{\"seq\": 1, \"time\": 0, \"kind\": \"journal\", \"op\": \"reconcile\", \"effectId\": \
         \"{e}\", \"resolution\": \"another\", \"answer\": \"retryable\"}}"
    );
    let lost = journal(&format!(
        "\"op\": \"authorize\", \"effectId\": \"{e}\", \"answer\": \"lost\""
    ));
    let crashed =
        recipient("\"op\": \"createIfAbsent\", \"order\": [2, 4, 1], \"answer\": \"crashed\"");
    let h = History::parse(&format!("{v9}\n{reconcile}\n")).expect("a reconcile");
    assert!(
        matches!(&h.events[0].body, Body::Journal { home: None, answer, .. }
            if *answer == JournalAnswer::Retryable),
        "{reconcile}"
    );
    let h = History::parse(&format!("{v9}\n{lost}\n")).expect("a lost answer");
    assert!(
        matches!(&h.events[0].body, Body::Journal { answer, .. }
            if *answer == JournalAnswer::Fault(Fault::Lost)),
        "{lost}"
    );
    let h = History::parse(&format!("{v9}\n{crashed}\n")).expect("crashed");
    assert!(
        matches!(&h.events[0].body, Body::Recipient { answer, create_if_absent: true, .. }
            if *answer == RecipientAnswer::Crashed),
        "{crashed}"
    );
    let refusal = "{\"seq\": 1, \"time\": 0, \"kind\": \"reply\", \"connection\": 1, \
                   \"attempt\": \"o-1\", \"response\": {\"kind\": \"notAdmitted\", \"reason\": \
                   \"OutboxBacklogExceeded\"}}";
    let h = History::parse(&format!("{v8}\n{refusal}\n")).expect("read as before in version 8");
    assert!(
        matches!(&h.events[0].body, Body::Reply { response: Response::NotAdmitted { reason }, .. }
            if reason == "OutboxBacklogExceeded"),
        "{refusal}"
    );
}

/// Version 9 (§6.4.1, §6.4.2, §6.4.5, §2.4): each rejected fixture is rejected for its own rule
/// alone, so that a check of the outbox's lifecycle finds nothing the fixture does not seed; the
/// journal that authorizes a second attempt after an unknown outcome without reconciliation,
/// and the home that leaves unresolvedDelivery under it, are both found.
#[test]
fn v9_each_rejection_is_its_own() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/tessera");
    let mut n = 0;
    for entry in std::fs::read_dir(&dir).expect("the fixtures") {
        let name = entry
            .expect("an entry")
            .file_name()
            .to_string_lossy()
            .to_string();
        if !name.starts_with("r-v9-") {
            continue;
        }
        n += 1;
        let v = verdict(&name);
        let mut checks: Vec<&str> = v.rejections.iter().map(|f| f.check.name()).collect();
        checks.sort_unstable();
        checks.dedup();
        let expected: &[&str] = if name == "r-v9-attempt-after-unknown-outcome.jsonl" {
            &["journal", "outbox"]
        } else {
            &checks[..1]
        };
        assert!(
            checks == expected && (v.rejections.len() == expected.len()),
            "{name} must be rejected once for each of {expected:?}:\n{v}"
        );
    }
    // 29 of the outbox's lifecycle, and (slice tessera-checker-v10) version 10's two sales in a
    // version 9 history, unsupported.
    assert_eq!(n, 30, "the rejected fixtures of version 9");
}

/// The reader and the oracle (slice tessera-checker-v10): version 10 is version 9 with
/// `stock-1`'s `sellOneFor: a andOneFor: b`, an operation and no field or record of its own (the
/// format: "Everything else is version 9's"). Every fixture of version 9 written as version 10
/// reads to the same events and gets the same verdict, but the one with two sales in one
/// request, which version 9 refuses as unsupported; no version is above 12.
#[test]
fn version_10_is_version_9_with_two_sales() {
    use tessera_support::history::History;
    use tessera_support::oracle::check;
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/tessera");
    let mut n = 0;
    for entry in std::fs::read_dir(&dir).expect("the fixtures") {
        let name = entry
            .expect("an entry")
            .file_name()
            .to_string_lossy()
            .to_string();
        if !(name.starts_with("a-v9-") || name.starts_with("r-v9-")) {
            continue;
        }
        let v9 = std::fs::read_to_string(dir.join(&name)).expect("a fixture");
        let v10 = v9.replacen("\"version\": 9", "\"version\": 10", 1);
        assert_ne!(v9, v10, "{name}: a version 9 header");
        let (h9, h10) = (
            History::parse(&v9).expect(&name),
            History::parse(&v10).expect(&name),
        );
        assert_eq!(h9.events, h10.events, "{name}");
        let (c9, c10) = (check(&h9), check(&h10));
        let found = |v: &Verdict| -> Vec<(Check, Option<u64>)> {
            v.rejections.iter().map(|f| (f.check, f.seq)).collect()
        };
        if name == "r-v9-two-sales-before-version-10.jsonl" {
            assert!(c9.rejects(Check::Unsupported, 7), "{name}:\n{c9}");
            assert!(c10.accepted(), "{name} as version 10:\n{c10}");
        } else {
            assert_eq!(found(&c9), found(&c10), "{name}:\n{c9}\n{c10}");
        }
        n += 1;
    }
    assert_eq!(n, 36, "the fixtures of version 9");
    let v10 = std::fs::read_to_string(fixture("a-v10-two-sales.jsonl")).expect("a fixture");
    let header = v10.lines().next().expect("a header");
    assert!(header.contains("\"version\": 10"), "{header}");
    let above = header.replacen("\"version\": 10", "\"version\": 13", 1);
    let err = History::parse(&format!("{above}\n")).expect_err(&above);
    assert_eq!(err.line, 1, "{err}");
}

/// Version 10 (§6.4.1 L1607 to L1613, L1637, §6.4.5; §7.6 L2674, L2675): each rejected fixture
/// of one key's two items, or of the journal's associations, is rejected for its own rule
/// alone, so that judging a key of several items finds nothing the fixture does not seed; the
/// fixtures of `stock-1`'s two sales are judged by their outcome, which several checks compare.
#[test]
fn v10_each_rejection_of_two_items_is_its_own() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/tessera");
    let mut n = 0;
    for entry in std::fs::read_dir(&dir).expect("the fixtures") {
        let name = entry
            .expect("an entry")
            .file_name()
            .to_string_lossy()
            .to_string();
        if !name.starts_with("r-v10-") || name.contains("two-sales") {
            continue;
        }
        n += 1;
        let v = verdict(&name);
        assert!(
            v.rejections.len() == 1,
            "{name} must be rejected once:\n{v}"
        );
    }
    assert_eq!(
        n, 12,
        "the rejected fixtures of version 10's keys of two items"
    );
}

/// The reader (slice tessera-checker-v11): version 11 is version 10 with the journal event's op
/// `forget` (an `effectId`, no home, answered `forgotten`, `unknown` or a fault) and
/// `authorize`'s answer `unknown` (the format's 'What version 11 changes from version 10');
/// version 10 knows neither, and no version is above 12.
#[test]
fn what_version_11_and_the_others_do_not_know_names_its_line() {
    use tessera_support::history::{Body, Fault, History, JournalAnswer, JournalCall};
    let header = |name: &str| -> String {
        std::fs::read_to_string(fixture(name))
            .expect("a fixture")
            .lines()
            .next()
            .expect("a header")
            .to_string()
    };
    let v11 = header("a-v11-forgotten-registered.jsonl");
    let v10 = header("a-v10-two-sales.jsonl");
    assert!(v11.contains("\"version\": 11"), "{v11}");
    let e = "00000000000000020000000000000001";
    let event =
        |fields: &str| format!("{{\"seq\": 1, \"time\": 0, \"kind\": \"journal\", {fields}}}");
    let forget = |answer: &str| {
        event(&format!(
            "\"op\": \"forget\", \"effectId\": \"{e}\", \"answer\": \"{answer}\""
        ))
    };
    let unknown = event(&format!(
        "\"op\": \"authorize\", \"home\": 2, \"effectId\": \"{e}\", \"answer\": \"unknown\""
    ));
    let in_v11 = |line: String| (format!("{v11}\n{line}\n"), 2);
    let cases = [
        // Version 10 knows neither.
        (format!("{v10}\n{}\n", forget("forgotten")), 2),
        (format!("{v10}\n{unknown}\n"), 2),
        // A forget answered as no other op is, or without its effect ID.
        in_v11(forget("registered")),
        in_v11(forget("refused")),
        in_v11(forget("stale")),
        in_v11(event("\"op\": \"forget\", \"answer\": \"forgotten\"")),
        // An answer unknown to an op other than authorize, forget and lookup.
        in_v11(event(&format!(
            "\"op\": \"report\", \"home\": 2, \"effectId\": \"{e}\", \"attempt\": 1, \
             \"outcome\": \"created\", \"answer\": \"unknown\""
        ))),
        in_v11(event(&format!(
            "\"op\": \"acknowledge\", \"home\": 2, \"effectId\": \"{e}\", \"answer\": \"unknown\""
        ))),
        in_v11(event(&format!(
            "\"op\": \"reconcile\", \"effectId\": \"{e}\", \"resolution\": \"resolve\", \
             \"answer\": \"unknown\""
        ))),
        // An authorize still names its home.
        in_v11(unknown.replacen("\"home\": 2, ", "", 1)),
        (v11.replacen("\"version\": 11", "\"version\": 13", 1), 1),
    ];
    for (text, line) in cases {
        let err = History::parse(&text).expect_err(&text);
        assert_eq!(err.line, line, "{err}");
    }
    let read = |line: &str| -> (Option<u64>, JournalCall, JournalAnswer) {
        let h = History::parse(&format!("{v11}\n{line}\n")).unwrap_or_else(|e| panic!("{e}"));
        match &h.events[0].body {
            Body::Journal { home, call, answer } => (*home, call.clone(), *answer),
            other => panic!("{line}: {other:?}"),
        }
    };
    for (answer, read_as) in [
        ("forgotten", JournalAnswer::Forgotten),
        ("unknown", JournalAnswer::Unknown),
        ("lost", JournalAnswer::Fault(Fault::Lost)),
        ("ambiguous", JournalAnswer::Fault(Fault::Ambiguous)),
        ("unavailable", JournalAnswer::Fault(Fault::Unavailable)),
    ] {
        let (home, call, got) = read(&forget(answer));
        assert_eq!(home, None, "a forget names no home");
        assert!(matches!(call, JournalCall::Forget { .. }), "{call:?}");
        assert_eq!(call.name(), "forget");
        assert_eq!(got, read_as, "{answer}");
    }
    let (home, call, got) = read(&unknown);
    assert_eq!(home, Some(2));
    assert!(matches!(call, JournalCall::Authorize { .. }), "{call:?}");
    assert_eq!(got, JournalAnswer::Unknown);
}

/// The reader and the oracle (slice tessera-checker-v11): version 11 is version 10 with a journal
/// that may forget (the format: "Everything else is version 10's"). Every fixture of versions 9
/// and 10 written as version 11 reads to the same events and gets the same verdict, but the one
/// with two sales in one request, which version 9 refuses as unsupported.
#[test]
fn version_11_is_version_10_with_a_journal_that_forgets() {
    use tessera_support::history::History;
    use tessera_support::oracle::check;
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/tessera");
    let mut n = 0;
    for entry in std::fs::read_dir(&dir).expect("the fixtures") {
        let name = entry
            .expect("an entry")
            .file_name()
            .to_string_lossy()
            .to_string();
        let version = if name.starts_with("a-v9-") || name.starts_with("r-v9-") {
            "\"version\": 9"
        } else if name.starts_with("a-v10-") || name.starts_with("r-v10-") {
            "\"version\": 10"
        } else {
            continue;
        };
        let before = std::fs::read_to_string(dir.join(&name)).expect("a fixture");
        let v11 = before.replacen(version, "\"version\": 11", 1);
        assert_ne!(before, v11, "{name}: a version 9 or 10 header");
        let (h, h11) = (
            History::parse(&before).expect(&name),
            History::parse(&v11).expect(&name),
        );
        assert_eq!(h.events, h11.events, "{name}");
        let (c, c11) = (check(&h), check(&h11));
        let found = |v: &Verdict| -> Vec<(Check, Option<u64>)> {
            v.rejections.iter().map(|f| (f.check, f.seq)).collect()
        };
        if name == "r-v9-two-sales-before-version-10.jsonl" {
            assert!(c11.accepted(), "{name} as version 11:\n{c11}");
        } else {
            assert_eq!(found(&c), found(&c11), "{name}:\n{c}\n{c11}");
        }
        n += 1;
    }
    assert_eq!(n, 36 + 24, "the fixtures of versions 9 and 10");
}

/// Version 11 (§6.4.1 L1627 to L1631; the format's `forget`): each rejected fixture is rejected
/// once, for its own rule, so that judging a journal that forgets finds nothing the fixture does
/// not seed.
#[test]
fn v11_each_rejection_is_its_own() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/tessera");
    let mut n = 0;
    for entry in std::fs::read_dir(&dir).expect("the fixtures") {
        let name = entry
            .expect("an entry")
            .file_name()
            .to_string_lossy()
            .to_string();
        if !name.starts_with("r-v11-") {
            continue;
        }
        n += 1;
        let v = verdict(&name);
        assert!(
            v.rejections.len() == 1,
            "{name} must be rejected once:\n{v}"
        );
    }
    // 19 of the journal that forgets, and (slice tessera-checker-v12) three requests of version 12
    // in a version 11 history, unsupported, and version 11's price list with version 12's count.
    assert_eq!(n, 23, "the rejected fixtures of version 11");
}

/// The reader (slice tessera-checker-v12): version 12 is version 11 with a `recipient` event's
/// `attempt` and `sent`, both always present, whatever the answer, and `sent` no later than the
/// event's `time`, and with a resolving `reconcile`'s `finding`, whatever the answer, and none of
/// one with `another` (the format's 'What version 12 changes from version 11'); versions 9 to 11
/// know none of them, and no version is above 12.
#[test]
fn what_version_12_and_the_others_do_not_know_names_its_line() {
    use tessera_support::history::{Body, History, JournalCall, RestsOn, Sending};
    let header = |name: &str| -> String {
        std::fs::read_to_string(fixture(name))
            .expect("a fixture")
            .lines()
            .next()
            .expect("a header")
            .to_string()
    };
    let v12 = header("a-v12-deposed-packet.jsonl");
    assert!(v12.contains("\"version\": 12"), "{v12}");
    let call = |answer: &str, time: &str, fields: &str| {
        format!(
            "{{\"seq\": 1, {time}\"kind\": \"recipient\", \"home\": 2, \"op\": \
             \"createIfAbsent\", \"effectId\": \"00000000000000020000000000000001\", \"order\": \
             [2, 4, 1], \"answer\": \"{answer}\"{fields}}}"
        )
    };
    let at = "\"time\": 7, ";
    let of = |version: u64, line: &str| {
        let header = v12.replacen("\"version\": 12", &format!("\"version\": {version}"), 1);
        format!("{header}\n{line}\n")
    };
    let mut cases = vec![
        // Both present, of the right kind, the attempt from 1, and sent no later than handled.
        (of(12, &call("created", at, "")), 2),
        (of(12, &call("created", at, ", \"attempt\": 1")), 2),
        (of(12, &call("created", at, ", \"sent\": 6")), 2),
        (of(12, &call("lost", at, ", \"sent\": 6")), 2),
        (
            of(12, &call("created", at, ", \"attempt\": 0, \"sent\": 6")),
            2,
        ),
        (
            of(
                12,
                &call("created", at, ", \"attempt\": \"1\", \"sent\": 6"),
            ),
            2,
        ),
        (
            of(12, &call("created", at, ", \"attempt\": 1, \"sent\": 8")),
            2,
        ),
        // Without a time, nothing says when it was handled.
        (
            of(12, &call("created", "", ", \"attempt\": 1, \"sent\": 6")),
            2,
        ),
        (of(13, ""), 1),
    ];
    let reconcile = |resolution: &str, answer: &str, fields: &str| {
        format!(
            "{{\"seq\": 1, \"time\": 7, \"kind\": \"journal\", \"op\": \"reconcile\", \
             \"effectId\": \"00000000000000020000000000000001\", \"resolution\": \
             \"{resolution}\", \"answer\": \"{answer}\"{fields}}}"
        )
    };
    let (ordered, not) = (
        ", \"finding\": \"ordered\"",
        ", \"finding\": \"notOrdered\"",
    );
    for answer in ["resolved", "refused", "unavailable", "lost"] {
        cases.push((of(12, &reconcile("resolve", answer, "")), 2));
    }
    for wrong in ["\"found\"", "true", "null"] {
        let fields = format!(", \"finding\": {wrong}");
        cases.push((of(12, &reconcile("resolve", "resolved", &fields)), 2));
    }
    for finding in [ordered, not] {
        cases.push((of(12, &reconcile("another", "retryable", finding)), 2));
        for version in 9..=11 {
            cases.push((of(version, &reconcile("resolve", "resolved", finding)), 2));
            cases.push((of(version, &reconcile("another", "retryable", finding)), 2));
        }
    }
    for version in 9..=11 {
        cases.push((of(version, &call("created", at, ", \"attempt\": 1")), 2));
        cases.push((of(version, &call("created", at, ", \"sent\": 6")), 2));
    }
    for (text, line) in cases {
        let err = History::parse(&text).expect_err(&text);
        assert_eq!(err.line, line, "{err}");
    }
    for (version, resolution, fields, expected) in [
        (12, "resolve", ordered, Some(RestsOn::Ordered)),
        (12, "resolve", not, Some(RestsOn::NotOrdered)),
        (12, "another", "", None),
        (11, "resolve", "", None),
        (9, "another", "", None),
    ] {
        let text = of(version, &reconcile(resolution, "refused", fields));
        let h = History::parse(&text).unwrap_or_else(|e| panic!("{e}"));
        assert!(
            matches!(&h.events[0].body, Body::Journal {
                call: JournalCall::Reconcile { finding, .. }, ..
            } if *finding == expected),
            "{text}"
        );
    }
    for (answer, sent) in [("created", 6), ("unavailable", 7), ("ambiguous", 0)] {
        let fields = format!(", \"attempt\": 3, \"sent\": {sent}");
        let text = of(12, &call(answer, at, &fields));
        let h = History::parse(&text).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(h.events[0].time, Some(7), "{text}");
        assert!(
            matches!(&h.events[0].body, Body::Recipient { sending: Some(s), .. }
                if *s == Sending { attempt: 3, sent }),
            "{text}"
        );
    }
    for version in 9..=11 {
        let text = of(version, &call("created", at, ""));
        let h = History::parse(&text).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(h.events[0].time, None, "{text}");
        assert!(
            matches!(&h.events[0].body, Body::Recipient { sending: None, .. }),
            "{text}"
        );
    }
}

/// The oracle (slice tessera-checker-v12): the outbox's histories of versions 9 to 11 written as
/// version 12, each call to the recipient under its effect's latest attempt authorized or shown
/// before it (1 where there is none) and sent as it was handled, and each reconciliation that
/// resolves an item with the finding that is true of it, get the verdict they have: where each call
/// is prompt, judging it by its own attempt and time finds what the rule of the versions before
/// found by the effect's latest.
#[test]
fn a_prompt_call_is_judged_as_before_version_12() {
    use tessera_support::history::{
        Body, Fault, History, JournalAnswer, JournalCall, JournalState, RecipientAnswer,
        Resolution, RestsOn, Sending,
    };
    use tessera_support::oracle::check;
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/tessera");
    let mut n = 0;
    for entry in std::fs::read_dir(&dir).expect("the fixtures") {
        let name = entry
            .expect("an entry")
            .file_name()
            .to_string_lossy()
            .to_string();
        let lifted = ["a-v9-", "r-v9-", "a-v10-", "r-v10-", "a-v11-", "r-v11-"];
        // The operations of version 12 and the sale of version 10, which the version decides.
        let of_the_version = [
            "r-v9-two-sales-before-version-10.jsonl",
            "a-v11-price-list.jsonl",
            "r-v11-price-list-with-the-list.jsonl",
            "r-v11-count-of-request.jsonl",
            "r-v11-enqueue-many.jsonl",
            "r-v11-keep-items.jsonl",
        ];
        if !lifted.iter().any(|p| name.starts_with(p)) || of_the_version.contains(&name.as_str()) {
            continue;
        }
        let text = std::fs::read_to_string(dir.join(&name)).expect("a fixture");
        let h = History::parse(&text).expect(&name);
        let mut h12 = h.clone();
        h12.header.version = 12;
        let mut latest = std::collections::HashMap::new();
        let mut made = std::collections::HashSet::new();
        for ev in &mut h12.events {
            // The fixtures' own times (`Group.ev` of generate.py).
            let time = 1000 * ev.seq;
            if !matches!(ev.body, Body::Entry(_)) {
                ev.time = Some(time);
            }
            match &mut ev.body {
                Body::Journal { call, answer, .. } => {
                    let shown = match answer {
                        JournalAnswer::Authorized(n) => Some(*n),
                        JournalAnswer::State(state, Some(n))
                            if *n >= 1 && *state != JournalState::Registered =>
                        {
                            Some(*n)
                        }
                        _ => None,
                    };
                    if let (Some(id), Some(n)) = (call.effect_id(), shown) {
                        latest.insert(id, n);
                    }
                    if let JournalCall::Reconcile {
                        effect_id,
                        resolution: Resolution::Resolve,
                        finding,
                    } = call
                    {
                        *finding = Some(if made.contains(effect_id) {
                            RestsOn::Ordered
                        } else {
                            RestsOn::NotOrdered
                        });
                    }
                }
                Body::Recipient {
                    effect_id,
                    sending,
                    answer,
                    ..
                } => {
                    if matches!(
                        answer,
                        RecipientAnswer::Created
                            | RecipientAnswer::Exists
                            | RecipientAnswer::Fault(Fault::Lost | Fault::Ambiguous)
                    ) {
                        made.insert(*effect_id);
                    }
                    *sending = Some(Sending {
                        attempt: latest.get(effect_id).copied().unwrap_or(1),
                        sent: time,
                    });
                }
                _ => {}
            }
        }
        let found = |v: &Verdict| -> Vec<(Check, Option<u64>)> {
            v.rejections.iter().map(|f| (f.check, f.seq)).collect()
        };
        let (c, c12) = (check(&h), check(&h12));
        assert_eq!(found(&c), found(&c12), "{name}:\n{c}\n{c12}");
        n += 1;
    }
    assert_eq!(n, 35 + 24 + 24, "the outbox's fixtures of versions 9 to 11");
}

/// Version 12 (§6.4.1 L1613 to L1631, §6.4.2 L1649, L1651; the format's 'What version 12 changes'):
/// each rejected fixture of a call to the recipient or of a reconciliation (those of `stock-1`) is
/// rejected once, for its own rule, so that a call has one finding; the fixtures of `shop-2`'s
/// requests are judged by their outcome, which several checks compare.
#[test]
fn v12_each_rejection_of_a_call_is_its_own() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/tessera");
    let mut n = 0;
    for entry in std::fs::read_dir(&dir).expect("the fixtures") {
        let name = entry
            .expect("an entry")
            .file_name()
            .to_string_lossy()
            .to_string();
        if !name.starts_with("r-v12-")
            || !std::fs::read_to_string(fixture(&name))
                .expect("a fixture")
                .contains("\"operations\": \"stock-1\"")
        {
            continue;
        }
        n += 1;
        let v = verdict(&name);
        assert!(
            v.rejections.len() == 1,
            "{name} must be rejected once:\n{v}"
        );
    }
    assert_eq!(
        n, 32,
        "the rejected calls and reconciliations of version 12"
    );
}

/// Version 12: what the oracle accepts of a call and cannot decide it notes, once and at the call:
/// an attempt that only a lookup showed, and a call sent after its attempt was closed, its
/// registration's loss found, or its item unresolved, by a leader that the history does not show to
/// have known it (§6.4.1 L1631, §6.4.2 L1649, L1651). A late packet sent in time, a repeated call,
/// equal times, a resolution on the order found and a late call after it, a resolution where no
/// order is ever made, and one that stands after a loss it accepts without a note.
#[test]
fn v12_what_the_history_does_not_show_is_noted() {
    let noted = |name: &str| -> Vec<(Check, Option<u64>)> {
        let v = verdict(name);
        assert!(v.accepted(), "{name}:\n{v}");
        v.notes.iter().map(|f| (f.check, f.seq)).collect()
    };
    for name in [
        "a-v12-deposed-packet.jsonl",
        "a-v12-again-after-a-refusal.jsonl",
        "a-v12-equal-times.jsonl",
        "a-v12-resolved-on-the-order-found.jsonl",
        "a-v12-late-after-the-order-found.jsonl",
        "a-v12-no-order-made.jsonl",
        "a-v12-let-stand-arrives-before-the-finding.jsonl",
        "a-v12-repeated-while-unresolved.jsonl",
        "a-v12-resolution-stands.jsonl",
        "a-v12-sixteen-effects.jsonl",
    ] {
        assert_eq!(noted(name), [], "{name}");
    }
    for name in [
        "a-v12-repeated-and-late.jsonl",
        "a-v12-late-without-idempotency.jsonl",
        "a-v12-another-at-an-idempotent-recipient.jsonl",
        "a-v12-attempt-by-lookup.jsonl",
        "a-v12-loss-unknown-to-the-sender.jsonl",
    ] {
        let notes = noted(name);
        assert!(
            matches!(notes[..], [(Check::Recipient, Some(_))]),
            "{name}: {notes:?}"
        );
    }
}

/// The reader (TM9): version 13 is version 12 with the groups of every lineage, each with its
/// `lineage` and what it began `from`, a restored home's `initial` `null`; the `lineage` of an
/// `invoke` and a `fault` and the `group` of a `reservation`, always present; the event
/// `lineage`; the six records of a restored home; `lineages` and `late` beside an answer, both or
/// neither, `late` `null` beside a read; and the refusal `Unreconciled` (the format's 'What
/// version 13 changes from version 12'). Version 12 knows none of them, and no version is above
/// 13.
#[test]
fn what_version_13_and_the_others_do_not_know_names_its_line() {
    use tessera_support::history::{Beside, Body, History, Record, Step};
    let header = |name: &str| -> String {
        let text = std::fs::read_to_string(fixture(name)).expect("a fixture");
        text.lines().next().expect("a header").to_string()
    };
    let v12 = header("a-v12-deposed-packet.jsonl");
    let v13 = header("a-v13-restored.jsonl");
    assert!(v13.contains("\"version\": 13"), "{v13}");
    let of = |version: u64, line: &str| {
        let header = if version == 13 { &v13 } else { &v12 };
        format!("{header}\n{line}\n")
    };
    let digest = "ab".repeat(48);
    let event = |fields: &str| format!("{{\"seq\": 1, \"time\": 7, {fields}}}");
    let control = |group: u64, fields: &str| {
        event(&format!(
            "\"kind\": \"entry\", \"group\": {group}, \"index\": 9, \"term\": 2, \"home\": 2, \
             \"type\": \"sessionControl\", \"revision\": 9, \"record\": {{{fields}}}"
        ))
    };
    let answer = |fields: &str| {
        event(&format!(
            "\"kind\": \"reply\", \"connection\": 1, \"attempt\": \"x\", \"response\": {{{fields}}}"
        ))
    };
    let committed = "\"kind\": \"committed\", \"result\": 1, \"revision\": 4, \"receipt\": {\"hex\": \
                     \"00\"}";
    let read = "\"kind\": \"read\", \"result\": 1, \"revision\": 4";
    let fence = "\"control\": \"fence\", \"lineage\": 2, \"fences\": [[1, 20]], \"oids\": [1, 2], \
                 \"effectIds\": [1, 2], \"new\": false";
    let late = format!(
        "\"control\": \"late\", \"issuer\": 1, \"key\": {{\"caller\": \"bob\", \"session\": 6, \
         \"token\": \"b\"}}, \"binding\": {{\"hex\": \"{digest}\"}}, \"outcome\": {{\"kind\": \
         \"committed\", \"result\": 1}}, \"receipt\": {{\"hex\": \"00\"}}, \"effects\": []"
    );
    let key = format!("\"key\": {{\"hex\": \"{digest}\"}}");
    // Each form of version 13, which it reads and version 12 refuses.
    let forms = [
        event(
            "\"kind\": \"lineage\", \"act\": \"fenced\", \"lineage\": 1, \"session\": 20, \"by\": 2",
        ),
        event("\"kind\": \"lineage\", \"act\": \"inService\", \"lineage\": 2"),
        control(1, fence),
        control(1, "\"control\": \"inService\", \"lineage\": 2"),
        control(
            1,
            "\"control\": \"complete\", \"issuer\": 1, \"runs\": [[1, 5], [7, 20]]",
        ),
        control(
            1,
            &format!("\"control\": \"notAdmitted\", \"issuer\": 1, \"session\": 6, {key}"),
        ),
        control(1, &late),
        control(1, &format!("\"control\": \"decided\", {key}")),
        answer(&format!(
            "{committed}, \"lineages\": [1, 2], \"late\": null"
        )),
        answer(&format!(
            "{committed}, \"lineages\": [1, 2], \"late\": {{\"hex\": \"85\"}}"
        )),
        answer(
            "\"kind\": \"retiredRequest\", \"disposition\": \"wasCommitted\", \"lineages\": [1, 2], \"late\": null",
        ),
        answer(&format!("{read}, \"lineages\": [null, 2], \"late\": null")),
        answer("\"kind\": \"notAdmitted\", \"reason\": \"Unreconciled\""),
        event("\"kind\": \"fault\", \"what\": \"crash\", \"node\": 1, \"lineage\": 1"),
        event(
            "\"kind\": \"reservation\", \"home\": 2, \"what\": \"oids\", \"number\": 2, \"range\": [1, 2], \"group\": 2",
        ),
    ];
    for line in &forms {
        History::parse(&of(13, line)).unwrap_or_else(|e| panic!("{line}: {e}"));
        let err = History::parse(&of(12, line)).expect_err(line);
        assert_eq!(err.line, 2, "{err}");
    }
    // What version 13 refuses.
    let wrong = [
        event("\"kind\": \"lineage\", \"act\": \"restored\", \"lineage\": 2"),
        event("\"kind\": \"lineage\", \"act\": \"fenced\", \"lineage\": 1, \"session\": 20"),
        control(1, &fence.replace("[[1, 20]]", "[1, 20]")),
        control(1, &fence.replace("\"oids\": [1, 2]", "\"oids\": []")),
        control(1, &fence.replace("false", "0")),
        control(
            1,
            "\"control\": \"complete\", \"issuer\": 1, \"runs\": [[5, 1]]",
        ),
        control(
            1,
            "\"control\": \"notAdmitted\", \"issuer\": 1, \"session\": 6, \"key\": {\"hex\": \"ab\"}",
        ),
        control(1, &late.replace(", \"effects\": []", "")),
        control(1, "\"control\": \"undecided\""),
        answer(&format!("{committed}, \"lineages\": [1, 2]")),
        answer(&format!(
            "{committed}, \"lineages\": [null, 2], \"late\": null"
        )),
        answer(&format!(
            "{committed}, \"lineages\": [1, 2], \"late\": \"85\""
        )),
        answer(&format!("{read}, \"lineages\": [2, 2], \"late\": null")),
        answer(&format!("{read}, \"lineages\": [null, 2]")),
        answer(&format!(
            "{read}, \"lineages\": [null, 2], \"late\": {{\"hex\": \"85\"}}"
        )),
        answer("\"kind\": \"unrecorded\", \"revision\": 4, \"lineages\": [1, 2], \"late\": null"),
        event("\"kind\": \"fault\", \"what\": \"crash\", \"node\": 1"),
        event(
            "\"kind\": \"reservation\", \"home\": 2, \"what\": \"oids\", \"number\": 2, \"range\": [1, 2]",
        ),
    ];
    for line in &wrong {
        let err = History::parse(&of(13, line)).expect_err(line);
        assert_eq!(err.line, 2, "{err}");
    }
    // The header: a lineage from 1, a `from` always present and of an earlier lineage, an `initial`
    // `null` only of a group that began from another, and a home once in each lineage.
    let second = "\"group\": 2, \"lineage\": 2";
    assert!(v13.contains(second), "{v13}");
    for (what, by) in [
        (second, "\"group\": 2, \"lineage\": 0"),
        (second, "\"group\": 2, \"lineage\": 1"),
        (second, "\"group\": 2"),
        (", \"from\": null", ""),
        ("\"initial\": {\"count\": 0}", "\"initial\": null"),
        ("{\"group\": 1, \"position\"", "{\"group\": 3, \"position\""),
        ("{\"group\": 1, \"position\"", "{\"group\": 2, \"position\""),
        ("\"version\": 13", "\"version\": 14"),
        ("\"version\": 13", "\"version\": 12"),
    ] {
        assert!(v13.contains(what), "{what}: {v13}");
        let err = History::parse(&v13.replacen(what, by, 1)).expect_err(by);
        assert_eq!(err.line, 1, "{by}: {err}");
    }
    // What the reader makes of them.
    let read = |line: &str| {
        History::parse(&of(13, line))
            .expect(line)
            .events
            .remove(0)
            .body
    };
    assert_eq!(
        read(&forms[0]),
        Body::Lineage(Step::Fenced {
            lineage: 1,
            session: 20,
            by: 2
        })
    );
    let Body::Entry(e) = read(&forms[2]) else {
        panic!("an entry");
    };
    assert!(
        matches!(&e.record, Record::SessionFence { lineage: 2, fences, new: false, .. }
            if fences[..] == [(1, 20)]),
        "{e:?}"
    );
    let beside = |body: Body| match body {
        Body::Reply { beside, .. } => beside,
        other => panic!("{other:?}"),
    };
    assert_eq!(
        beside(read(&forms[9])),
        Beside {
            lineages: Some((Some(1), 2)),
            late: Some(Some(vec![0x85]))
        }
    );
    assert_eq!(
        beside(read(&forms[11])),
        Beside {
            lineages: Some((None, 2)),
            late: Some(None)
        }
    );
    assert_eq!(beside(read(&forms[12])), Beside::default());
}

/// The oracle (TM9): a history of versions 5 to 12 written as version 13, its groups all of lineage 1
/// and begun with nothing, gets the verdict and the notes it has: what version 13 adds is of a
/// restoration. Left out are the histories whose own version is what they show (an operation, a
/// price list's objects, the attempt and the finding that version 12 adds).
#[test]
fn a_history_of_one_lineage_is_judged_as_before_version_13() {
    use tessera_support::history::History;
    use tessera_support::oracle::check;
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/tessera");
    let (mut n, mut wrong) = (0, Vec::new());
    for entry in std::fs::read_dir(&dir).expect("the fixtures") {
        let name = entry.expect("an entry").file_name();
        let name = name.to_string_lossy().to_string();
        if !name.ends_with(".jsonl") || name.starts_with("m-") {
            continue;
        }
        let text = std::fs::read_to_string(fixture(&name)).expect("a fixture");
        let h = History::parse(&text).unwrap_or_else(|e| panic!("{name}: {e}"));
        let version = h.header.version;
        let calls = text.contains("\"kind\": \"recipient\"") || text.contains("\"reconcile\"");
        let of_its_version = [
            "before-version",
            "price-list",
            "count-of-request",
            "enqueue-many",
        ]
        .iter()
        .chain(&["keep-items"])
        .any(|w| name.contains(w));
        if !(5..=12).contains(&version) || of_its_version || (version < 12 && calls) {
            continue;
        }
        n += 1;
        let mut lines = text.lines();
        let mut header = lines
            .next()
            .expect("a header")
            .replace(&format!("\"version\": {version}"), "\"version\": 13");
        if version < 9 {
            header = header.replace("\"profile\": {", "\"profile\": {\"dispatch\": \"none\", ");
        }
        header = header.replace("\"voters\":", "\"lineage\": 1, \"from\": null, \"voters\":");
        let mut out = header;
        for line in lines {
            let mut line = line.to_string();
            for kind in ["invoke", "fault"] {
                let of = format!("\"kind\": \"{kind}\",");
                line = line.replacen(&of, &format!("{of} \"lineage\": 1,"), 1);
            }
            for g in &h.header.groups {
                for s in &g.homes {
                    let of = format!("\"kind\": \"reservation\", \"home\": {},", s.home);
                    line = line.replacen(&of, &format!("{of} \"group\": {},", g.group), 1);
                }
            }
            out.push('\n');
            out.push_str(&line);
        }
        let again = History::parse(&out).unwrap_or_else(|e| panic!("{name}: {e}\n{out}"));
        let found = |h: &History| {
            let v = check(h);
            let mut all: Vec<String> = v
                .rejections
                .iter()
                .map(|f| format!("{} at {:?}", f.check.name(), f.seq))
                .chain(
                    v.notes
                        .iter()
                        .map(|f| format!("note {} at {:?}", f.check.name(), f.seq)),
                )
                .collect();
            all.sort();
            all
        };
        let (before, after) = (found(&h), found(&again));
        if before != after {
            wrong.push(format!(
                "{name}: {before:?} as version {version}, {after:?} as 13"
            ));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    assert_eq!(n, 153, "the histories of one lineage");
}

/// Version 13: each rejected fixture is rejected for its own rule and once, so that no check finds
/// what the fixture does not break; the header's two name no event.
#[test]
fn v13_each_rejection_is_its_own() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/tessera");
    let (mut n, mut several) = (0, Vec::new());
    for entry in std::fs::read_dir(&dir).expect("the fixtures") {
        let name = entry.expect("an entry").file_name();
        let name = name.to_string_lossy().to_string();
        if !name.starts_with("r-v13-") {
            continue;
        }
        n += 1;
        let v = verdict(&name);
        if v.rejections.len() != 1 {
            several.push(format!("{name}:\n{v}"));
        }
    }
    assert!(several.is_empty(), "{}", several.join("\n"));
    assert_eq!(n, 129, "the rejected histories of version 13");
    for (name, what) in [
        ("r-v13-position-not-in-the-log.jsonl", "position"),
        ("r-v13-restored-home-begins-anew.jsonl", "initial"),
        (
            "r-v13-another-operation-specification.jsonl",
            "operation specification",
        ),
    ] {
        let v = verdict(name);
        assert!(
            v.rejections
                .iter()
                .all(|f| f.check == Check::Header && f.seq.is_none() && f.message.contains(what)),
            "{name}:\n{v}"
        );
    }
}

/// Version 13: a home restored from a group that does not list it, though its log has the home's
/// entries: the header is not true of the log, and nothing more is judged.
#[test]
fn v13_a_home_restored_from_a_group_without_it() {
    use tessera_support::history::History;
    use tessera_support::oracle::check;
    let text = std::fs::read_to_string(fixture("a-v13-reconciled.jsonl")).expect("a fixture");
    let first = "\"homes\": [{\"home\": 2,";
    assert!(text.contains(first), "{text}");
    let text = text.replacen(first, "\"homes\": [{\"home\": 9,", 1);
    let v = check(&History::parse(&text).unwrap_or_else(|e| panic!("{e}")));
    assert!(
        v.rejections
            .iter()
            .any(|f| f.check == Check::Header && f.message.contains("does not list it")),
        "{v}"
    );
}

/// Version 13: an accepted history is accepted without a note, but where the oracle takes what the
/// format or the specification leaves open, or what the history does not show, which it notes once.
#[test]
fn v13_what_is_left_open_is_noted() {
    let open = [
        ("a-v13-compacted-on-the-fence.jsonl", Check::Compaction),
        ("a-v13-decided-twice.jsonl", Check::Proof),
        ("a-v13-unreconciled-after-service.jsonl", Check::Service),
        ("a-v13-sent-after-service.jsonl", Check::RestoredDispatch),
        ("a-v13-complete-written-again.jsonl", Check::Proof),
        ("a-v13-proof-written-again.jsonl", Check::Proof),
    ];
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/tessera");
    let mut wrong = Vec::new();
    for entry in std::fs::read_dir(&dir).expect("the fixtures") {
        let name = entry.expect("an entry").file_name();
        let name = name.to_string_lossy().to_string();
        if name.starts_with("a-v13-") {
            let v = verdict(&name);
            let noted: Vec<Check> = v.notes.iter().map(|f| f.check).collect();
            let expected = open.iter().filter(|(n, _)| *n == name).map(|(_, c)| *c);
            if noted != expected.collect::<Vec<_>>() {
                wrong.push(format!("{name}:\n{v}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// A version 5 history of one shop-1 home: its creation, a price list of `listed` objects, a
/// `stock:count:` whose dependency set names the root, the map of items and the first `named - 2`
/// objects of the list (`named` in all), and a delivery refused `LimitExceeded(dependencySet)`.
/// Returns the text, the completion's `seq` and the refusal's.
fn dependency_set_of(listed: u64, named: u64) -> (String, u64, u64) {
    let header = std::fs::read_to_string(fixture("a-v5-one-home.jsonl"))
        .expect("a fixture")
        .lines()
        .next()
        .expect("a header")
        .replacen("\"stock-1\"", "\"shop-1\"", 1)
        .replacen("{\"count\": 0}", "{\"items\": {}}", 1);
    let oid = |serial: u64| format!("{:016x}{serial:016x}", 2);
    let quoted = |serials: std::ops::Range<u64>| {
        serials
            .map(|n| format!("\"{}\"", oid(n)))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let entry = |seq: u64, revision: u64, kind: &str, record: String| {
        format!(
            "{{\"seq\": {seq}, \"kind\": \"entry\", \"index\": {revision}, \"term\": 1, \
             \"group\": 1, \"home\": 2, \"type\": \"{kind}\", \"revision\": {revision}, \
             \"record\": {record}}}"
        )
    };
    let (root, items) = (oid(1), oid(2));
    let request = |seq: u64, token: &str, selector: &str, args: &str| {
        let key = format!("{{\"caller\": \"carol\", \"session\": 6, \"token\": \"{token}\"}}");
        let binding = format!(
            "{{\"receiver\": \"{root}\", \"selector\": \"{selector}\", \"args\": {args}, \
             \"declared\": []}}"
        );
        let invoke = format!(
            "{{\"seq\": {seq}, \"time\": 1, \"kind\": \"invoke\", \"caller\": \"carol\", \
             \"connection\": 1, \"attempt\": \"{token}\", \"op\": \"request\", \"home\": 2, \
             \"key\": {key}, \"binding\": {binding}}}"
        );
        (invoke, key, binding)
    };
    let completion =
        |key: &str, binding: &str, result: u64, published: &str, changed: &str, deps: &str| {
            format!(
                "{{\"key\": {key}, \"binding\": {binding}, \"outcome\": {{\"kind\": \"committed\", \
             \"result\": {result}, \"effects\": []}}, \"published\": [{published}], \"changed\": \
             [{changed}], \"effects\": [], \"dependencies\": [{deps}]}}"
            )
        };
    let version = "00000000000000000000000000000000";
    let deps = (1..=named)
        .map(|n| format!("{{\"oid\": \"{}\", \"version\": \"{version}\"}}", oid(n)))
        .collect::<Vec<_>>()
        .join(", ");
    let (list_invoke, list_key, list_binding) =
        request(3, "p-1", "publishPriceList:of:", &format!("[{listed}, 1]"));
    let (stock_invoke, stock_key, stock_binding) =
        request(5, "s-1", "stock:count:", "[\"tea\", 1]");
    let (refused_invoke, _, _) = request(7, "s-2", "stock:count:", "[\"tea\", 2]");
    let lines = [
        header,
        entry(
            1,
            1,
            "allocationBlock",
            "{\"term\": 1, \"serials\": [1, 16384], \"effects\": [1, 256]}".into(),
        ),
        entry(
            2,
            2,
            "placementControl",
            format!(
                "{{\"control\": \"homeCreate\", \"root\": \"{root}\", \"published\": [\"{root}\", \
                 \"{items}\"]}}"
            ),
        ),
        list_invoke,
        entry(
            4,
            3,
            "mutationCompletion",
            completion(
                &list_key,
                &list_binding,
                listed,
                &quoted(3..3 + listed),
                "",
                "",
            ),
        ),
        stock_invoke,
        entry(
            6,
            4,
            "mutationCompletion",
            completion(
                &stock_key,
                &stock_binding,
                1,
                "",
                &format!("\"{root}\""),
                &deps,
            ),
        ),
        refused_invoke,
        "{\"seq\": 8, \"time\": 1, \"kind\": \"reply\", \"connection\": 1, \"attempt\": \"s-2\", \
         \"response\": {\"kind\": \"notAdmitted\", \"reason\": \"LimitExceeded(dependencySet)\"}}"
            .into(),
    ];
    (lines.join("\n") + "\n", 6, 8)
}

/// Appendix A L3332 (a dependency set of at most 10,000 objects), §7.2 L2205 (a turn with its
/// dependency set at its bound commits), §2.5 row 1 (a refusal names a bound the request passes):
/// at a home that publishes 10,003 objects, a completion naming 10,000 of them is accepted, one
/// naming 10,001 is rejected; and the refusal `LimitExceeded(dependencySet)` there is accepted,
/// since a dependency set can pass the bound. Built in memory: such a history is too large to be
/// a fixture.
#[test]
fn dependency_set_at_its_bound_and_past_it() {
    use tessera_support::history::History;
    use tessera_support::oracle::check;
    let (at_bound, _, _) = dependency_set_of(10_001, 10_000);
    let h = History::parse(&at_bound).unwrap_or_else(|e| panic!("{e}"));
    let v = check(&h);
    assert!(v.accepted(), "a dependency set at its bound:\n{v}");
    let (past, completion, refusal) = dependency_set_of(10_001, 10_001);
    let h = History::parse(&past).unwrap_or_else(|e| panic!("{e}"));
    let v = check(&h);
    assert!(
        v.rejects(Check::Dependencies, completion),
        "a dependency set past its bound must be rejected:\n{v}"
    );
    assert!(
        !v.rejects(Check::NotAdmitted, refusal),
        "a refusal where a dependency set can pass its bound must stand:\n{v}"
    );
    let (small, _, refusal) = dependency_set_of(2, 4);
    let v = check(&History::parse(&small).unwrap_or_else(|e| panic!("{e}")));
    assert!(
        v.rejects(Check::NotAdmitted, refusal),
        "a refusal at a home of four objects must be rejected:\n{v}"
    );
}

/// Every fixture is accepted or rejected as its name says (`a-*`, `r-*`), or refused by the reader
/// (`m-*`), and every one has a test above.
#[test]
fn every_fixture_has_its_verdict() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/tessera");
    let mut n = 0;
    for entry in std::fs::read_dir(&dir).expect("the fixtures") {
        let path = entry.expect("an entry").path();
        let name = path
            .file_name()
            .expect("a name")
            .to_string_lossy()
            .to_string();
        if !name.ends_with(".jsonl") {
            continue;
        }
        n += 1;
        if name.starts_with("m-") {
            assert!(
                check_file(&path).is_err(),
                "{name} must be refused by the reader"
            );
            continue;
        }
        let v = verdict(&name);
        assert_eq!(v.accepted(), name.starts_with("a-"), "{name}:\n{v}");
    }
    assert_eq!(n, 543, "the fixtures generate.py writes");
}

/// Every `*.jsonl` under `TESSERA_HISTORIES`, recursively, through the oracle.
#[test]
fn histories_in_tessera_histories() {
    let Some(dir) = std::env::var_os("TESSERA_HISTORIES") else {
        eprintln!("note: TESSERA_HISTORIES is not set; no gate histories checked");
        return;
    };
    let mut files = Vec::new();
    let mut stack = vec![PathBuf::from(dir)];
    while let Some(d) = stack.pop() {
        for entry in std::fs::read_dir(&d).unwrap_or_else(|e| panic!("{}: {e}", d.display())) {
            let path = entry.expect("a directory entry").path();
            if path.is_dir() {
                stack.push(path);
            } else if path.extension().is_some_and(|x| x == "jsonl") {
                files.push(path);
            }
        }
    }
    files.sort();
    let mut failed = Vec::new();
    for f in &files {
        match check_file(f) {
            Ok(v) if v.accepted() => eprintln!("{}: {v}", f.display()),
            Ok(v) => failed.push(format!("{}: {v}", f.display())),
            Err(e) => failed.push(e),
        }
    }
    eprintln!(
        "{} histories checked, {} rejected",
        files.len(),
        failed.len()
    );
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}
