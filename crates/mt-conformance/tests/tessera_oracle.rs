//! The oracle of TESSERA §7.2 on fixtures, and on a directory of gate histories (slice
//! tessera-checker; the branch's decision T27).
//!
//! Each fixture under `tests/fixtures/tessera/` is a small history in the format of
//! `tessera/docs/history-format.md`, written for one case of §7.2's oracle paragraph (L2133–L2149)
//! or one of the broken variants of L2450–L2477 that one home in Phase 0a can show; each test
//! asserts that the oracle accepts it, or rejects it naming the check and the event (`seq`) the
//! case states. `generate.py` beside them writes them (receipts need edition 16's encoding).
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
}

reject! {
    // L2138.
    closed_session_after_committed: "r-l2138-closed-after-committed.jsonl" => StatusOrder at 9,
    committed_after_closed_session: "r-l2138-committed-after-closed.jsonl" => Admission at 8,
    // L2139.
    committed_after_retired_request: "r-l2139-committed-after-retired.jsonl" => StatusOrder at 9,
    changed_receipt: "r-l2139-changed-receipt.jsonl" => Receipt at 8,
    changed_reason: "r-l2139-changed-reason.jsonl" => Response at 11,
    disposition_not_the_completions: "r-l2139-wrong-disposition.jsonl" => Disposition at 9,
    // L2140.
    closed_session_after_session_retired: "r-l2140-closed-after-session-retired.jsonl" => StatusOrder at 10,
    no_admissions_answered_where_one_was: "r-l2140-no-admissions-answered.jsonl" => Disposition at 11,
    no_admissions_recorded_where_one_was: "r-l2140-no-admissions-recorded.jsonl" => Disposition at 8,
    disposition_after_none: "r-l2140-disposition-after-none.jsonl" => Disposition at 10,
    // L2142.
    refused_attempt_executes: "r-l2142-refused-attempt-executes.jsonl" => Admission at 8,
    // L2144.
    committed_after_retired_request_received: "r-l2144-committed-after-retired-received.jsonl" => StatusOrder at 13,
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
    variant_completion_read_again: "r-v-reread-completion.jsonl" => StatusOrder at 9,
    variant_high_water_mark: "r-v-high-water-mark.jsonl" => Allocation at 12,
    variant_no_block_of_its_own: "r-v-no-block-of-its-own.jsonl" => Allocation at 9,
    variant_answered_on_another_connection: "r-v-wrong-connection.jsonl" => Delivery at 5,
    variant_answered_from_an_earlier_observation: "r-v-answered-from-earlier-observation.jsonl" => RealTime at 7,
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
    ];
    for (text, line) in cases {
        let err = History::parse(&text).expect_err(&text);
        assert_eq!(err.line, line, "{err}");
    }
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
    assert_eq!(n, 51, "the fixtures generate.py writes");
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
