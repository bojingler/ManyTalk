//! The checker of TESSERA's gate histories, which `tessera_oracle.rs` runs (slice tessera-checker),
//! written from the specification (`spec/TESSERA_foundation_specification.md`, edition 18's
//! `spec/TESSERA-A1-edition-18.md`) and the history format (`tessera/docs/history-format.md`)
//! alone, never from the implementation (TESSERA's decision T27; TESSERA §7.1: "a checker
//! written independently of the implementation"). `tessera/docs/checker.md` says what it checks,
//! on what assumptions, and how to run it on a directory of histories.
//!
//! - [`json`]: a JSON reader of its own (ADR-007);
//! - [`history`]: the format's JSON Lines, versions 1 to 13, into Rust values, malformed input an
//!   error naming the line; the operation specifications `stock-1`, `shop-1` and `shop-2`;
//! - [`tce`]: edition 18's canonical encoding, for receipts and the digests of keys, bindings
//!   (with their declared dependencies) and queries (R1, R2, R6, R7);
//! - [`sha384`]: edition 18's `H` (R0), for the digests of keys, bindings and queries;
//! - [`oracle`]: the oracle of TESSERA §7.2 for one home and `stock-1` or `shop-1`, with stale
//!   reads (§2.3) and the invocation `close` (§1.4, §1.5); in version 3 for each home of a group,
//!   its observations of publication among its entries (§2.3), and the group's log that binds them
//!   (§1.1.2); in version 4 for each group's log; `shop-2`'s reads across homes and groups
//!   (§1.1.3, §1.1.4, §1.2); in version 5 each completion's dependency set (§1.3, §2.1); in
//!   version 6 the identity authority's reservations as events, which resolve an OID to its home
//!   (§1.1.1, §1.1.2, §1.2 rule 5), and `shop-2`'s `republish:` (§1.1.3); in version 7 the
//!   closure of a certified range of sessions (§1.5); in version 8 the compaction of a run of
//!   sessions to a retired range, with its record of dispositions (§1.5); and in version 9 the
//!   outbox lifecycle against the test journal and the test recipient (§6.4.1, §6.4.2, §6.4.5)
//!   and the refusal `OutboxBacklogExceeded` (§2.4); in version 10 `stock-1`'s two sales in one
//!   request, and a key whose association holds two items through the lifecycle (§6.4.1 L1607 to
//!   L1609); in version 11 a journal that no longer knows an item, and the home's
//!   `UnresolvedDelivery` of it (§6.4.1 L1627, L1631); in version 12 each call to the recipient by
//!   the attempt it was sent under and the time it was sent (§6.4.2 L1649), and `shop-2`'s
//!   `countOf:`, `enqueueMany:` and `keepItems:` as requests; in version 13 a group restored from a
//!   backup in a new recovery lineage, beside the one it began from (§6.4.3, §6.4.4, §1.4, §2.3).

#![allow(dead_code)]

pub mod history;
pub mod json;
pub mod oracle;
pub mod sha384;
pub mod tce;

use std::path::Path;

/// Reads and checks one history file: `Err` names a malformed line.
pub fn check_file(path: &Path) -> Result<oracle::Verdict, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let h = history::History::parse(&text).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(oracle::check(&h))
}
