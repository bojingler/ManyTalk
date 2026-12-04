//! The oracle of TESSERA §7.2 on fixtures, and on a directory of gate histories (slice
//! tessera-checker; the branch's decision T27).
//!
//! Each fixture under `tests/fixtures/tessera/` is a small history in the format of
//! `tessera/docs/history-format.md`, written for one case of §7.2's oracle paragraph (L2133–L2149)
//! or one of the broken variants of L2450–L2477 that one home in Phase 0a can show, (`*-v2-*`,
//! slice tessera-history-v2) for each check that the format's version 2 adds from §1.5 and §1.1.1,
//! and (slice tessera-history-v2b) for the operation specification `shop-1` (`*-shop-1*`), the
//! invocation `close` (§1.4, §1.5) and stale reads (`*-stale-*`, §2.3); each test asserts that the
//! oracle accepts it, or rejects it naming the check and the event (`seq`) the case states. `generate.py` beside them writes them (receipts need edition 16's
//! encoding). `gate/` holds histories that gate runs wrote and the checker accepts, kept as they
//! were written.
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
    // §7.2 L2129, L2153-L2155: the race, a joined retry, a read, a rejection, a replenishment.
    race_and_retry: "a-race-and-retry.jsonl",
    // §0.2's legal uncertainty schedule (L2155).
    uncertainty_of_0_2: "a-uncertainty-0-2.jsonl",
    // L2135.
    unknown_full_then_committed: "a-l2135-unknown-full-committed.jsonl",
    // L2136.
    unknown_after_closed_retired_and_session_retired: "a-l2136-unknown-after-statuses.jsonl",
    // L2137, both outcomes of the later attempt, and HadAdmissions of another key.
    excluded_entry_then_committed: "a-l2137-excluded-then-committed.jsonl",
    excluded_entry_then_rejected: "a-l2137-excluded-then-rejected.jsonl",
    had_admissions_of_another_key: "a-l2137-had-admissions-of-another-key.jsonl",
    // L2141, both histories.
    closed_then_session_retired: "a-l2141-closed-then-session-retired.jsonl",
    session_retired_first: "a-l2141-only-session-retired.jsonl",
    // L2143.
    overlapping_lookups: "a-l2143-overlapping-lookups.jsonl",
    // L2145.
    unrecorded_then_committed: "a-l2145-unrecorded-then-committed.jsonl",
    // L2148: a refused delivery and an admitted one with another attempt ID.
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
}

reject! {
    // L2138.
    closed_session_after_committed: "r-l2138-closed-after-committed.jsonl" => StatusOrder at 9,
    committed_after_closed_session: "r-l2138-committed-after-closed.jsonl" => Admission at 8,
    // L2139.
    committed_after_retired_request: "r-l2139-committed-after-retired.jsonl" => StatusOrder at 12,
    changed_receipt: "r-l2139-changed-receipt.jsonl" => Receipt at 8,
    changed_reason: "r-l2139-changed-reason.jsonl" => Response at 11,
    disposition_not_the_completions: "r-l2139-wrong-disposition.jsonl" => Disposition at 12,
    // L2140.
    closed_session_after_session_retired: "r-l2140-closed-after-session-retired.jsonl" => StatusOrder at 13,
    no_admissions_answered_where_one_was: "r-l2140-no-admissions-answered.jsonl" => Disposition at 17,
    no_admissions_recorded_where_one_was: "r-l2140-no-admissions-recorded.jsonl" => Disposition at 14,
    disposition_after_none: "r-l2140-disposition-after-none.jsonl" => Disposition at 13,
    // L2142.
    refused_attempt_executes: "r-l2142-refused-attempt-executes.jsonl" => Admission at 8,
    // L2144.
    committed_after_retired_request_received: "r-l2144-committed-after-retired-received.jsonl" => StatusOrder at 16,
    // L2146.
    unrecorded_after_committed_received: "r-l2146-unrecorded-after-committed.jsonl" => StatusOrder at 8,
    lookup_executes_its_request: "r-l2146-lookup-executes.jsonl" => Admission at 4,
    mutating_attempt_answered_unrecorded: "r-l2146-mutating-unrecorded.jsonl" => Unrecorded at 5,
    // L2148.
    every_delivery_refused_and_recorded: "r-l2148-every-delivery-refused.jsonl" => Admission at 10,
    // L2149.
    object_gone_not_spent: "r-l2149-gone-not-spent.jsonl" => Spent at 4,
    not_yet_published_but_spent: "r-l2149-not-yet-published-spent.jsonl" => Spent at 5,
    not_yet_published_but_published: "r-l2149-not-yet-published-published.jsonl" => Spent at 7,
    // §7.2's requirements L2153-L2157.
    both_buyers_win: "r-both-buyers-win.jsonl" => Outcome at 9,
    read_sees_the_original_stock: "r-read-sees-original-stock.jsonl" => RealTime at 12,
    retry_reserves_twice: "r-duplicate-application.jsonl" => DuplicateApplication at 10,
    sale_without_its_instruction: "r-outbox-missing-instruction.jsonl" => Outbox at 7,
    rejection_that_enqueues: "r-rejection-enqueues.jsonl" => Outcome at 4,
    // The broken variants of L2450-L2477 that one home in Phase 0a can show.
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
/// and refused as one it cannot decide, at no event (§7.2, L2131: the results are computed again).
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

/// L2148, L2194: one envelope with one attempt ID on two connections — the key runs once, and the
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

/// L2149, L2266: from two runs with one committed prefix — an evaluation took and burned X in one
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
        (v1.replace("\"version\": 1", "\"version\": 3"), 1),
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

/// Every fixture is accepted or rejected as its name says (`a-*`, `r-*`), and every one has a
/// test above.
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
        let v = verdict(&name);
        assert_eq!(v.accepted(), name.starts_with("a-"), "{name}:\n{v}");
    }
    assert_eq!(n, 80, "the fixtures generate.py writes");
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
